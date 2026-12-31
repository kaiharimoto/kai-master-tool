//! The Stress tab (`StressTab.kt`, E.md §4.1): the suite the other seat holds, a set at a time, and what each starter and board
//! keeps when it is answered at its worst moment.

use crate::effects::asks;
use neue_core::duel::effects::fx_asks::STRESS as SUITE;
use neue_core::duel::mapper::board_read::THROUGH;
use neue_core::duel::mapper::stress::stress_run::{self, Hand};
use neue_core::duel::mapper::stress::stress_suite::{self, StressSet};
use neue_core::kotlin;
use neue_core::model::card::Card;
use neue_core::search::card_filter::CardFilter;
use neue_core::search::search_query::SearchScope;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::board::Zoned;
use super::{BODY, SIDE_BODY, SUITE_BODY, Sheet, starters};
use crate::cursor;
use crate::effects::{self, Effects};
use crate::field::Field;
use crate::library::now;
use crate::mapper::{Mappers, Tab};
use crate::pages::sheet::{GOES, PLAIN, PRIMARY};
use crate::parts;
use crate::shell::{After, App, Dialog};

/// Every press of the tab.
pub(super) const STRESS: &str = "mapper:stress:";
/// The suite on a phone, which runs across.
const ALONG: &str = "scroll:across:mapper:suite";
const SET: &str = "mapper:stress:set:";
const HAND: &str = "mapper:stress:hand:";
const RUN: &str = "mapper:stress:run";
const REMOVE: &str = "mapper:stress:remove";
const ALONE: &str = "mapper:stress:alone";
const WITH: &str = "mapper:stress:with";
const PROPOSED: &str = "mapper:stress:proposed";
const WEIGH: &str = "mapper:stress:weigh";
/// The card being added, as typed.
pub(super) const CARD_FIELD: &str = "mapper:in:card";

/// How many of the field's answers are proposed, one by one.
const MOST: usize = 5;

/// The card the words typed find, once there are two of them.
fn found<'a>(app: &'a App, m: &Mappers) -> Option<&'a Card> {
    let typed = kotlin::trim(&m.adding);
    if typed.encode_utf16().count() < 2 {
        return None;
    }
    let cards = &app.builder.cards;
    cards.search(typed, &CardFilter::NONE, SearchScope::Names, 1, || false).cards.first().copied()
}

/// The field's sets the suite does not hold yet, once a field was read.
fn proposals(app: &App, m: &Mappers) -> Option<Vec<StressSet>> {
    let profile = &app.held::<Field>()?.read()?.profile;
    let known = |id| app.builder.cards.by_id(id).is_some();
    let sets = stress_suite::from_field(profile, &known, MOST, now());
    Some(sets.into_iter().filter(|set| m.suite().by_key(&set.key()).is_none()).collect())
}

/// The starter whose line is open, with what the last run found of it.
fn open(m: &Mappers) -> Option<(&StressSet, &Hand)> {
    let (set, starter) = (m.shown_set()?, m.stress_starter.as_ref()?);
    let hands = &m.stress_report(&set.key())?.hands;
    Some((set, hands.iter().find(|hand| hand.starter == *starter)?))
}

/// Enter in the field, or its first action: the card found put into the suite alone.
pub(super) fn alone(app: &mut App) {
    app.with(|m: &mut Mappers, app| {
        let Some(card) = found(app, m).map(|card| canonical(app, card)) else { return };
        if m.put_set(&StressSet { at: now(), ..StressSet::new(vec![card]) }) {
            m.adding = String::new();
        }
    });
}

fn canonical(app: &App, card: &Card) -> i32 {
    app.held::<Effects>().map_or(card.id.0, |e| e.kit(app).canonical(card.id.0))
}

/// The card found put in with the set on show.
fn with(app: &mut App) {
    app.with(|m: &mut Mappers, app| {
        let (Some(card), Some(shown)) = (found(app, m).map(|card| canonical(app, card)), m.shown_set().cloned()) else {
            return;
        };
        let mut cards = shown.cards.clone();
        cards.push(card);
        cards.sort_unstable();
        if m.remove_set(&shown.key()) && m.put_set(&StressSet { cards, ..shown }) {
            m.adding = String::new();
        }
    });
}

/// `runStress(h, s)`: the set on show against the library in its order on screen, and the starter table.
pub(super) fn run(app: &mut App) {
    if !app.held::<Effects>().is_some_and(|e| e.loaded) {
        return;
    }
    let deck = effects::goldfish_deck(app);
    app.with(|m: &mut Mappers, app| {
        let Some(set) = m.shown_set().cloned().filter(|_| !m.busy()) else { return };
        let boards: Vec<String> = m.ordered().iter().filter(|b| !b.entry.stale).map(|b| b.entry.key.clone()).collect();
        m.start_stress(app, &deck, &set, &boards);
    });
}

/// What a press on the tab does. Whether it was one of its.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    match name {
        RUN => run(app),
        REMOVE => app.with(|m: &mut Mappers, _| {
            if let Some(key) = m.shown_set().map(StressSet::key) {
                m.remove_set(&key);
            }
        }),
        ALONE => alone(app),
        WITH => with(app),
        PROPOSED => app.with(|m: &mut Mappers, app| {
            for set in proposals(app, m).unwrap_or_default() {
                m.put_set(&set);
            }
        }),
        WEIGH => app.with(|m: &mut Mappers, _| {
            if let Some(key) = m.shown_set().map(StressSet::key) {
                m.weigh(&format!("{THROUGH}{key}"), 1.0);
                m.tab = Tab::Library;
            }
        }),
        _ if asks::chose(app, name) => {}
        _ => {
            if let Some(key) = name.strip_prefix(SET) {
                app.with(|m: &mut Mappers, _| (m.stress_set, m.stress_starter) = (Some(key.to_string()), None));
            } else if let Some(cards) = name.strip_prefix(HAND) {
                let cards = cards.split(',').filter_map(|c| c.parse().ok()).collect();
                app.with(|m: &mut Mappers, _| m.stress_starter = Some(cards));
                show_line(app);
            } else {
                return false;
            }
        }
    }
    true
}

/// The line of the starter chosen, opened over a phone's list; a desk has it beside.
pub(super) fn show_line(app: &mut App) {
    if super::narrow(app) && !app.dialog_is::<Line>() {
        app.open_dialog(Line);
    }
}

/// Whether the starter chosen has a line in what was last found: a set tested again may have it no longer.
pub(super) fn has_line(m: &Mappers) -> bool {
    open(m).is_some()
}

/// Whether it is open so.
pub(super) fn line_is_open(app: &App) -> bool {
    app.dialog_is::<Line>()
}

/// It is beside the list again.
pub(super) fn shut_line(app: &mut App) {
    app.shut::<Line>();
}

/// A starter's line, over a phone's list.
struct Line;

impl Dialog for Line {
    fn title(&self, app: &App) -> String {
        let set = app.held::<Mappers>().and_then(|m| open(m).map(|(set, _)| set.key())).unwrap_or_default();
        format!("Through {}", stress_suite::words(&set, &|id| crate::mapper::runs::name(app, id)))
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let sheet = Sheet::of(kit, app, None)?;
        let (set, hand) = open(sheet.m)?;
        Some(sheet.hand_line(set, hand))
    }

    fn chose(&mut self, _: &mut App, _: &str) -> After {
        After::Stays
    }

    fn put_away(&mut self, app: &mut App) {
        app.with(|m: &mut Mappers, _| m.stress_starter = None);
    }
}

impl Sheet<'_> {
    /// `StressTab`.
    pub fn stress_tab(&self) -> Node {
        let m = self.m;
        let shown = m.shown_set();
        let Some(set) = shown else {
            let empty = parts::empty(
                self.kit,
                "No interruptions to test against yet.",
                "Add the hand traps you expect to face: the other seat holds them, nothing else, and answers at the \
                 worst moment for you. What each board and starter keeps through them is measured by the engine, from \
                 the effects that are written.",
                None,
            );
            // A column of its own, so the field is a field's width and not the window's.
            let column = self.column(16.0, vec![empty, self.add_set(None)]);
            let column = column.outside(vec![Modifier::WidthIn(0, self.px(560.0))]);
            let pad = self.px(if self.phone { 16.0 } else { 32.0 });
            let page = Node::column(0, Bias::START, vec![column]);
            let column = page.outside(vec![Modifier::Padding(pad, pad, pad, pad)]);
            return self.scrolled(column, BODY).outside(vec![Modifier::FillMaxWidth]);
        };
        let half = tokens().grid.line as f32 / 2.0;
        if self.phone {
            let mut parts = self.set_view(set);
            parts.extend([self.gap(half), self.add_set(shown)]);
            let body = self.scrolled(self.padded(self.column(16.0, parts), 16.0, 16.0), BODY);
            let body = body.outside(vec![Modifier::FillMaxWidth]).weighted(1.0, true);
            let parts = vec![self.suite_chips(set), self.gap(half), body];
            return Node::column(0, Bias::START, parts).with(Modifier::FillMaxSize);
        }
        let mut suite = vec![
            self.label("The suite"),
            self.quiet(
                "What the other seat holds, a set at a time: in hand, nothing on the field, answering at the worst \
                 moment for you.",
            ),
        ];
        suite.extend(m.suite().sets.iter().map(|s| self.set_row(s, s.key() == set.key())));
        suite.extend([self.gap(half), self.add_set(shown)]);
        let pane = |parts: Vec<Node>, gap: f32, pad: f32, name: &str| {
            let pad = self.px(pad);
            let inside = self.column(gap, parts).outside(vec![Modifier::Padding(pad, pad, pad, pad)]);
            self.scrolled(inside, name)
        };
        let mut panes = vec![
            pane(suite, 12.0, 20.0, SUITE_BODY).outside(vec![Modifier::Width(self.px(300.0))]),
            pane(self.set_view(set), 16.0, 24.0, BODY).weighted(1.0, true),
        ];
        panes.extend(open(m).map(|(set, hand)| {
            pane(vec![self.hand_line(set, hand)], 0.0, 24.0, SIDE_BODY).outside(vec![Modifier::Width(self.px(380.0))])
        }));
        // Panes a gutter apart, no rule between them.
        Node::row(self.px(tokens().grid.gutter as f32), Bias::START, panes).with(Modifier::FillMaxSize)
    }

    /// `setWords`.
    fn set_words(&self, set: &StressSet) -> String {
        stress_suite::words(&set.key(), &|id| self.name(id))
    }

    fn set_short(&self, set: &StressSet) -> String {
        stress_suite::short(&set.key(), &|id| self.name(id))
    }

    /// `SetRow`: a set of the suite, its cards, whose it is and why.
    fn set_row(&self, set: &StressSet, chosen: bool) -> Node {
        let art = set.cards.iter().map(|id| self.board_card(&Zoned::up(*id), 28.0, false)).collect();
        let words = self.set_words(set);
        let mut said =
            vec![self.row(4.0, art), if chosen { self.medium(&words, Some(3)) } else { self.lines(&words, false, 3) }];
        if set.by == stress_suite::AI {
            let why = if kotlin::is_blank(&set.why) { "proposed" } else { &set.why };
            said.push(self.words(&format!("Ai's: {why}")));
        } else if !kotlin::is_blank(&set.why) {
            said.push(self.words(&set.why));
        }
        let gap = self.px(8.0);
        let mark = cursor::focus_mark(self.kit, chosen).outside(vec![Modifier::Padding(0, gap, gap, 0)]);
        let row = Node::row(0, Bias::START, vec![mark, self.column(6.0, said).weighted(1.0, true)]);
        row.outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Press(Press::new(format!("{SET}{}", set.key())).caption("Show")),
            Modifier::Padding(0, gap, 0, gap),
        ])
    }

    /// `SuiteChips`: the suite on a phone, one choice.
    fn suite_chips(&self, chosen: &StressSet) -> Node {
        let sets = self.m.suite().sets.iter().map(|set| {
            let style = ActionStyle { toggled: Some(set.key() == chosen.key()), ..PLAIN };
            self.act(&self.set_short(set), style, format!("{SET}{}", set.key()))
        });
        let (across, down) = (self.px(16.0), self.px(8.0));
        let row = self.row(8.0, sets.collect()).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HorizontalScrolled(self.app.scrolled(ALONG)),
            Modifier::Padding(across, down, across, down),
        ]);
        row.named(ALONG)
    }

    /// `AddSet`: a card added by its name, alone or with the set on show, and the field's sets proposed.
    fn add_set(&self, shown: Option<&StressSet>) -> Node {
        let m = self.m;
        let field = self.field(CARD_FIELD, &m.adding, None, "A card's name", Modifier::FillMaxWidth);
        let mut parts = vec![self.label("Add a card"), field];
        if let Some(card) = found(self.app, m) {
            let mut row = vec![self.act("As a set", PLAIN, ALONE)];
            row.extend(shown.map(|set| self.act(&format!("With {}", self.set_short(set)), PLAIN, WITH)));
            parts.extend([self.words(&card.name), self.flush(self.row(8.0, row))]);
        } else if kotlin::trim(&m.adding).encode_utf16().count() >= 2 {
            parts.push(self.quiet("No card by that name."));
        }
        match proposals(self.app, m) {
            None => {
                parts
                    .push(self.quiet("Read the field on the Prep page, and its most played answers are offered here."));
            }
            Some(sets) if !sets.is_empty() => {
                let some: Vec<String> = sets.iter().take(3).map(|set| self.set_words(set)).collect();
                let end = if sets.len() > 3 { "\u{2026}" } else { "." };
                parts.push(self.flush(self.act(&format!("Add the field's {}", sets.len()), PLAIN, PROPOSED)));
                parts.push(self.quiet(&format!(
                    "What the field plays most, alone and the top two together: {}{end}",
                    some.join(", ")
                )));
            }
            Some(_) => {}
        }
        self.column(8.0, parts).with(Modifier::FillMaxWidth)
    }

    /// `SetView`: what is tested, the run, then what the starters and the boards keep.
    fn set_view(&self, set: &StressSet) -> Vec<Node> {
        let m = self.m;
        let effects = self.app.held::<Effects>();
        let missing = effects.map(|e| stress_run::missing(set, &e.kit(self.app))).unwrap_or_default();
        let them = if set.cards.len() == 1 { "it" } else { "them" };
        let going = if m.first { "Going first." } else { "Going second." };
        let mut parts = vec![
            self.title(&format!("Through {}", self.set_words(set)), 3),
            self.words(&format!(
                "The other seat holds {them} in hand, nothing else, and answers at the worst moment for you, knowing \
                 your hand. {going}"
            )),
        ];
        if !missing.is_empty() {
            let names: Vec<String> = missing.iter().map(|id| self.name(*id)).collect();
            let why = format!(
                "Not written yet: {}. A card with no written effect cannot answer, so nothing is tested until it is.",
                names.join(", ")
            );
            let write =
                if missing.len() == 1 { "Write it".to_string() } else { format!("Write these {}", missing.len()) };
            let what = format!("the stress suite: {}", self.set_words(set));
            let ask = vec![
                self.medium(&why, None),
                self.flush(self.act(&write, PRIMARY, asks::press_name(SUITE, &missing, &what))),
            ];
            parts.push(self.column(8.0, ask).with(Modifier::FillMaxWidth));
        }
        let why = if m.busy() {
            Some("A run is going")
        } else if !missing.is_empty() {
            Some("Write its effects first")
        } else if m.side().library.live().is_empty() {
            Some("Map the starters first: there is nothing to test")
        } else {
            None
        };
        let row = vec![self.act("Remove the set", PLAIN, REMOVE), self.unless("Stress test", PRIMARY, RUN, why)];
        parts.push(self.flush(self.row(8.0, row)));
        parts.extend(self.boards_kept(set));
        parts.extend([self.gap(tokens().grid.line as f32 / 2.0), self.label("Starters")]);
        let hands = m.stress_report(&set.key()).map(|r| r.hands.as_slice()).unwrap_or_default();
        if hands.is_empty() {
            parts.push(self.quiet(if m.side().starters.is_none() {
                "Map the starters, then stress test: each starter's hand is tested whole, for the most it can \
                 guarantee and the line that does."
            } else {
                "Stress test to see each starter's guarantee and the line that keeps it."
            }));
        }
        parts.extend(hands.iter().map(|hand| self.hand_row(hand)));
        parts
    }

    /// `BoardsKept`: how many of the library's boards keep how much through the set, against what they make unopposed.
    fn boards_kept(&self, set: &StressSet) -> Vec<Node> {
        let key = set.key();
        let live = self.m.side().library.live();
        let tested: Vec<(i32, i32)> = live
            .iter()
            .filter_map(|b| b.traits.through.get(&key).map(|keeps| (*keeps, b.traits.interruptions)))
            .collect();
        let head = self.label("Boards");
        if tested.is_empty() {
            let words = format!(
                "No board is tested through it yet: the run tests the first {} of the library, in its order on screen.",
                stress_run::MOST_BOARDS
            );
            return vec![head, self.quiet(&words)];
        }
        let mut keeps: Vec<i32> = tested.iter().map(|(keeps, _)| *keeps).collect();
        keeps.sort_unstable_by(|a, b| b.cmp(a));
        let cells = keeps.chunk_by(|a, b| a == b).map(|same| {
            let s = if same.len() == 1 { "" } else { "s" };
            let words = format!("kept by {} board{s}", same.len());
            self.column(0.0, vec![self.title(&same[0].to_string(), 1), self.words(&words)])
        });
        let cells = self.flow((if self.phone { 16.0 } else { 24.0 }, 8.0), cells.collect());
        let dropped = tested.iter().filter(|(keeps, had)| keeps < had).count();
        let words = format!(
            "{} of {} boards tested. {dropped} lose interruptions to it when their line is answered at its worst \
             point; the rest keep every one.",
            tested.len(),
            live.len()
        );
        vec![head, cells, self.words(&words), self.flush(self.act("Weigh it in the library", GOES, WEIGH))]
    }

    /// `HandRow`: a starter's test, what it guarantees of what it makes, and where they answer.
    fn hand_row(&self, hand: &Hand) -> Node {
        let chosen = self.m.stress_starter.as_ref() == Some(&hand.starter);
        let r = &hand.result;
        let mut row = vec![cursor::focus_mark(self.kit, chosen)];
        if !self.phone {
            let art = hand.starter.iter().map(|id| self.board_card(&Zoned::up(*id), 32.0, false)).collect();
            row.push(Node::row(self.px(4.0), Bias::START, art));
        }
        let names = self.names(&hand.starter);
        let chokes = stress_run::chokes(r, &|id| self.name(id));
        let answers = if chokes.is_empty() {
            "They never need to answer".to_string()
        } else {
            format!("They answer: {}", chokes.join("; "))
        };
        let names = if chosen { self.medium(&names, Some(2)) } else { self.lines(&names, false, 2) };
        row.push(self.column(2.0, vec![names, self.lines(&answers, true, 2)]).weighted(1.0, true));
        let least = if r.complete { "" } else { "≥" };
        let of = r.unopposed.map(|n| format!(" / {n}")).unwrap_or_default();
        row.push(self.lines(&format!("{least}{}{of}", r.guarantee), false, 1));
        let down = self.px(8.0);
        self.row(12.0, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Press(Press::new(format!("{HAND}{}", starters::key(&hand.starter))).caption("Read")),
            Modifier::Padding(0, down, 0, down),
        ])
    }

    /// `HandLine`: a starter's line, step by step, with what it guarantees and what playing around costs.
    fn hand_line(&self, set: &StressSet, hand: &Hand) -> Node {
        let r = &hand.result;
        let name = |id: i32| self.name(id);
        let searched = if r.complete {
            "Searched to the end: no line keeps more.".to_string()
        } else {
            format!("Cut short after {} engine moves: at least this, perhaps more.", r.moves)
        };
        let mut parts = vec![
            self.title(&self.names(&hand.starter), 3),
            self.words(&format!("{}.", stress_run::guarantee(r, &self.set_words(set)))),
            self.quiet(&searched),
            self.label("The line"),
        ];
        for (i, step) in stress_run::line(r, &name).iter().enumerate() {
            // Their answers are what the line is about.
            let words = self.kit.words(step, step.starts_with("They answer"), false);
            let row = vec![self.faint(&format!("{:02}", i + 1)), words.weighted(1.0, false)];
            parts.push(Node::row(self.px(8.0), Bias::START, row));
        }
        parts.extend(stress_run::cost(r).map(|words| self.words(&words)));
        if let Some(end) = &r.end {
            parts.extend([self.label("The board it keeps"), self.field_strip(end, 40.0, 8, true)]);
        }
        self.column(12.0, parts).with(Modifier::WidthIn(0, INFINITY))
    }
}
