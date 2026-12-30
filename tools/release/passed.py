#!/usr/bin/env python3
"""Whether every test passed on one commit, by what GitHub says of it: yes or no, and why.

    python3 -I tools/release/passed.py <the commit's whole id> [--main] [--repo owner/name]

It ends with 0 for yes, 1 for no, and 2 where GitHub could not be asked, which is no yes either. It only reads. `gh` has to be signed in,
or GH_TOKEN set, with leave to read the repository's contents, its actions and its checks. With --main the commit has to be what `main` is
at this moment too.

What has to have passed is in must-pass.json beside this: for each workflow its jobs by name, the steps that only fetch or ask something,
the steps that only send a file, the steps that only report, and what a release does and a trial of one does not. passed-try.py holds that list to the workflows
themselves, and this to made-up answers.

A yes needs, of every workflow in the list:
- one run of this very commit, in this repository, by a push or by hand, that is over and in which every job on the list and every other it
  has passed, each by its steps. A run's name, its colour and its branch are not gone by. A pull request's run tests another tree than
  its commit's. A run of a commit before this one stands for it where nothing but documents changed between them: must-pass.json
  says which files are documents, and no test reads one of those and no package holds one;
- no job of it that failed, ever, in any run or attempt of any of those commits. Started again until it is green, a test that fails now
  and then passes: the mend is a new commit. A job may be started again only where every step it fell at fetches something, or sends
  a file its log says GitHub did not take, or where its log says that a named host refused a download and says of nothing else that fell
  (`only_refused`);
- no job stopped by its time limit, which is how a test that hangs looks. One that was stopped by hand, or never given a machine, counts
  for nothing, and may be started again;
- no step skipped but one that another job of the same run made, or whose work was in the cache;
- no step or job that may fail without a word (`continue-on-error`) but those on the list.

What it cannot see: a test loosened or taken out inside a job that stays, a shell line that swallows a failure, a run stopped by hand
while a test was failing, and a red run that somebody deleted.
"""
import argparse, json, os, pathlib, re, subprocess, sys, time

RULES = pathlib.Path(__file__).resolve().parent / 'must-pass.json'
EVENTS = ('push', 'workflow_dispatch')
OUT_OF_TIME = 'exceeded the maximum execution time'
# GitHub's own first step: a machine made ready, and the actions fetched.
BEFORE = ['Set up job']
# A file handed to GitHub that GitHub did not take. One that was never made says so in other words, and is a fault of ours.
UNSENT = re.compile(r'##\[error\]Failed to (?:Create|Finalize)Artifact: .*(?:Request timeout|Unable to make request|\b(?:429|5\d\d)\b)')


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
        # A list that moved between two pages tells one thing twice and leaves another out.
        if len({one['id'] for one in found}) != len(found):
            raise CannotAsk(f'{path}: it changed while it was read')
        if len(found) >= answer['total_count']:
            return found
        if not answer[key] or page == 50:
            raise CannotAsk(f'{path}: {len(found)} of {answer["total_count"]} came')
        page += 1


def documents_alone(ask, repo, commit, rules):
    """The commits before [commit] whose tests stand for it too: from each of them to it only documents changed. Of the 300 newest."""
    like = [re.compile('[^/]*'.join(map(re.escape, one.split('*')))) for one in rules['documents']]

    def document(name):
        return name not in rules['but_read'] and any(one.fullmatch(name) for one in like)
    before = []
    for page in (1, 2, 3):
        before += [one['sha'] for one in ask(f'repos/{repo}/commits?sha={commit}&per_page=100&page={page}')]
    seen = {commit: True}

    def stands(sha):
        if sha not in seen:
            seen[sha] = False
            if sha in before:
                files = ask(f'repos/{repo}/compare/{sha}...{commit}')['files']
                # GitHub names 300 files and no more. A file that was moved is two.
                seen[sha] = len(files) < 300 and all(
                    document(name) for file in files for name in (file['filename'], file.get('previous_filename')) if name)
        return seen[sha]
    return stands


def steps_of(text):
    """Of a workflow's text: each step's `if` by the name GitHub gives the step, and where something may fail without a word."""
    conditions, silent, step, at = {}, [], {}, None

    def over():
        name = step.get('name') or ('Run ' + step['uses'] if 'uses' in step else None)
        if 'if' in step:
            conditions.setdefault(name, []).append(step['if'])
        if step.pop('silent', None):
            silent.append(name)
        step.clear()
    for line in text.splitlines() + ['end:']:
        code = re.sub(r'(^|\s)#.*$', '', line).rstrip()
        words = code.strip()
        if not words:
            continue
        indent = len(code) - len(code.lstrip(' '))
        # A step begins with a dash, and is over at the next one or at anything as far out. Its own words stand two further in.
        if at is None or indent <= at:
            over()
            at = indent if words.startswith('- ') else None
        if at == indent:
            indent, words = indent + 2, words[2:].strip()
        if at is not None and indent == at + 2 and (found := re.match(r'(name|uses|if):\s*(.+)', words)):
            step[found[1]] = found[2].strip('\'"')
        if 'continue-on-error' in words and not re.fullmatch(r'continue-on-error:\s*false', words):
            if at is None:
                silent.append(None)
            else:
                step['silent'] = True
    return conditions, silent


def fell_at(job):
    """Every step a job failed at; none where it failed and no step says so; None where it did not fail."""
    steps = [step['name'] for step in job.get('steps') or [] if step.get('conclusion') in ('failure', 'timed_out')]
    return steps if steps or job.get('conclusion') in ('failure', 'timed_out', 'startup_failure', 'action_required') else None


def excused(steps, log, rule, hosts):
    """Of a job that failed at [steps]: (why each of them tests nothing and may be started again, None), or (None, why not). One that a
    failed one stands beside is not excused by it."""
    if not steps:
        return None, 'no step of it says that it fell'
    if all(step in BEFORE + rule['only_fetches'] + rule['only_publishes'] for step in steps):
        return 'which tests nothing, and may be started again', None
    try:
        log = log()
    except CannotAsk:
        return None, 'its log is not to be had'
    if all(step in BEFORE + rule['only_fetches'] + rule['only_sends'] for step in steps):
        errors = [line for line in log.splitlines() if '##[error]' in line]
        if errors and all(UNSENT.search(line) for line in errors):
            return 'where GitHub did not take a file it was sent, and may be started again', None
        return None, 'its log does not say that GitHub did not take the file'
    host, why = only_refused(log, hosts, len(steps))
    return host and f'where {host} refused a download, and its log says of nothing else that fell', why


def judge_workflow(ask, repo, commit, file, rule, stands, hosts):
    """(why not, what is worth telling) of one workflow. No reason is a yes."""
    no, told = [], []
    path = f'.github/workflows/{file}'
    conditions, silent = steps_of(ask(f'repos/{repo}/contents/{path}?ref={commit}', raw=True))
    for name in silent:
        if name not in rule['only_reports']:
            no.append(f'{f"the step “{name}”" if name else "a job, or a step with no name,"} may fail there without a word')

    runs, asked = [], f'repos/{repo}/actions/workflows/{file}/runs'
    own = whole(ask, f'{asked}?head_sha={commit}', 'workflow_runs')
    # And the hundred newest of any commit, for those that stand for this one.
    given = {run['id'] for run in own}
    for run in own + [run for run in ask(f'{asked}?per_page=100&page=1')['workflow_runs'] if run['id'] not in given]:
        said = f'run {run["id"]}'
        if not stands(run['head_sha']):
            if run['id'] in given:
                told.append(f'{said} is of another commit')
        elif run['path'].split('@')[0] != path:
            told.append(f'{said} is of another workflow')
        elif (run.get('head_repository') or {}).get('full_name') != repo:
            told.append(f'{said} is another repository\'s')
        elif run['event'] not in EVENTS:
            told.append(f'{said} was started by {run["event"]}, which may test another tree')
        else:
            runs.append(run)
    for sha in sorted({run['head_sha'] for run in runs} - {commit}):
        told.append(f'{sha[:10]} stands for it: only documents changed since')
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
            steps = fell_at(job)
            which = f'{said}, attempt {job["run_attempt"]}: “{job["name"]}”'
            if job['name'] in rule['only_publishes']:
                continue
            if steps is not None:
                at = f' at {" and ".join(f"“{step}”" for step in steps)}' if steps else ''
                let, why = excused(steps, lambda: ask(f'repos/{repo}/actions/jobs/{job["id"]}/logs', raw=True), rule, hosts)
                if let:
                    told.append(f'{which} fell{at}, {let}')
                else:
                    no.append(f'{which} failed{at}. The mend is a new commit, not another try ({why})')
            elif job['conclusion'] == 'cancelled' and job.get('steps'):
                notes = ask(f'repos/{repo}/check-runs/{job["id"]}/annotations?per_page=100')
                if any(OUT_OF_TIME in (note.get('message') or '') for note in notes):
                    no.append(f'{which} ran out of its time, as a test that hangs does. The mend is a new commit, not another try')
                else:
                    told.append(f'{which} was stopped')
            elif job['conclusion'] == 'cancelled':
                told.append(f'{which} never began')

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


# A host that would not or could not give what was asked: too many callers, a fault of its own, no such name, no answer in time.
REFUSED = re.compile(r'(?:status(?: code)?|error|HTTP(?:/[\d.]+)?|got|response)[ :=]*(?:429|5\d\d)\b|UnknownHostException|Could not resolve host|'
                     r'Temporary failure in name resolution|Name or service not known|nodename nor servname|No such host is known|'
                     r'timed out|Timeout was reached|ETIMEDOUT')
# A test, a lint, a compiler or a comparison that found fault, in the words of cargo, Gradle, Kotlin and Python, and of the app's own walks:
# whatever is said to have failed but no task or build of Gradle's, which says why below, and none of cargo's "0 failed".
FELL = re.compile(r'^test .*\bFAILED|test result: FAILED|panicked at|^error(?:\[E\d+\])?:|^e: |^\S+\.\w+:\d+(?::\d+)?: error|There were failing tests|\b[1-9]\d* (?:tests? )?failed\b|'
                  r'^> Task \S*(?:Test|[Ll]int\w*|[Cc]heck|[Vv]erify\w*) FAILED|Assertion|Traceback \(most recent|Compilation error|could not compile|'
                  r'^(?!> Task |BUILD FAILED in |FAILURE: Build failed with |'
                  r'Execution failed for task |##\[warning\]|[Ww]arning: |Failed to save cache entry ).*(?<!\b0 )\b(?:FAILED|[Ff]ailed)\b|'
                  r'^\W*(?:FAIL|MISSED|LOST|WRONG|STOPPED|LEFT|BAD|not ok)\b|[✘✗✖]')
# What Gradle and Java say after the last cause of a failure.
AFTER = re.compile(r'\s*$|\s*at \S+\(.*\)$|\s*\.\.\. \d+ more$|\s*(?:Caused by|Cause \d+): .*|\s*> (?:Could not|There (?:is|are) \d+ more failures?|Run with|Get more help).*|'
                   r'\* (?:Try|Exception is):$|BUILD FAILED in .*|\d+ actionable tasks?: .*|\[Incubating\] Problems report .*|=+$')


def only_refused(log, hosts, fell):
    """Of the log of a job that failed at [fell] steps: (which host refused a download, None) where that and nothing else ended each
    of them; (None, why not) otherwise. Whatever is not plain is a no."""
    lines = []
    for line in log.lstrip('\ufeff').splitlines():
        line = re.sub(r'^\d{4}-\d\d-\d\dT[\d:.]+Z ?', '', line)
        # The step's own script, which GitHub shows in this colour before it runs; its first line names the step as well.
        line = re.sub(r'^(##\[group\]Run ).*', r'\1', line)
        if not line.startswith('\x1b[36;1m'):
            lines.append(re.sub(r'\x1b\[[\d;]*m', '', line))
    if 'Cleaning up orphan processes' not in lines:
        return None, 'its log is not whole'
    names = re.compile(r'(?<![\w.-])(' + '|'.join(map(re.escape, hosts)) + r')(?![\w-]|\.\w)')

    def refusal(line):
        found = names.search(line)
        return found[1] if found and REFUSED.search(line) else None
    ended = '##[error]Process completed with exit code '
    for line in lines:
        if (FELL.search(line) or line.startswith('##[error]') and not line.startswith(ended)) and not refusal(line):
            return None, f'its log says “{line.strip()[:120]}”'
    # Each step begins so in the log.
    steps, step = [], []
    for line in lines + ['##[group]Run ']:
        if line.startswith('##[group]Run '):
            steps.append(step)
            step = []
        step.append(line)
    failed = [step[:n] for step in steps for n, line in enumerate(step) if line.startswith(ended)]
    if len(failed) != fell:
        return None, f'its log ends {len(failed)} steps in a failure, and GitHub says {fell}'
    found = []
    for step in failed:
        at = [n for n, line in enumerate(step) if refusal(line)]
        if not at:
            return None, 'no host on the list refused a download at the step that failed'
        for line in step[at[-1] + 1:]:
            if not AFTER.match(line):
                return None, f'after the refused download its log says “{line.strip()[:120]}”'
        # Gradle tells each failure, of each try, by itself.
        for part in '\n'.join(step).split('* What went wrong:')[1:]:
            if not any(refusal(line) for line in part.split('* Try:')[0].splitlines()):
                return None, 'another failure stands beside the refused download'
        found.append(refusal(step[at[-1]]))
    return ', '.join(dict.fromkeys(found)), None


def lacks(run, jobs, rule, conditions):
    """Why [run] as it stands does not prove that everything passed."""
    if run['status'] != 'completed':
        return [f'it is not over ({run["status"]})']
    last = [job for job in jobs if job['run_attempt'] == run['run_attempt'] and job['name'] not in rule['only_publishes']]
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
            if step.get('conclusion') == 'success' or step['name'].startswith('Post ') or step['name'] in rule['only_publishes']:
                continue
            said = ' '.join(conditions.get(step['name'], []))
            # The same job on another system: “Rust (linux)” for “Rust (windows)”.
            kin = job['name'].split(' (')[0] + ' ('
            elsewhere = 'matrix.' in said and any(name == step['name'] and other.startswith(kin) for other, name in made)
            if step.get('conclusion') == 'skipped' and (elsewhere or 'cache-hit' in said):
                continue
            why.append(f'“{job["name"]}” did not make its step “{step["name"]}” ({step.get("conclusion")})')
    return why


def judge(ask, repo, commit, rules, main=False):
    """(whether every test passed on [commit], the lines that say why)."""
    lines, good = [], bool(rules['workflows'])
    if main:
        there = ask(f'repos/{repo}/git/ref/heads/main')['object']['sha']
        if there != commit:
            good = False
            lines.append(f'NO   main is {there}')
    stands = documents_alone(ask, repo, commit, rules)
    for file, rule in rules['workflows'].items():
        no, told = judge_workflow(ask, repo, commit, file, rule, stands, rules['hosts'])
        good = good and not no
        lines += [f'{"NO  " if no else "yes "} {file}'] + [f'       {one}' for one in no] + [f'       ({one})' for one in told]
    return good, lines


def main():
    asked = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asked.add_argument('commit')
    asked.add_argument('--main', action='store_true', help='it has to be what main is now, as well')
    asked.add_argument('--repo', default=os.environ.get('GITHUB_REPOSITORY') or 'kaiharimoto/kai-master-tool')
    asked = asked.parse_args()
    if not re.fullmatch(r'[0-9a-f]{40}', asked.commit):
        print('NO   a commit is named by its whole id, forty characters: git rev-parse <it>')
        return 1
    try:
        good, lines = judge(github, asked.repo, asked.commit, json.loads(RULES.read_text()), asked.main)
    except (CannotAsk, KeyError, TypeError) as why:
        print(f'NOT KNOWN: GitHub did not say it whole. {type(why).__name__}: {why}')
        return 2
    print('\n'.join(lines))
    print(f'{"YES: every test passed on" if good else "NO: nothing is to be released from"} {asked.commit}')
    return 0 if good else 1


if __name__ == '__main__':
    sys.exit(main())
