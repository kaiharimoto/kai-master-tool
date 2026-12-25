"""tools/harness/state.py: a check-in keeps what a restart would lose, the public copy keeps nothing private, and resume
says what changed.

    python3 -m unittest discover -s tools/harness -p 'test_*.py'
"""
import contextlib
import io
import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import state  # noqa: E402

FACTS = {
    "sessions": [
        {"name": "perf", "session": "session_01AbCdEfGhIjKlMn", "branch": "claude/perf", "doing": "Chessy at rest"},
        {"name": "kai's own", "session": "session_01ZzZzZzZzZzZzZz", "branch": "claude/x", "doing": "for kai only", "private": True},
    ],
    "candidates": [{"name": "checkpoint 2", "branch": "claude/perf", "sha": "a" * 40, "releases": ["neue-v1.2.21"], "waits": "the soak"}],
    "monitor": {"script": "/tmp/claude-0/s/1/scratchpad/watch.sh", "start": "bash /tmp/claude-0/s/1/scratchpad/watch.sh &", "watches": "sessions and runs"},
    "questions": [{"asked": "2026-12-08", "text": "Keep the foil off in shots?", "default": "off"},
                  {"asked": "2026-12-08", "text": "Mail kaihuang.business@gmail.com?", "private": True}],
    "owed": [{"who": "perf", "what": "MinimisedStopTest on main", "since": "2026-12-08"}],
}


class Fake:
    """GitHub as a dict of answers; [head] and [run] change between a check-in and a resume."""

    def __init__(self, head="b" * 40, run_status="in_progress", on_main=False, tags=("neue-v1.2.20",)):
        self.head, self.run_status, self.on_main, self.tags = head, run_status, on_main, tags

    def __call__(self, path, **params):
        if path.endswith("/branches/main"):
            return {"commit": {"sha": "m" * 40}}
        if "/commits/" in path:
            return {"sha": path.rsplit("/", 1)[1].ljust(40, "a")}
        if "/branches/" in path:
            return {"commit": {"sha": self.head}}
        if "/compare/main..." in path:
            return {"ahead_by": 3, "behind_by": 1}
        if path.endswith("...main"):
            return {"status": "ahead" if self.on_main else "diverged"}
        if path.endswith("/actions/runs"):
            return {"workflow_runs": [{"id": 7, "path": ".github/workflows/build-app.yml", "event": "push", "head_branch": "claude/perf",
                                       "status": self.run_status, "conclusion": "success" if self.run_status == "completed" else None,
                                       "run_attempt": 1, "html_url": "https://github.com/x/y/actions/runs/7"}]}
        if path.endswith("/releases"):
            return [{"tag_name": t, "published_at": "2026-12-08T00:00:00Z", "prerelease": True, "assets": [1, 2, 3, 4]} for t in self.tags]
        return None


def run(fn, *args, **kw):
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        code = fn(*args, **kw)
    return code, out.getvalue()


class StateTest(unittest.TestCase):
    def check_in(self, d, fake):
        (d / "facts.json").write_text(json.dumps(FACTS))
        return run(state.check_in, [str(d / "facts.json"), "--out", str(d / "pad"), "--public", str(d / "docs")], fetch=fake)

    def test_a_check_in_keeps_everything_in_the_scratchpad(self):
        with tempfile.TemporaryDirectory() as t:
            d = pathlib.Path(t)
            self.assertEqual(0, self.check_in(d, Fake())[0])
            full = json.loads((d / "pad/state.json").read_text())
            self.assertEqual("b" * 40, full["live"]["branches"]["claude/perf"]["head"])
            self.assertEqual(7, full["live"]["candidates"]["checkpoint 2"]["runs"][0]["id"])
            self.assertIn("session_01AbCdEfGhIjKlMn", (d / "pad/state.json").read_text())
            md = (d / "pad/STATE.md").read_text()
            self.assertIn("checkpoint 2", md)
            self.assertIn("MinimisedStopTest on main", md)

    def test_the_public_copy_keeps_nothing_private(self):
        with tempfile.TemporaryDirectory() as t:
            d = pathlib.Path(t)
            self.check_in(d, Fake())
            for name in ("state.json", "STATE.md"):
                text = (d / "docs" / name).read_text()
                for private in ("session_01", "kaihuang", "for kai only", "Mail ", "/tmp/claude-0"):
                    self.assertNotIn(private, text, f"{name} carries {private!r}")
            public = json.loads((d / "docs/state.json").read_text())
            self.assertEqual(["perf"], [s["name"] for s in public["facts"]["sessions"]])
            self.assertIn("Keep the foil off in shots?", (d / "docs/STATE.md").read_text())

    def test_resume_says_what_changed_and_that_the_monitor_is_down(self):
        with tempfile.TemporaryDirectory() as t:
            d = pathlib.Path(t)
            self.check_in(d, Fake())
            code, out = run(state.resume, [str(d / "pad/state.json")], fetch=Fake(head="c" * 40, run_status="completed", on_main=True,
                                                                                tags=("neue-v1.2.20", "neue-v1.2.21")), running=lambda s: False)
            self.assertEqual(0, code)
            self.assertIn("claude/perf moved: bbbbbbbb → cccccccc", out)
            self.assertIn("build-app.yml run 7 finished success", out)
            self.assertIn("checkpoint 2 (aaaaaaaa) is on main now", out)
            self.assertIn("released: neue-v1.2.21", out)
            self.assertIn("the monitor is not running", out)
            self.assertIn("watch.sh &", out)
            self.assertIn("the monitor's script is gone", out)

    def test_resume_from_the_public_copy_when_the_scratchpad_is_gone(self):
        with tempfile.TemporaryDirectory() as t:
            d = pathlib.Path(t)
            self.check_in(d, Fake())
            code, out = run(state.resume, [str(d / "pad/missing.json")], fetch=Fake(), running=lambda s: None)
            self.assertEqual(1, code)
            self.assertIn("--from-branch", out)
            code, out = run(state.resume, [str(d / "docs/state.json")], fetch=Fake(), running=lambda s: None)
            self.assertEqual(0, code)
            self.assertNotIn(" moved:", out)
            self.assertIn("the monitor's script is gone", out)  # it was in the scratchpad: the public copy says so


if __name__ == "__main__":
    unittest.main()
