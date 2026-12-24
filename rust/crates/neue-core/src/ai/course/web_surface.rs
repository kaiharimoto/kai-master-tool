//! The browser a course study reads in (`WebSurface`): the person's own Chrome or Edge on the desk, run by the app in a profile of
//! its own, where the person logs in to the course once and the study reads it as they would. What it may load and press is
//! [`browse_guard`](super::browse_guard)'s to decide, before it is asked here: this is the hand, not the judgment. Whoever has
//! such a browser says how ([`WebSurface`]); the desk's is `neue_net::browser`.

use std::time::Duration;

use super::browse_guard::PageElement;
use super::page_snapshot::PageImage;

/// Why something asked of the browser did not come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// What went wrong, in words. A browser that does not answer is one of these, never a stop.
    Said(String),
    /// Whoever asked wants no more of it: paused, stopped, or the app is closing.
    Stopped,
}

impl From<String> for Fault {
    fn from(why: String) -> Self {
        Fault::Said(why)
    }
}

/// `Loaded`: where a page ended up, and its title.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Loaded {
    /// Its address.
    pub url: String,
    /// Its title.
    pub title: String,
}

/// `Received`: a page opened, and what it was sent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Received {
    /// Where it ended up.
    pub loaded: Loaded,
    /// The body of the first response asked for; none when none came in time.
    pub body: Option<String>,
}

/// `Video`: a page's video, or another site's player it embeds.
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(clippy::struct_excessive_bools)] // What the player says of itself, each read alone.
pub struct Video {
    /// Another site's player the video is in, by its address: the study opens it on its own. Empty when it is here.
    pub frame: String,
    /// How long it is, in seconds.
    pub duration: f64,
    /// Where it stands.
    pub time: f64,
    /// Whether it is over.
    pub ended: bool,
    /// Whether it stands still.
    pub paused: bool,
    /// A protected video: it plays, but its sound cannot be recorded.
    pub protected: bool,
    /// Its box's left edge, in CSS pixels.
    pub x: f64,
    /// Its top.
    pub y: f64,
    /// How wide it is.
    pub w: f64,
    /// How tall.
    pub h: f64,
}

/// Why what a press would reach, on the page as it stands, is never pressed; or nothing.
pub type Judge<'a> = &'a dyn Fn(&[PageElement], &Loaded) -> Option<String>;

/// `WebSurface`: one browser and its one page. Every call waits for what it asks, off the window's thread.
pub trait WebSurface: Send {
    /// Loads `url` and waits until it has settled. `referrer`: the page it was embedded in. A page that could not load at all is a
    /// fault, with the browser's own reason (`net::ERR_…`).
    fn open(&mut self, url: &str, referrer: Option<&str>) -> Result<Loaded, Fault>;
    /// Where the page is now.
    fn here(&mut self) -> Result<Loaded, Fault>;
    /// Whether the page asks to log in: a password field, or a "Log in" link or button. One that cannot be asked is a fault, and
    /// never a page that does not ask.
    fn asks_login(&mut self) -> Result<bool, Fault>;
    /// Opens `url` as [`WebSurface::open`] does, and keeps the body of the first response the page itself receives whose address
    /// is `wanted`. The site is asked for nothing: this reads what the browser was sent.
    fn open_receiving(&mut self, url: &str, wanted: &dyn Fn(&str) -> bool, within: Duration)
    -> Result<Received, Fault>;
    /// The page as it is drawn now, scripts run.
    fn html(&mut self) -> Result<String, Fault>;
    /// Every link on the page, its words and its whole address, in page order.
    fn links(&mut self) -> Result<Vec<(String, String)>, Fault>;
    /// What can be pressed on the page now, each with a handle good until the page changes.
    fn elements(&mut self) -> Result<Vec<PageElement>, Fault>;
    /// What can be pressed at a point of the last screenshot, in its pixels; none when nothing is there.
    fn element_at(&mut self, x: i32, y: i32) -> Result<Option<PageElement>, Fault>;
    /// Presses the element `handle` names, as a person's click would, and never what lies over it. `judge` says why it may not
    /// be, or nothing: it is asked of everything the press would reach and of where the page is, with the pointer over it and the
    /// button next. What it said is given back, and nothing was pressed.
    fn press(&mut self, handle: i32, judge: Judge<'_>) -> Result<Option<String>, Fault>;
    /// A screen down, or up.
    fn scroll(&mut self, down: bool) -> Result<(), Fault>;
    /// The page as the browser shows it now, as a PNG.
    fn screenshot(&mut self) -> Result<Vec<u8>, Fault>;
    /// Whether the page holds a video player.
    fn has_video(&mut self) -> Result<bool, Fault>;
    /// The page's pictures in order, each loaded first and marked with its number.
    fn pictures(&mut self) -> Vec<PageImage>;
    /// The page's HTML with each picture numbered replaced by its marker.
    fn marked_html(&mut self) -> Result<String, Fault>;
    /// The bytes of `url` as the page itself received them, never fetched again; none if it did not.
    fn resource(&mut self, url: &str) -> Result<Option<Vec<u8>>, Fault>;
    /// The page's video, or another site's player it embeds.
    fn video(&mut self) -> Result<Option<Video>, Fault>;
    /// Every caption cue of the page's video: seconds and words; a cue at -1 is a whole caption file.
    fn captions(&mut self) -> Result<Vec<(f64, String)>, Fault>;
    /// Plays the video from the start at `rate`, recording its sound as it goes: `ok`, or why it cannot.
    fn listen(&mut self, rate: f64) -> Result<String, Fault>;
    /// The sound recorded since last asked: pieces of one webm file, in order.
    fn take_sound(&mut self) -> Result<Vec<Vec<u8>>, Fault>;
    /// Stops the recording and the video.
    fn stop_listening(&mut self) -> Result<(), Fault>;
    /// A picture of the video's box as it shows now, as a JPEG at `scale` of its size; none when there is none.
    fn video_frame(&mut self, scale: f64) -> Result<Option<Vec<u8>>, Fault>;
    /// Whether the browser is still there: the person may close its window.
    fn alive(&mut self) -> bool;
    /// The browser closed.
    fn close(&mut self);
}
