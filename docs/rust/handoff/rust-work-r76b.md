# Handoff: `rust-work/r76b`

Slice R7.6b, the World's scripts, desktop and programs ([the brief](../../harness/briefs/r76b.md)).

- **Done**: piece 1, `neue-script` (JavaScript on QuickJS, an app's calls, an app's files), and piece 2, Python on the desk
  (`python.rs`, in the same crate).
- **In hand**: piece 3, the World's holder. Then the desktop, Files with Editor and Terminal, and the boards.
- **Checks**: `cargo test -p neue-script` passes (26 of `JsRuntimeTest`'s and the brief's, 27 of the apps', 148 scripts, 7 of
  Python's). Clippy is clean, for Android too. `cargo xtask deps` passes.
- **Kotlin's side**: `WorldScriptsFixtureTest` writes `fixtures/world/scripts.json` with `NEUE_PARITY_WRITE=1`.

## Decided

- A script's thread builds its own `WorldApi`, so the app is handed over as an `Arc` of plain values. `self_cell` holds the two
  together without `unsafe` of ours.
- Steps are counted by the engine's own look (every 10,000 turns of a loop or calls). Rhino counted instructions, so a script
  gets further here for the same number.
- Each call of an app has an engine of its own. Kotlin seals one scope. What an app changes is gone either way.
- Python lives in `neue-script` and not in a page: it is a process, and nothing in it draws.
- Every answer that differs from Rhino is in `tests/scripts.rs`, with why. JavaScript only Rhino read is said with what to write
  instead (`old.rs`).

## For the lead

- **CI must learn `LIBCLANG_PATH`** in `.github/workflows/rust-android.yml`, the step "Lint the Android code as Android builds
  it": `export LIBCLANG_PATH="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/musl/lib"`. The APK's own build sets it
  itself (`apk/build.gradle.kts`).
