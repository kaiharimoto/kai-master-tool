//! Ai watches a video (`AiVideo`): Gemini takes a `YouTube` address and watches it on Google's side, frames and sound, whatever
//! model the conversation runs on. The key is the person's own for videos, or a Gemini connection's; with none, its box stands
//! in the chat. What it saw is its maker's and Gemini's words, so it goes to the model in its envelope.
//!
//! How Gemini is reached is the window's to hand over ([`watched_by`]); without it nothing is asked.

use std::sync::{Arc, Mutex, PoisonError};

use neue_core::ai::tool_spec;
use neue_core::ai::video::gemini_video::{self as gemini, BASE, FALLBACK_MODEL};
use neue_core::ai::video::you_tube;
use neue_core::ai::web::untrusted;
use neue_core::ai::wire::unreachable::{self, Fault};
use neue_core::ai::withheld;
use neue_core::json::Object;
use neue_core::kotlin;

use super::{Answer, Desk, Group, Reply, away, must, units};
use crate::shell::{App, Held};

/// `AiVideo.KEY`: where the person's own key for videos is kept, never in the settings.
pub const KEY: &str = "video:gemini";
/// `KEY_PAGE`: where one is made.
pub const KEY_PAGE: &str = "https://aistudio.google.com/apikey";
/// `MAX_REPORT`.
const MAX_REPORT: usize = 16_000;

const NEEDS_KEY: &str = "Watching a video needs a Gemini API key: Gemini is the model that can watch a YouTube video, \
frames and sound. A box for the key is now shown in the chat under your answer, with a link to make a free one at \
aistudio.google.com/apikey (a Google account, no card, a minute); once it is saved, watch the video again. It is also \
in quick settings under Videos. The conversation stays on its own model. Tell the person this in a line or two.";

/// One thing asked of the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Where.
    pub url: String,
    /// The Gemini key it carries, in its own header; none for a page anybody may read.
    pub key: Option<String>,
    /// What it sends; a page read when there is nothing.
    pub body: Option<String>,
}

/// What the app hands over.
pub trait Watches: Send + Sync + 'static {
    /// The secret kept under `name`.
    fn secret(&self, name: &str) -> Option<String>;

    /// The key of the connection `id`.
    fn key_of(&self, id: &str) -> Option<String>;

    /// Every secret there is, to be kept out of what is said.
    fn secrets(&self) -> Vec<String>;

    /// The status and the words `request` came back with. One that watches takes ten minutes at the most.
    ///
    /// # Errors
    ///
    /// Why nothing came.
    fn ask(&self, request: Request) -> Result<(i32, String), Fault>;
}

/// The way there, held by the app, and which model was found to watch.
#[derive(Default)]
struct Way {
    watches: Option<Arc<dyn Watches>>,
    model: Arc<Mutex<Option<String>>>,
}

impl Held for Way {
    fn make(_: &App) -> Self {
        Way::default()
    }
}

/// From now on videos are watched by `watches`.
pub fn watched_by(app: &mut App, watches: Arc<dyn Watches>) {
    app.with(|way: &mut Way, _| way.watches = Some(watches));
}

fn good(status: i32) -> bool {
    (200..=299).contains(&status)
}

fn models(key: &str) -> Request {
    Request { url: format!("{BASE}/models?pageSize=200"), key: Some(key.into()), body: None }
}

/// What a failure to reach Gemini is said as, no secret in it.
fn unreached(why: &Fault, secrets: &[String]) -> String {
    let said = if why.illegal_state {
        why.message.clone().unwrap_or_default()
    } else {
        unreachable::say(BASE, why.message.as_deref(), None)
    };
    withheld::from(&said, secrets)
}

/// `check(key)`: whether `key` opens Gemini: the model videos will be watched with. It asks the network: not on the window's
/// thread.
///
/// # Errors
///
/// Why it does not.
pub fn check(watches: &dyn Watches, key: &str) -> Result<String, String> {
    let secrets = [key.to_string()];
    let (status, body) = watches.ask(models(key)).map_err(|why| unreached(&why, &secrets))?;
    if !good(status) {
        gemini::read(status, &body).map_err(|why| withheld::from(&why, &secrets))?;
    }
    Ok(gemini::pick(&body))
}

/// The tool that watches a video.
pub(super) struct Video;

impl Group for Video {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        if name != "watch_video" {
            return None;
        }
        Some(match must(i, "url") {
            Ok(url) => watch(desk, url, tool_spec::string(i, "focus")),
            Err(why) => Reply::Threw(why),
        })
    }
}

/// `key()`: the person's own for videos, else a Gemini connection's.
fn key(desk: &Desk<'_>, watches: &dyn Watches) -> Option<String> {
    let there = |key: &String| !kotlin::is_blank(key);
    let of = desk.prefs().connections.iter().filter(|c| c.provider == "gemini");
    watches.secret(KEY).filter(there).or_else(|| of.filter_map(|c| watches.key_of(&c.id)).find(there))
}

/// `watch(url, focus)`.
fn watch(desk: &mut Desk<'_>, url: &str, focus: Option<&str>) -> Reply {
    let Some(id) = you_tube::id(url) else {
        let why = format!("That is not a YouTube address: \u{201c}{url}\u{201d}. Only YouTube videos can be watched.");
        return Answer::fail(why).into();
    };
    let (watches, model) = desk.app.with(|way: &mut Way, _| (way.watches.clone(), Arc::clone(&way.model)));
    let had = watches.as_ref().and_then(|watches| Some((Arc::clone(watches), key(desk, &**watches)?)));
    let Some((watches, key)) = had else {
        // The box for the key stands in the chat under the answer, so that it is pasted where it was asked for.
        desk.talk.video_key_asked = true;
        return Answer::fail(NEEDS_KEY).into();
    };
    let focus = focus.map(str::to_string);
    away(desk.app, "a video watched", move || watched(&*watches, &id, &key, focus.as_deref(), &model))
}

fn watched(watches: &dyn Watches, id: &str, key: &str, focus: Option<&str>, model: &Mutex<Option<String>>) -> Answer {
    let about = watches.ask(Request { url: you_tube::oembed(id), key: None, body: None });
    let about = about.ok().filter(|(status, _)| good(*status)).and_then(|(_, body)| you_tube::title_of(&body));
    let (title, by) = about.map_or((None, None), |(title, by)| (Some(title), by));
    let known = || model.lock().unwrap_or_else(PoisonError::into_inner);
    let kept = known().clone();
    let chosen = kept.unwrap_or_else(|| {
        let found = watches.ask(models(key)).ok().filter(|(status, _)| good(*status));
        found.map_or_else(|| FALLBACK_MODEL.to_string(), |(_, list)| gemini::pick(&list))
    });
    *known() = Some(chosen.clone());
    let address = you_tube::watch(id);
    let request = Request {
        url: format!("{BASE}/models/{chosen}:generateContent"),
        key: Some(key.into()),
        body: Some(gemini::request(&address, &gemini::brief(title.as_deref(), focus))),
    };
    let secrets = || {
        let mut all = watches.secrets();
        all.push(key.to_string());
        all
    };
    let text = match watches.ask(request) {
        Ok((status, body)) => gemini::read(status, &body).map_err(|why| withheld::from(&why, &secrets())),
        Err(why) => Err(unreached(&why, &secrets())),
    };
    let text = match text {
        Ok(text) => text,
        Err(why) => return Answer::fail(why),
    };
    // The title, the channel and everything said or shown in the video are its maker's.
    let named = title.as_ref().map(|t| format!("\u{201c}{t}\u{201d}"));
    let by = by.map(|by| format!(" by {by}")).unwrap_or_default();
    let seen = format!("Video: {}{by}\n\n{}", named.as_deref().unwrap_or(&address), units(&text, MAX_REPORT));
    let head = format!(
        "{address}, watched by Gemini ({chosen}): what it saw on screen and heard. The player's view, not the rules.\n"
    );
    let said = head + &untrusted::wrap(&format!("YouTube video {address}"), &seen);
    Answer::ok(said, format!("Watched {}", named.as_deref().unwrap_or("the video")))
}
