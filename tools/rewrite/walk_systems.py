"""What `operator-walk.py` does otherwise on each system: where the app stands and keeps its data, how a person closes it, which
processes are its own, and what starts it again by itself.

On Linux everything is in a home of its own and the machine is left as it was. On Windows and a Mac the system starts the app
itself, with nothing of the walk's around it, so the app stands in its real places there: only on a machine made to be thrown
away (`NEUE_THROWAWAY=1`), and only where no such folder is yet.
"""

import ctypes
import io
import os
import platform
import re
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent.parent
TASK = "Neue (Rust preview) keep running"
AGENT = "io.github.kaiharimoto.neue-rs-preview.keeprunning"
ARCH = "arm64" if platform.machine() == "arm64" else "x64"


def run(*words, fails=False):
    try:
        came = subprocess.run(words, capture_output=True, text=True, errors="replace", timeout=600)
    except subprocess.TimeoutExpired as why:
        # An installer with a box that nobody answers never ends.
        raise SystemExit(f"FAILED: {' '.join(map(str, words))[:300]} is not over after ten minutes: {why.stdout} {why.stderr}") from None
    if came.returncode and not fails:
        raise SystemExit(f"FAILED: {words[0]} ended {came.returncode}: {came.stdout[-1000:]}{came.stderr[-1000:]}")
    return came


class Linux:
    # Whether it can put another version of itself in its place, and be started again by the system.
    installed = False
    ends = "deb"

    def stands(self, app, program):
        return [str(program.resolve())], app.home / "share" / "neue-rs-preview"

    def around(self, app):
        return {"XDG_DATA_HOME": str(app.home / "share"), "HOME": str(app.home), "SSL_CERT_FILE": str(app.out.trust)}

    def read(self, path):
        return path.read_bytes()

    def alive(self, pid):
        try:
            return Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0] != "Z"
        except (OSError, IndexError):
            return False

    def let_go(self, program, but=()):
        """No installer here ends who reads a file it is to change."""

    def program(self, pid):
        """What runs under a number, which the system gives to another once it is free; nothing where it is not told."""
        try:
            return os.readlink(f"/proc/{pid}/exe")
        except OSError:
            return ""

    def kills(self, pid):
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            # It ended by itself.
            pass

    def closes(self, pid):
        """The system asks it to stop, as at a logout."""
        os.kill(pid, signal.SIGTERM)

    def own(self, app):
        """The processes that are this app in this home, but for the shell that starts one."""
        found = []
        for of in Path("/proc").glob("[0-9]*"):
            try:
                mine = f"XDG_DATA_HOME={app.home / 'share'}".encode() in (of / "environ").read_bytes().split(b"\0")
                program = (of / "exe").resolve().name
            except OSError:
                continue
            if mine and program in (Path(app.command[0]).name, "java"):
                found.append(int(of.name))
        return [pid for pid in found if self.alive(pid)]

    def turned_away(self, process, _):
        """A second start says that the app is open and leaves."""
        return process.wait(60)

    # What it may hold a moment longer than before: threads, and files or handles.
    slack = (4, 4)

    def holds(self, pid):
        """What a process holds now: its own memory in MB, its threads, and its open files or handles."""
        status = Path(f"/proc/{pid}/status").read_text()
        of = {name: int(re.search(rf"^{name}:\s+(\d+)", status, re.M)[1]) for name in ("RssAnon", "Threads")}
        return of["RssAnon"] / 1024, of["Threads"], len(os.listdir(f"/proc/{pid}/fd"))

    def inside(self, pid):
        """What of that memory is in use and what is let go of but not handed back, in the system's own words, where it has any."""
        return []

    def clears(self, app):
        pass


class Desk(Linux):
    """A system that starts the app by itself: Windows or a Mac."""

    installed = True

    def __init__(self):
        if os.environ.get("NEUE_THROWAWAY") != "1":
            raise SystemExit("operator-walk: it changes this machine here. NEUE_THROWAWAY=1 says that it may")

    def fresh(self, data, *more):
        for there in (data, *more):
            if there.exists():
                raise SystemExit(f"operator-walk: {there} is there already, and may be somebody's")

    def trusted(self, app, words):
        # What the system starts by itself has the way out too, and no other.
        for name in ("HTTPS_PROXY", "HTTP_PROXY"):
            run(*words, name, f"http://127.0.0.1:{app.out.port}")
        return {}

    def turned_away(self, process, app):
        """A second start brings up the window that is open, says so and leaves by itself: no box waits to be read (B1125)."""
        code = process.wait(60)
        said = self.read(app.home / "said.txt")
        return code if b"already open, and its window shown" in said else f"{code}, without a word of the open window: {said[-200:]!r}"


class Windows(Desk):
    ends = "msi"

    def stands(self, app, program):
        data = Path(os.environ["LOCALAPPDATA"]) / "NeueRsPreview"
        # A name with a space and an accent, as a person's folder may have.
        own = app.home / "Neue prévu"
        self.fresh(data, self.at_sign_in())
        own.mkdir(parents=True)
        shutil.copy(program, own / "neue-preview.exe")
        return [str(own / "neue-preview.exe")], data

    def around(self, app):
        run("certutil", "-f", "-addstore", "Root", str(app.out.trust))
        return self.trusted(app, ["setx"])

    def read(self, path):
        # Python's own way of opening one would keep the app from putting a new file in its place.
        import msvcrt

        opens = ctypes.windll.kernel32.CreateFileW
        opens.restype = ctypes.c_void_p
        for _ in range(50):
            handle = opens(str(path), 0x80000000, 7, None, 3, 0x80, None)
            if handle != ctypes.c_void_p(-1).value:
                with io.FileIO(msvcrt.open_osfhandle(handle, os.O_RDONLY), "r") as file:
                    return file.readall()
            if not path.exists():
                raise FileNotFoundError(path)
            time.sleep(0.05)
        raise PermissionError(path)

    def users(self, folder):
        """Who has a file of `folder` open, as Windows' Restart Manager has it: number and name, and whether it is a console program."""

        class Since(ctypes.Structure):
            _fields_ = [("low", ctypes.c_ulong), ("high", ctypes.c_ulong)]

        class Affected(ctypes.Structure):
            _fields_ = [("pid", ctypes.c_ulong), ("since", Since), ("name", ctypes.c_wchar * 256), ("service", ctypes.c_wchar * 64),
                        ("kind", ctypes.c_int), ("status", ctypes.c_ulong), ("session", ctypes.c_ulong), ("restarts", ctypes.c_int)]

        files = [str(one) for one in folder.rglob("*") if one.is_file()] if folder.is_dir() else []
        manager, session, key = ctypes.WinDLL("rstrtmgr"), ctypes.c_ulong(), ctypes.create_unicode_buffer(64)
        if not files:
            return []
        if said := manager.RmStartSession(ctypes.byref(session), 0, key):
            raise OSError(f"Windows does not say who has the app's files open: {said}")
        try:
            manager.RmRegisterResources(session, len(files), (ctypes.c_wchar_p * len(files))(*files), 0, None, 0, None)
            needed, room, why, found = ctypes.c_uint(), ctypes.c_uint(32), ctypes.c_ulong(), (Affected * 32)()
            said = manager.RmGetList(session, ctypes.byref(needed), ctypes.byref(room), found, ctypes.byref(why))
            if said:
                raise OSError(f"Windows does not say who has the app's files open: {said}")
            return [(one.pid, one.name, one.kind == 5) for one in found[: room.value]]
        finally:
            manager.RmEndSession(session)

    def let_go(self, program, but=()):
        """Waits until no console program but those of `but` has a file of `program`'s folder open. GitHub's own agent reads a program it
        sees for the first time, some seconds long, and an installer ends who holds the files it is to change: a console program by a Ctrl C
        to everything in its console. Begun in those seconds it ended the agent, and the whole machine was lost without a word."""
        began = time.monotonic()

        def held():
            try:
                return [f"{name} ({pid})" for pid, name, console in self.users(program.parent)
                        if console and pid not in (os.getpid(), *but) and name.lower() != program.name.lower()]
            except OSError as why:
                return [str(why)]

        while them := held():
            if time.monotonic() - began > 120:
                raise SystemExit(f"FAILED: for two minutes a file of the app's was held: {', '.join(them)}")
            time.sleep(0.2)
        if time.monotonic() - began > 0.5:
            print(f"  an installer waited {time.monotonic() - began:.1f} s until no other program read the app's files", flush=True)

    def process(self, pid, asks):
        kernel = ctypes.windll.kernel32
        kernel.OpenProcess.restype = ctypes.c_void_p
        handle = kernel.OpenProcess(0x1000, False, pid)
        if not handle:
            return None
        try:
            return asks(kernel, ctypes.c_void_p(handle))
        finally:
            kernel.CloseHandle(ctypes.c_void_p(handle))

    def alive(self, pid):
        def ended(kernel, handle):
            code = ctypes.c_ulong()
            return kernel.GetExitCodeProcess(handle, ctypes.byref(code)) and code.value == 259

        return bool(self.process(pid, ended))

    def program(self, pid):
        def named(kernel, handle):
            name, size = ctypes.create_unicode_buffer(32768), ctypes.c_ulong(32768)
            return name.value if kernel.QueryFullProcessImageNameW(handle, 0, name, ctypes.byref(size)) else ""

        return self.process(pid, named) or ""

    def kills(self, pid):
        run("taskkill", "/F", "/PID", str(pid), fails=True)

    def windows(self, pid):
        found = []

        @ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
        def each(window, _):
            of = ctypes.c_ulong()
            user.GetWindowThreadProcessId(ctypes.c_void_p(window), ctypes.byref(of))
            if of.value == pid and user.IsWindowVisible(ctypes.c_void_p(window)):
                found.append(window)
            return True

        user = ctypes.windll.user32
        user.EnumWindows(each, None)
        return found

    def closes(self, pid):
        """Its window's own X."""
        windows = self.windows(pid)
        if not windows:
            raise SystemExit("FAILED: it has no window to close")
        for window in windows:
            ctypes.windll.user32.PostMessageW(ctypes.c_void_p(window), 0x0010, None, None)

    # The person's word: nothing opens it again but the person.
    closed_for_good = True

    def own(self, app):
        pids, got = (ctypes.c_ulong * 8192)(), ctypes.c_ulong()
        ctypes.windll.psapi.EnumProcesses(pids, ctypes.sizeof(pids), ctypes.byref(got))

        def path(kernel, handle):
            name, long = ctypes.create_unicode_buffer(2048), ctypes.c_ulong(2048)
            return kernel.QueryFullProcessImageNameW(handle, 0, name, ctypes.byref(long)) and name.value

        all_of_them = pids[: got.value // ctypes.sizeof(ctypes.c_ulong)]
        return [pid for pid in all_of_them if (self.process(pid, path) or "").lower() == app.command[0].lower() and self.alive(pid)]

    def at_sign_in(self):
        return Path(os.environ["APPDATA"]) / "Microsoft/Windows/Start Menu/Programs/Startup" / f"{TASK}.vbs"

    def entries(self):
        """What starts it again by itself, as the system has it."""
        task = run("schtasks", "/Query", "/TN", TASK, fails=True).returncode == 0
        return [name for name, there in (("the task", task), ("the file at sign-in", self.at_sign_in().exists())) if there]

    ENTRIES = ["the task", "the file at sign-in"]

    def looks(self):
        """What looks every ten minutes, now."""
        run("schtasks", "/Run", "/TN", TASK)

    slack = (8, 60)

    def holds(self, pid):
        asked = f"$p = Get-Process -Id {pid}; \"$($p.PrivateMemorySize64) $($p.Threads.Count) $($p.HandleCount)\""
        own, threads, handles = map(int, run("powershell", "-NoProfile", "-Command", asked).stdout.split())
        return own / 1048576, threads, handles

    def inside(self, pid):
        return []

    def clears(self, app):
        run("schtasks", "/Delete", "/TN", TASK, "/F", fails=True)
        self.at_sign_in().unlink(missing_ok=True)
        # It was not there before (`fresh`), and another walk may come.
        shutil.rmtree(app.data, ignore_errors=True)


class Mac(Desk):
    ends = "dmg"

    def stands(self, app, program):
        data = Path.home() / "Library/Application Support/NeueRsPreview"
        bundle = Path.home() / "Applications/Neue Rust Preview.app"
        self.fresh(data, bundle, self.plist())
        (bundle / "Contents/MacOS").mkdir(parents=True)
        about = (HERE / "rust/packaging/macos/Info.plist").read_text().replace("@VERSION@", app.version)
        (bundle / "Contents/Info.plist").write_text(about)
        shutil.copy(program, bundle / "Contents/MacOS/neue-preview")
        return [str(bundle / "Contents/MacOS/neue-preview")], data

    def around(self, app):
        run("sudo", "security", "add-trusted-cert", "-d", "-r", "trustRoot", "-k", "/Library/Keychains/System.keychain", str(app.out.trust))
        return self.trusted(app, ["launchctl", "setenv"])

    def alive(self, pid):
        state = run("ps", "-o", "stat=", "-p", str(pid), fails=True).stdout.strip()
        return bool(state) and not state.startswith("Z")

    def program(self, pid):
        return run("ps", "-o", "comm=", "-p", str(pid), fails=True).stdout.strip()

    # A logout's word, which is not the person's quit.
    closed_for_good = False

    def own(self, app):
        found = run("pgrep", "-f", "^" + re.escape(app.command[0]), fails=True).stdout.split()
        return [int(pid) for pid in found if self.alive(int(pid))]

    def plist(self):
        return Path.home() / f"Library/LaunchAgents/{AGENT}.plist"

    def agent(self):
        return f"gui/{os.getuid()}/{AGENT}"

    def entries(self):
        agent = run("launchctl", "print", self.agent(), fails=True).returncode == 0
        return [name for name, there in (("the agent", agent), ("its file", self.plist().exists())) if there]

    ENTRIES = ["the agent", "its file"]

    def looks(self):
        run("launchctl", "kickstart", self.agent())

    slack = (8, 20)

    def holds(self, pid):
        # All that is in memory: a Mac tells what is a process's alone only to a tool of its own.
        resident = int(run("ps", "-o", "rss=", "-p", str(pid)).stdout)
        threads = len(run("ps", "-M", "-p", str(pid)).stdout.splitlines()) - 1
        return resident / 1024, threads, len(run("lsof", "-p", str(pid), fails=True).stdout.splitlines()) - 1

    def inside(self, pid):
        # What is let go of may stay counted by `ps` until another program needs it.
        try:
            came = subprocess.run(["sudo", "-n", "vmmap", "-summary", str(pid)], capture_output=True, text=True, errors="replace", timeout=60)
        except (OSError, subprocess.TimeoutExpired) as why:
            return [f"NOT KNOWN: {why}"]
        lines = came.stdout.splitlines()
        told = [line for line in lines if line.startswith("Physical footprint")]
        zones = next((n for n, line in enumerate(lines) if "MALLOC ZONE" in line), None)
        if zones is not None:
            told += [line for line in lines[max(0, zones - 2):] if line.strip()]
        return told or [f"NOT KNOWN: vmmap ended {came.returncode}: {(came.stderr or came.stdout).strip()[-300:]}"]

    def clears(self, app):
        run("launchctl", "bootout", self.agent(), fails=True)
        self.plist().unlink(missing_ok=True)
        # Neither was there before (`fresh`), and another walk may come.
        shutil.rmtree(app.data, ignore_errors=True)
        shutil.rmtree(Path.home() / "Applications/Neue Rust Preview.app", ignore_errors=True)


THIS = {"linux": Linux, "win32": Windows, "darwin": Mac}[sys.platform]()
