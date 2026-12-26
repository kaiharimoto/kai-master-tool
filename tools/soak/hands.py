"""Somebody's hands on this computer: the pointer, the wheel and the keyboard as the system itself gives them to a window, so
that what a night's soak drives is the app as it ships. Windows' own calls there, xdotool on Linux and Quartz on a Mac."""
import ctypes
import os
import re
import shutil
import subprocess
import sys
import time


class Linux:
    """xdotool, in a session that has a window manager (night.py starts Xvfb and openbox where there is no screen)."""

    KEYS = {"back": "BackSpace", "escape": "Escape", "slash": "slash"}

    def __init__(self, pid):
        self.pid = pid
        self.window = None

    @staticmethod
    def needs():
        return [tool for tool in ("xdotool",) if shutil.which(tool) is None]

    def _do(self, *words):
        words = ["xdotool", *map(str, words)]
        try:
            return subprocess.run(words, capture_output=True, text=True, check=False, timeout=10)
        except subprocess.TimeoutExpired:  # `--sync` waits for a window that may never come.
            return subprocess.CompletedProcess(words, 1, "", "")

    def find(self):
        found = self._do("search", "--onlyvisible", "--pid", self.pid).stdout.split()
        self.window = found[-1] if found else None
        return self.window is not None

    def front(self):
        self._do("windowactivate", "--sync", self.window)
        width, height = self.screen()
        self._do("windowsize", self.window, width, height)
        self._do("windowmove", self.window, 0, 0)

    def in_front(self):
        return self._do("getactivewindow").stdout.strip() == self.window

    def screen(self):
        width, height = self._do("getdisplaygeometry").stdout.split()
        return int(width), int(height)

    def move(self, x, y):
        self._do("mousemove", x, y)

    def wheel(self, down):
        self._do("click", 5 if down else 4)

    def key(self, key, ctrl=False, shift=False):
        self._do("key", "+".join(["ctrl"] * ctrl + ["shift"] * shift + [self.KEYS.get(key, key)]))

    def close(self):
        # What closes a window under any window manager; not every xdotool can ask one to.
        self._do("key", "alt+F4")


class Windows:
    """user32: what the system does with a mouse and a keyboard, done by hand."""

    KEYS = {"back": 0x08, "escape": 0x1B, "slash": 0xBF}
    CTRL, SHIFT, ALT, UP = 0x11, 0x10, 0x12, 2

    def __init__(self, pid):
        self.pid = pid
        self.window = None
        self.user = ctypes.windll.user32
        # A window's handle is as wide as a pointer.
        self.user.GetForegroundWindow.restype = ctypes.c_void_p
        # Without this the system tells a program of a smaller screen than there is.
        self.user.SetProcessDPIAware()

    @staticmethod
    def needs():
        return []

    def find(self):
        found = []

        @ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
        def each(window, _):
            pid = ctypes.c_ulong()
            self.user.GetWindowThreadProcessId(ctypes.c_void_p(window), ctypes.byref(pid))
            visible = self.user.IsWindowVisible(ctypes.c_void_p(window))
            if pid.value == self.pid and visible and self.user.GetWindowTextLengthW(ctypes.c_void_p(window)):
                found.append(window)
            return True

        self.user.EnumWindows(each, None)
        self.window = found[0] if found else None
        return self.window is not None

    def front(self):
        # Only a program that was given a key last may put a window in front.
        self.user.keybd_event(self.ALT, 0, 0, 0)
        self.user.keybd_event(self.ALT, 0, self.UP, 0)
        self.user.ShowWindow(ctypes.c_void_p(self.window), 3)
        self.user.SetForegroundWindow(ctypes.c_void_p(self.window))

    def in_front(self):
        return self.user.GetForegroundWindow() == self.window

    def screen(self):
        return self.user.GetSystemMetrics(0), self.user.GetSystemMetrics(1)

    def move(self, x, y):
        self.user.SetCursorPos(int(x), int(y))

    def wheel(self, down):
        self.user.mouse_event(0x0800, 0, 0, ctypes.c_ulong(-120 if down else 120), 0)

    def _press(self, code, held):
        for each in held:
            self.user.keybd_event(each, 0, 0, 0)
        self.user.keybd_event(code, 0, 0, 0)
        self.user.keybd_event(code, 0, self.UP, 0)
        for each in reversed(held):
            self.user.keybd_event(each, 0, self.UP, 0)

    def key(self, key, ctrl=False, shift=False):
        code = self.KEYS.get(key) or ord(key.upper())
        self._press(code, [self.CTRL] * ctrl + [self.SHIFT] * shift)

    def close(self):
        # WM_CLOSE: what the window's own cross sends.
        self.user.PostMessageW(ctypes.c_void_p(self.window), 0x0010, None, None)


class Mac:
    """Quartz (`pip install pyobjc-framework-Quartz`): events put where the system's own come in. The shortcuts are Command's."""

    # The keys by where they are on an American keyboard, as the system numbers them.
    KEYS = {**{key: n for n, key in enumerate("asdfhgzxcv")}, **dict(zip("bqweryt123465", range(11, 24))),
            "9": 25, "7": 26, "8": 28, "0": 29, "o": 31, "u": 32, "i": 34, "p": 35, "l": 37, "j": 38, "k": 40, "slash": 44,
            "n": 45, "m": 46, "back": 51, "escape": 53}
    COMMAND, SHIFT = (55, 0x100000), (56, 0x20000)

    def __init__(self, pid):
        import AppKit
        import Quartz

        self.pid, self.kit, self.quartz = pid, AppKit, Quartz
        # Where its window is: left, top, width and height.
        self.window = None

    @staticmethod
    def needs():
        try:
            import Quartz
        except ImportError:
            return ["pyobjc-framework-Quartz"]
        return [] if Quartz.CGPreflightPostEventAccess() else ["leave to press keys (Privacy & Security, Accessibility)"]

    def _windows(self):
        """Whose windows are on the screen and where, the one in front first; not the menu bar, the Dock or what floats above."""
        q = self.quartz
        shown = q.CGWindowListCopyWindowInfo(q.kCGWindowListOptionOnScreenOnly | q.kCGWindowListExcludeDesktopElements, q.kCGNullWindowID)
        found = []
        for one in shown or []:
            at = one["kCGWindowBounds"]
            # The menu bar is of layer 24, the Dock of 20.
            if 0 <= one.get("kCGWindowLayer", 0) < 20 and at["Width"] > 200 and at["Height"] > 100:
                found.append((one.get("kCGWindowOwnerPID"), [at[side] for side in ("X", "Y", "Width", "Height")],
                              one.get("kCGWindowLayer", 0), one.get("kCGWindowOwnerName", "")))
        return found

    @staticmethod
    def _keys_to():
        """The process the keys go to, by the system's own list of programs; none where it does not say."""
        try:
            told = subprocess.run(["sh", "-c", 'lsappinfo info -only pid "$(lsappinfo front)"'], capture_output=True, text=True,
                                  errors="replace", timeout=10, check=False).stdout
        except (OSError, subprocess.TimeoutExpired):
            return None
        return pid_of(told)

    def standing(self):
        """What stands on the screen, the one in front first, for whoever reads why the app's window did not."""
        windows = "; ".join(f"{name} (process {pid}, layer {layer}, {w:.0f} by {h:.0f} at {x:.0f}, {y:.0f})"
                            for pid, (x, y, w, h), layer, name in self._windows()[:6])
        return f"the app is process {self.pid}, the keys go to {self._keys_to()}, and on the screen are {windows or 'no windows'}"

    def find(self):
        self.window = next((at for pid, at, *_ in self._windows() if pid == self.pid), None)
        return self.window is not None

    def front(self):
        app = self.kit.NSRunningApplication.runningApplicationWithProcessIdentifier_(self.pid)
        if app is not None:
            app.activateWithOptions_(self.kit.NSApplicationActivateIgnoringOtherApps)
        time.sleep(0.5)
        # Since macOS 14 a program is asked to come in front and need not: then as a tool for whoever cannot use a mouse does it.
        if self.find() and not self.in_front():
            self._raised()
            time.sleep(0.5)
        # And else as a person does, by its title, where that is not under another window.
        if self.find() and not self.in_front():
            self._pressed_by_its_title()
            time.sleep(0.5)

    def _raised(self):
        access = ctypes.CDLL("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices")
        core = ctypes.CDLL("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
        made, words = access.AXUIElementCreateApplication, core.CFStringCreateWithCString
        made.restype, made.argtypes = ctypes.c_void_p, [ctypes.c_int]
        words.restype, words.argtypes = ctypes.c_void_p, [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_uint32]
        access.AXUIElementSetAttributeValue.argtypes = [ctypes.c_void_p] * 3
        utf8 = 0x08000100
        access.AXUIElementSetAttributeValue(made(self.pid), words(None, b"AXFrontmost", utf8), ctypes.c_void_p.in_dll(core, "kCFBooleanTrue"))

    def _pressed_by_its_title(self):
        q = self.quartz
        left, top, width, _ = self.window
        above = []
        for pid, at, *_ in self._windows():
            if pid == self.pid:
                break
            above.append(at)
        for part in (0.5, 0.3, 0.7, 0.15, 0.85, 0.95):
            x, y = left + width * part, top + 10
            if not any(ax <= x <= ax + w and ay <= y <= ay + h for ax, ay, w, h in above):
                for kind in (q.kCGEventLeftMouseDown, q.kCGEventLeftMouseUp):
                    self._put(q.CGEventCreateMouseEvent(None, kind, (x, y), q.kCGMouseButtonLeft))
                return

    def in_front(self):
        """A question of the system's own stands over every window (layer 8) and takes no key that the app's window has."""
        first = next((pid for pid, _, layer, _ in self._windows() if layer != 8), None)
        return first == self.pid and self._keys_to() in (self.pid, None)

    def screen(self):
        """Its window's own size: a window is not made larger here without a person's leave, so it is moved over where it is."""
        return tuple(self.window[2:])

    def _put(self, event):
        self.quartz.CGEventPost(self.quartz.kCGHIDEventTap, event)

    def move(self, x, y):
        q = self.quartz
        at = (self.window[0] + x, self.window[1] + y)
        self._put(q.CGEventCreateMouseEvent(None, q.kCGEventMouseMoved, at, q.kCGMouseButtonLeft))

    def wheel(self, down):
        q = self.quartz
        self._put(q.CGEventCreateScrollWheelEvent(None, q.kCGScrollEventUnitLine, 1, -3 if down else 3))

    def key(self, key, ctrl=False, shift=False):
        held, flags = [self.COMMAND] * ctrl + [self.SHIFT] * shift, 0
        strokes = []
        for code, flag in held:
            flags |= flag
            strokes.append((code, True, flags))
        strokes += [(self.KEYS[key], True, flags), (self.KEYS[key], False, flags)]
        for code, flag in reversed(held):
            flags &= ~flag
            strokes.append((code, False, flags))
        for code, down, with_flags in strokes:
            event = self.quartz.CGEventCreateKeyboardEvent(None, code, down)
            self.quartz.CGEventSetFlags(event, with_flags)
            self._put(event)

    def close(self):
        self.key("q", ctrl=True)

    @staticmethod
    def footprint(pid):
        """What the system itself counts as the process's, in MB: what the app let go of is not in it, though it is in what `ps` and
        the app's own word have, until another program needs it. None where the system does not say."""
        return footprint_of(Mac.regions(pid))

    @staticmethod
    def regions(pid):
        """What `vmmap` says of the process's memory, kind by kind; nothing where it says nothing."""
        return _said("sudo", "-n", "vmmap", "-summary", str(pid))

    @staticmethod
    def beside(pid):
        """What else the system says of it in the same minute, for whoever asks what a step was: `footprint` tells what is dirty from
        what may be taken back, and `vm_stat` whether the system was packing memory away."""
        return _said("sudo", "-n", "footprint", str(pid)) + "\n" + _said("vm_stat")


def _said(*words):
    try:
        return subprocess.run(words, capture_output=True, text=True, errors="replace", timeout=50, check=False).stdout
    except (OSError, subprocess.TimeoutExpired):
        return ""


# What one of each is in MB.
MB = {"K": 1 / 1024, "M": 1, "G": 1024}


def pid_of(told):
    """The process in `lsappinfo`'s words, `"pid"=1234`; none where there is none."""
    found = re.search(r'"?pid"?\s*=\s*(\d+)', told)
    return found and int(found.group(1))


def footprint_of(told):
    """The physical footprint in `vmmap`'s words, in MB; none where there is none."""
    found = re.search(r"(?m)^Physical footprint:\s+([\d.]+)([KMG])", told)
    return found and float(found.group(1)) * MB[found.group(2)]


def kinds_of(told):
    """MB of each kind of memory in `vmmap`'s table, as the footprint counts it: what was written to, in memory or packed away."""
    kinds = {}
    # The kind, seven sizes (all of it, in memory, written to, packed away, and three that may be taken back), how many regions.
    for kind, sizes in re.findall(r"(?m)^(\S.*?)\s+((?:[\d.]+[KMG]\s+){7})\d+", told):
        written, packed = (float(size[:-1]) * MB[size[-1]] for size in sizes.split()[2:4])
        if not kind.startswith("TOTAL") and written + packed >= 0.1:
            kinds[kind] = round(kinds.get(kind, 0) + written + packed, 1)
    return kinds


def hands():
    """The hands for this system, or none."""
    if sys.platform == "win32":
        return Windows
    if sys.platform == "darwin":
        return Mac
    return Linux if os.environ.get("DISPLAY") else None
