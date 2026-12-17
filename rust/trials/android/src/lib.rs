//! R5's toolkit trial on Android (`README.md`): the type specimen drawn by the kit through Skia on the GPU, touch, a
//! text field on the soft keyboard, and the surface lost and found again, each said in the device's log.
//!
//! [`scene`] is the drawing and holds no platform; the shell and its log are Android's alone.

pub mod scene;

#[cfg(target_os = "android")]
mod logcat;
#[cfg(target_os = "android")]
mod shell;
