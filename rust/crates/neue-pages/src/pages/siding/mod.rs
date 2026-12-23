//! `03 Siding` (`SidingPage.kt`, `SidingEditor.kt`): one deck sided against each of the decks it will face: a note on the
//! matchup, a plan for each turn with its why, the deck to side from laid out as the builder lays it out, and how the
//! opponent sides back. It sides the deck asked for, else the builder's: a deck of a web against the web's decks, one on its
//! own against the opponents made for it here.
//!
//! Every change is written as it is made ([`Webs::save_siding`]), under the deck's own `siding` key.

mod choice;
mod coverage;
mod opponent;
mod plans;
mod theirs;

use neue_core::deck::deck_groups::DeckGroups;
use neue_core::deck::deck_groups_codec;
use neue_core::hand::goal_count::{self, Over};
use neue_core::hand::hand_goal::HandGoal;
use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::card_identity;
use neue_core::model::deck::Deck;
use neue_core::siding::deck_siding::{self, DeckSiding, Matchup, SidePlan, Turn};
use neue_core::siding::side_coverage::SideCoverage;
use neue_core::stored::generated::DeckWeb;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_store::decks::StoredDeck;
use skia_safe::textlayout::TextAlign;

use crate::cursor;
use crate::desk::{Input, Outcome};
use crate::groups::pct_bare;
use crate::library;
use crate::pages::board;
use crate::parts::{self, Writing, Wrote};
use crate::prep::Prep;
use crate::shell::{App, Bar, Claim, Drawn, Menu, Note, Page, PageId, Room, Row};
use crate::webs::{self, Webs};

/// The page. Which matchup it is on and which turn are the webs' ([`webs::Editor`]), so what a note undoes reaches them.
#[derive(Default)]
pub(super) struct Siding {
    /// The note or the why being written.
    writing: Option<Writing>,
    /// The card of the board the pointer is on, by its press.
    hovered: Option<String>,
}

/// The editor's selection for the Side Deck across the field, beside the matchups' ids.
const COVERAGE: &str = "coverage";
/// What a matchup made by name is selected by, before its id.
const LOOSE: &str = "m:";

const SAVE: &str = "siding:save";
const BACK: &str = "siding:back";
const AS: &str = "siding:as";
const VIEW: &str = "siding:view:";
const GUIDE: &str = "siding:guide";
const THEIRS: &str = "siding:theirs";
/// Selects a matchup, or the coverage, by what it is selected by.
const TO: &str = "siding:to:";
const NEW: &str = "siding:new";
const EDIT: &str = "siding:edit";
const JOIN: &str = "siding:join";
const LINK: &str = "siding:link";
const UNLINK: &str = "siding:unlink";
const REMOVE: &str = "siding:remove";
const NOTE: &str = "siding:note";
/// A turn, and its why, by its place.
const TURN: &str = "siding:turn:";
const WHY: &str = "siding:why:";
/// A copy of a plan's list: `siding:out:<turn>:<card>:<which>`, and the same in.
const OUT: &str = "siding:out:";
const IN: &str = "siding:in:";
/// Sides the opponent's own deck, against this one.
const SIDE_AS: &str = "siding:side-as";
/// The boxes that scroll.
const LIST: &str = "scroll:siding:list";
const PLANS: &str = "scroll:siding:plans";
const BODY: &str = "scroll:siding:body";
const THEIR: &str = "scroll:siding:theirs";

/// Sizes in dp: under this a page is one column, and from this their plan stands beside the deck; the matchups' column,
/// and their plan's.
const NARROW: f32 = 700.0;
const WIDE: f32 = 1100.0;
const MATCHUPS: f32 = 224.0;
const THEIR_WIDTH: f32 = 320.0;

const NOTE_SAYS: &str = "The matchup: how it plays, what matters, what to hold.";

impl Page for Siding {
    fn id(&self) -> PageId {
        PageId::Siding
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        let nothing = || Node::space().with(Modifier::FillMaxSize);
        let Some(webs) = app.held::<Webs>() else { return nothing() };
        if target(app, webs).is_none() {
            return unsaved(kit, app, room);
        }
        let Some(model) = Model::of(app, webs) else { return nothing() };
        let phone = app.builder.form.phone();
        Sheet { kit, app, page: self, model, phone }.draw(room)
    }

    fn bar<'a>(&'a self, kit: &'a Kit, app: &'a App, room: Room) -> Bar<'a> {
        let unsaved = app.held::<Webs>().is_some_and(|webs| target(app, webs).is_none());
        let subject = (unsaved && !parts::headed(kit, app, room)).then(|| subject(app));
        Bar::Claim(Claim { subject, ..Claim::default() })
    }

    fn open(&mut self, app: &mut App, _about: Option<&str>) {
        self.writing = None;
        self.hovered = None;
        app.with(|webs: &mut Webs, app| {
            webs.reread(app);
            webs.begin(app);
        });
        side_out(app);
    }

    fn close(&mut self, app: &mut App) {
        self.writing = None;
        self.hovered = None;
        app.with(|webs: &mut Webs, _| webs.asked.against = None);
    }

    fn typing(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.name.as_str())
    }

    fn many_lines(&self) -> bool {
        self.writing.as_ref().is_some_and(Writing::many_lines)
    }

    fn field<'a>(&'a self, _app: &'a App) -> Option<&'a str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    fn unwinds(&self, app: &App, flags: &mut BackFlags) {
        flags.focus = self.writing.is_some();
        flags.siding = app.held::<Webs>().is_some_and(|webs| webs.asked.deck.is_some());
    }

    fn unwind(&mut self, app: &mut App, what: Unwind) {
        match what {
            Unwind::Focus => self.writing = None,
            Unwind::Siding => app.with(|webs: &mut Webs, app| {
                webs.asked = webs::Asked::default();
                webs.begin(app);
            }),
            _ => {}
        }
    }

    fn settle(&mut self, app: &mut App, _drawn: &Drawn<'_>) -> bool {
        app.with(|webs: &mut Webs, app| webs.follow(app))
    }

    fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, _time: i64) -> Outcome {
        match input {
            Input::Moved(x, y) => return self.hover(drawn.placed.hit(board::CARD, x, y)),
            Input::Left => return self.hover(None),
            Input::Pressed(..) if self.writing.take().is_some() => return Outcome::done(),
            _ => {}
        }
        let Some(writing) = &mut self.writing else { return Outcome::default() };
        match writing.takes(&input) {
            Wrote::Nothing => return Outcome::default(),
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                let (name, said) = (writing.name.clone(), writing.field.text().to_string());
                match name.strip_prefix(WHY).and_then(turn_at) {
                    Some(turn) => change_plan(app, turn, |plan| SidePlan { note: said, ..plan }),
                    None => change(app, |matchup| Matchup { note: said, ..matchup }),
                }
            }
        }
        Outcome::done()
    }

    /// A right-click on a card of the board takes a copy of it back.
    fn menu(&mut self, app: &mut App, _drawn: &Drawn<'_>, name: &str, _at: (f32, f32)) -> Outcome {
        self.writing = None;
        let Some(plan) = moved(app, name, board::taken_back) else { return Outcome::default() };
        keep_plan(app, plan);
        Outcome::done()
    }

    fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        self.writing = None;
        match name {
            SAVE => {
                if let Err(why) = library::save_builder(app) {
                    app.note(format!("The deck was not saved: {why}"));
                }
                app.with(|webs: &mut Webs, app| {
                    webs.reread(app);
                    webs.begin(app);
                });
            }
            BACK => {
                // Back to where the field is: Format for a deck of a web, the event for one that is taken to it.
                let of_a_web = read(app, |m| m.webs.library().web_of(Some(&m.me.entry.id)).map(|_| ())).is_some();
                app.go(if of_a_web { PageId::Format } else { PageId::Prep }, None);
            }
            AS => app.menu = as_menu(app, drawn.below(AS)),
            GUIDE => app.missing("The siding guide"),
            THEIRS => app.update_settings(|s| s.siding_theirs = !s.siding_theirs),
            NEW => new_opponent(app, ""),
            EDIT => {
                if let Some(deck) = read(app, |m| m.name_only().cloned()) {
                    name_and_cards(app, &deck);
                } else if let Some(matchup) = read(app, |m| m.matchup().cloned()) {
                    app.open_dialog(opponent::Opponent::new(Some(matchup), ""));
                }
            }
            JOIN => opponent::join(app),
            LINK => app.menu = link_menu(app, drawn.below(LINK)),
            UNLINK => change(app, |matchup| Matchup { deck_id: None, ..matchup }),
            REMOVE => remove(app),
            NOTE => {
                let note = read(app, |m| m.matchup().map(|m| m.note.clone())).unwrap_or_default();
                self.writing = Some(Writing::new(NOTE, &note, true));
            }
            SIDE_AS => side_as(app),
            coverage::CHOOSE => coverage::choose(app),
            _ => return self.chose_one(app, name),
        }
        Outcome::done()
    }
}

impl Siding {
    fn hover(&mut self, on: Option<String>) -> Outcome {
        let redraw = self.hovered != on;
        self.hovered = on;
        Outcome { redraw, ..Outcome::default() }
    }

    /// A press on one of several.
    fn chose_one(&mut self, app: &mut App, name: &str) -> Outcome {
        let of = |prefix: &str| name.strip_prefix(prefix);
        if let Some(view) = of(VIEW) {
            app.update_settings(|s| s.siding_view = view.to_string());
        } else if let Some(at) = of(TO) {
            app.with(|webs: &mut Webs, _| webs.editor.selected = Some(at.to_string()));
            for scroll in [PLANS, BODY, THEIR] {
                app.scrolls.remove(scroll);
            }
        } else if let Some(turn) = of(TURN).and_then(turn_at) {
            app.with(|webs: &mut Webs, _| webs.editor.turn = turn);
        } else if let Some(turn) = of(WHY).and_then(turn_at) {
            let why = read(app, |m| Some(m.plan(turn).note)).unwrap_or_default();
            self.writing = Some(Writing::new(name, &why, true));
        } else if let Some((turn, card)) = of(OUT).and_then(copy_at) {
            change_plan(app, turn, |plan| plan.minus_out(card, None));
        } else if let Some((turn, card)) = of(IN).and_then(copy_at) {
            change_plan(app, turn, |plan| plan.minus_in(card, None));
        } else if name.starts_with(board::CARD) {
            if let Some(plan) = moved(app, name, board::pressed) {
                keep_plan(app, plan);
            }
        } else if !board::chose(app, name) && !coverage::chose(app, name) {
            return Outcome::default();
        }
        Outcome::done()
    }
}

/// A turn by its place.
fn turn_at(at: &str) -> Option<Turn> {
    at.parse::<usize>().ok().and_then(|at| Turn::ENTRIES.get(at)).copied()
}

/// A plan's turn and card, off a copy's name.
fn copy_at(name: &str) -> Option<(Turn, CardId)> {
    let mut parts = name.split(':');
    Some((turn_at(parts.next()?)?, CardId(parts.next()?.parse().ok()?)))
}

/// The deck the page sides: the one asked for, else the builder's; and for a deck of a field that is only a name, whoever
/// meets it there.
fn target<'a>(app: &'a App, webs: &'a Webs) -> Option<&'a str> {
    let asked = webs.asked.deck.as_deref().or(app.builder.deck_id.as_deref())?;
    Some(webs.player_of(app, asked).unwrap_or(asked))
}

/// A deck being sided, and everyone it is sided against.
struct Model<'a> {
    app: &'a App,
    webs: &'a Webs,
    /// The web it is sided in; none for a deck on its own.
    web: Option<&'a DeckWeb>,
    me: &'a StoredDeck,
    /// Its cards as they stand.
    deck: &'a Deck,
    siding: DeckSiding,
    /// The web's other decks.
    opponents: Vec<&'a StoredDeck>,
    /// The matchups against no deck of the web, made by name or brought from elsewhere.
    loose: Vec<Matchup>,
    /// What the page is on.
    selected: Option<String>,
    turn: Turn,
}

impl<'a> Model<'a> {
    fn of(app: &'a App, webs: &'a Webs) -> Option<Self> {
        let me = webs.deck(target(app, webs)?)?;
        let web = webs.field_of(app, &me.entry.id);
        let mut opponents = web.map(|w| webs.decks_of(w)).unwrap_or_default();
        opponents.retain(|d| d.entry.id != me.entry.id);
        let siding = webs::siding_of(app, me);
        let theirs = |m: &Matchup| {
            opponents.iter().any(|o| siding.against(Some(&o.entry.id), Some(&o.entry.name)).is_some_and(|a| a == m))
        };
        let loose: Vec<Matchup> = siding.matchups.iter().filter(|m| !theirs(m)).cloned().collect();
        let known = |at: &&String| {
            at.as_str() == COVERAGE
                || opponents.iter().any(|o| o.entry.id == **at)
                || loose.iter().any(|m| at.strip_prefix(LOOSE) == Some(m.id.as_str()))
        };
        // A deck known by its name was opened, on the builder or from its tile: it is who is sided against.
        let asked = webs.asked.deck.as_deref().or(app.builder.deck_id.as_deref());
        let opened = opponents.iter().find(|o| Some(&*o.entry.id) == asked).map(|o| o.entry.id.clone());
        let first = || {
            if opened.is_some() {
                return opened;
            }
            let own = opponents.first().map(|o| o.entry.id.clone());
            own.or_else(|| loose.first().map(|m| format!("{LOOSE}{}", m.id)))
        };
        let selected = webs.editor.selected.as_ref().filter(known).cloned().or_else(first);
        let (deck, turn) = (webs::deck_of(app, me), webs.editor.turn);
        Some(Model { app, webs, web, me, deck, siding, opponents, loose, selected, turn })
    }

    /// The web's deck it is sided against now, when it is one.
    fn opponent(&self) -> Option<&'a StoredDeck> {
        self.opponents.iter().copied().find(|o| Some(&o.entry.id) == self.selected.as_ref())
    }

    /// The same, while it is known by its name alone.
    fn name_only(&self) -> Option<&'a StoredDeck> {
        self.opponent().filter(|d| d.entry.deck.total_cards() == 0)
    }

    /// The matchup it is on, once it has one.
    fn matchup(&self) -> Option<&Matchup> {
        match self.opponent() {
            Some(o) => self.siding.against(Some(&o.entry.id), Some(&o.entry.name)),
            None => self.siding.by_id(self.selected.as_deref().map(|at| at.strip_prefix(LOOSE).unwrap_or(at))),
        }
    }

    /// Who it is against, by name.
    fn name(&self) -> String {
        let own = self.opponent().map(|o| o.entry.name.clone());
        own.or_else(|| self.matchup().map(|m| m.name.clone())).unwrap_or_default()
    }

    /// The deck a matchup made by name was linked to.
    fn linked(&self) -> Option<&'a StoredDeck> {
        self.webs.deck(self.matchup()?.deck_id.as_deref()?)
    }

    /// The deck they play: the web's, or the one linked.
    fn their_deck(&self) -> Option<&'a StoredDeck> {
        self.opponent().or_else(|| self.linked())
    }

    fn plan(&self, turn: Turn) -> SidePlan {
        self.matchup().map(|m| m.plan(turn).clone()).unwrap_or_default()
    }

    /// Its groups as the builder has them, or as they were saved, over every printing it holds.
    fn groups(&self) -> DeckGroups {
        let state = &self.app.builder;
        if state.deck_id.as_deref() == Some(&*self.me.entry.id) {
            return state.groups.groups.clone();
        }
        let deck = &self.me.entry.deck;
        let held: Vec<CardId> = deck.main.iter().chain(&deck.extra).chain(&deck.side).copied().collect();
        let read = deck_groups_codec::read(self.me.extended.as_ref()).groups;
        read.projected_onto(&held, |id| card_identity::canonical(id, |id| state.cards.by_id(id)))
    }

    fn coverage(&self) -> SideCoverage {
        self.webs.coverage(self.app, self.me)
    }
}

/// What is read off the deck being sided.
fn read<T>(app: &App, of: impl FnOnce(&Model<'_>) -> Option<T>) -> Option<T> {
    of(&Model::of(app, app.held::<Webs>()?)?)
}

/// "Choose for the field" opened on the deck the page is on (`Webs.chooseSide`).
pub fn choose_side(app: &mut App) {
    coverage::choose(app);
}

/// A new opponent begun for the deck being sided, `typed` in its name already (`Webs.newOpponent`).
pub fn new_opponent(app: &mut App, typed: &str) {
    let new = opponent::Opponent::new(None, typed);
    // At a desk its name is typed at once. A finger asks for the field, or the keyboard would lie over what it suggests.
    app.open_dialog(if app.builder.form.touch() { new } else { new.named() });
}

/// The name and the three cards of a deck of a field that is known by them alone, to be changed.
pub(super) fn name_and_cards(app: &mut App, deck: &StoredDeck) {
    let known = library::covers(app, &deck.entry.id).iter().map(|id| CardId(*id)).collect();
    app.open_dialog(opponent::Opponent::of_deck(deck, known));
}

// ---- what is done to a plan ------------------------------------------------------------------------------------------

/// The deck's plans kept as `next`.
fn keep(app: &mut App, deck: &str, next: &DeckSiding) {
    let kept = app.with(|webs: &mut Webs, app| webs.save_siding(app, deck, next));
    if let Err(why) = kept {
        app.note(format!("The plan was not saved: {why}"));
    }
}

/// The matchup it is on changed: made, and linked to the web's deck, at its first change.
fn change(app: &mut App, edit: impl FnOnce(Matchup) -> Matchup) {
    let Some((deck, siding)) = read(app, |m| {
        let made = || Matchup { id: webs::new_matchup(), name: m.name(), ..Matchup::default() };
        let mut matchup = m.matchup().cloned().unwrap_or_else(made);
        if let Some(o) = m.opponent() {
            matchup.deck_id = Some(o.entry.id.clone());
            matchup.name.clone_from(&o.entry.name);
        }
        Some((m.me.entry.id.clone(), m.siding.clone().with_matchup(edit(matchup))))
    }) else {
        return;
    };
    keep(app, &deck, &siding);
}

/// One turn's plan changed.
fn change_plan(app: &mut App, turn: Turn, edit: impl FnOnce(SidePlan) -> SidePlan) {
    change(app, |matchup| {
        let plan = matchup.plan(turn).clone();
        matchup.with_plan(turn, edit(plan))
    });
}

/// What `does` makes of the plan of the turn it is on, for the copy of the board called `name`.
fn moved(app: &App, name: &str, does: fn(&Deck, &SidePlan, &str) -> Option<SidePlan>) -> Option<(Turn, SidePlan)> {
    read(app, |m| Some((m.turn, does(m.deck, &m.plan(m.turn), name)?)))
}

/// Shootout's "Side it out": the turn the card was called in, one copy of it marked out there.
fn side_out(app: &mut App) {
    let asked = app.with(|webs: &mut Webs, _| {
        let asked = webs.siding_out.take()?;
        webs.editor.turn = asked.0;
        Some(asked)
    });
    let Some((turn, card)) = asked else { return };
    let more = read(app, |m| {
        let plan = m.plan(turn);
        let held = m.deck.main.iter().filter(|id| **id == card).count();
        let out = plan.out.iter().filter(|id| **id == card).count();
        (out < held).then(|| plan.plus_out(card, None))
    });
    if let Some(plan) = more {
        keep_plan(app, (turn, plan));
    }
}

fn keep_plan(app: &mut App, (turn, plan): (Turn, SidePlan)) {
    change_plan(app, turn, |_| plan);
}

/// The matchup taken away, until its note undoes it.
fn remove(app: &mut App) {
    let Some((deck, before, matchup)) =
        read(app, |m| Some((m.me.entry.id.clone(), m.siding.clone(), m.matchup()?.clone())))
    else {
        return;
    };
    keep(app, &deck, &before.clone().remove(&matchup.id));
    app.with(|webs: &mut Webs, _| webs.editor.selected = None);
    let at = format!("{LOOSE}{}", matchup.id);
    app.notes.say(Note::new(format!("Removed \u{201c}{}\u{201d}", matchup.name)).with("Undo", move |app| {
        keep(app, &deck, &before);
        app.with(|webs: &mut Webs, _| webs.editor.selected = Some(at.clone()));
    }));
}

fn side_as(app: &mut App) {
    let Some((theirs, me)) = read(app, |m| Some((m.their_deck()?.entry.id.clone(), m.me.entry.id.clone()))) else {
        return;
    };
    app.with(|webs: &mut Webs, app| {
        webs.side(app, &theirs, Some(&me));
        webs.begin(app);
    });
}

/// How many of the person's other decks are offered to be sided, the last changed first.
const LATELY: usize = 12;

/// The web's decks, the person's own first, to side another.
fn as_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    read(app, |m| {
        let web = m.web?;
        let mine = |d: &StoredDeck| web.entry(&d.entry.id).is_some_and(|e| e.mine);
        // One known by its name alone has nothing to side.
        let mut decks: Vec<&StoredDeck> = m.webs.decks_of(web);
        decks.retain(|d| d.entry.deck.total_cards() > 0);
        decks.sort_by_key(|d| !mine(d));
        let row = |d: &StoredDeck| {
            let (id, star) = (d.entry.id.clone(), if mine(d) { "\u{2605} " } else { "" });
            Row::new(id.clone(), format!("{star}{}", d.entry.name), move |app: &mut App| {
                app.with(|webs: &mut Webs, app| {
                    webs.side(app, &id, None);
                    webs.begin(app);
                });
            })
            .chosen(d.entry.id == m.me.entry.id)
        };
        let mut rows = Vec::new();
        // The field of an event is faced by any of the person's decks, and those are what they mean to change to. Among the
        // decks of a web of no event it is that web's.
        let event = m.app.held::<Prep>().and_then(Prep::active);
        if web.entry(&m.me.entry.id).is_none() || event.is_some_and(|e| e.web_id.as_deref() == Some(&*web.id)) {
            rows.push(Row::head("Your decks"));
            // In one order whichever is sided, so that a deck is found where it stood; the one sided is there however old.
            let own = m.webs.loose().filter(|d| d.entry.deck.total_cards() > 0).enumerate();
            let shown = own.filter(|(at, d)| *at < LATELY || d.entry.id == m.me.entry.id);
            rows.extend(shown.map(|(_, d)| row(d)));
            if !decks.is_empty() {
                rows.push(Row::head(format!("In {}", web.name)).apart(true));
            }
        }
        rows.extend(decks.into_iter().map(row));
        // A menu with nothing in it is not seen, and takes the next press.
        (!rows.is_empty()).then(|| Menu::new("sideas", at, rows))
    })
}

/// The library's decks, to link a matchup made by name to one.
fn link_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    read(app, |m| {
        let now = m.matchup()?.deck_id.clone();
        let mut decks: Vec<&StoredDeck> = m.webs.saved().iter().filter(|d| d.entry.id != m.me.entry.id).collect();
        decks.sort_by(|a, b| kotlin::compare(&kotlin::lowercase(&a.entry.name), &kotlin::lowercase(&b.entry.name)));
        let mut rows: Vec<Row> = decks
            .into_iter()
            .map(|d| {
                let id = d.entry.id.clone();
                Row::new(id.clone(), d.entry.name.clone(), move |app: &mut App| {
                    change(app, |matchup| Matchup { deck_id: Some(id.clone()), ..matchup });
                })
                .chosen(now.as_deref() == Some(&*d.entry.id))
            })
            .collect();
        if rows.is_empty() {
            rows.push(Row::new("none", "No other decks in the library", |_: &mut App| {}).unless(true, ""));
        }
        Some(Menu::new("link", at, rows))
    })
}

// ---- how it is drawn -------------------------------------------------------------------------------------------------

/// Which deck the event is set to, while another is sided against its field: siding one is not taking it there.
fn set_to(model: &Model<'_>) -> Option<String> {
    model.web.filter(|web| web.entry(&model.me.entry.id).is_none())?;
    let event = model.app.held::<Prep>()?.active()?;
    let taken = model.webs.deck(event.deck_id.as_deref()?)?;
    (taken.entry.id != model.me.entry.id).then(|| format!("The event is set to {}.", taken.entry.name))
}

/// The builder's deck by name, while it has not been saved.
fn subject(app: &App) -> String {
    let name = &app.builder.name;
    if kotlin::is_blank(name) { "An unsaved deck".into() } else { name.clone() }
}

/// A plan is kept with its deck, so a deck that was never saved is saved first.
fn unsaved(kit: &Kit, app: &App, room: Room) -> Node {
    let mut said = Vec::new();
    if parts::headed(kit, app, room) {
        said.push(parts::head(kit, &subject(app), None, Vec::new()));
    }
    let style = ActionStyle { primary: true, goes: true, ..ActionStyle::default() };
    let save = kit.action("Save the deck", style).pressing(Press::new(SAVE));
    let line =
        "A side plan is kept with its deck, so the deck needs saving first. Then add the decks you expect to face.";
    said.push(parts::empty(kit, "Save this deck to side it.", line, Some(save)));
    Node::column(0, Bias::START, said).with(Modifier::FillMaxSize)
}

/// A matchup's two marks, going first and then second: sided with a reason, sided, or not yet.
fn marks(m: Option<&Matchup>) -> String {
    let mark = |turn: Turn| match m.map(|m| m.plan(turn)) {
        Some(plan) if plan.sided() && !kotlin::is_blank(&plan.note) => '\u{2022}',
        Some(plan) if plan.sided() => '\u{b7}',
        _ => '\u{2013}',
    };
    format!("{} {}", mark(Turn::First), mark(Turn::Second))
}

/// The page being drawn.
struct Sheet<'a> {
    kit: &'a Kit,
    app: &'a App,
    page: &'a Siding,
    model: Model<'a>,
    phone: bool,
}

/// How tall a node is, `width` pixels wide.
fn tall(node: &Node, width: i32) -> i32 {
    measure(node, Constraints::up_to(width, INFINITY)).bounds.height
}

impl<'a> Sheet<'a> {
    fn px(&self, dp: f32) -> i32 {
        self.kit.px(dp)
    }

    /// Whether plans are shown as pictures.
    fn art(&self) -> bool {
        self.app.settings().siding_view != "list"
    }

    fn draw(&self, room: Room) -> Node {
        let model = &self.model;
        let bar = self.bar();
        let gap = self.px(12.0);
        let left = (room.width, (room.height - tall(&bar, room.width) - gap).max(0));
        let body = if model.opponents.is_empty() && model.loose.is_empty() {
            let line = match model.web {
                None => {
                    "Add the decks you expect to face: a name and three cards to know each by. Side against it here, and \
                     link its decklist later if you get one."
                        .to_string()
                }
                Some(web) => format!(
                    "Add the decks you expect to face to {}, or add one here by its name and three cards.",
                    web.name
                ),
            };
            let primary = ActionStyle { primary: true, ..ActionStyle::default() };
            let new = self.kit.action("New opponent", primary).pressing(Press::new(NEW));
            parts::empty(self.kit, "No matchups yet.", &line, Some(new))
        } else {
            self.body(left)
        };
        Node::column(0, Bias::START, vec![bar, Node::space().with(Modifier::Height(gap)), body.weighted(1.0, true)])
            .with(Modifier::FillMaxSize)
    }

    /// Back to the web, and which deck is sided.
    fn bar(&self) -> Node {
        let (kit, model) = (self.kit, &self.model);
        let me = &model.me.entry;
        let mut items = Vec::new();
        if let Some(web) = model.web {
            let name = if kotlin::is_blank(&web.name) { "The web" } else { &web.name };
            let back = kit.action(&format!("\u{2190} {name}"), ActionStyle::default());
            items.push(back.pressing(Press::new(BACK)));
        }
        items.push(kit.label("Siding as", false));
        items.push(match model.web {
            Some(web) => {
                let star = if web.entry(&me.id).is_some_and(|e| e.mine) { "\u{2605} " } else { "" };
                let opens = ActionStyle { opens: true, ..ActionStyle::default() };
                kit.action(&format!("{star}{}", me.name), opens).pressing(Press::new(AS))
            }
            None => kit.nu_text(&me.name, Role::TextMedium, kit.colors.ink, Some(1), TextAlign::Left),
        });
        // On a phone the list that says so is not on the page.
        let set = set_to(model).filter(|_| self.phone);
        items.extend(set.map(|words| kit.words(&words, false, true)));
        let views = [("Art", "art", self.art()), ("List", "list", !self.art())]
            .map(|(words, view, on)| kit.chosen_word(words, on, on).pressing(Press::new(format!("{VIEW}{view}"))));
        items.push(Node::row(0, Bias::CENTER, views.into()));
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        items.push(kit.action("Siding guide \u{b7} PDF", primary).pressing(Press::new(GUIDE)));
        let shown = self.app.settings().siding_theirs;
        let (tip, turn) = if shown {
            ("Hide their plan: more room for the deck", "Turn off")
        } else {
            ("Show how the opponent sides against you, beside the deck", "Turn on")
        };
        let theirs = Press::new(THEIRS).caption(turn).tip(tip, None);
        items.push(kit.toggle(shown, "How they side", true).pressing(theirs));
        if !self.phone {
            let help = if self.app.builder.form.touch() {
                "Tap a card in the deck to side it; tap it again to take it back."
            } else {
                "Pick a turn, then click a card in the deck below to side it out or in. Click it again to take it back."
            };
            items.push(kit.words(help, false, true));
        }
        let (across, down) = (self.px(if self.phone { 16.0 } else { 24.0 }), self.px(10.0));
        Node::flow(self.px(12.0), Along::Start, self.px(8.0), items)
            .with(Modifier::FillMaxWidth)
            .with(Modifier::Padding(across, down, across, down))
    }

    /// The matchups, and the one it is on, in `room` pixels.
    fn body(&self, room: (i32, i32)) -> Node {
        let across = room.0 as f32 / self.kit.density;
        let coverage = self.model.selected.as_deref() == Some(COVERAGE);
        if self.phone || across < NARROW {
            return if coverage { coverage::panel(self, room.0, true) } else { self.narrow(room) };
        }
        let theirs = across >= WIDE && self.app.settings().siding_theirs && !coverage;
        let (list, pane, their) = (self.px(MATCHUPS), self.px(tokens().grid.pane as f32), self.px(THEIR_WIDTH));
        let width = room.0 - list - if theirs { pane + their } else { 0 };
        let shown =
            if coverage { coverage::panel(self, width, false) } else { self.matchup((width, room.1), across >= WIDE) };
        let mut row = vec![self.list(), shown.weighted(1.0, true).with(Modifier::FillMaxHeight)];
        if theirs {
            row.push(Node::space().with(Modifier::Width(pane)));
            let plan = theirs::plan(self, their);
            row.push(
                plan.outside(vec![
                    Modifier::Width(their),
                    Modifier::FillMaxHeight,
                    Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(THEIR)),
                ])
                .named(THEIR),
            );
        }
        Node::row(0, Bias::START, row).with(Modifier::FillMaxSize)
    }

    /// One column that scrolls: the matchups as tags, the plans, the deck's sections under them, and their plan.
    fn narrow(&self, room: (i32, i32)) -> Node {
        let pad = self.px(16.0);
        let width = room.0 - 2 * pad;
        let mut parts = vec![self.tags()];
        parts.extend(self.plans(width, true));
        parts.push(board::stacked(&self.sided(), width));
        if self.app.settings().siding_theirs {
            parts.push(theirs::plan(self, width));
        }
        Node::column(pad, Bias::START, parts)
            .with(Modifier::Padding(pad, pad, pad, pad))
            .outside(vec![Modifier::FillMaxSize, Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(BODY))])
            .named(BODY)
    }

    /// The desk's: the plans take what they need, up to half the height, and the deck to side from fills the rest.
    fn matchup(&self, room: (i32, i32), wide: bool) -> Node {
        let (across, top, foot, gap) = (self.px(24.0), self.px(16.0), self.px(12.0), self.px(16.0));
        let width = room.0 - 2 * across;
        let mut parts = self.plans(width, false);
        if !wide && self.app.settings().siding_theirs {
            parts.push(theirs::plan(self, width));
        }
        let plans = Node::column(gap, Bias::START, parts)
            .with(Modifier::FillMaxWidth)
            .with(Modifier::Padding(across, top, across, foot));
        let limit = (room.1 as f32 * 0.5).round() as i32;
        let height = tall(&plans, room.0).min(limit);
        let plans = plans
            .outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Height(height),
                Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(PLANS)),
            ])
            .named(PLANS);
        let between = self.px(12.0);
        let left = room.1 - height - between - 2 * foot;
        let board = board::fitted(&self.sided(), (width, left.max(0)))
            .with(Modifier::FillMaxSize)
            .outside(vec![Modifier::Padding(across, foot, across, foot)]);
        let space = Node::space().with(Modifier::Height(between));
        Node::column(0, Bias::START, vec![plans, space, board.weighted(1.0, true)]).with(Modifier::FillMaxSize)
    }

    /// Who it is against, the note on them, and the two turns' plans, `width` pixels wide.
    fn plans(&self, width: i32, narrow: bool) -> Vec<Node> {
        let model = &self.model;
        let note = model.matchup().map(|m| m.note.clone()).unwrap_or_default();
        let note = parts::written(self.page.writing.as_ref(), NOTE, &note);
        let mut out = vec![opponent::header(self), parts::notes(self.kit, self.app, NOTE, note, NOTE_SAYS)];
        if narrow {
            let turns = Turn::ENTRIES.iter().enumerate().map(|(i, t)| {
                let on = *t == model.turn;
                self.kit.chosen_word(t.title(), on, on).pressing(Press::new(format!("{TURN}{i}")))
            });
            out.push(Node::row(0, Bias::CENTER, turns.collect()));
            out.push(plans::turn(self, model.turn, width));
        } else {
            let gap = self.px(16.0);
            let each = (width - gap) / 2;
            let turns = Turn::ENTRIES.map(|t| plans::turn(self, t, each).weighted(1.0, true));
            out.push(Node::row(gap, Bias::START, turns.into()));
        }
        out
    }

    /// The matchups down the left, and the way to make one.
    fn list(&self) -> Node {
        let (kit, model) = (self.kit, &self.model);
        let unit = self.px(8.0);
        let dead = self.model.coverage().dead_copies;
        let dead = if dead > 0 { format!("{dead} dead") } else { String::new() };
        let over = self.px(12.0);
        // Whose field it is, for a deck that is not itself of it.
        let whose = match model.web {
            Some(web) if web.entry(&model.me.entry.id).is_none() && !kotlin::is_blank(&web.name) => {
                format!("The field of {}", web.name)
            }
            _ => "Matchups".to_string(),
        };
        let mut lines = vec![
            self.row(COVERAGE, "Side Deck coverage", &dead),
            kit.label(&whose, false).with(Modifier::Padding(unit, over, 0, unit)),
        ];
        let words = set_to(model).map(|words| kit.words(&words, false, true));
        lines.extend(words.map(|words| words.with(Modifier::Padding(unit, 0, unit, unit))));
        for o in &model.opponents {
            let (id, name) = (&o.entry.id, &o.entry.name);
            lines.push(self.row(id, name, &marks(model.siding.against(Some(id), Some(name)))));
        }
        if !model.loose.is_empty() && model.web.is_some() {
            lines.push(kit.label("Not in this web", true).with(Modifier::Padding(unit, over, 0, self.px(6.0))));
        }
        lines.extend(model.loose.iter().map(|m| self.row(&format!("{LOOSE}{}", m.id), &m.name, &marks(Some(m)))));
        let new = kit.action("New opponent", ActionStyle::default()).pressing(Press::new(NEW));
        lines.push(new.outside(vec![Modifier::Padding(0, unit, 0, 0)]));
        let help = "The marks: going first, then second. \u{2022} sided with a reason, \u{b7} sided, \u{2013} not yet.";
        lines.push(kit.words(help, false, true).with(Modifier::Padding(unit, over, unit, 0)));
        let down = self.px(16.0);
        Node::column(self.px(2.0), Bias::START, lines)
            .with(Modifier::Padding(over, down, over, down))
            .outside(vec![
                Modifier::Width(self.px(MATCHUPS)),
                Modifier::FillMaxHeight,
                Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(LIST)),
            ])
            .named(LIST)
    }

    fn row(&self, at: &str, name: &str, marks: &str) -> Node {
        let kit = self.kit;
        let on = self.model.selected.as_deref() == Some(at);
        let role = if on { Role::TextMedium } else { Role::Text };
        let press = Press::new(format!("{TO}{at}"));
        let row = vec![
            cursor::focus_mark(kit, on).outside(vec![Modifier::Padding(0, 0, self.px(8.0), 0)]),
            kit.nu_text(name, role, kit.colors.ink, Some(1), TextAlign::Left).weighted(1.0, true),
            kit.label(marks, !on),
        ];
        let height = if self.app.builder.form.touch() { 44.0 } else { 32.0 };
        Node::row(0, Bias::CENTER, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(self.px(height)),
            Modifier::Press(if on { press } else { press.caption("Side") }),
        ])
    }

    /// The same as tags that wrap, where there is no room for a column.
    fn tags(&self) -> Node {
        let model = &self.model;
        let at = |at: &str| model.selected.as_deref() == Some(at);
        let tag = |to: &str, words: &str, count: Option<&str>, caption: &str| {
            let press = Press::new(format!("{TO}{to}")).caption(caption);
            self.kit.tag(words, at(to), count).pressing(press)
        };
        let mut tags = Vec::new();
        for o in &model.opponents {
            let (id, name) = (&o.entry.id, &o.entry.name);
            tags.push(tag(id, name, Some(&marks(model.siding.against(Some(id), Some(name)))), "Side"));
        }
        for m in &model.loose {
            tags.push(tag(&format!("{LOOSE}{}", m.id), &m.name, Some(&marks(Some(m))), "Side"));
        }
        if at(COVERAGE) {
            tags.push(tag(COVERAGE, "Coverage", None, "Open"));
        } else {
            tags.push(self.kit.tag("+ Opponent", false, None).pressing(Press::new(NEW).caption("New")));
            let dead = model.coverage().dead_copies;
            let dead = (dead > 0).then(|| format!("{dead} dead"));
            tags.push(tag(COVERAGE, "Coverage", dead.as_deref(), "Open"));
        }
        let gap = self.px(6.0);
        Node::flow(gap, Along::Start, gap, tags)
    }

    /// A card's name, or its passcode when the pool has not got it.
    fn card_name(&self, id: CardId) -> String {
        self.app.builder.cards.by_id(id).map_or_else(|| format!("#{}", id.0), |c| c.name.clone())
    }

    /// What a turn's plan does to the first two questions asked of the deck, before and after; none while it moves
    /// nothing, or nothing asked can be counted.
    fn effect(&self, turn: Turn, plan: &SidePlan) -> Option<String> {
        let (state, model) = (&self.app.builder, &self.model);
        let kept = if state.deck_id.as_deref() == Some(&*model.me.entry.id) {
            state.stored_groups()
        } else {
            deck_groups_codec::read(model.me.extended.as_ref())
        };
        if !plan.sided() || kept.goals.is_empty() {
            return None;
        }
        let extra = |id: CardId| state.cards.by_id(id).is_some_and(Card::is_extra_deck);
        let after = deck_siding::post_side(model.deck, plan, extra);
        let name = |id: CardId| state.cards.by_id(id).map(|c| c.name.clone());
        let chance = |goal: &HandGoal, main: &[CardId]| {
            let over = Over { main, groups: &kept.groups, name: &name, searchers: None };
            let odds = goal_count::odds(goal, over).ok()?;
            Some(pct_bare(if turn == Turn::First { odds.first } else { odds.second }))
        };
        let said = kept.goals.iter().take(2).filter_map(|goal| {
            let (before, now) = (chance(goal, &model.deck.main)?, chance(goal, &after.main)?);
            let name = if kotlin::is_blank(&goal.name) { "A question" } else { &goal.name };
            Some(format!("{name} {before} \u{2192} {now}"))
        });
        Some(said.collect::<Vec<_>>().join(" \u{b7} ")).filter(|words| !words.is_empty())
    }

    /// The deck as the board sides it.
    /// Shootout's worth of each card for the turn after siding, else in game 1, when its page has this matchup's results
    /// (`copyNote`). What Ai's playbook calls dead against them joins it with Ai.
    fn known(&self) -> std::collections::HashMap<CardId, String> {
        use neue_core::shootout::bench::shootout_words::points;
        use neue_core::shootout::model::trial::Stratum;
        let model = &self.model;
        let r = self.app.held::<crate::shootout::Shootouts>().zip(model.opponent());
        let r = r.and_then(|(s, them)| s.results_of(&model.me.entry.id, &them.entry.id));
        let Some(r) = r else { return std::collections::HashMap::new() };
        let turns = if model.turn == Turn::First {
            [Stratum::SidedFirst, Stratum::G1First]
        } else {
            [Stratum::SidedSecond, Stratum::G1Second]
        };
        let cards = &self.app.builder.cards;
        let held = [&model.deck.main, &model.deck.extra, &model.deck.side].into_iter().flatten();
        let worth = held.filter_map(|id| {
            let canonical = card_identity::canonical(*id, |id| cards.by_id(id));
            let row = r.cards.iter().find(|c| c.card == canonical.0)?;
            let (_, cell) = turns.iter().find_map(|of| row.cells.iter().find(|(s, _)| s == of))?;
            (cell.trials > 0).then(|| (*id, points(cell.estimate.value)))
        });
        worth.collect()
    }

    fn sided(&self) -> board::Siding<'a> {
        let model = &self.model;
        board::Siding {
            kit: self.kit,
            app: self.app,
            deck: model.deck,
            plan: model.plan(model.turn),
            turn: model.turn,
            groups: model.groups(),
            hovered: self.page.hovered.as_deref(),
            known: self.known(),
        }
    }
}

/// The copies of a card a deck may move out, or in.
fn holds(deck: &Deck, card: CardId, into: bool) -> usize {
    if into { deck_siding::in_of(deck, card) } else { deck_siding::out_of(deck, card) }
}
