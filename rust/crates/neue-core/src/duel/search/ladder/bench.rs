//! `core/duel/search/ladder/Bench.kt`: the ladder's bench, decks whose every card is written (the reference cards), so
//! a rating measures the player and never the gaps in a library.
//!
//! Parity lanes: `search-ladder`, `search-ratings`.

use crate::duel::effects::fx_ref::{self as r};
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::sync::sha256;

use super::super::worlds::{Prior, Strategy};

/// `BenchDeck`: one of the ladder's decks, by passcode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchDeck {
    /// `id`.
    pub id: String,
    /// `name`.
    pub name: String,
    /// `main`.
    pub main: Vec<i32>,
    /// `extra`.
    pub extra: Vec<i32>,
}

fn deck(parts: &[(i32, usize)]) -> Vec<i32> {
    parts.iter().flat_map(|(code, n)| std::iter::repeat_n(*code, *n)).collect()
}

/// `Bench.decks`: a searcher's engine, big monsters with removal, and Rituals with a Fusion.
#[must_use]
pub fn decks() -> Vec<BenchDeck> {
    vec![
        BenchDeck {
            id: "scouts".to_string(),
            name: "Example Scouts".to_string(),
            main: deck(&[
                (r::SCOUT, 3),
                (r::BEACON, 3),
                (r::PAWN, 3),
                (r::KNIGHT, 3),
                (r::LAMP, 3),
                (r::WARDEN, 3),
                (r::ECHO, 2),
                (r::WARD, 3),
                (r::VEIL, 2),
                (r::CALL, 3),
                (r::RALLY, 2),
                (r::OATH, 3),
                (r::OFFERING, 2),
                (r::FLASH, 3),
                (r::SNARE, 2),
            ]),
            extra: deck(&[
                (r::BRIDGE, 2),
                (r::ARCH, 2),
                (r::SPIDER, 2),
                (r::PALADIN, 2),
                (r::REGENT, 2),
                (r::LORD, 2),
                (r::CHIMERA, 1),
            ]),
        },
        BenchDeck {
            id: "giants".to_string(),
            name: "Example Giants".to_string(),
            main: deck(&[
                (r::KNIGHT, 3),
                (r::COLOSSUS, 3),
                (r::PAWN, 3),
                (r::WARDEN, 3),
                (r::MANDATE, 3),
                (r::EMBER, 3),
                (r::SPRITE, 3),
                (r::TINKER, 2),
                (r::WARD, 2),
                (r::VEIL, 3),
                (r::PURGE, 2),
                (r::FLASH, 3),
                (r::CROSSROADS, 3),
                (r::SNARE, 2),
                (r::DENIAL, 2),
            ]),
            extra: deck(&[(r::PALADIN, 3), (r::REGENT, 3), (r::SPIDER, 2), (r::BRIDGE, 2)]),
        },
        BenchDeck {
            id: "rites".to_string(),
            name: "Example Rites".to_string(),
            main: deck(&[
                (r::ORACLE, 3),
                (r::RITE, 3),
                (r::SCOUT, 3),
                (r::LAMP, 3),
                (r::SWING, 3),
                (r::ECHO, 3),
                (r::PAWN, 3),
                (r::BEACON, 2),
                (r::WARD, 3),
                (r::VEIL, 2),
                (r::FUSION, 2),
                (r::MILL, 3),
                (r::SIEVE, 2),
                (r::FLASH, 2),
                (r::CROSSROADS, 3),
            ]),
            extra: deck(&[
                (r::CHIMERA, 3),
                (r::BRIDGE, 2),
                (r::ARCH, 2),
                (r::SPIDER, 2),
                (r::REGENT, 2),
                (r::PALADIN, 2),
            ]),
        },
    ]
}

/// `Bench.kit`: every reference script, trusted as written, over the reference cards.
#[must_use]
pub fn kit() -> GoldfishKit {
    let cards = r::cards();
    let scripts: Vec<_> = cards.iter().filter_map(|c| r::script_of(c.id.0)).collect();
    GoldfishKit::of(&scripts, &cards)
}

/// `Bench.coverage()`: the share of the bench's cards the engine plays.
#[must_use]
pub fn coverage(kit: &GoldfishKit) -> f64 {
    let mut all: Vec<i32> = Vec::new();
    for d in decks() {
        for c in d.main.iter().chain(d.extra.iter()) {
            if !all.contains(c) {
                all.push(*c);
            }
        }
    }
    if all.is_empty() {
        return 1.0;
    }
    let known = all.iter().filter(|c| kit.known(**c)).count();
    f64::from(u32::try_from(known).expect("a few")) / f64::from(u32::try_from(all.len()).expect("a few"))
}

/// `Bench.prior`: the bench's decks, each as likely, never which one it faces.
#[must_use]
pub fn prior() -> Prior {
    let decks = decks();
    let share = 1.0 / f64::from(u32::try_from(decks.len()).expect("three decks"));
    Prior::Field(decks.into_iter().map(|d| Strategy { share, lists: vec![d.main] }).collect())
}

/// `Bench.print`: the bench as it is, its decks and the hash of every script they play.
#[must_use]
pub fn print(kit: &GoldfishKit) -> String {
    let decks = decks();
    let mut codes: Vec<i32> = Vec::new();
    for d in &decks {
        for c in d.main.iter().chain(d.extra.iter()) {
            if !codes.contains(c) {
                codes.push(*c);
            }
        }
    }
    codes.sort_unstable();
    let join = |v: &[i32]| v.iter().map(ToString::to_string).collect::<Vec<_>>().join(",");
    let mut text =
        decks.iter().map(|d| format!("{}:{}|{}", d.id, join(&d.main), join(&d.extra))).collect::<Vec<_>>().join("\n");
    text.push('\n');
    text.push_str(
        &codes
            .iter()
            .map(|c| format!("{c}={}", kit.hash(*c).unwrap_or_else(|| "-".to_string())))
            .collect::<Vec<_>>()
            .join(","),
    );
    sha256::hex_text(&text)[..12].to_string()
}
