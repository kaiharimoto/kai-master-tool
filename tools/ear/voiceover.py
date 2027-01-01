"""Keys pressed on a Mac, and what VoiceOver says of each, read off the panel it writes its words in: `hear.Ear` there.

Nobody's leave is asked for or made up: the shell of GitHub's machine may press keys and photograph the screen as GitHub sets it up,
and VoiceOver is started as a person starts it. Its panel is at the foot of the screen (captions.swift); a picture of each step is
kept beside the words, since a panel that is not where it is looked for is to be seen and not guessed at.
"""
import os
import pathlib
import re
import subprocess
import time

CODES = {
    "Tab": 48, "Return": 36, "Escape": 53, "space": 49, "Delete": 117, "Left": 123, "Right": 124, "Down": 125, "Up": 126, "F1": 122, "F11": 103,
    "slashkey": 44,
}
# A letter by its place on an American keyboard, as a hand presses it: `keystroke` made letters that no field of the app was given, under
# VoiceOver, though it was given the same ones with Command held (run 53028044980).
LETTERS = dict(zip("asdfghjklzxcvbnmqwertyuiop1234567890-,./? ".replace("?", ""),
                   (0, 1, 2, 3, 5, 4, 38, 40, 37, 6, 7, 8, 9, 11, 45, 46, 12, 13, 14, 15, 17, 16, 32, 34, 31, 35, 18, 19, 20, 21, 23, 22, 26,
                    28, 25, 29, 27, 43, 47, 44, 49), strict=True))
HELD = {"ctrl": "command down", "shift": "shift down", "alt": "option down"}
SIGNS = {"slash": "/", "comma": ","}
# "Leaving Setup. Entering dialog. Later, button": where it goes is not the name of what it comes to.
ENTERS = re.compile(r"(?<=\.) (?=Entering )|(?<=dialog\.) ")


def tell(words):
    subprocess.run(["osascript", "-e", f'tell application "System Events" to {words}'], check=True, timeout=30)


def press(chord):
    *held, key = chord.split("+")
    using = f" using {{{', '.join(HELD[name] for name in held)}}}" if held else ""
    sign = SIGNS.get(key, key)
    tell((f"key code {CODES[key]}" if key in CODES else f'keystroke "{sign}"') + using)


class Ear:
    def __init__(self, out):
        self.out, self.step, self.last = pathlib.Path(out) / "pictures", 0, ""
        self.out.mkdir(parents=True, exist_ok=True)
        self.reads = os.environ["EAR_CAPTIONS"]

    def panel(self):
        """What VoiceOver's panel says now, and nothing while it is not up."""
        whole = self.out / f"{self.step:03}.png"
        subprocess.run(["screencapture", "-x", str(whole)], check=True, timeout=60)
        said = subprocess.run([self.reads, str(whole)], capture_output=True, text=True).stdout.strip()
        return re.sub(r"^[Xx\u00d7] ", "", said)

    def new(self, quiet=1.2, most=8.0):
        """What it says from here until the panel has said the same for a moment: one thing after another stands in it."""
        began, since, got = time.time(), time.time(), []
        self.step += 1
        while time.time() - since < quiet and time.time() - began < most:
            now = self.panel()
            if now == self.last:
                continue
            self.last, since = now, time.time()
            # A hint of its own, a while after it has said everything of a thing.
            if now and "You are currently" not in now:
                got += [("says", words) for words in ENTERS.split(now) if words]
        return got

    def does(self, step):
        if step.startswith("="):
            for letter in step[1:]:
                code = LETTERS.get(letter.lower())
                if code is None:
                    tell(f'keystroke "{letter}"')
                else:
                    tell(f"key code {code}" + (" using {shift down}" if letter.isupper() else ""))
        elif step.startswith("."):
            time.sleep(float(step[1:]))
        elif step == "front":
            # Which program has the keys, as the system says it: the window may fill the screen and another have them.
            name = subprocess.run(["osascript", "-e", 'tell application "System Events" to name of first process whose frontmost is true'],
                                  capture_output=True, text=True, timeout=30).stdout.strip()
            return [("says", f"({name} has the keys)")] + self.new()
        elif step.startswith("~"):
            tell(f'keystroke "{step[1:]}"')
        else:
            press(step)
        return self.new()
