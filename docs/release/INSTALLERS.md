# The Rust app's installers

Two sets exist. The preview's (`rust/packaging/`) is an app beside Neue. The app's (`rust/packaging/app/`) carries the Kotlin
app's own names and takes its place ([R8](../rust/R8.md)). A test in `xtask` holds each name to the Kotlin build's.

## What to run

`.github/workflows/rust-switch-trial.yml`, "Try the switch to the Rust app". It releases nothing. It runs by itself when a
push to a `claude/**` branch touches the packaging, or by hand once it is on `main`:

    gh workflow run rust-switch-trial.yml --ref <branch> -f version=1.90.0

| | What it does |
| --- | --- |
| Windows, both Macs | Installs the newest Kotlin release. Puts the Rust app over it with the Kotlin app's **own** update script. Goes back with the old installer. Then runs the operator's update twice: an app that says it is alive (`alive.json`, written while Claude at your desk is on) is kept, and a silent one is put back |
| Linux | The same by `apt`, there, back and removed |
| Android | The Rust APK over the Kotlin one on an emulator: same installation, same launcher entry. Then the Kotlin one over that, which Android must refuse |

Each step checks one app, one version, the right shortcuts, and a person's files unchanged.

**Tried**: run 51663019711 passed on all five systems on 24 December, and later ones since. On Windows a later Rust version is also put over
one that nobody opened, and back, and once more: tried on 31 December (run 52895492140), a person's files as they were each time.

## What was found while making them

- **On Windows the preview opened a black console window beside its own.** Fixed. A release build has none now, so the copy
  check's words show only through a pipe: `neue-preview --copy-check <copy> | more`.
- **The window had no icon** on Windows and Linux. It has the app's now.
- **The first Rust `.deb` did not say which system it needs.** Built on Ubuntu 24.04 it would have installed on 22.04 and
  on Debian 12, and never opened. The package now reads what its program needs and says so, and the workflow builds on Ubuntu
  22.04, the oldest there is.
- **The Kotlin `.deb` cannot be installed on a Linux without a desktop menu**: its script fails and the package stays half
  set up. The Rust one has no script.

- **FFmpeg did not start on a Linux without `libva2`.** bytedeco's build brings a copy of it and never looks there. The `.deb` asks for
  `libva2`, `libva-drm2` and `libdrm2` now, and `tools/rewrite/ffmpeg-linux.sh` installs it on a bare Ubuntu 22.04 and 24.04, starts
  FFmpeg from its folder and draws a second of video.
- **The Kotlin `.deb` did not ask for `libpulse0`**, which its camera library needs, up to 1.3.3. The next one does. A desktop Ubuntu has it. On a bare 24.04 every
  other library is found once its Depends are in, since Java loads the copies FFmpeg brings.

## Who asks the app to close, on Windows

The Rust app has two windows that Windows calls visible: its own, and one of winit's with no title and no size, which nobody sees. The second
answers whatever it is asked at once, as Windows does by default, so **nobody waits for it**. Asked to close (`WM_CLOSE`) it goes and the app
stays, but the app then no longer hears its own threads. So whoever asks *only* that one leaves an app that looks open and is half deaf. Read in
winit 0.30.13 and in Microsoft's pages on
[the Restart Manager](https://learn.microsoft.com/en-us/windows/win32/rstmgr/guidelines-for-applications).

| Who | What it sends, and to which window | What the app does |
| --- | --- | --- |
| The cross in its bar, Alt+F4, the taskbar | `WM_CLOSE` to its own | Saves, writes "closed", ends |
| `taskkill` without `/F` | `WM_CLOSE` to every one | The same: its own window is among them. In the switch trial |
| `taskkill /F` | Nothing; the process is ended | Ended as it stands. What was changed in the last moments and not yet saved is lost (a second and a half for a deck) |
| The Install button's script, the operator's update and restart | Nothing. The app closes itself, and the script waits for its process by number, 60 seconds at most, then `taskkill /F` | No window is looked at, so neither can be taken for the other |
| An installer run by hand over an open Neue (`/i` by a double click, `/passive`) | Windows Installer finds the files in use and asks the *person*: close it, or go on and restart the computer later | On "close", as the next row. kai's days begin with Neue closed, so this is not met |
| An installer run in silence (`/quiet`), Restart Manager | `WM_QUERYENDSESSION`, `WM_ENDSESSION`, then `WM_CLOSE` to an app that is still there. It uses no force unless the package says so (`MSIRMSHUTDOWN`, which ours leaves alone), and gives up after 30 seconds | Says yes to the first, does nothing at the second, closes at the third. Which of the two windows the third goes to is written nowhere, but the app's own gets it: on 25 December the installer was done in 6 seconds, and the app had closed itself with "closed" in its log (switch trial, run 51829048264) |
| The same, and a console program has one of Neue's files open | A Ctrl C to everything in that program's console, so it ends | Nothing: it is the other program that ends. On GitHub's Windows machines that program is their own agent, which reads each new program for some seconds, and the whole machine is lost without a word (1 January, seen twice to the second). The update's walk waits until nobody but Neue reads Neue's files |
| Signing out, shutting down | `WM_QUERYENDSESSION` and `WM_ENDSESSION` to every one, and no `WM_CLOSE` | Both windows say yes, so Windows is not held up. The app is ended without "closed"; the next start asks Windows' log and calls it no crash (`session_end.rs`) |
| PowerShell's `CloseMainWindow`, `MainWindowHandle` | `WM_CLOSE` to the first visible window it finds, which may be winit's | The app may stay, half deaf. Only our own tests did so. They look for a window with a title now |

## What a stranger meets

Neither app is signed. This is what stands between a download and the first window.

**Windows 10 and 11**

    1. The browser      "neue-master-tool-2.0.0.msi isn't commonly downloaded"      Keep
    2. SmartScreen      +------------------------------------------+
                        |  Windows protected your PC               |
                        |  Microsoft Defender SmartScreen          |
                        |  prevented an unrecognized app ...       |
                        |  More info                               |   <- press this first
                        |                          [ Don't run ]   |
                        +------------------------------------------+
                        "Run anyway" appears only after "More info".
    3. Neue installs for this person, with no administrator asked. It does not open by itself: its icon is on the desktop.

**macOS 15 and later**

    1. Drag Neue into Applications, and open it.
    2. Gatekeeper       "Apple could not verify NeueMasterTool is free of malware"   Done
                        There is no button to go on.
    3. System Settings > Privacy & Security, down to Security:   [ Open Anyway ]
    4. Open Anyway once more, and the Mac's password.

The release pages say it so, both apps' (`tools/release/notes.sh`). They used to say "right-click the app and choose Open" (B179). Apple took that way out in macOS 15, and
[its own page](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unidentified-developer-mh40616/mac) gives the way above.

**Linux.** (The Rust package. The Kotlin one, 1.3.6 read, asks for `libasound2t64` and goes in on Ubuntu 24.04 and Debian 13 or newer alone.) The software centre or `sudo apt install ./<file>`. No warning, and a password. The package is for Ubuntu 22.04,
Debian 12 and newer. Somebody who unpacks it on another Linux needs that system's packages for the C library 2.35, `libstdc++`, X11 and
xcb (with `xcb-shm`), `freetype`, `fontconfig` and ALSA, and to record a take PulseAudio's library, `libudev`, `libva`, `libva-drm`
and `libdrm`. Without one of those the app opens, and a camera or a video says "FFmpeg cannot start without libva.so.2, which is not
on this computer".

**Android.** "Install unknown apps" switched on for the browser, then Play Protect's warning, then Install. See
[signing](SIGNING.md) for what Google changes in 2027.

The wording of the Windows and Mac windows is from memory of those systems, not from pictures taken for this. The pictures
have to be taken on real machines before the public page is written.

## On the computers strangers have

Looked at on 1 January 2027, one kind of computer at a time. "Walked" is done on a real system, "played" with its own script or call in a test, "read" in the code alone.

| The computer | Windows | A Mac | Linux |
| --- | --- | --- | --- |
| No rights to install | Installed for one person, no administrator asked. Walked under an account with none (`windows-letters.yml`) | Before anything is downloaded over it, the app tries whether it may write beside itself, and says "The folder it is in cannot be written to by this user." Opened from the image or from Downloads it says to move it first. Played | The system asks for the password. The app never installs itself |
| A name in other letters | Walked, both apps' installers, there and back | Played: quoted in the script, and a name the script could not look for is refused in words | `dpkg`'s own |
| A full disk | The download stops and says how much room is needed; a step that fails is undone by Windows Installer, and the old app is opened. Read, and walked with a package cut in half | The new bundle is whole beside the old one before the old one moves, and otherwise the old one is opened. Played (`mac_script.rs`) | `dpkg` unpacks beside the old files. Read |
| A virus scanner that holds a file | See below | No system holds a file so | The same |
| An older Neue of each kind | One kind: the upgrade's number, the install for one person and its folder are the same in the 21 releases read, from 1.0.0 to 1.3.6, one in twelve. Data of the older ones: `tools/rewrite/long-ago.py` | The same bundle name and identity in all of them | The same package name in all of them |

**The scanner.** A scanner opens each file as it is finished. While it does, Windows refuses to give the file another name, and refuses it to the whole *folder* that the file is in.
The app waited a tenth of a second for its own small files. Nothing waited in the long work, 1.90.3's included:

- the first start and the way back copy up to thousands of files, open each once more, and then name their folder. One file held at one of those moments ended the whole start. Nothing was
  lost, and the next start begins again from the first file, to meet the same scanner;
- a finished download of an update was refused its name, and the person read a system's words;
- a rendered video was refused all nine of its names within a moment.

All three now ask again for up to ten seconds, soon at first (5 ms, then twice as long each time), for this one fault and on Windows alone (`neue_profile::once_let_go`). A full disk is still said at once. Held by three tests in `neue-profile`, one of
them a real folder on a real Windows, which has not run yet: it compiles for Windows here.
