#!/usr/bin/env python3
"""The orchestrator's state, kept so a session that restarts loses nothing (docs/harness/PLAN.md, item 7).

    tools/harness/state.py check-in FACTS --out DIR [--public docs/harness]
    tools/harness/state.py resume (DIR/state.json | docs/harness/state.json | --from-branch BRANCH)

The problem (A8): a container restart on 2026-12-08 dropped the orchestrator's running watcher, and with it what it was
waiting on. FACTS is a small JSON the orchestrator keeps by hand: the sessions and their branches, the candidate commits
for a release, the monitor script and the command that starts it, the questions open with kai, and what is owed by whom
(its shape: tools/harness/state.facts.example.json; an item marked "private" stays in the scratchpad).

check-in adds what GitHub says now (each branch's head, its runs, whether main holds a candidate, the newest releases)
and writes the whole to DIR/state.json and DIR/STATE.md (the scratchpad: everything), and, with --public, a copy with
nothing private to docs/harness/state.json and STATE.md: no session ids, nothing marked private, no e-mail addresses or
home folders. The public copy is enough to resume from on its own, since a restart may take the scratchpad with it.

resume, the first command after a restart, prints the state as written and what changed since: branches whose head
moved (and the commits), runs that finished, candidates main now holds, releases published, and whether the monitor
runs, with the command that starts it when it does not. Needs `gh` (REST) and `git`.
"""
import datetime
import json
import pathlib
import re
import subprocess
import sys

REPO = "kaiharimoto/kai-master-tool"
WORKFLOWS = ("build-app.yml", "android-smoke.yml", "release.yml", "release-neue.yml")
PRIVATE = [
    (re.compile(r"[\w.+-]+@[\w-]+\.[\w.-]+"), "<e-mail>"),
    (re.compile(r"session_[A-Za-z0-9]{8,}"), "<session>"),
    (re.compile(r"(/home|/Users|/root)/[^/\s\"']+"), r"\1/<user>"),
    (re.compile(r"[A-Za-z]:\\\\?Users\\\\?[^\\\s\"']+", re.I), r"C:\\Users\\<user>"),
    (re.compile(r"/tmp/claude-[^\s\"']*"), "<scratchpad>"),
]


def gh(path, **params):
    args = ["gh", "api", "-X", "GET", path] + [x for k, v in params.items() for x in ("-f", f"{k}={v}")]
    out = subprocess.run(args, capture_output=True, text=True)
    if out.returncode != 0:
        return None
    return json.loads(out.stdout)


def now():
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def runs_on(sha, fetch):
    got = fetch(f"repos/{REPO}/actions/runs", head_sha=sha, per_page=100) or {"workflow_runs": []}
    rows = []
    for r in got["workflow_runs"]:
        wf = r["path"].rsplit("/", 1)[-1]
        if wf in WORKFLOWS:
            rows.append({"id": r["id"], "workflow": wf, "event": r["event"], "branch": r["head_branch"], "status": r["status"],
                         "conclusion": r["conclusion"], "attempt": r.get("run_attempt", 1), "url": r["html_url"]})
    return sorted(rows, key=lambda r: r["id"], reverse=True)


def live(facts, fetch):
    """What GitHub says now about every branch and candidate the facts name."""
    main = (fetch(f"repos/{REPO}/branches/main") or {}).get("commit", {}).get("sha")
    branches = {}
    names = {s["branch"] for s in facts.get("sessions", []) if s.get("branch")} | {c["branch"] for c in facts.get("candidates", []) if c.get("branch")}
    for b in sorted(names):
        head = (fetch(f"repos/{REPO}/branches/{b}") or {}).get("commit", {}).get("sha")
        row = {"head": head}
        if head and main:
            cmp = fetch(f"repos/{REPO}/compare/main...{head}") or {}
            row.update({"ahead": cmp.get("ahead_by"), "behind": cmp.get("behind_by")})
            row["runs"] = runs_on(head, fetch)
        branches[b] = row
    candidates = {}
    for c in facts.get("candidates", []):
        sha = c.get("sha")
        if not sha:
            continue
        # A short SHA finds no runs: the Actions API matches head_sha whole.
        sha = (fetch(f"repos/{REPO}/commits/{sha}") or {}).get("sha", sha)
        cmp = fetch(f"repos/{REPO}/compare/{sha}...main") or {}
        candidates[c["name"]] = {"sha": sha, "onMain": cmp.get("status") in ("ahead", "identical"), "runs": runs_on(sha, fetch)}
    releases = [{"tag": r["tag_name"], "at": r.get("published_at"), "prerelease": r.get("prerelease"),
                 "assets": len(r.get("assets", []))} for r in (fetch(f"repos/{REPO}/releases", per_page=8) or [])]
    return {"read": now(), "main": main, "branches": branches, "candidates": candidates, "releases": releases}


def scrub(value):
    """The public copy: no session ids, nothing marked private, no e-mail addresses, home folders or scratchpads."""
    if isinstance(value, dict):
        if value.get("private"):
            return None
        return {k: scrub(v) for k, v in value.items() if k not in ("session", "private")}
    if isinstance(value, list):
        return [x for x in (scrub(v) for v in value) if x is not None]
    if isinstance(value, str):
        for pattern, word in PRIVATE:
            value = pattern.sub(word, value)
    return value


def short(sha):
    return (sha or "?")[:8]


def run_words(runs):
    """The newest run of each workflow, as a person reads it."""
    seen, out = set(), []
    for r in runs:
        if (r["workflow"], r["event"]) in seen:
            continue
        seen.add((r["workflow"], r["event"]))
        state = r["conclusion"] or r["status"]
        how = "" if r["event"] == "push" else f" ({'dispatched' if r['event'] == 'workflow_dispatch' else r['event']})"
        out.append(f"{r['workflow'].removesuffix('.yml')} {r['id']}{how} {state}" + (f", attempt {r['attempt']}" if r["attempt"] > 1 else ""))
    return "; ".join(out) or "no runs"


def markdown(state):
    f, l = state["facts"], state["live"]
    out = [f"# The orchestrator's state, {state['written']}", "",
           "Written by `tools/harness/state.py check-in`; after a restart, `tools/harness/state.py resume` reads it first.", "",
           f"main is at {short(l['main'])}.", "", "## Sessions", "", "| session | branch | doing | head | against main | runs on the head |", "|---|---|---|---|---|---|"]
    for s in f.get("sessions", []):
        b = l["branches"].get(s.get("branch"), {})
        out.append(f"| {s.get('name', '?')} | {s.get('branch', '—')} | {s.get('doing', '')} | {short(b.get('head'))} | "
                   f"+{b.get('ahead', '?')} −{b.get('behind', '?')} | {run_words(b.get('runs', []))} |")
    out += ["", "## Candidates", ""]
    for c in f.get("candidates", []):
        lc = l["candidates"].get(c["name"], {})
        out.append(f"- **{c['name']}**: {c.get('branch', '')} at {short(c.get('sha'))}"
                   + (f", for {', '.join(c['releases'])}" if c.get("releases") else "")
                   + f"; {'on main' if lc.get('onMain') else 'not on main'}; {run_words(lc.get('runs', []))}."
                   + (f" Waits on: {c['waits']}." if c.get("waits") else ""))
    m = f.get("monitor") or {}
    out += ["", "## The monitor", "", f"Script: `{m.get('script', '—')}`. Start it with: `{m.get('start', '—')}`. {m.get('watches', '')}".rstrip()]
    out += ["", "## Open with kai", ""] + ([f"- {q.get('asked', '')}: {q['text']}" + (f" (default if kai is busy: {q['default']})" if q.get("default") else "") for q in f.get("questions", [])] or ["- nothing"])
    out += ["", "## Owed", ""] + ([f"- {o['who']} owes {o.get('to', 'the orchestrator')}: {o['what']}" + (f" (since {o['since']})" if o.get("since") else "") for o in f.get("owed", [])] or ["- nothing"])
    out += ["", "## Releases", ""] + [f"- {r['tag']} {r['at']}" + (" (pre-release)" if r.get("prerelease") else "") + f", {r['assets']} asset{'' if r['assets'] == 1 else 's'}" for r in l["releases"]]
    return "\n".join(out) + "\n"


def check_in(argv, fetch=gh):
    facts_path, out_dir, public = pathlib.Path(argv[0]), pathlib.Path(opt(argv, "--out") or sys.exit("check-in needs --out DIR")), opt(argv, "--public")
    facts = json.loads(facts_path.read_text())
    state = {"written": now(), "facts": facts, "live": live(facts, fetch)}
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "state.json").write_text(json.dumps(state, indent=2, ensure_ascii=False) + "\n")
    (out_dir / "STATE.md").write_text(markdown(state))
    if public:
        p = pathlib.Path(public)
        p.mkdir(parents=True, exist_ok=True)
        clean = scrub(state)
        (p / "state.json").write_text(json.dumps(clean, indent=2, ensure_ascii=False) + "\n")
        (p / "STATE.md").write_text(markdown(clean))
    print(f"state written to {out_dir}" + (f" and, without private details, {public}" if public else ""))
    return 0


def monitor_running(script):
    if not script:
        return None
    return subprocess.run(["pgrep", "-f", script], capture_output=True).returncode == 0


def resume(argv, fetch=gh, running=monitor_running):
    branch = opt(argv, "--from-branch")
    if branch:
        shown = subprocess.run(["git", "show", f"origin/{branch}:docs/harness/state.json"], capture_output=True, text=True)
        if shown.returncode != 0:
            print(f"resume: no docs/harness/state.json on origin/{branch} (git fetch origin {branch} first)")
            return 1
        state = json.loads(shown.stdout)
    else:
        path = pathlib.Path(argv[0]) if argv else None
        if not path or not path.exists():
            print(f"resume: {path} is gone (a restart takes the scratchpad): resume --from-branch <the orchestrator's branch>")
            return 1
        state = json.loads(path.read_text())
    print(markdown(state))
    then, nowl = state["live"], live(state["facts"], fetch)
    print(f"## Since {state['written']} (read {nowl['read']})\n")
    said = []
    if then.get("main") != nowl["main"]:
        said.append(f"- main moved: {short(then.get('main'))} → {short(nowl['main'])}")
    for b, row in nowl["branches"].items():
        old = then["branches"].get(b, {})
        if old.get("head") != row.get("head"):
            said.append(f"- {b} moved: {short(old.get('head'))} → {short(row.get('head'))}")
        before = {r["id"]: r for r in old.get("runs", [])}
        for r in row.get("runs", []):
            if r["status"] == "completed" and before.get(r["id"], {}).get("status") != "completed":
                said.append(f"- {b}: {r['workflow']} run {r['id']} finished {r['conclusion']}")
    for name, c in nowl["candidates"].items():
        if c["onMain"] and not then["candidates"].get(name, {}).get("onMain"):
            said.append(f"- {name} ({short(c['sha'])}) is on main now")
        before = {r["id"]: r for r in then["candidates"].get(name, {}).get("runs", [])}
        for r in c["runs"]:
            if r["status"] == "completed" and before.get(r["id"], {}).get("status") != "completed":
                said.append(f"- {name}: {r['workflow']} run {r['id']} ({r['event']}) finished {r['conclusion']}")
    old_tags = {r["tag"] for r in then.get("releases", [])}
    said += [f"- released: {r['tag']} ({r['assets']} assets)" for r in nowl["releases"] if r["tag"] not in old_tags]
    m = state["facts"].get("monitor") or {}
    up = running(m.get("script"))
    if m.get("script") and not pathlib.Path(m["script"]).exists():
        said.append(f"- **the monitor's script is gone** ({m['script']}): a restart took it with the scratchpad. Keep it in the "
                    "repository (tools/harness/), so the command below can start it again")
    if up is False:
        said.append(f"- **the monitor is not running.** Start it: `{m.get('start') or m.get('script')}`")
    elif up is True:
        said.append("- the monitor runs")
    print("\n".join(said) or "- nothing changed")
    return 0


def opt(argv, name):
    for n, a in enumerate(argv):
        if a == name and n + 1 < len(argv):
            return argv[n + 1]
    return None


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 2
    if argv[1] == "check-in" and len(argv) > 2:
        return check_in(argv[2:])
    if argv[1] == "resume":
        return resume(argv[2:])
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
