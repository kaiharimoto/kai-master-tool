# Known faults of what the app is built with

Looked up on 31 December 2026 for the new Neue, 2.0.0 as it stands at `fc173d07f9`, and asked again on 1 January 2027. **We found nothing that gives a stranger a way in, and nothing that has
to be mended before 2.0.0.** One list, Skia's, could not be checked one by one (below). One thing was raised all the same, for Linux.

Again before every release: `tools/release/known-faults.py`. It asks the public list ([osv.dev](https://osv.dev), which holds RustSec's and GitHub's) about every library,
says what is new since this page, and ends with an error where it could not ask. What stands under *By hand* it cannot know.

## By the lists

| | Libraries | Named |
| --- | --- | --- |
| The Rust app, all five systems and the Lounge's page | 498 entries of `rust/Cargo.lock` | Three in `zbus` and one in `zvariant`; four that are no longer kept up |
| Trials and tools, in no release | Four more lock files | Nothing. Three `serde` 1.0.229 of `tools/perf/duel-physics` were taken back by their makers, for no fault that is on the list |
| The Java inside the Rust app's APK | 57, in `tools/release/apk-libraries.txt` | Nothing |
| Google's build tool for the APK (AGP 8.13.0) | 124 | Some fifty, in Netty, Bouncy Castle, Commons Compress, jose4j and JDOM. They run on the machine that builds, talk to nobody but Google's servers, and are in no file a person gets |
| The Kotlin desktop app as it is on the joined tree | 189 | Nothing: Jackson, the only one named on 28 December, was raised since. Its APK was not asked again here |

**`zbus` and `zvariant`** (RUSTSEC-2026-0724, -0740, -0741, and -0752, named on 31 December; Linux alone). They carry what a screen reader reads. Another program of the same person, on the same desktop, could cut Neue off from
it, or make it use much memory; and by -0752 the screen reader may get no more answers until Neue is
started again. Nothing from the network gets there, and nothing is read or lost. Raised to 5.19.3 and 5.15.2, which mend all four.

**No longer kept up**, with no fault named: `chrono` (the clock and calendar of the desktop app), `zbus_names`, `zvariant` and `zvariant_derive`. Their next home is `zbus` 6, once what draws the screen reader's tree goes there.

## By hand: what is built in from C, and FFmpeg

| | Here | What is named since | Why it may stand |
| --- | --- | --- | --- |
| **Skia**, which draws and opens pictures | m145, of January 2026; Chrome is at m159 | About 150, told as Chrome's, nearly all "by a crafted page" and with no word on where in Skia | See below. **Raise it in the first months after 2.0.0** |
| libpng, inside Skia | 1.6.53 | Four before 1.6.57 | Skia uses none of the calls they are in: read in Skia's own source at this version |
| libjpeg-turbo, zlib, Wuffs, FreeType, HarfBuzz, inside Skia | Of the same time | A few | In parts that are not built in or not called (writing gzip files, a tool's PNG loader, fonts with programs in them). The app's fonts are its own and the system's |
| SQLite | 3.54.1 | Some forty before 3.55 or not mended yet | Each needs somebody else's SQL, a crafted database or an extension. The app writes its own SQL, uses none of those extensions, and opens no database but this computer's own; a backup is read without one |
| QuickJS-ng, a World's scripts | 0.18.0 | Three | Mended in 0.16.0 |
| whisper.cpp, what is spoken | 1.8.3 | Six | A crafted model, or its server. The model is held to its checksum, and the server is not built |
| aws-lc, for HTTPS | 5.16.0 | Nothing | |
| FFmpeg, beside the desktop app | 8.1.2 | Many each month, in what reads other people's films | It reads this computer's camera, what the app itself hands it, and from 1.90.3 on the sound of a course's video, which a page made. That is let in as WebM with Opus and nothing else, over a pipe, with bounds on time and memory |

**Skia.** Chrome's list does not say what each fault is in, so it cannot be gone through one by one. What can be said:

- Most are met by a web page that draws as it likes, or by the graphics card's half. Neue draws its own pages, and on a computer without the graphics card's half.
- What comes from outside is **pictures**: cards' art, what the person pastes or opens, a course's pages, another person's talk or art pack. So Skia's own history was read from January to
  December for everything done to its picture readers. Seven mends touch what is built in here. Five are in ways of opening that Neue does not use (a part of a picture, a picture made smaller as it is read, a picture's hidden second one, one that
  moves), one needs a picture far past the size Neue refuses, and one is a precaution its author could not set off.
- That is by reading, not by trying, and it covers what Skia's makers have told of.

It waits until after 2.0.0 because another Skia draws some edges and letters differently: every kept picture has to be looked at again.

## Not covered

What each system brings itself (Windows' and the Mac's own libraries, a phone's Java, and on Linux `libdbus`, which the file dialog goes through), the tools of GitHub's machines, `cloudflared`, which the host of a Lounge installs, and the person's own Python.
