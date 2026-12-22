//! `core/duel/text/DuelAnswer.kt`: the table read aloud, a question answered in words through the asker's eyes only. A
//! card the viewer cannot see is "a face-down card", the other seat's hand is a count, and a Deck's order is no one's.
//!
//! Parity lane: `duel-preview`.

use crate::duel::Thrown;
use crate::duel::action::Place;
use crate::duel::battle::DuelBattle;
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::verbs::{CardKind, DuelCatalog, kind_of, name_of};
use crate::duel::view::DuelSight;
use crate::kotlin;

use super::command::{Query, QueryKind};
use super::{joined, notation, unended, words};

/// `answer(q, s, viewer, catalog, secret)`.
///
/// # Errors
/// Where the table holds no such seat.
pub fn answer(q: &Query, s: &DuelState, viewer: i32, catalog: &dyn DuelCatalog, secret: i64) -> Result<String, Thrown> {
    if q.theirs && s.solo {
        return Ok("There is no other player at this table.".to_string());
    }
    let seat = if q.theirs { 1 - viewer } else { viewer };
    let your = if q.theirs { "Their" } else { "Your" };
    let whose = if q.theirs { "o" } else { "" };
    let sees = |uid: i32| DuelSight::sees(s, uid, Some(viewer));
    let name = |uid: i32| {
        let c = s.card(uid).filter(|_| sees(uid));
        c.map_or_else(|| "a face-down card".to_string(), |c| name_of(catalog, c))
    };
    let pile = |what: &str, uids: &[i32], coord: &str| {
        if uids.is_empty() {
            return format!("{your} {what}: none.");
        }
        let cards: Vec<String> =
            uids.iter().enumerate().map(|(i, u)| format!("{coord}{} {}", i + 1, name(*u))).collect();
        format!("{your} {what} ({}): {}.", uids.len(), cards.join(", "))
    };
    let st = s.seat(seat)?;
    Ok(match q.kind {
        QueryKind::Hand if st.hand.is_empty() => format!("{your} hand is empty."),
        QueryKind::Hand if seat != viewer => format!("Their hand: {}.", count(st.hand.len(), "card")),
        QueryKind::Hand => pile("hand", &notation::hand_order(s, seat, viewer, secret), "h"),
        QueryKind::Field => field(s, seat, viewer, catalog, secret)?,
        QueryKind::Board if s.solo => field(s, viewer, viewer, catalog, secret)?,
        QueryKind::Board => {
            let mine = field(s, viewer, viewer, catalog, secret)?;
            format!("{mine} {}", field(s, 1 - viewer, viewer, catalog, secret)?)
        }
        QueryKind::Gy => pile("GY", &st.gy, &format!("{whose}gy")),
        QueryKind::Banished => pile("banished cards", &st.banished, &format!("{whose}ban")),
        QueryKind::Extra if seat == viewer => pile("Extra Deck", &st.extra, "ex"),
        QueryKind::Extra => {
            let shown: Vec<i32> = st.extra.iter().copied().filter(|u| sees(*u)).collect();
            let up = if shown.is_empty() {
                String::new()
            } else {
                format!(", face-up: {}", joined(&shown, ", ", |u| name(*u)))
            };
            format!("Their Extra Deck: {}{up}.", count(st.extra.len(), "card"))
        }
        QueryKind::Deck => format!("{your} Deck: {}.", count(st.deck.len(), "card")),
        QueryKind::Lp => {
            let mine = s.seat(viewer)?.lp;
            if s.solo {
                format!("{}: {mine} LP.", words::seat_name(s, viewer))
            } else {
                let other = 1 - viewer;
                format!("You: {mine} LP. {}: {} LP.", words::seat_name(s, other), s.seat(other)?.lp)
            }
        }
        QueryKind::Chain if s.chain.is_empty() => "There is no chain.".to_string(),
        QueryKind::Chain => {
            let link = |(i, l): (usize, &crate::duel::state::ChainLink)| {
                let what = match l.uid {
                    Some(uid) => name(uid),
                    None if kotlin::is_blank(&l.note) => "an effect".to_string(),
                    None => l.note.to_string(),
                };
                format!("{}. {what} ({})", i + 1, if l.seat == viewer { "yours" } else { "theirs" })
            };
            format!("The chain: {}.", s.chain.iter().enumerate().map(link).collect::<Vec<_>>().join(", "))
        }
        QueryKind::Turn => {
            let whose =
                if s.active == viewer { "your".to_string() } else { words::possessive(&words::seat_name(s, s.active)) };
            format!("Turn {}: {whose} {} Phase.", s.turn, s.phase.label())
        }
        QueryKind::Card => q.uid.map_or_else(|| "Which card?".to_string(), |u| card(s, u, viewer, catalog, secret)),
    })
}

/// `card(s, uid, viewer, catalog, secret)`: one card, as far as the viewer can see it: name, kind, ATK and DEF, position,
/// counters, materials.
#[must_use]
pub fn card(s: &DuelState, uid: i32, viewer: i32, catalog: &dyn DuelCatalog, secret: i64) -> String {
    let Some(c) = s.card(uid) else { return "That card has left the duel.".to_string() };
    let place = s.place_of(uid);
    let position = match place {
        Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz) => Some(if !c.face_up() {
            "face-down Defense Position"
        } else if c.defense() {
            "Defense Position"
        } else {
            "Attack Position"
        }),
        Some(Place::Zone(_)) if !c.face_up() => Some("Set"),
        _ => None,
    };
    let position = position.map(|p| format!("in {p}"));
    let at = notation::coord_of(s, uid, viewer, secret).map(|c| format!("{c}: ")).unwrap_or_default();
    if !DuelSight::sees(s, uid, Some(viewer)) {
        let position = position.map(|p| format!(" {p}")).unwrap_or_default();
        return format!("{at}a face-down card{position}.");
    }
    let info = catalog.info(c.code);
    let sort = |of: &str| match info.as_ref().and_then(|i| i.sub.as_deref()) {
        Some(sub) => format!("{sub} {of}"),
        None => of.to_string(),
    };
    let mut said = vec![name_of(catalog, c)];
    said.push(match kind_of(c, catalog) {
        CardKind::Monster => "Monster".to_string(),
        CardKind::ExtraMonster => "Extra Deck monster".to_string(),
        CardKind::Spell => sort("Spell"),
        CardKind::FieldSpell => "Field Spell".to_string(),
        CardKind::Trap => sort("Trap"),
        CardKind::Token => "Token".to_string(),
    });
    let atk = DuelBattle::atk(c, catalog).map(|n| format!("ATK {n}"));
    let def = DuelBattle::def(c, catalog).map(|n| format!("DEF {n}"));
    let stats: Vec<String> = atk.into_iter().chain(def).collect();
    if !stats.is_empty() {
        said.push(stats.join(" "));
    }
    said.extend(position);
    said.extend(c.counters.0.iter().map(|(k, n)| {
        let kind = if kotlin::is_blank(k) { "counter" } else { k.as_str() };
        format!("{n} {kind}{}", if *n == 1 { "" } else { "s" })
    }));
    if !c.under.is_empty() {
        let names =
            joined(&c.under, ", ", |u| s.card(*u).map_or_else(|| "a card".to_string(), |c| name_of(catalog, c)));
        said.push(format!("{}: {names}", count(c.under.len(), "material")));
    }
    if c.owner != viewer && matches!(place, Some(Place::Pile(p)) if p.kind != PileKind::Hand) {
        said.push("theirs".to_string());
    }
    format!("{at}{}.", said.join(", "))
}

fn field(s: &DuelState, seat: i32, viewer: i32, catalog: &dyn DuelCatalog, secret: i64) -> Result<String, Thrown> {
    let st = s.seat(seat)?;
    let mut cards: Vec<i32> = st.monsters.iter().flatten().copied().collect();
    cards.extend(s.emz.iter().flatten().filter(|u| s.card(**u).is_some_and(|c| c.controller == seat)));
    cards.extend(st.spells.iter().flatten());
    cards.extend(st.field);
    let whose = if seat == viewer { "Your" } else { "Their" };
    if cards.is_empty() {
        return Ok(format!("{whose} field is empty."));
    }
    let said = joined(&cards, "; ", |u| unended(&card(s, *u, viewer, catalog, secret), ".").to_string());
    Ok(format!("{whose} field: {said}."))
}

fn count(n: usize, noun: &str) -> String {
    if n == 1 { format!("1 {noun}") } else { format!("{n} {noun}s") }
}
