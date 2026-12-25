#!/usr/bin/env python3
"""What the Rust app does with a store a newer Kotlin wrote: one word it does not know, in each place where it knows a few.

    tools/rewrite/later_words.py <folder>    after `tools/rewrite/stores.sh --home <folder>`; writes <folder>/words.said.tsv

For each place (an enum's word, a kind's; `first_of_each`) of each store: a copy of the made-up folder with another word there, and nothing else changed.
Where the place lies in a list, what holds it is added after the one that was there, as a newer version leaves old things beside new.
The app opens the folder, visits every page and changes one thing in each store (`neue-app/tests/every_store.rs`). A line then says
what became of the document, and which of the steps would not go on over it. `--jobs <n>` runs so many at once (3).
"""
import argparse
import concurrent.futures
import copy
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

WORD = "A_LATER_BUILDS_WORD"
# A list whose things are told apart by something else than an id: a second one like the first would be dropped as the same.
IN_PLACE = ("desk.json",)
ROOT = Path(__file__).resolve().parents[2]


def built():
    """The test's own program, built once."""
    out = subprocess.run(["cargo", "test", "-p", "neue-app", "--test", "every_store", "--no-run", "--message-format=json"],
                         cwd=ROOT / "rust", check=True, capture_output=True, text=True).stdout
    for line in out.splitlines():
        one = json.loads(line)
        if one.get("reason") == "compiler-artifact" and one["target"]["name"] == "every_store" and one.get("executable"):
            return one["executable"]
    raise SystemExit("the test was not built")


def documents(path, text):
    return [json.loads(line) for line in text.splitlines() if line.strip()] if path.endswith(".jsonl") else json.loads(text)


def first_of_each(rows):
    """One place for each name with the two above it: a list's second thing, and an effect inside an effect, say nothing new."""
    seen = {}
    for path, way in rows:
        seen.setdefault((path, *[key for key in way.split("/") if key and not key.isdigit()][-3:]), (path, way))
    return list(seen.values())


def text_of(path, doc):
    say = lambda one: json.dumps(one, ensure_ascii=False, separators=(",", ":"))
    return "".join(say(one) + "\n" for one in doc) if path.endswith(".jsonl") else say(doc)


def another(one):
    """A copy of a thing in a list, under an id of its own."""
    one = copy.deepcopy(one)
    if isinstance(one, dict) and isinstance(one.get("id"), str):
        one["id"] += "-later"
    return one


def with_word(doc, way, beside=True):
    """`doc` with the word at `way`: in a second one of the outermost list it lies in, or in place of the word there."""
    keys = [int(k) if k.isdigit() else k for k in way.strip("/").split("/")]
    at, added = doc, not beside
    for depth, key in enumerate(keys[:-1]):
        if isinstance(at, list) and not added:
            at.append(another(at[key]))
            key, added = len(at) - 1, True
        elif isinstance(at, dict):
            key = str(key)
        at = at[key]
    last = keys[-1]
    if isinstance(at, list) and not added:
        at.append(WORD)
        added = True
    else:
        at[last if isinstance(at, list) else str(last)] = WORD
    return beside and added


def leaves(e, at=""):
    if isinstance(e, dict):
        for k, v in e.items():
            yield from leaves(v, f"{at}.{k}" if at else k)
    elif isinstance(e, list):
        for v in e:
            yield from leaves(v, at)
    elif e is not None:
        yield at, float(e) if isinstance(e, (int, float)) and not isinstance(e, bool) else e


def lost(was, now):
    """The values that are not there any more, by their names."""
    left = list(leaves(now))
    out = []
    for leaf in leaves(was):
        if leaf in left:
            left.remove(leaf)
        else:
            out.append(leaf[0])
    return out


def one(program, home, path, way):
    with tempfile.TemporaryDirectory(prefix="words-") as at:
        at = Path(at)
        shutil.copytree(home, at / "home")
        file = at / "home" / path
        doc = documents(path, file.read_text())
        added = with_word(doc, way, not path.endswith(IN_PLACE))
        was = text_of(path, doc)
        file.write_text(was)
        run = subprocess.run([program, "--exact", "a_folder_with_a_word_nobody_knows_is_opened_and_changed"],
                             env={**os.environ, "NEUE_STORES_WORDS": str(at)}, capture_output=True, text=True, timeout=900)
        if not (at / "said.txt").is_file():
            return path, way, "THE APP ENDED", (run.stdout + run.stderr)[-300:].replace("\n", " ")
        step, refused = "", []
        for line in (at / "said.txt").read_text().splitlines():
            if line.startswith("# "):
                step = line[2:]
            elif line.strip():
                refused.append(f"{step}: {line.strip()[:260]}")
        there = at / "back" / path
        if not there.is_file():
            became = "GONE"
        elif (now := there.read_text()) == was:
            became = "as it was"
        else:
            try:
                gone = lost(doc, documents(path, now))
            except ValueError:
                gone = ["it does not read"]
            # Of the list it was added to, nothing is missing but the word itself.
            names = [key for key in way.split("/") if key and not key.isdigit()]
            top = "" if way.split("/")[1].isdigit() else names[0]
            stands = not added or "-later\"" in now or [at for at in gone if at.startswith(top)] == [".".join(names)]
            word = "the word kept" if WORD in now else "the word read as another" if stands else "THE NEW ONE LOST"
            became = f"written, {word}" + (f"; not there any more: {len(gone)}: {' '.join(sorted(set(gone))[:12])}" if gone else "")
        return path, way, became, " | ".join(refused)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--only", default="", help="the stores whose path holds this")
    asked = parser.parse_args()
    home = asked.folder / "home-plain"
    rows = first_of_each(line.split("\t") for line in (asked.folder / "home.words.tsv").read_text().splitlines() if asked.only in line)
    program = built()
    with concurrent.futures.ThreadPoolExecutor(asked.jobs) as pool:
        said = list(pool.map(lambda row: one(program, home, *row), rows))
    (asked.folder / "words.said.tsv").write_text("".join("\t".join(line) + "\n" for line in said))
    print(f"{len(said)} places; written with something lost: {sum('LOST' in line[2] or 'GONE' in line[2] for line in said)}")


if __name__ == "__main__":
    main()
