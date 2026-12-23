//! Hidden stays hidden: every word a seat is given comes through its own view. A duel's log is dealt again with the cards
//! a seat never saw put the other way about, at random and many times over, and at every moment of it the seat is told
//! the same table, moves, cue and playbook, byte for byte, and the app's own search is handed the same view.
//!
//! Kotlin leaks in three places, held in the lanes as it has them and left out here, each said where it is:
//!
//! 1. `Secrets` redacts a hidden card a player names, but not one the other seat happens to hide too, so a session that
//!    names its own hidden card learns of the other's. The words players put in the log are blanked.
//! 2. `DuelTally` counts a card put face-down in a Monster Zone from elsewhere by its hidden kind ([`counted`]).
//! 3. `Seen.cut` keeps a chain link's passcode where its card is still face-down, though the view hides it ([`cut`]).

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use neue_core::ai::playbook::playbook::{Kind, Play, Playbook};
use neue_core::duel::action::DuelAction;
use neue_core::duel::ai::brief;
use neue_core::duel::effects::fx_state::FxState;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelRecord};
use neue_core::duel::matches::match_prompt;
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::{MatchTable, Reaches};
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::seat_door::CueKind;
use neue_core::duel::search::seen::{self, Seen};
use neue_core::duel::state::SEAT_UIDS;
use neue_core::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};
use neue_core::duel::view::DuelSight;
use neue_core::json::Object;
use neue_core::kotlin::random::Random;
use neue_core::kotlinx::{self, Config};
use serde_json::Value;

/// Every passcode a card of its own name.
struct Named;

impl DuelCatalog for Named {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        let kind = [CardKind::Monster, CardKind::Spell, CardKind::Trap][usize::try_from(code % 3).ok()?];
        Some(DuelCardInfo { level: Some(1 + code % 9), ..DuelCardInfo::new(&format!("Card {code}"), kind) })
    }
}

/// The duels every lane that keeps a log keeps, each once.
fn logs() -> Vec<DuelRecord> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/parity");
    let mut texts: Vec<String> = Vec::new();
    for lane in ["duel-brief", "match-referee", "match-prompt", "match-table", "misplay-review"] {
        let text = fs::read_to_string(dir.join(format!("{lane}.json"))).expect("a fixture");
        let lane: Value = serde_json::from_str(&text).expect("a fixture");
        for case in lane["cases"].as_array().expect("cases") {
            let input = &case["input"];
            for record in [&input["record"], &input["game"]["record"]].into_iter().filter_map(Value::as_str) {
                if !texts.iter().any(|t| t == record) {
                    texts.push(record.to_string());
                }
            }
        }
    }
    texts.iter().filter_map(|t| DuelCodec::decode(t)).map(blanked).collect()
}

fn blanked(mut r: DuelRecord) -> DuelRecord {
    for e in &mut r.entries {
        match &mut e.action {
            DuelAction::Chat(c) => c.text = "words".into(),
            DuelAction::Note(n) => n.text = "words".into(),
            DuelAction::Lock(l) => l.text = "words".into(),
            DuelAction::ChainAdd(c) => c.note = "".into(),
            _ => {}
        }
    }
    r
}

/// The uids a seat has seen at any moment of a duel, or been shown for one.
fn ever_seen(g: &DuelGame, seat: i32) -> HashSet<i32> {
    let mut out = HashSet::new();
    for n in 0..=g.entries.len() {
        let s = g.state_at(n).expect("a log");
        out.extend(s.cards.values().filter(|c| c.token || DuelSight::sees(&s, c.uid, Some(seat))).map(|c| c.uid));
        if let Some(DuelAction::Reveal(r)) = g.entries.get(n).map(|e| &e.action)
            && r.to.is_none_or(|to| to == seat)
        {
            out.extend(&r.uids);
        }
    }
    out
}

/// The same log with every card the seat never saw dealt from those of its own Deck or Extra Deck at random; none where
/// there are not two to change places.
fn swapped(r: &DuelRecord, seen: &HashSet<i32>, random: &mut Random) -> Option<DuelRecord> {
    let mut out = r.clone();
    let mut changed = false;
    for (i, seat) in out.header.seats.iter_mut().enumerate() {
        let first = 1 + i32::try_from(i).expect("a seat") * SEAT_UIDS;
        let mains = seat.main.len();
        for (list, from) in [(&mut seat.main, 0), (&mut seat.extra, mains)] {
            let hidden: Vec<usize> = (0..list.len())
                .filter(|k| !seen.contains(&(first + i32::try_from(from + k).expect("a deck"))))
                .collect();
            let codes: Vec<i32> = hidden.iter().map(|k| list[*k]).collect();
            for (k, code) in hidden.iter().zip(random.shuffled(&codes)) {
                changed |= list[*k] != code;
                list[*k] = code;
            }
        }
    }
    changed.then_some(out)
}

fn book() -> Playbook {
    let mut book = Playbook::new("d");
    for (i, code) in (900_000_001..900_000_060).chain(900_000_300..900_000_330).enumerate() {
        let mut play = Play::new(&format!("p{i}"), Kind::Decision, &format!("When Card {code} is there"));
        (play.choice, play.cards) = ("wait".to_string(), vec![format!("Card {code}")]);
        book = book.with(&play);
    }
    book
}

/// Everything a seat is told at a moment of a duel.
fn told(g: &DuelGame, seat: i32, plays: &Playbook) -> Vec<String> {
    let plays = plays.clone();
    let reaches = Reaches { playbook: Box::new(move |_| Some(plays.clone())), ..Reaches::default() };
    let mut t = MatchTable::new(g.clone(), Rc::new(Named), MatchRules::default(), reaches);
    let mut out = Vec::new();
    let mut say =
        |said: Result<String, neue_core::duel::Thrown>| out.push(said.unwrap_or_else(|_| "threw".to_string()));
    for kind in [CueKind::Play, CueKind::Respond, CueKind::Resolve] {
        t.begin_cue(seat, Some(kind));
        say(match_prompt::cue(&t, seat, kind, 1, Some(0), None));
        say(t.brief(seat));
        say(t.tool(seat, "duel_moves", &Object::default()).map(|(said, _)| said));
    }
    say(Ok(t.for_position(seat)));
    out
}

/// A brief without how many Summons each seat has made, the second leak: "  North: 1 Normal, 2 Special (3 Summons) · …".
fn counted(said: &str) -> String {
    let line = |l: &str| match l.split_once(" Special (") {
        Some((head, rest)) if head.ends_with(|c: char| c.is_ascii_digit()) => {
            let name = head.split_once(": ").map_or(head, |(name, _)| name);
            let after = rest.split_once(')').map_or("", |(_, after)| after);
            format!("{name}: {}", after.trim_start_matches(" \u{b7} "))
        }
        _ => l.to_string(),
    };
    said.lines()
        .map(line)
        .filter(|l| !l.is_empty() && !l.ends_with(": ") && l != "This turn so far:")
        .collect::<Vec<_>>()
        .join("\n")
}

/// The engine's state a search is handed, but for the passcodes of its chain's links, the third leak.
fn cut(seen: &Seen) -> FxState {
    let mut fx = seen.fx.clone();
    let mut links = (*fx.links).clone();
    for l in &mut links {
        l.card = 0;
    }
    fx.links = links.into();
    fx
}

#[test]
fn a_seat_is_told_nothing_of_a_card_it_never_saw() {
    let plays = book();
    let (mut asked, mut dealt) = (0, 0);
    for (k, record) in logs().iter().enumerate() {
        let g = DuelGame::of(record).expect("a duel");
        for seat in [0, 1] {
            let seen = ever_seen(&g, seat);
            for round in 0..3 {
                let dice = i64::try_from(k * 100 + round).expect("a seed");
                let Some(other) = swapped(record, &seen, &mut Random::new(dice)) else { continue };
                let other = DuelGame::of(&other).expect("the same moves on other cards");
                dealt += 1;
                // Its last moment, and one drawn from within it.
                let within =
                    usize::try_from(Random::new(dice).next_int_until(i32::try_from(g.cursor + 1).expect("a log")));
                for n in [g.cursor, within.expect("a moment")] {
                    let at = |g: &DuelGame| DuelGame { cursor: n, state: g.state_at(n).expect("a log"), ..g.clone() };
                    let (one, two) = (told(&at(&g), seat, &plays), told(&at(&other), seat, &plays));
                    for (a, b) in one.iter().zip(&two) {
                        assert_eq!(counted(a), counted(b), "log {k}, seat {seat}, entry {n}");
                        asked += 1;
                    }
                }
            }
        }
    }
    assert!(dealt > 200 && asked > 4_000, "{dealt} logs dealt otherwise, {asked} answers");
}

#[test]
fn the_search_is_handed_nothing_of_a_card_its_seat_never_saw() {
    let kit = bench::kit();
    let mut dealt = 0;
    for (k, record) in logs().iter().enumerate() {
        let g = DuelGame::of(record).expect("a duel");
        for seat in [0, 1] {
            let ever = ever_seen(&g, seat);
            let Some(other) = swapped(record, &ever, &mut Random::new(i64::try_from(k).expect("a seed"))) else {
                continue;
            };
            let other = DuelGame::of(&other).expect("the same moves on other cards");
            let (one, two) = (Seen::of(&g, seat, &kit, brief::SELF), Seen::of(&other, seat, &kit, brief::SELF));
            let written = |s: &Seen| kotlinx::encode(s.view(), &Config::DEFAULT).expect("a view writes");
            assert_eq!(written(&one), written(&two), "log {k}, seat {seat}");
            assert_eq!(seen::fingerprint(one.view()), seen::fingerprint(two.view()));
            assert_eq!((one.seed, cut(&one)), (two.seed, cut(&two)), "log {k}, seat {seat}");
            assert_eq!(one.passes.len(), two.passes.len());
            dealt += 1;
        }
    }
    assert!(dealt > 80, "{dealt} logs dealt otherwise");
}
