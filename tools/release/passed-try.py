#!/usr/bin/env python3
"""passed.py, tried on made-up answers of GitHub's: one thing wrong at a time, and each has to be refused for its own reason.

    python3 -I tools/release/passed-try.py             # the cases, and must-pass.json held to the workflows as they stand here
    python3 -I tools/release/passed-try.py --planted   # one mistake at a time planted in passed.py: some case has to fail for each
    python3 -I tools/release/passed-try.py --write     # the jobs in must-pass.json as the workflows have them now, and no step that is gone

What --write takes off the list is no longer asked for by a release, so its diff is read as a loosening. A step that only fetches is put
there by hand. It asks nothing of GitHub. It needs PyYAML, which GitHub's Ubuntu machines have.
"""
import copy, itertools, json, pathlib, re, subprocess, sys, types

HERE = pathlib.Path(__file__).resolve().parent
FLOWS = HERE.parents[1] / '.github' / 'workflows'
REPO, C, BEFORE, OTHER = 'made/up', 'c' * 40, 'b' * 40, 'd' * 40
SOURCE = (HERE / 'passed.py').read_text()
LIST = json.loads((HERE / 'must-pass.json').read_text())
RULES = LIST['workflows']
FLOWN = {}  # each workflow, read once
KEYS = ('only_fetches', 'only_sends', 'only_reports', 'only_publishes')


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
            yield name, leg, [(s.get('name') or 'Run ' + (s.get('uses') or s['run']).split('\n')[0], str(s.get('if') or '')) for s in job['steps']]


def sends(flow):
    """The steps that hand GitHub a file, by the name GitHub gives them."""
    return sorted({s.get('name') or 'Run ' + s['uses'] for job in flow['jobs'].values() for s in job['steps'] if (s.get('uses') or '').startswith('actions/upload-artifact@')})


class GitHub:
    """A made-up one: every workflow of the list has run whole on the commit, and [spoil] puts one thing wrong."""

    def __init__(self, yaml):
        self.main, self.pages, self.runs, self.jobs, self.notes, self.text = C, 100, {}, {}, {}, {}
        # The commit before, and what changed since.
        self.since = {BEFORE: ['docs/releases/9.9.9.md', 'docs/rust/R8.md']}
        self.logs = {}
        self.ids, self.short, self.moves, self.good = itertools.count(1000), False, False, {}
        for n, file in enumerate(RULES):
            self.text[file] = (FLOWS / file).read_text()
            self.runs[file] = []
            if file not in FLOWN:
                FLOWN[file] = yaml.safe_load(self.text[file])
            self.run(file, FLOWN[file])

    def run(self, file, flow=None, **other):
        """Another run of [file], whole and green."""
        id = next(self.ids)
        self.runs[file].append({'id': id, 'head_sha': C, 'path': f'.github/workflows/{file}', 'head_repository': {'full_name': REPO}, 'event': 'push',
                                'status': 'completed', 'conclusion': 'success', 'run_attempt': 1, 'head_branch': 'claude/a', **other})
        if flow:
            self.good[file] = [self.job(name, [{'name': 'Set up job', 'conclusion': 'success'}] + [
                {'name': step, 'conclusion': 'skipped' if self.skips(when, leg) else 'success'} for step, when in steps]) for name, leg, steps in expanded(flow)]
            for job in self.good[file]:
                if job['name'] in RULES[file]['only_publishes']:
                    job.update(conclusion='skipped', steps=[])
        self.jobs[id] = [self.job(j['name'], copy.deepcopy(j['steps']), conclusion=j['conclusion']) for j in self.good[file]]
        return id

    def job(self, name, steps, **other):
        id = next(self.ids)
        return {'id': id, 'name': name, 'status': 'completed', 'conclusion': 'success', 'run_attempt': 1, 'started_at': f'at {id}', 'steps': steps, **other}

    @staticmethod
    def skips(when, leg):
        is_, not_ = re.search(r"matrix\.name == '(\w[\w-]*)'", when), re.search(r"matrix\.name != '(\w[\w-]*)'", when)
        return bool(is_ and is_[1] != leg.get('name') or not_ and not_[1] == leg.get('name') or 'cache-hit' in when or 'inputs.' in when or when == 'matrix.cpu' and 'cpu' not in leg)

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

    def moved(self, file, commit):
        self.runs[file][0]['head_sha'] = commit

    def of(self, file, name):
        """The newest [name] of the first run of [file]."""
        return [j for j in self.jobs[self.runs[file][0]['id']] if j['name'] == name][-1]

    def fails(self, file, name, step, ends='failure'):
        job, run = self.of(file, name), self.runs[file][0]
        job['conclusion'] = run['conclusion'] = ends
        next(s for s in job['steps'] if s['name'] == step)['conclusion'] = 'failure'

    def refused(self, file, name, step, log, ends=1):
        """[name] falls at [step], and says [log]."""
        self.fails(file, name, step)
        job = self.of(file, name)
        self.logs[job['id']] = log
        for other in [s for s in job['steps'] if s['conclusion'] == 'success'][-ends + 1:] if ends > 1 else []:
            other['conclusion'] = 'failure'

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
            first = (page - 1) * self.pages - (self.moves and page > 1)
            part = found[first:first + self.pages]
            return {'total_count': len(found) + self.short, key: part}
        if found := re.fullmatch(rf'repos/{REPO}/contents/\.github/workflows/(.+)', path):
            assert raw and query == f'ref={C}', 'the workflow is read as it stands at the commit'
            return self.text[found[1]]
        if found := re.fullmatch(rf'repos/{REPO}/actions/workflows/(.+)/runs', path):
            of = re.search(r'head_sha=(\w+)', query)
            # What GitHub gives for one commit, and one it gives though it is another's (`stray`).
            return paged('workflow_runs', [r for r in self.runs[found[1]] if not of or r['head_sha'] == of[1] or r.get('stray')])
        if found := re.fullmatch(rf'repos/{REPO}/actions/runs/(\d+)/jobs', path):
            assert 'filter=all' in query, 'every attempt is asked for'
            return paged('jobs', self.jobs[int(found[1])])
        if found := re.fullmatch(rf'repos/{REPO}/check-runs/(\d+)/annotations', path):
            return self.notes.get(int(found[1]), [])
        if found := re.fullmatch(rf'repos/{REPO}/actions/jobs/(\d+)/logs', path):
            assert raw, 'a log is text'
            if (log := self.logs.get(int(found[1]), logged('test a_rule_holds ... FAILED', 'test result: FAILED. 3 passed; 1 failed'))) is None:
                raise self.gone('HTTP 410')
            return log
        if path == f'repos/{REPO}/git/ref/heads/main':
            return {'object': {'sha': self.main}}
        if path == f'repos/{REPO}/commits':
            assert f'sha={C}' in query
            return [{'sha': C}, {'sha': BEFORE}] if page == 1 else []
        if found := re.fullmatch(rf'repos/{REPO}/compare/(\w+)\.\.\.{C}', path):
            files = [one if isinstance(one, dict) else {'filename': one} for one in self.since.get(found[1], [])]
            return {'files': files[:300]}
        raise AssertionError(f'asked for {path}')



def logged(*said, script='tools/a-build.sh', more=''):
    """A job's log as GitHub writes it: a step that passed, and one that says [said] and fails."""
    lines = ['##[group]Run actions/checkout@v4', '##[endgroup]', 'HEAD is now at c0ffee', f'##[group]Run {script}', f'\x1b[36;1m{script}\x1b[0m', '##[endgroup]',
             *said, '##[error]Process completed with exit code 1.', *more.splitlines(), 'Post job cleanup.', 'Cleaning up orphan processes']
    return '\ufeff' + '\n'.join(f'2030-01-02T03:04:05.6789012Z {line}' for line in lines) + '\n'


def gradle(*why, status='429 from server: Too Many Requests', host='repo.maven.apache.org'):
    """A build of Gradle's that failed, by [why] or for a file it was refused."""
    why = why or [f"> Could not resolve a.made:up:1.\n   > Could not GET 'https://{host}/maven2/a/made/up-1.pom'. Received status code {status}", '> There is 1 more failure with an identical cause.']
    return ['> Task :core:compileTestKotlinJvm FAILED', '', 'FAILURE: Build failed with an exception.', '', '* What went wrong:', "Execution failed for task ':core:compileTestKotlinJvm'.",
            *'\n'.join(why).splitlines(), '', '* Try:', '> Run with --stacktrace option to get the stack trace.', '> Get more help at https://help.gradle.org.', '', 'BUILD FAILED in 16s', '7 actionable tasks: 7 executed']


WRAPPER = ['Downloading https://services.gradle.org/distributions/gradle-1.zip', '##[error]Exception in thread "main" java.net.UnknownHostException: services.gradle.org', '',
           '\tat java.base/java.net.Socket.connect(Socket.java:751)', '\tat org.gradle.wrapper.Install$1.call(SourceFile:8)', '\t... 7 more']

R, A, S, T = 'rust.yml', 'rust-android.yml', 'rust-switch-trial.yml', 'rust-release.yml'
WIN, MAC, LOUNGE, PORT = 'Rust (windows)', 'Rust (macos-arm64)', "The Lounge's page", 'Wrong ports are caught (7 of 12)'
CASES = []


def case(says, name):
    """[says]: what the answer has to say; None or a pair where it has to be a yes, and an exception's name where nobody can know."""
    return lambda spoil: CASES.append((name, says, spoil))


@case(None, 'everything passed')
def _(g): pass

@case(None, 'everything passed, told in many pages')
def _(g): g.pages = 5

@case(f'main is {OTHER}', 'main is another commit')
def _(g): g.main = OTHER

@case(None, 'the commit before was tested, and only documents changed since')
def _(g): g.moved(R, BEFORE)

@case('has not run on this commit', 'the same, and a line of the app')
def _(g):
    g.moved(R, BEFORE)
    g.since[BEFORE].append('rust/crates/neue-app/src/main.rs')

@case('has not run on this commit', 'the same, and a document a test reads')
def _(g):
    g.moved(R, BEFORE)
    g.since[BEFORE].append('docs/release/STORES.md')

@case('has not run on this commit', 'the same, and a file in a folder of documents that is none')
def _(g):
    g.moved(R, BEFORE)
    g.since[BEFORE].append('docs/release/rust-release-gate.patch')

@case('has not run on this commit', 'the same, and a document of a deeper folder, which is not on the list')
def _(g):
    g.moved(R, BEFORE)
    g.since[BEFORE].append('docs/rust/start/areas/ai.md')

@case('has not run on this commit', 'the same, and a test made into a document')
def _(g):
    g.moved(R, BEFORE)
    g.since[BEFORE].append({'filename': 'docs/rust/a.md', 'previous_filename': 'rust/crates/neue-app/tests/a.rs'})

@case('has not run on this commit', 'more files than GitHub names')
def _(g):
    g.moved(R, BEFORE)
    g.since[BEFORE] = [f'docs/rust/{n}.md' for n in range(300)] + ['rust/Cargo.toml']

@case('has not run on this commit', 'a commit with the same files that is not before this one')
def _(g):
    g.moved(R, OTHER)
    g.since[OTHER] = []

@case('failed at “Test”. The mend is a new commit', 'a test that failed, and a commit of words on top that is green')
def _(g):
    id = g.run(R)
    g.runs[R].reverse()
    g.runs[R][0]['head_sha'] = BEFORE
    g.jobs[id], g.jobs[g.runs[R][0]['id']] = g.jobs[id], g.jobs[g.runs[R][0]['id']]
    g.fails(R, WIN, 'Test')

@case(None, 'a release that was refused, or fell as it was published, beside a whole trial')
def _(g):
    g.fails(T, 'The version, its notes and the app itself', 'Published from main, with notes, and as the app')
    g.of(T, 'Both releases').update(conclusion='failure', steps=[{'name': 'Published', 'conclusion': 'failure'}])
    g.run(T)

@case('did not pass (failure)', 'a trial of the release whose package did not start')
def _(g): g.fails(T, 'Start (windows)', 'Install it, open it, and read what it says of itself')

@case('of its jobs did not run: Android', 'a trial of the switch without Android')
def _(g):
    id = g.runs[S][0]['id']
    g.jobs[id] = [j for j in g.jobs[id] if j['name'] != 'Android (emulator)']

@case('has not run on this commit', 'a workflow that never ran: the last push changed only words')
def _(g): g.runs[A] = []

@case('has not run on this commit', 'a green run of another commit')
def _(g): g.moved(R, OTHER)

@case('is of another commit', 'the same, given by GitHub as this one\'s')
def _(g): g.runs[R][0].update(head_sha=OTHER, stray=True)

@case('has not run on this commit', "main's newest green run, which is of another commit")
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

@case(('never began', 'YES'), 'a job that never got a machine, started again')
def _(g):
    g.stops(R, MAC, began=False, note='The job was not acquired by Runner of type hosted even after multiple attempts')
    g.of(R, LOUNGE).update(conclusion='skipped', steps=[])
    g.again(R, MAC, LOUNGE)

@case(('fell at “Install the pinned toolchain”, which tests nothing', 'YES'), 'a job that fell while it fetched, started again')
def _(g):
    g.fails(R, WIN, 'Install the pinned toolchain')
    g.again(R, WIN)

@case('failed at “Install the pinned toolchain” and “Test”. The mend is a new commit', 'a download that fell, and a test beside it, started again')
def _(g):
    g.fails(R, WIN, 'Install the pinned toolchain')
    g.fails(R, WIN, 'Test')
    g.again(R, WIN)

@case(('fell at “Set up job”, which tests nothing', 'YES'), 'a machine that could not be made ready')
def _(g):
    g.fails(R, WIN, 'Set up job')
    g.again(R, WIN)

@case('failed at “Set up job” and “Test”', 'the same, and a test')
def _(g):
    g.fails(R, WIN, 'Set up job')
    g.fails(R, WIN, 'Test')
    g.again(R, WIN)

def unsent(says, name, *said, beside=None):
    """A file for GitHub that did not arrive, and the job was green when it was started again."""
    @case(says, name)
    def _(g):
        g.refused(R, LOUNGE, SENDS, '\n'.join(f'2030-01-02T03:04:05.6789012Z {line}' for line in said))
        if beside:
            g.fails(R, LOUNGE, beside)
        g.again(R, LOUNGE)

SENDS = "Upload the Lounge's screenshots"
LOST = '##[error]Failed to CreateArtifact: Failed to make request after 5 attempts: Request timeout: /twirp/github.actions.results.api.v1.ArtifactService/CreateArtifact'
unsent((f'fell at “{SENDS}”, where GitHub did not take a file', 'YES'), 'a file GitHub did not take', LOST)
unsent('does not say that GitHub did not take the file', 'a file that was never made', '##[error]No files were found with the provided path: a.db. No artifacts will be uploaded.')
unsent('does not say that GitHub did not take the file', 'a file GitHub did not take, and another that was never made', LOST, '##[error]No files were found with the provided path: a.db. No artifacts will be uploaded.')
unsent('does not say that GitHub did not take the file', 'a file that did not arrive, and nobody says why', 'Uploading')
unsent('and “' + SENDS + '”. The mend', 'a file GitHub did not take, and a test beside it', LOST, beside='The Lounge end to end')

@case('did not pass (failure)', 'a job that fell while it fetched, and was left so')
def _(g): g.fails(R, WIN, 'Install the pinned toolchain')

def refusal(says, name, *said, ends=1, log=False, **more):
    """A build step that fell and said [said], and was green when its job was started again."""
    @case(says, name)
    def _(g):
        g.refused(R, WIN, 'Test', logged(*said, **more) if log is False else log, ends)
        g.again(R, WIN)

LET = 'refused a download, and its log says of nothing else that fell'
AT = 'fell at “Test”, where'
refusal((f'{AT} repo.maven.apache.org {LET}', 'YES'), 'a download refused in the middle of a build', *gradle())
refusal((f'repo.maven.apache.org {LET}', 'YES'), 'the same, asked for three times', *gradle(), 'A library could not be fetched: asked again in 30 seconds', *gradle(), 'asked again', *gradle())
refusal((f'plugins.gradle.org {LET}', 'YES'), 'a host with a fault of its own', *gradle(status='503 from server: Service Unavailable', host='plugins.gradle.org'))
refusal((f'services.gradle.org {LET}', 'YES'), 'a host whose name was not found', *WRAPPER)
refusal('no host on the list', 'a file that is not there, which is a fault of ours', *gradle(status='404 from server: Not Found'))
refusal('no host on the list', 'a host that is not on the list', *gradle(host='repo.example.org'))
refusal('no host on the list', 'one whose name only begins like it', *gradle(host='repo.maven.apache.org.example'))
refusal('no host on the list', 'one whose name only ends like it', *gradle(host='not-repo.maven.apache.org'))
refusal('no host on the list', 'a step that only names it in its script', 'Nothing was made', script='curl https://dl.google.com/a || echo timed out')
refusal('says “test a_rule_holds ... FAILED”', 'a refused download, and a test that fell', 'test a_rule_holds ... FAILED', *gradle())
refusal('says “error: this function has too many lines', 'a refused download, and a lint', 'error: this function has too many lines (104/100)', *gradle())
refusal('says “e: file:///a.kt', 'a refused download, and a line that does not build', 'e: file:///a.kt:1:1 Unresolved reference', *gradle())
refusal('says “thread', 'a refused download, and a comparison', "thread 'main' panicked at src/main.rs:1:1", *gradle())
refusal('says “##[error]the page is not the one', 'a refused download, and a fault the step said itself', '##[error]the page is not the one that is kept', *gradle())
for word in ('- **failed: the deck opened with 70 cards**', '**FAILED: the seal is broken**', '3 of 40 steps failed: 2, 5, 9', 'FAIL   7 a deck is saved: it was not', 'MISSED: a wrong port', 'LOST decks/a.json',
             '  ✘ [webkit] a duel', '  WRONG: no window came'):
    refusal(f'its log says “{word.strip()}”', f'a refused download, and a walk that says “{word.strip()}”', word, *gradle())
refusal((LET, 'YES'), "a refused download after tests that say none failed", 'test a_failed_run_is_said ... ok', 'test result: ok. 3 passed; 0 failed; 0 ignored', *gradle())
refusal('another failure stands beside', 'a refused download, and another failure of the same build', *gradle('> The committed fixtures are not what Kotlin answers.'), *gradle())
refusal('after the refused download its log says “BUILD SUCCESSFUL', 'a download that was refused and came when it was asked for again, and a failure after it', *gradle(), 'BUILD SUCCESSFUL in 9s', 'The committed fixtures are not what Kotlin answers')
refusal('ends 1 steps in a failure, and GitHub says 2', 'two steps that fell, of which the log tells one', *gradle(), ends=2)
refusal('no host on the list', 'two steps that fell, one by a refused download', *gradle(), ends=2, more='##[group]Run cargo xtask parity\n1 answer moved\n##[error]Process completed with exit code 1.')
refusal('its log is not whole', 'a log cut short', log=logged(*gradle()).replace('Cleaning up orphan processes', ''))
refusal('its log is not to be had', 'a log GitHub keeps no longer', log=None)

@case('did not pass (failure)', 'a download refused, and nobody asked again')
def _(g): g.refused(R, WIN, 'Test', logged(*gradle()))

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

@case('CannotAsk', 'a list that moved while it was read: a job told twice, and the red one left out')
def _(g):
    g.pages = 1
    g.fails(R, LOUNGE, 'Set up job')
    g.of(R, LOUNGE)['steps'][-1]['conclusion'] = 'failure'
    g.run(R)
    g.runs[R].reverse()
    g.moves = True

@case('KeyError', 'an answer of another shape')
def _(g): del g.runs[R][0]['event']


def tries(passed, yaml):
    """What went wrong of the cases, a line each."""
    wrong = []
    for name, says, spoil in CASES:
        world = GitHub(yaml)
        world.gone = passed.CannotAsk
        spoil(world)
        try:
            good, lines = passed.judge(world.ask, REPO, C, LIST, main=True)
            said = '\n'.join(lines)
        except (passed.CannotAsk, KeyError) as why:
            good, said = False, type(why).__name__
        except Exception as why:
            good, said = None, f'fell over: {type(why).__name__}: {why}'
        wants, says = (True, says and says[0]) if says is None or isinstance(says, tuple) else (False, says)
        if good is not wants or says and says not in said:
            wrong.append(f'{name}\n    has to be {wants}{f" and say “{says}”" if says else ""}, and said {good}:\n      ' + said.replace('\n', '\n      '))
    if passed.judge(GitHub(yaml).ask, REPO, C, {**LIST, 'workflows': {}})[0]:
        wrong.append('an empty list is a yes')
    return wrong


def fits(yaml):
    """must-pass.json against the workflows as they stand here. What only a release does may be named before it is there: two patches wait."""
    wrong = []
    for file, rule in RULES.items():
        flow = yaml.safe_load((FLOWS / file).read_text())
        jobs = list(expanded(flow))
        names, steps = [name for name, _, _ in jobs], {step for _, _, has in jobs for step, _ in has}
        if sorted(names) != sorted(rule['jobs'] + [name for name in rule['only_publishes'] if name in names]):
            wrong.append(f'{file}: its jobs and the list differ: {sorted(set(names) - set(rule["only_publishes"]) ^ set(rule["jobs"]))}')
        for key in KEYS:
            wrong += [f'{file}: nothing is called “{name}” ({key})' for name in rule[key] if key != 'only_publishes' and name not in steps]
        if sends(flow) != rule['only_sends']:
            wrong.append(f'{file}: the steps that send a file and the list differ: {sorted(set(sends(flow)) ^ set(rule["only_sends"]))}')
    # A workflow nobody asks says why.
    there, not_asked = {one.name for one in FLOWS.glob('*.y*ml')}, LIST['not_asked']
    wrong += [f'{file} is neither among the workflows a release asks nor among those it does not (not_asked), with why' for file in sorted(there - set(RULES) - set(not_asked))]
    wrong += [f'{file}: not_asked says why, and it is {"asked" if file in there else "not there"}' for file in sorted(not_asked) if file in RULES or file not in there]
    # No code opens one of the documents, as far as a line that names it says so.
    def git(*words):
        done = subprocess.run(['git', *words], cwd=HERE, capture_output=True, text=True)
        # One is grep's word for nothing found.
        if done.returncode > 1:
            raise OSError(done.stderr)
        return done.stdout.splitlines()
    named = re.compile(r'docs/[\w./-]+\.md')
    opens = re.compile(r'include_str|include_bytes|read(_|\(|Text|Bytes|Lines)|open\(|File\(|Path|join|test -|cat |cp |fs\.')
    # A name kept for later is a file's where nothing but a folder stands before it; in a sentence it is a word.
    kept = re.compile(r'const .*["\'/`]docs/')
    for line in git('grep', '-nIE', r'docs/[A-Za-z0-9_./-]+\.md', '--', ':/rust', ':/app', ':/tools/lounge', ':/tools/android', *(f':/.github/workflows/{file}' for file in RULES)):
        where, number, words = line.split(':', 2)
        if where.endswith('.md') or re.match(r'\s*(//|#|\*|/\*|<!--)', words) or not (opens.search(words) or kept.search(words)):
            continue
        for name in named.findall(words):
            if name not in LIST['but_read'] and any(re.fullmatch('[^/]*'.join(map(re.escape, one.split('*'))), name) for one in LIST['documents']):
                wrong.append(f'{where}:{number} may read {name}, which is among the documents: {words.strip()[:120]}')
    return wrong


# Each a mistake somebody could make in passed.py: what stands there, and what would stand instead.
PLANTED = [
    ("if 'Cleaning up orphan processes' not in lines:", 'if False:'),
    ("if found and REFUSED.search(line) else None", 'if found else None'),
    (r"r'(?<![\w.-])('", "r'('"),
    (r"r')(?![\w-]|\.\w)'", "r')'"),
    ("if not line.startswith('\\x1b[36;1m'):", 'if True:'),
    ("if (FELL.search(line) or line.startswith('##[error]')", "if (line.startswith('##[error]')"),
    ("if (FELL.search(line) or line.startswith('##[error]') and not line.startswith(ended))", 'if FELL.search(line)'),
    ("and not line.startswith(ended)) and not refusal(line):", 'and not line.startswith(ended)):'),
    ('if len(failed) != fell:', 'if False:'),
    (r'.*(?<!\b0 )\b(?:FAILED|[Ff]ailed)\b|', 'NEVER|'),
    (r'(?<!\b0 )', ''),
    (r'^\W*(?:FAIL|MISSED|LOST|WRONG|STOPPED|LEFT|BAD|not ok)\b', 'NEVER'),
    ('|[✘✗✖]', ''),
    ('        if not at:\n', '        if not at and len(failed) == 1:\n'),
    ('            if not AFTER.match(line):', '            if False:'),
    ("            if not any(refusal(line) for line in part.split('* Try:')[0].splitlines()):", '            if False:'),
    ("return None, 'its log is not to be had'", "return 'somebody', None"),
    ('                if let:\n', '                if True:\n'),
    ("if all(step in BEFORE + rule['only_fetches'] + rule['only_publishes'] for", "if any(step in BEFORE + rule['only_fetches'] + rule['only_publishes'] for"),
    ("if all(step in BEFORE + rule['only_fetches'] + rule['only_publishes'] for", "if all(step in BEFORE + rule['only_fetches'] for"),
    ("if all(step in BEFORE + rule['only_fetches'] + rule['only_publishes'] for", "if all(step in rule['only_fetches'] + rule['only_publishes'] for"),
    ("if all(step in BEFORE + rule['only_fetches'] + rule['only_publishes'] for", 'if False and all(step for'),
    ("if all(step in BEFORE + rule['only_fetches'] + rule['only_sends'] for", "if any(step in BEFORE + rule['only_fetches'] + rule['only_sends'] for"),
    ("if all(step in BEFORE + rule['only_fetches'] + rule['only_sends'] for", 'if False and all(step for'),
    ('if errors and all(UNSENT', 'if all(UNSENT'),
    ('if errors and all(UNSENT', 'if errors and any(UNSENT'),
    ("if len({one['id'] for one in found}) != len(found):", 'if False:'),
    ("if not stands(run['head_sha']):", 'if False:'),
    ('if sha in before:', 'if True:'),
    ('len(files) < 300 and', ''),
    ("name not in rules['but_read'] and", ''),
    ("file.get('previous_filename')", 'None'),
    ("'[^/]*'.join(", "'.*'.join("),
    ("if there != commit:", 'if False:'),
    ("            if job['name'] in rule['only_publishes']:\n                continue\n", ''),
    (" and job['name'] not in rule['only_publishes']]", ']'),
    (" or step['name'] in rule['only_publishes']:", ':'),
    ("elif run['path'].split('@')[0] != path:", 'elif False:'),
    ("elif (run.get('head_repository') or {}).get('full_name') != repo:", 'elif False:'),
    ("elif run['event'] not in EVENTS:", 'elif False:'),
    ("if run['status'] != 'completed':", 'if False:'),
    ("if run['conclusion'] != 'success':", 'if False:'),
    ("if job['status'] != 'completed' or job['conclusion'] != 'success':", 'if False:'),
    ('    if missing:\n', '    if False:\n'),
    ("if step.get('conclusion') in ('failure', 'timed_out')]", 'if False]'),
    ("if steps or job.get('conclusion') in ('failure',", "if steps or job.get('conclusion') in ('nothing',"),
    ("if steps or job.get('conclusion') in", "if job.get('conclusion') in"),
    ('    if not steps:\n', '    if False:\n'),
    ("elif job['conclusion'] == 'cancelled' and job.get('steps'):", 'elif False:'),
    ('if any(OUT_OF_TIME in', 'if not any(OUT_OF_TIME in'),
    ("if name not in rule['only_reports']:", 'if name and False:'),
    ("                silent.append(None)", "                pass"),
    ("                step['silent'] = True", "                pass"),
    ('indent == at + 2 and', ''),
    ("'Run ' + step['uses'] if 'uses' in step else None", 'None'),
    (r"not re.fullmatch(r'continue-on-error:\s*false', words)", 'True'),
    ("if not job.get('steps'):", 'if False:'),
    ("if step.get('conclusion') == 'skipped' and (elsewhere or 'cache-hit' in said):", "if step.get('conclusion') == 'skipped':"),
    ("if step.get('conclusion') == 'skipped' and (elsewhere or 'cache-hit' in said):", 'if elsewhere:'),
    ("elsewhere = 'matrix.' in said and any(", 'elsewhere = any('),
    ('other.startswith(kin)', 'True'),
    ("if len(found) >= answer['total_count']:", 'if True:'),
    ("if not answer[key] or page == 50:", 'if False and page == 50:'),
    ('jobs?filter=all', 'jobs?filter=latest'),
    ("if job['run_attempt'] == run['run_attempt'] and", 'if'),
    ('if passed is None:\n        for said', 'if False:\n        for said'),
    ("if not runs:\n", "if False:\n"),
    ('good = good and not no', 'good = not no'),
    ("[], bool(rules['workflows'])", '[], True'),
    ('contents/{path}?ref={commit}', 'contents/{path}?ref=main'),
    ('sorted(jobs, key=lambda j: j[\'run_attempt\']):', 'last_of(jobs):'),
]


def write(yaml):
    rules = {}
    for file, rule in RULES.items():
        flow = yaml.safe_load((FLOWS / file).read_text())
        jobs = list(expanded(flow))
        steps = {step for _, _, has in jobs for step, _ in has}
        names = [name for name, _, _ in jobs]
        rules[file] = {'jobs': [name for name in names if name not in rule['only_publishes']], **{key: [name for name in rule[key] if key == 'only_publishes' or name in steps] for key in KEYS}}
        rules[file]['only_sends'] = sends(flow)
        for key, was in rule.items():
            for sign, names in (('-', set(was) - set(rules[file][key])), ('+', set(rules[file][key]) - set(was))):
                for name in sorted(names):
                    print(f'{sign} {file} {key}: {name}')
    (HERE / 'must-pass.json').write_text(json.dumps({**LIST, 'workflows': rules, 'not_asked': {file: why for file, why in LIST['not_asked'].items() if (FLOWS / file).exists()}}, indent=2, ensure_ascii=False) + '\n')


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
