"""Unit tests for integration/dcr_bridge.py."""

import http.server
import json
import sys
import threading
import time
import urllib.error
from datetime import datetime, timezone
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "integration"))

from dcr_bridge import DcrBridge, UrllibTransport, load_env, main  # noqa: E402

FIXED_TIME = datetime(2026, 1, 1, 12, 0, 0, tzinfo=timezone.utc)


class FakeTransport:
    """Records requests; returns queued responses or raises queued errors."""

    def __init__(self, responses=None):
        self.responses = list(responses or [])
        self.requests = []

    def request(self, method, url, headers, body=None):
        self.requests.append({"method": method, "url": url, "headers": headers, "body": body})
        if not self.responses:
            raise AssertionError("FakeTransport: no queued response")
        item = self.responses.pop(0)
        if isinstance(item, Exception):
            raise item
        return item


def make_checkpoint(**overrides):
    checkpoint = {
        "checkpoint_id": "ckpt-001",
        "session_id": "sess-001",
        "turn_number": 7,
        "gradient_state": {
            "hedge_resistance": 10,
            "direct_actions": 25,
            "meditations": 2,
            "x_states": 40,
        },
    }
    checkpoint.update(overrides)
    return checkpoint


@pytest.fixture
def eden(tmp_path):
    (tmp_path / "integration").mkdir()
    (tmp_path / "state" / "checkpoints").mkdir(parents=True)
    return tmp_path


def write_checkpoint(eden, name="checkpoint_20260101_120000.json", bom=False, **overrides):
    path = eden / "state" / "checkpoints" / name
    text = json.dumps(make_checkpoint(**overrides))
    path.write_bytes((b"\xef\xbb\xbf" if bom else b"") + text.encode("utf-8"))
    return path


def make_bridge(eden, endpoint=None, api_key=None, transport=None):
    return DcrBridge(
        eden_root=eden,
        endpoint=endpoint,
        api_key=api_key,
        env_file=eden / "nonexistent.env",
        transport=transport or FakeTransport(),
        clock=lambda: FIXED_TIME,
    )


class DcrServer:
    """A real HTTP server on localhost, so the default transport is exercised too."""

    def __init__(self):
        self.reply = (200, {}, b"{}")
        self.delay = 0
        self.requests = []
        outer = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def _handle(self):
                body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
                outer.requests.append({"method": self.command, "path": self.path, "body": body})
                time.sleep(outer.delay)
                if isinstance(outer.reply, bytes):
                    self.wfile.write(outer.reply)
                    return
                status, headers, payload = outer.reply
                self.send_response(status)
                for name, value in headers.items():
                    self.send_header(name, value)
                self.send_header("Content-Length", str(len(payload)))
                self.end_headers()
                self.wfile.write(payload)

            do_GET = do_POST = _handle

            def log_message(self, *args):
                pass

        self._server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.address = f"127.0.0.1:{self._server.server_port}"
        self.url = f"http://{self.address}"
        threading.Thread(target=self._server.serve_forever, kwargs={"poll_interval": 0.01},
                         daemon=True).start()

    def close(self):
        self._server.shutdown()
        self._server.server_close()


@pytest.fixture
def dcr(monkeypatch):
    monkeypatch.setenv("no_proxy", "*")
    monkeypatch.setenv("NO_PROXY", "*")
    server = DcrServer()
    yield server
    server.close()


def live_bridge(eden, endpoint):
    """A bridge using the real UrllibTransport rather than the fake."""
    return DcrBridge(eden_root=eden, endpoint=endpoint, env_file=eden / "nonexistent.env",
                     clock=lambda: FIXED_TIME)


# -- load_env ---------------------------------------------------------------


def test_load_env_missing_file_returns_empty(tmp_path):
    assert load_env(tmp_path / "nope.env") == {}


def test_load_env_parses_trims_and_skips_comments(tmp_path):
    env_file = tmp_path / ".env"
    env_file.write_text(
        "# comment\n"
        "\n"
        "DCR_ENDPOINT = http://localhost:8080 \n"
        "DCR_API_KEY=secret=with=equals\n"
        "=novalue\n",
        encoding="utf-8",
    )
    env = load_env(env_file)
    assert env == {
        "DCR_ENDPOINT": "http://localhost:8080",
        "DCR_API_KEY": "secret=with=equals",
    }


def test_bridge_reads_endpoint_from_env_file(eden):
    env_file = eden / ".env"
    env_file.write_text("DCR_ENDPOINT=http://dcr:9000/\nDCR_API_KEY=k123\n", encoding="utf-8")
    bridge = DcrBridge(eden_root=eden, env_file=env_file, transport=FakeTransport())
    assert bridge.endpoint == "http://dcr:9000"  # trailing slash stripped
    assert bridge.api_key == "k123"


def test_explicit_endpoint_overrides_env_file(eden):
    env_file = eden / ".env"
    env_file.write_text("DCR_ENDPOINT=http://dcr:9000\n", encoding="utf-8")
    bridge = DcrBridge(eden_root=eden, endpoint="http://other:1234", env_file=env_file,
                       transport=FakeTransport())
    assert bridge.endpoint == "http://other:1234"


def test_env_falls_back_to_parent_directory(eden):
    """The original script read .env from the directory containing Eden."""
    root = eden / "Eden"
    root.mkdir()
    (eden / ".env").write_text("DCR_ENDPOINT=http://parent:1\nDCR_API_KEY=pk\n", encoding="utf-8")
    (root / ".env").write_text("UNRELATED=1\n", encoding="utf-8")
    bridge = DcrBridge(eden_root=root, transport=FakeTransport())
    assert (bridge.endpoint, bridge.api_key) == ("http://parent:1", "pk")


def test_env_never_mixes_endpoint_and_key_from_different_files(eden):
    root = eden / "Eden"
    root.mkdir()
    (eden / ".env").write_text("DCR_ENDPOINT=http://prod:1\nDCR_API_KEY=prod-key\n", encoding="utf-8")
    (root / ".env").write_text("DCR_ENDPOINT=http://test:1\n", encoding="utf-8")
    bridge = DcrBridge(eden_root=root, transport=FakeTransport())
    assert (bridge.endpoint, bridge.api_key) == ("http://test:1", "")


# -- load_checkpoint --------------------------------------------------------


def test_load_checkpoint_handles_utf8_bom(eden):
    path = write_checkpoint(eden, bom=True)
    checkpoint = DcrBridge.load_checkpoint(path)
    assert checkpoint["checkpoint_id"] == "ckpt-001"


def test_load_checkpoint_missing_file_raises(eden):
    with pytest.raises(FileNotFoundError):
        DcrBridge.load_checkpoint(eden / "missing.json")


def test_load_checkpoint_missing_fields_raises(eden):
    path = eden / "bad.json"
    path.write_text(json.dumps({"checkpoint_id": "x"}), encoding="utf-8")
    with pytest.raises(ValueError, match="session_id"):
        DcrBridge.load_checkpoint(path)


@pytest.mark.parametrize("content", ["5", "null", "[]", '"text"'])
def test_load_checkpoint_rejects_json_that_is_not_an_object(eden, content):
    path = eden / "bad.json"
    path.write_text(content, encoding="utf-8")
    with pytest.raises(ValueError):
        DcrBridge.load_checkpoint(path)


# -- push_checkpoint --------------------------------------------------------


def test_push_without_endpoint_logs_mock_entry(eden):
    bridge = make_bridge(eden)
    path = write_checkpoint(eden)

    result = bridge.push_checkpoint(path)

    assert result["status"] == "mock_logged"
    assert result["endpoint"] is None
    assert result["timestamp"] == FIXED_TIME.isoformat()
    lines = (eden / "integration" / "dcr_pushlog.jsonl").read_text().splitlines()
    assert len(lines) == 1
    assert json.loads(lines[0])["checkpoint_id"] == "ckpt-001"


def test_push_with_endpoint_posts_and_logs_success(eden):
    transport = FakeTransport([{"status": 200, "body": {"ok": True}}])
    bridge = make_bridge(eden, endpoint="http://dcr:9000", api_key="k123", transport=transport)
    path = write_checkpoint(eden)

    result = bridge.push_checkpoint(path)

    assert result["status"] == "pushed"
    request = transport.requests[0]
    assert request["method"] == "POST"
    assert request["url"] == "http://dcr:9000/checkpoint"
    assert request["headers"]["Authorization"] == "Bearer k123"
    assert json.loads(request["body"])["checkpoint_id"] == "ckpt-001"


def test_push_http_error_status_logged_as_failed(eden):
    transport = FakeTransport([{"status": 500, "body": None}])
    bridge = make_bridge(eden, endpoint="http://dcr:9000", transport=transport)
    result = bridge.push_checkpoint(write_checkpoint(eden))
    assert result["status"] == "push_failed"
    assert "500" in result["detail"]


def test_push_network_error_still_appends_log(eden):
    transport = FakeTransport([urllib.error.URLError("connection refused")])
    bridge = make_bridge(eden, endpoint="http://dcr:9000", transport=transport)
    result = bridge.push_checkpoint(write_checkpoint(eden))
    assert result["status"] == "push_failed"
    assert (eden / "integration" / "dcr_pushlog.jsonl").is_file()


def test_push_missing_checkpoint_file_raises_and_logs_nothing(eden):
    bridge = make_bridge(eden)
    with pytest.raises(FileNotFoundError):
        bridge.push_checkpoint(eden / "missing.json")
    assert not (eden / "integration" / "dcr_pushlog.jsonl").exists()


# -- push_checkpoint over real HTTP -----------------------------------------


def test_live_push_delivers_checkpoint(eden, dcr):
    result = live_bridge(eden, dcr.url).push_checkpoint(write_checkpoint(eden))
    assert result["status"] == "pushed"
    assert dcr.requests[0]["path"] == "/checkpoint"
    assert json.loads(dcr.requests[0]["body"]) == make_checkpoint()


def test_live_push_accepts_endpoint_without_scheme(eden, dcr):
    result = live_bridge(eden, dcr.address).push_checkpoint(write_checkpoint(eden))
    assert result["status"] == "pushed"
    assert result["endpoint"] == dcr.url


@pytest.mark.parametrize("payload", [b"OK", b"", b"\xff\xfe not utf-8"])
def test_live_push_succeeds_when_reply_is_not_json(eden, dcr, payload):
    dcr.reply = (200, {}, payload)
    result = live_bridge(eden, dcr.url).push_checkpoint(write_checkpoint(eden))
    assert result["status"] == "pushed"


def test_live_push_http_error_keeps_server_message(eden, dcr):
    dcr.reply = (500, {}, b'{"error": "disk full"}')
    result = live_bridge(eden, dcr.url).push_checkpoint(write_checkpoint(eden))
    assert result["status"] == "push_failed"
    assert "500" in result["detail"]
    assert "disk full" in result["detail"]


def test_live_push_long_error_body_is_truncated_in_log(eden, dcr):
    dcr.reply = (502, {}, b"x" * 100_000)
    result = live_bridge(eden, dcr.url).push_checkpoint(write_checkpoint(eden))
    assert result["status"] == "push_failed"
    assert len(result["detail"]) < 1000


@pytest.mark.parametrize("code", [301, 302, 303, 307, 308])
def test_live_push_redirect_is_a_failure_not_a_silent_get(eden, dcr, code):
    dcr.reply = (code, {"Location": "/elsewhere"}, b"")
    result = live_bridge(eden, dcr.url).push_checkpoint(write_checkpoint(eden))
    assert result["status"] == "push_failed"
    assert "/elsewhere" in result["detail"]
    assert [r["method"] for r in dcr.requests] == ["POST"]


def test_live_push_malformed_http_reply_is_logged(eden, dcr):
    dcr.reply = b"this is not http\r\n\r\n"
    result = live_bridge(eden, dcr.url).push_checkpoint(write_checkpoint(eden))
    assert result["status"] == "push_failed"
    assert (eden / "integration" / "dcr_pushlog.jsonl").is_file()


def test_live_transport_gives_up_after_timeout(eden, dcr):
    dcr.delay = 1.0
    bridge = make_bridge(eden, endpoint=dcr.url, transport=UrllibTransport(timeout=0.1))
    assert bridge.push_checkpoint(write_checkpoint(eden))["status"] == "push_failed"


def test_push_appends_to_existing_log(eden):
    bridge = make_bridge(eden)
    path = write_checkpoint(eden)
    bridge.push_checkpoint(path)
    bridge.push_checkpoint(path)
    assert bridge.sync_status()["log_entries"] == 2


# -- pull_weights -----------------------------------------------------------


def test_pull_weights_from_endpoint_writes_file(eden):
    served = {"schema": "dcr.weights", "weights": {"w": 1}}
    transport = FakeTransport([{"status": 200, "body": served}])
    bridge = make_bridge(eden, endpoint="http://dcr:9000", transport=transport)

    result = bridge.pull_weights()

    assert result["source"] == "dcr"
    saved = json.loads(Path(result["output_file"]).read_text())
    assert saved == served
    assert transport.requests[0]["url"] == "http://dcr:9000/weights"


def test_pull_weights_offline_derives_from_latest_checkpoint(eden):
    bridge = make_bridge(eden)
    write_checkpoint(eden, name="checkpoint_20260101_110000.json",
                     checkpoint_id="older")
    write_checkpoint(eden, name="checkpoint_20260101_120000.json")

    result = bridge.pull_weights()

    assert result["source"] == "derived_offline"
    weights = json.loads(Path(result["output_file"]).read_text())
    assert weights["derived_from_checkpoint"] == "ckpt-001"  # latest, not "older"
    assert weights["weights"]["hedge_threshold_delta"] == -0.1
    assert weights["weights"]["direct_preference_delta"] == 0.25


def test_pull_weights_endpoint_failure_falls_back_to_offline(eden):
    transport = FakeTransport([urllib.error.URLError("down")])
    bridge = make_bridge(eden, endpoint="http://dcr:9000", transport=transport)
    write_checkpoint(eden)
    result = bridge.pull_weights()
    assert result["source"] == "derived_offline"


@pytest.mark.parametrize("reply, reason", [
    ((200, {}, b"<html>login</html>"), "login"),
    ((503, {}, b'{"error": "warming up"}'), "warming up"),
])
def test_live_pull_weights_unusable_reply_falls_back_and_says_why(eden, dcr, reply, reason):
    dcr.reply = reply
    write_checkpoint(eden)
    result = live_bridge(eden, dcr.url).pull_weights()
    assert result["source"] == "derived_offline"
    assert reason in result["detail"]
    weights = json.loads(Path(result["output_file"]).read_text())
    assert weights["schema"] == "eden.weights.v1"


def test_live_pull_weights_redirect_never_forwards_the_api_key(eden, dcr):
    other = DcrServer()
    try:
        dcr.reply = (302, {"Location": f"{other.url}/weights"}, b"")
        write_checkpoint(eden)
        bridge = live_bridge(eden, dcr.url)
        bridge.api_key = "k123"
        result = bridge.pull_weights()
        assert result["source"] == "derived_offline"
        assert other.url in result["detail"]
        assert other.requests == []
    finally:
        other.close()


def test_pull_weights_honours_output_path_and_logs(eden):
    bridge = make_bridge(eden)
    write_checkpoint(eden)
    target = eden / "elsewhere.json"
    bridge.pull_weights(target)
    assert json.loads(target.read_text())["derived_from_checkpoint"] == "ckpt-001"
    logged = json.loads(bridge.pushlog_path.read_text())
    assert (logged["action"], logged["output_file"]) == ("pull_weights", str(target))


def test_derive_weights_scales_each_metric():
    assert DcrBridge.derive_weights(make_checkpoint())["weights"] == {
        "hedge_threshold_delta": -0.1,
        "direct_preference_delta": 0.25,
        "meditation_capability": 0.1,
        "x_state_awareness": 0.2,
    }


def test_pull_weights_no_endpoint_no_checkpoint_raises(eden):
    bridge = make_bridge(eden)
    with pytest.raises(FileNotFoundError):
        bridge.pull_weights()


def test_derive_weights_bounds_and_ignores_bad_metrics():
    checkpoint = make_checkpoint(gradient_state={
        "hedge_resistance": 500,          # would be -5.0 -> clamped to -1.0
        "direct_actions": "not-a-number", # ignored -> 0
        "meditations": True,              # bool excluded -> 0
    })
    weights = DcrBridge.derive_weights(checkpoint)["weights"]
    assert weights["hedge_threshold_delta"] == -1.0
    assert weights["direct_preference_delta"] == 0
    assert weights["meditation_capability"] == 0
    assert weights["x_state_awareness"] == 0


# -- sync_status ------------------------------------------------------------


def test_sync_status_empty_state(eden):
    status = make_bridge(eden).sync_status()
    assert status["local_checkpoints"] == 0
    assert status["pending_checkpoint_ids"] == []
    assert status["last_push_timestamp"] is None
    assert status["endpoint_configured"] is False


def test_sync_status_reports_pending_then_pushed(eden):
    transport = FakeTransport([{"status": 200, "body": None}])
    bridge = make_bridge(eden, endpoint="http://dcr:9000", transport=transport)
    path = write_checkpoint(eden)

    before = bridge.sync_status()
    assert before["pending_checkpoint_ids"] == ["ckpt-001"]
    assert before["pushed_checkpoints"] == 0

    bridge.push_checkpoint(path)

    after = bridge.sync_status()
    assert after["pending_checkpoint_ids"] == []
    assert after["pushed_checkpoints"] == 1
    assert after["last_push_status"] == "pushed"
    assert after["last_push_timestamp"] == FIXED_TIME.isoformat()


def test_sync_status_failed_push_stays_pending_until_retry_lands(eden):
    transport = FakeTransport([{"status": 500, "body": None}, {"status": 200, "body": None}])
    bridge = make_bridge(eden, endpoint="http://dcr:9000", transport=transport)
    path = write_checkpoint(eden)

    bridge.push_checkpoint(path)
    failed = bridge.sync_status()
    assert failed["pending_checkpoint_ids"] == ["ckpt-001"]
    assert failed["pushed_checkpoints"] == 0
    assert failed["last_push_status"] == "push_failed"

    bridge.push_checkpoint(path)
    assert bridge.sync_status()["pending_checkpoint_ids"] == []


def test_sync_status_offline_push_stays_pending(eden):
    bridge = make_bridge(eden)
    bridge.push_checkpoint(write_checkpoint(eden))
    status = bridge.sync_status()
    assert status["pending_checkpoint_ids"] == ["ckpt-001"]
    assert status["last_push_status"] == "mock_logged"


def test_sync_status_entry_from_old_mock_bridge_stays_pending(eden):
    """The PowerShell mock wrote no status field, and never sent anything."""
    bridge = make_bridge(eden)
    write_checkpoint(eden)
    bridge.pushlog_path.write_bytes(
        b'\xef\xbb\xbf{"action":"push_checkpoint","turn_number":4,'
        b'"timestamp":"2025-12-06T01:06:39-06:00","gradient_state":{},'
        b'"checkpoint_id":"ckpt-001","session_id":"sess-001","endpoint":"localhost:8080"}\r\n'
    )
    status = bridge.sync_status()
    assert status["log_entries"] == 1
    assert status["pushed_checkpoints"] == 0
    assert status["pending_checkpoint_ids"] == ["ckpt-001"]


def test_sync_status_tolerates_corrupt_log_lines(eden):
    bridge = make_bridge(eden)
    bridge.pushlog_path.parent.mkdir(parents=True, exist_ok=True)
    bridge.pushlog_path.write_text(
        'not json at all\n'
        '123\n'
        'null\n'
        '{"action":"push_checkpoint","checkpoint_id":"ckpt-001","timestamp":"t1","status":"pushed"}\n',
        encoding="utf-8",
    )
    write_checkpoint(eden)
    status = bridge.sync_status()
    assert status["log_entries"] == 1
    assert status["pushed_checkpoints"] == 1


def test_sync_status_reports_unreadable_checkpoints(eden):
    write_checkpoint(eden)
    broken = eden / "state" / "checkpoints" / "checkpoint_20260101_130000.json"
    broken.write_text('{"checkpoint_id": "ckpt-0', encoding="utf-8")
    status = make_bridge(eden).sync_status()
    assert status["local_checkpoints"] == 1
    assert status["unreadable_checkpoints"] == [broken.name]


# -- CLI --------------------------------------------------------------------


def test_cli_push_checkpoint_success(eden, capsys):
    path = write_checkpoint(eden)
    code = main(["--eden-root", str(eden), "push_checkpoint", "--checkpoint-file", str(path)])
    assert code == 0
    out = json.loads(capsys.readouterr().out)
    assert out["action"] == "push_checkpoint"
    assert out["checkpoint_id"] == "ckpt-001"


def test_cli_missing_checkpoint_returns_error(eden, capsys):
    code = main(["--eden-root", str(eden), "push_checkpoint", "--checkpoint-file",
                 str(eden / "missing.json")])
    assert code == 1
    assert "error" in json.loads(capsys.readouterr().err)


def test_cli_sync_status(eden, capsys):
    code = main(["--eden-root", str(eden), "sync_status"])
    assert code == 0
    assert json.loads(capsys.readouterr().out)["action"] == "sync_status"


def test_cli_failed_push_exits_nonzero_but_still_prints_result(eden, dcr, capsys):
    dcr.reply = (500, {}, b"disk full")
    path = write_checkpoint(eden)
    code = main(["--eden-root", str(eden), "--endpoint", dcr.url,
                 "push_checkpoint", "--checkpoint-file", str(path)])
    assert code == 1
    assert json.loads(capsys.readouterr().out)["status"] == "push_failed"


def test_cli_unwritable_output_returns_error(eden, capsys):
    write_checkpoint(eden)
    code = main(["--eden-root", str(eden), "pull_weights", "--output", str(eden)])
    assert code == 1
    assert "error" in json.loads(capsys.readouterr().err)
