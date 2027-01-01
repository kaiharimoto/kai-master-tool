#!/usr/bin/env python3
"""Looks for what should never stand in a public file: the shape of a key, a private key, or somebody's e-mail address.

    tools/release/no-keys.py            every file of words git keeps here, as it is now
    tools/release/no-keys.py --planted  that it finds what it should, and lets the rest be

It says the file, the line and the kind, and never what it found. 0: nothing. 1: something. What is made up for a test says so
in itself ("made-up", "example"); an address of a library's author stands in the notices alone.
"""

import re
import subprocess
import sys

KEYS = {
    "a Google key": rb"AIza[\w-]{35}|GOCSPX-[\w-]{20,}|ya29\.[\w-]{20,}",
    "an Amazon key": rb"(?<![A-Z0-9])(?:AKIA|ASIA)[A-Z0-9]{16}(?![A-Z0-9])",
    "a GitHub token": rb"(?<!\w)(?:gh[pousr]_[A-Za-z0-9]{36}|github_pat_\w{40,})",
    "a provider's key": rb"(?<![\w-])(?:sk-(?:ant-|proj-|or-)?|xai-|gsk_|hf_)[\w-]{32,}",
    "a Slack token": rb"xox[abprs]-[\w-]{20,}",
    "a signed token": rb"eyJ[\w-]{15,}\.eyJ[\w-]{15,}\.[\w-]{20,}",
    "a tunnel's token": rb"(?<![\w+/])eyJhIjoi[\w+/=-]{100,}",
    "a private key": rb"-----BEGIN (?:[A-Z]+ )?PRIVATE KEY-----\s{1,2}[A-Za-z0-9+/=\s]{100}",
}
BEFORE = re.compile(rb"[A-Za-z0-9][\w.+-]{0,60}$")
AFTER = re.compile(rb"((?:[A-Za-z0-9-]{1,40}\.)+(?:com|org|net|io|dev|info|me|de|uk|fr|jp|edu|gg|ca|au|eu))(?![\w.@-]*[\w@])")
NOBODYS = re.compile(rb"(?:^|\.)(?:example(?:\.\w+)?|test|invalid|localhost|users\.noreply\.github\.com)$|^(?:evil|domain|host)\.")
MADE_UP = re.compile(rb"(?i)made.?up|example|sample|fake|planted|0123456789|abcdef|AAAA|xxxx")
# Whole by somebody else, with their own names in it.
THEIRS = re.compile(r"(?i)third-party|licen[cs]e|notices|^legacy/|\.min\.js$|\.lock$|/OFL")


def mails(text):
    """Where each address in `text` is that somebody could have."""
    at = text.find(b"@")
    while at >= 0:
        who, where = BEFORE.search(text, max(0, at - 61), at), AFTER.match(text, at + 1)
        # What stands before the @ of a web address is no person.
        a_page = b"://" in re.split(rb"[\s\"'<>]", text[max(0, at - 80):at])[-1]
        if who and where and not a_page and not NOBODYS.search(where[1]) and who[0].lower() not in (b"git", b"noreply", b"no-reply"):
            yield at
        at = text.find(b"@", at + 1)


def found(name, text):
    """The line and the kind of each in `text`, the file called `name`."""
    if b"\0" in text[:8000]:
        return []  # A picture, a font, a program: nothing of them is words.
    line = lambda at: text.count(b"\n", 0, at) + 1
    out = [(line(m.start()), kind) for kind, shape in KEYS.items() for m in re.finditer(shape, text) if not MADE_UP.search(m[0])]
    if not THEIRS.search(name):
        out += [(line(at), "an e-mail address") for at in mails(text)]
    return sorted(out)


def planted():
    """One of each, put together here so that none of them stands in this file."""
    long = b"q7Zt" * 30
    has = [
        b"AI" + b"za" + long[:35], b"AK" + b"IA" + b"Q7ZT" * 4, b"gh" + b"p_" + long[:36], b"s" + b"k-ant-" + long[:40],
        b"xo" + b"xb-" + long[:30], b"ey" + b"J" + long[:20] + b".ey" + b"J" + long[:20] + b"." + long[:30],
        b"ey" + b"JhIjoi" + long[:110], b"-----BEGIN " + b"PRIVATE KEY-----\n" + long[:120], b"rowan" + b"@reeds.org",
    ]
    none = [b"s" + b"k-made-up-" + long[:40], b"rowan@reeds.example", b"no" + b"reply@reeds.org", b"https://x" + b"@reeds.org/a", b"this@Crews.map", b"a word"]
    missed = [n for n, text in enumerate(has) if len(found("a/file.txt", b"one\n" + text + b"\n")) != 1]
    wrong = [n for n, text in enumerate(none) if found("a/file.txt", text)]
    assert not missed and not wrong, f"missed {missed}, wrong {wrong}"
    print(f"{len(has)} planted and found, {len(none)} let be.")


def main():
    if "--planted" in sys.argv:
        return planted()
    top = subprocess.run(["git", "rev-parse", "--show-toplevel"], check=True, capture_output=True, text=True).stdout.strip()
    names = subprocess.run(["git", "-C", top, "ls-files", "-z"], check=True, capture_output=True).stdout.split(b"\0")
    any_ = False
    for name in filter(None, names):
        name = name.decode("utf-8", "replace")
        try:
            with open(f"{top}/{name}", "rb") as file:
                text = file.read()
        except OSError:
            continue  # A link, or one that is not here now.
        for line, kind in found(name, text):
            any_ = True
            print(f"{name}:{line}: {kind}")
    print("Something that should not be public." if any_ else "Nothing.")
    sys.exit(any_)


if __name__ == "__main__":
    main()
