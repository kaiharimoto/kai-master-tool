#!/usr/bin/env python3
"""The builder's gestures as the Kotlin app answers them, for the Rust rewrite (docs/rust/R3.md, fixtures/README.md).

Each script of `fixtures/ui/builder/gestures/scripts.json` is played through the studio's real handlers on the made-up
scene (`tools/shoot.sh --gestures=...`, `GestureStudio.kt`), each into an empty data folder, and what it leaves is
written beside the scripts: `<name>.log`, the deck by passcode after every step; `<name>.png`, the page at the end; and
`<name>.semantics.jsonl`, the page's semantics tree.

    tools/rust/builder_gestures.py [--out <folder>] [--only <name>]
    tools/rust/builder_gestures.py --compare <folder> <other>

`--compare` holds two shootings to each other: the same logs, the same pictures byte for byte, and the same semantics
read by their bounds and named properties (a node's id and order differ between runs). Shoot twice into scratch
folders and compare before committing.
"""

import argparse
import json
import os
import subprocess
import sys
import tempfile

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCENE = os.path.join(REPO, "fixtures", "ui", "builder")
GESTURES = os.path.join(SCENE, "gestures")
MARK = "[neue-studio] gesture "

# The properties of a semantics node that say what it is; the rest name Java's lambdas, which differ between runs.
KEPT = {"Text", "ContentDescription", "EditableText", "Role", "ToggleableState", "Selected", "Disabled",
        "StateDescription", "Focused", "TextSelectionRange"}


def scripts():
    with open(os.path.join(GESTURES, "scripts.json"), encoding="utf-8") as f:
        return json.load(f)


def shoot(script, out):
    """One script shot into `out`, each run into a data folder of its own."""
    name = script["name"]
    with tempfile.TemporaryDirectory(prefix="gestures-") as data:
        args = [
            os.path.join(REPO, "tools", "shoot.sh"),
            "--page=builder",
            f"--scene={SCENE}",
            f"--data={data}",
            "--ai-off=true",
            f"--out={out}",
            f"--name={name}",
            f"--semantics={os.path.join(out, name + '.semantics.jsonl')}",
            f"--gestures={script['gestures']}",
        ]
        if "query" in script:
            args.append(f"--query={script['query']}")
        run = subprocess.run(args, capture_output=True, text=True, check=False)
    if run.returncode != 0:
        sys.stderr.write(run.stdout[-4000:] + run.stderr[-4000:])
        raise SystemExit(f"{name}: the studio failed")
    lines = [line[len(MARK):] for line in run.stdout.splitlines() if line.startswith(MARK)]
    steps = [s for s in script["gestures"].split(";") if s.strip()]
    if len(lines) != len(steps):
        raise SystemExit(f"{name}: {len(lines)} steps logged for {len(steps)}")
    with open(os.path.join(out, name + ".log"), "w", encoding="utf-8") as f:
        f.write("".join(line + "\n" for line in lines))
    print(f"{name}: {len(lines)} steps")


def semantics(path):
    """A semantics file as a set of (bounds, properties): what is compared of it."""
    out = set()
    with open(path, encoding="utf-8") as f:
        for line in f:
            node = json.loads(line)
            props = {k: v for k, v in node.get("props", {}).items() if k in KEPT}
            out.add((tuple(node["bounds"]), json.dumps(props, sort_keys=True)))
    return out


def compare(a, b):
    wrong = []
    for script in scripts():
        name = script["name"]
        for ext in (".log", ".png"):
            with open(os.path.join(a, name + ext), "rb") as f, open(os.path.join(b, name + ext), "rb") as g:
                if f.read() != g.read():
                    wrong.append(name + ext)
        if semantics(os.path.join(a, name + ".semantics.jsonl")) != semantics(os.path.join(b, name + ".semantics.jsonl")):
            wrong.append(name + ".semantics.jsonl")
    if wrong:
        raise SystemExit("differ: " + ", ".join(wrong))
    print("the same")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default=GESTURES)
    parser.add_argument("--only")
    parser.add_argument("--compare", nargs=2)
    args = parser.parse_args()
    if args.compare:
        compare(*args.compare)
        return
    os.makedirs(args.out, exist_ok=True)
    for script in scripts():
        if args.only is None or script["name"] == args.only:
            shoot(script, os.path.abspath(args.out))


if __name__ == "__main__":
    main()
