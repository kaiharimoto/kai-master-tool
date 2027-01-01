//! Ai on the slides: "Build with Ai" (`BuildWithAiDialog`), what the talk is to be before Ai fills it in, and "Restyle"
//! (`RestyleDialog`), the look described and nothing but the look changed, with its way back when it is done.

use neue_core::ai::drafts::Draft;
use neue_core::ai::web::one_line;
use neue_core::kotlin;
use neue_core::present::ai::present_brief::{self, PresentBrief};
use neue_core::present::ai::restyle_brief::{RestyleBrief, SUGGESTIONS};
use neue_core::present::modules;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use crate::ai::{pictures, slides};
use crate::brought::{self, For};
use crate::desk::Input;
use crate::drafts;
use crate::menus::Ask;
use crate::own_art;
use crate::parts::{self, Writing, Wrote};
use crate::present::holder::{Asks, Presentations};
use crate::shell::{After, App, Dialog, Field, Note};

const CANCEL: &str = "presentai:cancel";
const GO: &str = "presentai:go";
const FIELD: &str = "presentai:field";
const LENGTH: &str = "presentai:length:";
const TONE: &str = "presentai:tone:";
const MODULE: &str = "presentai:module:";
const SCRIPT: &str = "presentai:script";
const IDEA: &str = "presentai:idea:";
const ALL: &str = "presentai:all";
const THIS: &str = "presentai:this";
const READABLE: &str = "presentai:readable";
const PICTURE: &str = "presentai:picture";

/// How long the way back from a restyle is offered.
const BACK_MS: i64 = 12_000;

fn labelled(kit: &Kit, label: &str, inside: Vec<Node>) -> Node {
    let parts = std::iter::once(kit.label(label, false)).chain(inside).collect();
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
}

/// The parts of a form, a line apart.
fn form(kit: &Kit, parts: Vec<Node>) -> Node {
    Node::column(kit.px(tokens().grid.line as f32), Bias::START, parts).with(Modifier::FillMaxWidth)
}

/// Words beside each other, the first flush, on as many lines as they need.
fn flow(kit: &Kit, words: Vec<Node>) -> Node {
    Node::flow(0, Along::Start, 0, words).outside(vec![kit.flush_start()])
}

fn choice(kit: &Kit, words: &str, chosen: bool, name: String) -> Node {
    kit.chosen_word(words, chosen, chosen).pressing(Press::new(name))
}

/// A word that stays on while it is.
fn stays(kit: &Kit, words: &str, on: bool, name: String) -> Node {
    kit.action(words, ActionStyle { toggled: Some(on), ..ActionStyle::default() }).pressing(Press::new(name))
}

fn switch(kit: &Kit, on: bool, name: &str, label: &str) -> Node {
    Node::row(0, Bias::CENTER, vec![kit.toggle(on, label, false).pressing(Press::labelled(name, label))])
        .outside(vec![kit.flush_start()])
}

fn field(kit: &Kit, writing: Option<&Writing>, label: &str, (value, placeholder): (&str, &str)) -> Node {
    let (said, caret) = parts::written(writing, FIELD, value);
    let field = kit.field_typed(said, Some(label), placeholder, caret, None);
    field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(FIELD))]).named(FIELD)
}

fn footer(kit: &Kit, does: &str, why: Option<&str>) -> Vec<Node> {
    let style = ActionStyle { primary: true, disabled: why.is_some(), ..ActionStyle::default() };
    vec![
        kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
        kit.action(does, style).pressing(Press::new(GO).unless(why.is_some(), why)),
    ]
}

/// What `input` made of the field `writing` that says `words`: whether it was the field's, and whether Enter ended it.
fn takes(writing: &mut Option<Writing>, words: &mut String, input: &Input<'_>) -> (bool, bool) {
    let wrote = writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(input));
    if let Some(writing) = writing.as_ref().filter(|_| wrote == Wrote::Changed) {
        *words = writing.field.text().to_string();
    }
    (wrote != Wrote::Nothing, wrote == Wrote::Done)
}

/// What is half written for the talk that is open is kept by it, and by `what` of the two dialogs.
fn kept_by(app: &App, what: &str) -> Option<(String, String)> {
    let id = app.held::<Presentations>()?.open()?.id.clone();
    Some((format!("{what}|{id}"), id))
}

/// What was being written there as the app was ended.
fn taken_up(app: &App, what: &str) -> String {
    let had = kept_by(app, what).and_then(|(key, _)| drafts::take(app, &key));
    had.map(|had| had.over(FIELD, "")).unwrap_or_default()
}

fn put(app: &App, what: &str, words: &str) {
    if let Some((key, id)) = kept_by(app, what) {
        drafts::put(app, &key, Draft::of(&id).with(FIELD, words, ""));
    }
}

const BUILD: &str = "build";
const RESTYLE: &str = "restyle";

/// "Build with Ai".
struct Build {
    length: &'static str,
    tone: &'static str,
    modules: Vec<&'static str>,
    script: bool,
    extra: String,
    writing: Option<Writing>,
}

/// Opens it for the talk that is open, if one is.
pub(super) fn build(app: &mut App) {
    if !super::editing(app) || app.dialog_is::<Build>() {
        return;
    }
    app.open_dialog(Build {
        length: present_brief::STANDARD,
        tone: present_brief::TONE_TEACHING,
        modules: Vec::new(),
        script: true,
        extra: taken_up(app, BUILD),
        writing: None,
    });
}

impl Build {
    fn brief(&self, app: &App) -> Option<PresentBrief> {
        let p = app.held::<Presentations>()?.open()?;
        let offered = present_brief::OFFERED.iter().filter(|kind| self.modules.contains(kind));
        Some(PresentBrief {
            presentation_id: Some(p.id.clone()),
            deck_id: p.deck.as_ref().and_then(|deck| deck.deck_id.clone()),
            deck_name: p.deck.as_ref().map(|deck| one_line::joined(&deck.name)).unwrap_or_default(),
            style: p.style.clone(),
            length: self.length.to_string(),
            tone: self.tone.to_string(),
            modules: offered.map(ToString::to_string).collect(),
            script: self.script,
            extra: self.extra.clone(),
        })
    }
}

impl Dialog for Build {
    fn title(&self, app: &App) -> String {
        format!("Build with {}", app.assistant())
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(format!(
            "{} can use the saved deck and guide. Check the reasons, ratios and rulings before recording. Every edit can be \
             undone.",
            app.assistant()
        ))
    }

    fn width(&self) -> f32 {
        620.0
    }

    fn body(&self, kit: &Kit, _: &App, _: i32) -> Option<Node> {
        let quiet = |words: &str| kit.words(words, false, true);
        let lengths = present_brief::LENGTHS
            .map(|of| choice(kit, present_brief::length_name(of), of == self.length, format!("{LENGTH}{of}")));
        let tones = present_brief::TONES
            .map(|of| choice(kit, present_brief::tone_name(of), of == self.tone, format!("{TONE}{of}")));
        let offered = present_brief::OFFERED
            .map(|kind| stays(kit, modules::name(kind), self.modules.contains(&kind), format!("{MODULE}{kind}")));
        let script = if self.script {
            "In each slide's speaker notes, fitted to the length."
        } else {
            "Short private cues for speaking freely."
        };
        let long = quiet(&present_brief::length_line(self.length));
        let extra = (self.extra.as_str(), "Show the two cards I need before the first search");
        let parts = vec![
            labelled(kit, "How long the video runs", vec![flow(kit, lengths.into()), long]),
            labelled(kit, "Tone", vec![flow(kit, tones.into())]),
            labelled(
                kit,
                "Modules",
                vec![flow(kit, offered.into()), quiet("Made from the app's own data where it has it.")],
            ),
            labelled(kit, "Write my script", vec![switch(kit, self.script, SCRIPT, "Write my script"), quiet(script)]),
            field(kit, self.writing.as_ref(), "Anything else, if you like", extra),
        ];
        Some(form(kit, parts))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        footer(kit, "Build the slides", None)
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        let of = |from: &[&'static str], lead: &str| {
            let told = name.strip_prefix(lead)?;
            from.iter().find(|it| **it == told).copied()
        };
        match name {
            CANCEL => return After::Closes,
            GO => {
                if let Some(brief) = self.brief(app) {
                    slides::build(app, &brief);
                }
                return After::Closes;
            }
            SCRIPT => self.script = !self.script,
            FIELD => self.writing = Some(Writing::new(FIELD, &self.extra, false)),
            _ => {}
        }
        if let Some(length) = of(&present_brief::LENGTHS, LENGTH) {
            self.length = length;
        } else if let Some(tone) = of(&present_brief::TONES, TONE) {
            self.tone = tone;
        } else if let Some(kind) = of(&present_brief::OFFERED, MODULE) {
            match self.modules.iter().position(|it| *it == kind) {
                Some(at) => drop(self.modules.remove(at)),
                None => self.modules.push(kind),
            }
        }
        After::Stays
    }

    fn out_of_sight(&mut self, app: &mut App) {
        put(app, BUILD, &self.extra);
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        takes(&mut self.writing, &mut self.extra, &Input::Typed(words)).0
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        let (took, done) = takes(&mut self.writing, &mut self.extra, &Input::Key(key, false, false, false));
        if done {
            self.writing = None;
        }
        took
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        takes(&mut self.writing, &mut self.extra, &Input::Query(words)).0
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        let took = parts::edits(&mut self.writing, change);
        if let Some(writing) = &self.writing {
            self.extra = writing.field.text().to_string();
        }
        took
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}

/// "Restyle".
struct Restyle {
    ask: String,
    only_this: bool,
    readable: bool,
    writing: Option<Writing>,
    /// Enter in its field began it.
    over: bool,
}

/// Opens it for the talk that is open, if one is.
pub(super) fn restyle(app: &mut App) {
    if !super::editing(app) || app.dialog_is::<Restyle>() {
        return;
    }
    let ask = taken_up(app, RESTYLE);
    app.open_dialog(Restyle { ask, only_this: false, readable: true, writing: None, over: false });
}

impl Restyle {
    /// Why it cannot begin, while it cannot.
    fn why_not(&self, app: &App) -> Option<&'static str> {
        let (pictures, reading) = slides::pictures(app);
        if reading {
            Some("The picture is still being read")
        } else if kotlin::is_blank(&self.ask) && pictures == 0 {
            Some("Describe the look, or add a picture")
        } else {
            None
        }
    }

    /// Begins, as the slides look now kept for the way back.
    fn go(&self, app: &mut App) {
        let picture = slides::pictures(app).0 > 0;
        let brief = app.with(|present: &mut Presentations, _| {
            let p = present.open().cloned()?;
            let at = present.slide_index();
            let slide = p.slides.get(at).filter(|_| self.only_this);
            let brief = RestyleBrief {
                presentation_id: p.id.clone(),
                ask: self.ask.clone(),
                slide_id: slide.map(|slide| slide.id.clone()),
                slide_number: i32::try_from(at + 1).unwrap_or(i32::MAX),
                readable: self.readable,
                picture,
            };
            present.restyle_before = Some(p);
            Some(brief)
        });
        if let Some(brief) = brief {
            slides::restyle(app, &brief);
        }
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        takes(&mut self.writing, &mut self.ask, input).0
    }
}

impl Dialog for Restyle {
    fn title(&self, _: &App) -> String {
        "Restyle".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(format!(
            "{} changes how the slides look \u{2014} the theme, colors, faces and backgrounds \u{2014} and never the words, cards \
             or notes. Undo restyle puts it all back.",
            app.assistant()
        ))
    }

    fn width(&self) -> f32 {
        600.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let quiet = |words: &str| kit.words(words, false, true);
        let (pictures, reading) = slides::pictures(app);
        let ideas = SUGGESTIONS.iter().enumerate();
        let ideas = ideas.map(|(i, idea)| stays(kit, idea, self.ask == *idea, format!("{IDEA}{i}"))).collect();
        let asks = (self.ask.as_str(), "Black and lime like my channel, big bold titles");
        let described = vec![field(kit, self.writing.as_ref(), "Describe the look", asks), flow(kit, ideas)];
        let whole = [("Whole presentation", false, ALL), ("This slide", true, THIS)]
            .map(|(words, this, name)| choice(kit, words, self.only_this == this, name.to_string()));
        let another = if pictures > 0 { "Another picture" } else { "Add a picture" };
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        let there = if reading {
            "Reading the picture\u{2026}".to_string()
        } else if pictures > 0 {
            format!("{pictures} attached: {} takes its colors from it", app.assistant())
        } else {
            "None".to_string()
        };
        let picture = vec![kit.action(another, opens).pressing(Press::new(PICTURE)), quiet(&there)];
        let easy = "Keep it easy to read";
        let parts = vec![
            Node::column(0, Bias::START, described).with(Modifier::FillMaxWidth),
            labelled(kit, "For", vec![flow(kit, whole.into())]),
            labelled(
                kit,
                easy,
                vec![
                    switch(kit, self.readable, READABLE, easy),
                    quiet("Every word at 4.5 to 1 against what is behind it"),
                ],
            ),
            labelled(
                kit,
                "A picture, if you like: your logo, banner or channel",
                vec![kit.across(0, picture).outside(vec![kit.flush_start()])],
            ),
        ];
        Some(form(kit, parts))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        footer(kit, "Restyle the slides", self.why_not(app))
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        match name {
            CANCEL => return After::Closes,
            GO => {
                self.go(app);
                return After::Closes;
            }
            FIELD => self.writing = Some(Writing::new(FIELD, &self.ask, false)),
            ALL => self.only_this = false,
            THIS => self.only_this = true,
            READABLE => self.readable = !self.readable,
            PICTURE => brought::ask(app, For::Dialog, Ask::ChoosePicture),
            _ => {
                let idea = name.strip_prefix(IDEA).and_then(|at| SUGGESTIONS.get(at.parse::<usize>().ok()?));
                if let Some(idea) = idea {
                    self.ask = (*idea).to_string();
                }
            }
        }
        After::Stays
    }

    fn given(&mut self, app: &mut App, picture: &[u8]) -> bool {
        let name = format!("picture.{}", own_art::kind(picture).unwrap_or("png"));
        pictures::attach(app, &name, picture);
        true
    }

    fn out_of_sight(&mut self, app: &mut App) {
        put(app, RESTYLE, &self.ask);
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        let (took, done) = takes(&mut self.writing, &mut self.ask, &Input::Key(key, false, false, false));
        if done && !kotlin::is_blank(&self.ask) && self.why_not(app).is_none() {
            self.go(app);
            self.over = true;
        }
        took
    }

    fn over(&self) -> bool {
        self.over
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        let took = parts::edits(&mut self.writing, change);
        if let Some(writing) = &self.writing {
            self.ask = writing.field.text().to_string();
        }
        took
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}

/// `RestyleWatcher`: an answer over while there is a look to go back to says so, with the way back. Whether it did.
pub(crate) fn watch(app: &mut App) -> bool {
    let Some(present) = app.held::<Presentations>() else { return false };
    let restyling = present.restyle_before.is_some() && slides::answering(app);
    if present.restyling == restyling {
        return false;
    }
    let before = app.with(|present: &mut Presentations, _| {
        present.restyling = restyling;
        present.restyle_before.is_some()
    });
    if restyling || !before {
        return false;
    }
    let back = |app: &mut App| app.with(|present: &mut Presentations, _| present.undo_restyle());
    app.notes.say(Note::new("Restyled").with("Undo restyle", back).lasting(BACK_MS));
    true
}

/// What the page was to ask, asked. Whether there was anything.
pub(super) fn asked(app: &mut App) -> bool {
    match app.with(|present: &mut Presentations, _| present.asks.take()) {
        None => return false,
        Some(Asks::New) => super::new::open(app, None),
        Some(Asks::Build) => build(app),
        Some(Asks::Restyle) => restyle(app),
    }
    true
}
