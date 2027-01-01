#!/usr/bin/env python3
"""The real program walked through its real window, on Linux.

What a page test cannot reach is what stands between a hand and the page: the window, the clipboard, a file dragged in, the
system's file dialog, a keyboard of another language, a dead key, an input method. Here a window manager holds the built
program's window on a screen of its own, xdotool presses real buttons and keys, and what the window shows is read as a screen
reader reads it (AT-SPI). Nothing in the program knows that it is walked.

    tools/rewrite/window-walk.py --out <folder> [--only step,step] [--keep]

It needs: the seeder and the program built (in rust/, `cargo build -p neue-host --example seeded`, and then alone, or it opens no folder
but a temporary one, `cargo build -p neue-app --bin neue-preview`), and Xvfb, openbox, xdotool, xclip, xprop, ip, setxkbmap, ImageMagick's import, dbus-run-session, at-spi2-core with its GObject
bindings, GTK 3's, and the desktop portal with its GTK half. Its data folder is new and holds made-up cards alone.
"""

import argparse
import os
import pathlib
import re
import shutil
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time
import traceback
from urllib.parse import quote

REPO = pathlib.Path(__file__).resolve().parents[2]
TARGET = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", REPO / "rust/target")) / os.environ.get("PROFILE", "debug")
PROGRAM = TARGET / "neue-preview"
SEEDER = TARGET / "examples/seeded"
ROOM = (1920, 1080)
# X's number of a key's place on the keyboard, whatever is written on it.
PLACES = {"a": 38, "f": 41, "k": 45, "s": 39, "z": 52, "y": 29, "slash": 61, "1": 10, "2": 11}


def run(*words, **more):
    return subprocess.run([str(w) for w in words], check=True, capture_output=True, text=True, **more).stdout


def wait(what, asks, seconds=15.0):
    """What `asks` answers once it is something; a failure that says what never came."""
    end = time.monotonic() + seconds
    while True:
        said = asks()
        if said:
            return said
        if time.monotonic() > end:
            raise AssertionError(f"never came: {what}")
        time.sleep(0.1)


def window_of(pid):
    said = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(pid)], capture_output=True, text=True).stdout
    return (said.split() or [None])[-1]


def clipboard():
    return subprocess.run(["xclip", "-selection", "clipboard", "-o"], capture_output=True, text=True).stdout


def hands(file):
    """A window of another program with one file in it, to be dragged out by hand."""
    import gi

    gi.require_version("Gtk", "3.0")
    from gi.repository import Gdk, Gtk

    window = Gtk.Window(title="Files", default_width=120, default_height=90)
    box = Gtk.EventBox()
    box.add(Gtk.Label(label="a file"))
    targets = [Gtk.TargetEntry.new("text/uri-list", 0, 0)]
    box.drag_source_set(Gdk.ModifierType.BUTTON1_MASK, targets, Gdk.DragAction.COPY)
    box.connect("drag-data-get", lambda _w, _c, data, _i, _t: data.set_uris(["file://" + quote(str(file))]))
    window.add(box)
    window.show_all()
    Gtk.main()


class Thing:
    """Something the window shows: its role, its name and its box on the screen."""

    def __init__(self, role, name, box, at):
        self.role, self.name, self.box, self.at = role, name, box, at

    def middle(self):
        x, y, w, h = self.box
        return x + w // 2, y + h // 2

    def text(self):
        from gi.repository import Atspi

        try:
            return Atspi.Text.get_text(self.at, 0, Atspi.Text.get_character_count(self.at))
        except Exception:  # noqa: BLE001 what holds no text of its own
            return None


class Walk:
    # Whether a screen reader is on, by which the page is waited for.
    listened = True

    def __init__(self, out):
        self.out, self.app, self.log = out, None, open(out / "program.txt", "ab")
        # Where a build made for tests keeps to: it opens no folder outside the system's own for what passes.
        self.data = pathlib.Path(tempfile.mkdtemp(prefix="neue-walk-")) / "data"

    # ---- the program ------------------------------------------------------------------------------------------------------

    def start(self, folder=None, words=(), more=None):
        env = dict(os.environ, NEUE_RS_DATA_DIR=str(folder or self.data)) | (more or {})
        # No network at all: a room of its own with nothing in it but itself, which a second start asks (`second_start`), so nobody is
        # asked for a made-up card's picture.
        # As itself: one that took itself for root would look for the person's folder in root's home, and may not.
        alone = ["unshare", "--net"] if os.geteuid() == 0 else ["unshare", "--map-current-user", "--keep-caps", "--net"]
        alone += ["sh", "-c", 'ip link set lo up; exec "$0" "$@"']
        self.app = subprocess.Popen([*alone, PROGRAM, *words], env=env, stdout=self.log, stderr=self.log)
        wait("the window", self.window, 60)
        if self.listened:
            wait("the page", lambda: len(self.things()) > 3, 30)
            # Nothing after it would mean anything.
            for thing in self.things():
                if thing.name.startswith("Nothing you do here will be kept"):
                    self.picture("not-kept")
                    self.app.kill()
                    print(f"the program opened no folder of its own: {thing.name}", flush=True)
                    sys.exit(1)
        self.front()

    def window(self):
        if self.app.poll() is not None:
            raise AssertionError(f"the program ended by itself: {self.app.returncode}")
        said = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(self.app.pid)], capture_output=True, text=True)
        return (said.stdout.split() or [None])[-1]

    def front(self):
        """The program's window taken up again."""
        run("xdotool", "windowactivate", "--sync", wait("the window", self.window))

    def again(self):
        """The program started once more beside itself, in the same room: what it said, once it has left."""
        room = ["nsenter", "-t", self.app.pid, "--net"] + ([] if os.geteuid() == 0 else ["--user", "--preserve-credentials"])
        env = dict(os.environ, NEUE_RS_DATA_DIR=str(self.data))
        said = subprocess.run([str(w) for w in [*room, PROGRAM]], env=env, capture_output=True, text=True, timeout=30)
        assert said.returncode == 0, f"it ended with {said.returncode}: {said.stderr}"
        return said.stderr

    def close(self):
        """Closed as a person closes it, by the window manager."""
        self.front()
        run("xdotool", "key", "alt+F4")
        code = self.app.wait(20)
        assert code == 0, f"it ended with {code}"

    def store(self, asks, *values):
        base = next(iter(sorted(self.data.glob("*.db"))))
        with sqlite3.connect(f"file:{base}?mode=ro", uri=True) as db:
            return db.execute(asks, values).fetchall()

    def kept(self, name):
        return self.store("select main from deckEntity where name = ?", name)

    def place_of(self):
        said = run("xdotool", "getwindowgeometry", "--shell", self.window())
        at = dict(line.split("=") for line in said.split())
        return tuple(int(at[k]) for k in ["X", "Y", "WIDTH", "HEIGHT"])

    def dialog(self):
        """The newest window that is not the program's."""
        said = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "."], capture_output=True, text=True).stdout
        return next((one for one in reversed(said.split()) if one != self.window()), None)

    def leaves(self):
        """What is asked before a deck that was not saved is left."""
        time.sleep(0.4)
        if found := self.find("(Don't save|New deck|Leave it|Discard.*)", "push button"):
            self.press(found[0])

    # ---- what it shows ----------------------------------------------------------------------------------------------------

    def things(self):
        from gi.repository import Atspi

        found, desktop = [], Atspi.get_desktop(0)

        def read(at):
            try:
                role, name = at.get_role_name(), at.get_name() or ""
                try:
                    e = at.get_extents(Atspi.CoordType.SCREEN)
                    box = (e.x, e.y, e.width, e.height)
                except Exception:  # noqa: BLE001 the application itself has no place
                    box = (0, 0, 0, 0)
                found.append(Thing(role, name, box, at))
                for i in range(at.get_child_count()):
                    read(at.get_child_at_index(i))
            except Exception:  # noqa: BLE001 it was drawn again as it was read
                pass

        for i in range(desktop.get_child_count()):
            at = desktop.get_child_at_index(i)
            if at is not None and at.get_process_id() == self.app.pid:
                read(at)
        return found

    def find(self, name, role=None):
        same = re.compile(name).fullmatch
        return [t for t in self.things() if same(t.name) and (role is None or re.fullmatch(role, t.role)) and t.box[2] > 0]

    def shown(self, name, role=None, seconds=10.0):
        return wait(f"{role or 'something'} called {name!r}", lambda: self.find(name, role), seconds)[0]

    def reads(self, field, words):
        said = lambda: self.shown(field, "entry").text()  # noqa: E731
        wait(f"{words!r} in {field} (it says {said()!r})", lambda: said() == words)

    def gone(self, name, role=None):
        wait(f"{name!r} gone", lambda: not self.find(name, role))

    def cards(self, section="Main"):
        heads = self.find(rf"{section} deck, \d+ cards?", "list box") or self.find(rf"{section} deck.*", "list box")
        return int(re.search(r"\d+", heads[0].name)[0]) if heads and re.search(r"\d+", heads[0].name) else 0

    def holds(self, count, section="Main"):
        wait(f"{count} cards in the {section} deck (it holds {self.cards(section)})", lambda: self.cards(section) == count)

    # ---- hands ------------------------------------------------------------------------------------------------------------

    def move(self, x, y):
        run("xdotool", "mousemove", x, y)

    def press(self, thing, button=1, seconds=10.0):
        if isinstance(thing, str):
            thing = self.shown(thing, seconds=seconds)
        self.move(*thing.middle())
        time.sleep(0.15)
        run("xdotool", "click", button)
        time.sleep(0.25)

    def drag(self, start, end, holds=0.35):
        (x, y), (u, v) = start, end
        self.move(x, y)
        time.sleep(0.15)
        run("xdotool", "mousedown", 1)
        time.sleep(0.05)
        for i in range(1, 13):
            self.move(x + (u - x) * i // 12, y + (v - y) * i // 12)
            time.sleep(0.03)
        time.sleep(holds)
        run("xdotool", "mouseup", 1)
        time.sleep(0.5)

    def key(self, *keys):
        for key in keys:
            run("xdotool", "key", key)
            time.sleep(0.12)

    def place(self, *keys):
        """Keys by their place on the keyboard: `ctrl+z` is Z's place, whatever stands there in the language in use."""
        for key in keys:
            *held, last = key.split("+")
            for h in held:
                run("xdotool", "keydown", h)
            run("xdotool", "key", PLACES[last])
            for h in reversed(held):
                run("xdotool", "keyup", h)
            time.sleep(0.12)

    def type(self, words):
        run("xdotool", "type", "--delay", "40", words)
        time.sleep(0.3)

    def minute(self, after):
        """The frames the program's own log counts in the first minute that began `after` or later."""
        line = re.compile(r"^(\S+ \S+)  memory .*?(\d+) frames in the last minute", re.M)

        def asks():
            for at, frames in line.findall((self.data / "logs/neue.log").read_text(errors="replace")):
                # The log's clock is in whole seconds.
                if time.mktime(time.strptime(at, "%Y-%m-%d %H:%M:%S")) >= after + 61:
                    return [int(frames)]
            return None

        return wait("a minute's line in the log", asks, after + 61 - time.time() + 70)[0]

    def layout(self, *words):
        run("setxkbmap", *words)
        time.sleep(0.5)

    def picture(self, name):
        subprocess.run(["import", "-window", "root", str(self.out / f"{name}.png")], check=False)

    def words(self, name):
        said = "\n".join(f"{t.role:14} {t.box} {t.name}" for t in self.things())
        (self.out / f"{name}.txt").write_text(said + "\n")


# ---- the steps, each from where the one before it left the window ----------------------------------------------------------


def first_start(w):
    """A folder with nothing in it: the window opens, says what there is to set up, and closes."""
    w.start(w.data.parent / "nothing")
    wait("its first words", lambda: any("Neue" in t.name or "Set" in t.name for t in w.things()))
    w.picture("first-start")
    w.close()
    run(SEEDER, w.data)
    w.start()
    w.shown("Builder", "frame")
    w.holds(40)


def by_mouse(w):
    """A new deck, built with the mouse alone."""
    w.key("ctrl+n")
    w.leaves()
    w.holds(0)
    for name in ["Made-up Abacus", "Made-up Anchor", "Made-up Anchor", "Made-up Awning"]:
        w.press(w.shown(f"{name}(,.*)?", "list item"), 3)
    w.holds(4)
    # Right on a card of the deck takes it out.
    w.press(w.shown("Main deck.*", "list box") and w.find("Made-up Awning", "list item")[0], 3)
    w.holds(3)


def by_keys(w):
    """The same with the keys alone: the search, a name, down to it, Enter."""
    w.key("slash")
    w.type("lintel")
    w.shown("Made-up Lintel.*", "list item")
    w.key("Down", "Return")
    wait("it in the Extra deck", lambda: w.cards("Extra") == 1)
    w.key("ctrl+a")
    w.type("bobbin")
    w.gone("Made-up Lintel, .*", "list item")
    w.key("Down", "Return", "Return")
    w.holds(5)
    w.key("ctrl+a", "BackSpace", "Escape")


def dragged(w):
    """A card carried from the pool to the deck, and one of the deck's to another place."""
    before = w.cards()
    card = w.shown("Made-up Chisel(,.*)?", "list item")
    deck = w.shown("Main deck.*", "list box")
    w.drag(card.middle(), deck.middle())
    w.holds(before + 1)
    names = lambda: [t.name for t in w.find("Made-up [A-Za-z]+", "list item") if t.box[0] >= deck.box[0]]  # noqa: E731
    was = names()
    first, last = (w.find(was[0], "list item")[0], w.find("Made-up Chisel", "list item")[0])
    w.drag(first.middle(), (last.middle()[0] + 4, last.middle()[1]))
    wait("another order", lambda: names() != was and sorted(names()) == sorted(was))


def undone(w):
    """Undo and Redo, by their keys and by their buttons."""
    before = w.cards()
    w.key("ctrl+z", "ctrl+z")
    w.holds(before - 1)
    w.key("ctrl+y")
    w.holds(before)
    w.press(w.shown("Undo", "push button"))
    w.holds(before - 1)
    w.press(w.shown("Redo", "push button"))
    w.holds(before)


def saved(w):
    """Named in its field, saved by its key, and there in the folder."""
    w.press(w.shown("Deck name", "entry"))
    w.key("ctrl+a")
    w.type("Walked")
    w.key("Return", "ctrl+s")
    wait("the deck in the folder", lambda: w.kept("Walked"))
    main = w.kept("Walked")[0][0].split(",")
    assert len(main) == w.cards(), f"kept {main}"


def exported(w):
    """Exported to a file through the system's own dialog."""
    file = w.out / "home" / "walked.ydk"
    w.key("ctrl+e")
    w.press(w.shown(r".*\.ydk\b.*", "(menu item|push button)"))
    dialog = wait("the system's dialog", lambda: w.dialog(), 20)
    run("xdotool", "windowactivate", "--sync", dialog)
    time.sleep(0.5)
    w.key("ctrl+a")
    w.type(str(file))
    w.key("Return")
    wait("the file", lambda: file.exists() and file.read_text())
    main = file.read_text().split("#main")[1].split("#extra")[0].split()
    assert len(main) == w.cards(), f"the file holds {main}"


def dropped(w):
    """A `.ydk` let fall on the window from another one."""
    file = w.out / "home" / "Fallen (a copy) \u00e9.ydk"
    file.write_text("#main\n" + "900000009\n" * 3 + "900000010\n" * 2 + "#extra\n!side\n")
    source = subprocess.Popen([sys.executable, __file__, "--out", w.out, "--hands", file])
    try:
        held = wait("the other window", lambda: window_of(source.pid))
        run("xdotool", "windowmove", "--sync", held, 20, 900)
        time.sleep(0.5)
        w.drag((60, 960), w.shown("Main deck.*", "list box").middle(), 0.8)
        w.holds(5)
        w.reads("Deck name", "Fallen (a copy) \u00e9")
    finally:
        source.terminate()
    w.front()


def copied(w):
    """The deck copied as a code to the clipboard, where another program finds it; and words pasted into a field."""
    w.key("ctrl+e")
    w.press(w.shown("(?i).*ydke.*", "(menu item|push button)"))
    code = wait("the code on the clipboard", lambda: clipboard())
    assert code.startswith("ydke://"), code
    subprocess.run(["xclip", "-selection", "clipboard"], input="Orchard \u00e9", text=True, check=True)
    w.key("ctrl+f", "ctrl+v")
    w.reads("Search 60 cards", "Orchard \u00e9")
    w.key("ctrl+a", "ctrl+x")
    wait("what was cut on the clipboard", lambda: clipboard() == "Orchard \u00e9")
    w.reads("Search 60 cards", "")
    w.key("Escape")


def another_language(w):
    """A Russian keyboard: the keys do what stands at their places, and the search takes the letters it types."""
    w.press(w.shown("Made-up Dovetail(,.*)?", "list item"), 3)
    before = w.cards()
    w.layout("ru")
    try:
        w.place("ctrl+z")
        w.holds(before - 1)
        w.place("ctrl+y")
        w.holds(before)
        w.place("ctrl+f", "f", "a")
        # What stands at F and at A there.
        w.reads("Search 60 cards", "\u0430\u0444")
    finally:
        w.layout("us")
    w.key("ctrl+a", "BackSpace", "Escape")


def dead_key(w):
    """An accent typed as a dead key and its letter, in the deck's name."""
    w.press(w.shown("Deck name", "entry"))
    w.key("ctrl+a")
    w.layout("us", "-variant", "intl")
    try:
        w.type("Caf")
        w.key("dead_acute", "e")
    finally:
        w.layout("us", "-variant", "")
    w.key("Return", "ctrl+s")
    wait("the accent in the folder", lambda: w.kept("Caf\u00e9"))


def lost_in_a_drag(w):
    """Another window taken up in the middle of a drag: the card is let go of, and the next press is a press."""
    before = w.cards()
    card = w.shown("Made-up Dowel(,.*)?", "list item").middle()
    w.move(*card)
    run("xdotool", "mousedown", 1)
    for i in range(6):
        w.move(card[0] + 20 * i, card[1])
    source = subprocess.Popen([sys.executable, __file__, "--out", w.out, "--hands", w.out / "bus.txt"])
    try:
        held = wait("the other window", lambda: window_of(source.pid))
        run("xdotool", "windowactivate", "--sync", held)
        run("xdotool", "mouseup", 1)
    finally:
        source.terminate()
        source.wait(10)
    w.front()
    time.sleep(0.5)
    w.holds(before)
    w.press(w.shown("Made-up Dowel(,.*)?", "list item"), 3)
    w.holds(before + 1)


def immersive(w):
    """The whole screen by F11 and back, the window where it was."""
    was = w.place_of()
    w.key("F11")
    wait("the whole screen", lambda: w.place_of() == (0, 0, *ROOM))
    w.picture("immersive")
    w.key("F11")
    wait(f"the window at {was} (it is at {w.place_of()})", lambda: w.place_of() == was)
    w.shown("Deck name", "entry")


def zen(w):
    """Zen by Z, and out by a key."""
    w.move(1200, 850)
    w.key("z")
    w.shown("Leave zen", seconds=20)
    w.picture("zen")
    w.key("Escape")
    w.gone("Leave zen")
    # It stood over the whole screen, which is left once nothing is picked out.
    for _ in range(3):
        if not w.find("Deck name", "entry"):
            w.key("Escape")
            time.sleep(0.7)
    w.shown("Deck name", "entry")


def a_duel(w):
    """A duel of the deck that was there: the dice thrown, a card drawn, one Summoned by a line and the turn ended, by the keys."""
    w.key("ctrl+7")
    w.shown("Duel", "frame")
    w.key("ctrl+shift+n")
    # Whose dice are thrown: a first duel is offered as a test hand.
    w.press(w.shown("Both sides", "(push|toggle|radio) button"))
    for whose in ["Your deck", "Across the table"]:
        w.press(w.shown(f"{whose},.*", "push button"))
        w.press(w.shown("deck.*", "menu item"))
    w.press(w.shown("Shuffle and draw", "push button"))
    # Each seat throws, Tab going from one to the other, and again while both show the same.
    for _ in range(6):
        for _ in range(2):
            w.key("shift+r")
            time.sleep(2.5)
            w.key("Tab")
        if won := w.find("Player (1|2) wins the roll.*", "label"):
            break
    # Whoever won, the seat this one sits at goes first.
    w.press(w.shown("Go first" if won[0].name.startswith("Player 1") else "Go second", "push button"))
    w.picture("duel-rolled")
    w.key("d")
    w.words("duel-drawn")
    w.key("slash")
    w.type("s h1 m3")
    w.key("Return")
    wait("it Summoned", lambda: any("Summon" in t.name for t in w.things() if t.box[0] > 1300))
    w.key("shift+n")
    wait("the second turn", lambda: any(re.search("[Tt]urn 2", t.name) for t in w.things()))


def settings(w):
    """Settings by its key, the look changed there and seen at once, and kept."""
    w.key("ctrl+comma")
    w.shown("Settings", "frame")
    w.press(w.shown("Dark"))
    w.press(w.shown("Light"))
    w.key("ctrl+equals")
    w.key("ctrl+0")
    w.key("ctrl+1")
    w.shown("Builder", "frame")


def resized(w):
    """Made small and large by the window manager, and put away and brought back."""
    was = w.place_of()
    for size in [(700, 520), (1500, 950)]:
        run("xdotool", "windowsize", "--sync", w.window(), *size)
        time.sleep(0.8)
        w.shown("Builder", "frame")
        x, y, wide, high = w.place_of()
        outside = [t.name for t in w.find(".+", "push button") if t.box[0] < x or t.box[0] + t.box[2] > x + wide]
        assert not outside, f"past the edge at {size}: {outside}"
    window = w.window()
    run("xdotool", "windowminimize", window)
    time.sleep(1)
    run("xdotool", "windowmap", "--sync", window)
    run("xdotool", "windowactivate", "--sync", window)
    run("xdotool", "windowsize", "--sync", window, *was[2:])
    w.shown("Builder", "frame")


def narrow(w):
    """In a window too narrow for the pool beside the deck, its search brings it out over the deck, and Esc puts it away (B575)."""
    before, window = w.cards(), w.window()
    was = w.place_of()
    run("xdotool", "windowsize", "--sync", window, "1024", "740")
    w.gone("Search [0-9,]+ cards", "entry")
    w.key("slash")
    w.type("bobbin")
    w.shown("Made-up Bobbin(,.*)?", "list item")
    w.picture("narrow")
    w.key("Down", "Return")
    w.holds(before + 1)
    w.key("Escape")
    w.gone("Search [0-9,]+ cards", "entry")
    w.key("ctrl+z")
    w.holds(before)
    run("xdotool", "windowsize", "--sync", window, *was[2:])
    w.key("slash", "ctrl+a", "BackSpace", "Escape")


def left_alone(w):
    """Left with nobody there and the pointer still on a card, and then minimised with something that asks for every frame: nothing drawn."""
    w.key("ctrl+1")
    w.move(*w.find("Made-up [A-Za-z]+(,.*)?", "list item")[0].middle())
    # Awake for a minute after the last hand on it (docs/PERFORMANCE.md §1).
    drew = w.minute(after=time.time() + 62)
    assert drew == 0, f"{drew} frames in a minute with nobody there"
    meter(w)
    drew = w.minute(after=time.time() - 45)
    assert drew > 100, f"the frame meter asks for every frame, and {drew} came in a minute"
    window = w.window()
    run("xdotool", "windowminimize", window)
    drew = w.minute(after=time.time() + 1)
    assert drew == 0, f"{drew} frames in a minute, minimised"
    run("xdotool", "windowmap", "--sync", window)
    run("xdotool", "windowactivate", "--sync", window)
    drew = w.minute(after=time.time() - 50)
    assert drew > 0, "it never drew again"
    meter(w)


def meter(w):
    """The frame meter shown, or put away again."""
    w.key("ctrl+k")
    w.type("frame times")
    w.key("Return")
    time.sleep(1)


def closed_and_opened(w):
    """Closed by the window manager and started again: the deck, and the window where it stood."""
    run("xdotool", "windowmove", "--sync", w.window(), 111, 88)
    time.sleep(1)
    was, held = w.place_of(), w.cards()
    w.key("ctrl+s")
    name = w.shown("Deck name", "entry").text()
    w.close()
    w.start()
    w.holds(held)
    assert w.shown("Deck name", "entry").text() == name
    wait(f"the window at {was} (it is at {w.place_of()})", lambda: w.place_of() == was, 5)


def second_start(w):
    """Started while it is open (B1125): its window comes up from the taskbar, from behind another and as it fills the screen."""
    ours, room = w.window(), w.out / "a file"
    active = lambda: subprocess.run(["xdotool", "getactivewindow"], capture_output=True, text=True).stdout.strip()
    # The last of them is the one on top.
    top = lambda: int(run("xprop", "-root", "_NET_CLIENT_LIST_STACKING").split()[-1], 16)
    room.write_text("made up")
    other = subprocess.Popen([sys.executable, __file__, "--out", w.out, "--hands", room])
    try:
        files = wait("the other window", lambda: window_of(other.pid))
        for how in ["minimised", "behind", "filling the screen"]:
            if how == "filling the screen":
                w.front()
                w.key("F11")
                wait("the whole screen", lambda: w.place_of() == (0, 0, *ROOM))
            if how == "minimised":
                run("xdotool", "windowminimize", "--sync", ours)
                wait("it is put away", lambda: w.window() is None)
            run("xdotool", "windowactivate", "--sync", files)
            wait("another window in front", lambda: active() == files and top() == int(files))
            began = time.monotonic()
            said = w.again()
            assert "already open, and its window shown" in said, f"{how}: {said!r}"
            assert time.monotonic() - began < 6, f"{how}: it left after {time.monotonic() - began:.1f} s"
            wait(f"the window in front, {how}", lambda: active() == ours and top() == int(ours), 5)
            w.picture(f"second-start-{how.split()[0]}")
        w.key("F11")
        wait("the window as it was", lambda: w.place_of() != (0, 0, *ROOM))
    finally:
        other.kill()
        other.wait()
    w.shown("Deck name", "entry")


def backups(w):
    """Settings at its backups, by the presses a person makes: only one of its sections is open at a time."""
    w.key("ctrl+comma")
    w.shown("Data & offline")
    if not w.find("Backups & restore", "toggle button"):
        w.press("Data & offline")
    if not w.find("Back up now", "push button"):
        w.press(w.shown("Backups & restore", "toggle button"))
    w.shown("Back up now", "push button")


def backed_up(w):
    """A backup made by hand, the deck changed and saved, and the backup put back: the deck is as it was."""
    kept = lambda: [one for one in w.data.glob("backups/*.nmtbackup") if one.stat().st_size]
    w.key("Escape")
    held, before = w.cards(), len(kept())
    backups(w)
    w.press("Back up now")
    wait("one backup more", lambda: len(kept()) > before, 60)
    w.shown("Back up now", "push button")
    w.key("ctrl+1")
    w.press(w.shown("Made-up Abacus(,.*)?", "list item"), 3)
    w.holds(held + 1)
    w.key("Escape")
    w.key("ctrl+s")
    w.shown("Saved", "push button")
    backups(w)
    row = w.shown("Restore", "push button")
    w.press(row)
    w.shown("Restore a backup")
    # The newest is the first in the dialog, whose own word it is and not the row's behind it.
    own = lambda: sorted((t for t in w.find("Restore", "push button") if t.box != row.box), key=lambda t: t.box[1])
    w.press(wait("a backup to put back", own)[0])
    w.shown("Restored .* decks? from .*", seconds=60)
    w.close()
    w.start()
    w.holds(held)


def input_method(w):
    """Korean made by an input method, in the middle of a field, and the keys plain again where no field has them."""
    if not shutil.which("ibus-daemon"):
        raise AssertionError("ibus and ibus-hangul are not here")
    w.close()
    run("gsettings", "set", "org.freedesktop.ibus.engine.hangul", "initial-input-mode", "hangul")
    method = subprocess.Popen(["ibus-daemon", "--xim", "--panel=disable"], stdout=w.log, stderr=w.log)
    try:
        wait("ibus", lambda: subprocess.run(["ibus", "engine", "xkb:us::eng"], capture_output=True).returncode == 0, 20)
        w.start(more={"XMODIFIERS": "@im=ibus"})
        w.key("ctrl+f")
        w.type("ab")
        run("ibus", "engine", "hangul")
        w.key("Left")
        w.key("g", "k", "s")
        # Half a word is drawn and is not the field's.
        w.picture("made")
        w.reads("Search 60 cards", "ab")
        w.key("r", "m", "f", "space")
        wait("\ud55c\uae00 made", lambda: "\ud55c\uae00 " in (w.shown("Search 60 cards", "entry").text() or ""))
        w.key("ctrl+a", "BackSpace")
        # Half a word begun in the search and another field pressed: it goes with neither, and the next is made there alone.
        w.key("r", "k")
        w.press(w.shown("Deck name", "entry"))
        w.key("g", "k", "space")
        wait("\ud558 made in the name", lambda: "\ud558" in (w.shown("Deck name", "entry").text() or ""))
        for field in ["Deck name", "Search 60 cards"]:
            assert "\uac00" not in (w.shown(field, "entry").text() or ""), f"half a word went to {field}"
        w.key("Escape")
        was = w.cards()
        w.key("Escape", "ctrl+7")
        w.shown("Duel", "frame")
        w.key("ctrl+1")
        w.holds(was)
    finally:
        method.terminate()
        method.wait(10)


STEPS = [
    first_start,
    by_mouse,
    by_keys,
    dragged,
    undone,
    saved,
    exported,
    dropped,
    copied,
    another_language,
    dead_key,
    lost_in_a_drag,
    immersive,
    zen,
    a_duel,
    settings,
    resized,
    narrow,
    left_alone,
    closed_and_opened,
    second_start,
    backed_up,
    input_method,
]


def reader_on(reads=True):
    """A screen reader said to be on, so that what it reads is there; or to be off again."""
    import gi

    gi.require_version("Atspi", "2.0")
    from gi.repository import Gio, GLib

    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    for name in ["IsEnabled", "ScreenReaderEnabled"]:
        on = GLib.Variant("(ssv)", ("org.a11y.Status", name, GLib.Variant("b", reads)))
        bus.call_sync("org.a11y.Bus", "/org/a11y/bus", "org.freedesktop.DBus.Properties", "Set", on, None, 0, -1, None)


def walk(out, only):
    reader_on()
    w, failed = Walk(out), []
    for n, step in enumerate(STEPS, 1):
        name = step.__name__.replace("_", "-")
        if only and name not in only and step is not first_start:
            continue
        began = time.monotonic()
        try:
            step(w)
            nameless = [t.box for t in w.things() if t.role == "entry" and not t.name]
            assert not nameless, f"a field with no name for a screen reader at {nameless}"
            print(f"ok    {n:2} {name} ({time.monotonic() - began:.1f} s): {step.__doc__.splitlines()[0]}", flush=True)
        except Exception as why:  # noqa: BLE001 the walk goes on, and says all it met
            failed.append(name)
            print(f"FAIL  {n:2} {name}: {why}", flush=True)
            (out / f"{name}-why.txt").write_text(traceback.format_exc())
            try:
                w.words(f"{name}-shown")
            except Exception:  # noqa: BLE001 there may be no window to read
                pass
            w.layout("us", "-variant", "")
            w.key("Escape", "Escape")
            if w.app is None or w.app.poll() is not None:
                print("the program is gone, and the walk ends here", flush=True)
                break
        w.picture(f"{n:02}-{name}")
    if w.app and w.app.poll() is None:
        w.app.terminate()
        w.app.wait(20)
    print(f"{len(failed)} of {len(STEPS)} steps failed: {', '.join(failed)}" if failed else "the walk is whole")
    return 1 if failed else 0


def held(out, inside):
    """`inside` run on a screen, a bus and a home of its own, all put away after it."""
    if out.exists() and any(out.iterdir()):
        sys.exit(f"{out} is not empty")
    for folder in ["home", "run"]:
        (out / folder).mkdir(parents=True, mode=0o700)
    display = f":{90 + os.getpid() % 9}"
    # A home, a run folder and a bus of its own: nothing of whoever runs it is read or written.
    env = {k: v for k, v in os.environ.items() if not k.startswith(("XDG_", "DBUS_", "WAYLAND"))}
    env |= dict(DISPLAY=display, HOME=str(out / "home"), XDG_RUNTIME_DIR=str(out / "run"), LANG="C.UTF-8")
    env |= dict(XDG_CURRENT_DESKTOP="GTK", GTK_USE_PORTAL="0", NO_AT_BRIDGE="0")
    quiet = dict(env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    size = f"{ROOM[0]}x{ROOM[1]}x24"
    behind = [subprocess.Popen(["Xvfb", display, "-ac", "-screen", "0", size], **quiet)]
    try:
        time.sleep(1.5)
        behind.append(subprocess.Popen(["openbox"], **quiet))
        time.sleep(1)
        bus = open(out / "bus.txt", "wb")
        return subprocess.run(["dbus-run-session", "--", *map(str, inside)], env=env, stderr=bus).returncode
    finally:
        for one in reversed(behind):
            one.send_signal(signal.SIGTERM)



def main():
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--out", required=True, type=lambda p: pathlib.Path(p).resolve())
    ask.add_argument("--only", default="", help="the steps to walk, by name, after the first")
    ask.add_argument("--hands", help=argparse.SUPPRESS)
    ask.add_argument("--inside", action="store_true", help=argparse.SUPPRESS)
    said = ask.parse_args()
    if said.hands:
        return hands(said.hands)
    if said.inside:
        return walk(said.out, [s for s in said.only.split(",") if s])
    return held(said.out, [sys.executable, __file__, "--out", said.out, "--only", said.only, "--inside"])


if __name__ == "__main__":
    sys.exit(main())
