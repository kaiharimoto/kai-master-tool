"""A release of the preview's APK put over the release before it, on an emulator, as a person's tablet takes it.

    update-walk-android.py --old <apk> --new <apk>

The two differ in their version alone. The older is installed and given a deck and files, all made up; half of the newer is refused; the
newer goes over the running app and opens with everything as it was; and the older does not go back over it.
"""

import argparse
import hashlib
import os
import re
import sqlite3
import subprocess
import tempfile
import time
from pathlib import Path

PACKAGE = "rs.neue.preview"
FOLDER = "files/neue-rs-preview"
LIBRARY = f"{FOLDER}/neue-rs-store.db"
DECK = ("made-up-deck", "A made-up deck", "900000001,900000002", "", "")
MADE_UP = {
    "ai/decks/made-up-deck.md": b"- a made-up note\n",
    "ai/guides/made-up-deck.book.json": b'{"made":"up"}',
    "duel/replays/made-up.json": b'{"made":"up"}',
    "present/made-up/made-up.txt": "Laterne\n".encode(),
}


def fail(words):
    raise SystemExit(f"FAILED: {words}\n{shell('logcat -d -v tag | grep -E NeuePanic\\|AndroidRuntime\\|NeueStart | tail -30', fails=True)}")


def adb(*words, given=None, fails=False):
    came = subprocess.run(["adb", *words], input=given, capture_output=True)
    if came.returncode and not fails:
        raise SystemExit(f"FAILED: adb {' '.join(words)}: {came.stdout[-1000:]!r} {came.stderr[-1000:]!r}")
    return came


def shell(words, fails=False):
    return adb("shell", words, fails=fails).stdout.decode("utf-8", "replace").replace("\r\n", "\n").strip()


def reads(name):
    """A file of the app's own, byte for byte; nothing where there is none."""
    return adb("exec-out", f"run-as {PACKAGE} cat '{name}' 2>/dev/null", fails=True).stdout


def writes(name, body):
    with tempfile.NamedTemporaryFile() as held:
        held.write(body)
        held.flush()
        adb("push", held.name, "/data/local/tmp/made-up")
    shell("chmod 644 /data/local/tmp/made-up")
    shell(f"run-as {PACKAGE} mkdir -p '{name.rsplit('/', 1)[0]}'")
    shell(f"run-as {PACKAGE} cp /data/local/tmp/made-up '{name}'")
    if reads(name) != body:
        fail(f"{name} could not be written")


def version_of(apk):
    return re.search(r"\d+\.\d+\.\d+", apk.name)[0]


def installed():
    """The version Android holds."""
    return re.findall(r"versionName=(\S+)", shell(f"dumpsys package {PACKAGE}"))


def runs():
    return shell(f"pidof {PACKAGE}", fails=True).split()


def opens(version, what):
    """Started from its icon, and drawing; by its own log it is `version`."""
    shell("logcat -c")
    shell(f"am start -W -n {PACKAGE}/.StartActivity")
    until = time.monotonic() + 60
    while "frame 1 drawn" not in shell("logcat -d -v tag -s NeueFrame"):
        if time.monotonic() > until:
            fail(f"{what}: it drew nothing in a minute")
        time.sleep(1)
    time.sleep(3)
    if len(runs()) != 1:
        fail(f"{what}: it runs as {runs()}")
    starts = [line for line in reads(f"{FOLDER}/logs/neue.log").decode().splitlines() if "started" in line]
    if not starts or version not in starts[-1]:
        fail(f"{what}: what runs says that it is another: {starts[-1:]}")


def decks():
    with tempfile.TemporaryDirectory() as at:
        for end in ("", "-wal", "-journal"):
            if body := reads(LIBRARY + end):
                Path(at, "library.db" + end).write_bytes(body)
        library = sqlite3.connect(Path(at, "library.db"))
        try:
            return library.execute("SELECT * FROM deckEntity WHERE id = ?", DECK[:1]).fetchall()
        finally:
            library.close()


def stands(version, was, what):
    """`version` alone is there, with the person's things as they were."""
    if installed() != [version]:
        fail(f"{what}: Android holds {installed()}, not {version}")
    icons = shell(f"cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER {PACKAGE}")
    icons = [line.strip() for line in icons.splitlines() if line.strip().startswith(PACKAGE + "/")]
    if len(icons) != 1:
        fail(f"{what}: its icons are {icons}")
    for name, body in MADE_UP.items():
        if reads(f"{FOLDER}/{name}") != body:
            fail(f"{what}: {name} is not as it was")
    if decks() != was:
        fail(f"{what}: the deck is not as it was: {decks()}")
    if crashed := shell("logcat -d -b crash").replace("--------- beginning of crash", "").strip():
        fail(f"{what}: it crashed: {crashed[:2000]}")
    print(f"{what}: {version}, one icon, the folder whole", flush=True)


def refused(apk, what):
    came = adb("install", "-r", str(apk), fails=True)
    said = (came.stdout + came.stderr).decode("utf-8", "replace")
    if came.returncode == 0 and "Success" in said:
        fail(f"{what} was taken")
    print(f"{what}, refused: {' '.join(re.findall(r'INSTALL_[A-Z_]+', said)[:1]) or said.strip()[-200:]}", flush=True)


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--old", type=Path, required=True)
    ask.add_argument("--new", type=Path, required=True)
    of = ask.parse_args()
    # Nobody's own phone: it installs, and writes in the app's folder.
    guard = Path(__file__).resolve().parent.parent / "android" / "emulator-only.sh"
    let = subprocess.run(["bash", str(guard)], stdout=subprocess.PIPE, text=True)
    if let.returncode != 0:
        raise SystemExit(2)
    os.environ["ANDROID_SERIAL"] = let.stdout.strip()
    old, new = version_of(of.old), version_of(of.new)
    if hashlib.sha256(of.old.read_bytes()).digest() == hashlib.sha256(of.new.read_bytes()).digest():
        fail("the two are one")
    if installed():
        fail(f"{PACKAGE} is installed here already")

    adb("install", str(of.old))
    opens(old, "Installed")
    # Its library as it stands, with a deck more.
    shell(f"am force-stop {PACKAGE}")
    time.sleep(2)
    with tempfile.TemporaryDirectory() as at:
        file = Path(at, "library.db")
        for end in ("", "-wal", "-journal"):
            if body := reads(LIBRARY + end):
                Path(str(file) + end).write_bytes(body)
        library = sqlite3.connect(file)
        library.execute("PRAGMA journal_mode = DELETE")
        with library:
            library.execute("INSERT INTO deckEntity VALUES (?, ?, ?, ?, ?, '', NULL, 1, 1)", DECK)
        library.close()
        for end in ("-wal", "-shm", "-journal"):
            shell(f"run-as {PACKAGE} rm -f '{LIBRARY}{end}'")
        writes(LIBRARY, file.read_bytes())
    for name, body in MADE_UP.items():
        writes(f"{FOLDER}/{name}", body)
    opens(old, "Opened again")
    was = decks()
    if len(was) != 1:
        fail(f"the deck was not laid: {was}")
    stands(old, was, "Installed")

    before = runs()
    with tempfile.TemporaryDirectory() as at:
        half = Path(at, "half.apk")
        half.write_bytes(of.new.read_bytes()[: of.new.stat().st_size // 2])
        refused(half, "Half an APK")
    if runs() != before:
        fail("half an APK ended the app")
    stands(old, was, "After half an APK")

    # Over the running app, as an update on a tablet comes.
    adb("install", "-r", str(of.new))
    opens(new, "The newer over the older")
    stands(new, was, "The newer over the older")

    refused(of.old, "The older over the newer")
    stands(new, was, "After the older")


if __name__ == "__main__":
    main()
