//! What a course's study needs of this computer (`neue_pages::study::ways`): the person's own browser, a model of its own for
//! each step, the clock and the log.

use std::any::Any;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use neue_ai::connect::{self, Keys, With};
use neue_ai::mcp_desk;
use neue_ai::private_folders;
use neue_ai::talk::window;
use neue_ai::traces::{Clock, Traces};
use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::course::browse_guard::PageElement;
use neue_core::ai::course::page_snapshot::PageImage;
use neue_core::ai::course::transcript::Line;
use neue_core::ai::course::web_surface::{Fault, Judge, Loaded, Received, Video, WebSurface};
use neue_core::ai::trace::run_trace;
use neue_net::browser::{self, Asked, Browser, Launch, STOPPED, finder};
use neue_net::live::Stop;
use neue_pages::library::{day, now};
use neue_pages::study::halt::{Also, Halt};
use neue_pages::study::ways::{Model, Wanted, Ways};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

/// `CourseStudies.PROFILE`: the study's browser profile, with the person's login to the course: on this device alone.
const PROFILE: &str = "browser";
/// What a build without a voice model that listens says.
const DEAF: &str = "This version cannot listen to a video yet. The app you have now can.";

/// The keys, as Ai's connections ask for them.
struct Kept(Secrets);

impl Keys for Kept {
    fn get(&self, name: &str) -> Option<String> {
        self.0.get(name)
    }

    fn all(&self) -> Vec<String> {
        self.0.values()
    }
}

struct Here;

impl Clock for Here {
    fn now(&self) -> i64 {
        now()
    }

    fn today(&self) -> String {
        day(now())
    }
}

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
    root: DataRoot,
    keys: Arc<dyn Keys>,
    traces: Traces,
    version: String,
}

impl Desk {
    /// With the app's folder, its keys, and the version its tools' server says.
    pub fn new(root: DataRoot, secrets: Secrets, version: &str) -> Self {
        let traces = Traces::new(root.clone(), Arc::new(Here));
        Desk { root, keys: Arc::new(Kept(secrets)), traces, version: version.to_string() }
    }

    fn folder(&self, name: &str) -> Result<PathBuf, String> {
        self.root.file_path(name).map_err(|why| why.to_string())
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
        let Wanted { connection, offered, runners, of: (mode, about), sends_effort, halt, .. } = wanted;
        let stop = Stop::new();
        let ends = stop.clone();
        let halts = halt.also(Box::new(move || ends.stop()));
        let served = if connect::runs_as_cli(&connection) {
            let runners = Box::new(move || runners());
            let served = mcp_desk::own(&self.version, offered, runners);
            Some(served.map_err(|_| "The app could not open the tools to the command-line app.")?)
        } else {
            None
        };
        let (work, pictures) = (self.folder(private_folders::CLI_RUN)?, self.folder("ai")?);
        let backend = connect::backend(
            &connection,
            With {
                keys: Arc::clone(&self.keys),
                folders: (&work, &pictures),
                reaches: served.as_ref().map(|s| s.reaches().clone()),
                stop,
                now,
                sends_effort,
            },
        )?;
        // A course's id is its address's last words: the trace keeps a hash of it, never what was studied. A lab's run is its own.
        let session = if mode.starts_with("lab") { about } else { run_trace::session("course", &about) };
        let tracing = self.traces.begin(mode, &session, &connection);
        let mut tracing = Some(tracing);
        let trace = Box::new(move |event: &AgentEvent| {
            if let Some(run) = &tracing {
                run.event(event);
            }
            // One let go of before its end was stopped.
            if matches!(event, AgentEvent::Done { .. } | AgentEvent::Failed { .. })
                && let Some(run) = tracing.take()
            {
                run.end(false);
            }
        });
        let held: Box<dyn Any> = Box::new((halts, served));
        Ok(Model { backend, budget: window(&connection), trace, held })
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
