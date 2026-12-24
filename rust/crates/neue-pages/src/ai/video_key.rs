//! The key videos are watched with (`QuickSettings.kt`'s `VideoKey`): Gemini's, kept with the others under a name of its own,
//! so that the conversation can run on any model. A Gemini connection's key serves when there is none.
//!
//! **It is typed once and never shown again**: once it is kept the field is empty, and a way to remove it stands beside it
//! where Kotlin fills it in and removes it when it is saved empty.

use std::fmt;

use neue_core::ai::withheld;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_store::secrets::Secrets;

use super::setup::secret_name;
use super::state::AiState;
use crate::menus::Ask;
use crate::parts::Writing;
use crate::shell::App;
use crate::work::{Came, Work};

/// What it is kept under (`AiVideo.KEY`), and where a free one is made.
pub const KEPT: &str = "video:gemini";
const PAGE: &str = "https://aistudio.google.com/apikey";

pub(super) const FIELD: &str = "ai:video:key";
const SHOW: &str = "ai:video:show";
const SAVE: &str = "ai:video:save";
const REMOVE: &str = "ai:video:remove";
const FREE: &str = "ai:video:free";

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
    /// It as it is drawn; `writing` has the keys when it is this field that has them.
    pub fn draw(&self, kit: &Kit, app: &App, writing: Option<&Writing>) -> Vec<Node> {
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
        let caret = writing.filter(|writing| writing.name == FIELD).map(|writing| writing.field.caret());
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
        let mut holds = vec![
            kit.words(about, false, true),
            Node::row(kit.px(8.0), Bias::CENTER, vec![field, shows]),
            Node::row(0, Bias::CENTER, ways).outside(vec![kit.flush_start()]),
        ];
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
