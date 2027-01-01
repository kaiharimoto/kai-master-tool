"""The Lounge as full as it gets, for hours in minutes: the Rust app as it really runs, its clocks hurried (`walk_clock.c`), eight rooms, and
fifteen friends with a bad line each (`rooms.js`), who duel, watch, speak, lose their lines, sleep, go and come back.

    rooms.py --rust <the program> [--hours 4] [--faster 20] [--seed 1] [--keep <folder>]

The friends are no pages but speak the page's own wire, so that fifteen of them leave the computer to the app. What each is told is looked
at as it comes (`rooms.js` says what of); here it is the app that is: its memory, threads and files every ten minutes, and once everybody
has gone. The first hour is for filling what it keeps; after it nothing may grow. It needs what `evening.py` does, less the browsers.
"""

import argparse
import json
import shutil
import subprocess
import tempfile
import threading
from pathlib import Path

from evening import HERE, THIS, App, Model, Trouble, brings_up, fail, free, pretends

# In so many of the rooms, the first ones made, whoever watches sees only what is face-up, by kai's word.
FACE_UP = 3
# How much the app may hold more at its end than after its first hour, in MB, and how many threads and files more than before anybody came.
GROWS, LEFT = 15, 4


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--rust", type=Path, required=True)
    ask.add_argument("--keep", type=Path)
    ask.add_argument("--hours", type=float, default=4)
    ask.add_argument("--faster", type=int, default=20)
    ask.add_argument("--seed", type=int, default=1)
    given = ask.parse_args()
    given.port, given.kotlin, given.show, given.engines = free(), None, True, []
    folder = (given.keep or Path(tempfile.mkdtemp())).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    app = App("Rust", "0.0.0", "neue-rs-store.db", folder / "rust", lambda app: THIS.stands(app, given.rust))
    app.out, app.model = pretends.GitHub(folder / "github", {}, False), Model()
    of = friends = None
    try:
        of = brings_up(app, given)
        of.opens_the_door()
        friends = subprocess.Popen(["node", str(HERE / "rooms.js"), str(given.port), str(given.faster), str(given.hours * 60), str(given.seed)],
                                   stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        evening(of, friends)
    except Trouble as why:
        fail(f"the hours could not go on: {why}")
    finally:
        if friends:
            friends.kill()
        for pid in [*THIS.own(app), *app.ran()]:
            if THIS.alive(pid):
                THIS.kills(pid)
    if not given.keep:
        shutil.rmtree(folder, ignore_errors=True)
    if of.failed:
        fail("\n  ".join([f"{len(of.failed)} faults", *of.failed[:40]]))
    print("The rooms went well")


def evening(of, friends):
    came, ready = {}, threading.Event()

    def reads():
        for line in friends.stdout:
            said = json.loads(line)
            if "wrong" in said:
                of.wrong(said["wrong"])
            elif "says" in said:
                of.says(said["says"])
            came.update(said)
            if "ready" in said:
                ready.set()
        ready.set()

    weighs = lambda: of.rows.append((of.minutes() / 60, *of.holds(), of.lines()))  # noqa: E731
    weighs()
    reader = threading.Thread(target=reads, daemon=True)
    reader.start()
    if not ready.wait(120) or "ready" not in came:
        raise Trouble("the friends never made the eight rooms")
    # Said at the window: nobody sits in a room yet, so that each has its “Go in”, in the order they were made.
    for nth in range(FACE_UP):
        of.presses("Go in", nth)
        of.presses("On", 1)
        of.presses("Back to the lobby")
    friends.stdin.write("go\n")
    friends.stdin.flush()
    begun, wrote = of.minutes(), -1
    while friends.poll() is None:
        if of.minutes() // 10 > wrote:
            wrote = of.minutes() // 10
            weighs()
            of.says("the app holds {:.1f} MB, {} threads, {} files; {} lines stand at the door".format(*of.rows[-1][1:]))
        if of.minutes() - begun > of.given.hours * 60 * 1.5 + 60:
            of.wrong("the friends never came to an end")
            break
        of.waits(0.2)
    reader.join(10)
    if "over" not in came:
        return of.wrong("the friends broke off")
    for what, n in sorted(came["count"].items()):
        of.says(f"{n} {what}")
    # Everybody gone, and the three minutes over that a place is kept.
    of.waits(5)
    weighs()
    before, hour, last = of.rows[0], next((row for row in of.rows[1:] if row[0] >= 1), of.rows[1]), of.rows[-1]
    hours = [next((row[1] for row in of.rows if row[0] >= n), last[1]) for n in range(1, int(of.given.hours) + 1)]
    of.says(f"at each hour's end the app held {' '.join(f'{mb:.1f}' for mb in hours)} MB")
    of.says("before anybody came {:.1f} MB, {} threads, {} files; after an hour {:.1f}, {}, {}; with everybody gone {:.1f}, {}, {}".format(*before[1:4], *hour[1:4], *last[1:4]))
    if last[4]:
        of.wrong(f"{last[4]} lines stand at the door after everybody left")
    for what, was, now in (("threads", before[2], last[2]), ("files", before[3], last[3])):
        if now > was + LEFT:
            of.wrong(f"{now - was} {what} more than before anybody came")
    if last[1] > hour[1] + GROWS:
        of.wrong(f"the app holds {last[1] - hour[1]:.0f} MB more than after its first hour")
    records = of.records()
    if len(records) != came["over"]:
        of.wrong(f"{came['over']} duels came to an end, and {len(records)} are written down")
    of.says(f"{came['over']} duels ended, {len(records)} written down")


if __name__ == "__main__":
    main()
