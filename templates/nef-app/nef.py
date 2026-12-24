#!/usr/bin/env python3
"""nef: New Eden Framework app tool. Python standard library only.

Scaffolds an app from the template next to this file, then runs its SDLC:
goal posts, stories, sprints, red/green test records, verification, CI and
release packaging. Every SDLC change is one exclisp event appended to
sdlc/lineage.jsonl. Events are hash-chained, so `verify` detects any rewrite.

Run `python3 nef.py -h` (or `py nef.py -h` on Windows) for commands.
"""
from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys
import tomllib

TOOL_VERSION = "1.0.0"
NEF_FLOOR = (6, 7, 14)  # NE-VER-001, NE-HOST-001: NEF 6.7.14 or later
LINEAGE = "sdlc/lineage.jsonl"
STATES = ("todo", "doing", "review", "done")
MOVES = {("todo", "doing"), ("doing", "review"), ("review", "doing"), ("review", "done")}
ID_RE = re.compile(r"^[A-Za-z][A-Za-z0-9_]{0,31}$")
NAME_RE = re.compile(r"^[a-z][a-z0-9_-]{0,63}$")
EXCLISP_RE = re.compile(r"^\.\.:: \|(\w+)\| \( AS / \. \\ IS \) \|(\w+)\| ::\.\. \.$")
PLACEHOLDER_RE = re.compile(r"@@[A-Z_]+@@")
FLOAT_RE = re.compile(r"\b(f32|f64)\b")
FILL_MARK = "[fill in]"
POSTS_MARK = "<!-- nef:posts -->"
SKELETON = pathlib.Path(__file__).resolve().parent / "skeleton"


class NefError(Exception):
    pass


# ---------------------------------------------------------------- primitives

def now() -> str:
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def canon(obj) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def sha(obj) -> str:
    return hashlib.sha256(canon(obj).encode("utf-8")).hexdigest()


def exclisp(this: str, that: str) -> str:
    s = f"..:: |{this}| ( AS / . \\ IS ) |{that}| ::.. ."
    if not EXCLISP_RE.match(s):
        raise NefError(f"invalid exclisp event: {s}")
    return s


def parse_version(text: str) -> tuple[int, int, int]:
    parts = text.strip().split(".")
    if len(parts) != 3 or not all(re.fullmatch(r"[0-9]{1,5}", p) for p in parts):
        raise NefError(f"bad NEF version {text!r}: want major.minor.patch")
    v = tuple(int(p) for p in parts)
    if any(x > 0xFFFF for x in v):
        raise NefError(f"bad NEF version {text!r}: each part must fit in 16 bits")
    return v  # type: ignore[return-value]


def fmt_version(v) -> str:
    return ".".join(str(x) for x in v)


def check_id(kind: str, value: str) -> str:
    if not ID_RE.match(value):
        raise NefError(f"bad {kind} id {value!r}: letters, digits and _ only, starting with a letter")
    return value


# ------------------------------------------------------------------ lineage

def read_events(root: pathlib.Path) -> list[dict]:
    p = root / LINEAGE
    if not p.exists():
        return []
    return [json.loads(line) for line in p.read_text(encoding="utf-8").splitlines() if line.strip()]


def check_chain(events: list[dict]) -> str | None:
    prev = None
    for n, ev in enumerate(events, 1):
        body = {k: v for k, v in ev.items() if k != "event_sha256"}
        if ev.get("seq") != n:
            raise NefError(f"lineage: seq {ev.get('seq')} found at line {n}")
        if ev.get("prev_event_sha256") != prev:
            raise NefError(f"lineage: chain broken at seq {n}")
        if sha(body) != ev.get("event_sha256"):
            raise NefError(f"lineage: hash mismatch at seq {n} (event was edited)")
        if not EXCLISP_RE.match(ev.get("exclisp", "")):
            raise NefError(f"lineage: invalid exclisp at seq {n}")
        prev = ev["event_sha256"]
    return prev


def _story(state: dict, sid: str) -> dict:
    if sid not in state["stories"]:
        raise NefError(f"unknown story {sid}")
    return state["stories"][sid]


def fold(events: list[dict]) -> dict:
    """Replay events into state. Raises NefError on any transition the rules forbid."""
    st: dict = {"app": None, "posts": {}, "stories": {}, "sprints": {}}
    for ev in events:
        kind, d, seq = ev["kind"], ev["data"], ev["seq"]
        if seq == 1 and kind != "genesis":
            raise NefError("lineage: first event must be genesis")
        if kind == "genesis":
            if seq != 1:
                raise NefError("lineage: genesis must be the first event")
            st["app"] = d
        elif kind == "post":
            if d["id"] in st["posts"]:
                raise NefError(f"goal post {d['id']} is already placed; posts never move")
            st["posts"][d["id"]] = d["text"]
        elif kind == "story_add":
            if d["id"] in st["stories"]:
                raise NefError(f"story {d['id']} already exists")
            st["stories"][d["id"]] = dict(d, state="todo", red=None, green=None)
        elif kind == "story_move":
            s = _story(st, d["id"])
            if (s["state"], d["to"]) not in MOVES:
                raise NefError(f"story {d['id']}: {s['state']} -> {d['to']} is not allowed")
            if d["to"] == "done":
                if not s["accept"]:
                    raise NefError(f"story {d['id']}: no acceptance criteria")
                if not (s["red"] and s["green"] and s["red"]["seq"] < s["green"]["seq"]):
                    raise NefError(f"story {d['id']}: done needs a red run, then a green run")
            if (s["state"], d["to"]) == ("review", "doing"):
                s["green"] = None  # rework: the story needs a new green run
            s["state"] = d["to"]
        elif kind == "test_red":
            s = _story(st, d["id"])
            if s["state"] != "doing":
                raise NefError(f"story {d['id']}: red runs are recorded while the story is in doing")
            if s["green"]:
                raise NefError(f"story {d['id']}: already green")
            if d["rc"] == 0:
                raise NefError(f"story {d['id']}: the red run passed; a red run must fail")
            s["red"] = dict(d, seq=seq)
        elif kind == "test_green":
            s = _story(st, d["id"])
            if s["state"] not in ("doing", "review"):
                raise NefError(f"story {d['id']}: green runs are recorded in doing or review")
            if not s["red"]:
                raise NefError(f"story {d['id']}: no red run recorded; write the test failing first")
            if d["rc"] != 0 or d["passed"] < 1:
                raise NefError(f"story {d['id']}: the green run must pass at least one test")
            if d["test_files_sha256"] != s["red"]["test_files_sha256"]:
                raise NefError(f"story {d['id']}: test files changed since the red run; record a new red run")
            s["green"] = dict(d, seq=seq)
        elif kind == "sprint_open":
            if d["id"] in st["sprints"]:
                raise NefError(f"sprint {d['id']} already exists")
            if any(sp["open"] for sp in st["sprints"].values()):
                raise NefError("another sprint is open; close it first")
            for sid in d["stories"]:
                _story(st, sid)
            st["sprints"][d["id"]] = dict(d, open=True)
        elif kind == "sprint_close":
            sp = st["sprints"].get(d["id"])
            if not sp or not sp["open"]:
                raise NefError(f"sprint {d['id']} is not open")
            sp["open"] = False
            sp["closed"] = d
        else:
            raise NefError(f"lineage: unknown event kind {kind!r} at seq {seq}")
    return st


class _Lock:
    def __init__(self, root: pathlib.Path):
        self.path = root / "sdlc" / ".lock"

    def __enter__(self):
        self.path.parent.mkdir(parents=True, exist_ok=True)
        self.f = open(self.path, "a")
        try:
            import fcntl
            fcntl.flock(self.f, fcntl.LOCK_EX)
        except ImportError:  # Windows: single writer assumed
            pass
        return self

    def __exit__(self, *exc):
        self.f.close()


def append_event(root: pathlib.Path, kind: str, data: dict, this: str, that: str) -> dict:
    with _Lock(root):
        events = read_events(root)
        head = check_chain(events)
        ev = {"seq": len(events) + 1, "ts": now(), "kind": kind, "data": data,
              "this": this, "that": that, "exclisp": exclisp(this, that),
              "prev_event_sha256": head}
        fold(events + [ev])  # refuse anything the rules forbid before writing
        ev["event_sha256"] = sha(ev)
        p = root / LINEAGE
        p.parent.mkdir(parents=True, exist_ok=True)
        with open(p, "a", encoding="utf-8", newline="\n") as f:
            f.write(canon(ev) + "\n")
            f.flush()
            os.fsync(f.fileno())
    return ev


# ---------------------------------------------------------------- app files

def find_root(start: pathlib.Path) -> pathlib.Path:
    env = os.environ.get("NEF_ROOT")
    if env:
        return pathlib.Path(env).resolve()
    for d in [start, *start.parents]:
        if (d / "nef.toml").is_file():
            return d
    raise NefError("no nef.toml found here or above; run inside an app or pass --root")


def load_toml(path: pathlib.Path) -> dict:
    with open(path, "rb") as f:
        return tomllib.load(f)


def files_with(root: pathlib.Path, needle: str) -> list[pathlib.Path]:
    out = []
    for sub in ("tests", "src"):
        for p in sorted((root / sub).rglob("*.rs")):
            if needle in p.read_text(encoding="utf-8"):
                out.append(p)
    return out


def files_sha256(root: pathlib.Path, paths: list[pathlib.Path]) -> str:
    h = hashlib.sha256()
    for p in paths:
        h.update(p.relative_to(root).as_posix().encode() + b"\0")
        h.update(hashlib.sha256(p.read_bytes()).hexdigest().encode() + b"\n")
    return h.hexdigest()


def run(cmd: list[str], root: pathlib.Path) -> tuple[int, str]:
    r = subprocess.run(cmd, cwd=root, capture_output=True, text=True, encoding="utf-8", errors="replace")
    return r.returncode, r.stdout + r.stderr


def run_tests(root: pathlib.Path, test_filter: str) -> tuple[int, str]:
    return run(["cargo", "test", "--locked", "--color", "never", test_filter], root)


def passed_count(output: str) -> int:
    return sum(int(n) for n in re.findall(r"test result: \w+\. (\d+) passed", output))


# --------------------------------------------------------------- scaffolding

def substitute(text: str, values: dict[str, str]) -> str:
    for k, v in values.items():
        text = text.replace(f"@@{k}@@", v)
    return text


def cmd_new(args) -> int:
    if not SKELETON.is_dir():
        raise NefError("an app's own nef.py cannot scaffold: run templates/nef-app/nef.py new in the Eden repository")
    name = args.name
    if not NAME_RE.match(name):
        raise NefError(f"bad app name {name!r}: lowercase letters, digits, - and _, starting with a letter")
    nef = parse_version(args.nef)
    if nef < NEF_FLOOR:
        raise NefError(f"NEF {args.nef} is below the floor {fmt_version(NEF_FLOOR)}")
    root = (pathlib.Path(args.dest) / name).resolve()
    if root.exists() and any(root.iterdir()):
        raise NefError(f"{root} exists and is not empty")
    values = {
        "NAME": name, "CRATE": name, "CRATE_IDENT": name.replace("-", "_"),
        "TOKEN": re.sub(r"\W", "_", name), "DATE": datetime.date.today().isoformat(),
        "NEF_MIN": fmt_version(NEF_FLOOR), "NEF_TARGET": fmt_version(nef),
        "NEF_MAJOR": str(nef[0]), "NEF_MINOR": str(nef[1]), "NEF_PATCH": str(nef[2]),
        "TOOL_VERSION": TOOL_VERSION,
    }
    shutil.copytree(SKELETON, root, dirs_exist_ok=True)
    for p in sorted(root.rglob("*")):
        if p.is_file():
            text = substitute(p.read_text(encoding="utf-8"), values)
            left = PLACEHOLDER_RE.findall(text)
            if left:
                raise NefError(f"unfilled placeholder {left[0]} in {p.relative_to(root)}")
            p.write_text(text, encoding="utf-8", newline="\n")
    tools = root / "tools"
    tools.mkdir(exist_ok=True)
    shutil.copy2(pathlib.Path(__file__).resolve(), tools / "nef.py")
    append_event(root, "genesis",
                 {"name": name, "nef_target": fmt_version(nef), "nef_floor": fmt_version(NEF_FLOOR),
                  "tool_version": TOOL_VERSION},
                 "GENESIS", "APP_" + values["TOKEN"])
    if shutil.which("cargo"):
        rc, out = run(["cargo", "generate-lockfile", "--offline"], root)
        if rc != 0:
            raise NefError("cargo generate-lockfile failed:\n" + out)
    else:
        print("warning: cargo not found; run `cargo generate-lockfile` before the first build")
    if args.git:
        rc, out = run(["git", "init", "-q", "-b", "main"], root)
        if rc != 0:
            raise NefError("git init failed:\n" + out)
    print(f"created {root}")
    print("next: cd into it, fill docs/PLAN.md and docs/DESIGN.md, then `python3 tools/nef.py ci`")
    return 0


# ---------------------------------------------------------------- SDLC verbs

def cmd_post(args) -> int:
    root = args.root
    pid = check_id("post", args.id)
    text = " ".join(args.text.split())
    if not text:
        raise NefError("goal post text is empty")
    plan = root / "docs" / "PLAN.md"
    body = plan.read_text(encoding="utf-8")
    if POSTS_MARK not in body:
        raise NefError(f"docs/PLAN.md has no {POSTS_MARK} marker")
    append_event(root, "post", {"id": pid, "text": text}, f"{pid}_open", f"{pid}_placed")
    plan.write_text(body.replace(POSTS_MARK, f"{POSTS_MARK}\n- {pid}: {text}", 1), encoding="utf-8", newline="\n")
    print(f"placed {pid}")
    return 0


def cmd_story_add(args) -> int:
    sid = check_id("story", args.id)
    data = {"id": sid, "title": args.title, "accept": args.accept, "req": args.req,
            "test": args.test, "points": args.points}
    if not args.accept:
        raise NefError("give at least one --accept criterion")
    append_event(args.root, "story_add", data, f"{sid}_new", f"{sid}_todo")
    print(f"added {sid} (todo)")
    return 0


def cmd_story_move(args) -> int:
    root, sid, to = args.root, args.id, args.state
    st = fold(read_events(root))
    s = _story(st, sid)
    if (s["state"], to) not in MOVES:
        raise NefError(f"story {sid}: {s['state']} -> {to} is not allowed")
    if to == "done":
        missing = [r for r in s["req"] if not re.search(rf"\b{re.escape(r)}\b", (root / "docs" / "TEST_PLAN.md").read_text(encoding="utf-8"))]
        if missing:
            raise NefError(f"story {sid}: requirement(s) {', '.join(missing)} not in docs/TEST_PLAN.md")
    append_event(root, "story_move", {"id": sid, "to": to}, f"{sid}_{s['state']}", f"{sid}_{to}")
    print(f"{sid}: {s['state']} -> {to}")
    return 0


def cmd_test(args) -> int:
    root, sid, phase = args.root, args.id, args.phase
    s = _story(fold(read_events(root)), sid)
    files = files_with(root, s["test"])
    if not files:
        raise NefError(f"story {sid}: no file under tests/ or src/ contains its test name {s['test']!r}")
    rc, out = run_tests(root, s["test"])
    data = {"id": sid, "rc": rc, "passed": passed_count(out), "cmd": f"cargo test --locked {s['test']}",
            "output_sha256": hashlib.sha256(out.encode()).hexdigest(),
            "test_files": [p.relative_to(root).as_posix() for p in files],
            "test_files_sha256": files_sha256(root, files)}
    prev = f"{sid}_{s['state']}" if phase == "red" else f"{sid}_red"
    append_event(root, f"test_{phase}", data, prev, f"{sid}_{phase}")
    print(f"{sid}: {phase} recorded (rc {rc}, {data['passed']} passed)")
    return 0


def cmd_sprint_open(args) -> int:
    spid = check_id("sprint", args.id)
    stories = [s for s in args.stories.split(",") if s]
    append_event(args.root, "sprint_open", {"id": spid, "goal": args.goal, "stories": stories},
                 f"{spid}_planned", f"{spid}_open")
    print(f"opened {spid}")
    return 0


def cmd_sprint_close(args) -> int:
    st = fold(read_events(args.root))
    sp = st["sprints"].get(args.id)
    if not sp:
        raise NefError(f"unknown sprint {args.id}")
    pts = [(st["stories"][s]["points"], st["stories"][s]["state"] == "done") for s in sp["stories"]]
    data = {"id": args.id, "points_total": sum(p for p, _ in pts),
            "points_done": sum(p for p, d in pts if d)}
    append_event(args.root, "sprint_close", data, f"{args.id}_open", f"{args.id}_closed")
    print(f"closed {args.id}: {data['points_done']}/{data['points_total']} points done")
    return 0


def cmd_status(args) -> int:
    st = fold(read_events(args.root))
    print(f"app: {st['app']['name']}  NEF {st['app']['nef_target']}")
    print("goal posts:" if st["posts"] else "goal posts: none placed")
    for pid, text in st["posts"].items():
        print(f"  {pid}: {text}")
    for spid, sp in st["sprints"].items():
        pts = [(st["stories"][s]["points"], st["stories"][s]["state"] == "done") for s in sp["stories"]]
        done, total = sum(p for p, d in pts if d), sum(p for p, _ in pts)
        print(f"sprint {spid} [{'open' if sp['open'] else 'closed'}] {done}/{total} points: {sp['goal']}")
    for state in STATES:
        ids = [f"{sid}({s['points']})" for sid, s in st["stories"].items() if s["state"] == state]
        print(f"{state:>6}: {' '.join(ids) or '-'}")
    return 0


# ------------------------------------------------------------- verification

def verify(root: pathlib.Path, strict: bool = False) -> list[str]:
    problems: list[str] = []
    events = read_events(root)
    try:
        check_chain(events)
        st = fold(events)
    except NefError as e:
        return [str(e)]
    if not events:
        return ["lineage: empty; scaffold with `nef new`"]
    rc, committed = run(["git", "show", f"HEAD:./{LINEAGE}"], root) if shutil.which("git") else (1, "")
    if rc == 0:
        old = [line for line in committed.splitlines() if line.strip()]
        new = [canon(ev) for ev in events]
        if [canon(json.loads(line)) for line in old] != new[:len(old)]:
            problems.append(f"lineage: events committed at git HEAD are missing or changed ({len(old)} committed, {len(new)} now)")
    plan = (root / "docs" / "PLAN.md").read_text(encoding="utf-8")
    for pid, text in st["posts"].items():
        if f"- {pid}: {text}" not in plan.splitlines():
            problems.append(f"goal post {pid} was moved or removed in docs/PLAN.md")
    test_plan = (root / "docs" / "TEST_PLAN.md").read_text(encoding="utf-8")
    for sid, s in st["stories"].items():
        if s["state"] == "done":
            for r in s["req"]:
                if not re.search(rf"\b{re.escape(r)}\b", test_plan):
                    problems.append(f"story {sid}: requirement {r} not in docs/TEST_PLAN.md")
    cfg = load_toml(root / "nef.toml")
    try:
        target = parse_version(cfg["nef"]["target"])
        if target < NEF_FLOOR:
            problems.append(f"nef.toml: NEF target {cfg['nef']['target']} is below {fmt_version(NEF_FLOOR)} (NE-VER-001)")
        m = re.search(r"NEF_TARGET: NefVersion = NefVersion::new\((\d+), (\d+), (\d+)\)",
                      (root / "src" / "lib.rs").read_text(encoding="utf-8"))
        if not m or tuple(int(x) for x in m.groups()) != target:
            problems.append(f"src/lib.rs: NEF_TARGET does not match nef.toml target {cfg['nef']['target']}")
    except (KeyError, NefError) as e:
        problems.append(f"nef.toml: {e}")
    cargo = load_toml(root / "Cargo.toml")
    for table in ("dependencies", "dev-dependencies", "build-dependencies"):
        if cargo.get(table):
            problems.append(f"Cargo.toml: [{table}] is not empty; third-party crates are not allowed (NE-SEC-002)")
    lock = root / "Cargo.lock"
    if not lock.exists():
        problems.append("Cargo.lock missing; run `cargo generate-lockfile`")
    elif len(load_toml(lock).get("package", [])) != 1:
        problems.append("Cargo.lock lists packages other than the app (NE-SEC-002)")
    for p in sorted([*(root / "src").rglob("*.rs"), *(root / "tests").rglob("*.rs")]):
        for n, line in enumerate(p.read_text(encoding="utf-8").splitlines(), 1):
            code = line.split("//", 1)[0]
            if FLOAT_RE.search(code):
                problems.append(f"{p.relative_to(root).as_posix()}:{n}: floating-point type (NE-INT-001)")
    if not (root / "EXCEPTIONS.md").is_file():
        problems.append("EXCEPTIONS.md missing")
    if strict:
        for p in sorted((root / "docs").glob("*.md")):
            if FILL_MARK in p.read_text(encoding="utf-8"):
                problems.append(f"{p.relative_to(root).as_posix()}: still has {FILL_MARK} sections")
        if not st["posts"]:
            problems.append("no goal post placed; place one with `nef post` before release")
        open_work = [sid for sid, s in st["stories"].items() if s["state"] in ("doing", "review")]
        if open_work:
            problems.append(f"stories still in progress: {', '.join(open_work)}")
    return problems


def cmd_verify(args) -> int:
    problems = verify(args.root, strict=args.strict)
    for p in problems:
        print(f"FAIL {p}")
    if problems:
        return 1
    print(f"verify ok ({len(read_events(args.root))} events{', strict' if args.strict else ''})")
    return 0


def _step(root: pathlib.Path, cmd: list[str]) -> None:
    print("$ " + " ".join(cmd), flush=True)
    r = subprocess.run(cmd, cwd=root)
    if r.returncode != 0:
        raise NefError(f"step failed (rc {r.returncode}): {' '.join(cmd)}")


def cmd_ci(args) -> int:
    if cmd_verify(argparse.Namespace(root=args.root, strict=False)) != 0:
        return 1
    _step(args.root, ["cargo", "test", "--locked"])
    _step(args.root, ["cargo", "build", "--release", "--locked"])
    print("ci ok")
    return 0


def cmd_package(args) -> int:
    root = args.root
    cargo = load_toml(root / "Cargo.toml")["package"]
    name, version = cargo["name"], cargo["version"]
    if args.tag and args.tag != f"v{version}":
        raise NefError(f"tag {args.tag} does not match Cargo.toml version v{version}")
    if cmd_verify(argparse.Namespace(root=root, strict=True)) != 0:
        return 1
    _step(root, ["cargo", "test", "--locked"])
    _step(root, ["cargo", "build", "--release", "--locked"])
    exe = ".exe" if os.name == "nt" else ""
    target = f"{sys.platform}-{platform.machine().lower()}"
    dist = root / "dist"
    shutil.rmtree(dist, ignore_errors=True)
    dist.mkdir()
    artifact = f"{name}-{version}-{target}{exe}"
    shutil.copy2(root / "target" / "release" / f"{name}{exe}", dist / artifact)
    digest = hashlib.sha256((dist / artifact).read_bytes()).hexdigest()
    (dist / "SHA256SUMS").write_text(f"{digest}  {artifact}\n", encoding="utf-8", newline="\n")
    events = read_events(root)
    st = fold(events)
    rc, commit = run(["git", "rev-parse", "HEAD"], root) if shutil.which("git") else (1, "")
    release = {"name": name, "version": version, "tag": args.tag or f"v{version}",
               "artifact": artifact, "sha256": digest, "built_at": now(),
               "nef_target": load_toml(root / "nef.toml")["nef"]["target"], "git_commit": commit.strip() if rc == 0 else None,
               "lineage_seq": len(events), "lineage_head_sha256": events[-1]["event_sha256"],
               "stories_done": sorted(s for s, v in st["stories"].items() if v["state"] == "done"),
               "goal_posts": st["posts"]}
    (dist / "RELEASE.json").write_text(json.dumps(release, indent=2) + "\n", encoding="utf-8", newline="\n")
    notes = [f"# {name} {release['tag']}", "",
             f"- NEF target: {release['nef_target']}", f"- Artifact: `{artifact}`",
             f"- sha256: `{digest}`", f"- Lineage: seq {release['lineage_seq']}, head `{release['lineage_head_sha256']}`",
             f"- Stories done: {', '.join(release['stories_done']) or 'none'}", ""]
    (dist / "RELEASE.md").write_text("\n".join(notes), encoding="utf-8", newline="\n")
    print(f"packaged {artifact} sha256 {digest}")
    return 0


# ---------------------------------------------------------------------- CLI

def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(prog="nef", description=__doc__.split("\n\n")[0])
    ap.add_argument("--root", help="app root (default: nearest nef.toml)")
    sub = ap.add_subparsers(dest="cmd", required=True)

    p = sub.add_parser("new", help="scaffold a new app")
    p.add_argument("name")
    p.add_argument("--dest", default=".")
    p.add_argument("--nef", default=fmt_version(NEF_FLOOR), help="NEF target version (>= 6.7.14)")
    p.add_argument("--git", action="store_true", help="also run git init -b main")
    p.set_defaults(fn=cmd_new, needs_root=False)

    p = sub.add_parser("post", help="place an immutable goal post")
    p.add_argument("id")
    p.add_argument("text")
    p.set_defaults(fn=cmd_post)

    story = sub.add_parser("story", help="add or move a story").add_subparsers(dest="story_cmd", required=True)
    p = story.add_parser("add")
    p.add_argument("id")
    p.add_argument("title")
    p.add_argument("--accept", action="append", default=[], help="acceptance criterion (repeat)")
    p.add_argument("--req", action="append", default=[], help="requirement id it traces to (repeat)")
    p.add_argument("--test", required=True, help="cargo test name that proves the story")
    p.add_argument("--points", type=int, default=1)
    p.set_defaults(fn=cmd_story_add)
    p = story.add_parser("move")
    p.add_argument("id")
    p.add_argument("state", choices=STATES[1:])
    p.set_defaults(fn=cmd_story_move)

    sprint = sub.add_parser("sprint", help="open or close a sprint").add_subparsers(dest="sprint_cmd", required=True)
    p = sprint.add_parser("open")
    p.add_argument("id")
    p.add_argument("goal")
    p.add_argument("--stories", required=True, help="comma-separated story ids")
    p.set_defaults(fn=cmd_sprint_open)
    p = sprint.add_parser("close")
    p.add_argument("id")
    p.set_defaults(fn=cmd_sprint_close)

    p = sub.add_parser("test", help="run a story's test and record it as red or green")
    p.add_argument("phase", choices=("red", "green"))
    p.add_argument("id")
    p.set_defaults(fn=cmd_test)

    p = sub.add_parser("status", help="show goal posts, sprints and the board")
    p.set_defaults(fn=cmd_status)
    p = sub.add_parser("verify", help="check lineage, rules and docs")
    p.add_argument("--strict", action="store_true", help="release gate: no [fill in] docs, posts placed, no open work")
    p.set_defaults(fn=cmd_verify)
    p = sub.add_parser("ci", help="verify, cargo test, release build")
    p.set_defaults(fn=cmd_ci)
    p = sub.add_parser("package", help="strict verify, test, build, write dist/ for release")
    p.add_argument("--tag", help="release tag, must equal v<Cargo.toml version>")
    p.set_defaults(fn=cmd_package)
    return ap


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        if getattr(args, "needs_root", True):
            args.root = pathlib.Path(args.root).resolve() if args.root else find_root(pathlib.Path.cwd())
        return args.fn(args)
    except NefError as e:
        print(f"nef: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
