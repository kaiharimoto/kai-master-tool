#!/usr/bin/env python3
"""Takes on Android, recorded by a finger and looked at frame by frame (docs/present/RECORDING.md).

    takes.py --apk <apk> <out-folder>            on the emulator `adb` reaches, and on nothing else; Android 12 or later
    takes.py --look <video.mp4> <take.json>      at a video that is there already: what the looking says of it

Four takes of a made-up presentation, each slide a colour of its own and the camera in its corner:
  one    about 20 seconds with camera and microphone, the slide changed twice, the phone's microphone turned off for a while and on again
  away   the app put away for ten seconds in the middle, which ends the take and keeps it
  beats  over a minute, the camera's picture and the microphone's sound made up by the app: a flash and a click at one moment every two
         seconds, and how far apart they are in the video at its beginning and at its end
  full   refused with too little room; then begun with enough, and the room taken while it records, which ends it and keeps it
Each is rendered (the first is played too, in a player over the app), and its video held to what the take says: as long as it, each slide at its moment, the camera moving in its zone and
nowhere else, and the sound still where the microphone was off.

It needs ffmpeg and ffprobe on this computer. What could not be tried is said, and is no yes: it ends red with it.
"""

import argparse
import base64
import json
import math
import os
import re
import subprocess
import sys
import time

import day
from day import Gone
from versions import Device

SLIDES = ((200, 40, 40), (30, 150, 70), (40, 70, 200))
# The camera's zone, bottom right, inside its edge: in parts of the picture (`webcam_layout.zone`).
ZONE = (0.76, 0.76, 0.20, 0.18)
# Where only the slide's own colour is.
PAPER = (0.03, 0.05, 0.40, 0.30)
LATE = 0.25  # seconds a slide may be from its moment: the take is drawn thirty times a second, and the log has milliseconds
COUNTED_IN = 3.3  # seconds from Record, which is a take's `startedAt`, to the first of its own clock: three are counted, and the devices open
FILLER = "/data/local/tmp/neue-filler"
STORE = "files/neue-rs-preview/present"


def presentation(name):
    slide = lambda n, rgb: {"id": f"s{n}", "title": f"Slide {n}", "background": {"color": "#%02x%02x%02x" % rgb},
                            "transition": {"kind": "NONE"}, "elements": []}
    return {"id": name, "name": f"Made-up {name}", "webcam": {"enabled": True, "preset": "BOTTOM_RIGHT"},
            "slides": [slide(n + 1, rgb) for n, rgb in enumerate(SLIDES)]}


# The looking.


def run(*words):
    done = subprocess.run(words, capture_output=True, timeout=600)
    if done.returncode:
        raise Gone(f"{words[0]}: {done.stderr.decode('utf-8', 'replace').strip()[-300:]}")
    return done.stdout


def pixels(video, part, size):
    """Of every frame, `part` of it brought down to `size` by `size` pixels, as red, green and blue."""
    x, y, w, h = part
    cut = f"crop=iw*{w}:ih*{h}:iw*{x}:ih*{y},scale={size}:{size}:flags=area,format=rgb24"
    raw = run("ffmpeg", "-v", "error", "-i", video, "-an", "-vf", cut, "-fps_mode", "passthrough", "-f", "rawvideo", "-")
    step = size * size * 3
    return [raw[at:at + step] for at in range(0, len(raw) - step + 1, step)]


def nearest(rgb):
    far = [sum((a - b) ** 2 for a, b in zip(rgb, slide)) for slide in SLIDES]
    best = min(range(len(SLIDES)), key=far.__getitem__)
    return best if far[best] < 3 * 40 ** 2 else None


def loudness(video):
    """How far the sound goes from still in each tenth of a second."""
    raw = run("ffmpeg", "-v", "error", "-i", video, "-vn", "-ac", "1", "-ar", "16000", "-f", "s16le", "-")
    heard = memoryview(raw[:len(raw) // 2 * 2]).cast("h")
    return [max((abs(v) for v in heard[at:at + 1600]), default=0) for at in range(0, len(heard), 1600)]


def together(video, held):
    """The flash and the click of each beat, and how long after its click a flash is shown: at the beginning, and at the end."""
    frames = [sum(z) / len(z) for z in pixels(video, ZONE, 4)]
    said = json.loads(run("ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "stream=duration", "-of", "json", video))
    fps = len(frames) / float(said["streams"][0]["duration"])
    flashes = [n / fps for n in range(1, len(frames)) if frames[n] > 128 >= frames[n - 1]]
    raw = run("ffmpeg", "-v", "error", "-i", video, "-vn", "-ac", "1", "-ar", "16000", "-f", "s16le", "-")
    heard, clicks = memoryview(raw[:len(raw) // 2 * 2]).cast("h"), []
    for at, v in enumerate(heard):
        if abs(v) > 6000 and (not clicks or at / 16000 - clicks[-1] > 0.5):
            clicks.append(at / 16000)
    apart = [min((f - c for f in flashes), key=abs) for c in clicks] if flashes else []
    apart = [a for a in apart if abs(a) < 1]
    if not held(len(apart) >= 25, f"{len(flashes)} flashes and {len(clicks)} clicks, {len(apart)} of them together"):
        return
    middle = lambda some: sorted(some)[len(some) // 2] * 1000
    first, last = middle(apart[:10]), middle(apart[-10:])
    told = f"a flash is {first:.0f} ms after its click in the first ten and {last:.0f} ms in the last ten; the furthest {max(apart, key=abs) * 1000:.0f} ms"
    # A person sees lips and voice apart from about an eighth of a second; the picture may be a camera's and a video's frame late.
    held(-45 <= first <= 125 and -45 <= last <= 125, told)
    held(abs(last - first) <= 45, f"and they do not drift: {last - first:+.0f} ms over the take")


def looks(video, take, held):
    """`video` held to `take`: `held(right, words)` hears each."""
    said = json.loads(run("ffprobe", "-v", "error", "-show_entries", "stream=codec_name,width,height,nb_frames,duration", "-of", "json", video))
    streams = {s["codec_name"]: s for s in said["streams"]}
    seconds, events = take["durationMs"] / 1000, take.get("events", [])
    pictures = streams.get("h264")
    if not pictures:
        held(False, f"there is no H.264 in it: {', '.join(streams)}")
        return
    long, frames = float(pictures["duration"]), int(pictures["nb_frames"])
    held((pictures["width"], pictures["height"]) == (1920, 1080), f"it is {pictures['width']} by {pictures['height']}")
    held(abs(long - seconds) <= 0.1, f"it runs {long:.2f} s, and the take {seconds:.2f}")
    fps = frames / long
    paper = [nearest(tuple(p)) for p in pixels(video, PAPER, 1)]
    held(len(paper) == frames, f"{len(paper)} of its {frames} frames can be read, {fps:.0f} a second")
    # Each slide where the take moved to it.
    wants = [(e["at"] / 1000, e.get("slide", 0)) for e in events if e["kind"] == "GO"]
    shows = [(n / fps, slide) for n, slide in enumerate(paper) if n == 0 or slide != paper[n - 1]]
    right = [s for _, s in wants] == [s for _, s in shows] and all(abs(a - b) <= LATE for (a, _), (b, _) in zip(wants, shows))
    tell = lambda all: ", ".join(f"{'no slide' if s is None else s + 1} at {at:.2f}" for at, s in all[:8])
    held(right, f"its slides: {tell(shows)}; the take's: {tell(wants)}")
    # The camera in its zone: another thing than the slide in every frame but the first moment's, and moving.
    zone = pixels(video, ZONE, 8)
    bare = [n for n, (z, s) in enumerate(zip(zone, paper)) if s is not None and
            all(sum((z[at + c] - SLIDES[s][c]) ** 2 for c in range(3)) < 3 * 24 ** 2 for at in range(0, len(z), 3))]
    late = [n for n in bare if n > fps]
    moves = sum(1 for a, b in zip(zone, zone[1:]) if max(abs(p - q) for p, q in zip(a, b)) > 6)
    held(not late, f"the camera stands in its zone, but in {len(bare)} frames of {frames}, {len(late)} of them after the first second")
    held(moves >= long, f"and its picture changes {moves} times in {long:.0f} s")
    # The sound.
    sound = streams.get("aac")
    if not sound:
        held(False, "there is no sound in it")
        return
    held(abs(float(sound["duration"]) - seconds) <= 0.2, f"its sound runs {float(sound['duration']):.2f} s")
    loud = loudness(video)
    off = [e["at"] / 1000 for e in events if e["kind"] == "MIC_OFF"]
    on = [e["at"] / 1000 for e in events if e["kind"] == "MIC_ON"] + [seconds]
    still = [v for n, v in enumerate(loud) if any(a + 0.4 <= n / 10 <= b - 0.5 for a, b in zip(off, on))]
    # Android 16's emulator loses its microphone in most takes, from any second on (run 52941363078), and says so: nothing is asked of
    # the sound within a second of that. The clicks of the last take say whether sound gets through at all.
    failed = take.get("phonesMicrophoneFailed", [])
    rest = sorted(v for n, v in enumerate(loud)
                  if not any(a - 0.4 <= n / 10 <= b + 0.5 for a, b in zip(off, on)) and all(abs(n / 10 - at) >= 1 for at in failed))
    middle = rest[len(rest) // 2] if rest else 0
    if failed and not rest:
        held(True, f"its sound is not judged here: the phone's own driver says {len(failed)} times, all through it, that its microphone failed")
        return
    if failed:
        held(True, f"the phone's own driver says {len(failed)} times that its microphone failed: {len(rest)} of its {len(loud)} tenths of a second are away from that")
    held(middle > 0, f"there is something to hear: {middle} of 32767 in the middle of its tenths of a second")
    if off:
        held(bool(still) and max(still) * 4 <= middle, f"and where the microphone was off, {max(still, default='nothing was looked at')} at most")


# The recording.


class Takes(day.Day):
    def __init__(self, phone, out):
        super().__init__(phone, out, 1, False)
        self.untried, self.opened = 0, 0

    def skip(self, words):
        self.untried += 1
        self.note(f"- not tried: {words}")

    def white(self, when):
        """A show has colours of its own."""

    def comes_home(self):
        for _ in range(5):
            if "present:new" in self.phone.page()["boxes"]:
                return
            self.phone.back()
            self.phone.wait(2)

    def presents(self, name):
        """The show of the presentation `name`, from Present's list."""
        phone = self.phone
        self.comes_home()
        if "scroll:present:library" not in phone.page()["boxes"]:
            phone.shell("input keycombination KEYCODE_CTRL_LEFT KEYCODE_6")
            phone.wait(4)
        # A phone lies down on Present, and the list's tiles are taller than what is left of it: their Show is below the edge.
        phone.drawn_to(f"present:show:{name}", "scroll:present:library")
        self.opened = phone.mark()
        phone.tap(f"present:show:{name}", 4)

    def records(self):
        """Record, by its key, until the take runs."""
        phone = self.phone
        phone.shell("input keyevent KEYCODE_R")
        if not phone.stands("present:take:stop", 40):
            raise Gone("no take began")
        self.held(phone.says("NeueTakes", r"camera \d+ is open", self.opened, 1), "the camera is open")
        self.held(phone.says("NeueTakes", r"microphone \d+ is open", self.opened, 1), "the microphone is open")

    def next(self):
        self.phone.shell("input keyevent KEYCODE_DPAD_RIGHT")

    def take(self, name):
        """The one take of `name` as it is kept."""
        read = self.phone.shell(f"run-as {self.phone.pkg} sh -c 'cat {STORE}/{name}/takes/*/take.json'")
        try:
            return json.loads(read)
        except ValueError:
            raise Gone(f"no one take of {name} is kept: {read.strip()[:200]}") from None

    def renders(self, name, take, looked=None):
        """The take made into a video by the phone, brought here and looked at."""
        phone = self.phone
        for again in (False, True):
            since = phone.mark()
            phone.tap("present:asked:0", 2)
            phone.picture(f"{name}-renders")
            if not phone.says("NeueTakes", r"video \d+ ended: ", since, 900):
                raise Gone("the video did not end in a quarter of an hour")
            if phone.says("NeueTakes", r"video \d+ ended: [1-9]\d* pictures *$", since, 1):
                break
            with phone.lock:
                why = next(words for tag, words in phone.said[since:] if tag == "NeueTakes" and " ended: " in words)
            # Android's encoder gives up where a call to it takes seconds, as on an emulator busy after its start (run 51906512339).
            if again:
                raise Gone(f"no video, twice: {why}")
            self.note(f"- {name}: no video at the first try, and it is asked for again: {why}")
            phone.wait(20)
        phone.wait(3)
        phone.picture(f"{name}-rendered")
        letters = phone.shell(f"run-as {phone.pkg} sh -c 'base64 {STORE}/{name}/takes/*/*.mp4'", seconds=300)
        video = os.path.join(self.out, f"{name}.mp4")
        with open(video, "wb") as to:
            to.write(base64.b64decode("".join(letters.split())))
        if looked:
            looked(video)
            return
        looks(video, take, lambda right, words: self.held(right, f"{name}: {words}"))
        run("ffmpeg", "-v", "error", "-y", "-i", video, "-vf", "fps=1,scale=320:-1,tile=6x5", "-frames:v", "1", os.path.join(self.out, f"{name}-frames.png"))

    def ends_the_show(self):
        """The show left, which opens its takes. The first thing asked of the take there is Render, by its place: by its words a phone
        lying down finds those of the page under the dialog."""
        phone = self.phone
        if not phone.stands("scroll:dialog:0", 2):
            phone.back()
        if not (phone.stands("scroll:dialog:0", 15) and phone.stands("present:asked:0", 5)):
            raise Gone("the show's end does not show its take")

    def told(self, words, name, since):
        """What the app says to the person in its passing note, since `since`."""
        phone = self.phone
        phone.says("NeueAsk", f"the note says: .*{words}", since, 15)
        with phone.lock:
            notes = [said.partition("the note says: ")[2] for tag, said in phone.said[since:] if tag == "NeueAsk" and "the note says: " in said]
        right = any(words in note for note in notes)
        self.held(right, f"{name}: it says: {' / '.join(notes)[:300] or 'nothing'}" + ("" if right else f", and not \"{words}\""))

    def fails(self, take):
        """When the emulator's own sound driver said that its microphone failed, in seconds of `take`: from a second before it to its end."""
        said = self.phone.adb("logcat", "-d", "-v", "epoch", "-e", "pcm_readi.failed")
        begun = take["startedAt"] / 1000 + COUNTED_IN
        at = [round(float(line.split()[0]) - begun, 2) for line in said.splitlines() if "pcm_readi failed" in line]
        return [each for each in at if -1 <= each <= take["durationMs"] / 1000 + 1]

    def keeps(self, name, slides, *kinds):
        take = self.take(name)
        take["phonesMicrophoneFailed"] = self.fails(take)
        with open(os.path.join(self.out, f"{name}.json"), "w", encoding="utf-8") as to:
            json.dump(take, to, indent=1)
        events = take.get("events", [])
        went = [e.get("slide", 0) for e in events if e["kind"] == "GO"]
        self.held(take.get("finished", True) and went == slides, f"{name}: a take of {take['durationMs'] / 1000:.1f} s is kept, on slides {went}")
        for kind in kinds:
            self.held(any(e["kind"] == kind for e in events), f"{name}: it has {kind} in it")
        return take

    def one(self):
        phone = self.phone
        self.presents("one")
        self.records()
        phone.wait(5)
        phone.picture("one-records")
        self.next()
        phone.wait(5)
        # As the tile in the quick settings does it.
        said = phone.shell("cmd sensor_privacy enable 0 microphone").strip()
        phone.wait(4)
        phone.picture("one-microphone-off")
        phone.shell("cmd sensor_privacy disable 0 microphone")
        phone.wait(3)
        self.next()
        phone.wait(5)
        phone.tap("present:take:stop", 4)
        self.ends_the_show()
        phone.picture("one-kept")
        kinds = ("MIC_OFF", "MIC_ON")
        if said:
            self.skip(f"one: the phone's microphone turned off, which this image does not do: {said[:160]}")
            kinds = ()
        self.renders("one", self.keeps("one", [0, 1, 2], *kinds))
        self.plays("one")

    def plays(self, name):
        """Play, the first thing asked of a take that has its video: a player over the app, chosen or the only one there is."""
        phone = self.phone
        since = phone.mark()
        phone.tap("present:asked:0", 3)
        self.held(phone.says("NeueAsk", "play: the players were shown", since, 10), f"{name}: its video is handed to a player")
        shown = phone.shell("dumpsys activity activities | grep -m1 ResumedActivity").strip()
        phone.picture(f"{name}-played")
        self.held(shown != "" and phone.pkg not in shown, f"{name}: it is opened over the app: {shown[:160]}")
        phone.back()
        phone.wait(1)
        phone.front()
        phone.wait(2)

    def out_of_sight(self, take):
        """When Android put the app away in `take`, when it had let go of the camera and the microphone, and when it was back: in seconds of the
        take, by the phone's own clock. A slow emulator took over three seconds to put it away (run 52974654735), which no wait here knows of."""
        begun, when = take["startedAt"] / 1000 + COUNTED_IN, {"stopped": [], "let go of": [], "started": []}
        for line in self.phone.adb("logcat", "-d", "-v", "epoch", "-s", "NeueLife:I", "NeueTakes:I").splitlines():
            for what, at in when.items():
                if re.search(rf"ms (\d+ was )?{what}\b", line):
                    at.append(float(line.split()[0]) - begun)
        away = min((at for at in when["stopped"] if at > 0), default=math.inf)
        back = min((at for at in when["started"] if at > away), default=math.inf)
        return away, max((at for at in when["let go of"] if away - 1 < at < back), default=math.inf), back

    def goes_away(self):
        phone = self.phone
        self.presents("away")
        self.records()
        phone.wait(4)
        self.next()
        phone.wait(4)
        since = phone.mark()
        phone.home()
        phone.wait(10)
        self.held(phone.says("NeueTakes", r"\d+ was let go of", since, 1), "away: the camera and the microphone are let go of out of sight")
        phone.front()
        phone.wait(2)
        phone.picture("away-back")
        self.told("The app went out of sight", "away", since)
        take = self.keeps("away", [0, 1], "LEFT")
        ends, (away, done, back) = take["durationMs"] / 1000, self.out_of_sight(take)
        # Both from when Android put it away, which the app has no say in: one that goes on recording out of sight lets go late as well.
        self.held(ends >= 7 and away - 1 <= ends <= min(away + 2, back - 3) and done <= away + 3 and back < math.inf,
                  f"away: it ends as the app was left, and not as it came back: at {ends:.1f} s, the app out of sight at {away:.1f}, done with the "
                  f"devices at {done:.1f} and back at {back:.1f}")
        self.ends_the_show()
        self.renders("away", take)

    def room(self):
        """Megabytes free where the app's files are."""
        return int(self.phone.shell("df -k /data").splitlines()[-1].split()[3]) // 1024

    def fills(self, leaves):
        """The phone's room taken by one file until `leaves` megabytes are left."""
        phone = self.phone
        phone.shell(f"rm -f {FILLER}")
        took = self.room() - leaves
        said = phone.shell(f"fallocate -l {took}M {FILLER}", seconds=300).strip()
        left = self.room()
        if abs(left - leaves) > 60:
            raise Gone(f"the room was not taken: {left} MB are free, and {leaves} were to be: {said[:160]}")

    def is_full(self):
        phone = self.phone
        try:
            self.fills(400)
            self.presents("full")
            since = phone.mark()
            phone.shell("input keyevent KEYCODE_R")
            phone.wait(2)
            phone.picture("full-refused")
            self.told("are free on this disk", "full", since)
            self.held("present:take:stop" not in phone.page()["boxes"], "full: no take begins with 400 MB free")
            self.fills(800)
            self.records()
            phone.wait(4)
            self.next()
            phone.wait(2)
            since = phone.mark()
            self.fills(100)
            # The room is asked for every five seconds.
            end = time.time() + 25
            while time.time() < end and "present:take:stop" in phone.page()["boxes"]:
                phone.wait(1)
            self.held("present:take:stop" not in phone.page()["boxes"], "full: the take is stopped as the room goes")
            phone.picture("full-stopped")
            self.told("The disk is nearly full", "full", since)
        finally:
            phone.shell(f"rm -f {FILLER}")
        phone.wait(2)
        self.ends_the_show()
        self.renders("full", self.keeps("full", [0, 1]))

    def is_together(self):
        phone = self.phone
        phone.shell(f"am force-stop {phone.pkg}")
        phone.shell(f"am start -n {phone.activity} --ez neue.beats true")
        if not phone.stands("card:main:0", 60):
            raise Gone("the app did not open again")
        phone.wait(3)
        phone.shell("input keycombination KEYCODE_CTRL_LEFT KEYCODE_6")
        phone.wait(5)
        self.presents("beats")
        self.records()
        phone.wait(66)
        phone.tap("present:take:stop", 4)
        self.ends_the_show()
        take = self.keeps("beats", [0])
        self.held(take["durationMs"] >= 60_000, "beats: it is over a minute")

        def held(right, words):
            self.held(right, f"beats: {words}")
            return right

        self.renders("beats", take, lambda video: together(video, held))

    def lives(self):
        phone = self.phone
        for right in ("CAMERA", "RECORD_AUDIO"):
            phone.shell(f"pm grant {phone.pkg} android.permission.{right}")
        phone.begins()
        for name in ("one", "away", "full", "beats"):
            here = os.path.join(self.out, f"{name}-presentation.json")
            with open(here, "w", encoding="utf-8") as to:
                json.dump(presentation(name), to)
            phone.adb("push", here, f"/data/local/tmp/{name}.json")
            phone.shell(f"run-as {phone.pkg} mkdir -p {STORE}")
            phone.shell(f"run-as {phone.pkg} cp /data/local/tmp/{name}.json {STORE}/{name}.json")
        phone.wait(3)
        phone.shell("input keycombination KEYCODE_CTRL_LEFT KEYCODE_6")
        phone.wait(5)
        phone.picture("present")
        self.step("one take", self.one)
        self.step("put away", self.goes_away)
        self.step("no room", self.is_full)
        self.step("lips and voice", self.is_together)
        if not phone.answers():
            raise Gone("the phone does not answer, or the app's log is no longer read")
        with phone.lock:
            panics = [words for tag, words in phone.said if tag == "NeuePanic"]
        self.held(not panics, "nothing panicked" if not panics else f"it panicked: {panics[0][:300]}")
        crashes = phone.ends()
        self.held(phone.pkg not in crashes, "nothing crashed" if phone.pkg not in crashes else f"the crash buffer: {crashes[:600]}")


def main():
    asked = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    asked.add_argument("out", nargs="?")
    asked.add_argument("--apk")
    asked.add_argument("--look", nargs=2, metavar=("VIDEO", "TAKE"))
    given = asked.parse_args()
    if given.look:
        wrong = []

        def held(right, words):
            print(f"{'ok' if right else 'FAILED'}: {words}")
            wrong.extend([] if right else [words])

        with open(given.look[1], encoding="utf-8") as of:
            looks(given.look[0], json.load(of), held)
        sys.exit(1 if wrong else 0)
    if not (given.apk and given.out):
        asked.error("--apk and a folder, or --look")
    day.emulator_or_nothing()

    def last(walk):
        walk.note(f"\n{walk.failed} failed, {walk.untried} not tried.")
        if walk.untried:
            print(f"::warning::{walk.untried} things were not tried, and what was not looked at is not green", flush=True)
        return not walk.failed and not walk.untried

    right = day.walks(given.out, 2, lambda: Device(given.out, given.apk), lambda phone: Takes(phone, given.out),
                      lambda phone: f"## Takes on Android {phone.shell('getprop ro.build.version.release').strip()} (API {phone.api})\n", last)
    sys.exit(0 if right else 1)


if __name__ == "__main__":
    main()
