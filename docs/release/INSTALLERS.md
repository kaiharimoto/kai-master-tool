# The Rust app's installers

Two sets exist. The preview's (`rust/packaging/`) is an app beside Neue. The app's (`rust/packaging/app/`) carries the Kotlin
app's own names and takes its place ([R8](../rust/R8.md)). A test in `xtask` holds each name to the Kotlin build's.

## What to run

`.github/workflows/rust-switch-trial.yml`, "Try the switch to the Rust app". It releases nothing. It runs by itself when a
push to a `claude/**` branch touches the packaging, or by hand once it is on `main`:

    gh workflow run rust-switch-trial.yml --ref <branch> -f version=1.90.0

| | What it does |
| --- | --- |
| Windows, both Macs | Installs the newest Kotlin release. Puts the Rust app over it with the Kotlin app's **own** update script. Goes back with the old installer. Then runs the operator's update, which must put the old app back, since the Rust one does not write `alive.json` yet |
| Linux | The same by `apt`, there, back and removed |
| Android | The Rust APK over the Kotlin one on an emulator: same installation, same launcher entry. Then the Kotlin one over that, which Android must refuse |

Each step checks one app, one version, the right shortcuts, and a person's files unchanged.

**Tried so far, here, on 23 December 2026:** Linux in full, with the real 1.3.0 package. The Android package was built without
its Rust library, to read its id, version code, certificate and launcher entry. The Mac scripts were only checked for
their syntax. **Windows and the Macs have not run at all.** Expect a fault or two in the first run.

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
    3. Neue installs for this person, with no administrator asked, and opens.

**macOS 15 and later**

    1. Drag Neue into Applications, and open it.
    2. Gatekeeper       "Apple could not verify NeueMasterTool is free of malware"   Done
                        There is no button to go on.
    3. System Settings > Privacy & Security, down to Security:   [ Open Anyway ]
    4. Open Anyway once more, and the Mac's password.

Our release notes still say "right-click the app and choose Open". Apple took that way out in macOS 15, and
[its own page](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unidentified-developer-mh40616/mac) gives
the way above. **The notes in `release-neue.yml` should change now, for the Kotlin app too.**

**Linux.** The software centre or `sudo apt install ./<file>`. No warning, and a password. The package is for Ubuntu 22.04,
Debian 12 and newer. Somebody who unpacks it on another Linux needs that system's packages for the C library 2.35, `libstdc++`, X11 and
xcb (with `xcb-shm`), `freetype`, `fontconfig` and ALSA, and to record a take PulseAudio's library, `libudev`, `libva`, `libva-drm`
and `libdrm`. Without one of those the app opens, and a camera or a video says "FFmpeg cannot start without libva.so.2, which is not
on this computer".

**Android.** "Install unknown apps" switched on for the browser, then Play Protect's warning, then Install. See
[signing](SIGNING.md) for what Google changes in 2027.

The wording of the Windows and Mac windows is from memory of those systems, not from pictures taken for this. The pictures
have to be taken on real machines before the public page is written.
