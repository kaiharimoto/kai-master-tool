# Release notes — neue-v1.2.19 (desktop) and v1.4.95 (APK)

*After neue-v1.2.18 / v1.4.94.* **The app no longer eats memory until the computer slows down.** On kai's PC, 1.2.18
closed every two and a half hours with nobody using it. Its memory outside Java had grown to 52 GB, and the whole
computer had slowed with it. This release removes the cause we found, stops the app drawing when nobody is there,
writes down what it draws and how much memory it holds, and adds a guard for the day something leaks again.

Fixes crash c51fbdbd8f.

## Fixed: Chessy's face leaked memory with every frame

Chessy's face is drawn as a mesh of triangles. The graphics library under the app (Skiko, before its version 0.150) kept
a copy of each mesh's triangle list every time it was drawn and never gave it back. That was hundreds of kilobytes a
second while her face was on screen, and more in her room. The app now hands it the triangles in a form that leaks
nothing, and draws exactly the same pixels. A test holds both:

- 2,000 draws the old way grew memory by 84 MB on Linux, the two bytes per triangle corner the library keeps;
- 2,000 the new way grew it by nothing.

## Changed: faces and moving things rest when nobody is there

- Ai's and Chessy's faces, the breathing squares, the Groups panel's slides and Chessy's glitching name now hold still:
  - a minute after your last touch of the mouse or keyboard;
  - at once when the window is in the background or minimised;
  - on the Mac, also when the screen locks or sleeps.
- They wake at your next touch, and speaking to Ai counts as one.
- While Ai is working (an answer, a crew, a study, a match) or talk mode is on, they keep moving for up to ten minutes after
  your last touch. Then they rest too, so a crew running all night does not keep the window drawing.
- 1.2.18 drew more than 33 frames a second all night, each one the whole window. A page at rest now draws none. The build
  checks this on every page, with Ai's panel open as Ai and as Chessy.

Ai's face falls asleep when the window loses focus or after a minute without input, and wakes on the next input.

Replies streaming in, replays, presentations, dice and cards you carry are never held: they move because you asked them to.

## New: what the app draws and holds, written down

Every minute the app's log (`logs/neue.log`) notes:

- the app's own memory as the system counts it (Windows: private bytes and working set);
- the frames drawn in the last minute, and what draws the window (Direct3D, OpenGL or software);
- the page in view and any live face on screen.

The computer's free memory now shows too: it was missing from the installed app until now. Claude at your desk's
status shows the same numbers.

## New: choose what draws the window

Settings › Diagnostics › **Drawing**: Automatic (as before), Direct3D, OpenGL or Software. It takes effect the next time
the app starts. Leave it on Automatic unless the window draws wrongly or we ask you to compare.

## New: the memory guard

If the app's memory ever grows far past what it needs again, it acts before the computer suffers. On a 16 GB computer
the lines are 4 GB and 8 GB; on larger computers they scale with the memory (a quarter and a half of it).

- **Over 4 GB** it writes this down once, in the log and the crash journal.
- **Over 8 GB** it restarts itself cleanly, once nobody has used it for ten minutes and nothing is running that a restart
  would cut short. That includes:
  - Ai answering, a crew, Heavy Swarm, a study or exam;
  - the microphone, talk mode, Ai speaking aloud, or the speech model downloading;
  - a Mapper run or its training, a Shootout fit;
  - a networked duel, an Ai vs Ai match, an open Lounge;
  - a seminar or a take recording, a backup, a sync, an update downloading;
  - a deck with unsaved changes while Auto save is off.

  It opens again on the deck you saved last, in the same place on the screen, and a note says what happened. The page you
  were on and immersive mode are not kept.
- **While you are using it**, it never restarts. It shows a note with a **Restart** button instead, at most once an hour.
- **Only at the very edge** (three quarters of what the computer can hold, or under 3 GB left for everything) does it
  restart while in use. It first keeps a copy of an unsaved deck in the `recovered` folder.
- It restarts at most twice in six hours. Past that it only says so.

## Stored data

The schema and the deck file are unchanged. New, all read as absent or off from what older builds wrote (held in
`OldDataTest`):

- a preference, `renderer`, this device's own (never synced), `auto` when absent;
- crash-journal entries of a new kind, `guard`;
- the files `<data>/operator/guard-restart.txt` (a note for the next start) and `<data>/recovered/*.ydkx`.

## Not verified

- **That the leak on kai's PC is gone.** The leak in Chessy's face is proven and fixed. On 2026-12-07, at rest, kai's
  window showed two live Chessy faces with Ai's panel docked: the large one in the empty chat and the composer's. So her
  face was drawing at rest too, and the same leak plausibly explains both rates, 6 MB a second at rest and 16 in use. It is
  proven only when the app's private bytes stay flat on kai's PC for two of 1.2.18's lifetimes (about five hours). The new
  minute line is the measure.
- That the app comes back exactly where it was after a guard restart. It reopens your deck and the window where it was;
  the page and immersive mode are not restored.
- The Mac's lock and sleep listeners (written to AWT's interface, not run on a Mac here).
- The guard on the Mac reads resident memory. The Mac compresses memory nobody touches, so a leak may stay out of resident
  memory and the guard may never act there. The process's footprint (`phys_footprint`) is the later fix.
