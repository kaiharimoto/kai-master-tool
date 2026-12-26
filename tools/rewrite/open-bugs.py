#!/usr/bin/env python3
"""The bugs that are open today, listed at the top of docs/rust/BUGS.md from the rows below it.

A row is open where its last cell begins "Open in both", "Open in Rust alone" or "Open in Kotlin alone"; the Kotlin app's own go
with the Kotlin app, so they are only counted and named. Run it after any change of a row's state:

    python3 -I tools/rewrite/open-bugs.py            writes the list
    python3 -I tools/rewrite/open-bugs.py --check    fails where the list is not what the rows say
"""
import re
import sys
from pathlib import Path

FILE = Path(__file__).resolve().parents[2] / "docs/rust/BUGS.md"
HEAD = "## Open today"
RANK = {"Serious": 0, "Middling": 1, "Small": 2, "In tests, CI and tools": 3}


def rows(text):
    part = None
    for line in text.split("\n"):
        if line.startswith("## "):
            part = line[3:]
        found = re.match(r"\| (B\d+) \|", line)
        if found and part in RANK:
            cells = [cell.strip() for cell in re.split(r"(?<!\\)\|", line)[2:-1]]
            yield found[1], part, cells[0], cells[-1]


def first(words, most):
    """The first sentence, or as many whole words as fit."""
    end = re.search(r"[.:](?= )", words)
    words = words[: end.start()] if end and end.start() >= 25 else words.rstrip(".")
    if len(words) <= most:
        return words
    words = words[:most].rsplit(" ", 1)[0].rstrip(",;")
    return words + ("`" if words.count("`") % 2 else "") + "…"


def section(text):
    here, there = [], []
    for number, part, what, state in rows(text):
        if state.startswith(("Open in both", "Open in Rust")):
            here.append((RANK[part], number, part, what, state))
        elif state == "Open" or state.startswith(("Open ", "Open.")):
            there.append(number)
    out = [HEAD, "", "Written by `tools/rewrite/open-bugs.py` from the rows below; never by hand.", ""]
    out.append(f"**In the Rust app: {len(here)}.** The row of each says the rest, and why some wait on purpose.")
    last = None
    for rank, number, part, what, state in sorted(here, key=lambda row: row[0]):
        if rank != last:
            out += ["", f"*{part}*", ""]
            last = rank
        alone = " (Rust alone)" if state.startswith("Open in Rust") else ""
        out.append(f"- **{number}**{alone} {first(what, 170)}")
    out += ["", f"**In the Kotlin app alone, or in its tests: {len(there)}.** They go when it does: {', '.join(there)}.", "", ""]
    return "\n".join(out)


def main():
    text = FILE.read_text(encoding="utf-8")
    start = text.find(HEAD + "\n")
    if start < 0:
        start = end = text.index("## Serious\n")
    else:
        end = text.index("## Serious\n")
    new = text[:start] + section(text) + text[end:]
    if "--check" in sys.argv[1:]:
        if new != text:
            sys.exit("docs/rust/BUGS.md: the list of what is open is not what its rows say: python3 -I tools/rewrite/open-bugs.py")
        return
    FILE.write_text(new, encoding="utf-8")


main()
