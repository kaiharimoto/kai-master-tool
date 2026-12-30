#!/usr/bin/env python3
"""passed.py, tried on made-up answers of GitHub's: one thing wrong at a time, and each has to be refused for its own reason.

    python3 -I tools/release/passed-try.py             # the cases, and must-pass.json held to the workflows as they stand here
    python3 -I tools/release/passed-try.py --planted   # one mistake at a time planted in passed.py: some case has to fail for each
    python3 -I tools/release/passed-try.py --write     # the jobs in must-pass.json as the workflows have them now, and no step that is gone

What --write takes off the list is no longer asked for by a release, so its diff is read as a loosening. A step that only fetches is put
there by hand. It asks nothing of GitHub. It needs PyYAML, which GitHub's Ubuntu machines have.
"""
import copy, itertools, json, pathlib, re, sys, types

HERE = pathlib.Path(__file__).resolve().parent
FLOWS = HERE.parents[1] / '.github' / 'workflows'
REPO, C, OTHER = 'made/up', 'c' * 40, 'd' * 40
SOURCE = (HERE / 'passed.py').read_text()
RULES = json.loads((HERE / 'must-pass.json').read_text())


def load(source):
    module = types.ModuleType('passed')
    module.__file__ = str(HERE / 'passed.py')
    exec(compile(source, 'passed.py', 'exec'), module.__dict__)
    return module


def expanded(flow):
    """Each job's name as GitHub writes it, with its steps by the name GitHub gives them."""
    for key, job in flow['jobs'].items():
        matrix = (job.get('strategy') or {}).get('matrix') or {}
        legs = matrix.get('include') or [dict(zip(matrix, leg)) for leg in itertools.product(*matrix.values())]
        for leg in legs or [{}]:
            name = re.sub(r'\$\{\{\s*matrix\.(\w+)\s*\}\}', lambda m: str(leg[m[1]]), job.get('name') or key)
            yield name, leg, [(s.get('name') or 'Run ' + s['uses'].split(' ')[0], str(s.get('if') or '')) for s in job['steps']]


class GitHub:
    """A made-up one: every workflow of the list has run whole on the commit, and [spoil] puts one thing wrong."""

    def __init__(self, yaml):
        self.main, self.pages, self.runs, self.jobs, self.notes, self.text = 'identical', 100, {}, {}, {}, {}
        self.ids, self.short, self.good = itertools.count(1000), False, {}
        for n, file in enumerate(RULES):
            self.text[file] = (FLOWS / file).read_text()
            self.runs[file] = []
            self.run(file, yaml.safe_load(self.text[file]))

    def run(self, file, flow=None, **other):
        """Another run of [file], whole and green."""
        id = next(self.ids)
        self.runs[file].append({'id': id, 'head_sha': C, 'path': f'.github/workflows/{file}', 'head_repository': {'full_name': REPO}, 'event': 'push',
                                'status': 'completed', 'conclusion': 'success', 'run_attempt': 1, 'head_branch': 'claude/a', **other})
        if flow:
            self.good[file] = [self.job(name, [{'name': 'Set up job', 'conclusion': 'success'}] + [
                {'name': step, 'conclusion': 'skipped' if self.skips(when, leg) else 'success'} for step, when in steps]) for name, leg, steps in expanded(flow)]
        self.jobs[id] = [self.job(j['name'], copy.deepcopy(j['steps'])) for j in self.good[file]]
        return id

    def job(self, name, steps, **other):
        id = next(self.ids)
        return {'id': id, 'name': name, 'status': 'completed', 'conclusion': 'success', 'run_attempt': 1, 'started_at': f'at {id}', 'steps': steps, **other}

    @staticmethod
    def skips(when, leg):
        is_, not_ = re.search(r"matrix\.name == '(\w[\w-]*)'", when), re.search(r"matrix\.name != '(\w[\w-]*)'", when)
        return bool(is_ and is_[1] != leg.get('name') or not_ and not_[1] == leg.get('name') or 'cache-hit' in when)

    def again(self, file, *names, ends='success'):
        """The run's jobs [names] started again: the others are listed in the new attempt with the hour they first ran at."""
        run = self.runs[file][0]
        run['run_attempt'] += 1
        for job in [j for j in self.jobs[run['id']] if j['run_attempt'] == run['run_attempt'] - 1]:
            new = {**copy.deepcopy(job), 'id': next(self.ids), 'run_attempt': run['run_attempt']}
            if job['name'] in names:
                new = self.job(job['name'], copy.deepcopy(next(j['steps'] for j in self.good[file] if j['name'] == job['name'])), run_attempt=run['run_attempt'], conclusion=ends)
            self.jobs[run['id']].append(new)
        run['conclusion'] = ends

    def of(self, file, name):
        """The newest [name] of the first run of [file]."""
        return [j for j in self.jobs[self.runs[file][0]['id']] if j['name'] == name][-1]

    def fails(self, file, name, step, ends='failure'):
        job, run = self.of(file, name), self.runs[file][0]
        job['conclusion'] = run['conclusion'] = ends
        next(s for s in job['steps'] if s['name'] == step)['conclusion'] = 'failure'

    def stops(self, file, name, began=True, note='The operation was canceled.'):
        job, run = self.of(file, name), self.runs[file][0]
        job['conclusion'] = run['conclusion'] = 'cancelled'
        self.notes[job['id']] = [{'message': note}]
        if began:
            job['steps'][-1]['conclusion'] = 'cancelled'
        else:
            job['steps'] = []

    def ask(self, path, raw=False):
        path, _, query = path.partition('?')
        page = int((re.search(r'(?:^|&)page=(\d+)', query) or [0, 1])[1])

        def paged(key, found):
            part = found[(page - 1) * self.pages:page * self.pages]
            return {'total_count': len(found) + self.short, key: part}
        if found := re.fullmatch(rf'repos/{REPO}/contents/\.github/workflows/(.+)', path):
            assert raw and query == f'ref={C}', 'the workflow is read as it stands at the commit'
            return self.text[found[1]]
        if found := re.fullmatch(rf'repos/{REPO}/actions/workflows/(.+)/runs', path):
            return paged('workflow_runs', self.runs[found[1]])
        if found := re.fullmatch(rf'repos/{REPO}/actions/runs/(\d+)/jobs', path):
            assert 'filter=all' in query, 'every attempt is asked for'
            return paged('jobs', self.jobs[int(found[1])])
        if found := re.fullmatch(rf'repos/{REPO}/check-runs/(\d+)/annotations', path):
            return self.notes.get(int(found[1]), [])
        if path == f'repos/{REPO}/compare/{C}...main':
            return {'status': self.main}
        raise AssertionError(f'asked for {path}')


R, A = 'rust.yml', 'rust-android.yml'
WIN, MAC, LOUNGE, PORT = 'Rust (windows)', 'Rust (macos-arm64)', "The Lounge's page", 'Wrong ports are caught (7 of 12)'
CASES = []


def case(says, name):
    """[says]: what the answer has to say; None where it has to be a yes, and an exception's name where nobody can know."""
    return lambda spoil: CASES.append((name, says, spoil))


@case(None, 'everything passed')
def _(g): pass

@case(None, 'everything passed, told in many pages')
def _(g): g.pages = 5

@case(None, 'main has gone on since')
def _(g): g.main = 'ahead'

@case('it is not on main', 'a commit beside main')
def _(g): g.main = 'diverged'

@case('it is not on main', 'a commit main has not reached')
def _(g): g.main = 'behind'

@case('has not run on this commit', 'a workflow that never ran: the last push changed only words')
def _(g): g.runs[A] = []

@case('is of another commit', 'a green run of another commit, though GitHub gave it')
def _(g): g.runs[R][0]['head_sha'] = OTHER

@case('is of another commit', "main's newest green run, which is of the commit before")
def _(g): g.runs[R][0].update(head_sha=OTHER, head_branch='main')

@case('is of another workflow', 'a green run of another workflow')
def _(g): g.runs[R][0]['path'] = '.github/workflows/pages.yml'

@case("another repository's", 'a green run of a copy of the repository')
def _(g): g.runs[R][0]['head_repository'] = {'full_name': 'some/body'}

@case('started by pull_request', "a pull request's run, whose tree is not the commit's")
def _(g): g.runs[R][0]['event'] = 'pull_request'

@case('it is not over', 'a run that is still going, with every job so far green')
def _(g): g.runs[R][0].update(status='in_progress', conclusion=None)

@case('did not pass (in_progress)', 'a job that is still going in a run said to be over')
def _(g): g.of(R, MAC).update(status='in_progress', conclusion=None)

@case('did not pass (cancelled)', 'a run that was stopped')
def _(g): g.stops(R, WIN)

@case('it ended as cancelled', 'a run stopped with every job over')
def _(g): g.runs[R][0]['conclusion'] = 'cancelled'

@case('of its jobs did not run: Wrong ports', 'the wrong ports left out, as a run by hand from another branch does')
def _(g):
    id = g.runs[R][0]['id']
    g.jobs[id] = [j for j in g.jobs[id] if not j['name'].startswith('Wrong ports')] + [g.job('Wrong ports are caught (${{ matrix.shard }} of 12)', [], conclusion='skipped')]

@case('did not pass (skipped)', 'a job skipped under a green run')
def _(g): g.of(R, LOUNGE).update(conclusion='skipped', steps=[])

@case('did not pass (failure)', 'a job that failed under a green run')
def _(g):
    g.fails(R, PORT, 'Every wrong port fails its lane')
    g.runs[R][0]['conclusion'] = 'success'

@case('“A new job” failed', 'a new job that is not on the list, and fails')
def _(g): g.jobs[g.runs[R][0]['id']].append(g.job('A new job', [{'name': 'x', 'conclusion': 'failure'}], conclusion='failure'))

@case('did not make its step “Test” (skipped)', 'the tests skipped under a green job')
def _(g): next(s for s in g.of(R, WIN)['steps'] if s['name'] == 'Test')['conclusion'] = 'skipped'

@case('did not make its step “Format” (skipped)', 'a step that is for one system, skipped there too')
def _(g): next(s for s in g.of(R, 'Rust (linux)')['steps'] if s['name'] == 'Format')['conclusion'] = 'skipped'

@case('did not make its step “Where Windows keeps libclang”', 'the same, though another job has a step of that name')
def _(g): next(s for s in g.of(R, WIN)['steps'] if s['name'] == 'Where Windows keeps libclang')['conclusion'] = 'skipped'

@case('did not make its step “Test” (None)', 'a step that never ended under a green job')
def _(g): next(s for s in g.of(R, MAC)['steps'] if s['name'] == 'Test')['conclusion'] = None

@case('says none of its steps', 'a green job that says none of its steps')
def _(g): g.of(R, MAC)['steps'] = []

@case('failed at “Test”', 'a step that failed under a green job, as far as GitHub says it')
def _(g): next(s for s in g.of(R, MAC)['steps'] if s['name'] == 'Test')['conclusion'] = 'failure'

@case('“Test” may fail there without a word', 'the same where GitHub calls it passed: the workflow lets it fail')
def _(g): g.text[R] = g.text[R].replace('      - name: Test\n', '      - name: Test\n        continue-on-error: true\n')

@case('may fail there without a word', 'a step that says so before its name')
def _(g): g.text[R] = g.text[R].replace('      - name: Test\n', '      - continue-on-error: ${{ true }}\n        name: Test\n')

@case('a job, or a step with no name', 'a whole job that may fail')
def _(g): g.text[A] = g.text[A].replace('  walk:\n', '  walk:\n    continue-on-error: true\n')

@case(None, 'one that says it may not')
def _(g): g.text[A] = g.text[A].replace('  walk:\n', '  walk:\n    continue-on-error: false\n')

@case('failed at “Test”. The mend is a new commit', 'a red job alone started again until it was green')
def _(g):
    g.fails(R, WIN, 'Test')
    g.again(R, WIN)

@case('failed at “Test”. The mend is a new commit', 'the same, and another job started again after it')
def _(g):
    g.fails(R, WIN, 'Test')
    g.again(R, WIN)
    g.again(R, MAC)

@case('failed at “Test”. The mend is a new commit', 'everything run again and green, after a red run')
def _(g):
    g.fails(R, WIN, 'Test')
    g.run(R)

@case('failed at “Test”. The mend is a new commit', 'a red run after the green one')
def _(g):
    g.run(R)
    g.fails(R, WIN, 'Test')
    g.runs[R].reverse()

@case('failed at “Test”. The mend is a new commit', 'a run stopped once a test of it had failed, and green when it was run again')
def _(g):
    g.fails(R, WIN, 'Test')
    g.of(R, WIN)['conclusion'] = g.runs[R][0]['conclusion'] = 'cancelled'
    g.run(R)

@case('failed at “Test”. The mend is a new commit', 'a run that is still going and has failed already, beside a green one')
def _(g):
    g.run(R)
    g.fails(R, WIN, 'Test')
    g.of(R, WIN).update(status='in_progress', conclusion=None)
    g.runs[R][0].update(status='in_progress', conclusion=None)

@case('ran out of its time', 'a test that hung until its time was up, and was started again')
def _(g):
    g.stops(R, WIN, note='The job running on runner GitHub Actions 7 has exceeded the maximum execution time of 240 minutes.')
    g.again(R, WIN)

@case('“Rust (windows)” failed. The mend', 'a machine lost in the middle, which a test that eats its memory looks like too')
def _(g):
    g.of(R, WIN).update(conclusion='failure', steps=[{'name': 'Test', 'conclusion': None}])
    g.runs[R][0]['conclusion'] = 'failure'
    g.run(R)

@case(None, 'a job that never got a machine, started again')
def _(g):
    g.stops(R, MAC, began=False, note='The job was not acquired by Runner of type hosted even after multiple attempts')
    g.of(R, LOUNGE).update(conclusion='skipped', steps=[])
    g.again(R, MAC, LOUNGE)

@case(None, 'a job that fell while it fetched, started again')
def _(g):
    g.fails(R, WIN, 'Install the pinned toolchain')
    g.fails(R, WIN, 'Test')
    g.again(R, WIN)

@case('did not pass (failure)', 'a job that fell while it fetched, and was left so')
def _(g): g.fails(R, WIN, 'Install the pinned toolchain')

@case(None, 'a run stopped by hand, and a whole one after it')
def _(g):
    g.stops(R, WIN)
    g.run(R)

@case(None, "a whole run, and main's own beside it still going")
def _(g):
    id = g.run(R, status='in_progress', conclusion=None, head_branch='main')
    g.jobs[id] = g.jobs[id][:3]

@case('of its jobs did not run', 'two runs, each of which left out what the other did')
def _(g):
    second = g.run(R)
    first = g.runs[R][0]['id']
    g.jobs[first] = [j for j in g.jobs[first] if j['name'] != WIN]
    g.jobs[second] = [j for j in g.jobs[second] if j['name'] != MAC]

@case('CannotAsk', 'fewer jobs came than GitHub says there are')
def _(g): g.short = True

@case('KeyError', 'an answer of another shape')
def _(g): del g.runs[R][0]['event']


def tries(passed, yaml):
    """What went wrong of the cases, a line each."""
    wrong = []
    for name, says, spoil in CASES:
        world = GitHub(yaml)
        spoil(world)
        try:
            good, lines = passed.judge(world.ask, REPO, C, RULES, on_main=True)
            said = '\n'.join(lines)
        except (passed.CannotAsk, KeyError) as why:
            good, said = False, type(why).__name__
        except Exception as why:
            good, said = None, f'fell over: {type(why).__name__}: {why}'
        if good is not (says is None) or says and says not in said:
            wrong.append(f'{name}\n    has to {"be a yes" if says is None else f"say “{says}”"}, and said {good}:\n      ' + said.replace('\n', '\n      '))
    if passed.judge(GitHub(yaml).ask, REPO, C, {})[0]:
        wrong.append('an empty list is a yes')
    return wrong


def fits(yaml):
    """must-pass.json against the workflows as they stand here."""
    wrong = []
    for file, rule in RULES.items():
        flow = yaml.safe_load((FLOWS / file).read_text())
        jobs = list(expanded(flow))
        names, steps = [name for name, _, _ in jobs], {step for _, _, has in jobs for step, _ in has}
        if sorted(names) != sorted(rule['jobs']):
            wrong.append(f'{file}: its jobs and the list differ: {sorted(set(names) ^ set(rule["jobs"]))}')
        for key in ('only_fetches', 'only_reports'):
            wrong += [f'{file}: no step is called “{name}” ({key})' for name in rule[key] if name not in steps]
    return wrong


# Each a mistake somebody could make in passed.py: what stands there, and what would stand instead.
PLANTED = [
    ("if run['head_sha'] != commit:", 'if False:'),
    ("elif run['path'].split('@')[0] != path:", 'elif False:'),
    ("elif (run.get('head_repository') or {}).get('full_name') != repo:", 'elif False:'),
    ("elif run['event'] not in EVENTS:", 'elif False:'),
    ("if run['status'] != 'completed':", 'if False:'),
    ("if run['conclusion'] != 'success':", 'if False:'),
    ("if job['status'] != 'completed' or job['conclusion'] != 'success':", 'if False:'),
    ('    if missing:\n', '    if False:\n'),
    ("if step.get('conclusion') in ('failure', 'timed_out'):", 'if False:'),
    ("return '' if job.get('conclusion') in ('failure',", "return '' if job.get('conclusion') in ('nothing',"),
    ("if step is not None and step in rule['only_fetches']:", 'if step is not None:'),
    ("if step is not None and step in rule['only_fetches']:", 'if False:'),
    ("elif job['conclusion'] == 'cancelled' and job.get('steps'):", 'elif False:'),
    ('if any(OUT_OF_TIME in', 'if not any(OUT_OF_TIME in'),
    ("if name not in rule['only_reports']:", 'if name and False:'),
    ("            silent.append(name)", "            name and silent.append(name)"),
    (r"not re.fullmatch(r'continue-on-error:\s*false', words)", 'True'),
    ("if not job.get('steps'):", 'if False:'),
    ("if step.get('conclusion') == 'skipped' and (elsewhere or 'cache-hit' in said):", "if step.get('conclusion') == 'skipped':"),
    ("if step.get('conclusion') == 'skipped' and (elsewhere or 'cache-hit' in said):", 'if elsewhere:'),
    ("elsewhere = 'matrix.' in said and any(", 'elsewhere = any('),
    ('other.startswith(kin)', 'True'),
    ("if stands not in ('identical', 'ahead'):", 'if False:'),
    ("if stands not in ('identical', 'ahead'):", "if stands != 'identical':"),
    ("if len(found) >= answer['total_count']:", 'if True:'),
    ("if not answer[key] or page == 50:", 'if False and page == 50:'),
    ('jobs?filter=all', 'jobs?filter=latest'),
    ("last = [job for job in jobs if job['run_attempt'] == run['run_attempt']]", 'last = jobs'),
    ('if passed is None:\n        for said', 'if False:\n        for said'),
    ("if not runs:\n", "if False:\n"),
    ('good = good and not no', 'good = not no'),
    ('[], bool(rules)', '[], True'),
    ('contents/{path}?ref={commit}', 'contents/{path}?ref=main'),
    ('sorted(jobs, key=lambda j: j[\'run_attempt\']):', 'last_of(jobs):'),
]


def write(yaml):
    rules = {}
    for file, rule in RULES.items():
        jobs = list(expanded(yaml.safe_load((FLOWS / file).read_text())))
        steps = {step for _, _, has in jobs for step, _ in has}
        rules[file] = {'jobs': [name for name, _, _ in jobs], **{key: [name for name in rule[key] if name in steps] for key in ('only_fetches', 'only_reports')}}
        for key, was in rule.items():
            for sign, names in (('-', set(was) - set(rules[file][key])), ('+', set(rules[file][key]) - set(was))):
                for name in sorted(names):
                    print(f'{sign} {file} {key}: {name}')
    (HERE / 'must-pass.json').write_text(json.dumps(rules, indent=2, ensure_ascii=False) + '\n')


def main():
    import yaml
    if sys.argv[1:] == ['--write']:
        return write(yaml)
    if sys.argv[1:] == ['--planted']:
        if tries(load(SOURCE), yaml):
            sys.exit('First the cases themselves: run it without --planted.')
        missed = 0
        for old, new in PLANTED:
            assert SOURCE.count(old) == 1, f'{SOURCE.count(old)} of: {old}'
            source = SOURCE.replace(old, new).replace('last_of(jobs)', "[j for j in jobs if j['run_attempt'] == run['run_attempt']]")
            if new == 'if False and page == 50:':
                # It would ask for ever: the made-up GitHub says so instead.
                source = source.replace('page += 1', 'page += 1\n        assert page < 60')
            wrong = tries(load(source), yaml)
            missed += not wrong
            print(f'{"seen  " if wrong else "MISSED"} {old.strip()[:90]}  →  {new.strip()[:40]}' + (f'   ({len(wrong)})' if wrong else ''))
        print(f'{len(PLANTED) - missed} of {len(PLANTED)} planted mistakes were seen')
        return 1 if missed else 0
    wrong = fits(yaml) or tries(load(SOURCE), yaml)
    for one in wrong:
        print('BAD  ' + one)
    print(f'{len(wrong)} wrong' if wrong else f'{len(CASES)} cases, each answered for its own reason, and the list is of the workflows as they stand')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
