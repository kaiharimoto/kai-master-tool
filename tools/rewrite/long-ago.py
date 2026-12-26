#!/usr/bin/env python3
"""What a release of long ago kept of its duels, opened by today's two apps.

    tools/rewrite/long-ago.py <folder> [--duels 40] [--from 1] [release ...]

Each release's own code (its Git tag, fetched here with no history) makes up duels, combos, house rulings, results and puzzles,
as far as it knew them, and writes them under `<folder>/<release>/` as the app keeps them. Then this tree's Kotlin and this
tree's Rust each read every one, and what they make of it is compared a step at a time: the table, what was refused, the words
for everyone and for each player, a line kept as a combo and played. What the release itself made of its duels is compared too,
and only told: the rules have changed since, each time on purpose.

It needs Maven (tools/rewrite/maven.sh) and cargo, no Android SDK, and nothing of the person's. An hour of a small computer.
"""
import argparse
import os
import pathlib
import shutil
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
TREE = HERE.parent.parent
# Where the log's shape moved: tokens' ATK and locks, attacks and picks, the opening roll, provenance and effects, the engine
# and forks, the operator's hand; and the last before the switch.
RELEASES = ["1.0.76", "1.0.83", "1.0.91", "1.1.13", "1.1.75", "1.2.20", "1.3.6"]
CORE = "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/duel"
TESTS = "app/core/src/jvmTest/kotlin/com/kaiharimoto/mastertool/core/duel"
# A half of the test, and the file or folder a release has when it knew what that half keeps.
HALVES = {"LongAgoTest": "", "LongAgoLinesTest": "", "LongAgoRulingsTest": "HouseRulings.kt", "LongAgoResultsTest": "record", "LongAgoPuzzlesTest": "mapper/puzzle"}


def run(what, at, env=None, log=None):
    done = subprocess.run(what, cwd=at, env=env, stdout=log, stderr=subprocess.STDOUT if log else None)
    if done.returncode:
        sys.exit(f"long-ago: {' '.join(map(str, what))} failed" + (f"; its words are in {log.name}" if log else ""))


def tree_of(ref, to):
    """The parts of a tag's tree that :core's tests are built from, without a file naming an Android SDK."""
    if to.exists():
        return
    to.mkdir(parents=True)
    if ref != "HEAD":
        run(["git", "fetch", "-q", "--depth", "1", "origin", "tag", ref], TREE)
    has = subprocess.run(["git", "ls-tree", "--name-only", ref], cwd=TREE, check=True, capture_output=True, text=True).stdout.split()
    parts = [p for p in ("app", "docs", "fixtures", "rust", "tools") if p in has]
    tar = subprocess.Popen(["git", "archive", ref, *parts], cwd=TREE, stdout=subprocess.PIPE)
    subprocess.run(["tar", "xf", "-", "-C", str(to)], stdin=tar.stdout, check=True)
    if tar.wait():
        sys.exit(f"long-ago: no tree of {ref}")
    # A library named and used by nothing, which the list of Maven's files does not have.
    gradle = to / "app/core/build.gradle.kts"
    gradle.write_text("".join(l for l in gradle.read_text().splitlines(True) if "libs.kotlinx.datetime" not in l))


def kotlin(tree, folder, name, does, args, logs):
    (tree / TESTS).mkdir(parents=True, exist_ok=True)
    for half, needs in HALVES.items():
        if (tree / CORE / needs).exists():
            shutil.copy(HERE / "long-ago" / f"{half}.kt", tree / TESTS)
    env = {k: v for k, v in os.environ.items() if k not in ("ANDROID_HOME", "ANDROID_SDK_ROOT")}
    env |= {"NEUE_LONG_AGO": str(folder), "NEUE_LONG_AGO_AS": name, "NEUE_LONG_AGO_DOES": does, "NEUE_LONG_AGO_N": str(args.duels), "NEUE_LONG_AGO_FROM": str(args.first)}
    # The duels first: the rest is kept of them.
    for tests in ("*LongAgoTest", "*LongAgo*sTest"):
        with open(logs / f"{folder.name}-{name}.log", "a") as log:
            run(["./gradlew", "--no-daemon", "--max-workers=2", ":core:jvmTest", "--tests", tests, "--rerun"], tree / "app", env, log)


def same(folder):
    """The results and the puzzles, which both apps read whole."""
    apart = 0
    for what in ("results", "puzzles"):
        a, b = folder / f"{what}.now", folder / f"{what}.rust"
        if a.exists() and a.read_text().split() != b.read_text().split():
            print(f"  {what}: the two apps read them otherwise: {a} and {b}")
            apart += 1
    return apart


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("folder", type=pathlib.Path)
    p.add_argument("releases", nargs="*", default=RELEASES)
    p.add_argument("--duels", type=int, default=40)
    p.add_argument("--from", dest="first", type=int, default=1)
    args = p.parse_args()
    folder = args.folder.resolve()
    logs, trees = folder / "logs", folder / "trees"
    logs.mkdir(parents=True, exist_ok=True)
    now = trees / "now"
    tree_of("HEAD", now)
    failed = 0
    for release in args.releases or RELEASES:
        kept = folder / release
        kept.mkdir(exist_ok=True)
        tree_of(f"neue-v{release}", trees / release)
        kotlin(trees / release, kept, "then", "write", args, logs)
        kotlin(now, kept, "now", "read", args, logs)
        env = os.environ | {"NEUE_LONG_AGO": str(kept)}
        with open(logs / f"{release}-rust.log", "a") as log:
            run(["cargo", "test", "-p", "neue-lanes", "--test", "long_ago"], TREE / "rust", env, log)
            run(["cargo", "test", "-p", "neue-pages", "--test", "duel_long_ago"], TREE / "rust", env, log)
        compare = [sys.executable, "-I", str(HERE / "long-ago-compare.py"), str(kept)]
        subprocess.run([*compare, "then", "now", "8"], check=False)
        failed += subprocess.run([*compare, "now", "rust"], check=False).returncode + same(kept)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
