# A seminar that hears nothing says so (entries 21 and 4)

**What happened.** On 3 and 5 December a seminar kept every click and none of kai's words: the microphone gave nothing, and Whisper wrote "Thanks for
watching!" over the silence. Nothing said so until much later, and what is not said into a microphone cannot be computed again.

## 1. While recording. Built, in Kotlin (`01184272`, mended in `4aa3b2b8`)

`SeminarVoice` reads the microphone's level every 40 ms and says when no voice has come: after **20 s** from the start, or after **60 s** once a voice was
heard, since people stop to think. It takes it back when a voice comes. A pause feeds it nothing.
- **On the bar**, in place of "Seminar": "No voice heard". Its tip names the microphone, says what to check, and that what is done is still recorded.
- **In a note, once**, when none has come since the start: "No voice heard yet: check that “…” is your microphone and is not muted".
- It changes nothing of what is kept.

**A voice is told by its shape**, not by one loudness. The room's hum is the level a tenth of the last 20 s are under. A voice stands 1.6 times over it, for
160 ms to 3 s at a time, and for 0.8 s in all. Each rise is judged once it is over, which the critic found: a microphone that turns its own gain up over a hiss
rises once and stays, and counted as one long syllable before. That is kai's own case.

**Measured on made sounds**, 62 s each, 10 to 20 of each kind, the level read as unevenly as an app's clock does (loudness: 1 is the most there is; hiss 0.003):

| Sound | Said "no voice" |
| --- | --- |
| A muted microphone, hiss, a fan, nine knocks in hiss, a cough every 20 s | always |
| A voice at 0.004 and 0.006 in hiss of 0.003; with long pauses; over a fan | never |
| A microphone turning its own gain up eight times over hiss, in 1, 4 or 12 s (10 of each) | always |
| The same over a voice; a voice that hardly pauses (10 of each) | never |
| A voice no louder than the hiss, 0.003 (20) | 4 times, and there it is right to ask |
| Hiss that swells and falls by 40% or 80% every few seconds (10 of each) | none and 7 times: a miss |

Before this, nothing was said for any of them. The first setting, 0.6 s in all, took two coughs for a voice.
**What it gets wrong:** hiss that swells strongly passes for a voice. Asking each rise to reach twice the hum mends the stronger one, and calls a voice as quiet as the
hiss silent 17 times in 20 for 4, so it was left: a missed warning costs less than a wrong one. Typing beside the microphone, or music, passes for a voice. The microphone works then, so the mistake it is for is not there.

**How to see it in the app** (desktop): mute the microphone in the system's settings, open a saved deck, start a seminar from Ai's panel and say nothing. After 20 s
the bar at the bottom says "No voice heard", its tip says what to check, and a note names the microphone. Unmute it and talk for a few seconds: the bar says "Seminar" again.

**Checks.** `SeminarVoiceTest` passes, with fourteen kinds of made sound over six seeds each. **Not compiled here:** the lines in `Seminars.kt` and `SeminarViews.kt`, since `:neue`
needs an Android SDK this session does not have. They need a build before they go anywhere.

## 2. When it is written out. Built, in Rust

`ai/seminar/seminar_heard.rs`, Rust's own. **Never is a stretch left out without saying so and keeping its sound** (the lead's rule).
- **A window is read when it holds one syllable of a voice**, by the same shape as above, not when one tenth of a second is loud. In doubt it is read: an invented
  sentence costs less than a lost one.
- **What is left out is kept with the seminar** (`unheard`, from and to), and the page says "No voice heard in 2 min, not written out". **Write it out anyway**
  reads it whatever it holds, and takes it off the list.
- **Less than 2 s, as the last window may be, is read whole if it sounds at all**: there is too little to tell the room from a voice, and a seminar's last word is
  there. The critic lost 22 of 200 such windows before this.
- **When anything was left out, the sound stays**, even with keeping sound turned off.
- **What Whisper is known to write for nothing**, or one word over and over, goes only when no voice is within a second of it, and is told like any other stretch. Every other
  word is kept as it was written, and a seminar already kept is not touched.

**Measured on made windows of 28 s:**

| Window | Read before | Read now |
| --- | --- | --- |
| Silence; hiss at 0.003 (12 each) | none | none |
| Hiss at 0.005 and 0.02 (12 each) | all | none |
| A fan (12) | all | 1 |
| Four knocks in hiss (12) | all | 7 |
| A voice: loud, over a fan, as quiet as its hiss, one word in 28 s (12 each) | | all |

**What it loses:** a voice quieter than the hiss it is in. At 0.0025 in hiss of 0.003, 25 windows of 150 were left out; at 0.003, none. And a word of 120 ms alone in 28 s: 10 of the critic's 40, and none from 160 ms on. Both could only be mended by reading knocks and hiss again. That is why a stretch is always shown and its
sound kept.

## 3. At the end. Built, in Rust

When someone talked for less than a tenth of a seminar, the note says "Seminar kept: 41:20, a voice heard in 1:05 of it". Talking is the time within a second of
a voice.

**The file.** `unheard` is written only when there is any, so every other seminar's file is byte for byte Kotlin's. A Kotlin build reads one that has it, and loses the
list if it saves the seminar again. **The one way a stretch is lost for good:** with keeping sound turned off, a Kotlin build that is asked to write such a seminar out again
deletes its sound when it is done, as it does for any other (`Seminars.listen`). It never does so unasked.

**Lanes that move.** None. `SeminarVoice` is Kotlin's, so its port and its lane are owed when it goes into the second patch.
**What waits for the recorder** (R6.7d): the microphone, Whisper, the page's line and its button. They call these functions.
