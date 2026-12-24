//! The key videos are watched with (`QuickSettings.kt`'s `VideoKey`): Gemini's, kept with the others under a name of its own,
//! so that the conversation can run on any model. A Gemini connection's key serves when there is none.
//!
//! **It is typed once and never shown again**: once it is kept the field is empty, and a way to remove it stands beside it
//! where Kotlin fills it in and removes it when it is saved empty.
//!
//! It stands in quick settings, and under an answer whose video needed one ([`Card`], `VideoKeyCard`).

use std::fmt;

use neue_core::ai::withheld;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::text::Caret;
use neue_store::secrets::Secrets;

use super::setup::secret_name;
use super::state::{AiState, Writing as Keys};
use crate::menus::Ask;
use crate::parts::Writing;
use crate::shell::{App, Field};
use crate::tools::Host;
use crate::work::{Came, Work};

/// What it is kept under (`AiVideo.KEY`), and where a free one is made.
pub const KEPT: &str = "video:gemini";
const PAGE: &str = "https://aistudio.google.com/apikey";

/// What everything of the key's to press begins with.
pub(super) const OWN: &str = "ai:video:";
pub(super) const FIELD: &str = "ai:video:key";
const SHOW: &str = "ai:video:show";
const SAVE: &str = "ai:video:save";
const REMOVE: &str = "ai:video:remove";
const FREE: &str = "ai:video:free";
const LATER: &str = "ai:video:later";

/// The key as it is being typed.
#[derive(Default)]
pub(super) struct VideoKey {
    typed: String,
    shown: bool,
    said: Option<String>,
    /// The key being tried, and its trying: the key tried is the one that is kept.
    trying: Option<(String, Work<Result<String, String>>)>,
}

/// Nothing of the key is ever printed.
impl fmt::Debug for VideoKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VideoKey")
    }
}

fn secrets(app: &App) -> Option<&Secrets> {
    app.held::<AiState>()?.secrets.as_ref()
}

fn is_kept(app: &App) -> bool {
    secrets(app).and_then(|own| own.get(KEPT)).is_some()
}

impl VideoKey {
    /// It as it is drawn, `caret` while its field has the keys; `explain`: what it is for is said over it.
    pub fn draw(&self, kit: &Kit, app: &App, caret: Option<Caret>, explain: bool) -> Vec<Node> {
        let kept = is_kept(app);
        let has =
            |id: &str| secrets(app).and_then(|own| own.get(&secret_name(id))).is_some_and(|k| !kotlin::is_blank(&k));
        let about = if kept {
            "Link a YouTube video \u{2014} a deck profile, a combo guide \u{2014} and Ai watches it with this key, whatever model it \
             chats with."
        } else if app.settings().ai.connections.iter().any(|c| c.provider == "gemini" && has(&c.id)) {
            "Your Gemini connection's key is used to watch videos. Add one here to keep them apart."
        } else {
            "Link a YouTube video and Ai watches it with Gemini, which sees the frames and hears the words. It needs a Gemini \
             key: free from Google AI Studio."
        };
        let hint = if kept { "Saved. Type another to change it" } else { "Gemini API key" };
        let field = kit.secret_typed(&self.typed, self.shown, hint, caret);
        let field = field.outside(vec![Modifier::Press(Press::field(FIELD))]).weighted(1.0, true);
        let plain = ActionStyle::default();
        let does = |words: &str, name: &str, style: ActionStyle| kit.action(words, style).pressing(Press::new(name));
        let trying = self.trying.is_some();
        let save = kit
            .action(if trying { "Trying" } else { "Save the key" }, ActionStyle { disabled: trying, ..plain })
            .pressing(Press::new(SAVE).unless(trying, Some("Trying the key")));
        let mut ways = vec![save];
        if kept {
            ways.push(does("Remove the key", REMOVE, plain));
        }
        ways.push(does("Get a free key", FREE, ActionStyle { goes: true, ..plain }));
        let shows = does(if self.shown { "Hide" } else { "Show" }, SHOW, plain);
        let mut holds: Vec<Node> = explain.then(|| kit.words(about, false, true)).into_iter().collect();
        holds.extend([
            Node::row(kit.px(8.0), Bias::CENTER, vec![field, shows]),
            Node::row(0, Bias::CENTER, ways).outside(vec![kit.flush_start()]),
        ]);
        holds.extend(self.said.as_ref().map(|said| kit.words(said, false, false)));
        holds
    }

    /// The keys put in the field, on what is typed in it already.
    pub fn write(&self) -> Writing {
        let mut writing = Writing::new(FIELD, &self.typed, false);
        writing.field = writing.field.hidden();
        writing.field.show(self.shown);
        writing
    }

    /// What the field says now, with no space about it.
    pub fn typed(&mut self, key: String) {
        if key != self.typed {
            // What was being tried is not what the field says any more.
            self.trying = None;
        }
        self.typed = key;
        self.said = None;
    }

    /// What is called `name` pressed. Whether it is the key's.
    pub fn chose(&mut self, app: &mut App, name: &str) -> bool {
        match name {
            SHOW => self.shown = !self.shown,
            SAVE => self.save(app),
            FREE => app.asked.push(Ask::Browse(PAGE.to_string())),
            REMOVE => {
                self.trying = None;
                let gone = secrets(app).map_or(Ok(()), |own| own.remove(KEPT));
                self.said = Some(gone.map_or_else(|why| format!("Not removed: {why}"), |()| "Removed.".to_string()));
            }
            _ => return false,
        }
        true
    }

    /// The key tried, and kept if it opens Gemini.
    pub fn save(&mut self, app: &App) {
        if self.trying.is_some() {
            return;
        }
        if self.typed.is_empty() {
            self.said = Some("Type or paste a key first.".to_string());
            return;
        }
        let ai = app.held::<AiState>();
        let Some((ways, _)) = ai.and_then(|ai| ai.ways.clone().zip(ai.secrets.as_ref())) else {
            self.said = Some(
                "This version has nowhere to keep a key yet, so nothing was saved. The app you have now has it.".into(),
            );
            return;
        };
        let key = self.typed.clone();
        let tried = key.clone();
        match Work::begin("ai-video-key", app.waker.clone(), move |_, tell| tell.say(ways.watches(&tried))) {
            Ok(work) => (self.trying, self.said) = (Some((key, work)), None),
            Err(why) => self.said = Some(why),
        }
    }

    /// What came of trying it. Whether any of it is drawn, and whether the key is kept now.
    pub fn hear(&mut self, app: &App) -> (bool, bool) {
        let Some(came) = self.trying.as_ref().and_then(|(_, work)| work.next()) else { return (false, false) };
        let Some((key, _)) = self.trying.take() else { return (false, false) };
        let tried = match came {
            Came::Found(tried) => tried,
            Came::Died(why) => Err(why),
            Came::Over => return (true, false),
        };
        let kept = tried.and_then(|model| {
            let own = secrets(app).ok_or_else(|| "there is nowhere to keep it".to_string())?;
            own.put(KEPT, &key).map_err(|why| {
                if own.lost() {
                    "the keys saved on this device can no longer be opened. Set up a connection, and the setup offers to \
                     start them anew"
                        .to_string()
                } else {
                    why
                }
            })?;
            Ok(model)
        });
        let is_kept = kept.is_ok();
        self.said = Some(match kept {
            Ok(model) => format!("Saved: videos will be watched with {model}."),
            Err(why) => {
                let mut held = secrets(app).map(Secrets::values).unwrap_or_default();
                held.push(key);
                format!("Not saved: {}", withheld::from(&why, &held))
            }
        });
        if is_kept {
            (self.typed, self.shown) = (String::new(), false);
        }
        (true, is_kept)
    }
}

/// The key's box under an answer (`VideoKeyCard`): a video was linked and no key is there, so it is asked for where it is
/// needed, and goes once one works; asking again then watches the video.
#[derive(Debug)]
pub(super) struct Card {
    key: VideoKey,
    pub(super) field: Field,
}

impl Card {
    fn new() -> Self {
        Card { key: VideoKey::default(), field: Field::default().hidden() }
    }

    pub(super) fn draw(&self, kit: &Kit, app: &App, caret: Option<Caret>) -> Vec<Node> {
        let later = kit.action("Not now", ActionStyle::default()).pressing(Press::new(LATER));
        let head = vec![kit.label("Watch videos with Gemini", false).weighted(1.0, true), later];
        let how = "1. Get a free key: a Google account, no card. 2. Paste it here and Save. 3. Ask again.";
        let mut parts = vec![Node::row(0, Bias::CENTER, head), kit.words(how, false, false)];
        parts.extend(self.key.draw(kit, app, caret, false));
        parts
    }

    /// Its field changed: the key is what it says, with no space about it.
    pub(super) fn written(&mut self) {
        let key = kotlin::trim(self.field.text()).to_string();
        if key != self.field.text() {
            self.field.cut_to(key.clone());
        }
        self.key.typed(key);
    }

    /// The field after the key's own part of it changed: emptied once it is kept, drawn bare or as dots.
    fn follows(&mut self) {
        if self.field.text() != self.key.typed {
            self.field.say(self.key.typed.clone());
        }
        self.field.show(self.key.shown);
    }
}

/// `does` with the box taken out of the panel's state, which the keys are read through, and put back after.
fn with<R>(app: &mut App, does: impl FnOnce(&mut Card, &mut App) -> R) -> Option<R> {
    app.held::<AiState>()?.video.as_ref()?;
    let mut card = app.with(|ai: &mut AiState, _| ai.video.take())?;
    let done = does(&mut card, app);
    card.follows();
    app.with(|ai: &mut AiState, _| ai.video = Some(card));
    Some(done)
}

/// The box closed, and its keys let go of.
fn close(app: &mut App) {
    app.with(|ai: &mut AiState, _| {
        ai.video = None;
        if ai.writing == Some(Keys::Video) {
            ai.writing = None;
        }
    });
}

/// Something of the box's pressed.
pub(super) fn pressed(app: &mut App, name: &str) {
    if name == LATER {
        return close(app);
    }
    with(app, |card, app| card.key.chose(app, name));
}

/// Enter in its field.
pub(super) fn saves(app: &mut App) {
    with(app, |card, app| card.key.save(app));
}

/// A video that needed a key since the last tick, and what came of one tried. Whether any of it is drawn.
pub(super) fn hear(app: &mut App) -> bool {
    use std::sync::atomic::Ordering;
    let asked = app.held::<Host>().is_some_and(|host| host.talk.video_key_asked.swap(false, Ordering::AcqRel));
    if asked {
        app.with(|ai: &mut AiState, _| _ = ai.video.get_or_insert_with(Card::new));
    }
    let (heard, kept) = with(app, |card, app| card.key.hear(app)).unwrap_or_default();
    if kept {
        close(app);
        let name = app.settings().ai.name.clone();
        app.with(|ai: &mut AiState, _| {
            ai.notice = Some(format!("Gemini key saved. Ask again, and {name} will watch the video."));
        });
    }
    asked || heard
}
