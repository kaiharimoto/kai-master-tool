//! The open deck in the Effects app (`EffectsApp.kt`'s `DeckSection`): how much of it is written, a choice of what to write,
//! and what writing it would take, said before the go.

use neue_core::deck::deck_dependents::Combo;
use neue_core::duel::effects::fx_asks::{self, FxOffer};
use neue_core::duel::effects::fx_library::FxStatus;
use neue_core::duel::effects::fx_suggest::{self, Suggesting};
use neue_core::duel::effects::fx_trust::USED;
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Modifier, Node};

use super::{BACK, CARD, OUT, SCOPE, Sheet, WRITE};
use crate::effects::coverage::card_art;
use crate::effects::{self, Effects};
use crate::pages::sheet::{PLAIN, PRIMARY};
use crate::shell::{App, Menu, Row};

const FIRST: &str = "What to write first";
/// How many cards are suggested.
const SUGGESTED: usize = 12;

/// One choice of what to write for the open deck: its name in the picker, what it is for, and its cards in order.
pub(super) struct Scope {
    pub label: String,
    what: String,
    cards: Vec<i32>,
}

/// Each card once, where it first is.
fn distinct(cards: impl IntoIterator<Item = i32>) -> Vec<i32> {
    let mut out = Vec::new();
    for card in cards {
        if !out.contains(&card) {
            out.push(card);
        }
    }
    out
}

/// The builder's deck as the section reads it: the cards of the Main and Extra Deck, and those of the Side Deck alone.
struct Deck {
    main: Vec<i32>,
    extra: Vec<i32>,
    distinct: Vec<i32>,
    side: Vec<i32>,
}

impl Deck {
    fn of(app: &App) -> Self {
        let b = &app.builder;
        let codes = |ids: &[CardId]| ids.iter().map(|id| id.0).collect::<Vec<_>>();
        let (main, extra) = (codes(&b.deck.main), codes(&b.deck.extra));
        let both = distinct(main.iter().chain(&extra).map(|c| effects::canonical(app, *c)));
        let side = distinct(b.deck.side.iter().map(|id| effects::canonical(app, id.0)));
        let side = side.into_iter().filter(|c| !both.contains(c)).collect();
        Deck { main, extra, distinct: both, side }
    }
}

/// What there is to choose from: what to write first, the engine, each group, each combo, and the whole deck.
pub(super) fn scopes(app: &App, e: &Effects) -> Vec<Scope> {
    let b = &app.builder;
    let deck = Deck::of(app);
    let canonical = |c: i32| effects::canonical(app, c);
    let cards: Vec<Card> = deck.distinct.iter().filter_map(|c| b.cards.by_id(CardId(*c)).cloned()).collect();
    let combos: Vec<(&Combo, Vec<i32>)> =
        e.pane.combos.iter().map(|combo| (combo, fx_suggest::combo_cards(combo, &cards))).collect();
    let used: Vec<Vec<i32>> = combos.iter().map(|(_, cards)| cards.clone()).collect();
    let groups = &b.groups.groups;
    let engine = fx_suggest::engine(groups, canonical);
    let name = &b.name;
    let from = Suggesting { main: &deck.main, extra: &deck.extra, combos: &used, engine: &engine };
    let first = fx_suggest::of(from, |c| e.status(app, c), canonical, SUGGESTED);
    let scope = |label: &str, what: String, cards: Vec<i32>| Scope { label: label.to_string(), what, cards };
    let mut out =
        vec![scope(FIRST, format!("what to write first for {name}"), first.iter().map(|pick| pick.card).collect())];
    let engine = distinct(used.iter().flatten().chain(&engine).copied());
    if !engine.is_empty() {
        out.push(scope("The engine", format!("{name}'s engine"), engine));
    }
    for group in groups.ordered() {
        let own = groups.assignments.iter().filter(|(_, of)| *of == group.id);
        let mut cards: Vec<i32> = own.map(|(id, _)| canonical(id.0)).collect();
        // A card the deck does not hold is before all that it does (`indexOf` is −1).
        cards.sort_by_key(|c| deck.distinct.iter().position(|d| d == c).map_or(0, |at| at + 1));
        if !cards.is_empty() {
            out.push(scope(&format!("Group \u{b7} {}", group.name), format!("{name}'s {}", group.name), cards));
        }
    }
    for (combo, cards) in combos.into_iter().filter(|(_, cards)| !cards.is_empty()) {
        let what = format!("the cards of the combo \u{201c}{}\u{201d}", combo.name);
        out.push(scope(&format!("Combo \u{b7} {}", combo.name), what, cards));
    }
    let both = [&deck.distinct[..], &deck.side].concat();
    out.push(scope("The whole deck", format!("every card of {name}"), deck.distinct));
    if !deck.side.is_empty() {
        out.push(scope("The Side Deck", format!("{name}'s Side Deck"), deck.side));
        out.push(scope("Everything, Side Deck too", format!("every card of {name}, its Side Deck too"), both));
    }
    out
}

/// The choice in use.
fn chosen(scopes: &[Scope], at: usize) -> Option<&Scope> {
    scopes.get(at).or_else(|| scopes.first())
}

/// The picker's menu.
pub(super) fn scope_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    let e = app.held::<Effects>()?;
    let scopes = scopes(app, e);
    let now = if e.pane.chosen < scopes.len() { e.pane.chosen } else { 0 };
    let row = |(i, scope): (usize, &Scope)| {
        let does = move |app: &mut App| {
            app.with(|e: &mut Effects, _| {
                if e.pane.chosen != i {
                    (e.pane.chosen, e.pane.left) = (i, Vec::new());
                }
            });
        };
        Row::new(format!("{i}"), scope.label.clone(), does).chosen(i == now)
    };
    Some(Menu::new("effectsscope", at, scopes.iter().enumerate().map(row).collect()))
}

/// `goBlocked(offer)`: why a go cannot start now.
fn blocked(app: &App, offer: &FxOffer) -> Option<&'static str> {
    if !app.settings().ai.enabled {
        Some("Ai is off: turn it on in Settings to have effects written")
    } else if offer.to_write().is_empty() {
        Some("Every card here is already written")
    } else {
        None
    }
}

impl Sheet<'_> {
    /// `DeckSection`, in a window `width` pixels wide.
    pub fn deck_section(&self, width: i32) -> Node {
        let (app, e) = (self.app, self.m);
        let deck = Deck::of(app);
        let scopes = scopes(app, e);
        let name = if kotlin::is_blank(&app.builder.name) { "Untitled deck" } else { &app.builder.name };
        let mut parts =
            vec![self.label("The open deck"), self.medium(name, Some(1)), self.words(&self.standing(&deck))];
        if e.pane.combos_unread {
            parts.push(self.words("This deck's combos could not be read. Their file is left as it is."));
        }
        let Some(scope) = chosen(&scopes, e.pane.chosen) else { return self.column(10.0, parts) };
        parts.push(self.choice_menu(&scope.label, SCOPE, "cards to write", Modifier::FillMaxWidth));
        let cards: Vec<i32> = scope.cards.iter().copied().filter(|c| e.status(app, *c) != FxStatus::None).collect();
        if cards.is_empty() {
            let suggested = scope.label == FIRST;
            parts.push(self.words(if suggested {
                "Nothing to suggest: every card that has an effect is written."
            } else {
                "No cards here."
            }));
            return self.column(10.0, parts).with(Modifier::FillMaxWidth);
        }
        parts.push(self.art(&cards, width));
        let left = &e.pane.left;
        let going: Vec<i32> = cards.into_iter().filter(|c| !left.contains(c)).collect();
        let offer = e.offer(app, &going, &scope.what, app.builder.deck_id.as_deref());
        parts.push(self.words(&fx_asks::cost_words(&offer.estimate())));
        if !offer.reused.is_empty() {
            let n = offer.reused.len();
            parts.push(self.quiet(&format!("{n} already written: every deck reads the one script, at no cost.")));
        }
        let mut row = Vec::new();
        if !left.is_empty() {
            row.push(self.act("Put every card back", PLAIN, BACK));
        }
        row.push(self.go(&offer, WRITE, PRIMARY));
        parts.push(self.flush(self.row(8.0, row)));
        self.column(10.0, parts).with(Modifier::FillMaxWidth)
    }

    /// **Write these**, called `name`, off for its reason where it could not begin.
    pub(super) fn go(&self, offer: &FxOffer, name: &str, style: ActionStyle) -> Node {
        let n = offer.to_write().len();
        let words = if n <= 1 { "Write it".to_string() } else { format!("Write these {n}") };
        self.unless(&words, style, name, blocked(self.app, offer))
    }

    /// What an offer would take, quietly.
    pub(super) fn quiet_cost(&self, offer: &FxOffer) -> Node {
        self.quiet(&fx_asks::cost_words(&offer.estimate()))
    }

    /// How much of the deck plays: what the engine reads, apart from what is written and cannot be played yet.
    fn standing(&self, deck: &Deck) -> String {
        let statuses: Vec<FxStatus> = deck.distinct.iter().map(|c| self.m.status(self.app, *c)).collect();
        let count = |of: &dyn Fn(FxStatus) -> bool| statuses.iter().filter(|s| of(**s)).count();
        let played = count(&|s| USED.contains(&s));
        let none = count(&|s| s == FxStatus::None);
        let mut words = format!("{played} of {} cards play in the goldfish", statuses.len() - none);
        let mut add = |n: usize, said: &str| {
            if n > 0 {
                words.push_str(&format!(" \u{b7} {n} {said}"));
            }
        };
        add(count(&|s| s == FxStatus::Unsupported), "written, not playable yet");
        add(count(&|s| matches!(s, FxStatus::Broken | FxStatus::Warned | FxStatus::Failing)), "to repair");
        add(none, if none == 1 { "Normal Monster, nothing to write" } else { "Normal Monsters, nothing to write" });
        words
    }

    /// The cards of the choice, each with what is to be done of it.
    fn art(&self, cards: &[i32], width: i32) -> Node {
        let (app, e) = (self.app, self.m);
        let across = if self.phone { 4.0 } else { 6.0 };
        let wide = width as f32 / self.kit.density;
        let wide = ((wide - 6.0 * (across - 1.0)) / across).clamp(44.0, 84.0);
        let one = |code: &i32| {
            let status = e.status(app, *code);
            let ask = e.shelf().asked.of(*code);
            let done = matches!(status, FxStatus::Verified | FxStatus::Untested | FxStatus::Unsupported);
            // Written for another deck, or before asking was kept: read here at no cost.
            let reused = done && ask.is_none_or(|ask| ask.deck != app.builder.deck_id);
            let word = match status {
                FxStatus::Unsupported => "not playable yet",
                _ if reused => "reused",
                _ if done => "written",
                FxStatus::Missing => ask.map_or("to write", |ask| fx_asks::state_words(&ask.state)),
                _ => "to repair",
            };
            let out = e.pane.left.contains(code);
            let (caption, name) = match (done, out) {
                (true, _) => ("Open", format!("{CARD}{code}")),
                (_, true) => ("Put back", format!("{OUT}{code}")),
                _ => ("Leave out", format!("{OUT}{code}")),
            };
            let art = card_art(self.kit, app, *code, wide, done || out, (caption, &name));
            let word = if out { "left out" } else { word };
            let parts = vec![art, if done { self.faint(word) } else { self.label(word) }];
            self.column(2.0, parts).outside(vec![Modifier::Width(self.px(wide))])
        };
        self.flow_top((6.0, 8.0), cards.iter().map(one).collect())
    }
}
