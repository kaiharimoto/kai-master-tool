"""tools/harness/watch.sh: one line per new head and finished run, never twice, and a failed request is waited out.

    python3 -m unittest discover -s tools/harness -p 'test_*.py'
"""
import json
import os
import pathlib
import subprocess
import tempfile
import unittest

WATCH = pathlib.Path(__file__).resolve().parent / "watch.sh"

# A `gh` that answers `gh api <path>` from answers.json beside it, or fails when the path is not there.
FAKE_GH = '''#!/usr/bin/env python3
import json, pathlib, sys
answers = json.loads((pathlib.Path(__file__).parent / "answers.json").read_text())
path = sys.argv[2]
if path not in answers:
    sys.exit("gh: HTTP 502")
print(json.dumps(answers[path]))
'''


def head(sha, subject):
    return {"commit": {"sha": sha * 40 if len(sha) == 1 else sha, "commit": {"message": subject + "\n\nbody"}}}


def runs(*rows):
    return {"workflow_runs": [{"id": i, "path": f".github/workflows/{wf}.yml", "status": st, "conclusion": c, "head_sha": sha * 40,
                               "run_attempt": a} for i, wf, st, c, sha, a in rows]}


class WatchTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.d = pathlib.Path(self.dir.name)
        (self.d / "gh").write_text(FAKE_GH)
        (self.d / "gh").chmod(0o755)
        self.state = self.d / "watch.state"

    def tearDown(self):
        self.dir.cleanup()

    def answer(self, **by_branch):
        answers = {}
        for b, (h, r) in by_branch.items():
            name = "claude/" + b
            if h is not None:
                answers[f"repos/kaiharimoto/kai-master-tool/branches/{name}"] = h
            if r is not None:
                answers[f"repos/kaiharimoto/kai-master-tool/actions/runs?branch={name}&per_page=30"] = r
        (self.d / "answers.json").write_text(json.dumps(answers))

    def round(self):
        env = dict(os.environ, PATH=f"{self.d}:{os.environ['PATH']}", WATCH_ONCE="1")
        p = subprocess.run(["bash", str(WATCH), str(self.state), "claude/perf", "claude/harness"], env=env, capture_output=True, text=True, timeout=60)
        self.assertEqual(0, p.returncode, p.stderr)
        return p.stdout.splitlines(), p.stderr

    def test_one_line_per_new_thing_and_never_twice(self):
        self.answer(perf=(head("a", "Chessy rests"), runs((1, "build-app", "completed", "success", "a", 1), (2, "android-smoke", "in_progress", None, "a", 1))),
                    harness=(head("b", "The watcher"), runs()))
        out, _ = self.round()
        self.assertEqual(["BRANCH claude/perf -> aaaaaaaa Chessy rests", "BRANCH claude/harness -> bbbbbbbb The watcher",
                          "WATCH started on 2 branches; 1 runs already finished, kept without a line"], out)
        # The smoke finishes, perf moves, and a re-run of build-app finishes again.
        self.answer(perf=(head("c", "Minimised stops"), runs((1, "build-app", "completed", "success", "a", 2), (2, "android-smoke", "completed", "failure", "a", 1))),
                    harness=(head("b", "The watcher"), runs()))
        out, _ = self.round()
        self.assertEqual(["BRANCH claude/perf -> cccccccc Minimised stops", "CI claude/perf: build-app success aaaaaaaa (run 1, attempt 2)",
                          "CI claude/perf: android-smoke failure aaaaaaaa (run 2)"], out)
        out, _ = self.round()
        self.assertEqual([], out)

    def test_a_failed_request_is_waited_out(self):
        self.answer(perf=(head("a", "Chessy rests"), None), harness=(None, None))
        out, err = self.round()
        self.assertIn("BRANCH claude/perf -> aaaaaaaa Chessy rests", out)
        self.assertIn("claude/harness's head could not be read", err)


if __name__ == "__main__":
    unittest.main()
