//! Every door only FFI opens, in one file (`Cargo.toml`'s lints deny unsafe code everywhere else): the entry
//! `GameActivity` calls, the three JNI functions the app's Java activity calls (`apk/.../NeueActivity.java`), the device's
//! log, EGL's display, context and surfaces through glutin, and GL's strings.
//!
//! The JNI functions take and give primitives only, and never touch the `JNIEnv` they are handed: what Java says is kept
//! in atomics the app's own thread reads, and the thread is woken.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_void};
use std::num::NonZeroU32;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, PoisonError};

use android_activity::{AndroidApp, AndroidAppWaker, ndk_sys};
use glutin::config::{Config, ConfigTemplate};
use glutin::context::{ContextAttributes, NotCurrentContext};
use glutin::display::{Display, DisplayApiPreference, GlDisplay};
use glutin::surface::{Surface, SurfaceAttributesBuilder, WindowSurface};
use raw_window_handle::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};

/// `GameActivity`'s entry, on a thread of its own; called again for an activity made anew in the same process.
#[unsafe(no_mangle)]
// android-activity declares it `extern "Rust"` and calls it by this name, handing the app over.
#[allow(clippy::no_mangle_with_rust_abi, clippy::needless_pass_by_value)]
fn android_main(app: AndroidApp) {
    crate::shell::run(&app);
}

/// Whether Back has something of the app's to close (`BackChain.back`): Java hands it to the app only then, and leaves
/// the system's own back (home, with its preview) otherwise, as Kotlin's `MainActivity` enables its callback.
pub static WANTS_BACK: AtomicBool = AtomicBool::new(false);

/// The system bars' and the cutout's insets, left, top, right and bottom, then the soft keyboard's height, in pixels.
pub static INSETS: [AtomicI32; 5] =
    [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];

/// The soft keyboard as Java last saw it: -1 not yet said, 0 hidden, 1 shown.
pub static KEYBOARD: AtomicI32 = AtomicI32::new(-1);

/// Wakes the app's thread when Java says something.
static WAKER: Mutex<Option<AndroidAppWaker>> = Mutex::new(None);

/// The app's thread is woken by `waker` from now on.
pub fn set_waker(waker: AndroidAppWaker) {
    *WAKER.lock().unwrap_or_else(PoisonError::into_inner) = Some(waker);
}

fn wake() {
    if let Some(waker) = WAKER.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
        waker.wake();
    }
}

/// `NeueActivity.wantsBack()`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_NeueActivity_wantsBack(_env: *mut c_void, _class: *mut c_void) -> u8 {
    u8::from(WANTS_BACK.load(Ordering::SeqCst))
}

/// `NeueActivity.insetsChanged(left, top, right, bottom, ime)`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_NeueActivity_insetsChanged(
    _env: *mut c_void,
    _class: *mut c_void,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    ime: i32,
) {
    for (slot, value) in INSETS.iter().zip([left, top, right, bottom, ime]) {
        slot.store(value, Ordering::SeqCst);
    }
    wake();
}

/// `NeueActivity.keyboardShown(shown)`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_NeueActivity_keyboardShown(
    _env: *mut c_void,
    _class: *mut c_void,
    shown: u8,
) {
    KEYBOARD.store(i32::from(shown != 0), Ordering::SeqCst);
    wake();
}

/// One line of the device's log under `tag`, at the information level.
pub fn log(tag: &str, line: &str) {
    let (Ok(tag), Ok(line)) = (CString::new(tag), CString::new(line)) else { return };
    let info = ndk_sys::android_LogPriority::ANDROID_LOG_INFO.0 as i32;
    // SAFETY: both pointers are to NUL-terminated strings that outlive the call; liblog copies them.
    unsafe {
        ndk_sys::__android_log_write(info, tag.as_ptr(), line.as_ptr());
    }
}

/// The display handle Android's EGL is reached by.
fn display_handle() -> RawDisplayHandle {
    RawDisplayHandle::Android(AndroidDisplayHandle::new())
}

/// `window` as the window handle EGL makes a surface on.
pub fn window_handle(window: &android_activity::ndk::native_window::NativeWindow) -> RawWindowHandle {
    let pointer: NonNull<c_void> = window.ptr().cast();
    RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(pointer))
}

/// EGL's display.
pub fn egl_display() -> Result<Display, String> {
    // SAFETY: Android's display handle names no object; EGL's default display is what it reaches.
    unsafe { Display::new(display_handle(), DisplayApiPreference::Egl) }.map_err(|e| format!("EGL display: {e}"))
}

/// The display's configs that match `template`.
pub fn egl_configs(display: &Display, template: ConfigTemplate) -> Result<Vec<Config>, String> {
    // SAFETY: the template is a plain value; the configs belong to the display.
    let configs = unsafe { display.find_configs(template) }.map_err(|e| format!("EGL configs: {e}"))?;
    Ok(configs.collect())
}

/// A context on `display` for `config`.
pub fn egl_context(
    display: &Display,
    config: &Config,
    attributes: &ContextAttributes,
) -> Result<NotCurrentContext, String> {
    // SAFETY: the config is this display's, and the attributes name only a window this app holds.
    unsafe { display.create_context(config, attributes) }.map_err(|e| format!("GLES context: {e}"))
}

/// A window surface on `window` for `config`, `width` × `height` pixels.
pub fn egl_surface(
    display: &Display,
    config: &Config,
    window: RawWindowHandle,
    width: NonZeroU32,
    height: NonZeroU32,
) -> Result<Surface<WindowSurface>, String> {
    let attributes = SurfaceAttributesBuilder::<WindowSurface>::new().build(window, width, height);
    // SAFETY: the window handle is the activity's live native window, which the caller keeps until the surface goes.
    unsafe { display.create_window_surface(config, &attributes) }.map_err(|e| format!("EGL window surface: {e}"))
}

/// `glGetString(name)` on the current context.
pub fn gl_string(display: &Display, name: u32) -> String {
    let address = display.get_proc_address(c"glGetString");
    if address.is_null() {
        return "unknown (no glGetString)".to_owned();
    }
    // SAFETY: glGetString's signature, loaded from the current context's own library.
    let get: extern "system" fn(u32) -> *const c_char = unsafe { std::mem::transmute(address) };
    let text = get(name);
    if text.is_null() {
        return "unknown".to_owned();
    }
    // SAFETY: GL returns a static NUL-terminated string.
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}
