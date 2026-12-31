# neue-android

Neue (Rust preview) on Android, R5.1 to R5.3 (`docs/rust/R5.md`): the builder the desktop preview draws, hosted by
GameActivity and drawn by Skia on OpenGL ES 3, built on the trial in `rust/trials/android/`, with a thin Java layer for
what Rust cannot reach alone. Nothing here is released.

- **The same builder.** The page, its hands and its saving are `neue-host` (moved out of `neue-app`), over `neue-pages`
  and `neue-kit`; the desktop's window and this activity are each a thin shell round it.
- **A finger** follows `DeskTouch` (`neue_pages::fingers`): tap, double-tap counted by surface, hold, a drag across the
  pool or held then moved, a card carried above the finger, two fingers on the deck, two- and three-finger taps. A mouse
  and a keyboard plugged into a tablet keep the desk's idioms.
- **The form** is `FormFactor` with `Posture`: a tablet is `PaneBudget`'s touch page, a phone lying down
  `PaneBudget.phone`, a phone upright `TallBuilder`'s deck over the pool's dock (`neue_pages::phone`).
- **Text** comes from the input method by a road of the app's own, each word with the telling it was made from (`src/typing.rs`), its composing span
  underlined; Back follows `BackChain`, and Java hands it
  over only while there is something to close.
- **Its data** is the app's own internal folder, held by `neue-profile`'s Android rules (`DataRoot::open_android`), under
  its own application id (`rs.neue.preview`), version codes from 60001 and the Android Gradle plugin's debug key.
- **The crash reporter** (R5.2), as the Kotlin APK's: a Rust panic (`src/crashes.rs`, from the panic hook) and an
  exception Java did not catch (`PreviewApplication`) are written to `last-crash.txt` and kept in the crash journal
  (`neue_host::crash`, Kotlin's `CrashJournalWriter`); a native crash is read on the next launch from Android's
  `ApplicationExitInfo` (API 30 and up; below that it is not seen). The next launch's front door, `StartActivity`, shows
  it before anything of Rust's is loaded, with the platform's plain views and fixed colours, theme-free: Share to the
  share sheet, Continue clears it and opens the builder.
- **Import on a touch screen** is Kotlin's menu (`neue_pages::menus`): a `.ydk` or `.ydkx` file from the system's
  picker, a deck's QR code with the camera (`ScanActivity`, ZXing's multi reader behind zxing-android-embedded, parts
  collected by Rust's `DeckQrParts`), or a picture of one, every code in it read (`Codes`, Kotlin's `QrReader.readAll`).
  ZXing is Kotlin's own version (`app/gradle/libs.versions.toml`, held by `neue-lanes/tests/crash_pins.rs`). What is
  read goes to Rust as text (`src/imports.rs`), and the deck opens as Kotlin's import opens it. Export and sharing are
  seams (`src/asks.rs`) R7's menus will call.
- **The Duel Companion** (R5.3): `neue_pages::companion` over the builder, opened from a phone's More or by the pinned
  shortcut (Kotlin's own action, `DUEL_COMPANION`, and the preview's older one, through the front door into the activity already open), its match kept by
  `neue_host::companion`. The round's clock runs by `CLOCK_BOOTTIME`, which counts sleep, and asks for one frame a second
  while it is looked at; Standby asks for none, and nothing here keeps the screen on.
- **Tilt**: `Tilt.java` listens to the rotation vector, else gravity, else the accelerometer, only while a card that leans
  is on show and the activity is in front; `src/lean.rs` filters each reading and wakes the app only when the face moved.
- **The screen** (`handed::Screen`): which way it may turn (the settings' `orientation`, else upright on a phone and lying
  down on a tablet), its bars' ink and whether it sleeps, asked of Java when one changes.
- **A deck file another app opens** (`ACTION_VIEW`, Kotlin's filter) comes in by the front door and is imported once: an
  activity Android makes again, and a launch from the recent apps, open nothing a second time.
- **The network**: the card pool and its pictures through `neue-net`, HTTPS with rustls and Android's own certificate
  verifier (`rustls-platform-verifier`, its Java component `org.rustls:rustls-platform-verifier` at the version
  `Cargo.lock` names, made ready by `Rust.initNet`). It asks for the network and the camera, and nothing else.

## Building

The NDK r27d, the pinned toolchain with `aarch64-linux-android` and `x86_64-linux-android`, cargo-ndk 4.1.2, and Gradle
8.14.3 itself (no wrapper):

```bash
ANDROID_HOME=/path/to/sdk gradle -p apk assembleDebug            # apk/build/outputs/apk/debug/neue-android-debug.apk
gradle -p apk assembleDebug -PneueAbis=x86_64                     # the emulator's ABI alone
cargo ndk --platform 26 -t x86_64 clippy --release --locked -p neue-android -- -D warnings
cargo run -p neue-android --example forms -- <folder>             # the three forms drawn on the host, as PNGs
```

Skia comes from its prebuilt archive for each ABI. `SKIA_BINARIES_URL=file:///…/skia-binaries-{key}.tar.gz` points
skia-bindings at archives already downloaded. The platform verifier's Java component comes from the Maven repository
rustls-platform-verifier keeps on its GitHub branch `maven-archive`; a machine that cannot reach it passes a copy of that
branch's `android-release-support/maven/` folder: `-PneueVerifierRepository=file:///…/android-release-support/maven/`.

```bash
cargo run -p neue-android --example codes -- --part 200          # the made-up deck's split QR code, a part a line
```

## A crash's frames

The APK's library keeps the names of the workspace's own functions and drops every other (`keepOwnNames` in
`apk/build.gradle.kts`), so a report names its own frames on the device with nothing else to hand: a panic's backtrace
through `std`, and a native crash through Android's own trace (`ApplicationExitInfo.getTraceInputStream`, API 31 and up),
which `Tombstone.java` reads for the signal and the frames of the thread that crashed. `src/frames.rs` writes both as the
crash journal's own frames, and the fingerprint is made of them: `native SIGABRT @ com.kaiharimoto.rs.neue_android.…`.

Skia's frames and the standard library's are an address and a build id. The library as it was linked, every name in it, is
`apk/build/rustSymbols/<abi>/` after a build (CI's `rust-android-symbols`); with the build id the report gives:

```bash
llvm-readelf -n apk/build/rustSymbols/x86_64/libneue_android.so    # its build id: the report's, or its names are another's
llvm-symbolizer --obj=apk/build/rustSymbols/x86_64/libneue_android.so 0xcd1f70 0xce0ee0   # each frame's pc
```

`Tombstone.java` and `Whole.java` use nothing of Android's, and are held on any JVM:

```bash
javac -d /tmp/checks apk/src/main/java/rs/neue/preview/Tombstone.java apk/checks/rs/neue/preview/TombstoneCheck.java
java -cp /tmp/checks rs.neue.preview.TombstoneCheck
javac -d /tmp/checks apk/src/main/java/rs/neue/preview/Whole.java apk/checks/rs/neue/preview/WholeCheck.java
java -cp /tmp/checks rs.neue.preview.WholeCheck
```

## The walk

`walk.sh <apk> <folder>` on a booted emulator or device: install; launch with `--ez neue.seed true`, which copies the
debug APK's made-up scene (`fixtures/ui/builder/`) into the app's files for Rust to put into its store; check the first
frame read back from the GPU; a tap; a double-tap that adds a card; a card held and dragged onto the deck; the search
typed into through the soft keyboard and the pool narrowing; Home and back; a card opened and closed with Back, then
Back to the system; and the app opened afresh on the deck it saved. Every step is judged by the app's own log lines
(`src/log.rs`, and the Java layer's in the same shape), and where to touch is read from its `NeueLayout` lines.

R5.2's steps follow (`walk.sh <apk> <folder> <codes.png> <main> <extra> <side>`): a request to the pool's host through the
platform verifier, said with its status; Import's file and picture entries each reaching the system's document picker;
a deck file and a picture of several codes handed in by the path the picker's answer takes (`--es neue.document`,
`--es neue.picture`: the picker itself is the system's and cannot be driven reliably), each opened with its counts; the
camera taken away, asked for by the scanner and granted on the system's dialog, frames analysed, Back with nothing read;
the export written (`--es neue.export`) and the share sheet reached (`--es neue.share`); then a Rust panic, a Java
exception and a native crash (`--es neue.crash rust|java|native|unsaved`), each shown on the next launch, Share and Continue
pressed, and each found in the crash journal. Every `neue.*` extra is read by a debug build alone.

R5.3's steps stand before those crashes: the companion opened from More and by its shortcut, into a running app and from
nothing; its clock at one frame a second, run on across Home and across a new process; a total changed, undone and kept;
a card found by its name, its face leaning as `adb emu sensor set` turns the phone, its words, Back a step at a time;
Standby with no frame drawn for ten seconds; the shortcut's request reaching the launcher's own dialog; the screen turned
and turned back; and a deck file opened with Android's `ACTION_VIEW`, never a second time. The crash reports are then held
to a signal, frames and a fingerprint of their own.

`.github/workflows/rust-android.yml` is the CI workflow that lints, builds, draws the picture of codes with qrencode and
ImageMagick, and walks it on a tablet and a phone. It is the only copy.
