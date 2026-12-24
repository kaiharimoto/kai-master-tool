//! `core/duel/effects/goldfish/GoldfishTable.kt`'s `GoldfishHands`: hand k of a run dealt from its seed, the same on
//! every platform, and the duel it is played on.
//!
//! Parity lanes: `goldfish-run`, `mapper-run`.

use crate::duel::effects::fx_state::FxTable;
use crate::duel::log::{DuelGame, DuelHeader, SeatSetup};
use crate::duel::mapper::map_deal;
use crate::duel::rules::DuelRandom;

use super::kit::GoldfishKit;

/// `GoldfishHands.DEAL`: keyed dealing, every copy of the Main Deck placed by a key of its own.
pub const DEAL: i32 = 2;

/// `handSeed(seed, k)`: the duel's own dice for roll `k`, its first `Long`.
#[must_use]
pub fn hand_seed(seed: i64, k: i32) -> i64 {
    DuelRandom::for_roll(seed, k).next_long()
}

/// `order(main, seed, k, deal, keyAs)`: the Main Deck's order for hand `k`, top first; [`keyed`] for deal 2, else the
/// duel's riffle over `main` as listed.
#[must_use]
pub fn order(main: &[i32], seed: i64, k: i32, deal: i32, key_as: Option<&[i32]>) -> Vec<i32> {
    if deal >= 2 { keyed(main, seed, k, key_as) } else { DuelRandom::riffle(main, hand_seed(seed, k)) }
}

/// `keyed(main, seed, k, keyAs)`: `main`'s copies in the order of their keys for hand `k`. `key_as`, beside `main`
/// entry for entry, names the card each entry is keyed as; another length keys every entry as itself.
#[must_use]
pub fn keyed(main: &[i32], seed: i64, k: i32, key_as: Option<&[i32]>) -> Vec<i32> {
    let roll = hand_seed(seed, k);
    let names = key_as.filter(|n| n.len() == main.len()).unwrap_or(main);
    let mut copies: Vec<(i32, i32)> = Vec::new();
    let mut keys: Vec<(i64, i32, i32, i32)> = main
        .iter()
        .enumerate()
        .map(|(i, card)| {
            let name = names[i];
            let copy = if let Some(c) = copies.iter_mut().find(|(n, _)| *n == name) {
                c.1 += 1;
                c.1 - 1
            } else {
                copies.push((name, 1));
                0
            };
            (key(roll, name, copy), name, copy, *card)
        })
        .collect();
    keys.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    keys.into_iter().map(|k| k.3).collect()
}

/// A copy's key: `SplitMix64`'s finaliser over the roll, the card and the copy, in `Long` arithmetic that wraps.
fn key(roll: i64, card: i32, copy: i32) -> i64 {
    let ushr = |z: i64, n: u32| (z.cast_unsigned() >> n).cast_signed();
    let mut z = roll
        .wrapping_add(i64::from(card).wrapping_mul(-0x61c8_8646_80b5_83eb))
        .wrapping_add(i64::from(copy).wrapping_mul(0x632b_e59b_d9b4_e019));
    z = (z ^ ushr(z, 30)).wrapping_mul(-0x40a7_b892_e31b_1a47);
    z = (z ^ ushr(z, 27)).wrapping_mul(-0x6b2f_b644_ecce_ee15);
    z ^ ushr(z, 31)
}

/// `size(first)`: cards in the opening hand, five going first and six going second.
#[must_use]
pub fn size(first: bool) -> usize {
    if first { 5 } else { 6 }
}

/// `hand(main, seed, k, first, deal, keyAs)`: hand `k` as dealt, the top of [`order`].
#[must_use]
pub fn hand(main: &[i32], seed: i64, k: i32, first: bool, deal: i32, key_as: Option<&[i32]>) -> Vec<i32> {
    order(main, seed, k, deal, key_as).into_iter().take(size(first)).collect()
}

/// `game(main, extra, seed, k, first, name, deal)`: hand `k` dealt to a duel of one, in its Main Phase 1, the deal
/// itself never undone.
///
/// # Errors
///
/// A deal the table refuses, where Kotlin's `check` throws.
#[allow(clippy::too_many_arguments)] // A deal, each of its parts its own.
pub fn game(
    main: &[i32],
    extra: &[i32],
    seed: i64,
    k: i32,
    first: bool,
    name: &str,
    deal: i32,
    key_as: Option<&[i32]>,
) -> Result<DuelGame, String> {
    let header = DuelHeader {
        id: format!("goldfish-{seed}-{k}"),
        seed: hand_seed(seed, k),
        seats: vec![
            SeatSetup {
                name: name.to_string(),
                main: order(main, seed, k, deal, key_as),
                extra: extra.to_vec(),
                ..SeatSetup::default()
            },
            SeatSetup::default(),
        ],
        first: 0,
        solo: true,
        hand_size: 0,
        ..DuelHeader::default()
    };
    map_deal::deal(header, first, size(first).min(main.len()), None, "the goldfish's deal was refused")
}

/// `table(game, kit)`: the engine's view of a hand just dealt.
#[must_use]
pub fn table(game: &DuelGame, kit: &GoldfishKit) -> FxTable {
    map_deal::table_of(game, kit)
}
