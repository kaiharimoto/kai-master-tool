#!/usr/bin/env python3
"""The window's frame as the Kotlin app draws it, for the Rust rewrite (docs/rust/R3.md, fixtures/README.md).

Each shot of `fixtures/ui/frame/shots.json` is the builder on the made-up scene (`fixtures/ui/builder/`) in one state of
the frame round it: a look, the rail out, the palette, the help, a menu, a dialog, a phone. The studio draws it
(`tools/shoot.sh`) from an empty data folder, and what it writes stands beside the list: `<name>.png`, the window; and
`<name>.semantics.jsonl`, its semantics tree.

    tools/rust/frame_shots.py [--of <page>] [--out <folder>] [--only <name> ...]
    tools/rust/frame_shots.py --compare <folder> <other>

`--of building` shoots another folder of `fixtures/ui` whose list is of the builder too. `--compare` holds two shootings to each other, the pictures byte for byte and the semantics by their bounds and named
properties. Shoot twice into scratch folders and compare before committing.
"""

import argparse
import json
import os
import subprocess
import sys
import tempfile

from builder_gestures import REPO, SCENE, semantics

PAGES = os.path.join(REPO, "fixtures", "ui")


def shots(page):
    with open(os.path.join(PAGES, page, "shots.json"), encoding="utf-8") as f:
        return json.load(f)


def shoot(shot, out):
    """One shot into `out`, from a data folder of its own."""
    name = shot["name"]
    with tempfile.TemporaryDirectory(prefix="frame-") as data:
        run = subprocess.run(
            [
                os.path.join(REPO, "tools", "shoot.sh"),
                "--page=builder",
                f"--scene={SCENE}",
                f"--data={data}",
                "--ai-off=true",
                f"--out={out}",
                f"--name={name}",
                f"--semantics={os.path.join(out, name + '.semantics.jsonl')}",
                *shot["args"],
            ],
            capture_output=True,
            text=True,
            check=False,
        )
    if run.returncode != 0:
        sys.stderr.write(run.stdout[-4000:] + run.stderr[-4000:])
        raise SystemExit(f"{name}: the studio failed")
    trim(os.path.join(out, name + ".semantics.jsonl"))
    print(f"{name}: shot", flush=True)


def trim(path):
    """The tree without its actions, and without what stands out of view. What a node can do is a lambda's name, which Java
    gives anew every run, and three quarters of the file; and a list's rows past its edge have an empty box, so nothing is
    held to them, and some of the help's say a real card's name, which no fixture may (fixtures/README.md)."""
    with open(path, encoding="utf-8") as f:
        nodes = [json.loads(line) for line in f]
    nodes = [node for node in nodes if node["bounds"][0] < node["bounds"][2] and node["bounds"][1] < node["bounds"][3]]
    with open(path, "w", encoding="utf-8") as f:
        for node in nodes:
            props = node["props"].items()
            node["props"] = {k: v for k, v in props if not str(v).startswith("AccessibilityAction(")}
            f.write(json.dumps(node, ensure_ascii=False, separators=(",", ":")) + "\n")


def compare(page, a, b):
    """What differs between two shootings, by name."""
    wrong = []
    for name in (shot["name"] for shot in shots(page)):
        with open(os.path.join(a, name + ".png"), "rb") as x, open(os.path.join(b, name + ".png"), "rb") as y:
            if x.read() != y.read():
                wrong.append(f"{name}: the pictures differ")
        if semantics(os.path.join(a, name + ".semantics.jsonl")) != semantics(os.path.join(b, name + ".semantics.jsonl")):
            wrong.append(f"{name}: the semantics differ")
    return wrong


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--of", default="frame")
    parser.add_argument("--out")
    parser.add_argument("--only", nargs="*")
    parser.add_argument("--compare", nargs=2)
    args = parser.parse_args()
    if args.compare:
        wrong = compare(args.of, *args.compare)
        print("\n".join(wrong) or "the same")
        return 1 if wrong else 0
    out = os.path.abspath(args.out or os.path.join(PAGES, args.of))
    os.makedirs(out, exist_ok=True)
    for shot in shots(args.of):
        if not args.only or shot["name"] in args.only:
            shoot(shot, out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
