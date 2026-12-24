//! Every door only FFI opens, in one file (`Cargo.toml`'s lints deny unsafe code everywhere else): the entry
//! `GameActivity` calls, the JNI functions the app's Java layer calls (`apk/.../NeueActivity.java` and `Rust.java`), the
//! one call Rust makes into Java (`NeueActivity.ask`), the device's log, EGL's display, context and surfaces through
//! glutin, and GL's strings.
//!
//! The activity's own functions take and give primitives only. The Java layer's (`Rust.java`, R5.2) hand words through
//! the `jni` crate's safe API, each inside `EnvUnowned::with_env`, which catches a panic before it reaches Java: what
//! Java says is handed to the module that keeps it, and the app's own thread is woken. The only unsafe acts are the
//! names the linker finds, and the activity's reference taken as an object.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::num::NonZeroU32;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, PoisonError};

use android_activity::{AndroidApp, AndroidAppWaker, ndk_sys};
use glutin::config::{Config, ConfigTemplate};
use glutin::context::{ContextAttributes, NotCurrentContext};
use glutin::display::{Display, DisplayApiPreference, GlDisplay};
use glutin::surface::{Surface, SurfaceAttributesBuilder, WindowSurface};
use jni::errors::LogErrorAndDefault;
use jni::objects::{JByteArray, JClass, JFloatArray, JObject, JObjectArray, JShortArray, JString, JValue};
use jni::{EnvUnowned, JavaVM, jni_sig, jni_str};
use neue_takes::phone::{Piece, Told};
use raw_window_handle::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};

/// `GameActivity`'s entry, on a thread of its own; called again for an activity made anew in the same process.
#[unsafe(no_mangle)]
// android-activity declares it `extern "Rust"` and calls it by this name, handing the app over.
#[allow(clippy::no_mangle_with_rust_abi, clippy::needless_pass_by_value)]
fn android_main(app: AndroidApp) {
    // android-activity would catch a panic here, finish the activity and leave the process, whose next activity would
    // start on what the panic left behind. The hook has kept the crash by now, so the process ends, as Kotlin's does.
    if catch_unwind(AssertUnwindSafe(|| crate::shell::run(&app))).is_err() {
        log(crate::log::CRASH, "the app's thread panicked: the process ends");
        _exit(10);
    }
}

unsafe extern "C" {
    /// The C library's: the process ends at once, running nothing of its own. `exit` runs the destructors registered
    /// for it while other threads still draw, which can abort and be reported as a second, native crash. 10 is the
    /// status Android's own handler ends a crashed app with.
    safe fn _exit(status: c_int) -> !;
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

/// The app's thread woken, from any thread.
pub fn wake() {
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

/// `Rust.started(version, system)`: the app's version and the device in a line, once a process, from the Application.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_started<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    version: JString<'local>,
    system: JString<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        crate::crashes::started(&version.try_to_string(env)?, &system.try_to_string(env)?);
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// `Rust.watched(debuggable)`: whether the device's log may say what is typed and where everything stands.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_watched(_env: *mut c_void, _class: *mut c_void, debuggable: u8) {
    crate::log::watched(debuggable != 0);
}

/// `Rust.initNet(context)`: Android's certificate verifier made ready for the preview's one way out, before a request.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_initNet<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    context: JObject<'local>,
) -> u8 {
    env.with_env(|env| -> jni::errors::Result<u8> {
        Ok(match neue_net::init_android(env, context) {
            Ok(()) => 1,
            Err(why) => {
                log(crate::log::NET, &format!("the platform verifier was not made ready: {why}"));
                0
            }
        })
    })
    .resolve::<LogErrorAndDefault>()
}

/// `Rust.crashCaught(trace, thread, headline)`: an exception Java did not catch, kept in the crash journal as Kotlin's
/// handler keeps it (`CrashJournalWriter.caught`).
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_crashCaught<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    trace: JString<'local>,
    thread: JString<'local>,
    headline: JString<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let (trace, thread, headline) =
            (trace.try_to_string(env)?, thread.try_to_string(env)?, headline.try_to_string(env)?);
        crate::crashes::java(&trace, &thread, &headline);
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// `Rust.scanBegin()`: a camera's scan begins, with no part read.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_scanBegin<'local>(_env: EnvUnowned<'local>, _class: JClass<'local>) {
    crate::asks::scan_begin();
}

/// `Rust.scanOffer(text)`: a code the camera met, offered to the scan's parts (`DeckQrParts.offer`); what it made of it.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_scanOffer<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
) -> JString<'local> {
    env.with_env(|env| -> jni::errors::Result<JString<'local>> {
        let said = crate::asks::scan_offer(&text.try_to_string(env)?);
        JString::from_str(env, said)
    })
    .resolve::<LogErrorAndDefault>()
}

/// `Rust.answered(ask, outcome, name, text)`: how an ask of Rust's ended, with a document's name and words.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_answered<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    ask: i32,
    outcome: i32,
    name: JString<'local>,
    text: JString<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        crate::asks::answered(ask, outcome, name.try_to_string(env)?, text.try_to_string(env)?);
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
    wake();
}

/// `Rust.codesRead(ask, texts)`: the codes read out of a picture or by the camera.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_codesRead<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    ask: i32,
    texts: JObjectArray<'local, JString<'local>>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let mut read = Vec::new();
        for i in 0..texts.len(env)? {
            read.push(texts.get_element(env, i)?.try_to_string(env)?);
        }
        crate::asks::codes_read(ask, read);
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
    wake();
}

/// `Rust.provoke(what)`: a debug build's walk asks for a crash, an export, a share or a request (`crashes::Provoked`).
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_provoke<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    what: i32,
) {
    crate::crashes::PROVOKED.store(what, Ordering::SeqCst);
    wake();
}

/// `Rust.hold(hold)`: a crash waits to be shown, and the builder must not start under it.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_hold<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    hold: u8,
) {
    crate::crashes::HOLD.store(hold != 0, Ordering::SeqCst);
}

/// `Rust.recognises(there)`: whether the phone has a recogniser.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_recognises<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    there: u8,
) {
    crate::voice::phone().0.0.has(there != 0);
}

/// `Rust.heard(number, kind, value, words)`: what a listening or a reading came to. Whoever waits for it has a thread of
/// their own, which wakes the window itself.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_heard<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    number: i64,
    kind: i32,
    value: f32,
    words: JString<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let words = words.try_to_string(env)?;
        if let (Ok(number), Some(told)) = (u64::try_from(number), crate::voice::told(kind, value, words)) {
            crate::voice::phone().1.told(number, told);
        }
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// Java's number for a thing asked; none for one that is no number of ours.
fn numbered(number: i64) -> Option<(u64, &'static neue_takes::phone::Phone)> {
    Some((u64::try_from(number).ok()?, crate::takes::phone()))
}

/// `Rust.takes(number, kind, value, words)`: what a thing asked for a take came to. Whoever waits for it has a thread of
/// their own, which wakes the window itself.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_takes<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    number: i64,
    kind: i32,
    value: i32,
    words: JString<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let words = words.try_to_string(env)?;
        if let (Some((number, phone)), Some(told)) = (numbered(number), neue_takes::phone::told(kind, value, words)) {
            phone.told(number, told);
        }
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// `Rust.picture(number, bytes, length)`: a camera's picture, a JPEG.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_picture<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    number: i64,
    bytes: JByteArray<'local>,
    length: i32,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let mut read = vec![0i8; usize::try_from(length).unwrap_or_default()];
        bytes.get_region(env, 0, &mut read)?;
        if let Some((number, phone)) = numbered(number) {
            phone.told(number, Told::Picture(read.into_iter().map(i8::cast_unsigned).collect()));
        }
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// `Rust.samples(number, samples, count)`: a piece of a microphone's sound.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_samples<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    number: i64,
    samples: JShortArray<'local>,
    count: i32,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let mut read = vec![0i16; usize::try_from(count).unwrap_or_default()];
        samples.get_region(env, 0, &mut read)?;
        if let Some((number, phone)) = numbered(number) {
            phone.told(number, Told::Samples(read));
        }
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

thread_local! {
    /// What is handed to an encoder, on its own thread: as large as its pictures, and made once.
    static PIECE: RefCell<(Vec<u8>, Vec<i8>)> = const { RefCell::new((Vec::new(), Vec::new())) };
}

/// `Rust.nextOfVideo(number, into)`: an encoder comes for what is next of its video. What fails here is no longer wanted
/// there (-3), never nothing yet: it would come again for ever.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_nextOfVideo<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    number: i64,
    into: JByteArray<'local>,
) -> i32 {
    let mut said = Piece::LetGo.number();
    env.with_env(|env| -> jni::errors::Result<()> {
        let Some((number, phone)) = numbered(number) else { return Ok(()) };
        let room = into.len(env)?;
        PIECE.with_borrow_mut(|(piece, signed)| {
            piece.resize(room, 0);
            let next = phone.next(number, piece);
            let some = match next {
                Piece::Picture => room,
                Piece::Sound(bytes) => bytes.min(room),
                _ => 0,
            };
            signed.clear();
            signed.extend(piece[..some].iter().map(|byte| byte.cast_signed()));
            into.set_region(env, 0, signed)?;
            said = next.number();
            Ok(())
        })
    })
    .resolve::<LogErrorAndDefault>();
    said
}

/// `Rust.companion()`: the companion's shortcut was pressed.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_companion<'local>(_env: EnvUnowned<'local>, _class: JClass<'local>) {
    crate::handed::companion();
}

/// `Rust.device(fontScale, name)`: how large the system asks for words to be, and what the device is called.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_device<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    font_scale: f32,
    name: JString<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        crate::handed::device(font_scale, name.try_to_string(env)?);
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// `Rust.pinnable(supported)`: whether the launcher can pin a shortcut.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_pinnable<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    supported: u8,
) {
    crate::handed::PINNABLE.store(supported != 0, Ordering::SeqCst);
}

/// `Rust.firstWay(smallest)`: how the screen may turn before the settings are read, on a device whose smallest width is
/// `smallest` dp (`applyOrientation(null)`).
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_firstWay<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    smallest: f32,
) -> JString<'local> {
    env.with_env(|env| -> jni::errors::Result<JString<'local>> {
        JString::from_str(env, crate::handed::first_way(smallest))
    })
    .resolve::<LogErrorAndDefault>()
}

/// `Rust.tiltBegins()`: the sensors listen anew.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_tiltBegins<'local>(_env: EnvUnowned<'local>, _class: JClass<'local>) {
    crate::handed::tilt_begins();
}

/// `Rust.turned(matrix, turns, nanos)`: a reading of the rotation vector, its row-major matrix of nine.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_turned<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    matrix: JFloatArray<'local>,
    turns: i32,
    nanos: i64,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let mut read = [0.0f32; 9];
        matrix.get_region(env, 0, &mut read)?;
        crate::handed::tilted(|lean| lean.rotation(&read, turns, nanos));
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// `Rust.tipped(x, y, z, turns, nanos)`: a reading of gravity, where the phone has no rotation vector.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_tipped<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    x: f32,
    y: f32,
    z: f32,
    turns: i32,
    nanos: i64,
) {
    crate::handed::tilted(|lean| lean.gravity((x, y, z), turns, nanos));
}

/// `Rust.tiltEnds()`: the sensors let go of.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_tiltEnds<'local>(_env: EnvUnowned<'local>, _class: JClass<'local>) {
    crate::handed::tilt_ends();
}

/// `SystemClock.elapsedRealtime()`: milliseconds since the device started, sleep included, which is what a round's timer
/// runs by.
pub fn elapsed_realtime() -> i64 {
    let mut now = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: the clock's id is Linux's own and `now` is a timespec the call fills in; it keeps no pointer.
    let read = unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &raw mut now) };
    if read == 0 { now.tv_sec.saturating_mul(1_000).saturating_add(now.tv_nsec / 1_000_000) } else { 0 }
}

/// `TimeZone.getDefault().getOffset(at)`: how many milliseconds the device's zone was ahead of UTC at `at`; none ahead
/// where Java does not say.
pub fn zone_ahead(at: i64) -> i64 {
    let Ok(vm) = JavaVM::singleton() else { return 0 };
    vm.attach_current_thread(|env| -> jni::errors::Result<i64> {
        let zone = env
            .call_static_method(
                jni_str!("java/util/TimeZone"),
                jni_str!("getDefault"),
                jni_sig!("()Ljava/util/TimeZone;"),
                &[],
            )?
            .l()?;
        let ahead = env.call_method(&zone, jni_str!("getOffset"), jni_sig!("(J)I"), &[JValue::Long(at)])?.i()?;
        Ok(i64::from(ahead))
    })
    .unwrap_or(0)
}

/// `NeueActivity.ask(what, first, second)` on the activity `app` is: a picker, the camera, a document to write or the
/// share sheet, which Java answers through [`Java_rs_neue_preview_Rust_answered`] and the others.
pub fn ask(app: &AndroidApp, what: i32, first: &str, second: &str) -> Result<(), String> {
    let vm = JavaVM::singleton().map_err(|why| format!("no Java VM: {why}"))?;
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: the activity's global reference, which android-activity keeps until the activity is destroyed, and the
        // app's thread asks only while it runs.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let (first, second) = (JString::from_str(env, first)?, JString::from_str(env, second)?);
        env.call_method(
            &activity,
            jni_str!("ask"),
            jni_sig!("(ILjava/lang/String;Ljava/lang/String;)V"),
            &[JValue::Int(what), JValue::Object(&first), JValue::Object(&second)],
        )?;
        Ok(())
    })
    .map_err(|why: jni::errors::Error| why.to_string())
}
