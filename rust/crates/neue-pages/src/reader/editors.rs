//! The reader's editors (`GuideTextEditor.kt`, `KeyTaglineEditor.kt`, `GuideHomeEditor.kt`): each keeps its own draft while
//! it is open. A guide saved elsewhere meanwhile changes what the draft is compared with, never the draft.

use std::cell::RefCell;

use neue_core::ai::drafts::Draft as HalfWritten;
use neue_core::ai::report::book::guide_book;
use neue_core::ai::report::book::guide_facts::GuideFacts;
use neue_core::ai::report::book::guide_home::{self, GuideHome};
use neue_core::ai::report::book::key_tagline::{CUSTOM, KeyTagline, NONE, TEMPLATE_WORDS};
use neue_core::json;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::text::Caret;
use neue_kit::tokens::tokens;
use neue_store::guide_art;
use skia_safe::textlayout::TextAlign;

use super::editing::{self, Draft, Edit, free};
use super::exports::{self, Doing, Exports};
use super::shelf::{self, Books};
use crate::brought::{self, For};
use crate::desk::Input;
use crate::drafts;
use crate::menus::Ask;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Field};

pub(super) const DESK_UPDATES: &str = "Your desk is updating this guide. Pause the campaign or edit on the desk.";
const CANCEL: &str = "editor:cancel";
const SAVE: &str = "editor:save";
const FIELD: &str = "editor:field:";

pub(super) fn act(kit: &Kit, words: &str, name: impl Into<String>, style: ActionStyle, why: Option<&str>) -> Node {
    kit.action(words, style).pressing(Press::new(name).unless(style.disabled, why))
}

pub(super) fn plain(kit: &Kit, words: &str, name: impl Into<String>) -> Node {
    act(kit, words, name, ActionStyle::default(), None)
}

/// The same at the start of its line.
pub(super) fn first(kit: &Kit, node: Node) -> Node {
    node.outside(vec![kit.flush_start()])
}

pub(super) fn along(row: Vec<Node>) -> Node {
    Node::flow_plain(0, 0, row).with(Modifier::FillMaxWidth)
}

/// How tall a field of between `least` and `most` lines may be, in pixels.
pub(super) fn of_lines(kit: &Kit, (least, most): (i32, i32)) -> (i32, i32) {
    let line = (20.0 * kit.sp(Role::Text)).round() as i32;
    (line * least, line * most)
}

/// Words that may be several lines, called `name` and to a screen reader `label`, between `least` and `most` pixels tall.
pub(super) fn lines(
    kit: &Kit,
    app: &App,
    (name, label): (&str, &str),
    (said, caret): (&str, Option<Caret>),
    hint: &str,
    (least, most): (i32, i32),
) -> Node {
    let mut inside = Vec::new();
    if said.is_empty() && !hint.is_empty() {
        inside.push(kit.nu_text(hint, Role::Text, kit.colors.quiet, None, TextAlign::Left));
    }
    let scroll = format!("scroll:dialog:{name}");
    let typed = kit.typed(said, caret, None).outside(vec![
        Modifier::FillMaxWidth,
        Modifier::HeightIn(least, neue_kit::layout::INFINITY),
        Modifier::Editable(said.to_string()),
        Modifier::Silent,
    ]);
    let typed = typed.outside(vec![Modifier::HeightIn(0, most), Modifier::VerticalScrolled(0, app.scrolled(&scroll))]);
    inside.push(typed.named(scroll));
    Node::stack((Bias::START, Bias::START), inside).outside(vec![
        Modifier::FillMaxWidth,
        Modifier::Describes(label.to_string()),
        Modifier::Press(Press::field(name)),
        Modifier::Named(name.to_string()),
    ])
}

/// A field of one line under its name, `label`.
pub(super) fn one(kit: &Kit, name: &str, label: &str, (said, caret): (&str, Option<Caret>), hint: &str) -> Node {
    let field = kit.field_typed(said, Some(label), hint, caret, None);
    field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(name))]).named(name)
}

pub(super) fn spaced(kit: &Kit, column: Vec<Node>) -> Node {
    Node::column(kit.px(tokens().grid.line as f32), Bias::START, column).with(Modifier::FillMaxWidth)
}

// ---- a passage's words ------------------------------------------------------------------------------------------------

/// `GuideTextEditor`.
pub struct TextEditor {
    deck: String,
    original: Edit,
    base: Edit,
    /// The passage as it is saved now; none once it moved or was taken out.
    latest: Option<Edit>,
    draft: Draft,
    writing: Option<Writing>,
    confirm: bool,
    feedback: Option<String>,
    version: u64,
}

impl TextEditor {
    /// The editor of `edit`, in the guide of `deck`.
    pub fn new(app: &App, deck: &str, edit: Edit) -> Self {
        let draft = edit.parts.iter().map(|p| (p.key.clone(), p.value.clone())).collect();
        let version = app.held::<Books>().map_or(0, |b| b.version);
        let latest = Some(edit.clone());
        let base = edit.clone();
        let mut editor = TextEditor {
            deck: deck.into(),
            original: edit,
            base,
            latest,
            draft,
            writing: None,
            confirm: false,
            feedback: None,
            version,
        };
        // What was being written as the app was ended: over the words it was begun on, so that what was saved elsewhere since is asked
        // about as it is while the editor is open.
        if let Some(draft) = drafts::take(app, &editor.kept_by()) {
            for part in &mut editor.base.parts {
                if let Some(word) = draft.words.get(&part.key) {
                    part.value.clone_from(&word.base);
                }
            }
            for (key, word) in &draft.words {
                editor.set(key, &word.text);
            }
            editor.follow(app);
        }
        // At a desk whoever opens it types at once. On a phone the keyboard would stand over half of what they came to read.
        let first = editor.base.parts.first().filter(|_| !app.builder.form.phone());
        editor.writing = first.map(|p| Writing::new(&format!("{FIELD}{}", p.key), editor.drafted(&p.key), !p.line));
        editor
    }

    /// What its draft is kept by.
    fn kept_by(&self) -> String {
        let at = &self.original.place;
        let hand = at.hand.map(|hand| hand.to_string()).unwrap_or_default();
        let whole = (at.style, at.methodology);
        format!("text|{}|{}|{}|{}|{}|{hand}|{whole:?}", self.deck, at.chapter, at.section, at.block, at.card)
    }

    fn drafted(&self, key: &str) -> &str {
        self.draft.iter().find(|(k, _)| k == key).map_or("", |(_, said)| said)
    }

    fn set(&mut self, key: &str, said: &str) {
        if let Some((_, was)) = self.draft.iter_mut().find(|(k, _)| k == key) {
            *was = said.to_string();
        }
    }

    fn dirty(&self) -> bool {
        self.base.parts.iter().any(|p| self.drafted(&p.key) != p.value)
    }

    fn conflicts(&self) -> Vec<editing::Part> {
        self.latest.as_ref().map(|now| self.base.conflicts(now, &self.draft)).unwrap_or_default()
    }

    fn problem(&self) -> Option<String> {
        if self.latest.is_none() {
            return Some("This passage moved or was removed. Copy your draft before closing.".into());
        }
        if !self.conflicts().is_empty() {
            return Some("This text changed elsewhere. Compare both versions before saving.".into());
        }
        let missing = self.base.parts.iter().find(|p| p.required && kotlin::is_blank(self.drafted(&p.key)));
        // A part with no title is not scolded for it before anything is written.
        missing.filter(|_| self.dirty()).map(|p| format!("{} cannot be empty.", p.label))
    }

    /// The passage as the file has it now: what the person has left alone follows it.
    fn follow(&mut self, app: &App) {
        let book = guide_book::read(shelf::read(app, &guide_book::path(&self.deck)).as_deref()).map(|b| b.with_ids());
        self.latest = match &book {
            None if self.original.begins.is_some() => Some(self.original.clone()),
            None => None,
            Some(book) => editing::edit_at(book, &self.original.place).filter(|now| self.original.same_place(now)),
        };
        let Some(latest) = self.latest.clone() else { return };
        let mut parts = std::mem::take(&mut self.base.parts);
        for (was, now) in parts.iter_mut().zip(latest.parts) {
            if self.drafted(&was.key) == was.value || self.drafted(&was.key) == now.value {
                self.set(&now.key, &now.value);
                if let Some(writing) = self.writing.as_mut().filter(|w| w.name == format!("{FIELD}{}", now.key)) {
                    writing.kept(now.value.clone());
                }
                *was = now;
            }
        }
        self.base.parts = parts;
    }

    fn save(&mut self, app: &mut App) -> After {
        if !self.dirty() || self.problem().is_some() || self.confirm {
            return After::Stays;
        }
        let saved = free(app, &self.deck, DESK_UPDATES)
            .and_then(|()| editing::save_text(app, &self.deck, &self.base, &self.draft));
        // Another hand may have reached the file before this one heard of it.
        shelf::changed(app);
        match saved {
            Ok(()) => {
                app.note("Guide saved");
                After::Closes
            }
            Err(why) => {
                self.feedback = Some(why);
                After::Stays
            }
        }
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        let Some(writing) = self.writing.as_mut().filter(|_| !self.confirm) else { return false };
        let wrote = writing.takes(input);
        let key = writing.name[FIELD.len()..].to_string();
        let said = writing.field.text().to_string();
        match wrote {
            Wrote::Nothing => return false,
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                self.set(&key, &said);
                self.feedback = None;
            }
            Wrote::Moved => {}
        }
        true
    }

    /// What was saved elsewhere, and the two ways on.
    fn elsewhere(kit: &Kit, part: &editing::Part) -> Node {
        let choose = [("Use saved", "editor:saved:"), ("Keep draft", "editor:draft:")];
        let row = choose.map(|(words, name)| plain(kit, words, format!("{name}{}", part.key)));
        let said = if kotlin::is_blank(&part.value) { "Empty" } else { &part.value };
        let head = format!("Saved elsewhere \u{b7} {}", part.label);
        let column = vec![
            kit.nu_text(&head, Role::Label, kit.colors.ink, Some(2), TextAlign::Left),
            kit.words(said, false, false),
            first(kit, along(row.into())),
        ];
        Node::column(kit.px(8.0), Bias::START, column).with(Modifier::FillMaxWidth)
    }
}

impl Dialog for TextEditor {
    fn title(&self, _: &App) -> String {
        format!("Edit {}", kotlin::lowercase(&self.original.title))
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let words = |said: &str, medium: bool| kit.words(said, medium, false);
        let mut column = Vec::new();
        if self.original.place.methodology {
            column.push(words(
                "This text appears in the published guide. Describe the pilot\u{2019}s role, AI assistance, checks, open \
                 questions and a corrections link. Leave blank to omit it. Private review records stay separate.",
                false,
            ));
        }
        let style = self.original.place.style;
        if style {
            column.push(words(
                "These instructions guide future drafts and writing passes for this guide. Existing chapters stay as \
                 written. Clear the field to use the default style.",
                false,
            ));
        }
        if self.confirm {
            column.push(words(DISCARD, false));
        }
        column.extend(self.problem().map(|problem| words(&problem, true)));
        let signs = |part: &editing::Part| ["[[", "**"].iter().any(|sign| self.drafted(&part.key).contains(sign));
        if !self.confirm && self.base.parts.iter().any(signs) {
            column.push(words("[[ ]] around a card's name shows the card. ** ** around words makes them bold.", false));
        }
        let conflicts = self.conflicts();
        column.extend(conflicts.iter().map(|part| Self::elsewhere(kit, part)));
        if self.latest.is_none() || self.feedback.is_some() || !conflicts.is_empty() {
            column.push(first(kit, plain(kit, "Copy draft", "editor:copy")));
        }
        column.extend(self.feedback.as_ref().map(|said| words(said, false)));
        for part in self.base.parts.iter().filter(|_| !self.confirm) {
            let name = format!("{FIELD}{}", part.key);
            let said = parts::written(self.writing.as_ref(), &name, self.drafted(&part.key));
            column.push(if part.line {
                one(kit, &name, &part.label, said, "").outside(vec![Modifier::Describes(part.label.clone())])
            } else {
                let hint = if style {
                    "For example, write in first person. Call the other player \u{201c}my opponent\u{201d} and use \
                     \u{201c}you\u{201d} when coaching the reader."
                } else {
                    ""
                };
                let tall = of_lines(kit, (if style { 6 } else { 3 }, 10));
                let label = kit.nu_text(&part.label, Role::Label, kit.colors.ink, Some(3), TextAlign::Left);
                let field = lines(kit, app, (&name, &part.label), said, hint, tall);
                Node::column(kit.px(8.0), Bias::START, vec![label, field]).with(Modifier::FillMaxWidth)
            });
        }
        Some(spaced(kit, column))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        if self.confirm {
            return letting_go(kit);
        }
        let problem = self.problem();
        let save = ActionStyle { disabled: !self.dirty() || problem.is_some(), ..primary };
        vec![plain(kit, "Cancel", CANCEL), act(kit, "Save", SAVE, save, problem.as_deref())]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if let Some(key) = name.strip_prefix(FIELD) {
            let line = self.base.parts.iter().any(|p| p.key == key && p.line);
            self.writing = Some(Writing::new(name, self.drafted(key), !line));
            return After::Stays;
        }
        for (prefix, saved) in [("editor:saved:", true), ("editor:draft:", false)] {
            let Some(key) = name.strip_prefix(prefix) else { continue };
            let now = self.latest.as_ref().and_then(|l| l.parts.iter().find(|p| p.key == key)).cloned();
            let Some(now) = now else { continue };
            if saved {
                self.set(key, &now.value);
                self.writing = None;
            }
            if let Some(base) = self.base.parts.iter_mut().find(|p| p.key == key) {
                *base = now;
            }
            self.feedback = None;
        }
        match name {
            CANCEL if self.dirty() => self.confirm = true,
            CANCEL | "editor:discard" => return After::Closes,
            "editor:keep" => self.confirm = false,
            SAVE => return self.save(app),
            "editor:copy" => {
                let all: Vec<&str> = self.base.parts.iter().map(|p| self.drafted(&p.key)).collect();
                app.asked.push(Ask::Copy { text: all.join("\n\n"), said: String::new() });
                self.feedback = Some("Draft copied.".into());
            }
            _ => {}
        }
        After::Stays
    }

    fn back(&mut self, _: &mut App) -> bool {
        self.confirm |= self.dirty();
        self.confirm
    }

    fn saves(&mut self, app: &mut App) -> Option<After> {
        Some(self.save(app))
    }

    fn out_of_sight(&mut self, app: &mut App) {
        let of = HalfWritten::of(&self.deck);
        let all =
            self.base.parts.iter().fold(of, |all, part| all.with(&part.key, self.drafted(&part.key), &part.value));
        drafts::put(app, &self.kept_by(), all);
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.takes(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        !self.confirm && parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    fn settle(&mut self, app: &mut App, _: &crate::shell::Drawn<'_>) -> bool {
        let version = app.held::<Books>().map_or(0, |b| b.version);
        if version == self.version {
            return false;
        }
        self.version = version;
        self.follow(app);
        true
    }
}

/// What a draft not kept asks before it is let go, and the two ways on.
const DISCARD: &str = "Discard your unsaved changes?";

fn letting_go(kit: &Kit) -> Vec<Node> {
    let primary = ActionStyle { primary: true, ..ActionStyle::default() };
    vec![plain(kit, "Discard draft", "editor:discard"), act(kit, "Keep editing", "editor:keep", primary, None)]
}

// ---- the cover's line -------------------------------------------------------------------------------------------------

const TEMPLATE: &str = "tagline:template:";
const FIGURE: &str = "tagline:figure";
const CAPTION: &str = "tagline:caption";

/// `KeyTaglineEditor`.
pub struct TaglineEditor {
    deck: String,
    original: KeyTagline,
    /// Each template's own draft: another chosen keeps what was typed for the last.
    drafts: Vec<KeyTagline>,
    template: String,
    facts: GuideFacts,
    writing: Option<Writing>,
    error: Option<String>,
    confirm: bool,
}

impl TaglineEditor {
    /// The editor of `original`, shown with the deck's own `facts`.
    pub fn new(deck: &str, original: KeyTagline, facts: GuideFacts) -> Self {
        let (drafts, template) = (vec![original.clone()], original.template.clone());
        TaglineEditor {
            deck: deck.into(),
            original,
            drafts,
            template,
            facts,
            writing: None,
            error: None,
            confirm: false,
        }
    }

    fn blank(template: &str) -> KeyTagline {
        KeyTagline { template: template.into(), text: String::new(), value: String::new() }
    }

    fn draft(&self) -> KeyTagline {
        let kept = self.drafts.iter().find(|d| d.template == self.template).cloned();
        kept.unwrap_or_else(|| Self::blank(&self.template))
    }

    /// `taglineChanged`: whether anything written here is not kept, in the template chosen or in another one written in
    /// before it.
    fn dirty(&self) -> bool {
        let kept = |d: &KeyTagline| {
            if d.template == self.original.template { *d == self.original } else { *d == Self::blank(&d.template) }
        };
        self.template != self.original.template || !self.drafts.iter().all(kept)
    }

    /// Asks before a draft is let go. Whether it stays.
    fn asks(&mut self) -> bool {
        self.confirm |= self.dirty();
        if self.confirm {
            self.writing = None;
        }
        self.confirm
    }

    fn keep(&mut self, draft: KeyTagline) {
        match self.drafts.iter_mut().find(|d| d.template == draft.template) {
            Some(was) => *was = draft,
            None => self.drafts.push(draft),
        }
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        let wrote = writing.takes(input);
        let (figure, said) = (writing.name == FIGURE, writing.field.text().to_string());
        match wrote {
            Wrote::Nothing => return false,
            Wrote::Done => self.writing = None,
            _ => {
                let mut draft = self.draft();
                *(if figure { &mut draft.value } else { &mut draft.text }) = said;
                self.keep(draft);
            }
        }
        true
    }
}

impl Dialog for TaglineEditor {
    fn title(&self, _: &App) -> String {
        "Key tagline".into()
    }

    fn body(&self, kit: &Kit, _: &App, _: i32) -> Option<Node> {
        if self.confirm {
            return Some(kit.words(DISCARD, false, false));
        }
        let draft = self.draft();
        let mut templates = vec![kit.label("Template", false)];
        for (id, words) in TEMPLATE_WORDS {
            let on = ActionStyle { toggled: Some(self.template == *id), ..ActionStyle::default() };
            templates.push(first(kit, act(kit, words, format!("{TEMPLATE}{id}"), on, None)));
        }
        let mut column = vec![Node::column(0, Bias::START, templates)];
        let writing = self.writing.as_ref();
        if self.template == CUSTOM {
            let said = parts::written(writing, FIGURE, &draft.value);
            let figure = one(kit, FIGURE, "Figure (optional)", said, "For example, 50%");
            column.push(figure.outside(vec![Modifier::Describes("Tagline figure".into())]));
        }
        if self.template != NONE {
            let custom = self.template == CUSTOM;
            let hint = if custom { "What should readers take away?" } else { "Use the template wording" };
            let caption = one(kit, CAPTION, "Caption", parts::written(writing, CAPTION, &draft.text), hint);
            column.push(caption.outside(vec![Modifier::Describes("Tagline caption".into())]));
            let mut shown = vec![kit.label("Cover preview", false)];
            match (draft.problem(), draft.resolve(&self.facts)) {
                (Some(problem), _) => shown.push(kit.words(&problem, false, true)),
                (None, Some(preview)) => {
                    if !kotlin::is_blank(&preview.value) {
                        shown.push(kit.title(&preview.value, false));
                    }
                    shown.push(kit.words(&preview.text, false, false));
                }
                (None, None) => {
                    shown.push(kit.words("This deck has no figure for this template.", false, true));
                }
            }
            column.push(Node::column(0, Bias::START, shown));
        }
        column.extend(self.error.as_ref().map(|error| kit.words(error, false, false)));
        Some(spaced(kit, column))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        if self.confirm {
            return letting_go(kit);
        }
        let problem = self.draft().problem();
        let save = ActionStyle { primary: true, disabled: problem.is_some(), ..ActionStyle::default() };
        vec![plain(kit, "Cancel", CANCEL), act(kit, "Save", SAVE, save, problem.as_deref())]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if let Some(template) = name.strip_prefix(TEMPLATE) {
            self.template = template.to_string();
            self.writing = None;
            return After::Stays;
        }
        match name {
            FIGURE => self.writing = Some(Writing::new(name, &self.draft().value, false)),
            CAPTION => self.writing = Some(Writing::new(name, &self.draft().text, false)),
            SAVE => match free(
                app,
                &self.deck,
                "Your desk is updating this guide. Edit its tagline on the desk or pause that campaign.",
            )
            .and_then(|()| editing::save_tagline(app, &self.deck, &self.original, &self.draft()))
            {
                Ok(()) => {
                    shelf::changed(app);
                    return After::Closes;
                }
                Err(why) => self.error = Some(why),
            },
            "editor:keep" => self.confirm = false,
            CANCEL if self.asks() => {}
            _ => return After::Closes,
        }
        After::Stays
    }

    fn back(&mut self, _: &mut App) -> bool {
        self.asks()
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.takes(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}

// ---- the home's design ------------------------------------------------------------------------------------------------

const CODE: [&str; 5] = ["home:component", "home:picks", "home:elements", "home:css", "home:imported"];
/// What each of [`CODE`] is to a screen reader.
const CODE_SAYS: [&str; 5] = ["Artwork code", "Artwork settings", "Home elements", "Custom CSS", "Design JSON"];
const HOME: &str = "home:";

/// `GuideHomeEditor`. Its code and its style are the browser's page's; the reader draws the words and the pictures.
#[derive(Clone)]
pub struct HomeEditor {
    deck: String,
    original: GuideHome,
    design: GuideHome,
    picks: String,
    importing: bool,
    imported: String,
    feedback: Option<String>,
    pack: Option<String>,
    writing: Option<Writing>,
    confirm: bool,
    /// The pack last looked into, whether it is on this device, and whether it has a tuner.
    known: RefCell<Option<(String, bool, bool)>>,
    version: u64,
}

impl HomeEditor {
    /// The editor of `original`.
    pub fn new(deck: &str, original: GuideHome) -> Self {
        HomeEditor {
            deck: deck.into(),
            design: original.clone(),
            picks: Self::kept_picks(&original),
            original,
            importing: false,
            imported: String::new(),
            feedback: None,
            pack: None,
            writing: None,
            confirm: false,
            known: RefCell::new(None),
            version: 0,
        }
    }

    fn kept_picks(home: &GuideHome) -> String {
        home.finish.clone().map(|finish| json::to_text(&json::Element::Object(finish))).unwrap_or_default()
    }

    /// Asks before a draft is let go. Whether it stays.
    fn asks(&mut self) -> bool {
        self.confirm |= self.design != self.original
            || self.picks != Self::kept_picks(&self.original)
            || !kotlin::is_blank(&self.imported);
        if self.confirm {
            self.writing = None;
        }
        self.confirm
    }

    fn draft(&self) -> Result<GuideHome, String> {
        editing::with_picks(&self.design, &self.picks)
    }

    fn problem(&self) -> Option<String> {
        self.draft().map_or_else(Some, |home| home.problem())
    }

    /// Whether the home is drawn with artwork of its own, whether that is on this device, and whether it has a tuner. The
    /// pack is read once for each: checking one reads all of it.
    fn art(&self, app: &App) -> (bool, bool, bool) {
        let custom = self.design.enabled && self.design.artwork == "custom";
        let id = &self.design.asset_id;
        if !custom || kotlin::is_blank(id) {
            return (custom, false, false);
        }
        let mut known = self.known.borrow_mut();
        if known.as_ref().is_none_or(|(of, ..)| of != id) {
            let here = app.folder.as_ref().is_some_and(|root| guide_art::installed(root, id));
            let tuner = here && app.folder.as_ref().is_some_and(|root| guide_art::has_tuner(root, id));
            *known = Some((id.clone(), here, tuner));
        }
        let (here, tuner) = known.as_ref().map_or((false, false), |(_, here, tuner)| (*here, *tuner));
        (custom, here, tuner)
    }

    /// What it is waiting for, in which its own controls wait too.
    fn busy(app: &App) -> Option<&'static str> {
        exports::opening(app).map(|what| match what {
            Doing::Preview(true) => "Opening tuner\u{2026}",
            _ => "Opening guide\u{2026}",
        })
    }

    fn preview(&mut self, app: &mut App, tuner: bool) {
        if let Ok(home) = self.draft() {
            self.feedback = exports::open(app, &self.deck, Some(home), tuner).err();
        }
    }

    fn preview_problem(&self, app: &App) -> Option<String> {
        let (custom, here, _) = self.art(app);
        if custom && !kotlin::is_blank(&self.design.asset_id) && !here {
            return Some("Import the missing artwork or detach it to use code alone.".into());
        }
        self.problem()
    }

    fn code(&mut self, name: &str) -> &mut String {
        match name {
            "home:component" => &mut self.design.component,
            "home:picks" => &mut self.picks,
            "home:elements" => &mut self.design.elements,
            "home:css" => &mut self.design.css,
            _ => &mut self.imported,
        }
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        let wrote = writing.takes(input);
        let (name, said) = (writing.name.clone(), writing.field.text().to_string());
        if wrote == Wrote::Changed {
            *self.code(&name) = said;
            self.feedback = None;
        }
        wrote != Wrote::Nothing
    }

    fn choices(kit: &Kit, label: &str, value: &str, key: &str, options: &[(&str, &str)]) -> Node {
        let mut row = Vec::new();
        for (i, (id, words)) in options.iter().enumerate() {
            let on = ActionStyle { toggled: Some(value == *id), ..ActionStyle::default() };
            let one = act(kit, words, format!("{HOME}{key}:{id}"), on, None);
            row.push(if i == 0 { first(kit, one) } else { one });
        }
        Node::column(0, Bias::START, vec![kit.label(label, false), along(row)])
    }

    /// `CodeField`: the field at `at` of [`CODE`].
    fn typed_in(&self, kit: &Kit, app: &App, at: usize, kept: &str, hint: &str) -> Node {
        let name = CODE[at];
        let said = parts::written(self.writing.as_ref(), name, kept);
        lines(kit, app, (name, CODE_SAYS[at]), said, hint, (kit.px(48.0), kit.px(192.0)))
    }

    /// The artwork's own part: its file, its code and its settings.
    fn artwork(&self, kit: &Kit, app: &App, here: bool) -> Vec<Node> {
        let id = &self.design.asset_id;
        let quiet = |words: &str| kit.words(words, false, true);
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        let short: String = id.chars().take(10).collect();
        let stands = match (kotlin::is_blank(id), here) {
            (true, _) => "Import a file or write code below".to_string(),
            (false, true) => format!("On this device \u{b7} {short}"),
            (false, false) => format!("Missing on this device \u{b7} {short}"),
        };
        let words = if kotlin::is_blank(id) { "Import file" } else { "Change file" };
        let mut row = vec![first(kit, act(kit, words, "home:import", opens, None))];
        if here {
            row.push(act(kit, "Copy pack", "home:copy-pack", opens, None));
        }
        if !kotlin::is_blank(id) {
            let press = Press::new("home:detach").caption("Keep the file on this device and use code alone");
            row.push(kit.action("Detach", ActionStyle::default()).pressing(press));
        }
        let mut file = vec![
            kit.label(&stands, false),
            quiet(
                "Choose a PNG, WebP, JPEG, HTML file or ZIP. Imported files stay on this device. Shared interactive HTML \
                 includes them.",
            ),
            along(row),
        ];
        file.extend(self.pack.as_ref().map(|said| kit.words(said, false, false)));
        let code = vec![
            kit.label("Artwork code", false),
            quiet(
                "Write HTML, CSS and JavaScript for the sandbox. This code overrides index.html. Reference pack files with \
                 src=\"image.png\" or asset('image.png').",
            ),
            self.typed_in(kit, app, 0, &self.design.component, "Add HTML or a canvas"),
            quiet(
                "A ZIP can include index.html, tuner.html and a static poster.png or poster.webp for the app reader.",
            ),
        ];
        vec![Node::column(0, Bias::START, file), Node::column(0, Bias::START, code)]
    }

    fn settings(&self, kit: &Kit, app: &App) -> Node {
        let mut column = vec![kit.label("Artwork settings", false)];
        let (.., tuner) = self.art(app);
        let mut row = Vec::new();
        if tuner {
            let problem = self.preview_problem(app);
            let off = problem.is_some() || Self::busy(app).is_some();
            let style = ActionStyle { disabled: off, ..ActionStyle::default() };
            row.push(first(kit, act(kit, "Open tuner", "home:tuner", style, problem.as_deref())));
        }
        if !kotlin::is_blank(&self.picks) {
            row.push(plain(kit, "Use defaults", "home:defaults"));
        }
        if !row.is_empty() {
            column.push(along(row));
        }
        let hint = if tuner { "Paste tuner picks or JSON" } else { "Optional JSON object" };
        column.push(self.typed_in(kit, app, 1, &self.picks, hint));
        Node::column(0, Bias::START, column)
    }

    fn import(&mut self, app: &App, name: &str, bytes: &[u8]) {
        let Some(root) = &app.folder else {
            self.pack = Some("This window keeps nothing, so nothing was imported.".into());
            return;
        };
        // A pack never changes: only this draft names the new one until it is saved.
        self.pack = Some(match guide_art::install(root, bytes, name) {
            Ok(id) => {
                self.design.asset_id = id;
                self.known = RefCell::new(None);
                self.feedback = None;
                format!("Using {name} in this draft.")
            }
            Err(why) => why,
        });
    }

    fn apply(&mut self) {
        let next = guide_home::parse(kotlin::trim(&self.imported));
        self.feedback = Some(match next.map(|home| (home.problem(), home)) {
            None => "Paste the JSON from Copy design.".into(),
            Some((Some(problem), _)) => problem,
            Some((None, home)) => {
                let fresh = HomeEditor::new(&self.deck, home);
                (self.design, self.picks) = (fresh.design, fresh.picks);
                (self.importing, self.imported, self.writing, self.pack) = (false, String::new(), None, None);
                "Design loaded. Save to keep it.".into()
            }
        });
    }
}

impl Dialog for HomeEditor {
    fn title(&self, _: &App) -> String {
        "Guide design".into()
    }

    fn width(&self) -> f32 {
        let grid = tokens().grid;
        (6 * grid.module + 5 * grid.gutter) as f32
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        if let Some(busy) = Self::busy(app) {
            return Some(kit.words(busy, false, false));
        }
        if self.confirm {
            return Some(kit.words(DISCARD, false, false));
        }
        let design = &self.design;
        let quiet = |words: &str| kit.words(words, false, true);
        let on = |on: bool| ActionStyle { toggled: Some(on), ..ActionStyle::default() };
        let mut home = vec![
            kit.label("Home page", false),
            along(vec![
                first(kit, act(kit, "Standard", "home:standard", on(!design.enabled), None)),
                act(kit, "Custom", "home:custom", on(design.enabled), None),
            ]),
        ];
        if design.enabled {
            home.push(quiet(
                "The app reader uses a native preview. Open guide shows the interactive page with your code and CSS.",
            ));
        }
        let mut column = vec![Node::column(0, Bias::START, home)];
        if design.enabled {
            let (custom, here, _) = self.art(app);
            let art = [("cover", "Deck art"), ("custom", "Custom art"), ("none", "None")];
            column.push(Self::choices(kit, "Artwork", &design.artwork, "artwork", &art));
            if custom {
                column.extend(self.artwork(kit, app, here));
            }
            if design.artwork != "none" {
                let sizes = [("small", "Small"), ("medium", "Medium"), ("large", "Large")];
                column.push(Self::choices(kit, "Desktop", &design.desktop_size, "desktop", &sizes));
                column.push(Self::choices(kit, "Phone", &design.mobile_size, "phone", &sizes));
            }
            if custom {
                column.push(self.settings(kit, app));
            }
            column.push(Node::column(
                0,
                Bias::START,
                vec![
                    kit.label("Home elements", false),
                    quiet("Static HTML inside .home-extras. For example, <p class=\"caption\">Tournament notes</p>."),
                    self.typed_in(kit, app, 2, &design.elements, "Add HTML"),
                ],
            ));
            column.push(Node::column(
                0,
                Bias::START,
                vec![
                    kit.label("Custom CSS", false),
                    quiet(
                        "Style .intro, #cover-title, .illustration, .tagline or #cover-contents on the home page. Try \
                     .home-extras .caption { font-weight: 500 }",
                    ),
                    self.typed_in(kit, app, 3, &design.css, "Add CSS"),
                ],
            ));
        }
        let problem = self.problem();
        let copy = ActionStyle { disabled: problem.is_some(), ..ActionStyle::default() };
        let mut reuse = vec![
            kit.label("Reuse this design", false),
            along(vec![
                first(kit, act(kit, "Copy design", "home:copy", copy, problem.as_deref())),
                act(kit, "Import design", "home:importing", on(self.importing), None),
            ]),
        ];
        if self.importing {
            reuse.push(quiet("Paste a copied design. Apply it to this draft, then preview or save."));
            reuse.push(self.typed_in(kit, app, 4, &self.imported, "Paste design JSON"));
            let apply = ActionStyle { disabled: kotlin::is_blank(&self.imported), ..ActionStyle::default() };
            reuse.push(first(kit, act(kit, "Apply to draft", "home:apply", apply, None)));
        }
        column.push(Node::column(0, Bias::START, reuse));
        column.extend(problem.iter().chain(&self.feedback).map(|said| kit.words(said, false, false)));
        Some(spaced(kit, column))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        if self.confirm {
            return letting_go(kit);
        }
        let busy = Self::busy(app).is_some();
        let mut row = vec![act(kit, "Cancel", CANCEL, ActionStyle { disabled: busy, ..ActionStyle::default() }, None)];
        if self.design.enabled {
            let problem = self.preview_problem(app);
            let preview = ActionStyle { disabled: busy || problem.is_some(), ..ActionStyle::default() };
            row.push(act(kit, "Preview", "home:preview", preview, problem.as_deref()));
        }
        let problem = self.problem();
        let save = ActionStyle { primary: true, disabled: busy || problem.is_some(), ..ActionStyle::default() };
        row.push(act(kit, "Save", SAVE, save, problem.as_deref()));
        row
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if CODE.contains(&name) {
            let said = self.code(name).clone();
            self.writing = Some(Writing::new(name, &said, true));
            return After::Stays;
        }
        if let Some((key, value)) = name.strip_prefix(HOME).and_then(|rest| rest.split_once(':')) {
            let value = value.to_string();
            match key {
                "artwork" => (self.design.artwork, self.pack) = (value, None),
                "desktop" => self.design.desktop_size = value,
                _ => self.design.mobile_size = value,
            }
            self.feedback = None;
            return After::Stays;
        }
        match name {
            CANCEL if self.asks() => {}
            CANCEL | "editor:discard" => return After::Closes,
            "editor:keep" => self.confirm = false,
            "home:standard" | "home:custom" => {
                self.design.enabled = name == "home:custom";
                self.feedback = None;
            }
            "home:import" => brought::ask(app, For::Dialog, Ask::ChooseArt),
            "home:detach" => (self.design.asset_id, self.pack) = (String::new(), None),
            "home:defaults" => (self.picks, self.writing) = (String::new(), None),
            "home:copy-pack" => {
                let pack = app.folder.as_ref().map(|root| guide_art::export(root, &self.design.asset_id));
                match pack {
                    Some(Ok(bytes)) => {
                        app.asked.push(Ask::KeepDocument { name: "guide-art.zip".into(), bytes, missing: 0 });
                    }
                    Some(Err(why)) => self.pack = Some(why),
                    None => {}
                }
            }
            "home:copy" => {
                let written = self.draft().ok().and_then(|home| guide_home::write(&home).ok());
                if let Some(text) = written {
                    app.asked.push(Ask::Copy { text, said: String::new() });
                    let pack = self.art(app).0 && !kotlin::is_blank(&self.design.asset_id);
                    let also = " Use Copy pack if the other device does not sync this guide.";
                    self.feedback = Some(format!("Design copied.{}", if pack { also } else { "" }));
                }
            }
            "home:importing" => self.importing = !self.importing,
            "home:apply" => self.apply(),
            "home:preview" => self.preview(app, false),
            "home:tuner" => self.preview(app, true),
            SAVE => {
                let saved = self.draft().and_then(|home| {
                    free(app, &self.deck, DESK_UPDATES)?;
                    editing::save_home(app, &self.deck, &self.original, &home)
                });
                match saved {
                    Ok(()) => {
                        shelf::changed(app);
                        app.with(|books: &mut Books, _| books.asked = Some(super::page::DESIGNED.into()));
                        return After::Closes;
                    }
                    Err(why) => self.feedback = Some(why),
                }
            }
            _ => {}
        }
        After::Stays
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.takes(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    fn back(&mut self, app: &mut App) -> bool {
        // It stands until what it asked for is opened.
        Self::busy(app).is_some() || self.asks()
    }

    fn settle(&mut self, app: &mut App, _: &crate::shell::Drawn<'_>) -> bool {
        let version = app.held::<Books>().map_or(0, |b| b.version);
        if std::mem::replace(&mut self.version, version) != version {
            self.known = RefCell::new(None);
        }
        let refused = app.held::<Exports>().is_some_and(|exports| exports.refused.is_some());
        if refused {
            self.feedback = app.with(|exports: &mut Exports, _| exports.refused.take());
        }
        let Some((name, bytes)) = app.with(|books: &mut Books, _| books.picked.take()) else { return refused };
        self.import(app, &name, &bytes);
        true
    }
}
