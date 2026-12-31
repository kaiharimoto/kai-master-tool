//! The few scripts the study's browser runs in a page to read it (`PageScripts.kt`): each gives back JSON, and none changes the
//! page but for a mark on what can be pressed or was kept, so a number names the same thing when it is asked for again. Each
//! file of `scripts/` was Kotlin's own text; the login, the links, the pictures and the listening are ours since.

/// A script that may ask for the page to be scrolled whole first.
macro_rules! over_the_whole {
    ($script:literal) => {
        concat!("(async () => {\n", include_str!("scripts/whole.js"), "  return ", include_str!($script), ";\n})()")
    };
}

/// The pressable elements a person could see, marked with their numbers.
pub const ELEMENTS: &str = include_str!("scripts/elements.js");
/// Every link, its words and its whole address, those too that come as the page is scrolled.
pub const LINKS: &str = over_the_whole!("scripts/links.js");
/// The page's pictures, scrolled through so each is loaded, and marked with their numbers.
pub const PICTURES: &str = over_the_whole!("scripts/pictures.js");
/// The page's HTML with each marked picture replaced by its number.
pub const MARKED_HTML: &str = include_str!("scripts/marked_html.js");
/// Whether the page has loaded, and how much it says.
pub const SETTLED: &str = include_str!("scripts/settled.js");
/// Whether the page asks to log in.
pub const ASKS_LOGIN: &str = include_str!("scripts/asks_login.js");
/// Whether it holds a video.
pub const VIDEO: &str = include_str!("scripts/video.js");
/// Its video: where it is, how long, how far.
pub const VIDEO_INFO: &str = include_str!("scripts/video_info.js");
/// Every caption of its video.
pub const CAPTIONS: &str = include_str!("scripts/captions.js");
/// The sound recorded since it was last asked for.
pub const TAKE_SOUND: &str = include_str!("scripts/take_sound.js");
/// The recording and the video stopped.
pub const STOP_LISTENING: &str = include_str!("scripts/stop_listening.js");
/// `PageScripts.HTML`.
pub const HTML: &str = "document.documentElement.outerHTML";
/// `PageScripts.HERE`.
pub const HERE: &str = include_str!("scripts/here.js");
/// `PageScripts.RATIO`.
pub const RATIO: &str = "window.devicePixelRatio || 1";

/// The app's own, in the place of `CENTRE`: where to press, what is over it, and what the press would reach.
const PRESS: &str = include_str!("scripts/press.js");
const AT: &str = include_str!("scripts/at.js");
const START_LISTENING: &str = include_str!("scripts/start_listening.js");

/// `at(x, y)`: the pressable element at a point of the page, marked.
pub fn at(x: f64, y: f64) -> String {
    AT.replace("%x%", &format!("{x:?}")).replace("%y%", &format!("{y:?}"))
}

/// Where to press what is numbered so and all that would hear it, or what is over it.
pub fn press(number: i32) -> String {
    PRESS.replace("%ref%", &number.to_string())
}

/// `startListening(rate)`: the video played from its start, its sound recorded as it goes.
pub fn start_listening(rate: f64) -> String {
    START_LISTENING.replace("%rate%", &format!("{rate:?}"))
}

/// `scroll(down)`.
pub fn scroll(down: bool) -> String {
    format!("window.scrollBy(0, {}Math.round(window.innerHeight * 0.85)); true", if down { "" } else { "-" })
}
