#!/usr/bin/env python3
"""The disks a power cut can leave, made by hand from what a program really asked of the system (tools/rewrite/power-cut.sh).

    power_cut.py <trace> <folder as it was> <folder's path in the trace> <out> [--few [N]] [--after N] [--mixed N] [--most N] [--seed N] [--steps A-B]
    power_cut.py --left <out>        the folders in <out>/left as disks of their own, for a disk that filled

The trace is strace's (-f -y -xx -s 99999999), of a program at work in the folder. Every call that made, wrote, named, removed or
waited for something is gone through in order, and after each the disk is written down as each of these would leave it:

  kill       everything asked so far is there, as when only the program ends
  emptied    every name is there, and what no one waited for is not in the files: a new name and none of its bytes
  zeros      the same, with the length kept and nothing in it
  least      only what was waited for: a file by its own sync, a name by its folder's
  names      the names nobody waited for are lost, the bytes are not
  lost-n     one name of those not waited for is lost, all else is there
  alone-n    one name of those not waited for is there, all else is lost
  file-n     what one file was given since its last sync is lost, all else is there
  torn-n     half of what one file was given since then is there

  mixed-n    by chance, with --mixed: each name nobody waited for is lost or there, and of each file what it was given is there,
             lost, or cut off anywhere, as a disk that writes in an order of its own would have it

But for mixed-n it never loses two names together with others kept: lost-n takes one away, alone-n leaves one, names and least take
them all. --few takes the first and the last N (3) of the names
for lost and alone, and the last N of the files for file and torn. --after begins the cuts once the program has said N lines
with @@ in them (fortnight.py). Of more disks than --most, that many are taken by chance. With --steps only the
cuts after those of the calls it counts are made.

Into <out>: blobs/<sum>, states/<n> (a line each: sum, path), states.tsv (state, step, kind, the call) and rules.txt: every name given
to a file whose bytes had not been waited for, and every name whose folder never was."""
import hashlib
import os
import random
import re
import sys

CALL = re.compile(rb"^(?:\[pid\s+)?(\d+)?\]?\s*(\w+)\((.*)\)\s+= (-?\d+|\?)(.*)$", re.S)


class File:
    def __init__(self, held=b"", kept=None):
        self.kept = held if kept is None else kept  # On the disk.
        self.now = held
        self.ops = []  # Since the last sync: ("w", at, bytes) or ("t", length).

    def do(self, op):
        self.now = apply(self.now, op)
        self.ops.append(op)

    def sync(self):
        self.kept, self.ops = self.now, []


class Folder:
    pass


def apply(held, op):
    if op[0] == "t":
        return held[: op[1]].ljust(op[1], b"\0")
    _, at, more = op
    return held[:at].ljust(at, b"\0") + more + held[at + len(more):]


def args(text):
    out, depth, quoted, last = [], 0, False, 0
    for i, c in enumerate(text):
        if c == 34:
            quoted = not quoted
        elif not quoted and c in b"([{":
            depth += 1
        elif not quoted and c in b")]}":
            depth -= 1
        elif not quoted and depth == 0 and c == 44:
            out.append(text[last:i].strip())
            last = i + 1
    out.append(text[last:].strip())
    return out


def words(quoted):
    inside = quoted[quoted.index(b'"') + 1: quoted.rindex(b'"')]
    if quoted.rstrip().endswith(b"..."):
        sys.exit("power_cut: the trace cut a write short")
    return bytes.fromhex(inside.replace(b"\\x", b"").decode())


class Disk:
    def __init__(self, start, root, few):
        self.root, self.few = root, few
        self.top = Folder()
        self.names = {self.top: {}}  # Now.
        self.kept = {self.top: {}}  # On the disk.
        self.waiting = []  # (the folders to be synced, [(folder, name, what)], the call): names nobody waited for.
        self.fds, self.off, self.states, self.rules = {}, {}, [], []
        self.seen, self.most, self.mixed, self.chance = set(), None, 0, random.Random(1)
        for here, folders, files in os.walk(start):
            at = self.at(os.path.relpath(here, start))[2]
            for name in folders:
                self.names[at][name] = self.kept[at][name] = made = Folder()
                self.names[made], self.kept[made] = {}, {}
            for name in files:
                with open(os.path.join(here, name), "rb") as file:
                    self.names[at][name] = self.kept[at][name] = File(file.read())

    def at(self, path):
        """The folder, the name in it and what is there, of a path inside; none for one outside."""
        path = os.path.normpath(path)
        if path.startswith("/"):
            if path != self.root and not path.startswith(self.root + "/"):
                return None
            path = path[len(self.root) + 1:]
        if path in ("", "."):
            return None, "", self.top
        folder, parts = self.top, path.split("/")
        for part in parts[:-1]:
            folder = self.names[folder].get(part)
            if not isinstance(folder, Folder):
                return None
        return folder, parts[-1], self.names[folder].get(parts[-1])

    def name(self, changes, call):
        for folder, name, what in changes:
            if what is None:
                self.names[folder].pop(name, None)
            else:
                self.names[folder][name] = what
                if isinstance(what, Folder):
                    self.names.setdefault(what, {})
                    self.kept.setdefault(what, {})
        self.waiting.append(({folder for folder, _, _ in changes}, changes, call))

    def sync(self, what):
        if isinstance(what, File):
            what.sync()
            return
        still = []
        for folders, changes, call in self.waiting:
            # One call's names come together: a file that moved is never in both places nor in none.
            if what in folders:
                put(self.kept, changes)
            else:
                still.append((folders, changes, call))
        self.waiting = still

    def do(self, call, a, said, rest):
        """Whether the call changed or settled something inside."""
        fd = lambda text: int(re.match(rb"\d+", text).group())
        if call in ("openat", "open", "creat"):
            path = words(a[1 if call == "openat" else 0]).decode()
            there = self.at(path) if path.startswith("/") else None
            if there is None:
                self.fds.pop(said, None)
                return False
            folder, name, what = there
            flags = a[2 if call == "openat" else 1]
            new = what is None
            if new:
                what = File()
                self.name([(folder, name, what)], f"made {path}")
            cut = b"O_TRUNC" in flags and isinstance(what, File) and what.now != b""
            if cut:
                what.do(("t", 0))
            self.fds[said], self.off[said] = (what, b"O_APPEND" in flags), 0
            return new or cut
        if call == "close":
            self.fds.pop(fd(a[0]), None)
            return False
        if call in ("write", "pwrite64", "ftruncate", "fallocate", "lseek", "read", "fsync", "fdatasync"):
            n = fd(a[0])
            if n not in self.fds:
                return False
            what, adds = self.fds[n]
            if call == "read":
                self.off[n] += said
            elif call == "lseek":
                self.off[n] = said
            elif call == "ftruncate":
                what.do(("t", int(a[1])))
                return True
            elif call == "fallocate":
                sys.exit("power_cut: a fallocate is not known here")
            elif call in ("fsync", "fdatasync"):
                self.sync(what)
                return True
            elif said > 0:
                at = int(a[3]) if call == "pwrite64" else len(what.now) if adds else self.off[n]
                what.do(("w", at, words(a[1])[:said]))
                if call == "write":
                    self.off[n] = at + said
                return True
            return False
        if call in ("copy_file_range", "sendfile"):
            source, to = (fd(a[0]), fd(a[2])) if call == "copy_file_range" else (fd(a[1]), fd(a[0]))
            if to not in self.fds or said == 0:
                return False
            held = self.fds[source][0].now
            self.fds[to][0].do(("w", self.off[to], held[self.off[source]: self.off[source] + said]))
            self.off[source] += said
            self.off[to] += said
            return True
        if call in ("rename", "renameat", "renameat2"):
            one, other = (a[0], a[1]) if call == "rename" else (a[1], a[3])
            one, other = words(one).decode(), words(other).decode()
            old, new = self.at(one), self.at(other)
            if old is None or new is None:
                return False
            self.asked(old[2], one, other)
            self.name([(old[0], old[1], None), (new[0], new[1], old[2])], f"{one} named {other}")
            return True
        if call in ("unlink", "unlinkat", "rmdir", "mkdir", "mkdirat"):
            path = a[1] if call in ("unlinkat", "mkdirat") else a[0]
            path = words(path).decode()
            if not path.startswith("/"):
                # A folder's own name, as remove_dir_all goes down: the fd says which.
                base = re.search(rb"<(.*)>", a[0])
                path = bytes.fromhex(base.group(1).replace(b"\\x", b"").decode()).decode() + "/" + path \
                    if base.group(1).startswith(b"\\x") else base.group(1).decode() + "/" + path
            there = self.at(path)
            if there is None:
                return False
            making = call.startswith("mkdir")
            self.name([(there[0], there[1], Folder() if making else None)], f"{call} {path}")
            return True
        if call in ("writev", "pwritev", "pwritev2") and fd(a[0]) in self.fds or \
                call in ("link", "linkat", "symlink", "symlinkat", "truncate") and any(
                    b'"' in one and self.at(words(one).decode()) for one in a if b'"' in one):
            sys.exit(f"power_cut: a {call} is not known here")
        return False

    def asked(self, what, one, other):
        """Whether all that is given its name is on the disk."""
        short = lambda path: re.sub(r"\.writing-\d+-\d+", ".writing-n", path[len(self.root) + 1:])
        files = [(what, "")] if isinstance(what, File) else self.below(self.names, what)
        late = [name for file, name in files if file.now != file.kept]
        if late:
            self.rules.append(f"bytes\t{short(one)} -> {short(other)}\t{len(late)} of {len(files)} not waited for")
        if isinstance(what, Folder):
            inside = self.inside(what)
            names = sum(1 for _, changes, _ in self.waiting if any(folder in inside for folder, _, _ in changes))
            if names:
                self.rules.append(f"inside\t{short(one)} -> {short(other)}\t{names} names in it not waited for")

    def inside(self, folder):
        out = {folder}
        for what in self.names[folder].values():
            if isinstance(what, Folder):
                out |= self.inside(what)
        return out

    def below(self, names, folder, path=""):
        out = []
        for name, what in names[folder].items():
            if isinstance(what, Folder):
                out += self.below(names, what, f"{path}{name}/")
            else:
                out.append((what, path + name))
        return out

    def keep(self, step, kind, call, names, held):
        files = sorted((path, held(what)) for what, path in self.below(names, self.top))
        files = tuple(
            (re.sub(r"\.writing-\d+-\d+", ".writing-1-1", path), bytes_)
            for path, bytes_ in files if path.split("/")[-1] != "neue.lock")
        which = hash(files)
        if which in self.seen:
            return
        self.seen.add(which)
        if self.most is not None and len(self.states) >= self.most:
            # Each of all there were is as likely to be among those kept.
            place = self.chance.randrange(len(self.seen))
            if place >= self.most:
                return
            self.states[place] = (step, kind, call, files)
            return
        self.states.append((step, kind, call, files))

    def cut(self, step, call):
        whole, nothing = (lambda file: file.now), (lambda file: file.kept)
        zeros = lambda file: file.kept if not file.ops else file.kept[: len(file.now)].ljust(len(file.now), b"\0")
        self.keep(step, "kill", call, self.names, whole)
        self.keep(step, "emptied", call, self.names, nothing)
        self.keep(step, "zeros", call, self.names, zeros)
        self.keep(step, "least", call, self.kept, nothing)
        self.keep(step, "names", call, self.kept, whole)
        every = range(len(self.waiting))
        # The first and the last of them: what was given long ago and never waited for is what a later promise is built on.
        for n in every if len(every) <= 2 * self.few else [*every[: self.few], *every[-self.few:]]:
            for kind, some in (("lost", [i for i in every if i != n]), ("alone", [n])):
                names = {folder: dict(held) for folder, held in self.kept.items()}
                for i in some:
                    put(names, self.waiting[i][1])
                self.keep(step, f"{kind}-{n}", call, names, whole)
        dirty = [file for file, _ in self.below(self.names, self.top) if file.ops]
        for n, one in enumerate(dirty[-self.few:]):
            self.keep(step, f"file-{n}", call, self.names, lambda file: file.kept if file is one else file.now)
            half = one.kept
            for op in one.ops[: len(one.ops) // 2]:
                half = apply(half, op)
            self.keep(step, f"torn-{n}", call, self.names, lambda file: half if file is one else file.now)
        for n in range(self.mixed if self.waiting or dirty else 0):
            names = {folder: dict(held) for folder, held in self.kept.items()}
            for _, changes, _ in self.waiting:
                if self.chance.random() < 0.5:
                    put(names, changes)
            held = {file: self.some(file) for file in dirty}
            self.keep(step, f"mixed-{n}", call, names, lambda file: held.get(file, file.now))


    def some(self, file):
        """What a disk with an order of its own may hold of a file: any of its writes, the last of them perhaps not to its end."""
        held = file.kept
        for op in file.ops:
            if self.chance.random() < 0.6:
                if op[0] == "w" and self.chance.random() < 0.3:
                    op = (op[0], op[1], op[2][: self.chance.randrange(len(op[2]) + 1)])
                held = apply(held, op)
        return held


def put(names, changes):
    for folder, name, what in changes:
        if what is None:
            names[folder].pop(name, None)
        else:
            names[folder][name] = what


def written(disk, out):
    os.makedirs(f"{out}/blobs", exist_ok=True)
    os.makedirs(f"{out}/states", exist_ok=True)
    sums = {}
    disk.states.sort(key=lambda state: int(state[0]))
    with open(f"{out}/states.tsv", "w") as said:
        for n, (at, kind, call, files) in enumerate(disk.states, 1):
            said.write(f"{n}\t{at}\t{kind}\t{call}\n")
            with open(f"{out}/states/{n}", "w") as state:
                for path, bytes_ in files:
                    if bytes_ not in sums:
                        sums[bytes_] = hashlib.sha256(bytes_).hexdigest()
                        with open(f"{out}/blobs/{sums[bytes_]}", "wb") as file:
                            file.write(bytes_)
                    state.write(f"{sums[bytes_]}\t{path}\n")


def left(out):
    """The folders <out>/left/<n>, each what a run left on a disk with n pages to spare, as disks to start."""
    every = Disk(f"{out}/was", "/none", 0)
    for n in sorted(os.listdir(f"{out}/left"), key=int):
        one = Disk(f"{out}/left/{n}", "/none", 0)
        one.seen, one.states = every.seen, every.states
        one.keep(n, "full", f"{n} pages to spare", one.names, lambda file: file.now)
    written(every, out)
    print(f"{len(os.listdir(f'{out}/left'))} runs, {len(every.states)} disks")


def main():
    if sys.argv[1] == "--left":
        return left(sys.argv[2])
    trace, start, root, out = sys.argv[1:5]

    def given(name, without, bare):
        after = sys.argv[sys.argv.index(name) + 1:] if name in sys.argv else None
        return without if after is None else int(after[0]) if after and after[0].isdigit() else bare

    disk = Disk(start, os.path.realpath(root), given("--few", 10**9, 3))
    disk.most, disk.mixed, disk.chance = given("--most", None, None), given("--mixed", 0, 3), random.Random(given("--seed", 1, 1))
    after = given("--after", 0, 0)
    first, last = map(int, sys.argv[sys.argv.index("--steps") + 1].split("-")) if "--steps" in sys.argv else (0, 10**9)
    begun, early, step = {}, set(), 0
    with open(trace, "rb") as lines:
        for line in lines:
            line = line.rstrip(b"\n")
            pid = re.match(rb"\d+", line)
            pid = pid.group() if pid else b""
            if line.endswith(b"<unfinished ...>"):
                begun[pid] = line[: -len(b"<unfinished ...>")]
                closing = re.match(rb"\d*\s*close\((\d+)", line)
                if closing:
                    # Its number may be another thread's before this one is told it is closed.
                    disk.fds.pop(int(closing.group(1)), None)
                    begun[pid] = b"0 close(999999"
                continue
            resumed = re.match(rb"^\d*\s*<\.\.\. \w+ resumed>", line)
            if resumed:
                line = begun.pop(pid) + line[resumed.end():]
            found = CALL.match(line)
            if not found or found.group(4) in (b"?",) or int(found.group(4)) < 0:
                continue
            call = found.group(2).decode()
            if call == "mkdir":
                path = words(args(found.group(3))[0]).decode()
                if path in early:
                    early.discard(path)
                    continue
                # Another thread may be in a folder before the one that made it is told that it is there.
                making = [words(args(one[one.index(b"(") + 1:])[0]).decode() for one in begun.values() if b" mkdir(" in one]
                for above in sorted(one for one in making if path.startswith(one + "/")):
                    there = disk.at(above)
                    if there and there[2] is None and above not in early:
                        disk.do("mkdir", [b'"' + b"".join(b"\\x%02x" % c for c in above.encode()) + b'"'], 0, b"")
                        early.add(above)
            if after and call == "write" and args(found.group(3))[0].startswith(b"1<") and b"\\x40\\x40" in found.group(3):
                after -= 1
            if disk.do(call, args(found.group(3)), int(found.group(4)), found.group(5)):
                step += 1
                says = disk.waiting[-1][2] if disk.waiting else call
                if not after and first <= step <= last:
                    disk.cut(step, f"{call}: {says}".replace(root, ""))
    # What this made of the calls is what the system made of them, or nothing here means anything.
    real = Disk(f"{out}/is", root, 0)
    holds = lambda disk: {path: what.now for what, path in disk.below(disk.names, disk.top)}
    one, other = holds(real), holds(disk)
    if one != other:
        amiss = sorted(path for path in one.keys() | other.keys() if one.get(path) != other.get(path))
        sys.exit(f"power_cut: the folder is not what the trace says it is: {', '.join(amiss[:5])}")
    written(disk, out)
    for folders, changes, call in disk.waiting:
        disk.rules.append(f"folder\t{re.sub(r'.writing-[0-9]+-[0-9]+', '.writing-n', call).replace(root, '')}\tnever waited for")
    with open(f"{out}/rules.txt", "w") as said:
        said.write("".join(line + "\n" for line in disk.rules))
    print(f"{step} calls, {len(disk.seen)} disks, {len(disk.states)} of them made, {len(disk.rules)} names not waited for")


if __name__ == "__main__":
    main()
