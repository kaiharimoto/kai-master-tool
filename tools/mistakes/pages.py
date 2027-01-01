#!/usr/bin/env python3
"""Every small mistake the pages' lines could hold, in one build, tried against the pages' own tests. See README.md beside this.

  pages.py build <path>… [--from <commit>]   the files under neue-pages/src/<path>…, or only their lines changed since <commit>
  pages.py try [--of N] [--seed N] [id…]     N of them, chosen by the seed, or those named
  pages.py try --left                        those that run.py's lanes let through, of neue-core: what neither notices is left
  pages.py show [path]                       each one that got through

MISTAKES_CRATE=neue-ai does the same to another crate, against its own tests.
"""
import argparse, concurrent.futures, glob, os, random, resource, shutil, subprocess, sys, threading

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import run

CRATE = os.environ.get('MISTAKES_CRATE', 'neue-pages')
OUT = os.environ.get('MISTAKES_DIR', f"{run.REPO}/rust/target/mistakes-{CRATE.removeprefix('neue-')}")
COPY, TARGET = OUT + '/copy/rust', OUT + '/target'
PAGES = f'rust/crates/{CRATE}/src/'
# What compares whole pictures is slow, and says little of what a press does.
SLOW = ('_shots', 'pixels')
SWITCH = '''
/// Which mistake is switched on, and which were reached.
#[allow(missing_docs)]
pub mod mutate {
    use std::io::Write as _;
    use std::sync::LazyLock;
    use std::sync::atomic::{AtomicU8, Ordering};
    static ACTIVE: LazyLock<u32> = LazyLock::new(|| std::env::var("MISTAKE").ok().and_then(|n| n.parse().ok()).unwrap_or(0));
    static REACHED: LazyLock<Option<std::path::PathBuf>> = LazyLock::new(|| std::env::var_os("REACHED").map(Into::into));
    static HIT: [AtomicU8; SIZE] = [const { AtomicU8::new(0) }; SIZE];
    pub fn on(id: u32) -> bool {
        if let Some(path) = &*REACHED
            && HIT[id as usize].swap(1, Ordering::Relaxed) == 0
        {
            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
            file.write_all(format!("{id}\\n").as_bytes()).unwrap();
        }
        *ACTIVE == id
    }
}
'''


def wanted(paths, since):
    """{file: [(first, last)]}: the whole of each file under `paths`, or its lines changed since a commit."""
    if since:
        run.CORE = PAGES
        return run.changed(since, paths)
    root, out = f'{run.REPO}/{PAGES}', {}
    for path in paths:
        # A file with or without its ending, or all of a folder.
        own = [f for f in (root + path, f'{root}{path}.rs') if os.path.isfile(f)]
        for f in own + sorted(glob.glob(f'{root}{path}/**/*.rs', recursive=True)):
            out[f[len(root):]] = [(1, 10**6)]
    return out


def where_set(stdout):
    """The mistakes where a name was set, for an error at its use: a number's type is worked out from both."""
    out = set()
    for line in stdout.splitlines():
        m = run.json.loads(line) if line.startswith('{') else {}
        spans = [s for s in m.get('message', {}).get('spans', []) if s['is_primary']] if m.get('reason') == 'compiler-message' and m['message']['level'] == 'error' else []
        for s in spans[:1]:
            src = open(f"{COPY}/{s['file_name']}").read().split('\n')
            at, name = s['line_start'] - 1, s['text'][0]['text'][s['column_start'] - 1:s['column_end'] - 1]
            sets = [i for i in range(at) if run.re.match(rf'\s*let (mut )?{run.re.escape(name)}\b', src[i])]
            if sets:
                end = next((i for i in range(sets[-1], at) if src[i].rstrip().endswith(';')), sets[-1])
                out |= set(map(int, run.re.findall(r'mutate::on\((\d+)u32\)', '\n'.join(src[sets[-1]:end + 1]))))
    return out


def building():
    return dict(os.environ, CARGO_TARGET_DIR=TARGET, RUSTFLAGS='-Awarnings', CARGO_INCREMENTAL='0', CARGO_PROFILE_DEV_OPT_LEVEL='1', CARGO_PROFILE_DEV_DEBUG='0')


def programs(stdout):
    all = [m['executable'] for m in map(run.json.loads, filter(lambda l: l.startswith('{'), stdout.splitlines())) if m.get('executable') and m['profile']['test']]
    return [t for t in all if not any(s in os.path.basename(t) for s in SLOW)]


def also(crate):
    """The tests of a crate that stands on this one, asked too from now on."""
    r = subprocess.run(['cargo', 'test', '--no-run', '--tests', '-p', crate, '--message-format=json'], cwd=COPY, env=building(), capture_output=True, text=True)
    if r.returncode:
        sys.exit(r.stderr[-3000:])
    reach(programs(r.stdout), 'a')


def build(paths, since, only=''):
    # The whole crate's programs take 20 GB or more: a small disk has room for some of them.
    asked = ['--lib', *(a for name in only.split(',') for a in ('--test', name))] if only else ['--tests']
    files = wanted(paths, since)
    if not files:
        sys.exit('no such lines')
    tool = subprocess.run(['cargo', 'build', '--release', '--locked', '--quiet'], cwd=run.HERE + '/instrument', env=dict(os.environ, CARGO_TARGET_DIR=OUT + '/instrument'))
    if tool.returncode:
        sys.exit('the instrumenter does not build')
    os.makedirs(OUT + '/copy', exist_ok=True)
    for d in ('fixtures', 'app', 'docs', 'tools'):
        if not os.path.islink(f'{OUT}/copy/{d}'):
            os.symlink(f'{run.REPO}/{d}', f'{OUT}/copy/{d}')
    shutil.rmtree(COPY, ignore_errors=True)
    shutil.copytree(run.REPO + '/rust', COPY, ignore=shutil.ignore_patterns('target'))
    shutil.rmtree(OUT + '/plain', ignore_errors=True)
    shutil.copytree(f'{run.REPO}/{PAGES}', OUT + '/plain')
    run.edit(f'{COPY}/crates/{CRATE}/Cargo.toml', lambda s: s.replace('[lints]\nworkspace = true\n', ''))
    src = f'{COPY}/crates/{CRATE}/src/'
    with open(OUT + '/list', 'w') as f:
        for name, ranges in files.items():
            f.write(f"{OUT}/plain/{name}\t{src}{name}\t{name}\t{','.join(f'{a}-{b}' for a, b in ranges)}\n")
    open(OUT + '/skip', 'w').close()
    root = open(src + 'lib.rs').read()
    env = building()
    run.COPY, checking = COPY, True
    for turn in range(80):
        n = int(subprocess.run([OUT + '/instrument/release/instrument', OUT + '/plain', OUT + '/list', OUT + '/skip', OUT + '/table'], stdout=subprocess.PIPE, text=True, check=True).stdout)
        # Written anew at each turn where its own lines are among those asked for.
        root = open(src + 'lib.rs').read() if 'lib.rs' in files else root
        open(src + 'lib.rs', 'w').write(root + SWITCH.replace('SIZE', str(n + 1)))
        if turn == 0:
            print(f'{n} mistakes in {len(files)} files', flush=True)
        r = subprocess.run(['cargo', *(['check', '--lib'] if checking else ['test', '--no-run', *asked]), '-p', CRATE, '--message-format=json'], cwd=COPY, env=env, capture_output=True, text=True)
        if r.returncode == 0 and not checking:
            open(OUT + '/tests', 'w').write('\n'.join(programs(r.stdout)))
            print(f"built: {len(open(OUT + '/skip').read().split())} of them do not compile and are left out")
            return reach(open(OUT + '/tests').read().split(), 'w')
        if r.returncode == 0:
            checking = False
            continue
        bad, others, errors = run.blame(r.stdout, turn)
        print(f'turn {turn + 1}: {errors} errors, {len(bad)} left out', flush=True)
        bad = bad or where_set(r.stdout)
        if not bad:
            sys.exit('\n'.join(others[:3]) or r.stderr[-3000:])
        open(OUT + '/skip', 'a').write(' '.join(map(str, sorted(bad))) + ' ')
    sys.exit('it still does not compile')


def ask(program, *names, mistake=None, reached=None):
    """The first of these tests of one program to fail, none where they pass, with a mistake on; or, with none, what it reaches."""
    env = {k: v for k, v in os.environ.items() if k not in ('MISTAKE', 'REACHED')}
    env.update({'MISTAKE': str(mistake)} if mistake else {}, **({'REACHED': reached} if reached else {}))
    args = [program, '--exact', *names, '--test-threads=1']
    # A mistake may fill the memory without end: it is stopped at three gigabytes, and that is noticed.
    least = lambda: resource.setrlimit(resource.RLIMIT_DATA, (3 << 30, 3 << 30))
    with subprocess.Popen(args, preexec_fn=least, cwd=f'{COPY}/crates/{CRATE}', env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, errors='replace') as r:
        late = threading.Event()
        end = threading.Timer(300 + 3 * len(names), lambda: (late.set(), r.kill()))
        end.start()
        # One that fails is enough: the rest are not waited for.
        failed = next((m[1] for m in map(lambda line: run.re.match(r'test (\S+) \.\.\. FAILED', line), r.stdout) if m), None)
        if failed:
            r.kill()
        r.wait()
        end.cancel()
    return failed or ('no end' if late.is_set() else None if r.returncode == 0 else 'the program stopped')


def reach(programs, how):
    """Each test alone, with no mistake on: the mistakes whose place it comes by."""
    shutil.rmtree(OUT + '/reach', ignore_errors=True)
    os.makedirs(OUT + '/reach')
    tests = []
    for program in programs:
        listed = subprocess.run([program, '--list'], cwd=f'{COPY}/crates/{CRATE}', capture_output=True, text=True).stdout
        tests += [(program, line[:-6]) for line in listed.splitlines() if line.endswith(': test')]
    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        fine = list(pool.map(lambda t: ask(*t[1], reached=f'{OUT}/reach/{t[0]}') is None, enumerate(tests)))
    with open(OUT + '/reached', how) as f:
        for i, (program, name) in enumerate(tests):
            if not fine[i]:
                print('left out, it fails with no mistake on:', name)
            elif os.path.exists(f'{OUT}/reach/{i}'):
                f.write(f"{program}\t{name}\t{' '.join(open(f'{OUT}/reach/{i}').read().split())}\n")
    print(f'{len(tests)} tests')


def left():
    """What the lanes let through, by this build's own numbers: a mistake is the same where its place and its words are."""
    if CRATE != 'neue-core':
        sys.exit('the lanes ask neue-core alone: MISTAKES_CRATE=neue-core')
    rows = lambda out: [line.rstrip('\n').split('\t') for line in open(out + '/table')]
    # The same words may stand twice in one line: the first is then the first.
    def keyed(out):
        seen = {}
        for r in rows(out):
            n = seen[(r[1], r[3])] = seen.get((r[1], r[3]), 0) + 1
            yield (r[1], r[3], n), int(r[0])
    ours = dict(keyed(OUT))
    through = {int(r[0]) for r in run.results(run.OUT + '/out') if r[1] != 'K'}
    there = [key for key, i in keyed(run.OUT) if i in through]
    skip = set(map(int, open(OUT + '/skip').read().split()))
    ids = [ours[key] for key in there if key in ours and ours[key] not in skip]
    gone = sum(key not in ours for key in there)
    print(f'{len(ids)} let through by the lanes' + (f'; {gone} more are of lines this build does not hold' if gone else ''), flush=True)
    return ids or sys.exit('nothing is left')


def attempt(of, seed, ids, most):
    by, asked = {}, {}
    # The tests that come by the fewest places are the ones about them: they are asked first.
    for program, name, hits in sorted((line.rstrip('\n').split('\t') for line in open(OUT + '/reached')), key=lambda r: len(r[2])):
        for i in hits.split():
            asked[i] = asked.get(i, 0) + 1
            if most and asked[i] > most:
                continue
            by.setdefault(int(i), {}).setdefault(program, []).append(name)
    skip = set(map(int, open(OUT + '/skip').read().split()))
    table = {int(r[0]): r[1:] for r in (line.rstrip('\n').split('\t') for line in open(OUT + '/table'))}
    every = [i for i in table if i not in skip]
    chosen = list(map(int, ids)) or sorted(random.Random(seed).sample(every, min(of, len(every))))

    def one(i):
        for program, names in by.get(i, {}).items():
            noticed = ask(program, *names, mistake=i)
            if noticed:
                return i, 'K', noticed
        return i, 'S' if i in by else 'U', ''

    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool, open(OUT + '/out', 'w') as f:
        for i, kind, name in pool.map(one, chosen):
            f.write(f"{i}\t{kind}\t{name}\t{table[i][0]}\t{table[i][2]}\n")
            f.flush()
    show(False)


def show(every=True, path=''):
    rows = [line.rstrip('\n').split('\t') for line in open(OUT + '/out')]
    for i, kind, _, where, what in rows if every else []:
        if kind != 'K' and where.startswith(path):
            print(f"{where} [{i}] {'never reached · ' if kind == 'U' else ''}{run.told(what)}")
    count = lambda kind: sum(r[1] == kind for r in rows)
    print(f"{count('K')} noticed, {count('S')} got through, {count('U')} never reached, of {len(rows)}")


p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
sub = p.add_subparsers(dest='what', required=True)
b = sub.add_parser('build')
b.add_argument('paths', nargs='+')
b.add_argument('--from', dest='since')
b.add_argument('--tests', default='', help='only these files of tests, a comma between, and the unit tests: where the disk is small')
t = sub.add_parser('try')
t.add_argument('--of', type=int, default=200)
t.add_argument('--seed', type=int, default=1)
t.add_argument('--most', type=int, default=0, help='ask only this many tests of each, those that come by the fewest places: what gets past them may be noticed by another')
t.add_argument('--left', action='store_true')
t.add_argument('ids', nargs='*')
sub.add_parser('show').add_argument('path', nargs='?', default='')
sub.add_parser('also', help="another crate's tests asked too, of the same build").add_argument('crate')
a = p.parse_args()
if a.what == 'build':
    build(a.paths, a.since, a.tests)
elif a.what == 'also':
    also(a.crate)
elif a.what == 'try':
    attempt(a.of, a.seed, left() if a.left else a.ids, a.most)
else:
    show(path=a.path)
