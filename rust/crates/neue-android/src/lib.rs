//! Neue (Rust preview) on Android (`docs/rust/R5.md`): the builder the desktop preview draws, hosted by `GameActivity`.
//!
//! Begun: the crate builds for Android with Skia's GL backend, and nothing runs yet.

#[cfg(target_os = "android")]
#[allow(unsafe_code)] // GameActivity's glue calls `android_main` by its name.
#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    drop(app);
}
