"""Somebody's hands on this computer: the pointer, the wheel and the keyboard as the system itself gives them to a window, so
that what a night's soak drives is the app as it ships. Windows' own calls there, and xdotool on Linux."""
import ctypes
import os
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
        return subprocess.run(["xdotool", *map(str, words)], capture_output=True, text=True, check=False)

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

    def type(self, words):
        self._do("type", "--delay", 60, words)

    def close(self):
        # What closes a window under any window manager; not every xdotool can ask one to.
        self._do("windowactivate", "--sync", self.window)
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

    def type(self, words):
        for letter in words:
            code = self.user.VkKeyScanW(ctypes.c_wchar(letter))
            self._press(code & 0xFF, [self.SHIFT] if code >> 8 & 1 else [])
            time.sleep(0.06)

    def close(self):
        # WM_CLOSE: what the window's own cross sends.
        self.user.PostMessageW(ctypes.c_void_p(self.window), 0x0010, None, None)


def hands():
    """The hands for this system, or none."""
    if sys.platform == "win32":
        return Windows
    return Linux if os.environ.get("DISPLAY") else None
