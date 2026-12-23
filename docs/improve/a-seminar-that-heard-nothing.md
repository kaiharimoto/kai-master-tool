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

## 2. When it is written out. To build, in Rust

**Never is a stretch left out without saying so and keeping its sound** (the lead's rule).
- A window is sent to Whisper when it holds a voice by the same shape as above, not when one tenth of a second is loud. In doubt it is sent: an invented
  sentence costs less than a lost one.
- A stretch left out is kept in the seminar's record as a time from and to, and the page says "2 min with no voice, not written out", with **Write it out
  anyway**, which sends it whatever it holds.
- When anything was left out, the sound stays, even with keeping sound turned off.
- A sentence Whisper is known to invent, or one letter over and over, is left out only where its own stretch holds no voice, and is told like any other.
  `SpeechSegment.text` is never changed, and a seminar already kept is not touched.

**To be measured, before and after,** on the sounds above and typing: stretches of voice lost (none may be), and stretches with none sent to Whisper.

## 3. At the end. To build, in Rust

When a voice held less than a tenth of the seminar, the note says "Seminar kept: 41:20, and a voice in 1:05 of it" and not only its length.

**Lanes that move.** None: `seminars` keeps its ported functions, and these stand beside them. The stretches left out need a field in the seminar's file, with a default, which an
older build passes over. **What waits:** the recorder and the writing out are ported in R6.7d. Until then this is the arithmetic and its tests.
