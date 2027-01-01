//! "New deck profile" (`NewPresentationDialog`): a profile of a saved deck or of the one on the builder, its structure, its look
//! and its camera chosen before it is made; or a blank presentation.

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::ai::report::book::guide_book::GuideBook;
use neue_core::kotlin;
use neue_core::present::edit::present_edits::{self, Beginning};
use neue_core::present::present_model::{Presentation, style_line, style_name};
use neue_core::present::profile_plan;
use neue_core::present::slide_layouts;
use neue_core::present::stage::webcam_layout::{WebcamZone, preset_name};
use neue_core::present::themes;
use neue_core::stored::generated::{NeueTheme, PresentPrefs};
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;

use super::ask::Busy;
use crate::desk::Input;
use crate::library::now;
use crate::parts::{self, Writing, Wrote};
use crate::present::holder::{Asks, Presentations};
use crate::present::paint::looks;
use crate::present::service::{self, Profile, Source};
use crate::present::stand;
use crate::shell::{After, App, Dialog, Drawn, Field, Menu, Row};

const DECK: &str = "presentnew:deck";
const NAME: &str = "presentnew:name";
const CREATOR: &str = "presentnew:creator";
const STRUCTURE: &str = "presentnew:structure";
const INDIVIDUAL: &str = "presentnew:individual";
const TOUR: &str = "presentnew:tour";
const CHAPTERS: &str = "presentnew:chapters";
const EVERY: &str = "presentnew:chapters:all";
const NONE: &str = "presentnew:chapters:none";
const CHOSEN: &str = "presentnew:chapters:done";
const CHAPTER: &str = "presentnew:chapter:";
const STYLE: &str = "presentnew:style:";
const THEME: &str = "presentnew:theme:";
const THEMES: &str = "presentnew:themes";
const CAMERA: &str = "presentnew:camera";
const PRESET: &str = "presentnew:preset";
const BLANK: &str = "presentnew:blank";
const WITH_AI: &str = "presentnew:ai";
const MAKE: &str = "presentnew:make";

/// From how wide, in dp, the deck and the name stand side by side.
const WIDE: f32 = 600.0;

/// What is chosen, which its menus change too.
struct Form {
    /// The decks there are to profile, the builder's own first while it is not saved.
    decks: Vec<(String, Source)>,
    deck: Option<usize>,
    /// The guide of the deck chosen, and the chapters of it toured.
    book: Option<GuideBook>,
    selected: Vec<String>,
    tour: bool,
    choosing: bool,
    choices: PresentPrefs,
    /// Whether every theme is shown.
    themes: bool,
}

impl Form {
    /// Another deck, and its guide.
    fn take(&mut self, app: &App, deck: Option<usize>, tour: bool) {
        self.deck = deck;
        self.book = self.source().and_then(|source| service::book(app, source.id.as_deref()));
        self.selected = self.chapters().map(|(id, _)| id.to_string()).collect();
        (self.tour, self.choosing) = (tour, false);
    }

    fn source(&self) -> Option<&Source> {
        self.deck.and_then(|at| self.decks.get(at)).map(|(_, source)| source)
    }

    fn chapters(&self) -> impl Iterator<Item = (&str, &str)> {
        self.book.iter().flat_map(|book| &book.chapters).map(|c| (c.id.as_str(), c.title.as_str()))
    }
}

/// What a row of a menu changes.
type Change = Rc<dyn Fn(&mut App, &mut Form)>;

/// The dialog.
pub(super) struct New {
    form: Rc<RefCell<Form>>,
    /// The deck a guide asked for.
    requested: Option<String>,
    name: String,
    writing: Option<Writing>,
}

/// Opens it, about the deck `requested` when a guide asked.
pub(super) fn open(app: &mut App, requested: Option<&str>) {
    if app.dialog_is::<New>() {
        return;
    }
    let state = &app.builder;
    let cards = !state.deck.main.is_empty() || !state.deck.extra.is_empty();
    let unsaved = cards && (state.deck_id.is_none() || state.dirty);
    let builder = Source::builder(app);
    let first = unsaved.then(|| (format!("{} \u{b7} open in the builder, unsaved", builder.name), builder));
    let mut saved = app.library.as_deref().and_then(|db| neue_store::decks::all(db).ok()).unwrap_or_default();
    saved.sort_by_key(|deck| kotlin::lowercase(&deck.entry.name));
    let saved = saved.iter().map(|deck| (deck.entry.name.clone(), Source::stored(&app.builder.cards, deck)));
    let decks: Vec<(String, Source)> = first.into_iter().chain(saved).collect();
    let of = |id: Option<&str>| {
        decks.iter().enumerate().skip(usize::from(unsaved)).find(|(_, (_, s))| s.id.as_deref() == id).map(|(at, _)| at)
    };
    let deck = match requested {
        Some(id) => of(Some(id)),
        None if unsaved || decks.is_empty() => (!decks.is_empty()).then_some(0),
        None => app.builder.deck_id.as_deref().and_then(|id| of(Some(id))).or(Some(0)),
    };
    let mut choices = app.settings().present.clone();
    choices.guide_profile |= requested.is_some();
    if !choices.theme_chosen {
        choices.theme = follows(app).to_string();
    }
    let mut form = Form {
        decks,
        deck: None,
        book: None,
        selected: Vec::new(),
        tour: false,
        choosing: false,
        choices,
        themes: false,
    };
    form.take(app, deck, requested.is_some() && deck.is_some());
    app.open_dialog(New {
        form: Rc::new(RefCell::new(form)),
        requested: requested.map(str::to_string),
        name: String::new(),
        writing: None,
    });
}

/// The look that goes with the app's own (`startTheme`).
fn follows(app: &App) -> &'static str {
    if app.settings().theme == NeueTheme::Ink { themes::NEUE_INK } else { themes::NEUE }
}

const fn style(primary: bool, disabled: bool) -> ActionStyle {
    ActionStyle { primary, toggled: None, opens: false, goes: false, disabled }
}

fn labelled(kit: &Kit, label: &str, inside: Vec<Node>) -> Node {
    let mut parts = vec![kit.label(label, false)];
    parts.extend(inside);
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
}

/// Words, and what is chosen about them at the end of their line.
fn line(kit: &Kit, words: &str, ends: Vec<Node>) -> Node {
    let mut row = vec![kit.words(words, false, false).weighted(1.0, true)];
    row.extend(ends);
    Node::row(0, Bias::CENTER, row).with(Modifier::FillMaxWidth)
}

fn switch(kit: &Kit, on: bool, name: &str, label: &str) -> Node {
    kit.toggle(on, label, false).pressing(Press::labelled(name, label))
}

fn value(kit: &Kit, words: &str, name: &str, label: &str) -> Node {
    let press = Press::new(name).caption("Choose");
    kit.choice_menu(words).outside(vec![Modifier::Describes(label.to_string()), Modifier::Press(press)])
}

impl New {
    fn field(&self, kit: &Kit, name: &str, label: &str, (value, placeholder): (&str, &str)) -> Node {
        let (said, caret) = parts::written(self.writing.as_ref(), name, value);
        let field = kit.field_typed(said, Some(label), placeholder, caret, None);
        field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(name))]).named(name)
    }

    fn deck_and_name(&self, kit: &Kit, form: &Form, room: i32) -> Node {
        let source = form.source();
        let mut deck = Vec::new();
        if form.decks.is_empty() {
            deck.push(kit.words("Save a deck or start a blank presentation.", false, true));
        } else {
            let name = form.deck.and_then(|at| form.decks.get(at)).map_or("Choose a saved deck", |(name, _)| name);
            deck.push(value(kit, name, DECK, "Deck"));
        }
        let away = |id: &String| form.decks.iter().all(|(_, source)| source.id.as_ref() != Some(id));
        if !form.decks.is_empty() && self.requested.as_ref().is_some_and(away) {
            let words = "The guide\u{2019}s deck is missing on this device. Sync it or choose another list.";
            deck.push(kit.words(words, false, true));
        }
        let deck = labelled(kit, "Deck", deck);
        let titled = source.map_or("Deck profile".to_string(), |source| format!("{} deck profile", source.name));
        let name = self.field(kit, NAME, "Presentation title", (&self.name, &titled));
        if room as f32 >= WIDE * kit.density {
            let both = vec![deck.weighted(1.0, true), name.weighted(1.35, true)];
            Node::row(kit.px(24.0), Bias::START, both).with(Modifier::FillMaxWidth)
        } else {
            Node::column(kit.px(16.0), Bias::START, vec![deck, name]).with(Modifier::FillMaxWidth)
        }
    }

    fn structure(kit: &Kit, form: &Form, room: i32) -> Node {
        let guide = form.choices.guide_profile;
        let mut parts = vec![value(kit, if guide { "Guide profile" } else { "Animated deck" }, STRUCTURE, "Structure")];
        if !guide {
            let gutter = kit.px(tokens().grid.gutter as f32);
            let shares = parts::shares(room - 2 * gutter, 3);
            let each = Presentation::STYLES.iter().zip(shares).map(|(told, wide)| {
                let chosen = form.choices.style == *told;
                let picture = Node::space().outside(vec![
                    Modifier::Width(wide),
                    Modifier::Height(stand::high(wide)),
                    Modifier::Draw(looks::style(kit, told)),
                ]);
                let press = Press::labelled(format!("{STYLE}{told}"), style_name(told));
                let said = vec![
                    picture,
                    kit.words(style_name(told), chosen, !chosen),
                    kit.nu_text(
                        style_line(told),
                        neue_kit::kit::Role::Text,
                        kit.colors.quiet,
                        Some(3),
                        skia_safe::textlayout::TextAlign::Left,
                    ),
                ];
                Node::column(kit.px(tokens().grid.unit as f32), Bias::START, said)
                    .outside(vec![Modifier::Width(wide), Modifier::Press(press)])
                    .is(Is::a(What::Choice).called(style_name(told)).on(chosen))
            });
            parts.push(Node::row(gutter, Bias::START, each.collect()));
            return labelled(kit, "Structure", parts);
        }
        let piles = form.source().map(|s| [s.deck.main.as_slice(), &s.deck.extra, &s.deck.side]).unwrap_or_default();
        let different =
            |pile: &[neue_core::model::card::CardId]| pile.iter().collect::<std::collections::HashSet<_>>().len();
        let each: usize = piles.iter().map(|pile| different(pile)).sum();
        if each > 0 {
            let [main, extra, side] = piles.map(<[_]>::len);
            let words = format!("{main} Main   {extra} Extra   {side} Side    \u{b7}    Saved groups and guide notes");
            parts.push(kit.words(&words, false, true));
        }
        let many = if each > 0 { format!("   ({each})") } else { String::new() };
        let individual = switch(kit, form.choices.card_details, INDIVIDUAL, "Individual card slides");
        parts.push(line(kit, &format!("One slide per card in each pile{many}"), vec![individual]));
        let chapters = form.chapters().count();
        if chapters == 0 {
            parts.push(kit.words("No guide found. The profile will use just the deck.", false, true));
            return labelled(kit, "Structure", parts);
        }
        let mut ends = Vec::new();
        if form.tour {
            let words = format!("{} of {chapters} chapters", form.selected.len());
            ends.push(kit.action(&words, ActionStyle::default()).pressing(Press::new(CHAPTERS)));
        }
        ends.push(switch(kit, form.tour, TOUR, "Add a guide tour"));
        parts.push(line(kit, "Add a guide tour", ends));
        if form.tour && form.choosing {
            let does = [("All", EVERY), ("None", NONE), ("Done", CHOSEN)];
            let does = does.map(|(words, name)| kit.action(words, ActionStyle::default()).pressing(Press::new(name)));
            parts.push(Node::row(0, Bias::START, does.into()));
            parts.extend(form.chapters().enumerate().map(|(i, (id, title))| {
                let on = form.selected.iter().any(|it| it == id);
                line(kit, &format!("{}    {title}", i + 1), vec![switch(kit, on, &format!("{CHAPTER}{id}"), title)])
            }));
        }
        labelled(kit, "Structure", parts)
    }

    fn look(kit: &Kit, app: &App, form: &Form) -> Node {
        let chosen = form.choices.theme.as_str();
        let own = follows(app);
        let main = [themes::NEUE, themes::NEUE_INK, chosen];
        let shown = themes::all().iter().filter(|theme| form.themes || main.contains(&theme.id.as_str()));
        let one = |theme: &themes::Theme| {
            let says = (theme.id == own).then_some("Default");
            swatch(kit, theme, theme.id == chosen, says, (96.0, format!("{THEME}{}", theme.id)))
        };
        let mut all: Vec<Node> = shown.map(one).collect();
        let words = if form.themes { "Fewer themes" } else { "All themes" };
        all.push(kit.action(words, ActionStyle::default()).pressing(Press::new(THEMES)));
        // Each stands at its line's top.
        let free = Constraints::up_to(INFINITY, INFINITY);
        let tall = all.iter().map(|node| measure(node, free).bounds.height).max().unwrap_or(0);
        let topped = |node: Node| Node::column(0, Bias::START, vec![node]).with(Modifier::Height(tall));
        let gap = kit.px(10.0);
        let mut parts = vec![Node::flow(gap, Along::Start, gap, all.into_iter().map(topped).collect())];
        if [themes::NEUE, themes::NEUE_INK].contains(&chosen) {
            parts.push(kit.words("Instrument Sans, as in the player’s guide.", false, true));
        }
        labelled(kit, "Look", parts)
    }

    fn camera(kit: &Kit, form: &Form) -> Node {
        let mut row = vec![switch(kit, form.choices.webcam, CAMERA, "Webcam")];
        if form.choices.webcam {
            row.push(value(kit, preset_name(&form.choices.webcam_preset), PRESET, "Where the camera stands"));
        }
        let gap = kit.px((tokens().grid.unit * 3) as f32);
        let row = Node::row(gap, Bias::CENTER, row).outside(vec![kit.flush_start()]);
        let words = "Reserve space for a video overlay. This leaves the camera and microphone off.";
        labelled(kit, "Webcam", vec![row, kit.words(words, false, true)])
    }

    fn menu(&self, name: &str, at: (f32, f32)) -> Menu {
        let form = self.form.borrow();
        let row = |key: String, words: &str, chosen: bool, does: Change| {
            let form = Rc::clone(&self.form);
            Row::new(key, words, move |app: &mut App| does(app, &mut form.borrow_mut())).chosen(chosen)
        };
        let rows = match name {
            DECK => {
                let each = form.decks.iter().enumerate().map(|(i, (name, _))| {
                    let does = Rc::new(move |app: &mut App, form: &mut Form| form.take(app, Some(i), false));
                    row(i.to_string(), name, form.deck == Some(i), does)
                });
                each.collect()
            }
            STRUCTURE => [(true, "Guide profile"), (false, "Animated deck")]
                .map(|(guide, words)| {
                    let does = Rc::new(move |_: &mut App, form: &mut Form| form.choices.guide_profile = guide);
                    row(guide.to_string(), words, form.choices.guide_profile == guide, does)
                })
                .into(),
            _ => {
                let presets = WebcamZone::PRESETS.into_iter().filter(|preset| *preset != WebcamZone::CUSTOM);
                let each = presets.map(|preset| {
                    let does = move |_: &mut App, form: &mut Form| form.choices.webcam_preset = preset.to_string();
                    let chosen = form.choices.webcam_preset == preset;
                    row(preset.to_string(), preset_name(preset), chosen, Rc::new(does))
                });
                each.collect()
            }
        };
        Menu::new(name, at, rows)
    }

    /// Makes it: a job for a guide profile, which the page opens when it is done, else at once. `built`: then Ai is asked to
    /// fill it in.
    fn make(&self, app: &mut App, blank: bool, built: bool) -> After {
        let form = self.form.borrow();
        let snapshot = if blank { None } else { form.source().map(|source| source.snapshot(app)) };
        let choices = form.choices.clone();
        let name = match (&snapshot, kotlin::is_blank(&self.name)) {
            (_, false) => self.name.clone(),
            (Some(deck), true) => format!("{} deck profile", deck.name),
            (None, true) => "Untitled presentation".to_string(),
        };
        let guide = snapshot.is_some() && choices.guide_profile;
        let opened = app.with(|present: &mut Presentations, app| {
            let webcam = WebcamZone {
                enabled: choices.webcam,
                preset: choices.webcam_preset.clone(),
                // Until the camera is live the zone shows the slide through it, never a blank panel.
                fill: WebcamZone::FILL_NONE.to_string(),
                ..WebcamZone::new()
            };
            let p = match snapshot {
                Some(deck) if guide => {
                    let toured = form.chapters().filter(|(id, _)| form.selected.iter().any(|it| it == id));
                    let chapters = toured.map(|(id, _)| id.to_string()).filter(|_| form.tour).collect();
                    let camera = if choices.webcam { choices.webcam_preset.clone() } else { profile_plan::OFF.into() };
                    let asked = Profile {
                        name,
                        creator: choices.creator.clone(),
                        theme: choices.theme.clone(),
                        camera,
                        individual: choices.card_details,
                        chapters,
                    };
                    present.then_built = built;
                    service::profile(app, present, deck, form.book.clone(), asked);
                    return None;
                }
                Some(deck) => {
                    let from = Beginning {
                        id: present.new_id(),
                        name,
                        deck: Some(deck),
                        style: choices.style.clone(),
                        theme: choices.theme.clone(),
                        webcam,
                        creator: choices.creator.clone(),
                        now: now(),
                    };
                    present_edits::new_profile(from, present.random())
                }
                None => {
                    let at = now();
                    Presentation {
                        id: present.new_id(),
                        name,
                        created_at: at,
                        updated_at: at,
                        style: choices.style.clone(),
                        theme: choices.theme.clone(),
                        webcam,
                        creator: choices.creator.clone(),
                        slides: vec![slide_layouts::slide(slide_layouts::TITLE, present.random())],
                        ..Presentation::new("", "")
                    }
                }
            };
            let id = p.id.clone();
            present.create(p);
            present.asks = built.then_some(Asks::Build);
            Some(id)
        });
        app.update_settings(|s| {
            let open = opened.clone().or(s.present.open.take());
            s.present = PresentPrefs { open, ..choices };
        });
        if guide {
            app.open_dialog(Busy);
            return After::Stays;
        }
        After::Closes
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(input));
        let Some(writing) = self.writing.as_ref().filter(|_| wrote != Wrote::Nothing) else { return false };
        if wrote == Wrote::Changed {
            let said = writing.field.text().to_string();
            if writing.name == NAME {
                self.name = said;
            } else {
                self.form.borrow_mut().choices.creator = said;
            }
        } else if wrote == Wrote::Done {
            self.writing = None;
        }
        true
    }
}

/// `ThemeSwatch`: a theme's look, its name, and what it is.
pub(super) fn swatch(
    kit: &Kit,
    theme: &themes::Theme,
    chosen: bool,
    says: Option<&str>,
    (wide, name): (f32, String),
) -> Node {
    let wide = kit.px(wide);
    let picture = Node::space().outside(vec![
        Modifier::Width(wide),
        Modifier::Height(kit.px(54.0)),
        Modifier::Draw(looks::theme(kit, theme, chosen)),
    ]);
    let left = skia_safe::textlayout::TextAlign::Left;
    let mut said = vec![picture, kit.words_line(&theme.name, false, left)];
    said.extend(says.map(|says| kit.words_line(says, true, left)));
    Node::column(kit.px(4.0), Bias::START, said)
        .outside(vec![Modifier::Width(wide), Modifier::Press(Press::labelled(name, theme.name.clone()))])
        .is(Is::a(What::Choice).called(theme.name.clone()).on(chosen))
}

impl Dialog for New {
    fn title(&self, _: &App) -> String {
        "New deck profile".into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some("The deck stays as saved. Every slide is editable.".into())
    }

    fn width(&self) -> f32 {
        720.0
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let form = self.form.borrow();
        let creator = self.field(kit, CREATOR, "Your name", (&form.choices.creator, "Channel or handle"));
        let later = kit.words("The Theme tab lets you change this later.", false, true);
        let parts = vec![
            self.deck_and_name(kit, &form, room),
            Self::structure(kit, &form, room),
            Self::look(kit, app, &form),
            Self::camera(kit, &form),
            Node::column(0, Bias::START, vec![creator, later]).with(Modifier::FillMaxWidth),
        ];
        let gap = kit.px(tokens().grid.line as f32);
        Some(Node::column(gap, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let none = self.form.borrow().deck.is_none();
        let off = Some("Build a deck first");
        let mut does = vec![kit.action("Blank presentation", ActionStyle::default()).pressing(Press::new(BLANK))];
        if app.settings().ai.enabled {
            let words = format!("Build with {}", app.assistant());
            does.push(kit.action(&words, style(false, none)).pressing(Press::new(WITH_AI).unless(none, off)));
        }
        does.push(kit.action("Make the profile", style(true, none)).pressing(Press::new(MAKE).unless(none, off)));
        does
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        if [DECK, STRUCTURE, PRESET].contains(&name) {
            self.writing = None;
            app.menu = Some(self.menu(name, drawn.under_choice(name)));
            return After::Stays;
        }
        self.chose(app, name)
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        match name {
            BLANK => return self.make(app, true, false),
            MAKE => return self.make(app, false, false),
            WITH_AI => return self.make(app, false, true),
            _ => {}
        }
        let mut form = self.form.borrow_mut();
        let form = &mut *form;
        let of = |prefix: &str| name.strip_prefix(prefix).map(str::to_string);
        match name {
            NAME => self.writing = Some(Writing::new(NAME, &self.name, false)),
            CREATOR => self.writing = Some(Writing::new(CREATOR, &form.choices.creator, false)),
            INDIVIDUAL => form.choices.card_details = !form.choices.card_details,
            TOUR => form.tour = !form.tour,
            CHAPTERS => form.choosing = !form.choosing,
            CHOSEN => form.choosing = false,
            EVERY => form.selected = form.chapters().map(|(id, _)| id.to_string()).collect(),
            NONE => form.selected.clear(),
            THEMES => form.themes = !form.themes,
            CAMERA => form.choices.webcam = !form.choices.webcam,
            _ => {}
        }
        if let Some(id) = of(CHAPTER) {
            match form.selected.iter().position(|it| *it == id) {
                Some(at) => drop(form.selected.remove(at)),
                None => form.selected.push(id),
            }
        } else if let Some(told) = of(STYLE) {
            form.choices.style = told;
        } else if let Some(theme) = of(THEME) {
            // Picking the default back is no choice: the next profile follows the app again.
            form.choices.theme_chosen = theme != follows(app);
            form.choices.theme = theme;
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
}
