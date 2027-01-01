#!/usr/bin/env python3
"""The tests that got lost as pieces were joined: whatever test one of the picked commits brought, and that is here no more.

    tools/rewrite/tests-lost.py <the commit before the join> [<the tip>]

A join by hand loses a test without a sound: nothing falls. Each `git cherry-pick -x` since the first commit is read for the tests its own
commit had put in. One that is gone is listed with the commit that took it out; where the piece's own author did that in a later commit it is
`replaced`, and is no loss. The rest are to be told or put back, and it ends with 1.
"""
import re
import subprocess
import sys


def git(*args):
    made = subprocess.run(["git", *args], capture_output=True, text=True, errors="replace")
    if made.returncode:
        sys.exit(f"tests-lost: git {' '.join(args[:3])}: {made.stderr.strip()}")
    return made.stdout


def brought(commit):
    """The tests `commit` puts in."""
    found, after = set(), False
    for line in git("show", "--format=", "-U0", commit, "--", "rust").splitlines():
        if re.match(r"^\+\s*#\[test\]", line):
            after = True
        elif after and (name := re.match(r"^\+\s*(?:async )?fn (\w+)", line)):
            found.add(name[1])
            after = False
    return found


def source(commit):
    """What `commit` was picked from, or nothing."""
    from_ = re.findall(r"cherry picked from commit ([0-9a-f]{40})", git("show", "-s", "--format=%B", commit))
    return from_[-1] if from_ else ""


def main():
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    before, tip = sys.argv[1], sys.argv[2] if len(sys.argv) == 3 else "HEAD"
    here = set(re.findall(r"fn (\w+)", git("grep", "-h", "-E", r"^\s*(pub )?(async )?fn \w+", tip, "--", "rust/crates")))
    picked = re.findall(r"cherry picked from commit ([0-9a-f]{40})", git("log", "--format=%B", f"{before}..{tip}"))
    lost = 0
    for commit in dict.fromkeys(picked):
        for test in sorted(brought(commit) - here):
            took = git("log", "-1", "--format=%H", f"-Sfn {test}(", f"{before}..{tip}", "--", "rust").strip()
            own = source(took) if took else ""
            replaced = own and re.search(rf"^-.*fn {test}\(", git("show", "--format=", own, "--", "rust"), re.M)
            # Taken out as it was joined, or by a commit that was made at the join.
            lost += not replaced
            says = f"replaced in {own[:10]}" if replaced else f"LOST, {f'since {took[:10]}' if took else 'never here'}"
            print(f"{test}, of {commit[:10]}: {says}")
    print(f"tests-lost: {len(set(picked))} picked commits, {lost} tests to tell or to put back")
    return 1 if lost else 0


if __name__ == "__main__":
    sys.exit(main())
