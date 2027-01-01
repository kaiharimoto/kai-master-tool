//! Every door only FFI opens, in one file (`Cargo.toml`'s lints deny unsafe code everywhere else): the entry
//! `GameActivity` calls, the JNI functions the app's Java layer calls (`apk/.../NeueActivity.java` and `Rust.java`), the
//! calls Rust makes into Java (`NeueActivity.ask`, and `Places.java`'s, which a thread waits for), the device's log, EGL's display, context and surfaces through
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
use std::os::fd::IntoRawFd;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use accesskit_android::InjectingAdapter;
use android_activity::{AndroidApp, AndroidAppWaker, ndk_sys};
use glutin::config::{Config, ConfigTemplate};
use glutin::context::{ContextAttributes, NotCurrentContext};
use glutin::display::{Display, DisplayApiPreference, GlDisplay};
use glutin::surface::{Surface, SurfaceAttributesBuilder, WindowSurface};
use jni::errors::LogErrorAndDefault;
use jni::objects::{JByteArray, JClass, JFloatArray, JObject, JObjectArray, JShortArray, JString, JValue};
use jni::refs::Global;
use jni::strings::JNIString;
use jni::vm::AttachConfig;
use jni::{Env, EnvUnowned, JavaVM, jni_sig, jni_str};
use neue_core::ydk::deck_file;
use neue_takes::phone::{Piece, Told};
use raw_window_handle::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};

use crate::stops::{LONGEST, STOPS};

/// `GameActivity`'s entry, on a thread of its own; called again for an activity made anew in the same process.
#[unsafe(no_mangle)]
// android-activity declares it `extern "Rust"` and calls it by this name, handing the app over.
#[allow(clippy::no_mangle_with_rust_abi, clippy::needless_pass_by_value)]
fn android_main(app: AndroidApp) {
    crate::crashes::app_thread();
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

/// Whether Back has something of the app's to close (`BackChain.back`): Java hands it to the app only then, and the
/// app goes behind what was there before it otherwise, kept as it is.
pub static WANTS_BACK: AtomicBool = AtomicBool::new(false);

/// How often Back was pressed while it was the app's, and the app has not closed anything for it yet: by its key, or by Android 16's
/// own asking, which sends none. One road for both, so that no press closes two things.
pub static BACK_PRESSED: AtomicI32 = AtomicI32::new(0);

/// Android asked for the page to be drawn anew, and waits to hear that it is (`NeueActivity.surfaceRedrawNeededAsync`).
pub static REDRAW: AtomicBool = AtomicBool::new(false);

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

/// `NeueActivity.backPressed()`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_NeueActivity_backPressed(_env: *mut c_void, _class: *mut c_void) {
    BACK_PRESSED.fetch_add(1, Ordering::SeqCst);
    wake();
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

/// `Keys.java`'s class, held from when the library was loaded: a thread of Rust's own finds only the system's classes.
static KEYS: OnceLock<Global<JClass<'static>>> = OnceLock::new();

/// `Rust.keys(Keys.class)`: who shuts the person's keys away.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_keys<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    keys: JClass<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let _ = KEYS.set(env.new_global_ref(keys)?);
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// `does` with Java, on whichever thread asks. One of ours keeps its own name there, in a crash's report and in what a person reads of
/// what the app is at: attached without it, it would be "Thread-6".
pub(crate) fn attached<T, E: From<jni::errors::Error>>(
    vm: &JavaVM,
    does: impl FnOnce(&mut Env<'_>) -> Result<T, E>,
) -> Result<T, E> {
    let name = std::thread::current().name().map(JNIString::new);
    let named = || match &name {
        Some(name) => AttachConfig::new().thread_name(name),
        None => AttachConfig::new(),
    };
    vm.attach_current_thread_with_config(named, Some(jni::DEFAULT_LOCAL_FRAME_CAPACITY), does)
}

/// `Keys.shut(bytes)`, or `Keys.open(bytes)`: what the Android Keystore makes of them; none when it would not, with nothing
/// said of why, since a word of it could be a word of theirs.
pub fn keystore(open: bool, bytes: &[u8]) -> Option<Vec<u8>> {
    let (vm, keys) = (JavaVM::singleton().ok()?, KEYS.get()?);
    let how = if open { jni_str!("open") } else { jni_str!("shut") };
    let made = attached(&vm, |env| -> jni::errors::Result<Option<Vec<u8>>> {
        let bytes = env.byte_array_from_slice(bytes)?;
        let made = env.call_static_method(keys, how, jni_sig!("([B)[B"), &[JValue::Object(&bytes)])?.l()?;
        if made.is_null() {
            return Ok(None);
        }
        let made = JByteArray::cast_local(env, made)?;
        env.convert_byte_array(&made).map(Some)
    });
    made.ok().flatten()
}

/// `Keys.lost(kept)`: whether the Keystore answered and can never open `kept`. One that would not answer has lost nothing.
pub fn keystore_lost(kept: &[u8]) -> bool {
    let (Ok(vm), Some(keys)) = (JavaVM::singleton(), KEYS.get()) else { return false };
    let lost = attached(&vm, |env| -> jni::errors::Result<bool> {
        let kept = env.byte_array_from_slice(kept)?;
        env.call_static_method(keys, jni_str!("lost"), jni_sig!("([B)Z"), &[JValue::Object(&kept)])?.z()
    });
    lost.unwrap_or(false)
}

/// `PictureRead.java`'s class, held as [`KEYS`] is.
static PICTURES: OnceLock<Global<JClass<'static>>> = OnceLock::new();

/// `Rust.pictures(PictureRead.class)`: who reads the kinds of picture that only Android does.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_pictures<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    pictures: JClass<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        if PICTURES.set(env.new_global_ref(pictures)?).is_ok() {
            neue_pages::faces::read_by_the_system(picture);
        }
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// `PictureRead.kept(bytes)`: a picture the app cannot read, made a PNG or a JPEG by Android's own decoder; none where it does not read it.
fn picture(bytes: &[u8]) -> Option<Vec<u8>> {
    let (vm, pictures) = (JavaVM::singleton().ok()?, PICTURES.get()?);
    let made = attached(&vm, |env| -> jni::errors::Result<Option<Vec<u8>>> {
        let bytes = env.byte_array_from_slice(bytes)?;
        let with = [JValue::Object(&bytes)];
        let made = env.call_static_method(pictures, jni_str!("kept"), jni_sig!("([B)[B"), &with)?.l()?;
        if made.is_null() {
            return Ok(None);
        }
        let made = JByteArray::cast_local(env, made)?;
        env.convert_byte_array(&made).map(Some)
    });
    made.ok().flatten()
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

/// `Rust.phoneKeys(keys, context)`: the class that keeps the phone's keys for the remote, and the app's context it asks by.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_phoneKeys<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    keys: JClass<'local>,
    context: JObject<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        crate::remote_keys::kept_by(env.new_global_ref(keys)?, env.new_global_ref(context)?);
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// `Rust.approved(ask, outcome, words, signature)`: how the owner answered an approval's prompt.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_approved<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    ask: i64,
    outcome: i32,
    words: JString<'local>,
    signature: JByteArray<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let signature = if signature.is_null() { None } else { Some(env.convert_byte_array(&signature)?) };
        crate::remote_keys::answered(ask, crate::approvals::answer(outcome, &words.try_to_string(env)?, signature));
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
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

/// `Rust.lent(files, id, inside)`: the document `id` of the data folder lent to the Files app, or what is `inside` it: a line
/// each ([`neue_host::lent::Row`]); null when it is not there or may not be seen.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_lent<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    files: JString<'local>,
    id: JString<'local>,
    inside: u8,
) -> JString<'local> {
    env.with_env(|env| -> jni::errors::Result<JString<'local>> {
        let (files, id) = (files.try_to_string(env)?, id.try_to_string(env)?);
        match crate::lent::said(&files, &id, inside != 0) {
            Some(lines) => env.new_string(lines),
            None => Ok(JString::default()),
        }
    })
    .resolve::<LogErrorAndDefault>()
}

/// `Rust.lentOpen(files, id, mode)`: a file of it opened to be read, as a descriptor that is Java's to close; -1 for none.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_lentOpen<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    files: JString<'local>,
    id: JString<'local>,
    mode: JString<'local>,
) -> i32 {
    env.with_env(|env| -> jni::errors::Result<i32> {
        let (files, id, mode) = (files.try_to_string(env)?, id.try_to_string(env)?, mode.try_to_string(env)?);
        // One more than itself, so that what went wrong, which is nought, is none too.
        Ok(crate::lent::opened(&files, &id, &mode).map_or(0, |file| file.into_raw_fd() + 1))
    })
    .resolve::<LogErrorAndDefault>()
        - 1
}

/// `Rust.lentUnder(parent, child)`: whether one document of it is somewhere under another.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_lentUnder<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    parent: JString<'local>,
    child: JString<'local>,
) -> u8 {
    env.with_env(|env| -> jni::errors::Result<u8> {
        Ok(u8::from(neue_host::lent::under(&parent.try_to_string(env)?, &child.try_to_string(env)?)))
    })
    .resolve::<LogErrorAndDefault>()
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

/// `Rust.wrote(telling, text, from, to, making, made, after)`: what the input method holds ([`crate::typing`]).
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_wrote<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    telling: i64,
    text: JString<'local>,
    from: i32,
    to: i32,
    making: i32,
    made: i32,
    after: i64,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        crate::typing::wrote(telling, text.try_to_string(env)?, (from, to), (making, made), after);
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
    wake();
}

/// `Rust.most(ask)`: the most the file an ask brings may hold ([`crate::limits`]).
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_most<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    ask: i32,
) -> i64 {
    i64::try_from(crate::limits::most(&crate::asks::opens(ask))).unwrap_or(i64::MAX)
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

/// `Rust.words(bytes)`: a deck file's words, whichever encoding it was saved in (`DeckFile.text`).
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_words<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    bytes: JByteArray<'local>,
) -> JString<'local> {
    env.with_env(|env| -> jni::errors::Result<JString<'local>> {
        let words = deck_file::text(&env.convert_byte_array(&bytes)?);
        JString::from_str(env, words)
    })
    .resolve::<LogErrorAndDefault>()
}

/// `Rust.pictureAt(html, text)`: the address of the picture a browser let go of ([`neue_pages::brought::link`]), and the app told
/// that it is being fetched; null where there is none.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_pictureAt<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    html: JString<'local>,
    text: JString<'local>,
) -> JString<'local> {
    env.with_env(|env| -> jni::errors::Result<JString<'local>> {
        let (html, text) = (html.try_to_string(env)?, text.try_to_string(env)?);
        let Some(address) = neue_pages::brought::link(&html, &text) else { return Ok(JString::default()) };
        crate::asks::answered(crate::asks::what::LINKED, crate::asks::outcome::DONE, String::new(), String::new());
        wake();
        env.new_string(address)
    })
    .resolve::<LogErrorAndDefault>()
}

/// `Rust.fetched(address)`: what is at a picture's address, waited for on Java's own thread; null where nothing came.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_fetched<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    address: JString<'local>,
) -> JByteArray<'local> {
    env.with_env(|env| -> jni::errors::Result<JByteArray<'local>> {
        match crate::fetch::dropped(&address.try_to_string(env)?) {
            Some(bytes) => env.byte_array_from_slice(&bytes),
            None => Ok(JByteArray::default()),
        }
    })
    .resolve::<LogErrorAndDefault>()
}

/// `Rust.picked(ask, name, bytes)`: a file the person chose, or the picture on the clipboard.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_picked<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    ask: i32,
    name: JString<'local>,
    bytes: JByteArray<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        crate::asks::picked(ask, name.try_to_string(env)?, env.convert_byte_array(&bytes)?);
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

/// `Rust.picture(number, bytes, length, taken)`: a camera's picture, a JPEG, and when it was taken, in ns by its own clock.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_picture<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    number: i64,
    bytes: JByteArray<'local>,
    length: i32,
    taken: i64,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let mut read = vec![0i8; usize::try_from(length).unwrap_or_default()];
        bytes.get_region(env, 0, &mut read)?;
        if let Some((number, phone)) = numbered(number) {
            phone.told(number, Told::Picture(read.into_iter().map(i8::cast_unsigned).collect(), taken));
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

/// `Rust.still(still)`: whether the person removed the system's animations.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_still<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    still: u8,
) {
    crate::handed::still(still != 0);
}

/// `Rust.takenOut(began, ended)`: Android ended the run before this one while nobody looked at it.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_takenOut<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    began: i64,
    ended: i64,
) {
    crate::crashes::take_out(began, ended);
}

/// `Rust.trim(level)`: Android wants memory back.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_trim<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    level: i32,
) {
    crate::handed::trim(level);
}

/// `Rust.reading(on, speaks)`: whether anything that reads the screen is on, and whether a person listens to it.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_reading<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    on: u8,
    speaks: u8,
) {
    crate::reader::reading(on != 0, speaks != 0);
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

/// `Rust.stops()`: how many stops the app's thread has done with.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_stops<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> i64 {
    i64::try_from(STOPS.done()).unwrap_or(i64::MAX)
}

/// `Rust.kept(before)`: Android's own thread, waiting until the stop it handed on is done with ([`crate::stops`]).
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_kept<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    before: i64,
) {
    let kept = STOPS.follows(u64::try_from(before).unwrap_or(0), LONGEST);
    let came = if kept { "all is kept" } else { "Android was not kept waiting until all was kept" };
    crate::log::say(crate::log::LIFE, &format!("out of sight: {came}"));
}

/// `Rust.network()`: the device is on a network, another than before or the first.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_network<'local>(_env: EnvUnowned<'local>, _class: JClass<'local>) {
    crate::handed::network();
}

/// `Rust.size(wide, tall, panelWide, panelTall, dpi)`: how large the display is, in pixels, and its dots an inch.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_size<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    wide: i32,
    tall: i32,
    panel_wide: i32,
    panel_tall: i32,
    dpi: i32,
) {
    crate::handed::sized(crate::turns::Size { most: (wide, tall), panel: (panel_wide, panel_tall), dpi });
}

/// `Rust.firstWay()`: how the screen may turn before the settings are read (`applyOrientation(null)`).
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_firstWay<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    env.with_env(|env| -> jni::errors::Result<JString<'local>> { JString::from_str(env, crate::handed::first_way()) })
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
    attached(&vm, |env| -> jni::errors::Result<i64> {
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

/// What makes the adapter on the view it is handed.
type Makes = Box<dyn FnOnce(&mut Env<'_>, &JObject<'_>)>;

thread_local! {
    /// What [`Java_rs_neue_preview_Rust_reads`] is to do on this thread, which asked for it just before.
    static MAKES: RefCell<Option<Makes>> = const { RefCell::new(None) };
}

/// `Rust.reads(page)`: from inside a call of Java's the APK's own classes are found, as AccessKit's has to be.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_reads<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    page: JObject<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        if let Some(makes) = MAKES.take() {
            makes(env, &page);
        }
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// AccessKit's adapter on the view `app`'s activity draws its page in (`NeueActivity.reads()`), asking `wanted` for the page and
/// handing `kept` what is asked of it, both on Android's own thread.
pub fn reads(
    app: &AndroidApp,
    wanted: impl accesskit::ActivationHandler + Send + 'static,
    kept: impl accesskit::ActionHandler + Send + 'static,
) -> Result<InjectingAdapter, String> {
    let made = Rc::new(RefCell::new(None));
    let to = Rc::clone(&made);
    MAKES.set(Some(Box::new(move |env, page| {
        *to.borrow_mut() = Some(InjectingAdapter::new(env, page, wanted, kept));
    })));
    let vm = JavaVM::singleton().map_err(|why| format!("no Java VM: {why}"))?;
    attached(&vm, |env| -> jni::errors::Result<()> {
        // SAFETY: the activity's global reference, as in `ask`.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        env.call_method(&activity, jni_str!("reads"), jni_sig!("()V"), &[])?;
        Ok(())
    })
    .map_err(|why: jni::errors::Error| why.to_string())?;
    made.take().ok_or_else(|| "the adapter was not made".to_owned())
}

/// `NeueActivity.ask(what, first, second)` on the activity `app` is: a picker, the camera, a document to write or the
/// share sheet, which Java answers through [`Java_rs_neue_preview_Rust_answered`] and the others.
pub fn ask(app: &AndroidApp, what: i32, first: &str, second: &str) -> Result<(), String> {
    let vm = JavaVM::singleton().map_err(|why| format!("no Java VM: {why}"))?;
    attached(&vm, |env| -> jni::errors::Result<()> {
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

/// `NeueActivity.give(what, name, type, bytes)`: a file of `bytes` to the share sheet, answered as an ask is.
pub fn give(app: &AndroidApp, what: i32, (name, mime): (&str, &str), bytes: &[u8]) -> Result<(), String> {
    let vm = JavaVM::singleton().map_err(|why| format!("no Java VM: {why}"))?;
    attached(&vm, |env| -> jni::errors::Result<()> {
        // SAFETY: the activity's global reference, as in `ask`.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let (name, mime) = (JString::from_str(env, name)?, JString::from_str(env, mime)?);
        let bytes = env.byte_array_from_slice(bytes)?;
        env.call_method(
            &activity,
            jni_str!("give"),
            jni_sig!("(ILjava/lang/String;Ljava/lang/String;[B)V"),
            &[JValue::Int(what), JValue::Object(&name), JValue::Object(&mime), JValue::Object(&bytes)],
        )?;
        Ok(())
    })
    .map_err(|why: jni::errors::Error| why.to_string())
}

/// `Places.java`'s one object, whose functions any thread may call and wait for: a thread of Rust's own finds no class of
/// the app's by name, so the activity hands it over.
static PLACES: OnceLock<Global<JObject<'static>>> = OnceLock::new();

/// `Rust.places(places)`: what the threads ask of the system, once a process.
#[unsafe(no_mangle)]
pub extern "system" fn Java_rs_neue_preview_Rust_places<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    places: JObject<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        // An activity made again brings another, no different from the first.
        let _ = PLACES.set(env.new_global_ref(places)?);
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// `does` with `Places.java`'s object. An error is what went wrong by its exception's name: its message may name the
/// person's folder.
fn places<T>(does: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>) -> Result<T, String> {
    let places = PLACES.get().ok_or("the app is not ready")?;
    let vm = JavaVM::singleton().map_err(|_| "the app is not ready")?;
    attached(&vm, |env| does(env, places.as_ref())).map_err(|why: jni::errors::Error| match why {
        jni::errors::Error::CaughtJavaException { name, .. } => {
            name.rsplit(['.', '$']).next().unwrap_or_default().to_string()
        }
        _ => "the system did not answer".to_string(),
    })
}

/// Whether what the device is on the network by costs nothing (`Platform.onUnmeteredNetwork`); not, where it does not say.
pub fn unmetered() -> bool {
    places(|env, places| env.call_method(places, jni_str!("unmetered"), jni_sig!("()Z"), &[])?.z()).unwrap_or(false)
}

/// An answer of words, one after another.
fn words(env: &mut Env, answer: JObject) -> jni::errors::Result<Vec<String>> {
    let answer = env.cast_local::<JObjectArray<JString>>(answer)?;
    let mut out = Vec::new();
    for i in 0..answer.len(env)? {
        let word = answer.get_element(env, i)?;
        out.push(word.try_to_string(env)?);
        // A folder may hold thousands, and Java keeps a thread's own references until it lets go of them.
        env.delete_local_ref(word);
    }
    Ok(out)
}

/// An answer of bytes; none where Java gave none.
fn bytes(env: &mut Env, answer: JObject) -> jni::errors::Result<Option<Vec<u8>>> {
    if answer.is_null() {
        return Ok(None);
    }
    let answer = env.cast_local::<JByteArray>(answer)?;
    env.convert_byte_array(answer).map(Some)
}

/// `DocumentsContract.getTreeDocumentId(tree)`.
pub fn tree_root(tree: &str) -> Result<String, String> {
    places(|env, places| {
        let tree = JString::from_str(env, tree)?;
        let (name, of) = (jni_str!("root"), jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"));
        let root = env.call_method(places, name, of, &[JValue::Object(&tree)])?.l()?;
        env.cast_local::<JString>(root)?.try_to_string(env)
    })
}

/// What is in the folder `id`: an id, a name and `folder` or `file`, one after another.
pub fn tree_children(tree: &str, id: &str) -> Result<Vec<String>, String> {
    places(|env, places| {
        let (tree, id) = (JString::from_str(env, tree)?, JString::from_str(env, id)?);
        let (name, of) = (jni_str!("children"), jni_sig!("(Ljava/lang/String;Ljava/lang/String;)[Ljava/lang/String;"));
        let all = env.call_method(places, name, of, &[JValue::Object(&tree), JValue::Object(&id)])?.l()?;
        words(env, all)
    })
}

/// A folder or an empty file made: its id and its name.
pub fn tree_make(tree: &str, parent: &str, called: &str, folder: bool) -> Result<Vec<String>, String> {
    places(|env, places| {
        let tree = JString::from_str(env, tree)?;
        let (parent, called) = (JString::from_str(env, parent)?, JString::from_str(env, called)?);
        let given = [JValue::Object(&tree), JValue::Object(&parent), JValue::Object(&called), JValue::Bool(folder)];
        let of = jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)[Ljava/lang/String;");
        let made = env.call_method(places, jni_str!("make"), of, &given)?.l()?;
        words(env, made)
    })
}

/// The document `id` renamed: its id from now on, and its name.
pub fn tree_rename(tree: &str, id: &str, called: &str) -> Result<Vec<String>, String> {
    places(|env, places| {
        let tree = JString::from_str(env, tree)?;
        let (id, called) = (JString::from_str(env, id)?, JString::from_str(env, called)?);
        let given = [JValue::Object(&tree), JValue::Object(&id), JValue::Object(&called)];
        let of = jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)[Ljava/lang/String;");
        let made = env.call_method(places, jni_str!("rename"), of, &given)?.l()?;
        words(env, made)
    })
}

/// The file `id`, whole; none where it is larger than `most`.
pub fn tree_read(tree: &str, id: &str, most: u64) -> Result<Option<Vec<u8>>, String> {
    places(|env, places| {
        let (tree, id) = (JString::from_str(env, tree)?, JString::from_str(env, id)?);
        let most = JValue::Long(i64::try_from(most).unwrap_or(i64::MAX));
        let (name, of) = (jni_str!("read"), jni_sig!("(Ljava/lang/String;Ljava/lang/String;J)[B"));
        let read = env.call_method(places, name, of, &[JValue::Object(&tree), JValue::Object(&id), most])?.l()?;
        bytes(env, read)
    })
}

/// The file `id` made to hold `holds` and nothing else.
pub fn tree_write(tree: &str, id: &str, holds: &[u8]) -> Result<(), String> {
    places(|env, places| {
        let (tree, id) = (JString::from_str(env, tree)?, JString::from_str(env, id)?);
        let holds = env.byte_array_from_slice(holds)?;
        let given = [JValue::Object(&tree), JValue::Object(&id), JValue::Object(&holds)];
        env.call_method(places, jni_str!("write"), jni_sig!("(Ljava/lang/String;Ljava/lang/String;[B)V"), &given)?;
        Ok(())
    })
}

/// The document `id` taken away.
pub fn tree_delete(tree: &str, id: &str) -> Result<(), String> {
    places(|env, places| {
        let (tree, id) = (JString::from_str(env, tree)?, JString::from_str(env, id)?);
        let given = [JValue::Object(&tree), JValue::Object(&id)];
        env.call_method(places, jni_str!("delete"), jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"), &given)?;
        Ok(())
    })
}
