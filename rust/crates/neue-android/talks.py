#!/usr/bin/env python3
"""Whether TalkBack says anything at the app's first page (B1196), on an emulator whose image has it.

    talks.py --apk <apk> <out-folder>      on the emulator `adb` reaches, and on nothing else

What a service is told of the page is `versions.py`'s to ask. This asks the last of it: whether something is spoken. Nobody listens here,
so Android is asked: it writes down each sound that begins, and whose it is, and a voice's is the speaking engine's. Android's own settings
are opened first, with the same questions: where TalkBack says nothing there either, the emulator has no voice, and the app is not judged.
What it says is not heard, only that it speaks; the pictures show which thing it stands on. An image without TalkBack is said, and ends red.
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


class Talks(day.Day):
    def __init__(self, phone, out):
        super().__init__(phone, out, 1, False)
        self.voice = None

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
        new = [line for line in self.spoken(name) if line not in before]
        self.note(f"- {name}: the voice began {len(new)} times{': ' + new[0][:160] if new else ''}")
        return len(new)

    def next(self):
        """A finger drawn to the right, which is TalkBack's word for the next thing."""
        wide, high = map(int, re.findall(r"(\d+)x(\d+)", self.phone.shell("wm size"))[-1])
        self.phone.swipe(wide // 4, high // 2, wide * 3 // 4, high // 2, 90)

    def lives(self):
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
        services = phone.shell("settings get secure enabled_accessibility_services").strip()
        try:
            self.speaks("0-turned-on", lambda: phone.shell(
                f"settings put secure enabled_accessibility_services {SERVICE}; settings put secure accessibility_enabled 1; "
                "settings put secure touch_exploration_enabled 1"), 25)
            self.held("TalkBack" in phone.shell("dumpsys accessibility"), "TalkBack is turned on")
            # Its own first pages may stand over whatever comes: they are left.
            phone.home()
            phone.wait(5)
            settings = self.speaks("1-settings", lambda: phone.shell("am start -a android.settings.SETTINGS"), 15)
            settings += self.speaks("2-settings-next", self.next, 8)
            if not settings:
                raise Gone("TalkBack says nothing of Android's own settings either: this emulator has no voice, and the app is not judged")
            first = self.speaks("3-first-page", phone.front, 20)
            self.held(phone.in_front(), "the app is what the person looks at")
            self.held(first > 0, f"at the app's first page the voice began {first} times")
            for n in range(3):
                more = self.speaks(f"4-next-{n + 1}", self.next, 8)
                self.held(more > 0, f"at the next thing, {n + 1}, it began {more} times")
        finally:
            if services in ("", "null"):
                phone.shell("settings delete secure enabled_accessibility_services; settings put secure accessibility_enabled 0")
            else:
                phone.shell(f"settings put secure enabled_accessibility_services '{services}'")
            phone.shell("settings put secure touch_exploration_enabled 0")


def main():
    asked = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    asked.add_argument("out")
    asked.add_argument("--apk", required=True)
    given = asked.parse_args()
    day.emulator_or_nothing()
    right = day.walks(given.out, 2, lambda: Device(given.out, given.apk), lambda phone: Talks(phone, given.out),
                      lambda phone: f"## TalkBack on Android {phone.shell('getprop ro.build.version.release').strip()} (API {phone.api})\n",
                      lambda walk: not walk.failed)
    sys.exit(0 if right else 1)


if __name__ == "__main__":
    main()
