"""Tests for nef.py. Standard library only: python3 -m unittest -v test_nef.py"""
import contextlib
import hashlib
import importlib.util
import io
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("nef", HERE / "nef.py")
nef = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(nef)

HAVE_CARGO = shutil.which("cargo") is not None
GREEN_OUT = "running 2 tests\ntest result: ok. 2 passed; 0 failed; 0 ignored\n"
RED_OUT = "error[E0425]: cannot find function `double`\n"


def call(*argv) -> tuple[int, str]:
    out = io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
        rc = nef.main([str(a) for a in argv])
    return rc, out.getvalue()


class AppCase(unittest.TestCase):
    """Each test gets a fresh scaffolded app in a temp dir."""

    def setUp(self):
        self.tmp = pathlib.Path(tempfile.mkdtemp(prefix="nef-test-"))
        rc, out = call("new", "demo-app", "--dest", self.tmp)
        self.assertEqual(rc, 0, out)
        self.root = self.tmp / "demo-app"
        self._real_run_tests = nef.run_tests

    def tearDown(self):
        nef.run_tests = self._real_run_tests
        shutil.rmtree(self.tmp, ignore_errors=True)

    def nef(self, *argv):
        return call("--root", self.root, *argv)

    def ok(self, *argv):
        rc, out = self.nef(*argv)
        self.assertEqual(rc, 0, out)
        return out

    def fails(self, needle, *argv):
        rc, out = self.nef(*argv)
        self.assertEqual(rc, 1, out)
        self.assertIn(needle, out)

    def fake_tests(self, rc, out):
        nef.run_tests = lambda root, test_filter: (rc, out)

    def add_story(self, sid="S001", req="REQ-001"):
        self.ok("story", "add", sid, "double a number", "--accept", "double(2) == 4",
                "--req", req, "--test", f"{sid.lower()}_", "--points", "3")
        (self.root / "tests" / f"{sid.lower()}.rs").write_text(
            f"#[test]\nfn {sid.lower()}_doubles() {{ assert_eq!(demo_app::double(2), 4); }}\n")


class Primitives(unittest.TestCase):
    def test_exclisp_form(self):
        self.assertEqual(nef.exclisp("A_1", "B"), "..:: |A_1| ( AS / . \\ IS ) |B| ::.. .")
        with self.assertRaises(nef.NefError):
            nef.exclisp("A-1", "B")  # hyphen is outside \w

    def test_versions(self):
        self.assertEqual(nef.parse_version("6.7.14"), (6, 7, 14))
        self.assertLess(nef.parse_version("6.7.13"), nef.NEF_FLOOR)
        self.assertLess(nef.parse_version("6.7.15"), nef.parse_version("6.8.0"))
        for bad in ("6.7", "6.7.14.1", "6.7.x", "65536.0.0", "6.7.-1"):
            with self.assertRaises(nef.NefError):
                nef.parse_version(bad)


class Scaffold(AppCase):
    def test_placeholders_filled_and_actions_expressions_kept(self):
        for p in self.root.rglob("*"):
            if p.is_file() and ".git" not in p.parts:
                self.assertNotRegex(p.read_text(encoding="utf-8", errors="replace"), r"@@[A-Z_]+@@", p)
        release = (self.root / ".github" / "workflows" / "release.yml").read_text()
        self.assertIn("\n  workflow_dispatch:\n", release)
        self.assertIn("github.ref_name == github.event.repository.default_branch", release)
        self.assertIn('--target "$GITHUB_SHA"', release)
        self.assertIn("${{ github.token }}", release)
        self.assertTrue((self.root / "tools" / "nef.py").is_file())
        events = nef.read_events(self.root)
        self.assertEqual([e["kind"] for e in events], ["genesis"])
        self.assertEqual(events[0]["exclisp"], "..:: |GENESIS| ( AS / . \\ IS ) |APP_demo_app| ::.. .")

    def test_refuses_low_nef_bad_name_and_nonempty_dest(self):
        self.assertEqual(call("new", "x", "--dest", self.tmp, "--nef", "6.7.13")[0], 1)
        self.assertEqual(call("new", "Bad Name", "--dest", self.tmp)[0], 1)
        self.assertEqual(call("new", "demo-app", "--dest", self.tmp)[0], 1)

    def test_app_local_tool_says_new_needs_the_template(self):
        r = subprocess.run([sys.executable, str(self.root / "tools" / "nef.py"), "new", "other-app",
                            "--dest", str(self.tmp)], capture_output=True, text=True)
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertNotIn("Traceback", r.stderr)
        self.assertIn("templates/nef-app/nef.py", r.stdout + r.stderr)
        self.assertFalse((self.tmp / "other-app").exists())


@unittest.skipUnless(os.name != "nt" and all(map(shutil.which, ("bash", "git", "jq"))), "needs bash, git, jq")
class PublishStep(AppCase):
    """Runs the publish step of release.yml against a bare origin, with a stub gh."""

    def git(self, *argv) -> str:
        return subprocess.run(
            ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid",
             "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", *argv],
            cwd=self.work, check=True, capture_output=True, text=True).stdout.strip()

    def setUp(self):
        super().setUp()
        self.work = self.tmp / "work"
        self.work.mkdir()
        self.git("init", "-q", "--bare", str(self.tmp / "origin.git"))
        self.git("init", "-q")
        self.git("remote", "add", "origin", str(self.tmp / "origin.git"))
        self.git("commit", "-q", "--allow-empty", "-m", "one")
        self.old = self.git("rev-parse", "HEAD")
        self.git("commit", "-q", "--allow-empty", "-m", "two")
        self.head = self.git("rev-parse", "HEAD")
        self.git("push", "-q", "origin", "HEAD:refs/heads/main")
        dist = self.work / "dist"
        dist.mkdir()
        (dist / "RELEASE.json").write_text(json.dumps({"tag": "v0.1.0", "git_commit": self.head}))
        (dist / "RELEASE.md").write_text("notes\n")
        bin_dir = self.tmp / "bin"
        bin_dir.mkdir()
        self.gh_log = self.tmp / "gh.log"
        (bin_dir / "gh").write_text(f'#!/bin/sh\necho "$@" >> "{self.gh_log}"\n')
        (bin_dir / "gh").chmod(0o755)
        self.env = dict(os.environ, PATH=f"{bin_dir}{os.pathsep}{os.environ['PATH']}", GITHUB_SHA=self.head)

    def tag(self, commit, *flags):
        self.git("tag", *flags, "v0.1.0", commit)
        self.git("push", "-qf", "origin", "refs/tags/v0.1.0")

    def publish(self):
        text = (self.root / ".github" / "workflows" / "release.yml").read_text()
        step = text.split("- name: publish GitHub release\n", 1)[1].split("run: |\n", 1)[1]
        script = step.split("\n        env:\n", 1)[0]
        script = "\n".join(line[10:] for line in script.splitlines())
        return subprocess.run(["bash", "-e", "-c", script], cwd=self.work, env=self.env,
                              capture_output=True, text=True)

    def published(self):
        r = self.publish()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("release create v0.1.0", self.gh_log.read_text())

    def test_publishes_when_the_tag_does_not_exist(self):
        self.published()

    def test_publishes_when_a_lightweight_tag_names_the_packaged_commit(self):
        self.tag(self.head)
        self.published()

    def test_publishes_when_an_annotated_tag_names_the_packaged_commit(self):
        self.tag(self.head, "-a", "-m", "v0.1.0")
        self.published()

    def test_refuses_a_tag_on_another_commit(self):
        for flags in ((), ("-a", "-m", "v0.1.0")):
            with self.subTest(annotated=bool(flags)):
                self.tag(self.old, "-f", *flags)
                r = self.publish()
                self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
                self.assertFalse(self.gh_log.exists(), "gh was called")
                self.git("push", "-q", "origin", ":refs/tags/v0.1.0")

    def test_refuses_when_origin_cannot_be_read(self):
        self.git("remote", "set-url", "origin", str(self.tmp / "missing.git"))
        r = self.publish()
        self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertFalse(self.gh_log.exists(), "gh was called")


@unittest.skipUnless(HAVE_CARGO, "cargo not installed")
class Rules(AppCase):
    def test_fresh_app_verifies(self):
        self.assertIn("verify ok", self.ok("verify"))

    def test_lineage_edit_and_deletion_detected(self):
        self.ok("post", "P001", "first post")
        lineage = self.root / "sdlc" / "lineage.jsonl"
        lines = lineage.read_text().splitlines()
        ev = json.loads(lines[1])
        ev["data"]["text"] = "moved post"
        lineage.write_text("\n".join([lines[0], json.dumps(ev)]) + "\n")
        self.fails("hash mismatch", "verify")
        lineage.write_text(lines[1] + "\n")
        self.fails("seq", "verify")

    def test_tail_removal_caught_only_once_committed(self):
        self.ok("post", "P001", "first post")
        lineage = self.root / "sdlc" / "lineage.jsonl"
        plan = self.root / "docs" / "PLAN.md"
        lines, plan_text = lineage.read_text(), plan.read_text()
        lineage.write_text(lines.splitlines()[0] + "\n")
        plan.write_text(plan_text.replace("- P001: first post\n", ""))
        self.ok("verify")  # documented limit: uncommitted tail events can be dropped
        lineage.write_text(lines)
        plan.write_text(plan_text)
        git = ["git", "-c", "user.name=nef-test", "-c", "user.email=nef-test@example.invalid",
               "-c", "commit.gpgsign=false"]
        subprocess.run(["git", "init", "-q", "-b", "main"], cwd=self.root, check=True)
        subprocess.run(git + ["add", "-A"], cwd=self.root, check=True)
        subprocess.run(git + ["commit", "-q", "-m", "baseline"], cwd=self.root, check=True)
        lineage.write_text(lines.splitlines()[0] + "\n")
        plan.write_text(plan_text.replace("- P001: first post\n", ""))
        self.fails("events committed at git HEAD are missing", "verify")

    def test_nef_target_must_match_source(self):
        lib = self.root / "src" / "lib.rs"
        lib.write_text(lib.read_text().replace("NefVersion::new(6, 7, 14);\n\nimpl", "NefVersion::new(6, 8, 0);\n\nimpl"))
        self.fails("NEF_TARGET does not match nef.toml", "verify")

    def test_rework_after_review_needs_new_red_and_green(self):
        self.add_story()
        self.ok("story", "move", "S001", "doing")
        self.fake_tests(101, RED_OUT)
        self.ok("test", "red", "S001")
        self.fake_tests(0, GREEN_OUT)
        self.ok("test", "green", "S001")
        self.ok("story", "move", "S001", "review")
        self.ok("story", "move", "S001", "doing")  # reviewer found a gap
        test_file = self.root / "tests" / "s001.rs"
        test_file.write_text(test_file.read_text() + "#[test]\nfn s001_zero() { assert_eq!(demo_app::double(0), 0); }\n")
        self.fails("test files changed", "test", "green", "S001")
        self.fake_tests(101, RED_OUT)
        self.ok("test", "red", "S001")
        self.fake_tests(0, GREEN_OUT)
        self.ok("test", "green", "S001")
        self.ok("story", "move", "S001", "review")

    def test_red_before_green_on_same_test_files(self):
        self.add_story()
        self.ok("story", "move", "S001", "doing")
        self.fake_tests(0, GREEN_OUT)
        self.fails("no red run recorded", "test", "green", "S001")
        self.fails("red run must fail", "test", "red", "S001")
        self.fake_tests(101, RED_OUT)
        self.ok("test", "red", "S001")
        test_file = self.root / "tests" / "s001.rs"
        original = test_file.read_text()
        test_file.write_text(original + "// edited\n")
        self.fake_tests(0, GREEN_OUT)
        self.fails("test files changed", "test", "green", "S001")
        test_file.write_text(original)
        self.fake_tests(0, "test result: ok. 0 passed; 0 failed\n")
        self.fails("at least one test", "test", "green", "S001")
        self.fake_tests(0, GREEN_OUT)
        self.ok("test", "green", "S001")
        self.fails("not allowed", "story", "move", "S001", "done")
        self.ok("story", "move", "S001", "review")
        self.fails("REQ-001 not in docs/TEST_PLAN.md", "story", "move", "S001", "done")
        with open(self.root / "docs" / "TEST_PLAN.md", "a") as f:
            f.write("| REQ-001 | `tests/s001.rs` | unit | S001 |\n")
        self.ok("story", "move", "S001", "done")
        self.ok("verify")
        kinds = [e["kind"] for e in nef.read_events(self.root)]
        self.assertLess(kinds.index("test_red"), kinds.index("test_green"))

    def test_goal_posts_never_move(self):
        self.ok("post", "P001", "ship v0.1.0 with S001 done")
        self.fails("posts never move", "post", "P001", "a different post")
        plan = self.root / "docs" / "PLAN.md"
        plan.write_text(plan.read_text().replace("ship v0.1.0", "ship v0.2.0"))
        self.fails("goal post P001 was moved", "verify")

    def test_dependency_and_float_scans(self):
        cargo = self.root / "Cargo.toml"
        cargo.write_text(cargo.read_text().replace("[dependencies]", '[dependencies]\nserde = "1"'))
        self.fails("third-party crates", "verify")
        cargo.write_text(cargo.read_text().replace('serde = "1"', ""))
        lib = self.root / "src" / "lib.rs"
        lib.write_text(lib.read_text() + "\n// f64 in a comment is fine\npub fn half(x: f64) -> f64 { x / 2.0 }\n")
        self.fails("floating-point type", "verify")

    def test_sprints_and_strict_gate(self):
        self.add_story("S001")
        self.add_story("S002")
        self.ok("sprint", "open", "SP01", "first slice", "--stories", "S001,S002")
        self.fails("another sprint is open", "sprint", "open", "SP02", "x", "--stories", "S001")
        out = self.ok("sprint", "close", "SP01")
        self.assertIn("0/6 points done", out)
        rc, out = self.nef("verify", "--strict")
        self.assertEqual(rc, 1)
        self.assertIn("[fill in]", out)
        self.assertIn("no goal post placed", out)


@unittest.skipUnless(HAVE_CARGO, "cargo not installed")
class EndToEnd(AppCase):
    """Real cargo: scaffold, CI, one story red to green to done, release package."""

    def test_story_to_release(self):
        self.assertIn("ci ok", self.ok("ci"))
        self.add_story()
        self.ok("story", "move", "S001", "doing")
        self.ok("test", "red", "S001")  # double() does not exist yet: compile error
        lib = self.root / "src" / "lib.rs"
        lib.write_text(lib.read_text() + "\n/// Doubles a value (REQ-001).\npub fn double(x: u32) -> u32 {\n    x * 2\n}\n")
        self.ok("test", "green", "S001")
        self.ok("story", "move", "S001", "review")
        with open(self.root / "docs" / "TEST_PLAN.md", "a") as f:
            f.write("| REQ-001 | `tests/s001.rs` (`s001_*`) | unit | S001 |\n")
        self.ok("story", "move", "S001", "done")
        self.ok("post", "P001", "v0.1.0 ships double() with S001 done")
        for name in ("PLAN.md", "DESIGN.md"):  # only the docs that ship with placeholders
            doc = self.root / "docs" / name
            doc.write_text(doc.read_text().replace("[fill in]", "filled"))
        out = self.ok("package", "--tag", "v0.1.0")
        self.assertIn("packaged demo-app-0.1.0-", out)
        dist = self.root / "dist"
        release = json.loads((dist / "RELEASE.json").read_text())
        artifact = dist / release["artifact"]
        self.assertEqual(hashlib.sha256(artifact.read_bytes()).hexdigest(), release["sha256"])
        self.assertEqual((dist / "SHA256SUMS").read_text(), f"{release['sha256']}  {release['artifact']}\n")
        self.assertEqual(release["stories_done"], ["S001"])
        self.assertEqual(release["lineage_head_sha256"], nef.read_events(self.root)[-1]["event_sha256"])
        run = subprocess.run([str(artifact)], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0)
        self.assertEqual(run.stdout.strip(), "demo-app 0.1.0 (NEF 6.7.14)")
        self.fails("does not match", "package", "--tag", "v9.9.9")


if __name__ == "__main__":
    unittest.main()
