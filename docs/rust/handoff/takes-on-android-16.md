# Takes on Android 16's emulator: a mend that waits beside the line (B1503)

By the lead, 31 December 2026, made anew after reviewer B read it. The mend is the difference below, for `rust/crates/neue-android/takes.py` alone. It is
kept here as words, and not laid, until the release check has said yes to `fc173d07f9`: the check takes a run for a later commit only where documents alone
changed since.

**What fell.** Run 52941363078, Android 16 (pixel_7), the take that is put away: "there is something to hear: 0 of 32767 in the middle of its tenths of a second".
Everything else of that walk held, the 33 flashes and 33 clicks of its last take too, whose sound the app makes up itself after it has read the microphone.

**Whose doing it is.** The emulator's. Its sound driver says so in the phone's own log, about ten times a second: "pcm_readi failed with 'cannot read/write stream data: I/O error'",
and puts silence in its place. A take's `startedAt` is the press of Record; its own clock begins some 3.3 seconds later, after the count-in. By that clock, over the takes of four walks:

| Walk | one | away | full |
|---|---|---|---|
| Android 16, 52941363078 | failed all through | failed from 4.8 s on; the app had sound to 4.9 s | failed all through |
| Android 16, 52915965446 | failed from 15.7 s on; sound until the microphone was turned off at 12.0 s | failed all through | failed all through |
| Android 13 and 14, 52941363078 | never | never | never |

Where the driver worked the app had the hum these emulators give, and where it failed it had none.

**What the mend does.** The walk asks the phone's log when the driver failed. The sound is judged as before, on those tenths of a second that lie a second or more from any failure; where
no such tenth is left it is not judged, and the summary says so. A take that is still from end to end while the driver said nothing falls now, which it did not.
Tried on the videos and logs of the twelve takes: two of Android 16's six are judged, on 39 and 116 tenths, and hold; four have none left; the six of 13 and 14 are judged and hold.
With the app planted deaf from its first second, all eight that are judged fall. The lead's first mend judged nothing of a take whose driver had failed once, and would have
let a deaf app through on Android 16; reviewer B found that.

**What no run has shown.** On Android 16, that sound comes back after the phone's own microphone switch was turned off and on again: the driver was failing both times. It is shown on 13 and 14.
A real phone with Android 16 is to try it once.

```diff
diff --git a/rust/crates/neue-android/takes.py b/rust/crates/neue-android/takes.py
index bd2211d9ac..d731a73364 100755
--- a/rust/crates/neue-android/takes.py
+++ b/rust/crates/neue-android/takes.py
@@ -35,6 +35,7 @@ ZONE = (0.76, 0.76, 0.20, 0.18)
 # Where only the slide's own colour is.
 PAPER = (0.03, 0.05, 0.40, 0.30)
 LATE = 0.25  # seconds a slide may be from its moment: the take is drawn thirty times a second, and the log has milliseconds
+COUNTED_IN = 3.3  # seconds from Record, which is a take's `startedAt`, to the first of its own clock: three are counted, and the devices open
 FILLER = "/data/local/tmp/neue-filler"
 STORE = "files/neue-rs-preview/present"
 
@@ -140,12 +141,17 @@ def looks(video, take, held):
     off = [e["at"] / 1000 for e in events if e["kind"] == "MIC_OFF"]
     on = [e["at"] / 1000 for e in events if e["kind"] == "MIC_ON"] + [seconds]
     still = [v for n, v in enumerate(loud) if any(a + 0.4 <= n / 10 <= b - 0.5 for a, b in zip(off, on))]
-    rest = sorted(v for n, v in enumerate(loud) if not any(a - 0.4 <= n / 10 <= b + 0.5 for a, b in zip(off, on)))
+    # Android 16's emulator loses its microphone in most takes, from any second on (run 52941363078), and says so: nothing is asked of
+    # the sound within a second of that. The clicks of the last take say whether sound gets through at all.
+    failed = take.get("phonesMicrophoneFailed", [])
+    rest = sorted(v for n, v in enumerate(loud)
+                  if not any(a - 0.4 <= n / 10 <= b + 0.5 for a, b in zip(off, on)) and all(abs(n / 10 - at) >= 1 for at in failed))
     middle = rest[len(rest) // 2] if rest else 0
-    if not any(loud):
-        # Android 16's emulator hears nothing at all, where 13 and 14 hear a hum of 9: the clicks of the last take say whether sound gets through.
-        held(True, "every sample of its sound is still, which is not judged here: this emulator's microphone may give nothing")
+    if failed and not rest:
+        held(True, f"its sound is not judged here: the phone's own driver says {len(failed)} times, all through it, that its microphone failed")
         return
+    if failed:
+        held(True, f"the phone's own driver says {len(failed)} times that its microphone failed: {len(rest)} of its {len(loud)} tenths of a second are away from that")
     held(middle > 0, f"there is something to hear: {middle} of 32767 in the middle of its tenths of a second")
     if off:
         held(bool(still) and max(still) * 4 <= middle, f"and where the microphone was off, {max(still, default='nothing was looked at')} at most")
@@ -253,8 +259,16 @@ class Takes(day.Day):
         right = any(words in note for note in notes)
         self.held(right, f"{name}: it says: {' / '.join(notes)[:300] or 'nothing'}" + ("" if right else f", and not \"{words}\""))
 
+    def fails(self, take):
+        """When the emulator's own sound driver said that its microphone failed, in seconds of `take`: from a second before it to its end."""
+        said = self.phone.adb("logcat", "-d", "-v", "epoch", "-e", "pcm_readi.failed")
+        begun = take["startedAt"] / 1000 + COUNTED_IN
+        at = [round(float(line.split()[0]) - begun, 2) for line in said.splitlines() if "pcm_readi failed" in line]
+        return [each for each in at if -1 <= each <= take["durationMs"] / 1000 + 1]
+
     def keeps(self, name, slides, *kinds):
         take = self.take(name)
+        take["phonesMicrophoneFailed"] = self.fails(take)
         with open(os.path.join(self.out, f"{name}.json"), "w", encoding="utf-8") as to:
             json.dump(take, to, indent=1)
         events = take.get("events", [])
```
