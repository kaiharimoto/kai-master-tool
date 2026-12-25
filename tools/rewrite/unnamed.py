#!/usr/bin/env python3
"""Which of the Kotlin app's functions, members and values no Rust file names.

    tools/rewrite/unnamed.py                    # fails for each that nothing explains, and for each line that explains nothing
    tools/rewrite/unnamed.py --all [part]       # every one of them, explained or not, of the files whose path has `part` in it
    tools/rewrite/unnamed.py --count            # how many there are, a source set a line

A name counts as named when it stands in any file of `rust/crates`, Rust or the Android app's Java, as a word, in Kotlin's spelling or in Rust's (`stepArt`, `step_art`, `STEP_ART`,
`StepArt`): the port says in a comment which Kotlin function a Rust one is, where it has another name. The files that only hold lines of
Kotlin's against change (`neue-lanes/tests/*_pins.rs`) and the wrong ports do not count.

What is left is either missing from Rust or is not wanted there, and `docs/rust/start/unnamed.txt` says which: under each file's path, a
name, a colon and why. `*` stands for every other name of the file. A name that is named somewhere may still be missing: many are common words. So a clean run says
that nothing with a name of its own was forgotten, and no more than that.
"""

import argparse
import collections
import glob
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
LIST = ROOT / "docs/rust/start/unnamed.txt"
SETS = [
    "app/core/src/commonMain", "app/core/src/jvmMain", "app/core/src/androidMain", "app/core/src/wasmJsMain",
    "app/builder/src", "app/table/src", "app/neue/src", "app/androidApp/src/main",
]
DECLARES = re.compile(
    r"\b(?P<kind>fun|val|var|class|object|interface)\s+(?:<[^>]*>+\s*)?(?:[\w.<>?*, ]+?\.)?(?P<name>`[^`]+`|\w+)"
)
OPENS_A_TYPE = re.compile(r"\b(?:class|object|interface)\b")


def bare(text):
    """Kotlin with its comments and the words in its strings blanked, line for line."""
    out, i, size = [], 0, len(text)

    def blank(to):
        nonlocal i
        out.append(re.sub(r"[^\n]", " ", text[i:to]))
        i = to

    while i < size:
        two = text[i : i + 2]
        if two == "//":
            end = text.find("\n", i)
            blank(size if end < 0 else end)
        elif two == "/*":
            deep, at = 1, i + 2
            while deep and at < size:
                if text[at : at + 2] == "/*":
                    deep, at = deep + 1, at + 2
                elif text[at : at + 2] == "*/":
                    deep, at = deep - 1, at + 2
                else:
                    at += 1
            blank(at)
        elif text.startswith('"""', i):
            end = text.find('"""', i + 3)
            end = size if end < 0 else end + 3
            while end < size and text[end] == '"':
                end += 1
            blank(end)
        elif text[i] == '"':
            at, deep = i + 1, 0
            while at < size and (deep or text[at] != '"') and (deep or text[at] != "\n"):
                if not deep and text[at] == "\\":
                    at += 1
                elif text[at : at + 2] == "${":
                    deep, at = deep + 1, at + 1
                elif deep and text[at] == "{":
                    deep += 1
                elif deep and text[at] == "}":
                    deep -= 1
                elif deep and text[at] == '"':
                    # A string inside a string's own code.
                    at += 1
                    while at < size and text[at] not in '"\n':
                        at += 2 if text[at] == "\\" else 1
                at += 1
            blank(min(at + 1, size))
        elif re.match(r"'(?:\\u[0-9a-fA-F]{4}|\\.|[^\\'\n])'", text[i : i + 8]):
            blank(i + text[i + 1 :].index("'", 1 if text[i + 1] != "\\" else 2) + 2)
        else:
            out.append(text[i])
            i += 1
    return "".join(out)


def declared(text):
    """What a file declares at its top or in a type of its own, each with its line; never what stands in a function's body."""
    text = bare(text)
    # What each open bracket is: a type's body, whose members count, or anything else.
    stack = []
    for at in re.finditer(r"[{}()]|\b(?:fun|val|var|class|object|interface)\b", text):
        what = at.group()
        if what in "{(":
            stack.append("type" if what == "{" and is_type(text, at.start()) else what)
        elif what in "})":
            if stack:
                stack.pop()
        elif all(open_ == "type" for open_ in stack):
            found = DECLARES.match(text, at.start())
            if found and not re.search(r"\b(?:in|companion)\s*$", text[max(0, at.start() - 12) : at.start()]):
                yield found["name"].strip("`"), text.count("\n", 0, at.start()) + 1
    # A primary constructor's values are members too.
    for head in re.finditer(r"\bclass\s+\w+(?:<[^>]*>)?[^({\n]*\(", text):
        deep, at = 1, head.end()
        while deep and at < len(text):
            if deep == 1:
                found = re.compile(r"\b(?:val|var)\s+(\w+)\s*:").match(text, at)
                if found and not text[at - 1].isalnum():
                    yield found[1], text.count("\n", 0, at) + 1
            deep += {"(": 1, "{": 1, ")": -1, "}": -1}.get(text[at], 0)
            at += 1


def is_type(text, brace):
    """Whether the brace opens a type's body: back past its supertypes and its constructor stands `class`, `object` or `interface`."""
    at, deep = brace - 1, 0
    while at >= 0:
        letter = text[at]
        if letter in ")":
            deep += 1
        elif letter in "(":
            deep -= 1
            if deep < 0:
                return False
        elif not deep and letter in "{};":
            break
        elif not deep and letter == "=" and text[at - 1 : at + 1] != "==":
            break
        at -= 1
    head = text[at + 1 : brace]
    last = None
    for found in re.finditer(r"\b(fun|val|var|class|object|interface|init|get|set|constructor|if|else|for|while|when|try|return)\b", head):
        last = found
        if found[1] in ("class", "object", "interface"):
            tail = head[found.end() :]
            while re.search(r"\([^()]*\)", tail):
                tail = re.sub(r"\([^()]*\)", "", tail)
            # `object : X {` in an expression is a type too, and so is an enum's entry's; both hold overrides alone.
            return not re.search(r"\n\s*(?:\w+\s+)*(?:fun|val|var|init)\b", tail)
    return False if last else False


def spellings(name):
    snake = re.sub(r"(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])", "_", name).lower()
    camel = "".join(part[:1].upper() + part[1:] for part in snake.split("_"))
    return {name, snake, snake.upper(), camel}


def named():
    words = set()
    sources = [glob.glob(str(ROOT / f"rust/crates/*/**/*.{kind}"), recursive=True) for kind in ("rs", "java")]
    for path in sum(sources, []):
        if "/target/" in path or path.endswith("_pins.rs") or "/mutants" in path:
            continue
        words.update(re.findall(r"\w+", pathlib.Path(path).read_text(errors="replace")))
    return words


def unnamed():
    """File by file, the names no Rust file has, each with its line."""
    words = named()
    out = collections.OrderedDict()
    for part in SETS:
        for path in sorted(glob.glob(str(ROOT / part / "**/*.kt"), recursive=True)):
            if re.search(r"/(?:\w*Test|test)/", path):
                continue
            missing = collections.OrderedDict()
            for name, line in declared(pathlib.Path(path).read_text()):
                if name != "_" and not spellings(name) & words:
                    missing.setdefault(name, line)
            if missing:
                out[str(pathlib.Path(path).relative_to(ROOT / "app"))] = missing
    return out


def explained():
    """`unnamed.txt`: under a file's path, `name: why`."""
    out, file = {}, None
    if not LIST.exists():
        return out
    for number, line in enumerate(LIST.read_text().splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        if not line.startswith(" "):
            file = out.setdefault(line.strip(), {})
            continue
        name, colon, why = line.strip().partition(": ")
        if file is None or not colon or not why.strip():
            sys.exit(f"{LIST}:{number}: a file's path at the margin, and under it `name: why`")
        for one in name.split(", "):
            file[one] = why.strip()
    return out


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--all", nargs="?", const="", metavar="part")
    ask.add_argument("--count", action="store_true")
    asked = ask.parse_args()
    found, known = unnamed(), explained()
    if asked.count:
        count = collections.Counter()
        for file, names in found.items():
            count["/".join(file.split("/")[:3])] += len(names)
        for part, many in count.items():
            print(f"{many:6} {part}")
        print(f"{sum(count.values()):6} in all")
        return 0
    if asked.all is not None:
        for file, names in found.items():
            if asked.all in file:
                print(file)
                for name, line in names.items():
                    why = known.get(file, {}).get(name, known.get(file, {}).get("*", "?"))
                    print(f"  {name}:{line}  {why}")
        return 0
    failed = 0
    for file, names in found.items():
        why = known.get(file, {})
        left = [f"{name}:{line}" for name, line in names.items() if name not in why and "*" not in why]
        if left:
            failed += len(left)
            print(f"{file}: {' '.join(left)}")
    for file, why in known.items():
        for name in why:
            if name != "*" and name not in found.get(file, {}) or name == "*" and file not in found:
                failed += 1
                print(f"unnamed.txt: {file}: {name} is named by now, or gone")
    if failed:
        print(f"\n{failed} to read: is it missing from Rust, or is it not wanted there? Say which in {LIST.relative_to(ROOT)}.")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
