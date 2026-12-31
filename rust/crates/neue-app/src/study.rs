//! What a course's study needs of this computer (`neue_pages::study::ways`): the person's own browser, a model of its own for
//! each step, the clock and the log.

use std::hash::{BuildHasher, Hasher, RandomState};
use std::time::Duration;

use neue_core::ai::course::browse_guard::PageElement;
use neue_core::ai::course::page_snapshot::PageImage;
use neue_core::ai::course::transcript::Line;
use neue_core::ai::course::web_surface::{Fault, Judge, Loaded, Received, Video, WebSurface};
use neue_net::browser::{self, Asked, Browser, Launch, STOPPED, finder};
use neue_net::live::Stop;
use neue_pages::library::now;
use neue_pages::study::halt::{Also, Halt};
use neue_pages::study::ways::{Model, Wanted, Ways};
use neue_profile::DataRoot;
use neue_runs::apart::Apart;
use neue_store::secrets::Secrets;

/// `CourseStudies.PROFILE`: the study's browser profile, with the person's login to the course: on this device alone.
const PROFILE: &str = "browser";
/// What a build without a voice model that listens says.
const DEAF: &str = "This version cannot listen to a video yet. The app you have now can.";

/// What came of asking the browser, as a study hears it: a stop is a stop, and no fault of the browser's.
fn came<T>(asked: Asked<T>) -> Result<T, Fault> {
    asked.map_err(|why| if why == STOPPED { Fault::Stopped } else { Fault::Said(why) })
}

fn loaded(at: browser::Loaded) -> Loaded {
    Loaded { url: at.url, title: at.title }
}

/// The study's browser, ended with the job it is open for.
struct Surface {
    browser: Browser,
    _halts: Also,
}

impl WebSurface for Surface {
    fn open(&mut self, url: &str, referrer: Option<&str>) -> Result<Loaded, Fault> {
        came(self.browser.open(url, referrer)).map(loaded)
    }

    fn here(&mut self) -> Result<Loaded, Fault> {
        came(self.browser.here()).map(loaded)
    }

    fn asks_login(&mut self) -> Result<bool, Fault> {
        came(self.browser.asks_login())
    }

    fn open_receiving(
        &mut self,
        url: &str,
        wanted: &dyn Fn(&str) -> bool,
        within: Duration,
    ) -> Result<Received, Fault> {
        let (at, body) = came(self.browser.open_receiving(url, wanted, within))?;
        Ok(Received { loaded: loaded(at), body })
    }

    fn html(&mut self) -> Result<String, Fault> {
        came(self.browser.html())
    }

    fn links(&mut self) -> Result<Vec<(String, String)>, Fault> {
        came(self.browser.links())
    }

    fn elements(&mut self) -> Result<Vec<PageElement>, Fault> {
        came(self.browser.elements())
    }

    fn element_at(&mut self, x: i32, y: i32) -> Result<Option<PageElement>, Fault> {
        came(self.browser.element_at(x, y))
    }

    fn press(&mut self, handle: i32, judge: Judge<'_>) -> Result<Option<String>, Fault> {
        let asks = |all: &[PageElement]| Ok(judge(all, &loaded(self.browser.here()?)));
        came(self.browser.press(handle, &asks))
    }

    fn scroll(&mut self, down: bool) -> Result<(), Fault> {
        came(self.browser.scroll(down))
    }

    fn screenshot(&mut self) -> Result<Vec<u8>, Fault> {
        came(self.browser.screenshot())
    }

    fn has_video(&mut self) -> Result<bool, Fault> {
        came(self.browser.has_video())
    }

    fn pictures(&mut self) -> Vec<PageImage> {
        self.browser.pictures()
    }

    fn marked_html(&mut self) -> Result<String, Fault> {
        came(self.browser.marked_html())
    }

    fn resource(&mut self, url: &str) -> Result<Option<Vec<u8>>, Fault> {
        came(self.browser.resource(url))
    }

    fn video(&mut self) -> Result<Option<Video>, Fault> {
        let of = |v: browser::Video| {
            let [x, y, w, h] = v.area;
            let (frame, duration, time) = (v.frame, v.duration, v.time);
            Video { frame, duration, time, ended: v.ended, paused: v.paused, protected: v.protected, x, y, w, h }
        };
        Ok(came(self.browser.video())?.map(of))
    }

    fn captions(&mut self) -> Result<Vec<(f64, String)>, Fault> {
        came(self.browser.captions())
    }

    fn listen(&mut self, rate: f64) -> Result<String, Fault> {
        came(self.browser.listen(rate))
    }

    fn take_sound(&mut self) -> Result<Vec<Vec<u8>>, Fault> {
        came(self.browser.take_sound())
    }

    fn stop_listening(&mut self) -> Result<(), Fault> {
        came(self.browser.stop_listening())
    }

    fn video_frame(&mut self, scale: f64) -> Result<Option<Vec<u8>>, Fault> {
        came(self.browser.video_frame(scale))
    }

    fn alive(&mut self) -> bool {
        self.browser.alive()
    }

    fn close(&mut self) {
        self.browser.close();
    }
}

/// This computer's ways.
pub struct Desk {
    apart: Apart,
}

impl Desk {
    /// With the app's folder, its keys, and the version its tools' server says.
    pub fn new(root: DataRoot, secrets: Secrets, version: &str) -> Self {
        Desk { apart: Apart::new(root, secrets, version, true) }
    }
}

impl Ways for Desk {
    fn missing(&self, custom: &str) -> Option<String> {
        finder::find(custom).is_none().then(|| finder::MISSING.to_string())
    }

    fn launch(&self, root: &DataRoot, start: &str, custom: &str, halt: &Halt) -> Result<Box<dyn WebSurface>, Fault> {
        let program = finder::find(custom).ok_or_else(|| Fault::Said(finder::MISSING.into()))?;
        let profile = root.file_path(PROFILE).map_err(|why| Fault::Said(why.to_string()))?;
        let stop = Stop::new();
        let ends = stop.clone();
        let halts = halt.also(Box::new(move || ends.stop()));
        let how = Launch { program: &program, profile: &profile, start, visible: true, extra: &[] };
        let browser = came(browser::launch(how, stop))?;
        Ok(Box::new(Surface { browser, _halts: halts }))
    }

    fn model(&self, wanted: Wanted) -> Result<Model, String> {
        self.apart.model(wanted)
    }

    fn deaf(&self, _model: &str) -> Option<String> {
        Some(DEAF.to_string())
    }

    fn transcribe(&self, _: &[u8], _: &str, _: f64, _: &Halt) -> Result<Vec<Line>, String> {
        Err(DEAF.to_string())
    }

    fn event(&self, words: &str) {
        crate::crashes::event(words);
    }

    fn now(&self) -> i64 {
        now()
    }

    fn chance(&self) -> f64 {
        // When a page is loaded is nothing secret: the standard library's hasher, which the system's own chance keys.
        let drawn = RandomState::new().build_hasher().finish();
        // 53 bits, which a double holds whole.
        let whole = u32::try_from(drawn >> 32).unwrap_or(0);
        f64::from(whole) / (f64::from(u32::MAX) + 1.0)
    }
}
