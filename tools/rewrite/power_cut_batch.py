#!/usr/bin/env python3
"""A power cut while many files are flushed together (B1239): a first sync received, a later one, and a restore, in either app, cut off
after each of the system's calls, and the app started again on what each cut could leave (docs/rust/R8.md).

    power_cut_batch.py <folder> --home <a folder Kotlin wrote> --classpath <file> --rust <test program>
                       [--apps rust,kotlin] [--scenes first,again,restore,back] [--most 400] [--mixed 4] [--seed 1] [--work 4] [--steps A-B]

Two made-up devices sync in one folder: a, which has much, and b, which is cut. What b did is taken down by strace, the disks are made by
power_cut.py, and of them --most are taken by chance. On each, b starts as the app does, and it is asked:

  LOST      a deck, a file, a guide or a setting is neither what it was nor what it was to be, or the place was harmed
  STOPPED   b does not start, or does not sync
  OTHERWISE once b has synced again (and restored again, where it was restoring), it holds other than it does with no cut
  TAKEN     a, which was never cut, has lost something by it once it syncs
  AGAIN     b meets a conflict, or keeps a copy, that it does not with no cut
  LEFT      a half-written file still lies in b's own folder after its sync, which is said and is no fault

In the scene back the later sync is cut too, and before the next one the person puts a backup back, made while they still had what a has
since deleted: a deck, a web, which keeps the time it had, a skill and a file of Ai's. An effect they copy back by hand, with its old time. It
is asked then:

  GONE      what was deleted here before the cut and put back by the person is not on both devices: it was deleted a second time
  APART     the two devices do not hold the same

They are counted apart by what a disk must do to leave them. One that keeps the order names were given in (ext4, NTFS and APFS, whose
journals do) leaves kill, emptied, zeros, file and torn. One that does not (f2fs on a phone, btrfs, a memory card) leaves the rest too.

Each scene's folder holds states.tsv, went.tsv (a line a disk, and what became of it) and uncut.json (the same with no cut). Linux, as
root: each worker has its own folder mounted at the one place the devices were told of. Everything in it is made up."""
import argparse
import collections
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys

T0 = 1_830_000_000_000  # A time no real file has: fortnight.py's.
MINUTE, DAY = 60_000, 86_400_000
DECK, CARD = "example-lanterns", 900_000_001
HERE = os.path.dirname(os.path.abspath(__file__))
ORDERED = ("kill", "emptied", "zeros", "file", "torn")
CALLS = ("openat,open,creat,close,read,write,pwrite64,ftruncate,fallocate,lseek,fsync,fdatasync,copy_file_range,sendfile,rename,renameat,"
         "renameat2,unlink,unlinkat,rmdir,mkdir,mkdirat,writev,pwritev,pwritev2,link,linkat,symlink,symlinkat,truncate")


class Fault(Exception):
    pass


class Device:
    """One device, a program of its app, told what to do a line at a time (FortnightDevice and fortnight.rs)."""

    def __init__(self, args, base, name, app):
        self.args, self.base, self.name, self.app = args, base, name, app
        self.home = f"{base}/disk/{name}" if name == "b" else f"{base}/{name}"
        self.data = f"{self.home}/xdg/neue-master-tool"
        self.proc = None

    def start(self, now, trace=None):
        env = dict(os.environ, NEUE_FORTNIGHT=self.data, TMPDIR=self.base, HOME=self.home)
        env.pop("XDG_DATA_HOME", None)
        if self.app == "kotlin":
            env["XDG_DATA_HOME"] = f"{self.home}/xdg"
            with open(self.args.classpath) as said:
                path = said.read().strip()
            what = ["java", f"-Duser.home={self.home}", f"-Djava.io.tmpdir={self.base}/tmp", "-Djava.awt.headless=true", "-Xshare:auto",
                    "-XX:TieredStopAtLevel=1", "-XX:-UsePerfData", "-cp", path, "org.junit.runner.JUnitCore",
                    "com.kaiharimoto.neue.stores.FortnightDevice"]
        else:
            what = [self.args.rust, "--exact", "sync::tests::fortnight::a_device_does_as_it_is_told", "--nocapture"]
        if trace:
            what = ["strace", "-f", "-y", "-xx", "--seccomp-bpf", "-s", "99999999", "-o", trace, "-e", "signal=none", "-e", f"trace={CALLS}"] + what
        self.err = open(f"{self.base}/{self.name}.err", "w")
        self.proc = subprocess.Popen(what, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.err, text=True, cwd=self.base)
        self.answer("start")
        self.do(now, "open", place=f"{self.base}/disk/place", name=self.name)
        return self

    def answer(self, what):
        while line := self.proc.stdout.readline():
            if "@@" in line:
                said = json.loads(line[line.index("@@") + 2:])
                if "fault" in said:
                    raise Fault(f"{what}: {said['fault'][:300]}")
                return said
        self.proc.wait()
        with open(f"{self.base}/{self.name}.err") as err:
            raise Fault(f"ended at {what}: {err.read()[-400:]}")

    def do(self, now, what, **more):
        self.proc.stdin.write(json.dumps({"do": what, "now": now, **more}) + "\n")
        self.proc.stdin.flush()
        said = self.answer(what)
        if what == "holds":
            # A document with its words in another order says the same.
            return {path: held if held.startswith("#") else json.dumps(json.loads(held), sort_keys=True) for path, held in said.items()}
        return said

    def sync(self, now):
        said = self.do(now, "sync")
        if said["problem"]:
            raise Fault(f"sync: {said['problem']}")
        return said["counts"]

    def close(self, now):
        self.do(now, "close")
        if self.proc.wait():
            raise Fault("did not end well")
        self.stamped(now)

    def end(self):
        if self.proc and self.proc.poll() is None:
            self.proc.kill()
            self.proc.wait()

    def stamped(self, now):
        """What the app wrote just now has the time of its clock."""
        for here, _, files in os.walk(self.data):
            for name in files:
                if os.stat(f"{here}/{name}").st_mtime_ns < (T0 - 2 * DAY) * 1_000_000:
                    os.utime(f"{here}/{name}", ns=(now * 1_000_000,) * 2)

    def write(self, path, held, now):
        at = f"{self.data}/{path}"
        os.makedirs(os.path.dirname(at), exist_ok=True)
        with open(at, "w") as file:
            file.write(held)
        os.utime(at, ns=(now * 1_000_000,) * 2)


def deck(device, now, n, word):
    device.do(now, "deck", id=f"cut-{n}", name=f"Deck {n} {word}", cards=[CARD + n % 20, CARD + len(word) % 20] * 20)


def files(n, word):
    """A few files of each kind that travels, of lengths from a line to some pages."""
    long = f"- [2027-12-29] Made up {word} {n}.\n" * (1 + n * 37 % 400)
    return {f"ai/decks/cut-{n}.md": long, f"ai/skills/cut-{n}/SKILL.md": f"---\nname: cut-{n}\ndescription: Made up {word}\n---\n{long}",
            f"effects/{CARD + 100 + n}.js": f"// made up {word}\n{long.replace('- ', '// ')}",
            f"deckversions/cut-{n}/made.json": json.dumps({"deckId": f"cut-{n}", "print": "made", "name": f"Made up {word}", "at": T0 - DAY, "main": [CARD + n % 20] * 40, "extra": [], "side": []}),
            f"ai/sessions/cut-{n}.json": json.dumps({"id": f"cut-{n}", "title": f"Made up {word}", "createdAt": T0 - DAY, "updatedAt": T0 - DAY,
                                                     "turns": [{"role": "USER", "parts": [{"type": "text", "text": long}]}]})}


def backed_up(device, now):
    """The name of a backup made now."""
    before = set(os.listdir(f"{device.data}/backups"))
    device.do(now, "backup")
    return next(one for one in os.listdir(f"{device.data}/backups") if one not in before and one.endswith(".nmtbackup"))


def scene(args, name, app, base, out):
    """Both devices brought to the moment before, and b's step taken down."""
    a, b = Device(args, base, "a", "rust"), Device(args, base, "b", app)
    os.makedirs(f"{base}/disk/place")
    os.makedirs(f"{base}/tmp")
    for device in (a, b):
        if device is a:
            shutil.copytree(args.home, a.data)
            for gone in ("backups/unread", "sync", "ai/remote"):
                shutil.rmtree(f"{a.data}/{gone}", ignore_errors=True)
            # As fortnight.py: a tap of no kind there is reads as none.
            with open(f"{a.data}/ai/feedback.jsonl", "w") as taps:
                taps.write(json.dumps({"id": "tap-0", "at": T0 - DAY, "target": "crew:made-up/t1/1", "kind": "good", "via": "chat"}) + "\n")
        os.makedirs(f"{device.data}/backups", exist_ok=True)
        os.makedirs(f"{device.data}/sync")
        with open(f"{device.data}/sync/state.json", "w") as state:
            json.dump({"device": f"d{device.name * 12}", "items": {}, "lastSync": 0}, state)
        if app == "kotlin" and device is b:
            with open(f"{b.data}/backups/last-version.txt", "w") as said:
                said.write("1.3.5")
        for here, _, names in os.walk(device.data):
            for one in names:
                os.utime(f"{here}/{one}", ns=((T0 - DAY) * 1_000_000,) * 2)
    now = T0

    def changes(device, some, word):
        for n in some:
            deck(device, now, n, word)
            for path, held in files(n, word).items():
                device.write(path, held, now)

    a.start(now)
    changes(a, range(24), "one")
    if name == "back":
        web = json.loads(next(held for path, held in a.do(now, "holds").items() if path.startswith("webs/")))
        a.do(now, "web", text=json.dumps({**web, "id": "cut-web", "name": "Made up one"}))
    a.sync(now)
    now += MINUTE
    b.start(now)
    deck(b, now, 900, "of b")
    b.write("ai/decks/cut-900.md", "- [2027-12-29] Made up of b.\n", now)
    more = {}
    if name != "first":
        b.sync(now)
        now += MINUTE
        if name == "back":
            more["name"] = backed_up(b, now)
            now += MINUTE
        if name in ("again", "back"):
            changes(a, range(8, 34), "two")
            a.do(now, "dropdeck", id="cut-1")
            if name == "back":
                a.do(now, "dropweb", id="cut-web")
            for path in files(1, ""):
                os.remove(f"{a.data}/{path}")
            for of, way in (("book", ("chapters", "summary")), ("notes", ("marks", "note")), ("suggestions", ("items", "text"))):
                path = f"ai/guides/{DECK}.{of}.json"
                with open(f"{a.data}/{path}") as file:
                    doc = json.load(file)
                doc[way[0]][0][way[1]] = "Made up two"
                a.write(path, json.dumps(doc), now)
            settings = json.loads(a.do(now, "holds")["prefs/neue.json"])
            a.do(now, "settings", text=json.dumps({**settings, "deckZoom": 0.75}))
            a.sync(now)
        else:
            more["name"] = backed_up(b, now)
            now += MINUTE
            changes(b, range(4, 20), "two")
            changes(b, range(40, 44), "new")
            b.do(now, "dropdeck", id="cut-2")
            for path in files(2, ""):
                os.remove(f"{b.data}/{path}")
            settings = json.loads(b.do(now, "holds")["prefs/neue.json"])
            b.do(now, "settings", text=json.dumps({**settings, "deckZoom": 0.75}))
            b.sync(now)
            now += MINUTE
            changes(a, range(50, 54), "of a")
            a.sync(now)
    now += MINUTE
    a.close(now)
    b.close(now)
    # What was, and then the step.
    b.start(now)
    was = b.do(now, "holds")
    unread = b.do(now, "reads")
    b.close(now)
    shutil.copytree(f"{base}/disk", f"{out}/was", symlinks=True)
    shutil.copytree(a.home, f"{out}/a", symlinks=True)
    if name == "back":
        path = f"effects/{CARD + 101}.js"
        with open(f"{b.data}/{path}") as file:
            by_hand = [path, file.read(), os.stat(f"{b.data}/{path}").st_mtime_ns]
    trace = f"{out}/trace"
    b.start(now, trace)
    step = "restore" if name == "restore" else "sync"
    said = b.do(now, step, **(more if step == "restore" else {}))
    if said.get("problem"):
        raise Fault(f"the step itself: {said['problem']}")
    b.close(now)
    # The files as the trace left them, with the times of the clock.
    shutil.copytree(f"{base}/disk", f"{out}/is", symlinks=True)
    a.start(now)
    a_was = a.do(now, "holds")
    a.close(now)
    # What comes of it with no cut.
    b.start(now)
    plan = {"scene": name, "app": app, "now": now, "more": more, "was": was, "is": b.do(now, "holds"), "unread": unread, "said": said, "a_was": a_was}
    b.close(now)
    if name == "back":
        plan["by_hand"] = by_hand
    plan.update(after(a, b, plan))
    if name == "back":
        # With no cut at all it stays, or there is nothing to compare with.
        gone = sorted(plan["was"].keys() - plan["is"].keys())
        if not {"decks/cut-1.json", "webs/cut-web.json", "ai/decks/cut-1.md", "ai/skills/cut-1/SKILL.md", by_hand[0]} <= set(gone):
            raise Fault(f"the step deleted only {gone}")
        wrong = [path for path in gone if not plan["was"][path] == plan["b"].get(path) == plan["a"].get(path)]
        print(f"{app}, back, with no cut: {'GONE ' + ', '.join(wrong) + ' again' if wrong else 'all that was put back stays'}")
    with open(f"{out}/uncut.json", "w") as file:
        json.dump(plan, file)
    return plan


def after(a, b, plan):
    """b syncs again (where it was restoring it restores again before the last), and then a."""
    now, out = plan["now"] + MINUTE, {}
    if plan["scene"] == "back":
        # The person puts the backup back, and closes the app: what it wrote has the time of this.
        b.start(now)
        b.do(now, "restore", **plan["more"])
        b.close(now)
        path, held, at = plan["by_hand"]
        b.write(path, held, now)
        os.utime(f"{b.data}/{path}", ns=(at, at))
        now += MINUTE
        for _ in range(2):
            for device, which in ((b, "b"), (a, "a")):
                device.start(now)
                counts = device.sync(now)
                if which == "b":
                    out.setdefault("counts", counts)
                out[which] = device.do(now, "holds")
                device.close(now)
            now += MINUTE
        return out
    b.start(now)
    out["counts"] = b.sync(now)
    out["b"] = b.do(now, "holds")
    b.close(now)
    a.start(now)
    a.sync(now)
    out["a"] = a.do(now, "holds")
    if plan["scene"] != "restore":
        a.close(now)
        return out
    b.start(now)
    b.do(now, "restore", **plan["more"])
    b.sync(now)
    out["b_again"] = b.do(now, "holds")
    b.close(now)
    a.sync(now)
    out["a_again"] = a.do(now, "holds")
    a.close(now)
    return out


def differs(one, other):
    return sorted(path for path in one.keys() | other.keys() if one.get(path) != other.get(path))


def some(paths):
    return ", ".join(paths[:3]) + (f" and {len(paths) - 3} more" if len(paths) > 3 else "")


def short(what):
    """What became of a disk, without what differs from one to the next."""
    word, _, rest = what.partition(" ")
    if not word.isupper():
        return what
    kinds = sorted({"/".join(one.split("/")[:2]).split(".")[0] if "/" in one else one for one in re.findall(r"[\w.\- ]+/[^ ,:]+", rest)})
    return f"{word} {', '.join(kind.strip() for kind in kinds)}" if kinds else what


def looked(args, base, out, plan, n, times):
    """What becomes of the disk n."""
    for old in os.listdir(base):
        shutil.rmtree(f"{base}/{old}") if os.path.isdir(f"{base}/{old}") else os.remove(f"{base}/{old}")
    os.makedirs(f"{base}/tmp")
    shutil.copytree(f"{out}/a", f"{base}/a", symlinks=True)
    os.makedirs(f"{base}/disk/place")
    a, b = Device(args, base, "a", "rust"), Device(args, base, "b", plan["app"])
    os.makedirs(b.data)
    held = {}
    with open(f"{out}/states/{n}") as state:
        for line in state:
            sum_, path = line.rstrip("\n").split("\t")
            held[path] = sum_
            at = f"{base}/disk/{path}"
            os.makedirs(os.path.dirname(at), exist_ok=True)
            shutil.copyfile(f"{out}/blobs/{sum_}", at)
            was = times.get(path)
            os.utime(at, ns=(was[1] if was and was[0] == sum_ else plan["now"] * 1_000_000,) * 2)
    for path, (sum_, _) in times.items():
        if path.startswith("place/") and path.endswith(f"/d{'a' * 12}.json") and held.get(path) != sum_:
            return f"LOST the list of a, {path}"
        if path.startswith("place/") and "/blobs/" in path and path not in held:
            return f"LOST {path}, which was there"
    for path, sum_ in held.items():
        name = path.split("/")[-1]
        if path.startswith("place/") and "/blobs/" in path and not name.startswith(".") and name != sum_:
            return f"LOST {path} holds something else"
    # The files themselves: b's own as they were or as they were to be, whatever its app makes of them.
    try:
        b.start(plan["now"])
        holds = b.do(plan["now"], "holds")
        unread = b.do(plan["now"], "reads")
        b.close(plan["now"])
    except Fault as why:
        return f"STOPPED at the start, {why}"
    finally:
        b.end()
    neither = [p for p in plan["was"].keys() | plan["is"].keys() | holds.keys() if holds.get(p) not in (plan["was"].get(p), plan["is"].get(p))]
    if neither:
        return f"LOST {some(sorted(neither))}: neither as it was nor as it was to be"
    if differs(unread, plan["unread"]):
        return f"LOST {some(differs(unread, plan['unread']))}: does not read"
    how = "as it was" if holds == plan["was"] else "as it was to be" if holds == plan["is"] else "some of each"
    try:
        now = after(a, b, plan)
    except Fault as why:
        return f"STOPPED after {how}, {why}"
    finally:
        a.end()
        b.end()
    gone = [path for path in plan["a_was"] if path not in now["a"] and path in plan["a"]]
    if gone:
        return f"TAKEN {some(sorted(gone))} from a"
    if plan["scene"] == "back":
        gone = [path for path in plan["was"].keys() - plan["is"].keys() if path not in holds]
        again = [path for path in gone if now["b"].get(path) != plan["was"][path] or now["a"].get(path) != plan["was"][path]]
        if again:
            return f"GONE {some(sorted(again))} again, though the person had put it back"
        apart = set(differs(now["b"], now["a"])) - set(differs(plan["b"], plan["a"]))
        if apart:
            return f"APART {some(sorted(apart))}"
        how = "deleted and put back" if gone else "not deleted yet"
        return f"{how}, and well"
    last = ("b_again", "a_again") if plan["scene"] == "restore" else ("b", "a")
    for which in last:
        other = differs(now[which], plan[which])
        if other:
            return f"OTHERWISE {which}: {some(other)}"
    left = [f"{here}/{name}" for here, _, names in os.walk(b.data) for name in names if name.endswith(".tmp") or ".writing-" in name]
    if left:
        return f"LEFT {some([one[len(b.data) + 1:] for one in left])}"
    # The step's own conflicts may be met again; none that it did not have.
    allowed = plan["said"].get("counts") or plan["counts"]
    told = "" if now["counts"][3] <= allowed[3] and now["counts"][4] <= allowed[4] else f", with {now['counts'][3]} conflicts and {now['counts'][4]} copies"
    return f"AGAIN {how}{told}" if told else f"{how}, and well"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder")
    for name in ("home", "classpath", "rust"):
        parser.add_argument(f"--{name}", required=name != "classpath")  # That one is Kotlin's.
    parser.add_argument("--apps", default="rust,kotlin")
    parser.add_argument("--scenes", default="first,again,restore,back")
    for name, usual in (("most", 400), ("mixed", 4), ("seed", 1), ("work", os.cpu_count())):
        parser.add_argument(f"--{name}", type=int, default=usual)
    parser.add_argument("--steps", help="only the cuts after these of the calls, 540-560")
    parser.add_argument("--worker", type=int)
    parser.add_argument("--out")
    args = parser.parse_args()
    args.folder = os.path.realpath(args.folder)
    base = f"{args.folder}/fortnight/run"
    if args.worker is not None:
        return worker(args, base)
    os.makedirs(base)
    wrong = False
    for app in args.apps.split(","):
        for name in args.scenes.split(","):
            out = f"{args.folder}/{app}-{name}"
            os.makedirs(out)
            for old in os.listdir(base):
                shutil.rmtree(f"{base}/{old}") if os.path.isdir(f"{base}/{old}") else os.remove(f"{base}/{old}")
            scene(args, name, app, base, out)
            print(f"{app}, {name}: ", end="", flush=True)
            subprocess.run([sys.executable, f"{HERE}/power_cut.py", f"{out}/trace", f"{out}/was", f"{base}/disk", out, "--few", "2", "--after", "2",
                            "--mixed", str(args.mixed), "--most", str(args.most), "--seed", str(args.seed)] + (["--steps", args.steps] if args.steps else []), check=True)
            os.remove(f"{out}/trace")
            again = [sys.executable, os.path.abspath(__file__)] + sys.argv[1:] + ["--out", out, "--worker"]
            every = [subprocess.Popen(["unshare", "-m", "--propagation", "private"] + again + [str(n)]) for n in range(args.work)]
            if any([one.wait() for one in every]):
                sys.exit("power_cut_batch: a worker did not end well")
            went = {}
            for n in range(args.work):
                with open(f"{out}/went-{n}.tsv") as said:
                    went.update((int(line.split("\t")[0]), line) for line in said)
                os.remove(f"{out}/went-{n}.tsv")
            with open(f"{out}/states.tsv") as said:
                assert len(went) == len(said.readlines()), "not every disk was started"
            with open(f"{out}/went.tsv", "w") as said:
                said.writelines(went[n] for n in sorted(went))
            rows = [line.rstrip("\n").split("\t") for line in went.values()]
            tally = collections.Counter((row[2].split("-")[0] not in ORDERED, short(row[4])) for row in rows)
            for apart, words in ((False, "names in their order"), (True, "names in any order")):
                print(f"  {words}: {sum(count for (which, _), count in tally.items() if which == apart)} disks")
                for (which, what), count in tally.most_common():
                    if which == apart:
                        print(f"{count:7} {what}")
            wrong = wrong or any(what.split(" ")[0].isupper() and not what.startswith("LEFT") for _, what in tally)
    sys.exit(wrong)


def worker(args, base):
    out = args.out
    own = f"{args.folder}/work-{args.worker}"
    os.makedirs(own, exist_ok=True)
    subprocess.run(["mount", "--bind", own, base], check=True)
    with open(f"{out}/uncut.json") as file:
        plan = json.load(file)
    times = {}
    for here, _, names in os.walk(f"{out}/was"):
        for name in names:
            at = f"{here}/{name}"
            with open(at, "rb") as file:
                times[os.path.relpath(at, f"{out}/was")] = (hashlib.sha256(file.read()).hexdigest(), os.stat(at).st_mtime_ns)
    with open(f"{out}/states.tsv") as said:
        rows = [line.rstrip("\n") for line in said]
    with open(f"{out}/went-{args.worker}.tsv", "w") as went:
        for row in rows[args.worker::args.work]:
            what = looked(args, base, out, plan, row.split("\t")[0], times)
            went.write(f"{row}\t{' '.join(what.split())}\n")
            went.flush()


if __name__ == "__main__":
    main()
