# The first setup, walked again with every step in it

24 December, on the release build, from an empty home: at a desk (1600 by 1000), in a window as narrow as a phone's (390 by 800), and in
the phone's own form by its tests and pictures. No real phone was used, and no other person: this is a walk by its builder, who is no
newcomer. Eleven steps at a desk, seven on Android. What is below is **the same in Kotlin** unless it says otherwise, and nothing of it is
changed: the Rust setup is Kotlin's to the pixel in every step.

## What would hurt someone

1. **A passcode typed is lost by pressing Next.** Next is the one bold word on the page. With a passcode in the field it goes on without a
   word, keeps nothing, and marks the step done, so it is never offered again. Tried: a twelve-letter passcode, Next, Back: the field is empty.
   *Proposed:* with something in the field, Next does what "Keep this passcode" does, and stays with the reason when it is too short.
2. **The 2 GB of pictures are on their way before they are asked about.** The download begins with the app (`hdArt` is on from the start). By the
   end of this walk 115 MB had come. Only "Not on this device" stops it; Next, Skip and Later all leave it going. On a phone's paid
   connection it waits for Wi-Fi; a laptop on a phone's hotspot does not.
   *Proposed:* nothing is downloaded for someone new until that step is answered, and Skip or Later means not yet.
   **Mended in both apps on 25 December:** nothing is fetched before a yes, and Skip, Next, Later and Esc are a no, with the switch in Settings.

## What makes a newcomer guess

3. **Three words for not now.** The Lounge, the camera and the seminars each have "Later" (this step), "Skip" (this step) and "Later" at the top (the
   whole setup), beside "Next", which here does the same as the first two. *Proposed:* the top one says "Finish later", and a step whose own
   words answer it needs no Skip.
4. **Esc puts the whole setup away for good.** One press at step 5 and the other six are gone, with no word of where they went. *Proposed:* a note:
   "The rest of the setup is in Settings › Updates & setup". Inside Ai's own setup Esc comes back to the next step, which is right.
5. **Five of the eleven ask about something not seen yet.** The app has shown nothing when it asks for a speech model, Python, a camera, a
   passcode for friends and a seminar. *Proposed:* someone new is asked the first four (look, format, decks, devices), Ai and the pictures; voice, World,
   camera, Lounge and seminars are offered on their own page the first time it is opened.
6. **The speech model is asked for twice**, in Keys and voice and again in Seminars, in other words, when the first was put off.

## Words that only make sense to who built them

- "docs/LOUNGE.md walks through them": a file in the source, which nobody with the app has. The Lounge's step.
- "Cloudflare's tunnel" (the Lounge), "WebDAV" (devices): no word of what they are or who needs them.
- "summon h2 to m3": the table's names for its places, before anyone has seen the table.
- "pins what it finds", "card webs", "numpy and matplotlib" (World). The risk in Python is said plainly, and that is good.
- "Ink turns it over for a dark room" is pretty; "Paper" and "Ink" are elsewhere Light and Dark.
- ".ydkx", and "Master Duel exporters".
- "Off hides every trace of it" is clear.

## What holds

Every step has a way past it, and Back goes back. "Set it up" leads into Ai's setup and returns to the next step. What a passcode must be is
said before and after. A passcode is never drawn. A short window scrolls to its Next.

**Only in this build:** with no FFmpeg beside it, the camera's step says so in those words, which a newcomer cannot act on either.

## Mended on the way

The bar's face went on moving under the setup, unseen: about 20 frames a second of the whole window. It holds still now under anything that
covers the window (`App::wholly_covered`).

## Walked again for the pictures, 25 December

The Rust app with a real network, each time from an empty home, at a desk (1600 × 1000) and at a phone's size (360 × 800). What was counted is the files in the pictures' folder.

| What was done | Pictures there |
| --- | ---: |
| The first window left alone for half a minute, at a desk; for a quarter, on a phone | 0 |
| On to the step about them, five presses of Next, and the app closed there | 0 |
| Opened again: the same step is the first, and waits | 0 |
| Esc there; on a phone, Later. A quarter of a minute more, and ten seconds | 0, and the switch is off |
| *Download them*, eight seconds later | 105 |

The step itself is as it was: "about 2 GB" stands in its first line, *Download them* and *Not on this device* under it, and Skip and Next at the foot.
