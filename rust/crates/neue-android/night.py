#!/usr/bin/env python3
"""A night on a phone: the app used by a finger for five minutes in every quarter of an hour and left alone between, and for the last hour
the screen off. What it held and drew is read every minute, and held to: that it is one process from its first page to its last, that
memory does not climb, that nothing is drawn with nobody there, that a phone with its screen off is let sleep, and that nothing is lost.

    night.py --apk <apk> <out-folder> [--minutes 300]     on the emulator `adb` reaches, and on nothing else
    night.py --here <out-folder> [--minutes 10]           on the stand-in (examples/stand_in.rs): the script tried, nothing measured

As the desk's (tools/soak/night.py, docs/PERFORMANCE.md §4), and with the hands of the long day (day.py). In a night of 300 minutes a round
is 15 and the screen is off for the last 60; a shorter one is the same made smaller. No agents: a phone has none. Ai answers instead.

Two count the memory: Android (`dumpsys meminfo`: the whole of it with its share of what others use too, PSS, and of that the native heap),
and the app in its own log's minute lines. Android's is judged.

Writes into <out-folder>: summary.md, minutes.csv, pictures, and the app's log.
"""

import argparse
import datetime
import importlib.util
import os
import re
import subprocess
import sys
import time

import day
from day import Gone

# The desk's night has the same name: what reads a log's lines and draws a line through them is its.
sys.path.insert(0, os.path.join(day.HERE, "..", "..", "..", "tools", "soak"))
_of = importlib.util.spec_from_file_location("desks_night", os.path.join(sys.path[0], "night.py"))
desks = importlib.util.module_from_spec(_of)
_of.loader.exec_module(desks)

# Written down before a first whole night, from the long day (day.py: 165 MB at rest once warm, 169 after fifty minutes more) and the desk's.
RISE = day.GROWS_MB  # MB over the second half, by a line through the minutes at rest
DARK = desks.IDLE  # MB while the screen is off, when nothing is done at all
USED = desks.USED  # MB an hour while it is used, where that came to more than USED_LEAST
USED_LEAST = desks.USED_LEAST
# A line through fewer looks than this says nothing, and a night cut short has no more.
FEW = 4
# Seconds after the last touch before nothing may be drawn: the app is awake for a minute.
AWAKE = 75

# How a line of the app's log says when it was written.
WRITTEN = "%Y-%m-%d %H:%M:%S"
# Where it is left between, a page a round. The builder's is where the finger ends.
PAGES = ("builder", "decks", "siding", "format", "prep")


def middle(looks):
    """The look that held the middle amount; none of none."""
    return sorted(looks, key=lambda look: look[1])[len(looks) // 2] if looks else None


class Emulator(day.Emulator):
    def weighs(self):
        """What Android counts as the app's, in MB: all of it, and its native heap."""
        said = self.shell(f"dumpsys meminfo {self.pkg}")
        whole = re.search(r"TOTAL PSS:\s+(\d+)|^\s*TOTAL\s+(\d+)", said, re.M)
        native = re.search(r"^\s*Native Heap\s+(\d+)", said, re.M)
        return (int(whole[1] or whole[2]) / 1024 if whole else None, int(native[1]) / 1024 if native else None)

    def clock(self):
        """The time by the phone's own clock and in its own zone, as its log says it."""
        return datetime.datetime.strptime(self.shell("date '+%Y-%m-%d %H:%M:%S'").strip(), WRITTEN).timestamp()

    def dark(self):
        self.shell("input keyevent KEYCODE_SLEEP")

    def light(self):
        self.shell("input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard")

    def is_dark(self):
        return "mWakefulness=Awake" not in self.shell("dumpsys power")

    def why_ended(self):
        """Android's own words on how the app's processes ended, the last first."""
        said = self.shell(f"dumpsys activity exit-info {self.pkg}")
        return "; ".join(re.sub(r"\s+", " ", line).strip() for line in said.splitlines() if "reason=" in line)[:400]


class StandIn(day.StandIn):
    off = False

    def weighs(self):
        with open(f"/proc/{self.app.pid}/status", encoding="utf-8") as of:
            said = of.read()
        return tuple(int(re.search(rf"{name}:\s+(\d+)", said)[1]) / 1024 for name in ("VmRSS", "RssAnon"))

    def clock(self):
        return time.time()

    def dark(self):
        self.off = True
        self.home()

    def light(self):
        self.off = False
        self.front()

    def is_dark(self):
        return self.off

    def why_ended(self):
        return ""


class Plan:
    """When everything happens, in seconds from the first page, for a night of `minutes`."""

    def __init__(self, minutes, here):
        self.end = minutes * 60
        self.last = self.end * 4 // 5
        self.round = max(240 if here else 300, self.end // 20)
        self.busy = 60 if here else self.round // 3
        # How often it is looked at, and how long after the last touch it may still draw.
        self.look, self.awake = 5 if here else 60, AWAKE
        # So long at the end of the dark nobody asks how it is. Android's own answer to that has the app tidy its memory, which wakes
        # half a dozen of its threads: they were the script's (the first half hour at GitHub, 26 December 2026).
        self.quiet = min(300, (self.end - self.last) // 3)


class Night(day.Day):
    def __init__(self, phone, out, minutes, here):
        super().__init__(phone, out, 0, here)
        self.plan, self.minutes = Plan(minutes, here), minutes
        self.samples.close()
        os.remove(self.samples.name)
        # Every look: seconds from the start, PSS and native MB, the frames since the look before, and what went on.
        self.looks, self.pids, self.does, self.rested = [], [], 0, []
        # The first rest after Chessy took the page over, once, after Ai's fifth answer: her pictures are held from then on.
        self.after_her = None

    def now(self):
        return time.time() - self.began

    def looked(self, what, frames):
        """One look at it. The frames are those since `frames`, and what they are now is given back."""
        drawn = self.phone.page()["frames"]
        pid = self.phone.pid()
        if not self.pids or pid != self.pids[-1][1]:
            self.pids.append((self.now(), pid))
            if len(self.pids) > 1:
                self.held(False, f"at {self.now() / 60:.0f} minutes it is another process than before ({pid or 'none'}): "
                                 f"{self.phone.why_ended() or 'Android says nothing of it'}")
        whole, native = self.phone.weighs() if pid else (None, None)
        self.looks.append((self.now(), whole, native, drawn - frames, what))
        return drawn

    def uses(self, until):
        """The day's own errands one after another until then."""
        errands = (("the builder", self.builds), ("the library", self.decks), ("the guide", self.reads), ("a duel", self.duels),
                   ("Ai", self.asks), ("Prep", self.prepares))
        done, frames, looked = 0, self.phone.page()["frames"], self.now()
        # Two at the least, however slow they are.
        while self.now() < until or done < 2:
            name, does = errands[self.does % len(errands)]
            # Which time it is that this errand is run: one of the builder's adds a card, and the next takes one out.
            time_of_it = self.does // len(errands) + 1
            self.does += 1
            done += 1
            self.step(name, lambda: does(time_of_it))
            if self.now() - looked > self.plan.look:
                frames, looked = self.looked("used", frames), self.now()
        self.step("home", self.comes_home)

    def left(self, n):
        """A page left on show."""
        page = PAGES[n % len(PAGES)]
        if page != "builder":
            self.step(page, lambda: self.phone.tap(f"shell:go:{page}"))
        return page

    def rests(self, until, what):
        """Nobody there until then, looked at every minute. Whatever is drawn once it is at rest is told with its minute."""
        phone, plan = self.phone, self.plan
        phone.wait(min(plan.awake, max(0, until - self.now())))
        frames, drew, first = phone.page()["frames"], [], len(self.looks)
        while self.now() + plan.look <= until:
            phone.wait(plan.look)
            frames = self.looked(what, frames)
            if self.looks[-1][3] > day.DRAWS:
                drew.append(f"{self.looks[-1][3]} at {self.now() / 60:.0f} min")
        looks = self.looks[first:]
        if looks:
            self.rested.append(looks)
            if phone.taken_over and self.after_her is None:
                self.after_her = len(self.rested) - 1
        self.held(not drew and (looks or self.here), f"at rest in {what} it drew " + (f"frames: {'; '.join(drew[:8])}" if drew else f"nothing in {len(looks)} looks"))

    def sleeps_through(self):
        """The last hour with the screen off, and the phone woken after it."""
        phone, plan = self.phone, self.plan
        pid = phone.pid()
        phone.dark()
        phone.wait(1 if self.here else 15)
        self.held(phone.is_dark(), "the screen is off")
        ends = self.now() + plan.end - plan.last
        self.rests(ends - plan.quiet, "the dark")
        began = self.now()
        ticks, woken = (None, None) if self.here else (phone.ticks(), phone.woken())
        phone.wait(max(0, ends - self.now()))
        if not self.here:
            after, times = phone.ticks(), phone.woken()
            minutes = max(1, (self.now() - began) / 60)
            if None in (ticks, after) or not woken or not times:
                self.held(False, "what it does with the screen off could not be read")
            else:
                by = {name: count - woken.get(name, 0) for name, count in times.items() if count > woken.get(name, 0)}
                most = ", ".join(f"{name} {count}" for name, count in sorted(by.items(), key=lambda it: -it[1])[:6])
                used, woke = (after - ticks) / minutes, sum(by.values()) / minutes
                self.held(used <= day.TICKS, f"with the screen off it took {used:.1f} hundredths of a second of the processor a minute")
                self.held(woke <= day.WAKES, f"with the screen off its threads woke {woke:.1f} times a minute ({most or 'none'})")
            holds = phone.holds()
            self.held(not holds, f"it holds the phone awake: {'; '.join(holds)[:400]}" if holds else "nothing of it holds the phone awake")
        phone.light()
        phone.wait(1 if self.here else 5)
        self.held(not phone.is_dark() and phone.in_front(), "the screen on again, the app is what stands there")
        self.held(phone.pid() == pid and bool(pid), "and it is the process that was there before")
        phone.picture("after-the-dark")
        self.step("home", self.comes_home)
        self.held(phone.page()["total"] == self.cards, f"with the {self.cards} cards it had")

    def lives(self):
        phone, plan = self.phone, self.plan
        phone.begins()
        phone.wait(3)
        self.held(phone.stands("card:main:0", 60), "opened on the made-up scene")
        phone.picture("begins")
        self.paper = self.seen = phone.paper()
        self.began, n = time.time(), 0
        self.looked("opened", phone.page()["frames"])
        # A round that would have no rest is not begun.
        while plan.last - self.now() > plan.busy + plan.awake + plan.look:
            starts = self.now()
            self.note(f"\n### Round {n + 1}, at {starts / 60:.0f} minutes\n")
            self.uses(starts + plan.busy)
            self.rests(min(starts + plan.round, plan.last), self.left(n))
            n += 1
        self.note(f"\n### The screen off, at {self.now() / 60:.0f} minutes\n")
        self.sleeps_through()
        phone.home()
        phone.wait(4)
        self.kept("the night's end")
        self.judged(n)
        crashes = phone.ends()
        self.held(not crashes, "nothing crashed" if not crashes else f"the crash buffer: {crashes[:600]}")

    # What it came to.

    def of_the_app(self):
        """The minute lines of the app's own log, which is kept: seconds from the first page, MB and frames."""
        rows, first = [], self.phone.clock() - self.now()
        for name in ("neue.1.log", "neue.log"):
            said = (self.phone.file(f"logs/{name}") or b"").decode("utf-8", "replace")
            if said:
                with open(os.path.join(self.out, name), "w", encoding="utf-8") as to:
                    to.write(said)
            for line in said.splitlines():
                found = desks.MINUTE.match(line)
                if found:
                    at = datetime.datetime.strptime(found[1], WRITTEN).timestamp() - first
                    rows.append((at, int(found[2]), int(found[3] or 0)))
        return rows

    def slowest(self):
        """The frames a debug build says took over a tenth of a second, and what the longest five went on. Said, and held to nothing."""
        with open(os.path.join(self.out, "neue.txt"), encoding="utf-8", errors="replace") as of:
            slow = [(int(found[2]), found[1]) for found in re.finditer(r"(frame \d+ took (\d+) ms: .*)", of.read())]
        self.note(f"- {len(slow)} frames took over 100 ms" + "".join(f"\n  - {words}" for _, words in sorted(slow, reverse=True)[:5]))

    def judged(self, rounds):
        plan = self.plan
        weighed = [look for look in self.looks if look[1] is not None]
        with open(os.path.join(self.out, "minutes.csv"), "w", encoding="utf-8") as to:
            to.write("seconds,pss_mb,native_mb,frames,what\n")
            for at, whole, native, frames, what in self.looks:
                to.write(f"{at:.0f},{'' if whole is None else round(whole, 1)},{'' if native is None else round(native, 1)},{frames},{what}\n")
        app = self.of_the_app()
        self.note(f"\n### The night\n\n- {self.now() / 60:.0f} minutes, {rounds} rounds, {self.does} errands, {self.away} times put away")
        self.held(len(self.pids) == 1 and bool(self.pids[0][1]), "one process from the first page to the last")
        self.slowest()
        without = len(self.looks) - len(weighed)
        self.held(not without, f"Android did not say what it held in {without} of {len(self.looks)} looks" if without else
                  f"Android said what it held in all of {len(self.looks)} looks")
        if not weighed:
            return
        most = max(weighed, key=lambda look: look[1])
        table = ["", "| | First | Most | Last |", "| --- | --- | --- | --- |",
                 f"| Android's count of the whole (PSS), MB | {weighed[0][1]:.0f} | {most[1]:.0f} (at {most[0] / 60:.0f} min) | {weighed[-1][1]:.0f} |"]
        natives = [look[2] for look in weighed if look[2] is not None]
        if natives:
            table.append(f"| Of that its native heap, MB | {natives[0]:.0f} | {max(natives):.0f} | {natives[-1]:.0f} |")
        if app:
            each = [row[1] for row in app]
            table.append(f"| What the app says is its alone, MB | {each[0]} | {max(each)} | {each[-1]} |")
        for line in [*table, ""]:
            self.note(line)
        # The app writes a line a minute, whatever goes on; a phone with its screen off may put that off, so it is held to the rest alone.
        due = int(plan.last // 60)
        written = [row for row in app if 0 <= row[0] < plan.last]
        self.held(self.here or len(written) >= due - 2, f"its own log has {len(written)} minute lines of the {due} with the screen on")

        # Each rest by the middle one of its looks, for one look alone may fall on a moment: but for the first round's, which fills what a
        # page makes once, and those before Chessy came.
        ends = [middle([look for look in looks if look[1] is not None]) for looks in self.rested]
        ends = [look for look in ends if look and look[4] != "the dark"][max(1, self.after_her or 0):]
        dark = [look for look in weighed if look[4] == "the dark"]
        second = [look for look in ends if look[0] >= plan.end / 2] + dark
        # On the stand-in the lines are drawn, and nothing is measured by them.
        for words, rows, wrong in (
            ("while it is used", ends, lambda rows: desks.climb(rows) > USED and desks.rise(rows) > USED_LEAST),
            ("over the second half", second, lambda rows: desks.rise(rows) > RISE),
            ("with the screen off", dark, lambda rows: desks.rise(rows) > DARK),
        ):
            if self.minutes < 300 and len(rows) < FEW:
                self.note(f"- not judged: memory {words}, by {len(rows)} looks alone")
                continue
            known = desks.climb(rows) is not None
            self.held(self.here or known and not wrong(rows), f"memory {words}: {desks.said(rows)}, by {len(rows)} looks")


def main():
    asked = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    asked.add_argument("out")
    asked.add_argument("--apk")
    asked.add_argument("--here", action="store_true")
    asked.add_argument("--minutes", type=int, default=300)
    given = asked.parse_args()
    if given.here == bool(given.apk):
        asked.error("one of --apk and --here")
    # In less than 30 the dark is over before anything is to be seen of it.
    if not (10 if given.here else 30) <= given.minutes <= 300:
        asked.error("a night is 30 to 300 minutes")
    if not given.here:
        day.emulator_or_nothing()

    def last(night):
        if given.minutes < 300:
            night.note("\nThis was not a whole night: it shows that the night runs, and not that nothing leaks.")
        night.note(f"\n{night.failed} failed." if night.failed else "\nAll of it held.")
        return not night.failed

    right = day.walks(given.out, 2 if given.here else 8, lambda: (StandIn if given.here else Emulator)(given.out, given.apk),
                      lambda phone: Night(phone, given.out, given.minutes, given.here),
                      lambda _: f"## A night on a phone, in the Rust app: {given.minutes} minutes\n", last)
    sys.exit(0 if right else 1)


if __name__ == "__main__":
    main()
