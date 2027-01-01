#!/usr/bin/env python3
"""Old crews cleared (B814) on three devices over one synced folder, a hundred days and more from a seed.

    old_crews.py <folder> --home <a folder Kotlin wrote> --classpath <file> --cut <librename-cut.so>
                 --program <name>=<neue-pages' tests>,<neue-ai's clears> [--program ...] --mix <pc,tablet,phone> [--mix ...] [--seeds 1-5] [--days 110]

A mix names each device's program: `kotlin`, or a name given with --program. The first two are made as day_five.py's are (fortnight.sh); `clears`
is neue-ai's test program of that name, which does the app's own daily look on a folder at a time it is given.

kai, 25 December 2026: thirty days after a crew ends its full log and its agents' conversations go, and one line stays; one with changes that wait
for a Keep is never cleared; what a conversation read from outside is kept; it holds on every device that syncs; and nothing goes in the first
fourteen days after the switch. Here crews end on the PC and on the tablet, some with changes that wait and are decided weeks later, in
conversations of their own and in ones that both used. The devices sync, look once a day, are used for other things, and by the seed: one is
off for forty days, one's clock is set back or runs wrong, a sync or a look is ended in its middle, a device goes back to the old app, and one
has its whole folder put back from a copy that is weeks old, with the logs and histories that were cleared since.

Asked of every look, file by file: nothing is gone but what is a cleared crew's own (its log, its agents' conversations, a history), no crew
goes that is younger, waits or is in the first fourteen days, and its line is there. Asked of every day: a duel, a guide, a conversation, a deck, a
list's entry that anybody made is there (fortnight.py's and day_five.py's questions). Asked at the end, once all are on and a few days have gone: every
device has each line, no history that was cleared is anywhere, and it stays so."""
import argparse
import collections
import copy
import json
import os
import random
import shutil
import subprocess
import sys

import day_five
import fortnight as f

DAY = f.DAY
RUN = "ai/crewhistory"
ENDED = f"{RUN}/ended-"


class Device(f.Device):
    """One whose program is one of several."""

    def start(self, engine, now):
        self.args = copy.copy(self.args)
        if engine != "kotlin":
            self.args.rust = self.args.programs[engine][0]
        super().start(engine, now)


def log(began, tasks, ended):
    """A crew's log: it began then, and each of its tasks and then it itself was over at `ended`."""
    out = [{"seq": 1, "at": began, "from": "person", "kind": "profile", "text": json.dumps({"id": "study", "name": "Study"})}]
    for n, task in enumerate(tasks):
        out.append({"seq": 10 + n * 10, "at": began + 1, "from": task, "kind": "spawned", "text": f"Look at {task}", "role": "scout"})
        out.append({"seq": 11 + n * 10, "at": ended - 2, "from": task, "kind": "spent", "input": 100, "output": 10, "costUsd": 0.5})
        out.append({"seq": 12 + n * 10, "at": ended - 1, "from": task, "kind": "ended", "to": "root", "state": "done"})
    out.append({"seq": 900, "at": ended, "from": "supervisor", "kind": "budget", "state": "over", "text": "The swarm's run is over."})
    return "".join(json.dumps(one) + "\n" for one in out).encode()


class Crew:
    def __init__(self, device, conversation, began, ended, tasks, waits):
        self.device, self.conversation, self.began, self.ended, self.tasks, self.waits = device, conversation, began, ended, tasks, waits
        self.decided, self.cleared = 0, False
        self.run = f"log-{began}"
        self.log = f"ai/crews/{conversation}/{self.run}.jsonl"
        self.history = f"{RUN}/{conversation}/{self.run}.json"
        self.own = {self.log} | {f"ai/crews/{conversation}/{t}/session.json" for t in tasks}


def every(data):
    """Everything in a folder, by its path, with what it says and when it was written."""
    out = {}
    for here, _, files in os.walk(data):
        for name in files:
            at = f"{here}/{name}"
            with open(at, "rb") as file:
                out[os.path.relpath(at, data)] = (file.read(), os.stat(at).st_mtime_ns)
    return out


class Days(day_five.Three):
    def __init__(self, args, seed, mix):
        super().__init__(args, seed, "crews-" + "-".join(mix))
        self.entered = {}
        for d in self.devices:
            d.__class__ = Device
        self.mix, self.crews, self.looks, self.went, self.back = mix, [], 0, 0, 0
        self.switched = {}
        self.chance = random.Random(seed * 7 + 1)
        self.ahead = {}
        self.early, self.whose = [], collections.Counter()

    # ---- crews

    def clock(self, d):
        return self.now + d.offset

    def put(self, d, path, held):
        at = f"{d.data}/{path}"
        os.makedirs(os.path.dirname(at), exist_ok=True)
        with open(at, "wb") as file:
            file.write(held)
        d.stamp(at, self.now)

    def crew(self, d):
        """A crew that ended on this device just now, in a conversation of its own or in one that another device had a crew in."""
        r = self.chance
        self.token()
        token = self.tokens
        shared = [c.conversation for c in self.crews if c.device is not d]
        conversation = r.choice(shared) if shared and r.random() < 0.3 else f"talk-{token}"
        if any(c.conversation == conversation and c.device is d and c.waits for c in self.crews):
            return
        now = self.clock(d)
        one = Crew(d, conversation, now - 3_600_000, now, [f"a{token}-{n}" for n in range(r.randint(1, 3))], r.random() < 0.4)
        one.truly = self.now
        self.crews.append(one)
        self.put(d, one.log, log(one.began, one.tasks, one.ended))
        for task in one.tasks:
            self.put(d, f"ai/crews/{conversation}/{task}/session.json", json.dumps({"made": f"up {task}"}).encode())
        self.put(d, f"ai/crews/{conversation}/outside.json", json.dumps({one.tasks[0]: ["https://reeds.example"]}).encode())
        said = {"conversation": conversation, "run": one.run, "endedAt": now, "profile": "Study",
                "tasks": [{"id": t, "role": "scout", "state": "done", "brief": "Made up", "report": f"Made up {t}"} for t in one.tasks]}
        self.put(d, one.history, json.dumps(said).encode())
        d.wrote.append((one.history, json.dumps(said).encode()))
        # The conversation itself, which is the person's own.
        talk = f"ai/sessions/{conversation}.json"
        if d.read(talk) is None:
            held = json.dumps(dict(json.loads(self.like["ai/sessions/made-up.json"]), id=conversation)).encode()
            d.write(talk, held, self.now)
        if one.waits:
            self.decision(one, "pending")
        self.say(f"  {d.name}: a crew ended, {conversation}/{one.run}" + (", and what it wrote waits" if one.waits else ""))

    def decision(self, one, state):
        path = f"ai/crews/{one.conversation}/wrote.json"
        at = f"{one.device.data}/{path}"
        was = json.load(open(at)) if os.path.exists(at) else []
        was = [w for w in was if w["task"] not in one.tasks]
        was.append({"n": len(was) + 1, "task": one.tasks[0], "role": "worker", "tool": "t", "resource": "playbook:d", "words": "w", "at": one.ended, "path": "p",
                    "kind": "playbook", "state": state})
        self.put(one.device, path, json.dumps(was).encode())
        if state != "pending":
            one.waits = False
            for c in self.crews:
                if c.device is one.device and c.conversation == one.conversation:
                    c.decided = self.clock(one.device)
            self.say(f"  {one.device.name}: what {one.conversation} wrote is {state}")

    # ---- a day's look

    def look(self, d, cut=None):
        if d.engine == "kotlin":
            return
        before = every(d.data)
        now = self.clock(d)
        env = dict(os.environ, NEUE_CLEARS=d.data, NEUE_CLEARS_NOW=str(now), NEUE_CLEARS_BEGAN=str(self.switched[d.name]), TMPDIR=self.base, HOME=f"{self.base}/{d.name}")
        if cut is not None:
            with open(d.arm, "w") as arm:
                arm.write(str(cut))
            env.update(NEUE_CUT_FILE=d.arm, LD_PRELOAD=self.args.cut)
        if self.args.plant == "idle":
            return
        did = subprocess.run([self.args.programs[d.engine][1], "--exact", "a_day_s_look_as_it_is_told", "--nocapture"], env=env, capture_output=True, text=True)
        if os.path.exists(d.arm):
            os.remove(d.arm)
        if did.returncode != (86 if cut is not None and did.returncode == 86 else 0) or did.returncode == 0 and "@@" not in did.stdout:
            self.fault(f"{d.name} ({d.engine}) could not look: {did.stderr[-300:]}")
            return
        d.restamped(self.now)
        self.looks += 1
        if self.args.plant in ("deletes", "history") and self.looks == 150:
            self.plants(d)
        after = every(d.data)
        gone = set(before) - set(after)
        # A file of lines only grows, by whole lines.
        for path in before:
            if path.startswith(ENDED) and path in after and not set(before[path][0].split(b"\n")) <= set(after[path][0].split(b"\n")):
                self.fault(f"{d.name}: a line of {path} went in a look")
        texts = [held.decode() for path, (held, _) in after.items() if path.startswith(ENDED)]
        lines = {json.loads(one)["id"] for text in texts for one in text.split("\n") if one.strip()}
        cleared = set()
        for path in sorted(gone):
            mine = [c for c in self.crews if c.device is d and path in c.own]
            crew = mine[0] if mine else next((c for c in self.crews if path == c.history), None)
            if crew is None:
                self.fault(f"{d.name} ({d.engine}) deleted {path}, which is no crew's")
                continue
            if f"{crew.conversation}/{crew.run}" not in lines:
                self.fault(f"{d.name} deleted {path} and has no line of its crew")
            if mine or crew.device is d:
                cleared.add(crew)
            elif not crew.cleared:
                self.fault(f"{d.name} deleted {path}, which its own device has not cleared")
        for c in cleared:
            if not c.cleared:
                self.went += 1
                self.say(f"  {d.name} clears {c.conversation}/{c.run}, {(self.now - c.truly) / DAY:.0f} days after its end")
                if now - max(c.ended, c.decided) < 30 * DAY:
                    self.fault(f"{d.name} cleared a crew {(now - max(c.ended, c.decided)) / DAY:.1f} days after its end or its decision")
                if c.waits or any(o.waits and o.device is d and o.conversation == c.conversation for o in self.crews):
                    self.fault(f"{d.name} cleared {c.conversation}, whose changes wait")
                if now - self.switched[d.name] < 14 * DAY:
                    self.fault(f"{d.name} cleared a crew in its first fourteen days")
                if (self.now - c.truly) < 30 * DAY:
                    # No fault: the rule goes by the device's own clock. Which of the two times it had wrong is said.
                    self.early.append(round((self.now - c.truly) / DAY))
                    self.whose["as it looked" if abs(d.offset) >= DAY else "as the crew ended"] += 1
                    if self.args.counted and self.early[-1] < 23:
                        self.fault(f"{d.name} cleared a crew {self.early[-1]} days after its true end: no clock may win more than a week")
                    self.say(f"    early: the clock was {d.offset // DAY} days out now and {(c.ended - c.truly) // DAY} as it ended")
            c.cleared = True
            # It is gone everywhere from now on, by nobody's loss.
            d.wrote.append((c.history, None))
            self.ever.discard(c.history)
        for path in set(before) & set(after):
            if before[path][0] != after[path][0] and not path.startswith(ENDED) and path != "ai/crews/clearing.json":
                self.fault(f"{d.name}: {path} is another after a look")
        for path in set(after) - set(before):
            if not path.startswith(ENDED) and path != "ai/crews/clearing.json" and ".writing-" not in path:
                self.fault(f"{d.name}: {path} came from a look")

    # ---- the days

    def edit(self, d, about=None):
        # A cleared crew's history is no thing for a person to change, move or bring back.
        whole = self.whole
        self.whole = [p for p in whole if not p.startswith(RUN)]
        for path in [p for p in self.old if p.startswith(RUN)]:
            del self.old[path]
        super().edit(d, about)
        self.whole = whole

    def begins(self, d, engine):
        self.again(d, engine)
        if engine != "kotlin":
            self.switched[d.name] = self.clock(d)

    def live(self):
        r = self.r
        self.story = []
        self.begin()
        self.meet(False)
        off, back, wrong = {}, {}, None
        for d, engine in zip(self.devices, self.mix):
            if engine != "kotlin":
                self.begins(d, engine)
        events = self.events()
        for day in range(self.args.days):
            self.now += DAY - r.randint(0, 6) * 3_600_000 if day % 2 else DAY + r.randint(0, 6) * 3_600_000
            self.say(f"day {day}")
            self.about = self.any()
            for what, d, more in events.get(day, []):
                self.say(f"  {what}: {d.name} {more or ''}")
                self.story.append(f"{what} {d.name}")
                if what == "off":
                    off[d.name] = day + more
                elif what == "clock":
                    d.offset = more * DAY
                elif what == "copy":
                    shutil.copytree(d.data, f"{self.base}/{d.name}/older")
                    self.copied = (day, self.now, {c: c.decided for c in self.crews})
                elif what == "older copy":
                    self.put_back(d)
                elif what == "old app":
                    self.again(d, "kotlin")
                    back[d.name] = day + more
            for d, engine in zip(self.devices, self.mix):
                if off.get(d.name) == day:
                    del off[d.name]
                if back.get(d.name) == day:
                    del back[d.name]
                    self.begins(d, engine)
            on = [d for d in self.devices if d.name not in off]
            for d in on:
                self.now += f.MINUTE
                if r.random() < 0.25 and day < self.args.days - 45 and d is not self.devices[2]:
                    self.crew(d)
                if r.random() < 0.3:
                    self.edit(d)
            for c in self.crews:
                if c.waits and c.device in on and self.now - c.truly > 20 * DAY and r.random() < 0.05:
                    self.decision(c, r.choice(["kept", "undone"]))
            order = [(d, what) for d in on for what in ("sync", "look") if what == "look" or r.random() < 0.7]
            r.shuffle(order)
            for d, what in order:
                self.now += f.MINUTE
                cut = r.randint(1, 4) if self.args.cuts and r.random() < 0.08 else None
                if what == "sync":
                    self.sync(d, cut)
                else:
                    self.look(d, cut)
        # All are on, by the right time, and a few days go by.
        for d, engine in zip(self.devices, self.mix):
            d.offset = 0
            if d.engine != engine:
                self.begins(d, engine)
        for day in range(18):
            self.now += DAY
            for d in self.devices:
                self.look(d)
            if day % 3 == 2:
                _, all_ = self.meet(False)
        self.all_there("the end", all_)
        self.ends(all_)
        seen = [set(one) for one in all_]
        for _ in range(3):
            self.now += DAY
            for d in self.devices:
                self.look(d)
            _, all_ = self.meet(False)
        back = sorted({path for a, b in zip(all_, seen) for path in set(a) - b if not path.startswith(ENDED)})
        if back:
            self.fault(f"after the end there come back {back[:5]}")
        self.ends(all_)
        self.end()
        return self

    def put_back(self, d):
        """The whole folder as it was weeks ago, once what was made since is in the store: another disk, or a program that keeps copies."""
        self.sync(d)
        d.close(self.now)
        older = f"{self.base}/{d.name}/older"
        shutil.rmtree(d.data)
        os.rename(older, d.data)
        d.start(d.engine, self.now)
        d.restamped(self.now)
        for c in self.crews:
            if c.device is d and c.truly > self.copied[1]:
                # Its log was nowhere but here. Its history is, and nobody can clear it any more.
                c.device = None
            elif c.device is d and not c.cleared:
                # And what was decided since waits again.
                c.decided = self.copied[2][c]
                at = f"{d.data}/ai/crews/{c.conversation}/wrote.json"
                was = json.load(open(at)) if os.path.exists(at) else []
                c.waits = any(w["task"] in c.tasks and w["state"] == "pending" for w in was)

    def events(self):
        """What goes wrong, and when: by the seed."""
        r, out, days = self.chance, {}, self.args.days
        pc, tablet, phone = self.devices
        if r.random() < 0.7:
            out.setdefault(r.randint(20, days - 60), []).append(("off", r.choice([tablet, phone, pc]), 40))
        if r.random() < 0.6:
            d, at = r.choice([pc, tablet]), r.randint(5, days - 50)
            out.setdefault(at, []).append(("clock", d, r.choice([-200, -40, -3, 3, 40, 400])))
            out.setdefault(at + r.randint(1, 30), []).append(("clock", d, 0))
        switched = [d for d, engine in zip(self.devices[:2], self.mix) if engine != "kotlin"]
        if switched and r.random() < 0.6:
            out.setdefault(r.randint(40, days - 30), []).append(("old app", r.choice(switched), r.randint(1, 20)))
        if r.random() < 0.5:
            d, at = r.choice([pc, tablet]), r.randint(10, days - 45)
            busy = [at + 38 >= day and day + 40 >= at for day, those in out.items() for what, one, _ in those if one is d and what in ("off", "old app", "clock")]
            if not any(busy):
                out.setdefault(at, []).append(("copy", d, 0))
                out.setdefault(at + r.randint(20, 38), []).append(("older copy", d, 0))
        return out

    def edit(self, d, about=None):
        before, lines = len(d.wrote), len(self.log)
        super().edit(d, about)
        for path, held in d.wrote[before:]:
            if path in f.BY_PATH and held is not None:
                self.entered.setdefault(path, set()).update(e for e in f.BY_PATH[path].entries(held) if "tok-" in str(e))
        # One that found nothing to change says nothing.
        said = self.log[-1] if len(self.log) > lines else ""
        if said.endswith((" settings covers", " settings arts")):
            key = said.rsplit(" ", 1)[1]
            self.entered.setdefault(key, set()).add(f"tok-{self.tokens}" if key == "covers" else str(f.CARD + self.tokens))

    def all_there(self, step, all_):
        """Every entry that anybody put into a list is in it on every device, unless somebody took it out; and each device reads all it has."""
        for d, held in zip(self.devices, all_):
            settings = json.loads(held["prefs/neue.json"])
            for path, entered in self.entered.items():
                there = settings.get(path, {}) if path in ("covers", "arts") else f.BY_PATH[path].entries(held.get(path))
                lost = {e for e in entered if e not in there and e not in self.taken}
                self.checks += len(entered)
                if lost:
                    self.fault(f"after {step}: gone from {path} on {d.name} ({d.engine}): {sorted(lost)[:4]}")
                    entered -= lost
            unread = d.do(self.now, "reads")
            if unread:
                self.fault(f"after {step}: {d.name} ({d.engine}) does not read {sorted(unread)[:4]}")

    def plants(self, d):
        """A fault put in by hand, to see it found: a thing that is no crew's deleted by the look, or a cleared crew's history back."""
        if self.args.plant == "deletes":
            path = next(path for path in sorted(every(d.data)) if path.startswith("duel/"))
            os.remove(f"{d.data}/{path}")
        else:
            crew = next(c for c in self.crews if c.cleared)
            os.makedirs(os.path.dirname(f"{d.data}/{crew.history}"), exist_ok=True)
            with open(f"{d.data}/{crew.history}", "w") as back:
                back.write("{}")
            path = crew.history
        self.say(f"  planted on {d.name}: {path}")

    def ends(self, all_):
        """In the end every line is everywhere and no history of a cleared crew is anywhere; what was not cleared is whole."""
        self.stay_again, self.twice = 0, 0
        for d, held in zip(self.devices, all_):
            lines = {}
            for path in held:
                if path.startswith(ENDED):
                    for one in d.read(path).decode().split("\n"):
                        if one.strip():
                            line = json.loads(one)
                            lines.setdefault(line["id"], []).append(line)
            for here, _, files in os.walk(f"{d.data}/ai"):
                half = [name for name in files if ".writing-" in name]
                if half:
                    self.fault(f"{d.name} has {half[0]} in {here[len(d.data) + 1:]}, left half written")
            for c in self.crews:
                ident = f"{c.conversation}/{c.run}"
                if c.cleared and ident not in lines:
                    self.fault(f"{d.name} has no line of {ident}")
                for line in lines.get(ident, [])[:1]:
                    if self.args.plant == "line" and c is next(c for c in self.crews if c.cleared):
                        line = {k: v for k, v in line.items() if k != "costUsd"}
                    # What it was, what for, how it ended and what it cost.
                    want = {"conversation": c.conversation, "run": c.run, "began": c.began, "ended": c.ended, "profile": "Study", "what": f"Look at {c.tasks[0]}",
                            "input": 100 * len(c.tasks), "output": 10 * len(c.tasks), "costUsd": 0.5 * len(c.tasks)}
                    other = {k: (v, line.get(k)) for k, v in want.items() if line.get(k) != v}
                    if other or [(t["id"], t["state"]) for t in line.get("tasks", [])] != [(t, "done") for t in c.tasks]:
                        self.fault(f"{d.name}: the line of {ident} says otherwise: {other or line.get('tasks')}")
                if len(lines.get(ident, [])) > 1:
                    self.twice += 1
                due = c.device is d and d.engine != "kotlin" and not any(o.waits and o.device is d and o.conversation == c.conversation for o in self.crews)
                # By its own count of days a device that was off, or whose clock jumped, takes longer (B1787): never so long as this.
                age, here = (90, 90) if self.args.counted else (32, 16)
                due = due and self.now - max(c.truly, c.ended, c.decided) > age * DAY and self.now - self.switched[d.name] > here * DAY
                if due and not c.cleared:
                    self.fault(f"{d.name} has not cleared {ident}, {(self.now - max(c.ended, c.decided)) / DAY:.0f} days old")
                # A folder put back from an older copy may have the change waiting again: then its crew stays, log and all.
                record = f"{c.device.data}/ai/crews/{c.conversation}/wrote.json" if c.device else ""
                again = c.cleared and os.path.exists(record) and any(w["state"] == "pending" for w in json.load(open(record)))
                if again:
                    self.stay_again += c.device is d
                    continue
                if c.cleared and c.history in held:
                    self.fault(f"{d.name} has the history of {ident} again")
                if not c.cleared and c.history not in held:
                    self.fault(f"{d.name} has not the history of {ident}, which nobody cleared")
                if c.device is d:
                    at = f"{d.data}/ai/crews/{c.conversation}"
                    if not os.path.exists(f"{at}/outside.json"):
                        self.fault(f"{d.name} forgot what {c.conversation} read from outside")
                    there = {p for p in c.own if os.path.exists(f"{d.data}/{p}")}
                    if there != (set() if c.cleared else c.own):
                        self.fault(f"{d.name} has {len(there)} of {len(c.own)} files of {ident}, {'cleared' if c.cleared else 'not cleared'}")
                if d.read(f"ai/sessions/{c.conversation}.json") is None:
                    self.fault(f"{d.name} has not the conversation {c.conversation}")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("folder")
    for name in ("--home", "--classpath", "--cut"):
        p.add_argument(name, required=True)
    p.add_argument("--program", action="append", default=[])
    p.add_argument("--mix", action="append", required=True)
    p.add_argument("--seeds", default="1-5")
    p.add_argument("--days", type=int, default=110)
    p.add_argument("--cuts", action="store_true")
    p.add_argument("--counted", action="store_true", help="the programs clear by the days they counted themselves (B1787)")
    p.add_argument("--plant", choices=["deletes", "history", "idle", "line"])
    args = p.parse_args()
    args.folder, args.conflicted, args.mended, args.carried, args.rust = os.path.realpath(args.folder), False, "", False, ""
    args.programs = {name: programs.split(",") for name, programs in (one.split("=", 1) for one in args.program)}
    first, _, last = args.seeds.partition("-")
    wrong = 0
    for mix in args.mix:
        for seed in range(int(first), int(last or first) + 1):
            play = Days(args, seed, mix.split(","))
            try:
                play.live()
            except f.Fault as why:
                play.fault(str(why))
            finally:
                for d in play.devices:
                    if d.proc and d.proc.poll() is None:
                        d.proc.kill()
            again = getattr(play, "stay_again", 0)
            left = sum(not c.cleared for c in play.crews)
            print(f"{mix} {seed}: {len(play.crews)} crews, {play.went} cleared, {left} stay, {again} wait again, {getattr(play, 'twice', 0)} lines twice, {play.looks} looks, {len(play.wrong)} wrong"
                  + (f", {len(play.early)} by a wrong clock, {sorted(play.early)} days after their end, {dict(play.whose)}" if play.early else "") + f" ({'; '.join(play.story) or 'nothing odd'})", flush=True)
            for what in play.wrong[:8]:
                print("   ", what[:300], flush=True)
            wrong += len(play.wrong)
            if not play.wrong:
                shutil.rmtree(play.base)
    sys.exit(1 if wrong else 0)


if __name__ == "__main__":
    main()
