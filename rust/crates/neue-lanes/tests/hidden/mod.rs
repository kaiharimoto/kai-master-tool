//! What the tests of hidden cards share: whole duels, dealt again with the cards a seat never saw put the other way about.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use neue_core::duel::action::DuelAction;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelRecord};
use neue_core::duel::state::SEAT_UIDS;
use neue_core::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};
use neue_core::duel::view::DuelSight;
use neue_core::kotlin::random::Random;
use serde_json::Value;

/// Every passcode a card of its own name.
pub struct Named;

impl DuelCatalog for Named {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        let kind = [CardKind::Monster, CardKind::Spell, CardKind::Trap][usize::try_from(code % 3).ok()?];
        Some(DuelCardInfo { level: Some(1 + code % 9), ..DuelCardInfo::new(&format!("Card {code}"), kind) })
    }
}

/// The duels every lane that keeps a log keeps, each once.
pub fn logs() -> Vec<DuelRecord> {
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
pub fn ever_seen(g: &DuelGame, seat: i32) -> HashSet<i32> {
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
pub fn swapped(r: &DuelRecord, seen: &HashSet<i32>, random: &mut Random) -> Option<DuelRecord> {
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

/// A brief without how many Summons each seat has made, the second leak: "  North: 1 Normal, 2 Special (3 Summons) · …".
pub fn counted(said: &str) -> String {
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
