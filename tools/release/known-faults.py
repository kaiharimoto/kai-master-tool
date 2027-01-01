#!/usr/bin/env python3
"""Asks the public list of known faults (osv.dev, which holds RustSec's and GitHub's) about every library the Rust app is made of.

    tools/release/known-faults.py [more libraries, a file each, "group:name version" a line]

Read are every Cargo.lock in the repository and tools/release/apk-libraries.txt. Sent are the names and versions of public libraries, and
nothing else. What was looked at before stands in known-faults.json and is told apart. It ends with 0 where nothing is new, with 1 where
something is, and with 2 where the list could not be asked or a file is behind: not knowing is never a yes.

It knows packages. What is built into one from C (Skia, SQLite, QuickJS, whisper.cpp) and FFmpeg are looked up by hand: docs/release/known-faults.md.
"""

import json
import re
import subprocess
import sys
import tomllib
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OSV = "https://api.osv.dev/v1/"
APK = "tools/release/apk-libraries.txt"
GRADLE = "rust/crates/neue-android/apk/build.gradle.kts"
# What that file names otherwise: a list of versions, whose libraries stand in ours by name, and the Java half of a crate, which goes by the
# version Cargo.lock has and is asked about there.
ELSEWHERE = ('platform("org.jetbrains.kotlin:kotlin-bom:', '"org.rustls:rustls-platform-verifier:$')


def asked(path, body=None):
    """What the list answers; tried three times."""
    data = None if body is None else json.dumps(body).encode()
    request = urllib.request.Request(OSV + path, data, {"Content-Type": "application/json"})
    for left in (2, 1, 0):
        try:
            with urllib.request.urlopen(request, timeout=60) as answer:
                return json.load(answer)
        except (OSError, ValueError):
            if not left:
                raise


def crates(lock, text):
    """The packages of a Cargo.lock that came from elsewhere, and where one did not come from crates.io, which the list cannot know."""
    out = set()
    for package in tomllib.loads(text)["package"]:
        source = package.get("source")
        if source is None:
            continue
        if source != "registry+https://github.com/rust-lang/crates.io-index":
            raise ValueError(f"{lock}: {package['name']} comes from {source}, which the list does not know")
        out.add(("crates.io", package["name"], package["version"]))
    return out


def libraries(name, text):
    """The Java libraries of a file, one a line."""
    out = set()
    for line in text.splitlines():
        line = line.split("#")[0].strip()
        if line:
            found = re.fullmatch(r"([^\s:]+:[^\s:]+) (\S+)", line)
            if not found:
                raise ValueError(f"{name}: not a library and its version: {line}")
            out.add(("Maven", found[1], found[2]))
    return out


def behind(gradle, listed):
    """What the APK's build file names by a version that the list of its libraries has not."""
    every = re.findall(r'^\s*(?:implementation|api|runtimeOnly)\((.*)\)', gradle, re.M)
    named = []
    for one in every:
        plain = re.fullmatch(r'"([^":]+:[^":]+):([0-9][^":$]*)"', one)
        if plain:
            named.append(plain.groups())
        elif not any(known in one for known in ELSEWHERE):
            raise ValueError(f"{GRADLE} names a library this cannot read: {one}")
    if not named:
        raise ValueError(f"{GRADLE} names no library this can read")
    return [f"{name} {version}" for name, version in named if ("Maven", name, version) not in listed]


def faults(packages, ask=asked):
    """Each package with what the list has against it, by the fault's id; every page of a long answer read."""
    packages, out = sorted(packages), {}
    waiting = [({"package": {"ecosystem": e, "name": n}, "version": v}, (e, n, v)) for e, n, v in packages]
    while waiting:
        now, waiting = waiting[:500], waiting[500:]
        answers = ask("querybatch", {"queries": [query for query, _ in now]})["results"]
        if len(answers) != len(now):
            raise ValueError("the list answered another number of questions than it was asked")
        for (query, package), answer in zip(now, answers):
            for fault in answer.get("vulns", []):
                out.setdefault(fault["id"], set()).add(package)
            if answer.get("next_page_token"):
                waiting.append(({**query, "page_token": answer["next_page_token"]}, package))
    return out


def main(more):
    locks = subprocess.run(["git", "ls-files", "*Cargo.lock"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.split()
    packages = set()
    for lock in locks:
        packages |= crates(lock, (ROOT / lock).read_text())
    apk = libraries(APK, (ROOT / APK).read_text())
    late = behind((ROOT / GRADLE).read_text(), apk)
    if late:
        print(f"{APK} is behind {GRADLE}: {', '.join(late)}")
        return 2
    packages |= apk
    for file in more:
        packages |= libraries(file, Path(file).read_text())
    seen = json.loads((ROOT / "tools/release/known-faults.json").read_text())["seen"]

    found, new = faults(packages), 0
    met = set()
    for fault in sorted(found):
        for _, name, version in sorted(found[fault]):
            known = f"{name} {version}" in seen.get(fault, [])
            met.add((fault, f"{name} {version}"))
            new += not known
            told = asked(f"vulns/{fault}")
            words = told.get("summary") or told.get("details", "").split("\n")[0]
            print(f"{'seen' if known else 'NEW '}  {name} {version}  {fault}  {words[:140]}")
    for fault, of in seen.items():
        for one in of:
            if (fault, one) not in met:
                print(f"gone  {one}  {fault}  take it out of known-faults.json")
    print(f"{len(packages)} libraries of {len(locks)} lock files and {1 + len(more)} lists: {new} new")
    return 1 if new else 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as why:
        print(f"not known: {why}")
        sys.exit(2)
