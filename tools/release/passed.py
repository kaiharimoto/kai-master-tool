#!/usr/bin/env python3
"""Whether every test passed on one commit, by what GitHub says of it: yes or no, and why.

    python3 -I tools/release/passed.py <the commit's whole id> [--on-main] [--repo owner/name]

It ends with 0 for yes, 1 for no, and 2 where GitHub could not be asked, which is no yes either. It only reads. `gh` has to be signed in,
or GH_TOKEN set, with leave to read the repository's contents, its actions and its checks.

What has to have passed is in must-pass.json beside this: for each workflow its jobs by name, the steps that only fetch something, and the
steps that only report. passed-try.py holds that list to the workflows themselves, and this to made-up answers.

A yes needs, of every workflow in the list:
- one run of this very commit, in this repository, by a push or by hand, that is over and in which every job on the list and every other it
  has passed. A run's name, its colour and its branch are not gone by. A pull request's run tests another tree than its commit's;
- no job of it that failed on this commit, ever, in any run or attempt. Started again until it is green, a test that fails now and then
  passes: the mend is a new commit. Only a job that fell at a step that fetches something may be started again;
- no job stopped by its time limit, which is how a test that hangs looks. One that was stopped by hand, or never given a machine, counts
  for nothing, and may be started again;
- no step skipped but one that another job of the same run made, or whose work was in the cache;
- no step or job that may fail without a word (`continue-on-error`) but those on the list.
"""
import argparse, json, os, pathlib, re, subprocess, sys, time

RULES = pathlib.Path(__file__).resolve().parent / 'must-pass.json'
EVENTS = ('push', 'workflow_dispatch')
OUT_OF_TIME = 'exceeded the maximum execution time'


class CannotAsk(Exception):
    """GitHub did not answer, or not whole."""


def github(path, raw=False):
    """What GitHub answers to a GET of [path], as text for [raw]. Asked four times."""
    command = ['gh', 'api', '-X', 'GET', path] + (['-H', 'Accept: application/vnd.github.raw+json'] if raw else [])
    for wait in (2, 5, 15, 0):
        done = subprocess.run(command, capture_output=True, text=True)
        if done.returncode == 0:
            try:
                return done.stdout if raw else json.loads(done.stdout)
            except ValueError:
                pass
        time.sleep(wait)
    raise CannotAsk(f'{path}: {(done.stderr or done.stdout).strip()[:200]}')


def whole(ask, path, key):
    """Every page of a list, or CannotAsk where fewer came than GitHub says there are."""
    found, page = [], 1
    while True:
        answer = ask(f'{path}{"&" if "?" in path else "?"}per_page=100&page={page}')
        found += answer[key]
        if len(found) >= answer['total_count']:
            return found
        if not answer[key] or page == 50:
            raise CannotAsk(f'{path}: {len(found)} of {answer["total_count"]} came')
        page += 1


def steps_of(text):
    """Of a workflow's text: each step's `if` by the step's name, and where something may fail without a word."""
    conditions, silent, name, at = {}, [], None, None
    for line in text.splitlines():
        code = re.sub(r'(^|\s)#.*$', '', line)
        words = code.strip()
        indent = len(code) - len(code.lstrip(' '))
        # A step begins with a dash, and is over at the next one or at anything further out.
        if words.startswith('- '):
            if at is None or indent <= at:
                name, at = None, indent
            words = words[2:].strip()
        elif words and at is not None and indent <= at:
            name, at = None, None
        if at is not None and (found := re.match(r'name:\s*(.+)', words)) and name is None:
            name = found[1].strip().strip('\'"')
        if (found := re.match(r'if:\s*(.+)', words)) and name:
            conditions.setdefault(name, []).append(found[1])
        if 'continue-on-error' in words and not re.fullmatch(r'continue-on-error:\s*false', words):
            silent.append(name)
    return conditions, silent


def fell_at(job):
    """The first step a job failed at; '' where it failed and none says so; None where it did not fail."""
    for step in job.get('steps') or []:
        if step.get('conclusion') in ('failure', 'timed_out'):
            return step['name']
    return '' if job.get('conclusion') in ('failure', 'timed_out', 'startup_failure', 'action_required') else None


def judge_workflow(ask, repo, commit, file, rule):
    """(why not, what is worth telling) of one workflow. No reason is a yes."""
    no, told = [], []
    path = f'.github/workflows/{file}'
    conditions, silent = steps_of(ask(f'repos/{repo}/contents/{path}?ref={commit}', raw=True))
    for name in silent:
        if name not in rule['only_reports']:
            no.append(f'{f"the step “{name}”" if name else "a job, or a step with no name,"} may fail there without a word')

    runs = []
    for run in whole(ask, f'repos/{repo}/actions/workflows/{file}/runs?head_sha={commit}', 'workflow_runs'):
        said = f'run {run["id"]}'
        if run['head_sha'] != commit:
            told.append(f'{said} is of another commit')
        elif run['path'].split('@')[0] != path:
            told.append(f'{said} is of another workflow')
        elif (run.get('head_repository') or {}).get('full_name') != repo:
            told.append(f'{said} is another repository\'s')
        elif run['event'] not in EVENTS:
            told.append(f'{said} was started by {run["event"]}, which may test another tree')
        else:
            runs.append(run)
    if not runs:
        return no + [f'it has not run on this commit: gh workflow run {file} --ref <a branch whose head it is>'], told

    passed, short = None, []
    for run in sorted(runs, key=lambda r: r['id'], reverse=True):
        said = f'run {run["id"]}'
        jobs = whole(ask, f'repos/{repo}/actions/runs/{run["id"]}/jobs?filter=all', 'jobs')

        # Every time a job ran. An attempt lists the jobs it did not start again too, with the hour they first ran at.
        seen = set()
        for job in sorted(jobs, key=lambda j: j['run_attempt']):
            once = (job['name'], job.get('started_at'))
            if once in seen:
                continue
            seen.add(once)
            step = fell_at(job)
            which = f'{said}, attempt {job["run_attempt"]}: “{job["name"]}”'
            if step is not None and step in rule['only_fetches']:
                told.append(f'{which} fell at “{step}”, which only fetches, and may be started again')
            elif step is not None:
                no.append(f'{which} failed{f" at “{step}”" if step else ""}. The mend is a new commit, not another try')
            elif job['conclusion'] == 'cancelled' and job.get('steps'):
                notes = ask(f'repos/{repo}/check-runs/{job["id"]}/annotations?per_page=100')
                if any(OUT_OF_TIME in (note.get('message') or '') for note in notes):
                    no.append(f'{which} ran out of its time, as a test that hangs does. The mend is a new commit, not another try')
                else:
                    told.append(f'{which} was stopped')

        why = lacks(run, jobs, rule, conditions)
        if why:
            short.append((said, why))
        elif passed is None:
            passed = run
    if passed is None:
        for said, why in short:
            no += [f'{said}: {one}' for one in why]
    else:
        told.append(f'passed whole in run {passed["id"]}, attempt {passed["run_attempt"]}')
        told += [f'{said}, which is not gone by: {why[0]}' for said, why in short]
    return list(dict.fromkeys(no)), list(dict.fromkeys(told))


def lacks(run, jobs, rule, conditions):
    """Why [run] as it stands does not prove that everything passed."""
    if run['status'] != 'completed':
        return [f'it is not over ({run["status"]})']
    last = [job for job in jobs if job['run_attempt'] == run['run_attempt']]
    why = []
    there = {job['name'] for job in last}
    missing = [name for name in rule['jobs'] if name not in there]
    if missing:
        why.append(f'{len(missing)} of its jobs did not run: {", ".join(missing[:4])}{" and more" if len(missing) > 4 else ""}')
    for job in last:
        if job['status'] != 'completed' or job['conclusion'] != 'success':
            why.append(f'“{job["name"]}” did not pass ({job["conclusion"] or job["status"]})')
    if run['conclusion'] != 'success':
        why.append(f'it ended as {run["conclusion"]}')
    made = {(job['name'], step['name']) for job in last for step in job.get('steps') or [] if step.get('conclusion') == 'success'}
    for job in last:
        if job['conclusion'] != 'success':
            continue
        if not job.get('steps'):
            why.append(f'“{job["name"]}” says none of its steps')
        for step in job.get('steps') or []:
            if step.get('conclusion') == 'success' or step['name'].startswith('Post '):
                continue
            said = ' '.join(conditions.get(step['name'], []))
            # The same job on another system: “Rust (linux)” for “Rust (windows)”.
            kin = job['name'].split(' (')[0] + ' ('
            elsewhere = 'matrix.' in said and any(name == step['name'] and other.startswith(kin) for other, name in made)
            if step.get('conclusion') == 'skipped' and (elsewhere or 'cache-hit' in said):
                continue
            why.append(f'“{job["name"]}” did not make its step “{step["name"]}” ({step.get("conclusion")})')
    return why


def judge(ask, repo, commit, rules, on_main=False):
    """(whether every test passed on [commit], the lines that say why)."""
    lines, good = [], bool(rules)
    if on_main:
        # `main` from there: the same commit, or only more after it.
        stands = ask(f'repos/{repo}/compare/{commit}...main')['status']
        if stands not in ('identical', 'ahead'):
            good = False
            lines.append('NO   it is not on main')
    for file, rule in rules.items():
        no, told = judge_workflow(ask, repo, commit, file, rule)
        good = good and not no
        lines += [f'{"NO  " if no else "yes "} {file}'] + [f'       {one}' for one in no] + [f'       ({one})' for one in told]
    return good, lines


def main():
    asked = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asked.add_argument('commit')
    asked.add_argument('--on-main', action='store_true', help='it has to be on main as well')
    asked.add_argument('--repo', default=os.environ.get('GITHUB_REPOSITORY') or 'kaiharimoto/kai-master-tool')
    asked = asked.parse_args()
    if not re.fullmatch(r'[0-9a-f]{40}', asked.commit):
        print('NO   a commit is named by its whole id, forty characters: git rev-parse <it>')
        return 1
    try:
        good, lines = judge(github, asked.repo, asked.commit, json.loads(RULES.read_text()), asked.on_main)
    except (CannotAsk, KeyError, TypeError) as why:
        print(f'NOT KNOWN: GitHub did not say it whole. {type(why).__name__}: {why}')
        return 2
    print('\n'.join(lines))
    print(f'{"YES: every test passed on" if good else "NO: nothing is to be released from"} {asked.commit}')
    return 0 if good else 1


if __name__ == '__main__':
    sys.exit(main())
