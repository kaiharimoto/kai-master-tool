//! `core/prep/PrepPlan.kt`: the dates before an event, whether the deck is ready to register, the deck as a decklist's
//! lines, and the day's checklist.

use super::decklist_sheet::{Content, Line};
use super::policy;
use super::prep_model::{DECKLIST_NEURON, DECKLIST_ONLINE, DECKLIST_PAPER};
use crate::ai::memory::ai_memory::take_units;
use crate::deck::deck_validator::{DeckValidation, IssueSeverity};
use crate::kotlin;
use crate::model::card::{Card, CardCategory, CardId};
use crate::model::card_identity;
use crate::model::deck::Deck;
use crate::siding::deck_siding::{DeckSiding, Matchup, SidePlan, Turn, balance_words, legal_after, stale};
use crate::siding::side_coverage::SideCoverage;
use crate::stored::generated::{PrepEvent, PrepProfile};

/// `IsoDate.epochDay(iso)`: days since 1970-01-01 of a `yyyy-mm-dd`, anything after its tenth character ignored.
#[must_use]
pub fn epoch_day(iso: Option<&str>) -> Option<i64> {
    let s = take_units(kotlin::trim(iso?), 10);
    let parts: Vec<&str> = kotlin::split(&s, '-').collect();
    let [y, m, d] = parts[..] else { return None };
    let y = i64::from(kotlin::to_int_or_null(y)?);
    let m = i64::from(kotlin::to_int_or_null(m).filter(|m| (1..=12).contains(m))?);
    let d = i64::from(kotlin::to_int_or_null(d).filter(|d| (1..=31).contains(d))?);
    // Howard Hinnant's days-from-civil.
    let yy = if m <= 2 { y - 1 } else { y };
    let era = (if yy >= 0 { yy } else { yy - 399 }) / 400;
    let yoe = yy - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// `IsoDate.of(day)`: the ISO date `day` days after 1970-01-01.
#[must_use]
pub fn iso_of(day: i64) -> String {
    let z = day + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    // `padStart`, which puts the zeros before a minus.
    format!("{:0>4}-{:0>2}-{:0>2}", y.to_string(), m.to_string(), d.to_string())
}

/// `IsoDate.daysBetween(today, date)`: negative once it has passed, none when either is no date.
#[must_use]
pub fn days_between(today: Option<&str>, date: Option<&str>) -> Option<i64> {
    let from = epoch_day(today)?;
    Some(epoch_day(date)? - from)
}

/// `IsoDate.counts(kept, today)`: whether what was counted on `kept` still counts: the same day, or the one before it where the clock was
/// set back over midnight or a journey went west (B1306).
#[must_use]
pub fn counts(kept: &str, today: &str) -> bool {
    kept == today || days_between(Some(today), Some(kept)) == Some(1)
}

/// `IsoDate.words(days)`: "today", "tomorrow", "in 12 days", "3 days ago".
#[must_use]
pub fn days_words(days: i64) -> String {
    match days {
        0 => "today".to_string(),
        1 => "tomorrow".to_string(),
        -1 => "yesterday".to_string(),
        2.. => format!("in {days} days"),
        _ => format!("{} days ago", days.wrapping_neg()),
    }
}

/// `Countdown.Milestone`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Milestone {
    /// Its id.
    pub id: &'static str,
    /// In words.
    pub label: String,
    /// Its date.
    pub date: String,
    /// Days from today, none when today is no date.
    pub days: Option<i64>,
}

/// `Countdown.milestones(event, today)`: the dates to meet before the event, in order.
#[must_use]
pub fn milestones(event: &PrepEvent, today: &str) -> Vec<Milestone> {
    let Some(day) = epoch_day(Some(&event.date)) else { return Vec::new() };
    let mut list: Vec<(&'static str, String, String)> = vec![
        ("main", "Settle the Main Deck".to_string(), iso_of(day - 7)),
        ("side", "Settle the Side Deck and its plans".to_string(), iso_of(day - 3)),
    ];
    if let Some(due) = event.deadline.as_deref().filter(|d| epoch_day(Some(d)).is_some()) {
        list.push(("deadline", "Decklist due".to_string(), take_units(due, 10)));
    }
    if policy::decklist_required(event.tier) && event.decklist == DECKLIST_PAPER {
        list.push(("print", "Print the decklist".to_string(), iso_of(day - 2)));
    }
    let name = if kotlin::is_blank(&event.name) { "The event".to_string() } else { event.name.clone() };
    list.push(("day", name, take_units(&event.date, 10)));
    let mut out: Vec<Milestone> = list
        .into_iter()
        .map(|(id, label, date)| Milestone { id, label, days: days_between(Some(today), Some(&date)), date })
        .collect();
    out.sort_by_key(|m| epoch_day(Some(&m.date)));
    out
}

/// `EventCheck.Item`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Nothing wrong.
    pub ok: bool,
    /// Its line.
    pub title: String,
    /// What it is about.
    pub detail: String,
    /// Worth a look though nothing is wrong.
    pub warning: bool,
}

impl Item {
    fn judged(ok: bool, good: &str, bad: &str, detail: String) -> Self {
        Self { ok, title: (if ok { good } else { bad }).to_string(), detail, warning: false }
    }

    fn warned(title: &str, detail: String) -> Self {
        Self { ok: true, title: title.to_string(), detail, warning: true }
    }
}

/// `EventCheck.SWAPS`: more than this many are hard to make in three minutes.
pub const SWAPS: usize = 6;

fn or_else(text: String, empty: impl FnOnce() -> String) -> String {
    if text.is_empty() { empty() } else { text }
}

/// `EventCheck.check(deck, validation, siding, tier, isExtra)`: whether the deck is ready to register, in the order a
/// judge would find out. With `is_extra` each plan is checked for the legal deck it leaves, else for its balance alone.
#[must_use]
pub fn check(
    deck: &Deck,
    validation: &DeckValidation,
    siding: &DeckSiding,
    tier: i32,
    is_extra: Option<&dyn Fn(CardId) -> Option<bool>>,
) -> Vec<Item> {
    let messages = |severity: IssueSeverity| {
        let found: Vec<&str> =
            validation.issues.iter().filter(|i| i.severity == severity).map(|i| i.message.as_str()).collect();
        (found.is_empty(), found.join("\n"))
    };
    let mut out = Vec::new();
    let (legal, errors) = messages(IssueSeverity::Error);
    out.push(Item::judged(
        legal,
        "The deck is legal",
        "The deck is not legal",
        or_else(errors, || {
            format!(
                "{} Main · {} Extra · {} Side, checked against today's list.",
                deck.main.len(),
                deck.extra.len(),
                deck.side.len()
            )
        }),
    ));
    let (quiet, warnings) = messages(IssueSeverity::Warning);
    if !quiet {
        out.push(Item::warned("Worth a look", warnings));
    }
    let plans: Vec<(&Matchup, Turn, &SidePlan)> = siding
        .matchups
        .iter()
        .flat_map(|m| Turn::ENTRIES.into_iter().map(move |t| (m, t, m.plan(t))))
        .filter(|(_, _, p)| p.sided())
        .collect();
    let place = |m: &Matchup, t: Turn| format!("{}, {}", m.name, t.title().to_ascii_lowercase());
    if plans.is_empty() {
        out.push(Item::warned(
            "No siding plans yet",
            "Plan each matchup on the Siding page, then drill it here.".to_string(),
        ));
    } else {
        let uneven: Vec<String> = plans
            .iter()
            .filter_map(|(m, t, p)| {
                let problem = if p.out.len() == p.into.len() {
                    is_extra.and_then(|extra| legal_after(deck, p, extra))
                } else {
                    Some(balance_words(p))
                };
                problem.map(|words| format!("{}: {words}", place(m, *t)))
            })
            .collect();
        out.push(Item::judged(
            uneven.is_empty(),
            "Every plan is card for card",
            "Plans that are not card for card",
            or_else(uneven.join("\n"), || {
                "Siding is card for card and leaves a legal deck: the Main Deck 40 to 60, the Extra Deck at most 15 \
                 (§VII.C)."
                    .to_string()
            }),
        ));
        let old: Vec<String> =
            plans.iter().filter(|(_, _, p)| !stale(deck, p).is_empty()).map(|(m, t, _)| place(m, *t)).collect();
        out.push(Item::judged(
            old.is_empty(),
            "Every plan names cards the deck holds",
            "Plans naming cards the deck no longer holds",
            old.join("\n"),
        ));
        let long: Vec<String> = plans
            .iter()
            .filter(|(_, _, p)| p.out.len() > SWAPS)
            .map(|(m, t, p)| format!("{}: {} swaps", place(m, *t), p.out.len()))
            .collect();
        if !long.is_empty() {
            out.push(Item::warned("Long plans for three minutes", long.join("\n")));
        }
    }
    if policy::decklist_required(tier) {
        out.push(Item::warned(
            "A decklist is required",
            format!("Tier {tier}: hand it in before the deadline; it cannot change after."),
        ));
    }
    if policy::sleeves_required(tier) {
        out.push(Item::warned("Sleeves are required", "Identical across the Main and Side Decks.".to_string()));
    }
    out
}

/// `EventCheck.coverage(c, name)`: the Side Deck across the field as one line, none when every copy comes in against
/// something and every opponent has a plan.
pub fn coverage(c: &SideCoverage, name: impl Fn(CardId) -> String) -> Option<Item> {
    let lines: Vec<String> = [c.dead_line(&name), c.unplanned_line()].into_iter().flatten().collect();
    (!lines.is_empty()).then(|| Item::warned("Side Deck coverage", lines.join("\n")))
}

/// `Decklists.lines(ids, card)`: each card once with its count, in the order it first appears, two printings of it as one (B1789).
pub fn lines<'a>(ids: &[CardId], card: impl Fn(CardId) -> Option<&'a Card>) -> Vec<Line> {
    card_identity::listed(ids, &card)
        .into_iter()
        .map(|(id, count)| Line { count, name: card(id).map_or_else(|| format!("#{}", id.0), |c| c.name.clone()) })
        .collect()
}

/// `Decklists.content(deck, deckName, card, profile, event)`: a card the pool does not know goes with the monsters.
pub fn content<'a>(
    deck: &Deck,
    deck_name: &str,
    card: impl Fn(CardId) -> Option<&'a Card>,
    profile: &PrepProfile,
    event: Option<&PrepEvent>,
) -> Content {
    let category = |id: &CardId| card(*id).map(Card::category);
    let of = |wanted: CardCategory| -> Vec<CardId> {
        deck.main.iter().copied().filter(|id| category(id) == Some(wanted)).collect()
    };
    let mut monsters = of(CardCategory::Monster);
    monsters.extend(deck.main.iter().filter(|id| matches!(category(id), None | Some(CardCategory::Other))));
    Content {
        player_name: profile.name.clone(),
        card_game_id: profile.card_game_id.clone(),
        country: profile.country.clone(),
        event_name: event.map(|e| e.name.clone()).unwrap_or_default(),
        event_date: event.map(|e| e.date.clone()).unwrap_or_default(),
        deck_name: deck_name.to_string(),
        monsters: lines(&monsters, &card),
        spells: lines(&of(CardCategory::Spell), &card),
        traps: lines(&of(CardCategory::Trap), &card),
        side: lines(&deck.side, &card),
        extra: lines(&deck.extra, &card),
    }
}

/// `Checklist.of(event)`: what to bring and do on the day, each with the id the event's `checked` keeps.
#[must_use]
pub fn checklist(event: &PrepEvent) -> Vec<(&'static str, &'static str)> {
    let mut out = Vec::new();
    if policy::decklist_required(event.tier) {
        out.push((
            "decklist",
            match event.decklist.as_str() {
                DECKLIST_NEURON => "Decklist registered in NEURON",
                DECKLIST_ONLINE => "Decklist submitted online",
                _ => "Decklist printed and filled in",
            },
        ));
    }
    out.push(("id", "Photo ID and your CARD GAME ID"));
    out.push(("deck", "The deck, matching the registered list"));
    if policy::sleeves_required(event.tier) {
        out.push(("sleeves", "Sleeves, identical across Main and Side, and spares"));
    }
    out.extend([
        ("dice", "A die, a coin and counters"),
        ("tokens", "Tokens, clearly labelled"),
        ("paper", "Pen and paper for Life Points"),
        ("errata", "Printouts of any errata you rely on"),
        ("food", "Water and something to eat between rounds"),
        ("checkin", "Checked in on time"),
    ]);
    out
}
