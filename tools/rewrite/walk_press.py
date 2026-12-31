"""A person's press in the Rust app's window, by the system's own mouse, where the window's own tree says that a thing stands (`desk_tree`).

The mouse, the window and the picture are `tools/release/update-by-itself.py`'s, which presses in the released Kotlin app. What differs:
the Rust app's tree counts from the inside of its window, in the screen's own pixels. On a Mac it takes pyobjc-framework-Quartz."""

import importlib.util
import re
import sys
import time
from pathlib import Path

from walk_app import fail


def released():
    of = importlib.util.spec_from_file_location("update_by_itself", Path(__file__).resolve().parents[1] / "release/update-by-itself.py")
    module = importlib.util.module_from_spec(of)
    of.loader.exec_module(module)
    return module


class Hand:
    """`title`: what the window's bar says. `program`: the installed program, and on a Mac its bundle. `out`: where its words go."""

    def __init__(self, title, program, bundle, out):
        self.by = released()
        # On Linux it is looked for by a pattern.
        self.by.TITLE, self.by.OUT = re.escape(title) if sys.platform == "linux" else title, out
        self.here = self.by.HERE
        self.here.program, self.here.bundle = program, bundle

    def lies(self, wide, tall):
        """The window's inside: its corner on the screen, and how many of its pixels are one of the mouse's steps. It is `wide` by `tall`."""
        found = self.here.window()
        if not found:
            fail("the app has no window to press in")
        if sys.platform != "darwin":
            return *found[1], 1
        pids = {int(pid) for pid in self.here.running()}
        quartz = self.by.Quartz
        for one in quartz.CGWindowListCopyWindowInfo(quartz.kCGWindowListOptionOnScreenOnly, quartz.kCGNullWindowID) or []:
            at = one["kCGWindowBounds"]
            if one.get("kCGWindowOwnerPID") in pids and one.get("kCGWindowLayer") == 0 and at["Width"] > 400:
                scale = wide / at["Width"]
                # Its bar is above the inside, and nothing is beside it.
                return at["X"], at["Y"] + at["Height"] - tall / scale, scale
        fail("the app's window went away")

    def stands(self, app, words):
        """Where the first thing called by `words` that can be pressed stands, and how large the window is inside; none where there is none."""
        box = r"\((\d+),(\d+) (\d+)\D(\d+)\)"
        lines = app.asks("desk_tree").splitlines()
        whole = next((found for line in lines if (found := re.search(box, line))), None)
        for line in lines:
            named = re.search(r'"([^"]*)"', line)
            at = re.search(box, line[named.end():]) if named else None
            if at and re.fullmatch(words, named[1]) and "disabled" not in line and "covered by" not in line:
                return [int(n) for n in at.groups()], [int(n) for n in whole.groups()[2:]]
        return None

    def presses(self, app, words, came, seconds=90):
        """It, pressed in its middle until `came`: a system may keep the first press for bringing the window to the front."""
        for _ in range(4):
            until, last = time.monotonic() + seconds, None
            # Where it stands at two looks: the first question makes the bar say *Claude*, and what stands beside that moves aside.
            while not (found := self.stands(app, words)) or found != last:
                if time.monotonic() > until:
                    fail(f"{words} never stood still in the window in {seconds} s:\n{app.asks('desk_tree')[:3000]}")
                last = found
                time.sleep(1)
            (x, y, wide, tall), inside = found
            left, top, scale = self.lies(*inside)
            at = round(left + (x + wide / 2) / scale), round(top + (y + tall / 2) / scale)
            print(f"  {words} at {x},{y} {wide}x{tall} of {inside[0]}x{inside[1]}, pressed at {at[0]},{at[1]}", flush=True)
            self.here.clicks(*at)
            until = time.monotonic() + 10
            while time.monotonic() < until:
                if came():
                    return
                time.sleep(0.5)
        fail(f"{words} was pressed, and nothing came of it:\n{app.asks('desk_tree')[:3000]}")
