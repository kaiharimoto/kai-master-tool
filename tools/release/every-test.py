#!/usr/bin/env python3
"""Every test of the Rust workspace, on a machine with an ordinary disk.

`cargo test --workspace` builds some 430 programs of 200 MB before it runs the first: 90 GB. This builds a handful, runs them, and takes
the programs away again: 15 GB is enough. What is asked is the same, but for the three tests that ask every lane, as in `rust.yml`:
`cargo xtask parity` asks those, optimised, and is run beside this.

    tools/release/every-test.py                      all of it, from any folder
    tools/release/every-test.py neue-pages neue-kit  these crates alone
    tools/release/every-test.py --from neue-pages    this crate and those after it, to go on where a run ended

It ends with the names of what failed, and with 1 if anything did. It goes on after a failure.
"""
import json, os, re, subprocess, sys, time
from pathlib import Path

HANDFUL = 20
LEFT = ["rust_answers_as_kotlin_does", "every_case_of_every_lane_was_compared", "a_changed_answer_is_noticed_every_time"]
rust = Path(__file__).resolve().parents[2] / "rust"
env = {"CARGO_INCREMENTAL": "0", "CARGO_PROFILE_DEV_DEBUG": "0", "CARGO_PROFILE_TEST_DEBUG": "0",
       "CARGO_BUILD_JOBS": str(max(1, (os.cpu_count() or 2) - 1)), **os.environ}
meta = json.loads(subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"], cwd=rust, env=env,
                                 check=True, capture_output=True, text=True).stdout)
deps = Path(meta["target_directory"]) / "debug" / "deps"
crates = {package["name"]: package for package in sorted(meta["packages"], key=lambda package: package["name"])}

asked = sys.argv[1:]
if asked[:1] == ["--from"]:
    asked = [name for name in crates if name >= asked[1]] if len(asked) == 2 else ["?"]
for name in asked:
    if name not in crates:
        sys.exit(f"every-test: no crate is called {name}. They are: {', '.join(crates)}")

def programs():
    """What a test is built into: a file that runs, with no ending."""
    return [file for file in deps.glob("*") if "." not in file.name and file.is_file()] if deps.is_dir() else []

failed, ran = [], 0
for name in asked or crates:
    targets = crates[name]["targets"]
    tests = sorted(target["name"] for target in targets if "test" in target["kind"])
    # What stands in the sources, and the examples in their comments, first; then the files of `tests/`, a handful at a time.
    needs = sorted({feature for target in targets for feature in target.get("required-features", [])})
    runs = []
    if any({"lib", "rlib", "cdylib"} & set(target["kind"]) for target in targets):
        runs.append(["--lib"])
        if any(target.get("doctest") for target in targets):
            runs.append(["--doc"])
    if any("bin" in target["kind"] for target in targets):
        runs.append(["--bins"])
    runs += [[word for test in tests[at:at + HANDFUL] for word in ("--test", test)] for at in range(0, len(tests), HANDFUL)]
    for which in runs:
        since = time.time()
        command = ["cargo", "test", "--locked", "--no-fail-fast", "-p", name, *(["--features", ",".join(needs)] if needs else []), *which, "--", *(word for test in LEFT for word in ("--skip", test))]
        done = subprocess.run(command, cwd=rust, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
        passed = sum(int(count) for count in re.findall(r"^test result: .*? (\d+) passed", done.stdout, re.M))
        ran += passed
        what = " ".join(which) if len(which) < 3 else f"{which[1]} to {which[-1]}"
        print(f"{time.strftime('%H:%M')} {name} {what}: {passed} passed, {(time.time() - since) / 60:.0f} min{'' if done.returncode == 0 else ', FAILED'}", flush=True)
        if done.returncode != 0:
            failed.append(f"{name} {what}")
            tests_failed = re.findall(r"^test (.*) \.\.\. FAILED$", done.stdout, re.M)
            failed += [f"  {test}" for test in tests_failed]
            # What each failing test said; where none did, it did not build.
            said = re.findall(r"^---- .*? stdout ----\n.*?(?=^---- |^failures:$)", done.stdout, re.M | re.S)
            print("".join(said)[:20000] or done.stdout[-6000:], flush=True)
        for file in programs():
            file.unlink()
print(f"every-test: {ran} passed." if not failed else "every-test: FAILED\n" + "\n".join(failed))
sys.exit(1 if failed else 0)
