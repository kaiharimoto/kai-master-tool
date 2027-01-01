# The lead's tools

What the lead's session uses beside the repository's own commands. They lived in a folder of the session's until 30 December 2026, when its machine
was replaced and they were lost. They are kept here as text: nothing builds or runs them, and a change here starts no workflow.

**On a new machine**, in this order:

1. `git worktree add -B next-l /home/user/merge-wt HEAD` (the tree that is worked in) and `git worktree add --detach /home/user/merge-wt3 HEAD`
   (the tree that is tested). Never `git fetch --depth`: the clone is shallow already.
2. The packages of `rust.yml`'s step *FreeType and fontconfig for Skia, and what sound is built with*, by `apt-get`.
3. Android: Google's command-line tools into `/root/android-sdk/cmdline-tools/latest`, their sum held to the one in Google's own list, then
   `sdkmanager 'platforms;android-36' 'build-tools;35.0.0' 'build-tools;36.0.0' 'ndk;27.3.13750724'`. kai has accepted `android-sdk-license`
   (24 December); any other licence is kai's to answer.
4. `tools/rewrite/maven.sh`, so that Gradle asks Maven Central for nothing it need not.
5. The files below into one folder: `python3 -I - docs/harness/LEAD.md <folder>` with the lines at this page's end.

One thing at a time: one Gradle run (`flock`), one build of `rust/` in a tree. The first whole build takes some fifteen minutes, and `tip.sh` on a
warm tree about twenty.

## env.sh: what each of the others begins with

```bash
# . env.sh: what every script here begins with. T is the tree that is tested, never the one that is worked in.
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_OPT_LEVEL=1
export T=${T:-/home/user/merge-wt3} W=${W:-/home/user/merge-wt}
export OUT=${OUT:-$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/out}; mkdir -p "$OUT"
```

## lay.sh: the test tree stands at a commit

```bash
#!/bin/bash
# lay.sh <commit>: the test tree stands at that commit. Refuses over changes of its own, which it would throw away.
. "$(dirname "$0")/env.sh"
cd "$T" || exit 1
[ -z "$(git status --porcelain)" ] || { echo "$T has changes of its own:"; git status --short | head; exit 1; }
git checkout -q --detach "$1" && echo "$T at $(git rev-parse --short=10 HEAD)"
```

## laws.sh: every law and pin that reads the source

```bash
#!/bin/bash
# laws.sh: the laws and pins that read the source, in the test tree as it stands.
. "$(dirname "$0")/env.sh"
cd "$T/rust" || exit 1
SKIP="--skip rust_answers_as_kotlin_does --skip every_case_of_every_lane_was_compared --skip a_changed_answer_is_noticed_every_time"
one() { local p=$1; shift; cargo test --locked -p "$p" --no-fail-fast "$@" > "$OUT/laws-$p.txt" 2>&1; echo "$p: $? ($(grep -c '^test result: ok' "$OUT/laws-$p.txt") programs passed)"; grep "^test .*FAILED\|panicked at\|^error" "$OUT/laws-$p.txt" | cut -c1-200 | head -20; }
one neue-lanes -- $SKIP
one neue-kit --test law
one neue-net --test law --test kotlin_pins --test browser_pins
one neue-operator --test law
one neue-ai --test crew_history_law --test person_law --test kotlin_pins
one neue-profile --test kotlin_pins
one neue-store --test backup_pins --test pool_pins
one neue-pages --test crews_law --test lab_law --test tools_law --test guide_pins --test not_here_yet --test seams --test laid_once
one neue-android --test walks --test wiring
echo laws-ended
```

## jgradle.sh: the Java half of the Android app

```bash
#!/bin/bash
# jgradle.sh: Gradle builds the Java half of the Android app, without the Rust library, which would fill the disk.
. "$(dirname "$0")/env.sh"
D=$(cd "$(dirname "$0")" && pwd)
cd "$T/rust/crates/neue-android/apk" || exit 1
export ANDROID_HOME=/root/android-sdk ANDROID_SDK_ROOT=/root/android-sdk
flock /home/user/gradle.lock "$T/app/gradlew" --console=plain mergeExtDexDebug compileDebugJavaWithJavac -I "$D/no-verifier.gradle" -x cargoNdk -x keepOwnNames "$@" > "$OUT/jgradle.txt" 2>&1
grep "BUILD SUCCESSFUL\|BUILD FAILED\|^e: \|error:\|What went wrong" -A2 "$OUT/jgradle.txt" | cut -c1-200 | head -20
"$T/app/gradlew" --stop > /dev/null 2>&1
echo jgradle-ended
```

## no-verifier.gradle: a library this session cannot fetch is left out of the build that is only looked at here

```groovy
// This session's GitHub reaches kai's repositories alone, so the verifier's Java half is left out of the build that is only looked at here.
allprojects { configurations.all { exclude group: 'org.rustls', module: 'rustls-platform-verifier' } }
```

## tip.sh: all of it for one commit, before its whole runs begin

```bash
#!/bin/bash
# tip.sh <commit>: all that is asked here of a commit before its whole runs begin on GitHub.
D=$(dirname "$0"); . "$D/env.sh"
"$D/lay.sh" "$1" || exit 1
cd "$T/rust" || exit 1
cargo fmt --all --check > "$OUT/fmt.txt" 2>&1; echo "format: $?"
cargo clippy --locked --workspace --all-targets --keep-going -- -D warnings > "$OUT/clippy.txt" 2>&1; echo "clippy: $?"; grep -A6 "^error" "$OUT/clippy.txt" | head -30
cargo test --locked -p xtask --no-fail-fast > "$OUT/xtask.txt" 2>&1; echo "xtask: $?"; grep "^test .*FAILED\|panicked at" "$OUT/xtask.txt" | head
for c in "stored --check" "notices --check" "stores --check" deps "specimen --controls"; do cargo run -q --locked -p xtask -- $c > "$OUT/x.txt" 2>&1; echo "$c: $?"; done
bash "$D/winlint.sh" > "$OUT/winlint.txt" 2>&1; grep "^error\|winlint-ended" "$OUT/winlint.txt" | head
bash "$D/laws.sh"
bash "$D/jgradle.sh"
cd "$T" && bash tools/rewrite/try-the-switch.sh > "$OUT/try.txt" 2>&1; tail -1 "$OUT/try.txt"
git -C "$T" status --short | head -5
echo tip-ended
```

## k.sh: a commit with its trailer

```bash
#!/bin/bash
# k.sh "<subject>": commits what is staged in the working tree, with the trailer. Stage by name first: it adds nothing itself.
. "$(dirname "$0")/env.sh"
cd "${C:-$W}" || exit 1
git diff --cached --quiet && { echo "nothing is staged"; exit 1; }
git diff --cached | grep -q '^+\(<<<<<<<\|>>>>>>>\)' && { echo "a clash is still marked"; exit 1; }
git commit -q -m "$1" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01Sk61mSf6aes9jMAkfMz1bN" && git log --oneline -1 && git status --short | head -5
```

## push.sh: the lead's branch, and the first checkout after it

```bash
#!/bin/bash
# push.sh: the working tree's head goes to the lead's branch, and the first checkout follows it. Never forced.
. "$(dirname "$0")/env.sh"
B=claude/lucid-franklin-yc4auk
cd "$W" || exit 1
git log -1 --format=%s | grep -q "\[skip ci\]" || echo "note: the head's subject has no [skip ci]: a push may begin or cancel runs"
git push -q origin "HEAD:refs/heads/$B" && git -C /home/user/kai-master-tool merge -q --ff-only next-l && echo "pushed $(git rev-parse --short=10 HEAD)"
git -C /home/user/kai-master-tool status --short | head -3
```

## watch.sh: waits for the first thing that falls on GitHub

```bash
#!/bin/bash
# watch.sh "<job ids already read>" <run>…: ends at the first new fall (a job's, or a step's of a job still going), or when all runs have ended.
R=repos/kaiharimoto/kai-master-tool; KNOWN=" $1 "; shift
end=$((SECONDS+7000))
while [ $SECONDS -lt $end ]; do
  open=0; said=""
  for r in "$@"; do
    s=$(gh api "$R/actions/runs/$r" --jq .status 2>/dev/null) || { open=$((open+1)); continue; }
    [ "$s" = completed ] || open=$((open+1))
    while IFS=$'\t' read -r id name runner conclusion step; do
      [ -n "$id" ] || continue
      case "$KNOWN" in *" $id "*) continue;; esac
      [ "$conclusion" = cancelled ] && [ "$runner" = 0 ] && { [ "$s" = completed ] && echo "no machine: $r $id $name"; continue; }
      said+="$r $id $name: $conclusion, $step"$'\n'
    done < <(for p in 1 2; do gh api "$R/actions/runs/$r/jobs?per_page=100&page=$p" --jq '.jobs[] | . as $j | ([.steps[]? | select(.conclusion=="failure") | .name] | join(", ")) as $f | select((.conclusion != null and .conclusion != "success" and .conclusion != "skipped") or $f != "") | [.id, .name, (.runner_id // 0), (.conclusion // "still going"), $f] | @tsv' 2>/dev/null; done)
  done
  if [ -n "$said" ]; then printf 'fell:\n%s' "$said"; exit 0; fi
  [ $open = 0 ] && { echo "all ended, nothing new fell"; exit 0; }
  sleep 120
done
echo "two hours over, open=$open"
```

## joblog.sh: one job's end, and what fell in it

```bash
#!/bin/bash
# joblog.sh <job id>: waits for that job's end, fetches its log, and prints what fell.
. "$(dirname "$0")/env.sh"
R=repos/kaiharimoto/kai-master-tool
for i in $(seq 300); do s=$(gh api "$R/actions/jobs/$1" --jq '.status + " " + (.conclusion // "")' 2>/dev/null); case "$s" in completed*) break;; esac; sleep 30; done
echo "$1: $s"; gh api "$R/actions/jobs/$1/logs" > "$OUT/job-$1.txt" 2>&1
sed 's/^[0-9TZ:.-]* //' "$OUT/job-$1.txt" | grep -a "^test .*FAILED\|panicked at\|^error\|##\[error\]" | cut -c1-240 | sort -u | head -30
```

## tofixed.py: rows of the bug list go to *Fixed*

```python
"""tofixed.py B1 B2 ...: moves rows of docs/rust/BUGS.md whose state begins "Open" to the top of Fixed. Then run tools/rewrite/open-bugs.py."""
import sys
p = '/home/user/merge-wt/docs/rust/BUGS.md'
L = open(p).read().split('\n')
top = next(i for i, l in enumerate(L) if l.startswith('## Fixed'))
for b in sys.argv[1:]:
    at = [i for i, l in enumerate(L) if l.startswith('| ' + b + ' |') and l.rstrip(' |').split(' | ')[-1].startswith('Open')]
    assert len(at) == 1, (b, len(at))
    cells = L.pop(at[0]).strip('| ').split(' | ')
    top = next(i for i, l in enumerate(L) if l.startswith('## Fixed'))
    under = next(i for i in range(top, len(L)) if L[i].startswith('| ---')) + 1
    L.insert(under, f'| {cells[1]} ({b}) | {cells[2]} | {" | ".join(cells[3:])} |')
open(p, 'w').write('\n'.join(L))
```

## ndk.sh: the Android app's Rust half held to the linter as Android builds it

```bash
#!/bin/bash
# ndk.sh [<tree>]: the Android shell looked over as Android builds it, for one kind of processor (GitHub's own run has both).
. "$(dirname "$0")/env.sh"
cd "${1:-$T}/rust" || exit 1
export ANDROID_NDK_HOME=/root/android-sdk/ndk/27.3.13750724; export ANDROID_NDK=$ANDROID_NDK_HOME
export LIBCLANG_PATH="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/musl/lib"
cargo ndk --platform 26 -t x86_64 clippy --locked -p neue-android -- -D warnings > "$OUT/ndk.txt" 2>&1; echo "ndk $?"
grep -E "^error|^warning: unused|Finished|could not" -A6 "$OUT/ndk.txt" | cut -c1-200 | head -30
```

## midnight.sh: a test program begun so many seconds before a midnight that is made up. `$OUT/clock.so` is `cc -shared -fPIC -O2 -o clock.so tools/rewrite/walk_clock.c -ldl`

```bash
#!/bin/bash
# midnight.sh <test program> <seconds before midnight> [args]: the program begun so many seconds before a midnight that is made up.
. "$(dirname "$0")/env.sh"
p=$(realpath "$1"); b=$2; shift 2
w=$(date +%s%N); s=$(python3 -c "import time;print(time.clock_gettime_ns(time.CLOCK_MONOTONIC))")
m=$(python3 -c "print(($w//86400000000000+1)*86400000000000-int($b*1e9))")
cd "$T/rust/crates/neue-pages" && env LD_PRELOAD="$OUT/clock.so" WALK_CLOCK_FASTER=1 WALK_CLOCK_WALL=$w WALK_CLOCK_STEADY=$s WALK_CLOCK_BEGINS=$m "$p" "$@"
```

## sweep.py: every test program of some crates across five made-up midnights. `falls anyway` can be the made-up clock's own doing

```python
#!/usr/bin/env python3
"""sweep.py <crate>…: every test program of these crates, once with no midnight near and then with one after 1/6 … 5/6 of the time it took. Says what falls at a midnight alone."""
import json,os,re,subprocess,sys,time
here=os.path.dirname(os.path.abspath(__file__)); T="/home/user/merge-wt3/rust"; so=f"{here}/out/clock.so"
env=dict(os.environ,CARGO_INCREMENTAL="0",CARGO_PROFILE_DEV_DEBUG="0",CARGO_PROFILE_DEV_OPT_LEVEL="1",CARGO_BUILD_JOBS="3")
DAY=86_400*10**9
def run(exe,crate,before):
    w,s=time.time_ns(),time.monotonic_ns(); b=(w//DAY+1)*DAY-int(before*1e9)
    e=dict(env,LD_PRELOAD=so,WALK_CLOCK_FASTER="1",WALK_CLOCK_WALL=str(w),WALK_CLOCK_STEADY=str(s),WALK_CLOCK_BEGINS=str(b),CARGO_MANIFEST_DIR=crate)
    t=time.monotonic()
    try: p=subprocess.run([exe],cwd=crate,env=e,capture_output=True,text=True,errors="replace",timeout=900)
    except subprocess.TimeoutExpired: return time.monotonic()-t,{"(900 s)"},""
    out=p.stdout+p.stderr
    return time.monotonic()-t,set(re.findall(r"^test (\S+) .*?\.\.\. FAILED",out,re.M))|({"(ended %d)"%p.returncode} if p.returncode not in (0,101) else set()),out
for c in sys.argv[1:]:
    built=subprocess.run(["cargo","test","--locked","-p",c,"--no-run","--message-format=json"],cwd=T,env=env,capture_output=True,text=True)
    if built.returncode: print(f"{c}: not built\n{built.stderr[-600:]}",flush=True); continue
    exes=[]
    for l in built.stdout.splitlines():
        m=json.loads(l)
        if m.get("reason")=="compiler-artifact" and m.get("executable") and m["profile"]["test"]: exes.append((m["target"]["name"],m["executable"],os.path.dirname(m["manifest_path"])))
    print(f"== {c}: {len(exes)} programs",flush=True)
    for name,exe,crate in exes:
        took,base,_=run(exe,crate,40_000)
        found={}
        if took>=0.05 and took<600:
            for k in range(1,6):
                _,fell,out=run(exe,crate,max(took*k/6,0.02))
                for f in fell-base:
                    found.setdefault(f,[]).append(round(took*k/6,1))
                    open(f"{here}/out/sweep-{c}-{name}.txt","w").write(out)
        print(f"{c} {name}: {took:.1f} s"+(f", falls anyway: {sorted(base)}" if base else "")+(f"  MIDNIGHT: {found}" if found else ""),flush=True)
print("sweep-ended",flush=True)
```

## Taking them out of this page

```python
import re, sys
for name, text in re.findall(r"^## (\S+\.(?:sh|py|gradle)): .*?\n\n```\w+\n(.*?)\n```$", open(sys.argv[1]).read(), re.S | re.M):
    open(f"{sys.argv[2]}/{name}", "w").write(text + "\n")
```

## Windows' own lint, on Linux

Since 31 December (a helper that only the Unix tests call fell on Windows after 1.90.3's runs had begun). `cargo clippy` links nothing, so what is written in C need not be built: a script stands in for the compiler, the librarian,
the assembler and cmake, and makes empty files. The first time takes about five minutes, then half a minute for the workspace with its tests. It says the same as *Lint (windows)*, and was seen to fall by the same fault. **To be asked with every base, and whenever a test has a `cfg` in it.**

1. `rustup target add x86_64-pc-windows-msvc`, and a folder (here `$F`) with `cc`, and `bin/` in it with `cl.exe`, `lib.exe`, `ml64.exe` and `nasm`, each a link to `cc`; `ar` is one too. `bin/cmake` and `bin/ninja` say a version and end well. **No `cc` in `bin/`**: Rust links this machine's own programs with it.
2. `winlint.sh`. The first time it ends at `whisper-rs-sys`; then `unhold.py` once (that library's bindings were made on Linux), and again.

`cc`:

```python
#!/usr/bin/env python3
# Stands in for a C compiler, a librarian or an assembler where nothing is ever linked: makes what is asked for, empty.
import sys, os
a = sys.argv[1:]
for x in list(a):
    if x.startswith('@') and os.path.exists(x[1:]):
        a += open(x[1:], encoding='utf-8', errors='replace').read().replace('"', '').split()
if '-E' in a or '/E' in a or '-EP' in a:
    print('#define __clang__ 1\nclang'); sys.exit(0)
if '--version' in a or '-v' in a:
    print('clang version 18.0.0\nTarget: x86_64-pc-windows-msvc'); sys.exit(0)
out = None
for i, x in enumerate(a):
    if x == '-o' and i + 1 < len(a): out = a[i + 1]
    elif x.startswith(('-Fo', '/Fo')) and len(x) > 3: out = x[3:]
    elif x == '/Fo' and i + 1 < len(a): out = a[i + 1]
    elif x.upper().startswith(('/OUT:', '-OUT:')): out = x[5:]
    elif x.endswith(('.lib', '.a')) and not x.startswith('-') and out is None: out = x
if out:
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True); open(out, 'ab').close()
```

`unhold.py`:

```python
import glob, re
# The speech library's bindings were made on Linux: what they hold about sizes is not so for Windows, and nothing here is ever run.
for p in glob.glob('/home/user/store-target/x86_64-pc-windows-msvc/debug/build/whisper-rs-sys-*/out/bindings.rs'):
    s = open(p, encoding='utf-8').read()
    n = re.sub(r'\["(?:Size|Alignment|Offset) of [^"]*"\]\s*\[[^;]*;', '', s)
    n = re.sub(r'pub type ((?:whisper|ggml)_\w+) = ::std::os::raw::c_uint;', r'pub type \1 = ::std::os::raw::c_int;', n)
    if n != s: open(p, 'w', encoding='utf-8').write(n); print('unheld', p)
```

`winlint.sh`:

```bash
#!/bin/bash
# winlint.sh [cargo's words for what to check]: Windows' own lint, here. Nothing is linked, so what is written in C is stood in for by empty files.
N=/tmp/claude-0/s/638655740331/scratchpad/lead; source $N/env.sh; cd $T/rust
F=/home/user/fakecc; t=x86_64_pc_windows_msvc
export CARGO_TARGET_DIR=/home/user/store-target CC_$t=$F/cc CXX_$t=$F/cc AR_$t=$F/ar PATH=$F/bin:$PATH CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4}
export CMAKE=$F/bin/cmake CMAKE_GENERATOR=Ninja WHISPER_DONT_GENERATE_BINDINGS=1 CRATE_CC_NO_DEFAULTS=1 AWS_LC_SYS_PREBUILT_NASM=1 AWS_LC_SYS_NO_ASM=0
cargo clippy -q --keep-going ${@:---workspace} --all-targets --locked --target x86_64-pc-windows-msvc -- -D warnings
echo "winlint-ended $?"
```

### A Mac's, the same way

A field named `_menu` that was written to fell on a Mac's lint alone, an hour into the runs of the same evening. `rustup target add aarch64-apple-darwin`, the same stand-ins, three minutes the first time and four seconds after. Seen to fall by that fault and by a planted one. `tip.sh` and `after.sh` ask it beside Windows'.

```bash
#!/bin/bash
# maclint.sh [cargo's words for what to check]: a Mac's own lint, here. Nothing is linked, so what is written in C is stood in for by empty files.
N=/tmp/claude-0/s/638655740331/scratchpad/lead; source $N/env.sh; cd $T/rust
F=/home/user/fakecc; t=aarch64_apple_darwin
export CARGO_TARGET_DIR=/home/user/store-target CC_$t=$F/cc CXX_$t=$F/cc AR_$t=$F/ar PATH=$F/bin:$PATH CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4} SDKROOT=/nowhere MACOSX_DEPLOYMENT_TARGET=12.0
export CMAKE=$F/bin/cmake CMAKE_GENERATOR=Ninja WHISPER_DONT_GENERATE_BINDINGS=1 CRATE_CC_NO_DEFAULTS=1 AWS_LC_SYS_NO_ASM=0
cargo clippy -q --keep-going ${@:---workspace} --all-targets --locked --target aarch64-apple-darwin -- -D warnings
echo "maclint-ended $?"
```
