//! Ai's quick settings (`QuickSettings.kt`, `ModelPicker.kt`, `VoiceDialog.kt`'s `VoiceSettings`): the connection, its model,
//! how hard it thinks, how it is heard and checked, each applied as it is chosen, the conversation carrying on.

use neue_core::ai::context_windows;
use neue_core::ai::providers::model_names;
use neue_core::ai::providers::providers::{self, ConnectKind, Provider, Wire};
use neue_core::ai::tune_intensity::TuneIntensity;
use neue_core::kotlin;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::text::Caret;

use super::context::{form, labelled};
use super::hearing;
use super::offered::Offered;
use super::video_key::{self, VideoKey};
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote, figures};
use crate::shell::{After, App, Dialog, Drawn, Field, Menu, Row};
use crate::sound::Sound;

const DONE: &str = "ai:quick:done";
const BRAIN: &str = "ai:quick:brain";
const NEW: &str = "ai:quick:new";
const NAME: &str = "ai:quick:name";
pub(super) const CONNECTION: &str = "ai:quick:connection";
pub(super) const MODEL: &str = "ai:quick:model";
pub(super) const TYPED: &str = "ai:quick:typed";
pub(super) const USE: &str = "ai:quick:use";
const WINDOW: &str = "ai:quick:window";
/// What a choice begins with, then its row and its place in it.
const CHOICE: &str = "ai:quick:choice:";

/// The least tokens a window may be said to have.
const LEAST: i32 = 2_000;

/// The speech models, by id: what each is called, and what it is (`VoiceModel`).
pub(super) const SPEECH: [(&str, &str, &str); 4] = [
    ("tiny.en", "Fast", "Quickest, English only; fine for short commands. 77 MB."),
    ("base.en", "Standard", "English, quick and accurate on most machines. 147 MB."),
    ("small.en", "Accurate", "English, the most accurate; slower on older machines. 487 MB."),
    ("base", "Any language", "Many languages, as quick as Standard. 147 MB."),
];
const RATES: [(f32, &str); 4] = [(0.8, "0.8\u{d7}"), (1.0, "Normal"), (1.25, "1.25\u{d7}"), (1.5, "1.5\u{d7}")];
const REASONINGS: [(&str, &str); 3] = [("folded", "Folded"), ("open", "Open"), ("hidden", "Hidden")];

/// The rows of choices, in order down the form.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asks {
    Effort,
    Speech,
    Aloud,
    Rate,
    Check,
    Thinking,
    Length,
    Deleting,
}

const ALL: [Asks; 8] =
    [Asks::Effort, Asks::Speech, Asks::Aloud, Asks::Rate, Asks::Check, Asks::Thinking, Asks::Length, Asks::Deleting];

/// How hard it thinks, by the provider's word for it.
fn titled(effort: &str) -> String {
    let said = [("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh"), ("max", "Max")];
    said.iter().find(|(id, _)| *id == effort).map_or(effort, |(_, words)| words).to_string()
}

impl Asks {
    /// What there is to choose from.
    fn options(self, provider: Option<&Provider>) -> Vec<String> {
        let all = |words: &[&str]| words.iter().map(ToString::to_string).collect();
        match self {
            Asks::Effort => {
                let efforts = provider.map_or(&[][..], |p| p.efforts).iter().map(|effort| titled(effort));
                std::iter::once("Default".to_string()).chain(efforts).collect()
            }
            Asks::Speech => all(&SPEECH.map(|(_, words, _)| words)),
            Asks::Aloud => all(&["Answers aloud", "Answers on screen"]),
            Asks::Rate => all(&RATES.map(|(_, words)| words)),
            Asks::Check => all(&["Check", "Don't check"]),
            Asks::Thinking => all(&REASONINGS.map(|(_, words)| words)),
            Asks::Length => TuneIntensity::ENTRIES.iter().map(|of| of.label().to_string()).collect(),
            Asks::Deleting => all(&["Ask me first", "Never ask"]),
        }
    }

    /// Which of them is in force.
    fn now(self, ai: &AiPrefs, provider: Option<&Provider>) -> Option<usize> {
        match self {
            Asks::Effort if ai.effort.is_empty() => Some(0),
            Asks::Effort => provider?.efforts.iter().position(|effort| *effort == ai.effort).map(|at| at + 1),
            Asks::Speech => SPEECH.iter().position(|(id, ..)| *id == ai.voice_model),
            Asks::Aloud => Some(usize::from(ai.speak_replies != "talk")),
            Asks::Rate => RATES.iter().position(|(rate, _)| rate.total_cmp(&ai.speech_rate).is_eq()),
            Asks::Check => Some(usize::from(!ai.fact_check)),
            Asks::Thinking => REASONINGS.iter().position(|(id, _)| *id == ai.show_reasoning),
            Asks::Length => {
                let now = TuneIntensity::of(Some(&ai.tune_intensity));
                TuneIntensity::ENTRIES.iter().position(|of| *of == now)
            }
            Asks::Deleting => Some(usize::from(ai.always_allow)),
        }
    }

    fn choose(self, ai: &mut AiPrefs, at: usize) {
        match self {
            Asks::Effort => {
                let provider = ai.connection().and_then(|c| providers::by_id(Some(&c.provider)));
                let effort = at.checked_sub(1).and_then(|at| provider?.efforts.get(at));
                ai.effort = effort.map(ToString::to_string).unwrap_or_default();
            }
            Asks::Speech => {
                if let Some((id, ..)) = SPEECH.get(at) {
                    ai.voice_model = (*id).to_string();
                }
            }
            Asks::Aloud => ai.speak_replies = if at == 0 { "talk" } else { "never" }.to_string(),
            Asks::Rate => ai.speech_rate = RATES.get(at).map_or(ai.speech_rate, |(rate, _)| *rate),
            Asks::Check => ai.fact_check = at == 0,
            Asks::Thinking => {
                if let Some((id, _)) = REASONINGS.get(at) {
                    ai.show_reasoning = (*id).to_string();
                }
            }
            Asks::Length => {
                if let Some(of) = TuneIntensity::ENTRIES.get(at) {
                    ai.tune_intensity = of.id().to_string();
                }
            }
            Asks::Deleting => ai.always_allow = at == 1,
        }
    }
}

/// The dialog.
pub(super) struct Quick {
    name: String,
    /// The model's id as it is typed, and the window's tokens.
    typed: String,
    window: String,
    /// What they said of the connection when it was last looked at.
    on: (String, String),
    writing: Option<Writing>,
    video: VideoKey,
    offered: Offered,
}

impl Quick {
    /// It as it opens, on the connection in use.
    pub fn new(app: &App) -> Self {
        let ai = &app.settings().ai;
        let (typed, window) = said(ai.connection());
        Quick {
            name: app.assistant().to_string(),
            on: (typed.clone(), window.clone()),
            typed,
            window,
            writing: None,
            video: VideoKey::default(),
            offered: Offered::default(),
        }
    }

    /// It opened to have the model's window written: that field is being written in, where the connection has one.
    pub fn at_window(app: &App) -> Self {
        let mut quick = Quick::new(app);
        let provider = app.settings().ai.connection().and_then(|c| providers::by_id(Some(&c.provider)));
        if provider.is_some_and(|p| !matches!(p.wire, Wire::ClaudeCli | Wire::CodexCli)) {
            quick.writing = Some(Writing::new(WINDOW, &quick.window, false));
        }
        quick
    }

    /// The name kept as it is left; one of nothing leaves it as it was.
    fn keep_name(&self, app: &mut App) {
        let name = kotlin::trim(&self.name).to_string();
        if !name.is_empty() && name != app.assistant() {
            super::hands::rename(app, &name);
        }
    }

    fn takes(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        let wrote = writing.takes(input);
        let name = writing.name.clone();
        match wrote {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => {
                self.writing = None;
                match name.as_str() {
                    NAME => self.keep_name(app),
                    TYPED => self.use_typed(app),
                    video_key::FIELD => self.video.save(app),
                    _ => {}
                }
            }
            Wrote::Changed => match name.as_str() {
                NAME => self.name = writing.field.text().to_string(),
                TYPED => self.typed = kotlin::trim(writing.field.text()).to_string(),
                video_key::FIELD => {
                    let key = kotlin::trim(writing.field.text()).to_string();
                    if key != writing.field.text() {
                        writing.kept(key.clone());
                    }
                    self.video.typed(key);
                }
                _ => {
                    // Figures alone, and no more of them than a window has.
                    let kept = figures(writing.field.text(), 8);
                    writing.kept(kept.clone());
                    let tokens = kotlin::to_int_or_null(&kept).filter(|tokens| *tokens >= LEAST);
                    self.window = kept;
                    tweak(app, |c| c.window = tokens);
                }
            },
        }
        true
    }

    fn use_typed(&self, app: &mut App) {
        let typed = self.typed.clone();
        tweak(app, |c| c.model = typed);
    }

    fn field(&self, kit: &Kit, name: &str, (label, placeholder): (Option<&str>, &str), dense: bool) -> Node {
        let kept = match name {
            NAME => &self.name,
            _ => &self.window,
        };
        let (said, caret) = parts::written(self.writing.as_ref(), name, kept);
        let field = if dense {
            let field = kit.dense_typed(said, placeholder, caret);
            match label {
                Some(label) => labelled(kit, label, vec![field.outside(vec![Modifier::FillMaxWidth])]),
                None => field,
            }
        } else {
            kit.field_typed(said, label, placeholder, caret, None)
        };
        field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(name))])
    }
}

/// `ModelPicker`: the models the provider offers, any id typed, and what its default is. Its presses are [`picked`]'s, and what
/// is typed is `field`'s.
pub(super) fn picker(
    kit: &Kit,
    (connection, provider, live): (&AiConnection, &Provider, &Offered),
    label: &str,
    typed: &str,
    field: Node,
) -> Node {
    let offered = live.models(provider).len();
    let of = match offered {
        _ if live.asking() => format!("asking {}\u{2026}", provider.label),
        0 => provider.label.to_string(),
        _ => format!("{} \u{b7} {offered} offered", provider.label),
    };
    let mut rows = vec![kit.label(&format!("{label} \u{b7} {of}"), false)];
    if offered > 0 {
        let now = model_names::label(&connection.model, &connection.provider);
        let press = Press::labelled(MODEL, "model");
        rows.push(kit.choice_menu(&now).pressing(press).outside(vec![Modifier::FillMaxWidth]));
    }
    rows.push(field);
    if typed != connection.model {
        let model = if kotlin::is_blank(typed) { "the default" } else { typed };
        let uses = kit.action(&format!("Use {model}"), ActionStyle::default()).pressing(Press::new(USE));
        let row = vec![uses.outside(vec![kit.flush_start()]), kit.words("Enter does the same.", false, true)];
        rows.push(Node::row(kit.px(8.0), Bias::CENTER, row));
    }
    rows.push(kit.words(&model_names::default_means(&connection.provider), false, true));
    rows.extend(model_names::note(&connection.provider).map(|note| kit.words(note, false, true)));
    Node::column(kit.px(6.0), Bias::START, rows)
}

/// The field a model's id is typed in, in the picker.
pub(super) fn typed_id(kit: &Kit, said: &str, caret: Option<Caret>) -> Node {
    let field = kit.dense_typed(said, "Or type a model's id", caret);
    field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(TYPED))])
}

/// A connection's model and window as their fields say them.
fn said(connection: Option<&AiConnection>) -> (String, String) {
    connection.map_or_else(Default::default, |c| {
        (c.model.clone(), c.window.map(|tokens| tokens.to_string()).unwrap_or_default())
    })
}

/// The connection in use changed (`tweak`).
pub(super) fn tweak(app: &mut App, change: impl FnOnce(&mut AiConnection)) {
    let Some(id) = app.settings().ai.connection().map(|c| c.id.clone()) else { return };
    app.update_settings(|s| {
        if let Some(connection) = s.ai.connections.iter_mut().find(|c| c.id == id) {
            change(connection);
        }
    });
}

/// What a connection is called.
pub(super) fn called(connection: &AiConnection) -> &str {
    if !kotlin::is_blank(&connection.label) {
        return &connection.label;
    }
    providers::by_id(Some(&connection.provider)).map_or("None", |p| p.label)
}

/// A row of choices, the first flush with what is over it.
fn row(kit: &Kit, asks: Asks, ai: &AiPrefs, provider: Option<&Provider>) -> Node {
    let of = ALL.iter().position(|all| *all == asks).unwrap_or(0);
    let now = asks.now(ai, provider);
    let words = asks.options(provider).into_iter().enumerate().map(|(i, words)| {
        let chosen = now == Some(i);
        kit.chosen_word(&words, chosen, chosen).pressing(Press::new(format!("{CHOICE}{of}:{i}")))
    });
    kit.across(0, words.collect()).outside(vec![kit.flush_start()])
}

fn voice(kit: &Kit, app: &App) -> Vec<Node> {
    let ai = &app.settings().ai;
    let mut parts = Vec::new();
    if !app.android {
        // A phone's recogniser is the system's, and has no model to choose.
        let about = SPEECH.iter().find(|(id, ..)| *id == ai.voice_model).map_or("", |(.., about)| about);
        let holds = vec![row(kit, Asks::Speech, ai, None), kit.words(about, false, false)];
        let model = labelled(kit, "Speech model", holds);
        let needs = !app.held::<Sound>().is_some_and(|sound| sound.writes_out(hearing::model(app)));
        let note = needs.then(|| kit.words("Downloaded the first time you speak.", false, true));
        parts.push(Node::column(0, Bias::START, std::iter::once(model).chain(note).collect()));
    }
    let mut talk = vec![row(kit, Asks::Aloud, ai, None)];
    if ai.speak_replies == "talk" {
        talk.push(row(kit, Asks::Rate, ai, None));
    }
    if !app.held::<Sound>().is_some_and(Sound::can_speak) {
        talk.push(kit.words("This computer has no voice to speak with, so answers stay on screen.", false, true));
    }
    parts.push(labelled(kit, "Talk mode", talk));
    parts
}

impl Dialog for Quick {
    fn title(&self, app: &App) -> String {
        format!("{} \u{b7} settings", app.assistant())
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some("Changes apply at once, and the conversation carries on.".into())
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let ai = &app.settings().ai;
        let connection = ai.connection();
        let provider = connection.and_then(|c| providers::by_id(Some(&c.provider)));
        let mut parts = vec![self.field(kit, NAME, (Some("Name"), ""), false)];
        if let Some(on) = connection.filter(|_| ai.connections.len() > 1) {
            let choice = kit.choice_menu(called(on)).pressing(Press::labelled(CONNECTION, "connection"));
            parts.push(labelled(kit, &format!("Connection, {} saved", ai.connections.len()), vec![choice]));
        }
        if let Some((connection, provider)) = connection.zip(provider) {
            let (said, caret) = parts::written(self.writing.as_ref(), TYPED, &self.typed);
            let field = typed_id(kit, said, caret);
            parts.push(picker(kit, (connection, provider, &self.offered), "Model", &self.typed, field));
            if !matches!(provider.wire, Wire::ClaudeCli | Wire::CodexCli) {
                let local = provider.kind == ConnectKind::Local;
                let guessed = context_windows::of(&connection.provider, &connection.model, local);
                let guessed = context_windows::words(i64::from(guessed));
                let empty = format!("Leave empty for {guessed}");
                let about = format!("The tokens it reads at once: {guessed} for this model.");
                let field = self.field(kit, WINDOW, (Some("Context window"), &empty), true);
                parts.push(Node::column(0, Bias::START, vec![field, kit.words(&about, false, true)]));
            }
            if !provider.efforts.is_empty() {
                let about = kit.words("How hard it thinks: higher is slower and costs more.", false, true);
                parts.push(labelled(kit, "Effort", vec![row(kit, Asks::Effort, ai, Some(provider)), about]));
            }
        }
        parts.extend(voice(kit, app));
        let caret = self.writing.as_ref().filter(|writing| writing.name == video_key::FIELD);
        let caret = caret.map(|writing| writing.field.caret());
        parts.push(labelled(kit, "Videos", self.video.draw(kit, app, caret, true)));
        let about = "Its claims about cards, rulings and numbers, against the card text.";
        let check = vec![row(kit, Asks::Check, ai, None), kit.words(about, false, true)];
        parts.push(labelled(kit, "Check its answers", check));
        let one = |label: &str, asks| labelled(kit, label, vec![row(kit, asks, ai, None)]);
        parts.push(one("Its thinking in the conversation", Asks::Thinking));
        parts.push(one("How long Fine Tuning and Learn About You run", Asks::Length));
        parts.push(one("Deleting a deck or a web", Asks::Deleting));
        if let Some(connection) = connection {
            let kept = format!(
                "{}: the key, the address and the program stay as set up. Change them with New connection.",
                called(connection)
            );
            parts.push(kit.words(&kept, false, true));
        }
        Some(form(kit, parts))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        vec![
            kit.action("Its brain", opens).pressing(Press::new(BRAIN)),
            kit.action("New connection", opens).pressing(Press::new(NEW)),
            kit.action("Done", primary).pressing(Press::new(DONE)),
        ]
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        match name {
            CONNECTION => app.menu = Some(connections(app, drawn.under_choice(CONNECTION), |c| called(c).to_string())),
            MODEL => app.menu = models(app, &self.offered, drawn.under_choice(MODEL)),
            _ => return self.chose(app, name),
        }
        After::Stays
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        match name {
            NAME => self.writing = Some(Writing::new(NAME, &self.name, false)),
            TYPED => self.writing = Some(Writing::new(TYPED, &self.typed, false)),
            WINDOW => self.writing = Some(Writing::new(WINDOW, &self.window, false)),
            USE => self.use_typed(app),
            video_key::FIELD => self.writing = Some(self.video.write()),
            name if self.video.chose(app, name) => {}
            BRAIN => {
                self.keep_name(app);
                super::hands::look_into(app);
                return After::Closes;
            }
            NEW => {
                self.keep_name(app);
                super::hands::set_up(app, true);
                return After::Closes;
            }
            DONE => {
                self.keep_name(app);
                return After::Closes;
            }
            _ => {
                let at = name.strip_prefix(CHOICE).and_then(|at| at.split_once(':'));
                let at = at.and_then(|(of, i)| Some((ALL.get(of.parse::<usize>().ok()?)?, i.parse().ok()?)));
                if let Some((asks, at)) = at {
                    app.update_settings(|s| asks.choose(&mut s.ai, at));
                }
            }
        }
        After::Stays
    }

    fn put_away(&mut self, app: &mut App) {
        self.keep_name(app);
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.takes(app, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    fn lives(&mut self, app: &mut App, _: bool, _: i64) -> bool {
        // A model or a connection chosen from a menu is what the fields say next.
        let (typed, window) = said(app.settings().ai.connection());
        let changed =
            std::mem::replace(&mut self.on, (typed.clone(), window.clone())) != (typed.clone(), window.clone());
        if changed && self.writing.is_none() {
            (self.typed, self.window) = (typed, window);
        }
        let (heard, kept) = self.video.hear(app);
        if kept && self.writing.as_ref().is_some_and(|writing| writing.name == video_key::FIELD) {
            self.writing = None;
        }
        self.offered.lives(app) || changed || heard
    }
}

/// The connections, each as `says` has it, the one in use chosen; another taken is the panel's from then on.
pub(super) fn connections(app: &App, at: (f32, f32), says: impl Fn(&AiConnection) -> String) -> Menu {
    let now = app.settings().ai.connection().map(|c| c.id.clone());
    let rows = app.settings().ai.connections.iter().map(|connection| {
        let id = connection.id.clone();
        let chosen = now.as_ref() == Some(&id);
        Row::new(id.clone(), says(connection), move |app: &mut App| super::hands::use_connection(app, &id))
            .chosen(chosen)
    });
    Menu::new("ai-connection", at, rows.collect())
}

/// The provider's models, its default first, and the one in use where it is none of them.
pub(super) fn models(app: &App, live: &Offered, at: (f32, f32)) -> Option<Menu> {
    let connection = app.settings().ai.connection()?;
    let provider = providers::by_id(Some(&connection.provider))?;
    let mut all: Vec<String> = std::iter::once(String::new()).chain(live.models(provider)).collect();
    if !kotlin::is_blank(&connection.model) && !all.contains(&connection.model) {
        all.push(connection.model.clone());
    }
    let rows = all.into_iter().enumerate().map(|(i, model)| {
        let chosen = model == connection.model;
        let label = model_names::label(&model, &connection.provider);
        Row::new(i.to_string(), label, move |app: &mut App| tweak(app, |c| c.model.clone_from(&model))).chosen(chosen)
    });
    Some(Menu::new("ai-model", at, rows.collect()))
}
