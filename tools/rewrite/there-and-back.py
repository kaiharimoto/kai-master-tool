#!/usr/bin/env python3
"""The duels two versions keep, carried from one to the other and back, each going on with what the other left.

    tools/rewrite/there-and-back.py <folder> --week <an older commit's folder> [--kotlin 1.3.9] [--duels 40]

Kotlin's release, by its own code, writes duels, replays, combos, house rulings, results and puzzles as the app keeps them. Then
each version in turn opens the whole folder, plays every duel on, works on every replay, adds to every list and lays it out for the
next: the Rust app of the older commit, this tree's, the older again, Kotlin's, and this tree's. After each, all three read
everything, and what they make of it is compared a step at a time, as `long-ago.py` does.

The Rust apps do it in their own page over their own files; Kotlin by its core, whose codecs are what its page reads and writes by.
`--week` is a tree of the older commit's (`git worktree add <folder> <commit>`). It needs Maven (tools/rewrite/maven.sh) and cargo,
no Android SDK, and nothing of the person's.
"""
import argparse
import importlib.util
import os
import pathlib
import shutil
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
TREE = HERE.parent.parent
ACTS = "duel_there_and_back"

spec = importlib.util.spec_from_file_location("long_ago", HERE / "long-ago.py")
ago = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ago)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("folder", type=pathlib.Path)
    p.add_argument("--week", type=pathlib.Path, required=True)
    p.add_argument("--kotlin", default="1.3.9")
    p.add_argument("--duels", type=int, default=40)
    p.add_argument("--from", dest="first", type=int, default=1)
    args = p.parse_args()
    folder, week = args.folder.resolve(), args.week.resolve()
    logs = folder / "logs"
    logs.mkdir(parents=True, exist_ok=True)
    old = folder / "trees" / args.kotlin
    ago.tree_of(f"neue-v{args.kotlin}", old)
    shutil.copy(TREE / f"rust/crates/neue-pages/tests/{ACTS}.rs", week / "rust/crates/neue-pages/tests")

    def cargo(tree, name, of, env):
        with open(logs / f"{name}.log", "a") as log:
            ago.run(["cargo", "test", *of, "--", "--nocapture"], tree / "rust", os.environ | env, log)

    def reads(at):
        ago.kotlin(old, at, "kotlin", "read", args, logs)
        for name, tree in (("week", week), ("rust", TREE)):
            cargo(tree, f"{at.name}-{name}", ["-p", "neue-lanes", "--test", "long_ago"], {"NEUE_LONG_AGO": str(at)})
            if name == "week":
                for f in [*at.glob("*.rust"), *at.glob("*.plays-rust")]:
                    f.rename(f.with_suffix(f.suffix.replace("rust", "week")))
        apart = 0
        for one in ("kotlin", "week"):
            compare = [sys.executable, "-I", str(HERE / "long-ago-compare.py"), str(at), one, "rust"]
            apart += subprocess.run(compare, check=False).returncode
            for what in ("results", "puzzles"):
                a, b = at / f"{what}.{one}", at / f"{what}.rust"
                if a.exists() and a.read_text().split() != b.read_text().split():
                    print(f"  {what}: the two read them otherwise: {a} and {b}")
                    apart += 1
        return apart

    at = folder / "0-kotlin-writes"
    at.mkdir()
    ago.kotlin(old, at, "kotlin", "write", args, logs)
    apart = reads(at)
    for n, who in enumerate(["week", "rust", "week", "kotlin", "rust"], 1):
        to = folder / f"{n}-{who}-goes-on"
        if who == "kotlin":
            shutil.copytree(at, to, ignore=shutil.ignore_patterns("*.rust", "*.week", "*.kotlin", "*.plays-*"))
            ago.kotlin(old, to, "kotlin", "on", args, logs)
        else:
            to.mkdir()
            env = {"NEUE_THERE": str(at), "NEUE_BACK": str(to)}
            cargo(week if who == "week" else TREE, to.name, ["-p", "neue-pages", "--test", ACTS], env)
        at = to
        apart += reads(at)
    sys.exit(1 if apart else 0)


if __name__ == "__main__":
    main()
