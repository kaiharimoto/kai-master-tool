#!/usr/bin/env python3
"""Every small mistake a slice's lines could hold, in one build, tried against the lanes. See README.md beside this.

  run.py build --base <commit> [path…]   the lines changed since <commit>, under neue-core/src/<path>…
  run.py try [--lanes a,b[,c]] [--shares N] [id…]    the lanes its files name, unless others are said
  run.py more [--lanes a,b[,c]] --fixtures <folder>   those that got through, on the random inputs written there
  run.py show [path]                     how many got through, a file at a time; or each one of a file
"""
import argparse, glob, json, os, re, shutil, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
OUT = os.environ.get('MISTAKES_DIR', REPO + '/rust/target/mistakes')
COPY = OUT + '/copy/rust'
TARGET = OUT + '/target'
CORE = 'rust/crates/neue-core/src/'
SWITCH = '''
/// Which mistake is switched on, and which were reached.
#[allow(missing_docs)]
pub mod mutate {
    use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
    pub static ACTIVE: AtomicU32 = AtomicU32::new(0);
    pub static RECORD: AtomicU32 = AtomicU32::new(0);
    pub static HIT: [AtomicU8; SIZE] = [const { AtomicU8::new(0) }; SIZE];
    #[inline]
    pub fn on(id: u32) -> bool {
        if RECORD.load(Ordering::Relaxed) == 1 { HIT[id as usize].store(1, Ordering::Relaxed); }
        ACTIVE.load(Ordering::Relaxed) == id
    }
}
'''


def edit(path, change):
    text = open(path).read()
    new = change(text)
    assert new != text, path + ' is not in the shape this expects'
    open(path, 'w').write(new)


def changed(base, only):
    """The changed lines since `base`: {file: [(first, last)]}, the crate's root left alone (the switch goes there)."""
    diff = subprocess.run(['git', '-C', REPO, 'diff', '-U0', base, '--', CORE], capture_output=True, text=True, check=True).stdout
    files, cur = {}, None
    for line in diff.splitlines():
        if line.startswith('+++ '):
            cur = None if line.endswith('/dev/null') else line[6:]
        m = re.match(r'@@ -\S+ \+(\d+)(?:,(\d+))? @@', line)
        if m and cur and int(m[2] or 1):
            files.setdefault(cur[len(CORE):], []).append((int(m[1]), int(m[1]) + int(m[2] or 1) - 1))
    files.pop('lib.rs', None)
    return {f: r for f, r in sorted(files.items()) if f.endswith('.rs') and (not only or any(f.startswith(o) for o in only))}


def build(base, only):
    files = changed(base, only)
    if not files:
        sys.exit('no line of neue-core changed since ' + base)
    tool = subprocess.run(['cargo', 'build', '--release', '--locked', '--quiet'], cwd=HERE + '/instrument', env=dict(os.environ, CARGO_TARGET_DIR=OUT + '/instrument'))
    if tool.returncode:
        sys.exit('the instrumenter does not build')
    if os.path.isdir(COPY):
        shutil.rmtree(COPY)
    os.makedirs(OUT + '/copy', exist_ok=True)
    for d in ('fixtures', 'app', 'docs', 'tools'):
        if not os.path.islink(f'{OUT}/copy/{d}'):
            os.symlink(f'{REPO}/{d}', f'{OUT}/copy/{d}')
    shutil.copytree(REPO + '/rust', COPY, ignore=shutil.ignore_patterns('target'))
    if os.path.isdir(OUT + '/plain'):
        shutil.rmtree(OUT + '/plain')
    shutil.copytree(REPO + '/' + CORE, OUT + '/plain')
    lanes = COPY + '/crates/neue-lanes'
    os.makedirs(lanes + '/examples', exist_ok=True)
    shutil.copy(HERE + '/drive.rs', lanes + '/examples/drive.rs')
    unlinted = lambda s: s.replace('[lints]\nworkspace = true\n', '')
    edit(lanes + '/Cargo.toml', lambda s: unlinted(s.replace('[dev-dependencies]\n', '[dev-dependencies]\nlibc = "0.2"\n')))
    edit(COPY + '/crates/neue-core/Cargo.toml', unlinted)
    edit(COPY + '/Cargo.toml', lambda s: s.replace('[profile.release]', '[profile.dev]\ndebug = false\nopt-level = 1\ncodegen-units = 16\n\n[profile.release]') + '\n[profile.dev.package."*"]\nopt-level = 2\n')
    core = COPY + '/crates/neue-core/src/'
    with open(OUT + '/list', 'w') as f:
        for name, ranges in files.items():
            f.write(f"{OUT}/plain/{name}\t{core}{name}\t{name}\t{','.join(f'{a}-{b}' for a, b in ranges)}\n")
    open(OUT + '/skip', 'w').close()
    root = open(core + 'lib.rs').read()
    env = dict(os.environ, CARGO_TARGET_DIR=TARGET, RUSTFLAGS='-Awarnings')
    checking = True
    for turn in range(80):
        n = int(subprocess.run([OUT + '/instrument/release/instrument', OUT + '/plain', OUT + '/list', OUT + '/skip', OUT + '/table'], stdout=subprocess.PIPE, text=True, check=True).stdout)
        open(core + 'lib.rs', 'w').write(root + SWITCH.replace('SIZE', str(n + 1)))
        if turn == 0:
            print(f'{n} mistakes in {len(files)} files', flush=True)
        r = subprocess.run(['cargo', 'check' if checking else 'build', '--example', 'drive', '-p', 'neue-lanes', '--message-format=json'], cwd=COPY, env=env, capture_output=True, text=True)
        if r.returncode == 0:
            if not checking:
                print(f"built: {len(open(OUT + '/skip').read().split())} of them do not compile and are left out")
                return
            checking = False
            continue
        bad, others, errors = blame(r.stdout, turn)
        print(f'turn {turn + 1}: {errors} errors, {len(bad)} left out', flush=True)
        if not bad:
            sys.exit('\n'.join(others[:3]) or r.stderr[-3000:])
        open(OUT + '/skip', 'a').write(' '.join(map(str, sorted(bad))) + ' ')
    sys.exit('it still does not compile')


def dropping(src, at):
    """The mistakes that would leave out the statement at a line, or one it stands in."""
    out, inner = set(), len(src[at]) - len(src[at].lstrip())
    for line in reversed(src[:at]):
        depth = len(line) - len(line.lstrip())
        if line.strip() and depth < inner:
            inner = depth
            out |= set(map(int, re.findall(r'if !crate::mutate::on\((\d+)u32\) \{$', line)))
            if line.lstrip().startswith(('fn ', 'pub ')):
                break
    return out


def blame(stdout, turn):
    """The mistakes nearest each compile error: a mistake that is not the type its place asks for is left out."""
    bad, others, errors = set(), [], 0
    ids_of = lambda text: set(map(int, re.findall(r'mutate::on\((\d+)u32\)', text)))
    for line in stdout.splitlines():
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if m.get('reason') != 'compiler-message' or m['message']['level'] != 'error':
            continue
        spans = [s for s in m['message']['spans'] if s['is_primary']]
        if not spans:
            continue
        errors += 1
        s = spans[0]
        while s.get('expansion') and '/crates/' not in '/' + s['file_name'].replace(COPY, ''):
            s = s['expansion']['span']
        name = s['file_name'] if s['file_name'].startswith('/') else COPY + '/' + s['file_name']
        if not os.path.isfile(name):
            others.append(m['message']['rendered'][:600])
            continue
        src = open(name).read().split('\n')
        a, b = s['line_start'] - 1, s['line_end'] - 1
        if 'possibly-uninitialized' in m['message']['message']:
            # Not where it is read: where it was to be set, by a statement that a mistake now leaves out.
            for x in m['message']['spans']:
                if not x['is_primary'] and 'initialized here' in (x['label'] or ''):
                    bad |= dropping(src, x['line_start'] - 1)
                # Or it has none to begin with, and the branches that set it are themselves left out.
                elif 'condition is `false`' in (x['label'] or '') and 'not initialized' in x['label']:
                    bad |= ids_of(src[x['line_start'] - 1])
            continue
        ids, k = set(), 0
        for k in range(30):
            ids = ids_of('\n'.join(src[max(0, a - k):b + 1 + k]))
            if ids:
                break
        if len(ids) > 12 and k == 0:
            ids = ids_of('\n'.join(src[a:a + 3])) or ids
        if not ids:
            others.append(m['message']['rendered'][:600])
        if errors <= 3 and turn > 4:
            ids |= ids_of('\n'.join(src[max(0, a - 1):b + 2]))
        bad |= ids
    return bad, others, errors


def named(files):
    """The lanes the heads of these files of neue-core name, and for one that names none its folder's own file; and the files for which there is none."""
    lanes, without = set(), []
    for f in files:
        for path in (f, os.path.dirname(f) + '/mod.rs'):
            path = f'{REPO}/{CORE}{path}'
            head = '\n'.join(l for l in open(path) if l.startswith('//!')) if os.path.isfile(path) else ''
            # "Parity lane: `a`", "Parity lanes `a` and `b`", over as many lines as that says it on.
            said = ' '.join(re.findall(r'[Pp]arity lanes?\b(.*?)(?=\n//!\s*\n|\Z)', head, re.S))
            found = {l for l in re.findall(r'`([a-z0-9-]+)`', said) if os.path.isfile(f'{REPO}/fixtures/parity/{l}.json')}
            if found:
                lanes |= found
                break
        else:
            without.append(f)
    return sorted(lanes), without


def lanes_of(said):
    """The lanes said, or those that the files of this build name."""
    if said:
        return said
    files = sorted({line.split('\t')[1].rsplit(':', 1)[0] for line in open(OUT + '/table') if '\t' in line})
    lanes, without = named(files)
    print('lanes:', ', '.join(lanes) or 'none')
    if without:
        print('no lane is named by', ', '.join(without) + ': ask the crate\'s own tests of them (pages.py try --left)')
    return ','.join(lanes) or sys.exit('say them with --lanes')


def told(what):
    """A mistake in words; of two long patterns only what stands round the first letter in which they differ."""
    m = re.fullmatch(r'regex "(.*)" as "(.*)"', what, re.S)
    if not m or len(what) < 120:
        return what
    at = len(os.path.commonprefix([m[1], m[2]]))
    return 'regex …' + m[1][max(0, at - 24):at + 16] + '… as …' + m[2][max(0, at - 24):at + 16] + '…'


def attempt(lanes, shares, ids, stirred=None):
    """Every mistake, or those named, on the committed fixtures; or what they let through, on the `stirred` ones."""
    n = sum(1 for _ in open(OUT + '/table'))
    fixtures, name = OUT + '/fixtures', OUT + ('/again' if ids else '/out')
    env = dict(os.environ, LANES=lanes, GLIBC_TUNABLES='glibc.malloc.hugetlb=1')
    if stirred:
        fixtures, name = os.path.abspath(stirred), OUT + '/more'
        # Not every lane has inputs to shake.
        lanes = ','.join(l for l in lanes.split(',') if os.path.isfile(f'{fixtures}/{l}.json'))
        env.update(LANES=lanes)
        ids = [row[0] for row in results(OUT + '/out') if row[1] != 'K']
        env.update(MOST='2000')
    else:
        shutil.rmtree(fixtures, ignore_errors=True)
        shutil.copytree(REPO + '/fixtures/parity', fixtures)
    for f in glob.glob(name + '.*'):
        os.remove(f)
    runs = [subprocess.Popen([TARGET + '/debug/examples/drive', fixtures, str(n), name, str(i), str(shares), *ids], env=env, stderr=subprocess.DEVNULL) for i in range(shares)]
    if any([r.wait() for r in runs]):
        sys.exit('a share stopped early')
    show('', name)


def results(name):
    """A run's lines: the mistake's number, K, S or U, and what the driver says of it."""
    # A case's name may hold a line break: only a line that begins with a mistake's number is one.
    lines = [line.rstrip('\n').split('\t') for f in sorted(glob.glob(name + '.[0-9]*')) for line in open(f)]
    return [r for r in lines if len(r) > 1 and r[0].isdigit() and r[1] in ('K', 'S', 'U')]


def show(path, name=None):
    name = name or OUT + '/out'
    rows = [line.rstrip('\n').split('\t') for line in open(OUT + '/table')]
    table = {int(r[0]): r[1:] for r in rows}
    skip = set(map(int, open(OUT + '/skip').read().split()))
    per, total, seen = {}, {'K': 0, 'S': 0, 'U': 0}, []
    for r in results(name):
        i = int(r[0])
        if i in skip:
            continue
        where, at = table[i][0].rsplit(':', 1)
        per.setdefault(where, {'K': 0, 'S': 0, 'U': 0})[r[1]] += 1
        total[r[1]] += 1
        if r[1] != 'K' and path and where.startswith(path):
            seen.append((where, int(at), i, r[1], table[i][2]))
    if path:
        last = None
        for where, at, i, kind, what in sorted(seen):
            if where != last:
                print('##', where)
                last = where
            print(f"{at} [{i}] {'never reached · ' if kind == 'U' else ''}{told(what)}")
    else:
        for f, d in sorted(per.items(), key=lambda x: -(x[1]['S'] + x[1]['U'])):
            print(f"{d['S']:5} got through {d['U']:5} never reached  of {sum(d.values()):5}  {f}")
    print(f"{total['K']} caught, {total['S']} got through, {total['U']} never reached; {len(skip)} do not compile")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest='what', required=True)
    b = sub.add_parser('build')
    b.add_argument('--base', required=True)
    b.add_argument('paths', nargs='*')
    t = sub.add_parser('try')
    t.add_argument('--lanes')
    t.add_argument('--shares', type=int, default=max(1, (os.cpu_count() or 2) - 1))
    t.add_argument('ids', nargs='*')
    m = sub.add_parser('more')
    m.add_argument('--lanes')
    m.add_argument('--fixtures', required=True)
    m.add_argument('--shares', type=int, default=max(1, (os.cpu_count() or 2) - 1))
    s = sub.add_parser('show')
    s.add_argument('path', nargs='?', default='')
    a = p.parse_args()
    if a.what == 'build':
        build(a.base, a.paths)
    elif a.what == 'try':
        attempt(lanes_of(a.lanes), a.shares, a.ids)
    elif a.what == 'more':
        attempt(lanes_of(a.lanes), a.shares, [], a.fixtures)
    else:
        show(a.path)


if __name__ == '__main__':
    main()
