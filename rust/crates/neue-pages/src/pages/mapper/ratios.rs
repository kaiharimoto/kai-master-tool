//! "Search the ratios" (`RatioPanel.kt`, G2.md §8): one more of an engine card for one fewer of another, each swap held
//! against the deck as it is on the same hands, the field's interruptions across the table when the person wants them there.

use neue_core::duel::effects::goldfish::words::count;
use neue_core::duel::mapper::compare::field_hold::FieldHold;
use neue_core::duel::mapper::compare::ratio_search::{self, Call, Swap};
use neue_core::model::card::CardId;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::{Sheet, compare, going, holder};
use crate::effects::{self, Effects};
use crate::field::Field;
use crate::mapper::Mappers;
use crate::mapper::runs::{Ask, Kind, Ratios};
use crate::pages::sheet::{PLAIN, PRIMARY};
use crate::shell::{After, App, Dialog};

const CLOSE: &str = "ratios:close";
const RUN: &str = "ratios:run";
const STOP: &str = "ratios:stop";
const AGAIN: &str = "ratios:again";
const SWAP: &str = "ratios:swap:";
const DEPTH: &str = "ratios:depth:";
const HANDS: &str = "ratios:hands:";
const HELD: &str = "ratios:held:";
const SAME: &str = "ratios:same:";
const PLAY: &str = "ratios:play:";

/// `RATIO_HANDS`: the hands a swap may be given.
const MOST_HANDS: [i32; 3] = [200, 400, 800];

/// `fieldHold(h)`: the suite's field cards at their shares; none when it holds none.
pub(crate) fn field_hold(app: &App, m: &Mappers) -> Option<FieldHold> {
    let kit = app.held::<Effects>()?.kit(app);
    let read = app.held::<Field>().and_then(Field::read);
    let copies = read.map(|read| read.profile.interaction()).unwrap_or_default();
    let mean = |code: i32| copies.iter().find(|c| c.card.0 == code).map(|c| c.mean);
    FieldHold::of(m.suite(), &|code| kit.book.has(code), &mean)
}

/// The swaps that may be asked of the deck under the rules in force.
fn swaps(app: &App, most: usize) -> Vec<Swap> {
    let Some(effects) = app.held::<Effects>() else { return Vec::new() };
    let rules = app.builder.rules();
    let allowed = |code: i32| {
        let card = app.builder.cards.by_id(CardId(code));
        card.map_or(3, |card| i32::try_from(rules.status_of(card).max_copies()).unwrap_or(3))
    };
    ratio_search::swaps(&effects::goldfish_deck(app), &effects.kit(app), &allowed, most)
}

/// The first `n` of them searched here and now, for a scene.
pub(super) fn searched(app: &mut App, n: usize, hands: i32, budget: i32) {
    let asked = swaps(app, n);
    let deck = effects::goldfish_deck(app);
    app.with(|m: &mut Mappers, app| {
        let held = field_hold(app, m).filter(|held| !held.sets.is_empty());
        m.demo_ratios(app, &deck, asked, held, (hands, budget));
    });
}

/// The search being asked, or on show.
pub(super) struct Search {
    /// Those asked, of the swaps they were chosen from.
    asked: Option<(Vec<Swap>, Vec<Swap>)>,
    depth: i32,
    hands: i32,
    /// Whether the other seat holds the field's cards, once the person said.
    held: Option<bool>,
    editing: bool,
}

/// The dialog opened.
pub(super) fn open(app: &mut App) {
    if app.dialog_is::<Search>() {
        return;
    }
    crate::field::load(app);
    let editing = holder(app).is_none_or(|m| m.ratios().is_none());
    app.open_dialog(Search { asked: None, depth: 1, hands: ratio_search::HANDS, held: None, editing });
}

impl Search {
    /// The swaps asked: those chosen, or the first few until any is.
    fn chosen(&self, all: &[Swap]) -> Vec<Swap> {
        let kept = self.asked.as_ref().filter(|(of, _)| of == all).map(|(_, asked)| asked.clone());
        kept.unwrap_or_else(|| all.iter().take(ratio_search::MOST).copied().collect())
    }

    /// What the other seat holds, when it is to hold anything.
    fn holds(&self, held: Option<&FieldHold>) -> bool {
        held.is_some_and(|held| !held.sets.is_empty()) && self.held.unwrap_or(true)
    }

    fn begin(&mut self, app: &mut App) {
        let all = swaps(app, ratio_search::CAP);
        let chosen = self.chosen(&all);
        let asked: Vec<Swap> = all.into_iter().filter(|swap| chosen.contains(swap)).collect();
        let deck = effects::goldfish_deck(app);
        app.with(|m: &mut Mappers, app| {
            let held = field_hold(app, m);
            let held = if self.holds(held.as_ref()) { held } else { None };
            self.editing = !m.start_ratios(app, &deck, asked, &Ask::Interruptions(self.depth), held, self.hands);
        });
    }
}

impl Dialog for Search {
    fn title(&self, _: &App) -> String {
        "Search the ratios".into()
    }

    fn width(&self) -> f32 {
        720.0
    }

    fn describes(&self, app: &App) -> Option<String> {
        let side = if holder(app).is_none_or(|m| m.first) { "going first" } else { "going second" };
        Some(format!(
            "One more copy of an engine card for one fewer of another, each swap set against the deck as it is on the \
             same hands, {side}. A swap is called better or worse only when it holds across every swap asked."
        ))
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let sheet = Sheet::of(kit, app, None)?;
        if !self.editing
            && let Some(x) = sheet.m.ratios()
        {
            return Some(sheet.ratio_result(x));
        }
        let all = swaps(app, ratio_search::CAP);
        if all.is_empty() {
            return Some(sheet.words(
                "No swap to ask: every engine card is at its limit, or the engine is one card. Write more of the \
                 deck's effects, or open Compare with… for a card it does not play.",
            ));
        }
        Some(sheet.ratio_form(self, &all))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let Some(sheet) = Sheet::of(kit, app, None) else { return Vec::new() };
        let m = sheet.m;
        let mut row = vec![sheet.act("Close", PLAIN, CLOSE)];
        let busy = m.busy().then_some("A run is going");
        row.push(if self.editing || m.ratios().is_none() {
            let none = self.chosen(&swaps(app, ratio_search::CAP)).is_empty().then_some("Choose a swap");
            sheet.unless("Search the swaps", PRIMARY, RUN, busy.or(none))
        } else if m.running().is_some_and(|r| r.kind == Kind::Ratios) {
            sheet.unless("Stop", PLAIN, STOP, m.stopping().then_some("Stopping"))
        } else {
            sheet.unless("Search again", PLAIN, AGAIN, busy)
        });
        row
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        let at = |prefix: &str| name.strip_prefix(prefix).and_then(|n| n.parse::<usize>().ok());
        let change = |i: usize| holder(app)?.ratios()?.steps.get(i).map(|step| step.swap.change());
        match name {
            CLOSE => {
                self.put_away(app);
                return After::Closes;
            }
            RUN => self.begin(app),
            STOP => app.with(|m: &mut Mappers, _| m.stop()),
            AGAIN => self.editing = true,
            _ => {
                if let Some(i) = at(SWAP) {
                    let all = swaps(app, ratio_search::CAP);
                    let mut asked = self.chosen(&all);
                    let Some(swap) = all.get(i).copied() else { return After::Stays };
                    if asked.contains(&swap) {
                        asked.retain(|s| *s != swap);
                    } else {
                        asked.push(swap);
                    }
                    self.asked = Some((all, asked));
                } else if let Some(i) = at(DEPTH) {
                    self.depth = i32::try_from(i + 1).unwrap_or(1);
                } else if let Some(i) = at(HANDS) {
                    self.hands = MOST_HANDS[i.min(MOST_HANDS.len() - 1)];
                } else if let Some(on) = name.strip_prefix(HELD) {
                    self.held = Some(on == "on");
                } else if let Some((change, matches)) = at(SAME)
                    .and_then(change)
                    .map(|c| (c, false))
                    .or_else(|| at(PLAY).and_then(change).map(|c| (c, true)))
                {
                    compare::open(app, Some(change), matches);
                    return After::Closes;
                }
            }
        }
        After::Stays
    }

    fn put_away(&mut self, app: &mut App) {
        app.with(|m: &mut Mappers, _| m.close_ratios());
    }
}

impl Sheet<'_> {
    fn ratio_form(&self, x: &Search, all: &[Swap]) -> Node {
        let name = |id: i32| self.name(id);
        let chosen = x.chosen(all);
        let held = field_hold(self.app, self.m);
        let holds = x.holds(held.as_ref());
        let picks = all.iter().enumerate().map(|(i, swap)| {
            let on = chosen.contains(swap);
            let caption = if on { "Leave out" } else { "Ask" };
            (ratio_search::swap_words(swap, &name), on, format!("{SWAP}{i}"), caption)
        });
        let words = "The third copy of one card against the second of another comes first. Each swap deals its new copy \
                     where the cut one was.";
        let hands = MOST_HANDS.map(count);
        let hands: Vec<&str> = hands.iter().map(String::as_str).collect();
        let asks = ["≥ 1 interruption", "≥ 2 interruptions", "≥ 3 interruptions"];
        let depth = usize::try_from(x.depth - 1).ok();
        let across = if let Some(held) = &held {
            vec![
                self.quiet("Holds the field's interruptions at their shares"),
                self.toggle(holds, HELD, "The other seat holds the field's interruptions"),
                self.words(&ratio_search::held_words(holds.then_some(held), &name)),
            ]
        } else {
            vec![self.quiet(
                "The stress suite holds none of the field's interruptions: add them on the Stress tab (From the field) \
                 to search against them. Until then the goldfish alone.",
            )]
        };
        let tested = if holds { " and stress tested where an interruption is held" } else { "" };
        let cost = format!(
            "{} swaps × {} hands, each hand mapped both ways{tested}. Long: it runs off the frame thread, and Stop \
             keeps what was compared.",
            chosen.len(),
            count(x.hands)
        );
        self.form(vec![
            self.labelled(
                &format!("The swaps · {} of {}", chosen.len(), all.len()),
                vec![self.picks(picks), self.quiet(words)],
            ),
            self.labelled("What a hand is asked", vec![self.flush(self.choice_row(depth, &asks, DEPTH))]),
            self.labelled(
                "Hands for each swap",
                vec![self.flush(self.choice_row(MOST_HANDS.iter().position(|n| *n == x.hands), &hands, HANDS))],
            ),
            self.labelled("The other seat", across),
            self.quiet(&cost),
        ])
    }

    /// `Toggle`: On and Off, the one not in force to be pressed.
    fn toggle(&self, on: bool, prefix: &str, name: &str) -> Node {
        let words = [(true, "On", "Turn on"), (false, "Off", "Turn off")].map(|(state, word, does)| {
            let press = Press::labelled(format!("{prefix}{}", if state { "on" } else { "off" }), name.to_string())
                .told(format!("{word}, {name}"));
            let press = if state == on { press } else { press.caption(does) };
            self.kit.chosen_word(word, state == on, state == on).pressing(press)
        });
        self.kit.across(0, words.into()).outside(vec![Modifier::Describes(name.to_string()), self.kit.flush_start()])
    }

    /// `RatioResult`: how far it is, then each swap with its call, and the ways to look further.
    fn ratio_result(&self, x: &Ratios) -> Node {
        let unit = tokens().grid.unit as f32;
        let name = |id: i32| self.name(id);
        let asked = format!(
            "Asked: {}. {}, {} hands a swap. {}",
            x.ask,
            going(x.first),
            count(x.hands),
            ratio_search::held_words(x.held.as_ref(), &name)
        );
        let mut form = vec![self.quiet(&asked)];
        if let Some(r) = &x.result {
            let better = r.better().len();
            let (swaps, them) = if better == 1 { ("swap is", "it") } else { ("swaps are", "them") };
            let words = if better == 0 {
                "No swap is called better: the ratios as they are hold up on these hands.".to_string()
            } else {
                format!("{better} {swaps} called better: play {them} out before keeping any.")
            };
            let mut said = vec![self.medium(&words, None)];
            if r.stopped {
                said.push(self.words(&format!(
                    "Stopped before the end: only what was compared whole is called, among all {} swaps asked.",
                    r.asked
                )));
            }
            form.push(self.column(0.0, said));
        } else {
            let figure = format!("{} of {} swaps", x.steps.len(), x.swaps.len());
            let words = "Each is called once all are: Holm reads the family.";
            form.push(self.column(0.0, vec![self.kit.working("Comparing", Some(&figure)), self.quiet(words)]));
        }
        let rows = x.steps.iter().enumerate().map(|(i, step)| {
            let call = x.result.as_ref().and_then(|r| r.calls.get(i).copied());
            let better = call == Some(Call::Better);
            let words = call.map_or("waiting", ratio_search::call_words);
            let label = self.kit.label(words, !better).outside(vec![Modifier::Width(self.px(72.0))]);
            let said = vec![
                self.lines(&ratio_search::swap_words(&step.swap, &name), false, 1),
                self.lines(&ratio_search::numbers(step), true, 1),
            ];
            let mut row = vec![label, self.column(0.0, said).weighted(1.0, true)];
            if step.complete() && x.result.is_some() {
                row.push(self.act("Same hands", PLAIN, format!("{SAME}{i}")));
                let style = ActionStyle { primary: better, ..PLAIN };
                row.push(self.act("Play it out", style, format!("{PLAY}{i}")));
            }
            let down = self.px(unit);
            self.row(unit * 3.0, row).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
        });
        form.push(Node::column(0, Bias::START, rows.collect()).with(Modifier::FillMaxWidth));
        form.push(self.quiet(
            "Points of hands that reach the ask, the swap against the deck as it is, with the 95 % range and the exact \
             McNemar p. A range across zero is not a verdict.",
        ));
        self.form(form)
    }
}
