#!/usr/bin/env python3
"""Whether TalkBack says anything at the app's first page (B1196), on an emulator whose image has it.

    talks.py --apk <apk> [--kotlin <apk>] <out-folder>      on the emulator `adb` reaches, and on nothing else

What a service is told of the page is `versions.py`'s to ask. This asks the last of it: whether something is spoken. Nobody listens here,
so Android is asked: it writes down each sound that begins, and whose it is, and a voice's is the speaking engine's. Android's own settings
are opened first, with the same questions: where TalkBack says nothing there either, the emulator has no voice, and the app is not judged.
Where TalkBack stands is seen by its green frame, which Settings has to show too. The finger is the emulator's own, below Android: a swipe of
`input`'s goes past TalkBack to the app, and opened a card there (run 51886476354). What it says is kept where TalkBack writes it in the log.
The Kotlin app is asked the same beside it, and held against nobody. An image without TalkBack is said, and ends red: Android 14's has none.

Last, words read aloud on a phone where no voice will start: the emulator's speaking engine is turned off, and on again after. The duel's table
is asked two things, and its answers are to be read: Android is asked for a voice both times, where the app once kept the dead one and waited
for it from then on (B1637). Talk mode waits on the same, but an emulator has no language to hear in (run 53053447932), so it is not asked.
"""

import argparse
import os
import re
import sys

import day
from day import Gone
from versions import Device

READER = "com.google.android.marvin.talkback"
SERVICE = f"{READER}/com.google.android.marvin.talkback.TalkBackService"
VOICE = "com.google.android.tts"


def begun(said, uid):
    """What `dumpsys audio` has of the sounds that began: of each of `uid`'s players, how often."""
    players = set(re.findall(r"new player piid:(\d+) uid/pid:%s/" % uid, said))
    return [line.strip() for line in said.splitlines() for of in re.findall(r"piid:(\d+) .*event:started", line) if of in players]


def framed(raw):
    """Where TalkBack's green frame stands in a `screencap`: left, top, right and bottom, or nothing. Its sides are long: a card's green is not."""
    wide, high = int.from_bytes(raw[:4], "little"), int.from_bytes(raw[4:8], "little")
    head = len(raw) - wide * high * 4
    if not wide or head < 0:
        return None
    rows, edges = [], []
    for y in range(high):
        row = raw[head + y * wide * 4:head + (y + 1) * wide * 4]
        # The longest run of its green in this row.
        best, run = (0, 0), 0
        reds, greens, blues = row[0::4], row[1::4], row[2::4]
        if 194 <= max(greens):
            for x in range(wide):
                run = run + 1 if 88 <= reds[x] <= 112 and 182 <= greens[x] <= 204 and 46 <= blues[x] <= 70 else 0
                best = max(best, (run, x))
        if best[0] >= 60:
            rows.append(y)
            edges.append((best[1] - best[0] + 1, best[1]))
    if not rows or rows[-1] - rows[0] < 20:
        return None
    return min(l for l, _ in edges), rows[0], max(r for _, r in edges), rows[-1]


class Speaking(Device):
    """The emulator, with what the app says of its microphone and its voice."""

    tags = [*Device.tags, "NeueVoice"]
    changed = (*Device.changed, ("secure", "stylus_handwriting_enabled"))

    def made_ready(self, out, apk):
        super().made_ready(out, apk)
        # Android 16's keyboard laid its lesson on writing by hand over the page, and took a tap meant for the app (run 53063870856).
        self.shell("settings put secure stylus_handwriting_enabled 0")


class Talks(day.Day):
    def __init__(self, phone, out, kotlin):
        super().__init__(phone, out, 1, False)
        self.voice, self.kotlin = None, kotlin

    def spoken(self, name):
        said = self.phone.shell("dumpsys audio")
        with open(os.path.join(self.out, f"{name}-audio.txt"), "w", encoding="utf-8") as to:
            to.write(said)
        return begun(said, self.voice)

    def speaks(self, name, does, seconds):
        """The sounds of the voice that began while `does` was done, and for `seconds` after."""
        before = self.spoken(f"{name}-before")
        does()
        self.phone.wait(seconds)
        self.phone.picture(name)
        # TalkBack takes its frame away for a moment as the page is drawn again: the picture had it, and the look after it not.
        for look in range(3):
            self.phone.wait(look)
            frame = framed(self.phone.adb("exec-out", "screencap", text=False))
            if frame:
                break
        new = [line for line in self.spoken(name) if line not in before]
        self.note(f"- {name}: the voice began {len(new)} times, and TalkBack's frame is {'at ' + ','.join(map(str, frame)) if frame else 'nowhere'}")
        return len(new), frame

    def next(self):
        """A finger drawn quickly to the right, which is TalkBack's word for the next thing."""
        wide, high = map(int, re.findall(r"(\d+)x(\d+)", self.phone.shell("wm size"))[-1])
        for n in range(7):
            self.phone.adb("emu", "event", "mouse", str(wide // 4 + wide * n // 12), str(high // 2), "0", "1" if n < 6 else "0")

    def app(self, name, opens, ours):
        """An app's first page and the three things after it."""
        held = self.held if ours else lambda right, words: self.note(f"- the Kotlin app: {'yes' if right else 'no'}: {words}")
        first, frame = self.speaks(f"{name}-first-page", opens, 20)
        held(first > 0, f"at the app's first page the voice began {first} times")
        # Said and not held: on Android 15 and 16 it is there at one start and not at the next, on the Kotlin app's page as on this one.
        self.note(f"- {name}: TalkBack's frame {'stands on it' if frame else 'is not seen before the first swipe'}")
        for n in range(1, 4):
            more, at = self.speaks(f"{name}-next-{n}", self.next, 8)
            held(more > 0 and bool(at) and at != frame, f"at the next thing, {n}, it began {more} times, and TalkBack {'went on' if at != frame else 'stands where it did'}")
            frame = at

    def lives(self):
        try:
            self.is_read()
        finally:
            self.step("read aloud with no voice", self.has_no_voice)

    def has_no_voice(self):
        phone = self.phone
        phone.shell(f"pm disable-user --user 0 {VOICE}")
        try:
            others = phone.shell("cmd package query-services --brief -a android.intent.action.TTS_SERVICE")
            if "/" in others:
                raise Gone(f"another voice stands in for the one turned off, so nothing can be said of a phone without one: {others.strip()[:200]}")
            phone.shell(f"am force-stop {phone.pkg}")
            phone.begins()
            # A duel in play, as the day's: and no reader of the screen listens, or the app would leave the words to it.
            self.duels(1)
            phone.more("duel")
            phone.named("duel:table")
            phone.tap("duel:bar:table", 2)
            phone.tap("menu:dueltable:speak")
            for n, words in enumerate(("deck?", "gy?"), 1):
                phone.tap("duel:bar:command")
                phone.types(words)
                phone.wait(1)
                since = phone.mark()
                phone.enter()
                told = phone.says("NeueVoice", r"^the phone's voice did not start", since, 20)
                phone.picture(f"5-no-voice-{n}")
                self.held(told, f"with no voice, answer {n}: Android is asked for one, and the app hears that there is none" if told else
                          f"with no voice, answer {n}: nobody asked for the voice")
                if phone.stands("duel:spot:shut", 2):
                    phone.tap("duel:spot:shut")
                    if phone.stands("duel:spot:shut", 1):
                        raise Gone("the box of commands does not shut: something else took the tap")
        finally:
            phone.shell(f"pm enable {VOICE}")
            phone.shell(f"am force-stop {phone.pkg}")

    def is_read(self):
        phone = self.phone
        found = [name for name in (READER, VOICE) if f"package:{name}\n" in phone.shell("pm list packages") + "\n"]
        if READER not in found or VOICE not in found:
            raise Gone(f"this image has no TalkBack with a voice: of the two it has {found or 'neither'}")
        self.voice = re.search(r"userId=(\d+)|appId=(\d+)", phone.shell(f"dumpsys package {VOICE}"))
        self.voice = next(filter(None, self.voice.groups()))
        version = re.search(r"versionName=(\S+)", phone.shell(f"dumpsys package {READER}"))
        self.note(f"- TalkBack {version[1] if version else 'of an unknown version'}")
        phone.begins()
        phone.shell(f"am force-stop {phone.pkg}")
        phone.shell(f"pm grant {READER} android.permission.POST_NOTIFICATIONS")
        phone.shell("setprop log.tag.talkback VERBOSE; setprop log.tag.TalkBack VERBOSE")
        services = phone.shell("settings get secure enabled_accessibility_services").strip()
        try:
            self.speaks("0-turned-on", lambda: phone.shell(
                f"settings put secure enabled_accessibility_services {SERVICE}; settings put secure accessibility_enabled 1; "
                "settings put secure touch_exploration_enabled 1"), 25)
            self.held("TalkBack" in phone.shell("dumpsys accessibility"), "TalkBack is turned on")
            # Its own first pages may stand over whatever comes: they are left.
            phone.shell("input keyevent KEYCODE_HOME")
            phone.wait(5)
            settings, frame = self.speaks("1-settings", lambda: phone.shell("am start -a android.settings.SETTINGS"), 15)
            if not settings or not frame:
                raise Gone("TalkBack says nothing of Android's own settings either, or shows no frame there: the app is not judged")
            more, then = self.speaks("2-settings-next", self.next, 8)
            if not more or not then or then == frame:
                raise Gone("the finger does not reach TalkBack in Android's own settings either: the app is not judged")
            self.app("3", phone.front, True)
            self.held(phone.in_front(), "the app is what the person looks at")
            if self.kotlin:
                phone.without_a_network(self.beside)
        finally:
            if services in ("", "null"):
                phone.shell("settings delete secure enabled_accessibility_services; settings put secure accessibility_enabled 0")
            else:
                phone.shell(f"settings put secure enabled_accessibility_services '{services}'")
            phone.shell("settings put secure touch_exploration_enabled 0; setprop log.tag.talkback ''; setprop log.tag.TalkBack ''")

    def beside(self):
        phone, app = self.phone, "com.kaiharimoto.mastertool"
        phone.shell("input keyevent KEYCODE_HOME")
        put = phone.adb("install", "-r", "-g", self.kotlin, seconds=300)
        if "Success" not in put:
            self.note(f"- the Kotlin app did not install: {put.strip()[-200:]}")
            return
        self.app("4-kotlin", lambda: phone.shell(f"monkey -p {app} -c android.intent.category.LAUNCHER 1"), False)
        phone.shell(f"am force-stop {app}")


def main():
    asked = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    asked.add_argument("out")
    asked.add_argument("--apk", required=True)
    asked.add_argument("--kotlin")
    given = asked.parse_args()
    day.emulator_or_nothing()
    right = day.walks(given.out, 2, lambda: Speaking(given.out, given.apk), lambda phone: Talks(phone, given.out, given.kotlin),
                      lambda phone: f"## TalkBack on Android {phone.shell('getprop ro.build.version.release').strip()} (API {phone.api})\n",
                      lambda walk: not walk.failed)
    sys.exit(0 if right else 1)


if __name__ == "__main__":
    main()
