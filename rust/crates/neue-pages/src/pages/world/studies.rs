//! Instruments (`apps/InstrumentsApp.kt`, `docs/world/DESKTOP.md` §3): the app's own studies as forms. Their list on the left,
//! each with its question; on the right the one chosen, a field for each argument it declares, Run, its answer and its last
//! runs. A study runs away from the frame's thread, its lines go to the Terminal too and its boards open as pages.

use neue_core::kotlin;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::browser_tabs::Opening;
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::instrument_form::{self, ALL, FieldKind, FormField, InstrumentForm};
use neue_core::world::world::{EventKind, WorldEvent, YOU};
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::World;
use super::study_own::{self, One, Own, Owned};
use super::view::View;
use crate::parts::{self, Writing};
use crate::shell::{App, Drawn, Field, Menu, Row};
use crate::world::Worlds;

/// What everything to press in Instruments starts with.
pub(super) const STUDY: &str = "world:study:";
const RUN: &str = "world:study:run";
const ANSWERS: &str = "world:study:answers";
/// What it printed, under its form.
pub(super) const ANSWER: &str = "world:study:answer";
/// The instruments, where the window is narrow.
const WHICH: &str = "world:study:which";
/// An instrument, by its name.
const PICK: &str = "world:study:pick:";
/// An argument's line, by its name.
pub(super) const FIELD: &str = "world:study:field:";
/// One of an argument's choices: its name, a colon and its place.
const CHOICE: &str = "world:study:choice:";
const CHOICES: &str = "world:study:choices:";
/// A group of the open deck's put in a condition: the argument, a colon and its place, one past the last for *Ungrouped*.
const GROUP: &str = "world:study:group:";
/// One of what a field is when nothing is written in it: the argument, a colon and its place.
const OWN: &str = "world:study:own:";
/// An argument's line opened, to write what is taken by itself, and closed again.
const WRITE: &str = "world:study:write:";
/// A run listed, by when it was: its pages, and the run itself.
const PAGES: &str = "world:study:pages:";
const RAN: &str = "world:study:ran:";

pub(super) const LIST: &str = "scroll:world:study:list";
pub(super) const FORM: &str = "scroll:world:study:form";

/// Why a group cannot be left out.
const NAMED: &str = "This study names it. Take it out there first.";

/// How many lines of its answer stand under a form.
const LINES: usize = 40;

/// What the form in view holds (`InstrumentFormView`'s own).
pub(super) struct Study {
    chosen: &'static InstrumentForm,
    /// What is typed or chosen for each argument.
    values: Vec<(String, String)>,
    /// Why it did not run.
    problem: Option<String>,
    /// What it printed.
    answer: Option<String>,
    /// Its run was asked for here, and what came of it is waited for.
    waits: bool,
    /// What its fields are where nothing is written in them, and what of that was pressed: the argument, the name, and whether it is left out.
    own: Owned,
    pressed: Vec<(String, String, bool)>,
    /// The arguments whose lines are open to be written in.
    open: Vec<String>,
    /// Its answer has just come, and is to be seen where the form is longer than its window.
    shows: bool,
}

impl Default for Study {
    fn default() -> Self {
        Study::of(&ALL[0])
    }
}

impl Study {
    /// The form as it opens, each argument at its default.
    fn of(chosen: &'static InstrumentForm) -> Self {
        let values = chosen.fields.iter().map(|f| (f.name.to_string(), f.default.to_string())).collect();
        let (own, pressed, open) = (Owned::default(), Vec::new(), Vec::new());
        Study { chosen, values, problem: None, answer: None, waits: false, own, pressed, open, shows: false }
    }

    fn value(&self, name: &str) -> &str {
        self.values.iter().find(|(k, _)| k == name).map_or("", |(_, v)| v)
    }

    fn put(&mut self, name: &str, value: String) {
        if let Some((_, v)) = self.values.iter_mut().find(|(k, _)| k == name) {
            *v = value;
        }
    }

    /// Whether `one` of the argument `name`'s own is left out: what was pressed last, or that it has no card to draw. What another argument
    /// names is never left out, or the study would not know the word.
    fn is_out(&self, name: &str, own: Own, one: &One) -> bool {
        let pressed = self.pressed.iter().find(|(field, of, _)| field == name && *of == one.name).map(|(.., out)| *out);
        pressed.unwrap_or_else(|| self.own.begins_out(own, one)) && !(own == Own::Groups && self.names(&one.name))
    }

    /// The names of what is left out of the argument `name`'s own.
    fn out_of(&self, name: &str) -> Vec<String> {
        let Some(own) = Own::of(name) else { return Vec::new() };
        self.own.all(own).iter().filter(|one| self.is_out(name, own, one)).map(|one| one.name.clone()).collect()
    }

    /// Whether another argument names the group `group`: a condition, a card or group to look for, or a combo that needs it.
    fn names(&self, group: &str) -> bool {
        self.chosen.fields.iter().any(|f| {
            let value = self.value(f.name);
            match f.kind {
                FieldKind::Conditions => {
                    kotlin::lines(value).into_iter().any(|one| study_own::in_condition(one, group))
                }
                FieldKind::Condition => study_own::in_condition(value, group),
                FieldKind::Card | FieldKind::Group => kotlin::equals_ignore_case(kotlin::trim(value), group),
                FieldKind::Json if f.name == "combos" => match self.by_itself(f.name) {
                    Some(own) => study_own::needed(&self.own.written(own, &self.out_of(f.name)), group),
                    None => study_own::needed(value, group),
                },
                _ => false,
            }
        })
    }

    /// The groups that a condition of this study may name: those it will be sent with, whether by itself or as they are written.
    fn groups(&self) -> Vec<String> {
        // Optimize asks over the roles it is given, and knows no other word.
        let of = if self.field("roles").is_some() { "roles" } else { "groups" };
        let written = self.by_itself(of).is_none().then(|| study_own::names_in(self.value(of))).flatten();
        written.unwrap_or_else(|| {
            let out = if self.field("groups").is_some() { self.out_of("groups") } else { Vec::new() };
            let all = self.own.all(Own::Groups).iter().map(|group| &group.name);
            all.filter(|name| !out.contains(name)).cloned().collect()
        })
    }

    /// What the argument `name` is taken from by itself: nothing is written in it, and its line is not open.
    fn by_itself(&self, name: &str) -> Option<Own> {
        Own::of(name).filter(|_| kotlin::is_blank(self.value(name)) && !self.open.iter().any(|open| open == name))
    }

    /// The fields as they are sent: one of which something is left out has the rest of it.
    fn sent(&self) -> Vec<(String, String)> {
        let one = |(name, value): &(String, String)| {
            let out = self.out_of(name);
            let own = self.by_itself(name).filter(|own| self.own.all(*own).iter().any(|one| out.contains(&one.name)));
            (name.clone(), own.map_or_else(|| value.clone(), |own| self.own.written(own, &out)))
        };
        self.values.iter().map(one).collect()
    }

    /// One of the argument `name`'s own was pressed: it is left out, or put back. One that another argument names stays.
    fn press_own(&mut self, name: &str, named: &str) {
        let Some(own) = Own::of(name) else { return };
        let stays = own == Own::Groups && self.names(named);
        let Some(one) = self.own.all(own).iter().find(|one| one.name == named && !stays) else { return };
        let (of, out) = (one.name.clone(), !self.is_out(name, own, one));
        self.pressed.retain(|(field, had, _)| field != name || *had != of);
        self.pressed.push((name.to_string(), of, out));
    }

    fn field(&self, name: &str) -> Option<&'static FormField> {
        self.chosen.fields.iter().find(|f| f.name == name)
    }
}

/// `title(name)`.
fn title(name: &str) -> String {
    capital(&name.replace('_', " "))
}

/// With its first letter a capital (`replaceFirstChar(Char::titlecase)`).
pub(super) fn capital(words: &str) -> String {
    let at = words.chars().next().map_or(0, char::len_utf8);
    format!("{}{}", kotlin::uppercase(&words[..at]), &words[at..])
}

/// Whether a field is several lines.
fn is_lines(kind: FieldKind) -> bool {
    matches!(kind, FieldKind::Conditions | FieldKind::Cards | FieldKind::Json)
}

/// What is in a list written with commas.
fn listed(value: &str) -> Vec<&str> {
    value.split(',').map(kotlin::trim).filter(|x| !x.is_empty()).collect()
}

/// The last five runs of an instrument in the world open, the newest first.
fn runs<'w>(w: &'w Worlds, name: &str) -> Vec<&'w WorldEvent> {
    let of = |e: &&WorldEvent| {
        let run = e.run.as_ref().filter(|r| r.lang == "instrument" && r.path.as_deref() == Some(name));
        e.kind == EventKind::Run && run.is_some()
    };
    w.activity.iter().rev().filter(of).take(5).collect()
}

/// Why nothing can be run now.
fn blocked(w: &Worlds) -> Option<&'static str> {
    if w.open.is_none() { Some("Open a world first") } else { w.running().map(|_| "Something is running") }
}

/// The decks a study may be about: the open one, which is said by nothing, and the library's by their names.
fn decks(app: &App, stored: &[(String, String)]) -> Vec<(String, String)> {
    let open = app.builder.deck_id.as_ref().map(|_| format!("The open deck \u{b7} {}", app.builder.name));
    let open = (String::new(), open.unwrap_or_else(|| "The open deck".to_string()));
    std::iter::once(open).chain(stored.iter().cloned()).collect()
}

impl View<'_> {
    /// `InstrumentsApp`.
    pub(super) fn instruments(&self, (width, height): (i32, i32)) -> Node {
        let study = &self.page.study;
        let wide = width as f32 / self.kit.density >= 600.0 && !self.phone();
        if wide {
            let (list, gap) = (self.px(240.0), self.px(tokens().grid.gutter as f32));
            let form = self.form((width - list - gap, height));
            let gap = Node::space().with(Modifier::Width(gap));
            return Node::row(0, Bias::START, vec![self.study_list((list, height)), gap, form]);
        }
        let pad = self.px(12.0);
        let press = Press::new(WHICH).caption("Choose the instrument");
        let which = self.kit.choice_menu(&title(study.chosen.instrument)).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Describes("instrument".into()),
            Modifier::Press(press),
        ]);
        let which = Node::stack((Bias::START, Bias::START), vec![which])
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(pad, pad, pad, pad)]);
        let tall = self.kit.line() + 2 * pad;
        Node::column(0, Bias::START, vec![which, self.form((width, height - tall))])
    }

    fn study_list(&self, (width, height): (i32, i32)) -> Node {
        let row = |f: &InstrumentForm| {
            let on = f.instrument == self.page.study.chosen.instrument;
            let role = if on { Role::TextMedium } else { Role::Text };
            let ink = &self.kit.colors;
            let name = self.kit.nu_text(&title(f.instrument), role, ink.ink, Some(1), TextAlign::Left);
            let asks = self.kit.nu_text(f.question, Role::Text, ink.quiet, Some(2), TextAlign::Left);
            let press = Press::new(format!("{PICK}{}", f.instrument));
            let (across, down) = (self.px(14.0), self.px(8.0));
            Node::column(0, Bias::START, vec![name, asks]).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Press(if on { press } else { press.caption("Choose") }),
                Modifier::Padding(across, down, across, down),
            ])
        };
        let down = self.px(8.0);
        Node::column(0, Bias::START, ALL.iter().map(row).collect()).outside(vec![
            Modifier::Width(width),
            Modifier::Height(height),
            Modifier::Named(LIST.into()),
            Modifier::VerticalScrolled(0, self.app.scrolled(LIST)),
            Modifier::Padding(0, down, 0, down),
        ])
    }

    /// `InstrumentFormView`.
    fn form(&self, (width, height): (i32, i32)) -> Node {
        let (kit, study, w) = (self.kit, &self.page.study, self.worlds);
        let goes = ActionStyle { goes: true, ..ActionStyle::default() };
        let asks = kit.nu_text(study.chosen.question, Role::Title, kit.colors.ink, Some(3), TextAlign::Left);
        let head =
            vec![kit.label("Instrument", true), asks, self.act_flush("What it answers", goes, Press::new(ANSWERS))];
        let mut said = vec![Node::column(0, Bias::START, head)];
        said.extend(study.chosen.fields.iter().map(|f| self.argument(f)));
        said.extend(study.problem.as_ref().map(|why| kit.words(why, false, false)));
        let off = blocked(w);
        let style = ActionStyle { primary: true, disabled: off.is_some(), ..ActionStyle::default() };
        let run = self.act_flush("Run", style, Press::new(RUN).unless(off.is_some(), off));
        let about = kit.words("Its answer is here and in the Terminal; its boards open as pages.", false, true);
        said.push(Node::row(self.px(12.0), Bias::CENTER, vec![run, about]));
        if let Some(out) = study.answer.as_ref().filter(|out| !kotlin::is_blank(out)) {
            let mut lines = vec![kit.label("The answer", false)];
            let of = kotlin::lines(out).into_iter().filter(|l| !kotlin::is_blank(l)).take(LINES);
            lines.extend(of.map(|l| kit.words(kotlin::trim(l), false, false)));
            let of = vec![Modifier::Named(ANSWER.into()), Modifier::FillMaxWidth];
            said.push(Node::column(0, Bias::START, lines).outside(of));
        }
        let last = runs(w, study.chosen.instrument);
        if !last.is_empty() {
            said.push(kit.label("Last runs", true).outside(vec![Modifier::Padding(0, self.px(8.0), 0, 0)]));
        }
        said.extend(last.into_iter().filter_map(|e| {
            let run = e.run.as_ref()?;
            let pages = run.boards.len();
            let words = format!("{} ms \u{b7} {pages} page{}", run.ms, if pages == 1 { "" } else { "s" });
            let words = kit.words_line(&words, true, TextAlign::Left).weighted(1.0, true);
            let mut row = vec![kit.label(&self.app.clock(e.t), true), words];
            if pages > 0 {
                row.push(self.act("Open pages", goes, Press::new(format!("{PAGES}{}", e.t))));
            }
            row.push(self.act("The run", goes, Press::new(format!("{RAN}{}", e.t))));
            Some(Node::row(self.px(12.0), Bias::CENTER, row).with(Modifier::FillMaxWidth))
        }));
        let pad = self.px(20.0);
        Node::column(self.px(14.0), Bias::START, said).outside(vec![
            Modifier::Width(width.max(0)),
            Modifier::Height(height.max(0)),
            Modifier::Named(FORM.into()),
            Modifier::VerticalScrolled(0, self.app.scrolled(FORM)),
            Modifier::Padding(pad, pad, pad, pad),
        ])
    }

    /// `FormFieldView`: an argument as its kind of field, its label above.
    fn argument(&self, f: &FormField) -> Node {
        let kit = self.kit;
        let value = self.page.study.value(f.name);
        let mut said = vec![kit.label(f.label, false)];
        let menu = |shown: &str, what: &str, wide: bool| {
            let press = Press::new(format!("{CHOICES}{}", f.name)).caption(format!("Choose the {what}"));
            let of = wide.then_some(Modifier::FillMaxWidth).into_iter();
            let of = of.chain([Modifier::Describes(what.to_string()), Modifier::Press(press)]);
            kit.choice_menu(shown).outside(of.collect())
        };
        match f.kind {
            FieldKind::Deck => {
                let all = decks(self.app, &self.page.held.all);
                let shown = all.iter().find(|(id, _)| id == value).unwrap_or(&all[0]);
                said.push(menu(&shown.1, "deck", true));
            }
            FieldKind::Json if let Some(own) = self.page.study.by_itself(f.name) => {
                said.extend(self.owned(f, own));
                return Node::column(0, Bias::START, said);
            }
            FieldKind::Conditions | FieldKind::Cards | FieldKind::Json => {
                said.push(self.several(f, value));
                if let Some(own) = Own::of(f.name) {
                    let words = own.words(false);
                    let back = Press::new(format!("{WRITE}{}", f.name)).caption("Use what is there");
                    said.push(self.act_flush(words, ActionStyle::default(), back));
                }
                if f.kind == FieldKind::Conditions {
                    said.extend(self.group_words(f.name));
                }
            }
            FieldKind::Condition => {
                said.push(self.one_line(f.name, value, f.hint, Modifier::FillMaxWidth));
                said.extend(self.group_words(f.name));
            }
            FieldKind::Choice if (2..=5).contains(&f.options.len()) => {
                let at = f.options.iter().position(|o| *o == value).unwrap_or(0);
                let one = |(i, o): (usize, &&str)| {
                    let press = Press::new(format!("{CHOICE}{}:{i}", f.name));
                    kit.chosen_word(&capital(o), i == at, i == at).pressing(press)
                };
                let row = kit.across(0, f.options.iter().enumerate().map(one).collect());
                said.push(row.outside(vec![kit.flush_start()]));
            }
            FieldKind::Choice => {
                let first = f.options.first().copied().unwrap_or_default();
                said.push(menu(if value.is_empty() { first } else { value }, f.label, false));
            }
            FieldKind::Choices => {
                let on = listed(value);
                let one = |(i, o): (usize, &&str)| {
                    let yes = on.contains(o);
                    let press = Press::new(format!("{CHOICE}{}:{i}", f.name));
                    let press = Press { label: Some((*o).to_string()), ..press };
                    kit.toggle(yes, o, true).pressing(press.caption(if yes { "Turn off" } else { "Turn on" }))
                };
                let row = kit.across(0, f.options.iter().enumerate().map(one).collect());
                said.push(row.outside(vec![kit.flush_start()]));
            }
            FieldKind::Switch => {
                let on = switched(value);
                let press = Press::new(format!("{CHOICE}{}:0", f.name));
                let press = Press { label: Some(f.label.to_string()), ..press };
                said.push(kit.toggle(on, f.label, false).outside(vec![
                    kit.flush_start(),
                    Modifier::Describes(f.label.to_string()),
                    Modifier::Press(press.caption(if on { "Turn off" } else { "Turn on" })),
                ]));
            }
            FieldKind::Number | FieldKind::Numbers => {
                let bounds = format!("{}\u{2013}{}", f.min, f.max);
                let hint = if f.default.is_empty() { &bounds } else { f.default };
                said.push(self.one_line(f.name, value, hint, Modifier::Width(self.px(200.0))));
            }
            FieldKind::Card | FieldKind::Group => {
                said.push(self.one_line(f.name, value, f.hint, Modifier::FillMaxWidth));
            }
        }
        let hinted = is_lines(f.kind) || matches!(f.kind, FieldKind::Condition | FieldKind::Card | FieldKind::Group);
        if !hinted && !kotlin::is_blank(f.hint) {
            said.push(kit.words(f.hint, false, true));
        }
        Node::column(0, Bias::START, said)
    }

    fn one_line(&self, name: &str, value: &str, hint: &str, wide: Modifier) -> Node {
        let name = format!("{FIELD}{name}");
        let (said, caret) = parts::written(self.page.writing.as_ref(), &name, value);
        let field = self.kit.dense_typed(said, hint, caret);
        field.outside(vec![wide, Modifier::Named(name.clone()), Modifier::Press(Press::field(name))])
    }

    /// `Lines`: a field of several lines, as tall as they are up to 160 dp.
    fn several(&self, f: &FormField, value: &str) -> Node {
        let kit = self.kit;
        let name = format!("{FIELD}{}", f.name);
        let (said, caret) = parts::written(self.page.writing.as_ref(), &name, value);
        let mut inside = Vec::new();
        if said.is_empty() {
            inside.push(kit.nu_text(f.hint, Role::Text, kit.colors.quiet, None, TextAlign::Left));
        }
        let mut read = vec![Modifier::FillMaxWidth, Modifier::Editable(said.to_string()), Modifier::Silent];
        if said.is_empty() {
            // A line tall, as a note with nothing in it is.
            read.push(Modifier::Height((20.0 * kit.sp(Role::Text)).round() as i32));
        }
        inside.push(kit.typed(said, caret, None).outside(read));
        let scroll = format!("scroll:world:study:{}", f.name);
        let (down, least, most) = (self.px(4.0), self.px(56.0), self.px(160.0));
        let inside = Node::stack((Bias::START, Bias::START), inside).outside(vec![
            Modifier::Named(scroll.clone()),
            Modifier::HeightIn(least - 2 * down, most - 2 * down),
            Modifier::VerticalScrolled(0, self.app.scrolled(&scroll)),
        ]);
        Node::stack((Bias::START, Bias::START), vec![inside]).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(least, most),
            Modifier::Is(Box::new(Is::a(What::Field).called(f.label))),
            Modifier::Press(Press::field(name.clone())),
            Modifier::Named(name),
            Modifier::Padding(0, down, 0, down),
        ])
    }

    /// What a field is where nothing is written in it, and the way to write it: one that may be left out is a word to press.
    fn owned(&self, f: &FormField, own: Own) -> Vec<Node> {
        let (kit, study) = (self.kit, &self.page.study);
        let (all, out) = (study.own.all(own), study.out_of(f.name));
        let presses = own.leaves_out() && !all.is_empty();
        let what = own.words(all.is_empty());
        let what = if presses { format!("{what}. Press one to leave it out.") } else { what.to_string() };
        let mut said = vec![kit.words(&what, false, true)];
        let words = |one: &One| match own {
            Own::Combos => one.name.clone(),
            _ => format!("{} {}", one.name, one.beside),
        };
        if presses {
            let one = |(i, of): (usize, &One)| {
                let on = !out.contains(&of.name);
                let press =
                    Press::new(format!("{OWN}{}:{i}", f.name)).caption(if on { "Leave out" } else { "Put back" });
                let named = own == Own::Groups && study.names(&of.name);
                let press = press.unless(named, Some(NAMED));
                let words = words(of);
                kit.toggle(on, &words, true).pressing(Press { label: Some(words), ..press })
            };
            let all = all.iter().enumerate().map(one).collect();
            said.push(Node::flow(0, Along::Start, 0, all).outside(vec![kit.flush_start()]));
            // One that has no card to draw says so by its number, until it is pressed.
            let by_hand = |name: &&String| study.pressed.iter().any(|(field, one, _)| field == f.name && one == *name);
            let left: Vec<&str> = out.iter().filter(by_hand).map(String::as_str).collect();
            if !left.is_empty() {
                said.push(kit.words(&format!("Left out: {}.", left.join(", ")), false, true));
            }
        } else {
            said.extend(all.iter().map(|one| kit.words(&words(one), false, false)));
        }
        let it = if own == Own::Field { "Write it out" } else { "Write them out" };
        let press = Press::new(format!("{WRITE}{}", f.name));
        said.push(self.act_flush(it, ActionStyle::default(), press));
        said
    }

    /// `GroupChips`: the deck's groups, each a word that puts its clause in; nothing while it has none.
    fn group_words(&self, field: &str) -> Option<Node> {
        let mut names = self.page.study.groups();
        if names.is_empty() {
            return None;
        }
        if self.page.study.field("roles").is_none() {
            names.push("Ungrouped".to_string());
        }
        let one = |(i, name): (usize, &String)| {
            let press = Press::new(format!("{GROUP}{field}:{i}")).caption(format!("Add {name}"));
            self.act(&format!("+ {name}"), ActionStyle::default(), press)
        };
        let words = names.iter().enumerate().map(one).collect();
        Some(Node::flow(0, Along::Start, 0, words).outside(vec![self.kit.flush_start()]))
    }
}

/// Whether a switch's words say it is on.
fn switched(value: &str) -> bool {
    ["true", "yes", "on", "1"].contains(&kotlin::lowercase(value).as_str())
}

impl World {
    /// Another instrument on the form, and its fields at their defaults.
    pub(super) fn choose_study(&mut self, app: &mut App, name: &str) {
        if let Some(form) = instrument_form::of(name).filter(|f| f.instrument != self.study.chosen.instrument) {
            self.study = Study::of(form);
            app.scrolls.remove(FORM);
        }
    }

    /// Something in Instruments was pressed.
    pub(super) fn pressed_study(&mut self, app: &mut App, w: &mut Worlds, drawn: &Drawn<'_>, name: &str) {
        let of = |prefix: &str| name.strip_prefix(prefix);
        // `<argument>:<place>`.
        let placed = |prefix: &str| {
            let (field, at) = of(prefix)?.rsplit_once(':')?;
            Some((field.to_string(), at.parse::<usize>().ok()?))
        };
        let run_at = |w: &Worlds, prefix: &str| {
            let at: i64 = of(prefix)?.parse().ok()?;
            w.activity.iter().find(|e| e.t == at && e.run.is_some()).cloned()
        };
        w.desk.touched();
        if let Some(study) = of(PICK) {
            self.choose_study(app, study);
        } else if let Some((field, i)) = placed(CHOICE) {
            let Some(f) = self.study.field(&field) else { return };
            let value = self.study.value(&field).to_string();
            let next = match (f.kind, f.options.get(i)) {
                (FieldKind::Switch, _) => (!switched(&value)).to_string(),
                (FieldKind::Choices, Some(option)) => {
                    let mut on = listed(&value);
                    match on.iter().position(|o| o == option) {
                        Some(_) => on.retain(|o| o != option),
                        None => on.push(option),
                    }
                    let mut once: Vec<&str> = Vec::new();
                    for o in on {
                        if !once.contains(&o) {
                            once.push(o);
                        }
                    }
                    once.join(", ")
                }
                (_, Some(option)) => (*option).to_string(),
                _ => return,
            };
            self.study.put(&field, next);
        } else if let Some((field, i)) = placed(GROUP) {
            self.add_group(&field, i);
        } else if let Some((field, i)) = placed(OWN) {
            let named = Own::of(&field).and_then(|own| self.study.own.all(own).get(i)).map(|one| one.name.clone());
            if let Some(named) = named {
                self.follow_own(app, true);
                self.study.press_own(&field, &named);
            }
        } else if let Some(field) = of(WRITE).map(str::to_string) {
            self.follow_own(app, true);
            self.write_out(&field);
        } else if let Some(field) = of(CHOICES).map(str::to_string) {
            self.held.read_decks(app);
            let Some(f) = self.study.field(&field) else { return };
            let of: Vec<(String, String)> = if f.kind == FieldKind::Deck {
                decks(app, &self.held.all)
            } else {
                f.options.iter().map(|o| ((*o).to_string(), (*o).to_string())).collect()
            };
            let value = self.study.value(&field);
            let at = of.iter().position(|(id, _)| id == value).unwrap_or(0);
            let rows = of.into_iter().enumerate().map(|(i, (id, words))| {
                let message = format!("{field}\n{id}");
                Row::new(i.to_string(), words, move |app: &mut App| tell(app, &message)).chosen(i == at)
            });
            app.menu = Some(Menu::new("study", drawn.under_choice(name), rows.collect()));
        } else if let Some(e) = run_at(w, PAGES) {
            let boards = e.run.map(|r| r.boards).unwrap_or_default();
            // Each in a tab of the run's own, and the first of them in front.
            let (at, group) = (w.now(), format!("run@{}", e.t));
            for board in &boards {
                let how = Opening { at, by: YOU, turn: 0, select: false, group: Some(&group) };
                let next = w.desk.desk.tabs.show(board, &how);
                w.desk.apply(&DeskOp::Tabs(next));
            }
            if let Some(first) = boards.first() {
                w.browse_there(&WorldAddress::Board(first.clone()).format());
            }
        } else if let Some(e) = run_at(w, RAN) {
            w.browse_there(&WorldAddress::Run(e.t).format());
        }
        match name {
            ANSWERS => w.browse_there(&WorldAddress::Instrument(self.study.chosen.instrument.to_string()).format()),
            WHICH => {
                let rows = ALL.iter().map(|f| {
                    let (name, on) = (f.instrument, f.instrument == self.study.chosen.instrument);
                    let message = format!("\n{name}");
                    Row::new(name, title(name), move |app: &mut App| tell(app, &message)).chosen(on)
                });
                app.menu = Some(Menu::new("study", drawn.under_choice(WHICH), rows.collect()));
            }
            RUN if blocked(w).is_none() => {
                self.follow_own(app, true);
                match self.study.chosen.args(&self.study.sent()) {
                    Err(why) => self.study.problem = Some(why),
                    Ok(args) => {
                        (self.study.problem, self.study.answer) = (None, None);
                        match w.tool(app, self.study.chosen.instrument, &args, YOU) {
                            Ok(()) => self.study.waits = true,
                            Err(why) => self.study.problem = Some(why),
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// What the fields are by themselves, of the deck the form names; `again` where the disk is to be asked too. Whether anything is another.
    fn follow_own(&mut self, app: &mut App, again: bool) -> bool {
        if again {
            self.study.own.reread();
        }
        let (deck, combos) = (self.study.value("deck").to_string(), self.study.field("combos").is_some());
        self.study.own.follow(app, &deck, combos)
    }

    /// An argument's line opened with what would have been sent, or emptied and closed: it is what it is by itself again.
    fn write_out(&mut self, field: &str) {
        let Some(own) = Own::of(field) else { return };
        let study = &mut self.study;
        let value = if study.by_itself(field).is_some() {
            study.open.push(field.to_string());
            study.own.written(own, &study.out_of(field))
        } else {
            study.open.retain(|open| open != field);
            String::new()
        };
        study.put(field, value);
        let name = format!("{FIELD}{field}");
        if self.writing.as_ref().is_some_and(|w| w.name == name) {
            self.writing = None;
        }
    }

    /// A group of the deck's put in a condition as its clause.
    fn add_group(&mut self, field: &str, i: usize) {
        let Some(f) = self.study.field(field) else { return };
        let clause = {
            let groups = self.study.groups();
            groups.get(i).map_or("Ungrouped<=1".to_string(), |group| format!("\"{group}\">=1"))
        };
        let value = self.study.value(field);
        let had = kotlin::trim_end(value);
        let next = match f.kind {
            _ if kotlin::is_blank(value) => clause,
            FieldKind::Conditions => format!("{had}\n{clause}"),
            _ => format!("{had} & {clause}"),
        };
        let name = format!("{FIELD}{field}");
        if let Some(writing) = self.writing.as_mut().filter(|w| w.name == name) {
            writing.field = Field::new(next.clone());
        }
        self.study.put(field, next);
    }

    /// The keys put in an argument's line.
    pub(super) fn begin_study(&self, name: &str) -> Option<Writing> {
        let field = name.strip_prefix(FIELD)?;
        let lines = is_lines(self.study.field(field)?.kind);
        Some(Writing::new(name, self.study.value(field), lines))
    }

    /// An argument's words are others.
    pub(super) fn wrote_study(&mut self, name: &str) {
        if let (Some(field), Some(writing)) = (name.strip_prefix(FIELD), &self.writing) {
            let words = writing.field.text().to_string();
            self.study.put(field, words);
        }
    }

    /// What was chosen in a menu of the form's, and what came of the run it asked for. Whether anything did.
    pub(super) fn settles_study(&mut self, app: &mut App, w: &mut Worlds) -> bool {
        let mut changed = false;
        if w.desk.desk.window(BuiltInApp::Instruments.id()).is_some() {
            changed |= self.follow_own(app, false);
        }
        if let Some(chosen) = w.chosen_in_menu.take() {
            match chosen.split_once('\n') {
                Some(("", study)) => self.choose_study(app, study),
                Some((field, value)) => self.study.put(field, value.to_string()),
                None => {}
            }
            changed = true;
        }
        if self.study.waits && w.running().is_none() {
            self.study.waits = false;
            match w.outcome.take() {
                Some(Ok(outcome)) => (self.study.answer, self.study.shows) = (Some(outcome.record.out), true),
                Some(Err(why)) => self.study.problem = Some(why),
                None => {}
            }
            changed = true;
        }
        changed
    }
}

impl World {
    /// The answer that has just come scrolled into sight: all of it, or its beginning where it is longer than its window. Once, and the form is the
    /// hand's again. Whether it moved.
    pub(super) fn shows_answer(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        if !self.study.shows {
            return false;
        }
        let Some((view, own)) = drawn.placed.whole(FORM).zip(drawn.placed.whole(ANSWER)) else { return false };
        self.study.shows = false;
        let Some((at, most)) = drawn.placed.scroll(FORM) else { return false };
        let (top, past) = (own[1] - view[1], own[3] - view[3]);
        let by = if top < 0.0 { top } else { past.max(0.0).min(top) };
        let to = (at as f32 + by).clamp(0.0, most as f32);
        app.scrolls.insert(FORM.into(), to);
        to.round() as i32 != at
    }
}

/// A menu's row says what it chose to the page under it: which argument, and its value.
fn tell(app: &mut App, chosen: &str) {
    crate::world::on_worlds(app, |w, _| w.chosen_in_menu = Some(chosen.to_string()));
}
