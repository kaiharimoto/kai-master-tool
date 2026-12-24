#!/usr/bin/env python3
"""Every pinned line of Kotlin's that Kotlin no longer holds, all at once: the pin tests stop at their first.

Run from the repository's root. It reads the tests' text, so a pin's port and the tests' own words are left out by what they
look like, and one of them may still be shown: the tests are the judge. A line shown is a question before it is a change:
does Rust do what the new line does?
"""
import glob
import os
import re

ASIDE = re.compile(r"neue[_-]|\{file\}|\{why\}|\{line\}|pinned lines|^[\w:]+(/|::)|transcribed|android:")
ONE_SPACE = re.compile(r"\s+")
# A pin may name its file from here, as tools_pins does.
ROOTS = ("", "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/", "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/")
TEXT = re.compile(r'r#"(.*?)"#|"((?:[^"\\]|\\.)*)"', re.S)


def said(match):
    if match[1] is not None:
        return match[1]
    text = re.sub(r"\\u\{([0-9a-f]+)\}", lambda k: chr(int(k[1], 16)), match[2])
    return re.sub(r"\\(.)", lambda k: {"n": "\n", "t": "\t"}.get(k[1], k[1]), text)


def kotlin(path, kept={}):
    if path not in kept:
        there = next((root + path for root in ROOTS if os.path.isfile(root + path)), None)
        kept[path] = None
        if there:
            with open(there, encoding="utf-8") as file:
                kept[path] = ONE_SPACE.sub(" ", file.read())
    return kept[path]


def main():
    moved = 0
    for test in sorted(glob.glob("rust/crates/*/tests/*pins.rs")):
        with open(test, encoding="utf-8") as file:
            text = file.read()
        whose = None
        for match in TEXT.finditer(text):
            line = said(match)
            if line.endswith(".kt") and "/" in line:
                whose = line
                if kotlin(line) is None:
                    print(f"{test}: no file {line}")
            elif whose and kotlin(whose) and len(line) > 22 and " " in line and not ASIDE.search(line):
                if ONE_SPACE.sub(" ", line).strip() not in kotlin(whose):
                    moved += 1
                    print(f"{test}: {whose.rsplit('/', 1)[-1]} | {line[:200]!r}")
    print(f"{moved} moved")


main()
