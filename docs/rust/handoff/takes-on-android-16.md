# Takes on Android 16's emulator: a mend that waits beside the line

By the lead, 31 December 2026. The mend is the difference below, for `rust/crates/neue-android/takes.py` alone. It is kept here as words, and not laid,
until the release check has said yes to `fc173d07f9`: the check takes a run for a later commit only where documents alone changed since.

**What fell.** Run 52941363078, Android 16 (pixel_7), the take that is put away: "there is something to hear: 0 of 32767 in the middle of its tenths of a second".
Everything else of that walk held, the 33 flashes and 33 clicks of its last take too, whose sound the app makes up itself after it has read the microphone.

**Whose doing it is.** The emulator's. Its sound driver says so in the phone's own log, about ten times a second: "pcm_readi failed with 'cannot read/write stream data: I/O error'",
and puts silence in its place. Counted over three walks, by the time of each take:

| Walk | one | away | full | beats |
|---|---|---|---|---|
| Android 16, 52941363078 | 236 | 33, from 8.1 s on | 92 | 605 |
| Android 16, 52915965446 | 54, from 19.2 s on | 100 | 91 | 593 |
| Android 13, 52941363078 | 0 | 0 | 0 | 0 |

A take whose driver failed from its first second is still from end to end, and the walk already left such a one unjudged, guessing at the reason. The one that fell had
4.9 seconds of the hum that these emulators give, so it was judged, and the middle of its tenths was still. The driver falls silent about three seconds before it first complains.

**What the mend does.** The walk asks the phone's log how often the driver failed while the take was recorded. Where it did, the sound is not judged, and the summary says the count.
Where it did not, the sound is judged as before, and a take that is still from end to end falls now, which it did not. Tried on the videos and logs of the three walks: Android 16's six
takes are not judged, Android 13's three are and hold; with the count planted as 0, both kinds of Android 16's still takes fall.

```diff
diff --git a/rust/crates/neue-android/takes.py b/rust/crates/neue-android/takes.py
index bd2211d9ac..7b546685a3 100755
--- a/rust/crates/neue-android/takes.py
+++ b/rust/crates/neue-android/takes.py
@@ -142,9 +142,10 @@ def looks(video, take, held):
     still = [v for n, v in enumerate(loud) if any(a + 0.4 <= n / 10 <= b - 0.5 for a, b in zip(off, on))]
     rest = sorted(v for n, v in enumerate(loud) if not any(a - 0.4 <= n / 10 <= b + 0.5 for a, b in zip(off, on)))
     middle = rest[len(rest) // 2] if rest else 0
-    if not any(loud):
-        # Android 16's emulator hears nothing at all, where 13 and 14 hear a hum of 9: the clicks of the last take say whether sound gets through.
-        held(True, "every sample of its sound is still, which is not judged here: this emulator's microphone may give nothing")
+    failed = take.get("phonesMicrophoneFailed", 0)
+    if failed:
+        # Android 16's emulator, in most takes and from any second on (run 52941363078). The clicks of the last take say whether sound gets through.
+        held(True, f"its sound is not judged here: the phone's own driver says {failed} times that its microphone failed; {sum(map(bool, loud))} of its {len(loud)} tenths of a second have any")
         return
     held(middle > 0, f"there is something to hear: {middle} of 32767 in the middle of its tenths of a second")
     if off:
@@ -253,8 +254,15 @@ class Takes(day.Day):
         right = any(words in note for note in notes)
         self.held(right, f"{name}: it says: {' / '.join(notes)[:300] or 'nothing'}" + ("" if right else f", and not \"{words}\""))
 
+    def fails(self, take):
+        """How often the emulator's own sound driver said that its microphone failed, from a second before `take` began to its end."""
+        said = self.phone.adb("logcat", "-d", "-v", "epoch", "-e", "pcm_readi.failed")
+        lines = [line.split() for line in said.splitlines() if "pcm_readi failed" in line]
+        return sum(take["startedAt"] - 1000 <= float(words[0]) * 1000 <= take["startedAt"] + take["durationMs"] for words in lines)
+
     def keeps(self, name, slides, *kinds):
         take = self.take(name)
+        take["phonesMicrophoneFailed"] = self.fails(take)
         with open(os.path.join(self.out, f"{name}.json"), "w", encoding="utf-8") as to:
             json.dump(take, to, indent=1)
         events = take.get("events", [])
```
