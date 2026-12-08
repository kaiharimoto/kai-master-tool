#!/usr/bin/env python3
"""The harness's measures (docs/harness/PLAN.md), counted from GitHub and git, never from a session's word (A1, A2).

    tools/harness/measures.py [--end 2026-12-08] [--update-log FILE] [--write docs/harness/LOG.md]

Counts the seven days that end with --end (UTC; today by default, and never past now) and prints a Markdown section:
each measure beside the one it is paired with, and underneath, every run, commit and release it counted, so a person
can check each number. --write puts the section in the log, replacing that week's section if it is there already.
--update-log is kai's `operator/update.log` saved from a desk_read (the releases put back on kai's PC); without it that
count is said to be missing, not zero.

Needs `gh` (REST only) and a clone with origin's branches fetched. What a script cannot count (a decision that reached
a session late, a review's findings) is said to be uncounted, with what would let it be counted.
"""
import datetime
import json
import pathlib
import re
import statistics
import subprocess
import sys

REPO = "kaiharimoto/kai-master-tool"
ROOT = pathlib.Path(__file__).resolve().parents[2]
# Where a note says a defect was seen on kai's own machine.
KAIS_PC = re.compile(r"kai's (PC|desk|machine|computer|Windows)|on kai's|Fixes crash [0-9a-f]{6,}", re.I)
CRASH = re.compile(r"Fixes crash ([0-9a-f]{6,})", re.I)
PUT_BACK = re.compile(r"rolled (it |them )?back|put (the old version|[^.\n]{0,40}) (straight )?back", re.I)
FLAKY = re.compile(r"\bflak|intermittent|\bunstable\b|in a process of its own|isolat|passes alone|one run of three|\bCI saw\b|runs? of three", re.I)
REWORK = re.compile(r"^Revert\b|\brevert(s|ed)?\b|\bback out\b|\bundo(es)? the slice\b", re.I)
VERDICT_WORKFLOWS = ("build-app.yml", "android-smoke.yml")


def gh(path, **params):
    args = ["gh", "api", "-X", "GET", path] + [x for k, v in params.items() for x in ("-f", f"{k}={v}")]
    return json.loads(subprocess.run(args, check=True, capture_output=True, text=True).stdout)


def runs(since, until):
    """Every workflow run created in the window, a hundred a page (never --paginate, which can stop after one)."""
    out, page = [], 1
    while True:
        got = gh(f"repos/{REPO}/actions/runs", created=f"{iso(since)}..{iso(until)}", per_page=100, page=page)["workflow_runs"]
        out += got
        if len(got) < 100:
            return out
        page += 1


def iso(t):
    return t.strftime("%Y-%m-%dT%H:%M:%SZ")


def when(s):
    return datetime.datetime.strptime(s, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=datetime.timezone.utc)


def workflow(r):
    return r["path"].rsplit("/", 1)[-1]


def git(*args):
    return subprocess.run(["git", "-C", str(ROOT), *args], check=True, capture_output=True, text=True).stdout


def commits(since, until):
    """Every commit on origin's branches in the window: (sha, subject, body, files)."""
    out = git("log", "--remotes=origin", f"--since={iso(since)}", f"--until={iso(until)}", "--format=%x1e%h%x1f%s%x1f%b%x1f", "--name-only")
    rows = []
    for chunk in out.split("\x1e")[1:]:
        sha, subject, body, files = (chunk.split("\x1f") + ["", "", "", ""])[:4]
        rows.append((sha, subject, body, [f for f in files.split("\n") if f.strip()]))
    return rows


def kais_pc_defects(releases):
    """'## Fixed' sections that say they were seen on kai's machine, and crash fingerprints a release fixed; one each."""
    found = {}
    for r in releases:
        body = r.get("body") or ""
        for section in re.split(r"\n(?=## )", body):
            head = section.splitlines()[0] if section else ""
            if head.lower().startswith("## fixed") and KAIS_PC.search(section):
                found.setdefault(head.strip("# ").strip(), r["tag_name"])
        for fp in CRASH.findall(body):
            found.setdefault(f"crash {fp}", r["tag_name"])
    return found


def ci_caught(all_runs):
    """Jobs that failed on a claude/** branch before anything shipped: one per branch and job name. A failure that the
    same commit later passed (a re-run, a dispatch) is a flake, not a catch, and is left out."""
    passed = {(workflow(r), r["head_sha"]) for r in all_runs if r["conclusion"] == "success"}
    caught = {}
    for r in all_runs:
        if (workflow(r) in VERDICT_WORKFLOWS and r["head_branch"].startswith("claude/") and r["conclusion"] == "failure"
                and (workflow(r), r["head_sha"]) not in passed):
            for j in gh(f"repos/{REPO}/actions/runs/{r['id']}/jobs", per_page=100)["jobs"]:
                if j["conclusion"] == "failure":
                    caught.setdefault((r["head_branch"], j["name"]), r["id"])
    return caught


def reruns(all_runs):
    """build-app and android-smoke run again on a commit they had run on: attempts past the first (the list shows a run's
    latest attempt, so attempt 3 is two), and a second run on the same branch, commit and event (a dispatch again)."""
    extra, seen = [], {}
    for r in sorted(all_runs, key=lambda r: r["id"]):
        if workflow(r) not in VERDICT_WORKFLOWS:
            continue
        for n in range(2, r.get("run_attempt", 1) + 1):
            extra.append((r["id"], workflow(r), r["head_sha"][:8], f"attempt {n}"))
        key = (workflow(r), r["head_sha"], r["event"], r["head_branch"])
        if key in seen:
            extra.append((r["id"], workflow(r), r["head_sha"][:8], f"again after run {seen[key]}"))
        else:
            seen[key] = r["id"]
    return extra


def verdicts(all_runs):
    """For each pushed commit: minutes from its first run to its last of build-app and android-smoke, when all were green."""
    by_sha = {}
    for r in all_runs:
        if r["event"] == "push" and workflow(r) in VERDICT_WORKFLOWS:
            by_sha.setdefault(r["head_sha"], []).append(r)
    green, red, cut = {}, [], []
    for sha, rs in by_sha.items():
        if any(r["status"] != "completed" for r in rs):
            continue  # still running: no verdict yet
        done = [r for r in rs if r["conclusion"] != "cancelled"]
        if not done:
            cut.append(sha[:8])
        elif any(r["conclusion"] != "success" for r in done):
            red.append(sha[:8])
        else:
            start = min(when(r["created_at"]) for r in done)
            end = max(when(r["updated_at"]) for r in done)
            green[sha[:8]] = round((end - start).total_seconds() / 60, 1)
    return green, red, cut


def section(end, now, update_log):
    until = min(datetime.datetime.combine(end + datetime.timedelta(days=1), datetime.time(), datetime.timezone.utc), now)
    since = datetime.datetime.combine(end - datetime.timedelta(days=6), datetime.time(), datetime.timezone.utc)
    all_runs = runs(since, until)
    releases = [r for r in gh(f"repos/{REPO}/releases", per_page=100) if since <= when(r["created_at"]) < until]
    cs = commits(since, until)
    head = git("rev-parse", "--short", "HEAD").strip()

    kai = kais_pc_defects(releases)
    caught = ci_caught(all_runs)
    extra = reruns(all_runs)
    green, red, cut = verdicts(all_runs)
    flaky = [(sha, s) for sha, s, b, files in cs if FLAKY.search(s + " " + b) and any("test" in f.lower() for f in files)]
    rework = [(sha, s) for sha, s, b, files in cs if REWORK.search(s)]
    put_back = None
    if update_log:
        lines = pathlib.Path(update_log).read_text(errors="replace").splitlines()
        put_back = [l.strip() for l in lines if "rolled back" in l]
    noted_back = sorted({r["tag_name"] for r in releases if PUT_BACK.search(r.get("body") or "")})
    minutes = sorted(green.values())
    p90 = minutes[min(len(minutes) - 1, int(len(minutes) * 0.9))] if minutes else None

    out = [f"## The week to {end.isoformat()}", ""]
    out.append(f"{iso(since)} to {iso(until)}, counted by `tools/harness/measures.py` at {head}: {len(all_runs)} workflow runs, "
               f"{len(releases)} releases, {len(cs)} commits on origin's branches.")
    out += ["", "| Measure | This week | Paired with | This week |", "|---|---|---|---|"]
    out.append(f"| Defects first seen on kai's PC, not in CI | {len(kai)} | Defects CI caught before a release | {len(caught)} |")
    out.append(f"| CI re-runs per green commit | {len(extra)} / {len(green)}" + (f" = {len(extra) / len(green):.2f}" if green else "") +
               f" | Flaky tests fixed, not retried | {len(flaky)} |")
    out.append("| Decisions that reached a session late or not at all | not counted (session reports are not in the repository) | "
               f"Rework commits that undo a slice | {len(rework)} |")
    out.append("| Findings per independent review | not counted (review reports are not in the repository) | Findings that were wrong | not counted |")
    out.append(f"| Minutes from push to a verdict a person can trust | median {statistics.median(minutes) if minutes else '—'}, "
               f"90th {p90 if p90 is not None else '—'} (n {len(minutes)}; {len(red)} red, {len(cut)} superseded) | Releases rolled back | " +
               (f"{len(put_back)} (update.log)" if put_back is not None else f"not counted without kai's update.log; notes that say one was put back: {len(noted_back)}") + " |")
    out += ["", "<details><summary>What was counted</summary>", ""]
    out.append("Defects first seen on kai's PC (a release's *Fixed* section that names kai's machine, or a crash it fixes):")
    out += [f"- {k} ({v})" for k, v in kai.items()] or ["- none"]
    out.append("\nDefects CI caught (a job that failed on a claude/** branch; one per branch and job):")
    out += [f"- {b}: {j} (run {rid})" for (b, j), rid in sorted(caught.items())] or ["- none"]
    out.append("\nRe-runs (an attempt past the first, or the same workflow again on the same commit by the same event):")
    out += [f"- run {rid}, {wf} on {sha}: {why}" for rid, wf, sha, why in extra] or ["- none"]
    out.append("\nFlaky tests fixed (a commit touching tests whose words say so; read each, the pattern is wide):")
    out += [f"- {sha} {s}" for sha, s in flaky] or ["- none"]
    out.append("\nRework (a commit that reverts or backs out):")
    out += [f"- {sha} {s}" for sha, s in rework] or ["- none"]
    out.append(f"\nPush to verdict: build-app and android-smoke on each pushed commit; green commits' minutes: {minutes}")
    out.append(f"\nRed commits: {', '.join(red) or 'none'}. Superseded (every run cancelled): {len(cut)}.")
    if noted_back:
        out.append(f"\nRelease notes that say a version was put back: {', '.join(noted_back)}.")
    out += ["", "</details>", ""]
    return "\n".join(out)


def main(argv):
    end, update_log, write = datetime.datetime.now(datetime.timezone.utc).date(), None, None
    it = iter(argv[1:])
    for a in it:
        if a == "--end":
            end = datetime.date.fromisoformat(next(it))
        elif a == "--update-log":
            update_log = next(it)
        elif a == "--write":
            write = next(it)
        else:
            print(__doc__)
            return 2
    text = section(end, datetime.datetime.now(datetime.timezone.utc), update_log)
    print(text)
    if write:
        path = pathlib.Path(write)
        log = path.read_text() if path.exists() else ""
        head = f"## The week to {end.isoformat()}"
        if head in log:
            start = log.index(head)
            nxt = log.find("\n## ", start + 1)
            log = log[:start] + text + (log[nxt + 1:] if nxt != -1 else "")
        else:
            log = log.rstrip("\n") + "\n\n" + text if log else text
        path.write_text(log)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
