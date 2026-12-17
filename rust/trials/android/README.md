# Trial: Skia on Android (R5's first step)

R5 is the Android app, and its proof is "emulator walks on tablet and phone, plus device checks"
(`docs/perf/RUST-PLAN.md`). Before any Android porting, this trial puts the toolkit R0 chose (skia-safe 0.93.1 with
`textlayout`, winit, AccessKit) on Android and records what works, what the crates leave to the app, and what only a
device can say. Nothing here ships: the trial has an application id, a version code and a debug key of its own, and no
Rust app is released until the rewrite is finished (kai, 2026-12-16).

It is a package of its own, outside the workspace, with its own lockfile, as R0's trials are. It reuses `neue-kit` by
path and changes nothing in it.

## What it does

One GameActivity, `trial.rustskia.gameactivity`, drawing with Skia through GLES on the GPU:

- **R0's type specimen**, its eight lines and four swatches at their places (`fixtures/ui/specimen/specimen-light-2x.json`,
  read for its page only), in Instrument Sans through the kit's own fonts, type roles, tokens and text (`neue-kit`), at
  the device's density. The first frame on each surface reads five pixels back from the GPU (the paper and each
  swatch) and says whether they are the tokens' colours.
- **Touch**: a ring and a cross where the last touch landed, and whether it hit the field.
- **A text field**: a tap on it asks for the soft keyboard explicitly and gives it focus; a tap elsewhere puts it away.
  What arrives as key events and what the input method reports (GameTextInput: text, selection, composing region) are
  kept apart and both shown, so the trial says which path Android used. A composing span is underlined.
- **The background and back**: the window's surface is let go at Home and a new one made on return, on the same GLES
  and Skia contexts, with everything typed kept.
- **The log**: every step is a line in logcat under a fixed tag, `#<n> +<ms> <words>`, numbered so a script can tell the
  order: `TrialStart`, `TrialLife`, `TrialSurface`, `TrialFrame`, `TrialTouch`, `TrialKey`, `TrialIme`, `TrialPanic`.

`src/scene.rs` is the drawing, with no platform in it; `examples/picture.rs` draws it on a raster surface at a Pixel 7's
and a Pixel Tablet's size, so the picture can be judged without an emulator. `src/shell.rs` is the Android shell,
`src/logcat.rs` the log. `apk/` is the Gradle project: a small Java subclass of GameActivity that lays the window
out edge to edge, the manifest, and a task that runs cargo-ndk.

## Building

Gradle 8.14.3 and the Android Gradle plugin 8.13.0 (app/'s), the NDK r27d (`ndk;27.3.13750724`), the toolchain
`rust/rust-toolchain.toml` pins with `aarch64-linux-android` and `x86_64-linux-android`, and cargo-ndk 4:

```bash
rustup target add --toolchain 1.97.0 aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --version 4.1.2 --locked
cd rust/trials/android
ANDROID_HOME=/path/to/sdk gradle -p apk assembleDebug      # apk/build/outputs/apk/debug/trial-android-debug.apk
cargo run --release --example picture -- /tmp/pictures       # the scene on the host, as phone.png and tablet.png
```

`-PtrialAbis=x86_64` builds for the emulator alone. Skia comes from its prebuilt archive for each ABI
(`…-aarch64-linux-android-gl-jpegd-jpege-pdf-textlayout` and the same for x86_64); `no-compile` makes a missing archive
fail in seconds instead of building Skia from source.

**Why cargo-ndk and Gradle**: GameActivity is a Java library (`androidx.games:games-activity:4.4.0`, an
AppCompatActivity), and the real app will need Java of its own as well (the camera, the foreground service, the
document pickers), so the APK wants a Gradle project the app owns. cargo-ndk builds the Rust into it and nothing else;
android-activity's README recommends it under Gradle over cargo-apk. cargo-apk's README says it is deprecated in favour
of xbuild. xbuild 0.2.0 can generate a Gradle project with Maven dependencies (`android.gradle`,
`android.dependencies`), but it writes that project itself.

## The walk

`walk.sh <apk> <folder>` runs on a booted emulator or a device: install, launch, tap the page, tap the field, type with
`adb shell input text`, Delete, type again, Home, back. Each step is judged by the app's own lines after a mark taken
before it, and photographed. Two more steps are reported and never failed: Back, and the activity destroyed and made
anew in the same process ("Don't keep activities" on, Home, launch). `workflow.yml` is the CI workflow that builds the
APK and walks it on a tablet and a phone; it is meant to be copied to `.github/workflows/rust-android-trial.yml`.

## What it found, before the emulator

From the crates' own source at the pinned versions (and the rust-skia README and release assets at tag 0.93.1):

- **skia-safe 0.93.1** has prebuilt archives for `aarch64-linux-android` and `x86_64-linux-android` with `textlayout`
  and GL, Vulkan or both, on the default features (archives `…-gl-jpegd-jpege-pdf-textlayout`,
  `…-jpegd-jpege-pdf-textlayout-vulkan`, `…-gl-jpegd-jpege-pdf-textlayout-vulkan`, each about 18 MB). Without the default
  features there is none, and a source build needs the NDK (r26d or newer, `ANDROID_NDK`), LLVM, Python 3 and Ninja.
  On Android, Skia embeds its own FreeType (`platform/android.rs`), where the Linux desktop archive uses the system's.
- **winit 0.30.13** on Android gives text only as `KeyboardInput` with `text`, made from each key's character map.
  `set_ime_allowed` only shows or hides the soft keyboard (implicitly); there is no `Ime` event, the cursor area and
  purpose are ignored, and GameActivity's `TextEvent` and `TextAction` are dropped as unknown events. The input method's
  state, composing region included, is read from `AndroidApp::text_input_state()` by the app, as this trial does.
  Start, Stop, Destroy and inset changes are not passed on; an event loop can be made once a process.
- **NativeActivity and GameActivity** differ in android-activity, not winit: NativeActivity has no input method state
  (`text_input_state` is empty, `set_text_input_state` and `set_ime_editor_info` do nothing), only key events from
  keyboards that send them, "typically only basic ascii"; GameActivity has GameTextInput, with composition.
- **GameActivity 4.4.0's own Java** (read from the AAR's bytecode): GameTextInput's `InputConnection` is the surface
  view's key listener, and while the soft keyboard is active it turns key events into its own text and consumes them.
  So typing on a hardware keyboard, or `adb shell input text`, should reach the app then only as input method state,
  which winit drops; the walk's "typing arrived as" line says which it was. The glue's default key filter passes Back,
  so Back should be the app's and not finish the activity; the walk's Back step says.
- **AccessKit** has an Android adapter, `accesskit_android` 0.10.0 (6 December 2026). `accesskit_winit` 0.34.3 uses it
  behind its `accesskit_android` feature by reading GameActivity's `mSurfaceView`, so with winit it needs GameActivity.

What the walk settles, and what only a device can, is in the R5 report.
