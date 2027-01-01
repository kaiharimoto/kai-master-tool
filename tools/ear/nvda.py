"""Keys pressed as Windows presses them, and what NVDA says of each, read out of its own log: `hear.Ear` on Windows.

NVDA writes `Speaking [...]` for whatever it says, at its level for input and output, whether or not a voice is there to say it.
"""
import ast
import ctypes
import os
import pathlib
import re
import time

LETTER, UP, FAR = 4, 2, 1
KEYS = {
    "Tab": 0x09, "Return": 0x0D, "Escape": 0x1B, "space": 0x20, "Home": 0x24, "End": 0x23, "Left": 0x25, "Up": 0x26, "Right": 0x27,
    "Down": 0x28, "Insert": 0x2D, "Delete": 0x2E, "F1": 0x70, "ctrl": 0x11, "shift": 0x10, "alt": 0x12, "comma": 0xBC, "slash": 0xBF,
}


class Key(ctypes.Structure):
    _fields_ = [("vk", ctypes.c_ushort), ("scan", ctypes.c_ushort), ("flags", ctypes.c_uint32), ("time", ctypes.c_uint32),
                ("extra", ctypes.c_size_t)]


class Mouse(ctypes.Structure):
    _fields_ = [("dx", ctypes.c_long), ("dy", ctypes.c_long), ("data", ctypes.c_uint32), ("flags", ctypes.c_uint32),
                ("time", ctypes.c_uint32), ("extra", ctypes.c_size_t)]


class Either(ctypes.Union):
    # The mouse's is the larger, and Windows counts the whole.
    _fields_ = [("key", Key), ("mouse", Mouse)]


class Input(ctypes.Structure):
    _fields_ = [("type", ctypes.c_uint32), ("of", Either)]


def send(vk=0, scan=0, flags=0):
    one = Input(1, Either(key=Key(vk, scan, flags, 0, 0)))
    if ctypes.windll.user32.SendInput(1, ctypes.byref(one), ctypes.sizeof(Input)) != 1:
        raise OSError("SendInput was refused")


def down(name, up):
    vk = KEYS.get(name) or ord(name.upper())
    far = FAR if 0x21 <= vk <= 0x2E else 0
    send(vk, ctypes.windll.user32.MapVirtualKeyW(vk, 0), far | (UP if up else 0))


def press(chord):
    names = chord.split("+")
    for name in names:
        down(name, False)
    for name in reversed(names):
        down(name, True)


def write(words):
    for letter in words:
        send(scan=ord(letter), flags=LETTER)
        send(scan=ord(letter), flags=LETTER | UP)
        time.sleep(0.12)


# What is no word in a line of NVDA's: a change of language or pitch, the end of an utterance.
COMMAND = re.compile(r"\b[A-Z]\w*(?:Command|Speech) ?\((?:[^()'\"]|'[^']*'|\"[^\"]*\")*\)")


def spoken(line):
    """The words of one `Speaking [...]` line, or none."""
    if not line.startswith("Speaking ["):
        return []
    words, at = [], len("Speaking [")
    # A name may have brackets and commas of its own, so each string is read whole and what is between them is passed over.
    while at < len(line):
        if line[at] in "'\"":
            quote, end = line[at], at + 1
            while end < len(line) and line[end] != quote:
                end += 2 if line[end] == "\\" else 1
            words.append(ast.literal_eval(line[at:end + 1]))
            at = end + 1
        else:
            command = COMMAND.match(line, at)
            at = command.end() if command else at + 1
    return [word.strip() for word in words if len(word.strip()) > 1]


class Ear:
    def __init__(self, out):
        self.log = pathlib.Path(out) / "nvda.log"
        self.at = self.log.stat().st_size if self.log.exists() else 0

    def new(self, quiet=1.2, most=10.0):
        began, last, got = time.time(), time.time(), []
        while time.time() - last < quiet and time.time() - began < most:
            time.sleep(0.05)
            if not self.log.exists():
                continue
            with open(self.log, "rb") as log:
                log.seek(self.at)
                come = log.read()
            whole = come[: come.rfind(b"\n") + 1]
            if whole:
                self.at += len(whole)
                said = [w for line in whole.decode("utf-8", "replace").splitlines() for w in spoken(line.rstrip("\r"))]
                got += [("says", words) for words in said]
                if said:
                    last = time.time()
        return got

    def does(self, step):
        if step.startswith("="):
            write(step[1:])
        elif step.startswith("."):
            time.sleep(float(step[1:]))
        else:
            press(step)
        return self.new()


if __name__ == "__main__":
    # Its own words, held to a line of each kind NVDA writes.
    assert spoken("Speaking [LangChangeCommand ('en_US'), 'Made-up Kettle', 'button']") == ["Made-up Kettle", "button"]
    assert spoken("Speaking [\"Ai's panel (open), here\", CancellableSpeech (still valid)]") == ["Ai's panel (open), here"]
    assert spoken("Speaking ['a']") == [] and spoken("Input: kb:tab") == []
    print("as NVDA writes it", os.name)
