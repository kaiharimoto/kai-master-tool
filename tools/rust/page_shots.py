#!/usr/bin/env python3
"""A page as the Kotlin app draws it, for the Rust rewrite: every shot of `fixtures/ui/<page>/shots.json`, by the studio.

    tools/rust/page_shots.py world --out <folder>                  # all of them, about a minute each once it is built
    tools/rust/page_shots.py world --out <folder> --only desk phone
    tools/rust/page_shots.py takes --out <folder> --check         # and each says what the committed one says

Each is drawn from an empty data folder, on the made-up scene (`fixtures/ui/builder/`), with Ai off and **no network**: a
picture drawn with one has carried a real set's name. No Android SDK is needed, and none may be fetched for it. What it writes
is `<name>.png` and `<name>.semantics.jsonl`. **Look at every picture before it is committed**: the repository is public, and a
real card's name, picture or set may not be in it. Then lay them beside the shots' list. A name that is drawn already in the
folder is passed over, so a stopped run goes on.
"""

import argparse
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import time

REPO = pathlib.Path(__file__).resolve().parents[2]

# A proxy nothing answers at. Gradle's own files are in its cache by then; a first build is made with the network, below.
NOWHERE = " ".join(f"-D{kind}.proxyHost=127.0.0.1 -D{kind}.proxyPort=1" for kind in ("http", "https"))


# What would lead Gradle to an Android SDK, whose licence is kai's to accept (docs/harness/DECISIONS.md, 24 December).
SDK_NAMES = ("ANDROID_HOME", "ANDROID_SDK_ROOT", "ANDROID_NDK_HOME", "ANDROID_NDK_ROOT")


def without_an_sdk():
    """The surroundings to draw in, with no Android SDK named; it stops where the build's own file names one."""
    named = REPO / "app" / "local.properties"
    if named.exists() and re.search(r"^\s*(sdk|ndk|android)\.dir", named.read_text(encoding="utf-8"), re.MULTILINE):
        sys.exit(f"{named} names an Android SDK, and none is needed: take its line out first")
    return {name: value for name, value in os.environ.items() if name not in SDK_NAMES}


def built():
    """The studio compiled once with the network, since its packages may not be on the machine yet."""
    flags = ["--quiet", "-Pmastertool.android=true", "-Pmastertool.studio=true"]
    subprocess.run(["./gradlew", *flags, ":studio:jvmJar"], cwd=REPO / "app", check=True, env=without_an_sdk())


def here(name, out):
    return (out / f"{name}.png").exists() and (out / f"{name}.semantics.jsonl").exists()


def drawn(shot, out):
    """One shot into `out`: whether the studio made a picture and its semantics."""
    name = shot["name"]
    semantics = out / f"{name}.semantics.jsonl"
    with tempfile.TemporaryDirectory(prefix="shot-") as home:
        args = [arg.replace("<repo>", str(REPO)) for arg in shot["args"]]
        run = subprocess.run(
            [
                str(REPO / "tools" / "shoot.sh"),
                f"--scene={REPO}/fixtures/ui/builder",
                f"--data={home}/data",
                "--ai-off=true",
                f"--out={out}",
                f"--name={name}",
                f"--semantics={semantics}",
                *args,
            ],
            capture_output=True,
            text=True,
            # The studio keeps the field it last read under the system's own data folder, so that is made anew as well.
            env={**without_an_sdk(), "JAVA_TOOL_OPTIONS": NOWHERE, "XDG_DATA_HOME": f"{home}/share"},
        )
    if run.returncode or not here(name, out):
        print((run.stdout + run.stderr)[-1500:], file=sys.stderr)
        return False
    return True


def read(file):
    """What a shot's semantics say: every box's words and where it stands. The rest names Java's own objects, new each run.
    A clock or a date runs on as the studio draws, so words with a number in them are read without it and without their box."""
    said = []
    for line in file.read_text(encoding="utf-8").splitlines():
        node = json.loads(line)
        for name in ("Text", "ContentDescription", "EditableText"):
            if name in node.get("props", {}):
                words = str(node["props"][name])
                plain = re.sub(r"[0-9]+", "0", words)
                said.append((name, plain, node["bounds"] if plain == words else None))
    return sorted(said, key=repr)


def moved(page, name, out):
    """What the committed shot says and this one does not, and the other way round."""
    was, now = (read(folder / f"{name}.semantics.jsonl") for folder in (REPO / "fixtures" / "ui" / page, out))
    return [f"- {said}" for said in was if said not in now] + [f"+ {said}" for said in now if said not in was]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("page")
    parser.add_argument("--out", required=True, type=pathlib.Path)
    parser.add_argument("--only", nargs="*", default=[])
    parser.add_argument("--check", action="store_true", help="hold the words and boxes drawn to the committed shots'")
    asked = parser.parse_args()
    out = asked.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    shots = json.loads((REPO / "fixtures" / "ui" / asked.page / "shots.json").read_text(encoding="utf-8"))
    wanted = [shot for shot in shots if not asked.only or shot["name"] in asked.only]
    unknown = set(asked.only) - {shot["name"] for shot in shots}
    if unknown:
        sys.exit(f"not in the list: {', '.join(sorted(unknown))}")
    built()
    failed = []
    for shot in wanted:
        name = shot["name"]
        if here(name, out):
            continue
        began = time.time()
        good = drawn(shot, out)
        print(name, "drawn" if good else "FAILED", f"{time.time() - began:.0f}s", flush=True)
        if not good:
            failed.append(name)
    print(f"{len(wanted) - len(failed)} of {len(wanted)} drawn")
    for name in (shot["name"] for shot in wanted if asked.check and shot["name"] not in failed):
        if lines := moved(asked.page, name, out):
            print(f"{name} is not as it is committed:", *lines[:20], sep="\n  ")
            failed.append(name)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
