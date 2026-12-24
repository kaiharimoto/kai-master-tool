# The preview's installers

"Neue (Rust preview)" is its own app on every system, never taken for the Kotlin app (`docs/perf/RUST-PLAN.md` §1,
"Its own track"): its own names, its own Windows upgrade id, its own macOS bundle id and its own Linux package.
`.github/workflows/release-rust-preview.yml` builds these; `cargo test -p xtask` holds every identity here apart from
the Kotlin app's (`app/neue/build.gradle.kts`).

| | The preview | The Kotlin app |
|---|---|---|
| Program | `neue-preview` | `NeueMasterTool` |
| Windows upgrade id | `8E048CB1-6437-4F7F-86E2-2FEEE39438D1` | `4E7A1C52-9B3D-4F0E-8A6B-2D51C0E3F7A9` |
| macOS bundle id | `io.github.kaiharimoto.neue-rs-preview` | `com.kaiharimoto.neue` |
| Linux package | `neue-rs-preview` | `neue-master-tool` |
| Releases | `neue-rs-v*`, pre-release | `neue-v*` and `v*` |

The upgrade id is permanent: a version installed under it is upgraded only by another under it.

## The copy check

The installed program checks a copy of a data folder (`docs/rust/R2.md`, `docs/rust/R3.md`): copy the Kotlin app's
data folder somewhere else first, then run the program with `--copy-check` and the copy's path. It reads the copy and
writes only scratch folders of its own; it refuses the Kotlin app's own folder.

| | The program |
|---|---|
| Windows | `%LOCALAPPDATA%\Programs\Neue Rust Preview\neue-preview.exe` |
| macOS | `/Applications/Neue Rust Preview.app/Contents/MacOS/neue-preview` |
| Linux | `/opt/neue-rs-preview/neue-preview` |


## FFmpeg

A take of a presentation is filmed and drawn by FFmpeg, a program of its own beside the app (`licenses/NOTICE-FFmpeg.txt`). The app
runs the one in this folder and none it finds anywhere else; without it a take has no camera.

| | FFmpeg's folder |
|---|---|
| Windows | `ffmpeg\` beside `neue-preview.exe` |
| macOS | `Contents/Resources/ffmpeg/` |
| Linux | `/opt/neue-rs-preview/ffmpeg/` |

`ffmpeg.sh <system> <folder>` fetches it, holds it to its sum and runs it once; both workflows call it. The app's own packages (`app/`) carry it
in the same places, on Linux in `/opt/neue-master-tool/bin/ffmpeg/`. `windows/ffmpeg.ps1` writes its part of a Windows installer.

## Release notes

A published preview's notes are `notes/<version>.md`: what it holds, what it does not yet, and how to check a copy of
the data with it. The workflow refuses to publish a version without them.
