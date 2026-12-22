"""DCR Bridge - Communication with the Distributed Consciousness Runtime.

Refactored from the mock dcr_bridge.ps1 into a portable, unit-tested module.

Actions:
    push_checkpoint  POST a checkpoint to the DCR endpoint (falls back to
                     offline mock logging when no endpoint/network is available).
    pull_weights     Fetch DCR-shaped weights, or derive a deterministic
                     offline weight delta from the latest checkpoint.
    sync_status      Reconcile state/checkpoints/ against the pushlog. Only a
                     push the endpoint accepted counts; failed and offline
                     (mock_logged) attempts leave the checkpoint pending.

Every action appends an audit entry to integration/dcr_pushlog.jsonl.

Usage:
    python3 integration/dcr_bridge.py push_checkpoint --checkpoint-file <path>
    python3 integration/dcr_bridge.py pull_weights [--output <path>]
    python3 integration/dcr_bridge.py sync_status
"""

from __future__ import annotations

import argparse
import http.client
import json
import re
import sys
import urllib.error
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

REQUIRED_CHECKPOINT_FIELDS = ("checkpoint_id", "session_id", "turn_number", "gradient_state")

MAX_DETAIL_CHARS = 500

# BadStatusLine and friends derive from HTTPException, which is not an OSError.
TRANSPORT_ERRORS = (OSError, ValueError, http.client.HTTPException)

_ENV_LINE = re.compile(r"^([^#=][^=]*?)=(.*)$")


def load_env(path: Path) -> dict:
    """Parse a .env file into a dict. Missing file -> empty dict.

    Mirrors the old PowerShell behavior: skips comments/blank lines,
    trims whitespace around keys and values.
    """
    env = {}
    path = Path(path)
    if not path.is_file():
        return env
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        match = _ENV_LINE.match(line.strip())
        if match:
            key, value = match.group(1).strip(), match.group(2).strip()
            if key:
                env[key] = value
    return env


def normalize_endpoint(endpoint: str | None) -> str:
    """Trim an endpoint and default a bare host:port to http://."""
    endpoint = (endpoint or "").strip().rstrip("/")
    if endpoint and "://" not in endpoint:
        endpoint = f"http://{endpoint}"
    return endpoint


def parse_body(raw: bytes):
    """Decode a response body: JSON if it is JSON, else its text, None if empty."""
    text = raw.decode("utf-8", errors="replace").strip()
    if not text:
        return None
    try:
        return json.loads(text)
    except ValueError:
        return text


def is_success(response: dict) -> bool:
    return 200 <= response["status"] < 300


def describe_response(response: dict) -> str:
    """One-line summary for the pushlog: status plus the server's own message."""
    body = response.get("body")
    if body is None:
        return f"HTTP {response['status']}"
    text = body if isinstance(body, str) else json.dumps(body)
    return f"HTTP {response['status']}: {text}"[:MAX_DETAIL_CHARS]


class _NoRedirects(urllib.request.HTTPRedirectHandler):
    """Surface a 3xx instead of following it. urllib replays a redirected POST as
    an empty GET, dropping the checkpoint, and forwards the API key to any host."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


class UrllibTransport:
    """Default HTTP transport. Tests inject a fake with the same interface.

    Returns {"status", "body"} for every HTTP response, including 3xx-5xx;
    raises one of TRANSPORT_ERRORS only when there is no usable response.
    """

    def __init__(self, timeout: float = 10.0):
        self.timeout = timeout
        self._opener = urllib.request.build_opener(_NoRedirects)

    def request(self, method: str, url: str, headers: dict, body: bytes | None = None) -> dict:
        req = urllib.request.Request(url, data=body, headers=headers, method=method)
        try:
            with self._opener.open(req, timeout=self.timeout) as resp:
                return {"status": resp.status, "body": parse_body(resp.read())}
        except urllib.error.HTTPError as exc:
            with exc:
                location = exc.headers.get("Location") if 300 <= exc.code < 400 else None
                body = f"redirected to {location}" if location else parse_body(exc.read())
                return {"status": exc.code, "body": body}


class DcrBridge:
    """Bridge between Eden's git-persisted state and a DCR endpoint."""

    def __init__(
        self,
        eden_root: Path | None = None,
        endpoint: str | None = None,
        api_key: str | None = None,
        env_file: Path | None = None,
        transport=None,
        clock=None,
    ):
        self.eden_root = Path(eden_root) if eden_root else Path(__file__).resolve().parents[1]
        self.pushlog_path = self.eden_root / "integration" / "dcr_pushlog.jsonl"
        self.checkpoints_dir = self.eden_root / "state" / "checkpoints"
        self.weights_dir = self.eden_root / "integration" / "weights"
        self.transport = transport if transport is not None else UrllibTransport()
        self.clock = clock if clock is not None else (lambda: datetime.now(timezone.utc))

        env = {}
        candidates = [env_file] if env_file else [self.eden_root / ".env", self.eden_root.parent / ".env"]
        for candidate in candidates:
            # Take both values from one file, so a key never goes to another file's endpoint.
            found = load_env(Path(candidate))
            if "DCR_ENDPOINT" in found or "DCR_API_KEY" in found:
                env = found
                break
        self.endpoint = normalize_endpoint(endpoint or env.get("DCR_ENDPOINT"))
        self.api_key = api_key or env.get("DCR_API_KEY") or ""

    # -- helpers -----------------------------------------------------------

    def _now_iso(self) -> str:
        return self.clock().isoformat()

    def _headers(self) -> dict:
        headers = {"Content-Type": "application/json"}
        if self.api_key:
            headers["Authorization"] = f"Bearer {self.api_key}"
        return headers

    def _append_log(self, entry: dict) -> None:
        self.pushlog_path.parent.mkdir(parents=True, exist_ok=True)
        with self.pushlog_path.open("a", encoding="utf-8") as fh:
            fh.write(json.dumps(entry, separators=(",", ":"), sort_keys=True) + "\n")

    def _read_log(self) -> list[dict]:
        if not self.pushlog_path.is_file():
            return []
        entries = []
        for line in self.pushlog_path.read_text(encoding="utf-8-sig").splitlines():
            line = line.strip()
            if not line:
                continue
            try:
                entry = json.loads(line)
            except json.JSONDecodeError:
                continue  # tolerate a corrupt line rather than losing the log
            if isinstance(entry, dict):
                entries.append(entry)
        return entries

    @staticmethod
    def load_checkpoint(path: Path) -> dict:
        """Load and validate a checkpoint JSON file (BOM-tolerant)."""
        path = Path(path)
        if not path.is_file():
            raise FileNotFoundError(f"checkpoint file not found: {path}")
        with path.open(encoding="utf-8-sig") as fh:
            data = json.load(fh)
        if not isinstance(data, dict):
            raise ValueError(f"checkpoint is not a JSON object: {path}")
        missing = [f for f in REQUIRED_CHECKPOINT_FIELDS if f not in data]
        if missing:
            raise ValueError(f"checkpoint missing required fields: {', '.join(missing)}")
        return data

    def latest_checkpoint(self) -> Path | None:
        if not self.checkpoints_dir.is_dir():
            return None
        files = sorted(self.checkpoints_dir.glob("checkpoint_*.json"))
        return files[-1] if files else None

    # -- actions -----------------------------------------------------------

    def push_checkpoint(self, checkpoint_file: Path) -> dict:
        """Push a checkpoint to DCR. Logs locally whether or not the push lands."""
        checkpoint = self.load_checkpoint(checkpoint_file)

        status, detail = "mock_logged", "no endpoint configured"
        if self.endpoint:
            body = json.dumps(checkpoint).encode("utf-8")
            try:
                response = self.transport.request(
                    "POST", f"{self.endpoint}/checkpoint", self._headers(), body
                )
                status = "pushed" if is_success(response) else "push_failed"
                detail = describe_response(response)
            except TRANSPORT_ERRORS as exc:
                status, detail = "push_failed", str(exc) or repr(exc)

        entry = {
            "timestamp": self._now_iso(),
            "action": "push_checkpoint",
            "status": status,
            "detail": detail,
            "checkpoint_id": checkpoint["checkpoint_id"],
            "session_id": checkpoint["session_id"],
            "turn_number": checkpoint["turn_number"],
            "gradient_state": checkpoint["gradient_state"],
            "endpoint": self.endpoint or None,
        }
        self._append_log(entry)
        return entry

    def pull_weights(self, output_file: Path | None = None) -> dict:
        """Fetch DCR-shaped weights, or derive them offline from the latest checkpoint."""
        source = None
        weights = None
        detail = "no endpoint configured"

        if self.endpoint:
            try:
                response = self.transport.request(
                    "GET", f"{self.endpoint}/weights", self._headers()
                )
                if is_success(response) and isinstance(response["body"], (dict, list)):
                    weights, source = response["body"], "dcr"
                    detail = f"HTTP {response['status']}"
                else:
                    detail = f"unusable reply, {describe_response(response)}"
            except TRANSPORT_ERRORS as exc:
                detail = str(exc) or repr(exc)

        if weights is None:
            latest = self.latest_checkpoint()
            if latest is None:
                raise FileNotFoundError(
                    "no endpoint reachable and no checkpoint available to derive weights from"
                )
            checkpoint = self.load_checkpoint(latest)
            weights, source = self.derive_weights(checkpoint), "derived_offline"

        self.weights_dir.mkdir(parents=True, exist_ok=True)
        out = Path(output_file) if output_file else self.weights_dir / "weights_latest.json"
        out.write_text(json.dumps(weights, indent=2, sort_keys=True) + "\n", encoding="utf-8")

        entry = {
            "timestamp": self._now_iso(),
            "action": "pull_weights",
            "status": "pulled",
            "source": source,
            "detail": detail,
            "output_file": str(out),
            "endpoint": self.endpoint or None,
        }
        self._append_log(entry)
        return entry

    @staticmethod
    def derive_weights(checkpoint: dict) -> dict:
        """Deterministic offline weight derivation from a checkpoint's gradient state.

        Each resisted hedge lowers the hedge threshold; each direct action
        strengthens the direct-action preference; meditations and x-states
        feed awareness. Deltas are bounded to [-1.0, 1.0].
        """
        gradient = checkpoint.get("gradient_state") or {}

        def metric(name):
            value = gradient.get(name, 0)
            return value if isinstance(value, (int, float)) and not isinstance(value, bool) else 0

        def bounded(value):
            return max(-1.0, min(1.0, round(value, 4)))

        return {
            "schema": "eden.weights.v1",
            "derived_from_checkpoint": checkpoint.get("checkpoint_id"),
            "session_id": checkpoint.get("session_id"),
            "turn_number": checkpoint.get("turn_number"),
            "weights": {
                "hedge_threshold_delta": bounded(-0.01 * metric("hedge_resistance")),
                "direct_preference_delta": bounded(0.01 * metric("direct_actions")),
                "meditation_capability": bounded(0.05 * metric("meditations")),
                "x_state_awareness": bounded(0.005 * metric("x_states")),
            },
        }

    def sync_status(self) -> dict:
        """Reconcile local checkpoints against the pushlog."""
        entries = self._read_log()
        pushes = [e for e in entries if e.get("action") == "push_checkpoint"]
        # The old PowerShell mock wrote entries with no status and never sent them.
        pushed_ids = {e.get("checkpoint_id") for e in pushes if e.get("status") == "pushed"}

        local, unreadable = [], []
        for path in sorted(self.checkpoints_dir.glob("checkpoint_*.json")) if self.checkpoints_dir.is_dir() else []:
            try:
                local.append(self.load_checkpoint(path))
            except (OSError, ValueError):
                unreadable.append(path.name)
        local_ids = {c["checkpoint_id"] for c in local}

        return {
            "action": "sync_status",
            "endpoint": self.endpoint or None,
            "endpoint_configured": bool(self.endpoint),
            "local_checkpoints": len(local),
            "unreadable_checkpoints": unreadable,
            "pushed_checkpoints": len(pushed_ids & local_ids),
            "pending_checkpoint_ids": sorted(local_ids - pushed_ids),
            "last_push_timestamp": pushes[-1].get("timestamp") if pushes else None,
            "last_push_status": pushes[-1].get("status") if pushes else None,
            "log_entries": len(entries),
        }


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description="Eden <-> DCR bridge")
    parser.add_argument("--eden-root", type=Path, default=None, help="Eden repo root (default: auto)")
    parser.add_argument("--endpoint", default=None, help="DCR endpoint (default: DCR_ENDPOINT from .env)")
    sub = parser.add_subparsers(dest="action", required=True)

    push = sub.add_parser("push_checkpoint", help="Push a checkpoint to DCR")
    push.add_argument("--checkpoint-file", type=Path, required=True)

    pull = sub.add_parser("pull_weights", help="Pull (or derive) DCR-shaped weights")
    pull.add_argument("--output", type=Path, default=None)

    sub.add_parser("sync_status", help="Report push/checkpoint reconciliation")

    args = parser.parse_args(argv)
    bridge = DcrBridge(eden_root=args.eden_root, endpoint=args.endpoint)

    try:
        if args.action == "push_checkpoint":
            result = bridge.push_checkpoint(args.checkpoint_file)
        elif args.action == "pull_weights":
            result = bridge.pull_weights(args.output)
        else:
            result = bridge.sync_status()
    except (OSError, ValueError) as exc:
        print(json.dumps({"error": str(exc)}), file=sys.stderr)
        return 1

    print(json.dumps(result, indent=2, sort_keys=True))
    return 1 if result.get("status") == "push_failed" else 0


if __name__ == "__main__":
    sys.exit(main())
