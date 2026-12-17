//! Lines in the device's log under fixed tags, numbered, so a script can find each step and tell the order they came in
//! (`walk.sh` greps them). Each line is `#<sequence> +<ms since start> <words>`.

use std::ffi::CString;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use winit::platform::android::activity::ndk_sys;

/// The library loaded and `android_main` began, with what it found.
pub const START: &str = "TrialStart";
/// Activity and window life: resumed, suspended, focus, the event loop's end.
pub const LIFE: &str = "TrialLife";
/// A GPU surface made, resized or let go.
pub const SURFACE: &str = "TrialSurface";
/// A frame drawn, and on a surface's first frame what was read back from it.
pub const FRAME: &str = "TrialFrame";
/// A touch, where it landed and what it hit.
pub const TOUCH: &str = "TrialTouch";
/// A key event, with any text it carried.
pub const KEY: &str = "TrialKey";
/// The soft keyboard asked for or put away, and each change the input method reported.
pub const IME: &str = "TrialIme";
/// A panic, said before the process ends.
pub const PANIC: &str = "TrialPanic";

static SEQUENCE: AtomicU64 = AtomicU64::new(0);
static BEGAN: OnceLock<Instant> = OnceLock::new();

/// Starts the clock and says every panic under [`PANIC`] before the default handler runs.
pub fn start() {
    BEGAN.get_or_init(Instant::now);
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        say(PANIC, &info.to_string());
        default(info);
    }));
}

/// One line under `tag`, at the information level.
pub fn say(tag: &str, words: &str) {
    let sequence = SEQUENCE.fetch_add(1, Ordering::SeqCst) + 1;
    let ms = BEGAN.get_or_init(Instant::now).elapsed().as_millis();
    let line = format!("#{sequence} +{ms}ms {words}").replace('\0', "\u{2400}");
    let (Ok(tag), Ok(line)) = (CString::new(tag), CString::new(line)) else { return };
    let info = ndk_sys::android_LogPriority::ANDROID_LOG_INFO.0 as i32;
    // SAFETY: both pointers are to NUL-terminated strings that outlive the call; liblog copies them.
    unsafe {
        ndk_sys::__android_log_write(info, tag.as_ptr(), line.as_ptr());
    }
}
