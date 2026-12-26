//! The duel's table as it stands on the screen (R7.3c): the lanes `duel-layout`, `duel-frames`, `duel-focus`,
//! `duel-drop` and `duel-past`, in the shapes `ParityDuelTable.kt` wrote Kotlin's answers. A line asked is words with spaces between, and
//! so is an answer; a float is written as Kotlin writes it.

use std::rc::Rc;

use neue_core::duel::Thrown;
use neue_core::duel::action::Zone;
use neue_core::duel::drop::{self, DeckPart, DropSpot, Held};
use neue_core::duel::log::{DuelCodec, DuelRecord};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::replay::{past, replays};
use neue_core::duel::state::{DuelState, PileKind, ZoneKind};
use neue_core::duel::text::Eyes as Asker;
use neue_core::kotlin;
use neue_core::layout::duel_focus::{self, Dir, Eyes, FocusSlot, Shape};
use neue_core::layout::duel_frames::{self, CardFrame, Seen};
use neue_core::layout::duel_layout::{self, Asked, DuelLayout, DuelSpot};
use neue_core::layout::form_factor::FormFactor;
use neue_core::layout::slot::Slot;
use serde_json::{Value, json};

use crate::duel::{field, place_word, read, text, written};
use crate::duel_tables::{actions, actions_in, at_table, or, packed, pile, screaming, words};
use crate::duel_verbs::number;

/// A float as Kotlin's `Float.toString()` writes it.
fn w(x: f32) -> String {
    kotlin::float_to_string(x)
}

fn floats(list: &[f32]) -> String {
    list.iter().map(|x| w(*x)).collect::<Vec<_>>().join(" ")
}

fn float(word: &str) -> f32 {
    kotlin::to_float_or_null(word).unwrap_or_else(|| panic!("{word:?} is not a float"))
}

fn int(word: &str) -> i32 {
    word.parse().unwrap_or_else(|_| panic!("{word:?} is not an Int"))
}

fn joined<T>(list: impl IntoIterator<Item = T>, by: &str, say: impl Fn(T) -> String) -> String {
    list.into_iter().map(say).collect::<Vec<_>>().join(by)
}

fn rect_of(s: &Slot) -> String {
    floats(&[s.left, s.top, s.width, s.height])
}

fn rect(s: Option<Slot>) -> String {
    s.map_or_else(|| "-".to_string(), |s| rect_of(&s))
}

fn spot_word(s: Option<DuelSpot>) -> String {
    match s {
        None => "-".to_string(),
        Some(DuelSpot::Zone(z)) => place_word(Some(neue_core::duel::action::Place::Zone(z))),
        Some(DuelSpot::Pile(seat, kind)) => format!("pile {seat} {}", kind.serial_name()),
        Some(DuelSpot::Hand(seat)) => format!("hand {seat}"),
        Some(DuelSpot::Chain) => "chain".to_string(),
    }
}

fn zone_kind(name: &str) -> ZoneKind {
    *ZoneKind::ENTRIES.iter().find(|k| k.serial_name() == name).unwrap_or_else(|| panic!("no zone {name:?}"))
}

pub(crate) fn window(p: &[&str]) -> DuelLayout {
    let form = match p[3] {
        "DESK" => FormFactor::Desk,
        "TABLET" => FormFactor::Tablet,
        _ => FormFactor::Phone,
    };
    duel_layout::solve(&Asked {
        width: float(p[0]),
        height: float(p[1]),
        two_sided: p[2] == "true",
        form,
        bottom: int(p[4]),
        want_rails: p[5] == "true",
        column: p.get(6) == Some(&"true"),
        cut: duel_layout::HAND_CUT,
    })
}

// ---- duel-layout ----------------------------------------------------------------------------------------------------

fn points(l: &DuelLayout) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    for (_, s) in &l.spots {
        out.extend([
            (Slot::center_x(s), Slot::center_y(s)),
            (s.left, s.top),
            (s.right() + l.gap * 0.4, Slot::center_y(s)),
            (s.right() + l.gap * 0.5, s.bottom() + l.gap * 0.5),
            (Slot::center_x(s), s.top - l.gap * 0.45),
        ]);
    }
    for x in 0u8..=6 {
        out.extend((0u8..=6).map(|y| (l.width * f32::from(x) / 6.0, l.height * f32::from(y) / 6.0)));
    }
    out
}

fn solved(asked: &str) -> Value {
    let l = window(&asked.split(' ').collect::<Vec<_>>());
    let zone = |seat, kind, index| l.zone(Zone { seat, kind, index });
    let phase = |p: &duel_layout::PhaseBox| {
        let named = p.phase.map_or("null", neue_core::board::board_card::DuelPhase::serial_name);
        format!("{} {named} {}", screaming(&p.kind), rect_of(&p.slot))
    };
    let asked = [
        zone(1, ZoneKind::Emz, 1),
        zone(1, ZoneKind::Monster, 2),
        zone(0, ZoneKind::Spell, 5),
        l.pile(0, PileKind::Hand),
        l.pile(1, PileKind::Hand),
        l.pile(1, PileKind::Gy),
        l.get(DuelSpot::Chain),
    ];
    let rects = [l.score_of(0), l.score_of(1), Some(l.turn), Some(l.phases), Some(l.field), l.inspector, l.log];
    json!({
        "card": floats(&[l.width, l.height, l.card, l.card_height, l.gap, l.far_scale, l.hand_card, l.far_hand_card]),
        "flags": format!(
            "{} {} {} {} {} {} {} {} {} {} {}",
            l.log_in_inspector, l.drawers, l.far_hand_folded, l.bottom, l.two_sided, l.fits, l.phases_compact(),
            l.near(), l.far(), w(l.card_for(0)), w(l.card_for(1)),
        ),
        "rects": joined(rects, ";", rect),
        "spots": joined(&l.spots, ";", |(spot, s)| format!("{} {}", spot_word(Some(*spot)), rect_of(s))),
        "phases": joined(&l.phase_boxes(), ";", phase),
        "asked": joined(asked, ";", rect),
        "at": joined(points(&l), ";", |(x, y)| spot_word(l.spot_at(x, y))),
        "words": joined(l.spots.iter().map(|(_, s)| *s).chain([0, 1].into_iter().filter_map(|seat| l.score_of(seat))), ";", |s| {
            let (x, y) = (s.center_x(), s.center_y());
            let held = Slot { left: x - l.card * 0.25, top: y - l.card_height * 0.75, width: l.card, height: l.card_height };
            let at = |held, by| rect_of(&l.drop_words(&s, (90.0, 19.0), held, by));
            format!("{} {}", at(Some(held), (x, y)), at(None, (0.0, 0.0)))
        }),
        "over": format!("{};{}", screaming(&l.log_place()), joined([(300.0, 4.0), (f32::MAX, 4.0), (120.0, 30.0)], ";", |(wide, edge)| {
            let (left, wide) = l.over_table(wide, edge);
            format!("{} {}", w(left), w(wide))
        })),
    })
}

/// `duel-layout`.
pub fn duel_layout(input: &Value) -> Value {
    if text(input, "op") == "windows" {
        return words(input, "windows").iter().map(|w| solved(w)).collect();
    }
    let bands = words(input, "cards")
        .iter()
        .map(|c| {
            let c = float(c);
            floats(&[
                duel_layout::gap_for(c),
                duel_layout::score_for(c),
                duel_layout::score_height_for(c),
                duel_layout::turn_height_for(c),
            ])
        })
        .collect::<Vec<_>>();
    let caps = joined([FormFactor::Desk, FormFactor::Tablet, FormFactor::Phone], " ", |f| {
        format!("{} {}", screaming(&f), w(duel_layout::cap_for(f)))
    });
    let constants = [
        duel_layout::CARD_RATIO,
        duel_layout::MIN_CARD,
        duel_layout::CAP_DESK,
        duel_layout::CAP_TABLET,
        duel_layout::CAP_PHONE,
        duel_layout::INSPECTOR_MIN,
        duel_layout::INSPECTOR_MAX,
        duel_layout::LOG_MIN,
        duel_layout::LOG_MAX,
        duel_layout::FAR_SHRUNK,
        duel_layout::PHASE_MIN,
        duel_layout::PHASE_SPACING,
        duel_layout::PHASES_FULL,
        duel_layout::HAND_SCALE,
        duel_layout::HAND_CUT,
        duel_layout::DROP_WORDS,
        duel_layout::FINGER,
    ];
    json!({ "bands": bands, "caps": caps, "constants": floats(&constants) })
}

// ---- duel-frames ----------------------------------------------------------------------------------------------------

fn pile_at(word: &str) -> Option<(i32, PileKind)> {
    word.split_once('/').map(|(seat, kind)| (int(seat), pile(kind)))
}

fn seats(word: &str) -> Vec<i32> {
    if word == "-" { Vec::new() } else { word.split(',').map(int).collect() }
}

fn int_or(word: &str) -> Option<i32> {
    (word != "-").then(|| int(word))
}

fn framed(f: &CardFrame) -> String {
    format!(
        "{} {} {} {} {} {}",
        f.uid,
        floats(&[f.x, f.y, f.w, f.h, f.rotation]),
        screaming(&f.look),
        w(f.z),
        i32::from(f.shown),
        i32::from(f.in_strip),
    )
}

fn frames_asked(s: &DuelState, eyes: Asker<'_>, line: &Value) -> Result<Value, Thrown> {
    let p: Vec<&str> = line.as_str().expect("a line").split(' ').collect();
    let l = window(&p);
    let viewers = seats(p[6]);
    let seen = Seen {
        viewers: &viewers,
        strip: pile_at(p[7]),
        facing: p[8] == "true",
        strip_row: int(p[9]),
        secret: eyes.secret,
        viewer: int_or(p[10]),
        riffle: int_or(p[11]),
    };
    let f = duel_frames::of(s, &l, &seen)?;
    let hand = s.seat(eyes.seat)?.hand.clone();
    let mut over: Vec<(f32, f32)> = Vec::new();
    for c in f.iter().filter(|c| c.shown) {
        over.extend([
            (CardFrame::center_x(c), CardFrame::center_y(c)),
            (c.x + c.w * 0.1, c.y + c.h * 0.1),
            (CardFrame::center_x(c) + c.h * 0.49, CardFrame::center_y(c)),
            (c.x, c.y),
        ]);
    }
    for x in 0u8..=5 {
        over.extend((0u8..=5).map(|y| (l.width * f32::from(x) / 5.0, l.height * f32::from(y) / 5.0)));
    }
    let hit = |(x, y): (f32, f32)| duel_frames::hit(&f, x, y).map_or_else(|| "-".to_string(), |c| c.uid.to_string());
    let index = |i: u8| duel_frames::hand_index(&f, &hand, l.width * f32::from(i) / 20.0).to_string();
    Ok(json!({
        "cards": joined(&f, ";", framed),
        "hit": joined(over, " ", hit),
        "index": joined(0u8..=20, " ", index),
    }))
}

fn loose(input: &Value) -> Value {
    let counts: Vec<usize> = field(input, "counts")
        .as_array()
        .expect("counts")
        .iter()
        .map(|n| usize::try_from(number(n)).expect("a count"))
        .collect();
    let band: Vec<f32> = text(input, "band").split(' ').map(float).collect();
    let band = Slot { left: band[0], top: band[1], width: band[2], height: band[3] };
    let rects = |cells: &[Slot]| joined(cells, ";", rect_of);
    let strips: Vec<Value> = words(input, "windows")
        .iter()
        .map(|line| {
            let l = window(&line.split(' ').collect::<Vec<_>>());
            counts
                .iter()
                .map(|n| {
                    let g = duel_frames::strip_grid(*n, &l);
                    Value::from(format!(
                        "{} {} {} {} {} {};{};{};{}",
                        w(g.card),
                        g.per_row,
                        g.rows,
                        g.visible_rows,
                        w(g.row_step),
                        g.scrolls(),
                        rect_of(&g.area),
                        rect_of(&duel_frames::strip_band(&l, *n)),
                        rects(&g.cells),
                    ))
                })
                .collect()
        })
        .collect();
    let fans: Vec<String> =
        counts.iter().flat_map(|n| [40.0, 96.0, 104.0].map(|card| rects(&duel_frames::fan(*n, band, card)))).collect();
    let held: Vec<String> = words(input, "held")
        .iter()
        .map(|line| {
            let p: Vec<&str> = line.split(' ').collect();
            let at = int_or(p[1]).map(|i| usize::try_from(i).expect("a place"));
            let laid = duel_frames::held(p[0].parse().expect("a count"), band, 90.0, at, p[2] == "true");
            joined(&laid, ";", |(s, z)| format!("{} {}", rect_of(s), w(*z)))
        })
        .collect();
    let constants = [
        duel_frames::Z_MATERIAL,
        duel_frames::Z_FIELD,
        duel_frames::Z_PILE,
        duel_frames::Z_PILE_HIDDEN,
        duel_frames::Z_CHAIN,
        duel_frames::Z_HAND,
        duel_frames::Z_STRIP,
        duel_frames::STRIP_MIN,
        duel_frames::STRIP_SHOWN,
        duel_frames::STRIP_HEAD,
        duel_frames::OVERLAP,
        duel_frames::PART,
    ];
    json!({ "strips": strips, "fans": fans, "held": held, "constants": floats(&constants) })
}

/// `duel-frames`.
pub fn duel_frames(input: &Value) -> Value {
    if text(input, "op") == "loose" {
        return loose(input);
    }
    at_table(input, &|_, s, eyes, line| frames_asked(s, eyes, line))
}

// ---- duel-focus -----------------------------------------------------------------------------------------------------

fn slot_word(s: FocusSlot) -> String {
    match s {
        FocusSlot::Zone(z) => format!("zone/{}/{}/{}", z.seat, z.kind.serial_name(), z.index),
        FocusSlot::Pile(seat, kind) => format!("pile/{seat}/{}", kind.serial_name()),
        FocusSlot::HandCard(seat, index) => format!("hand/{seat}/{index}"),
        FocusSlot::PileCard(seat, kind, index) => format!("open/{seat}/{}/{index}", kind.serial_name()),
        FocusSlot::Link(index) => format!("link/{index}"),
    }
}

fn slot_or(s: Option<FocusSlot>) -> String {
    s.map_or_else(|| "-".to_string(), slot_word)
}

fn slot_of(word: &str) -> Option<FocusSlot> {
    let p: Vec<&str> = word.split('/').collect();
    Some(match p[0] {
        "-" => return None,
        "zone" => FocusSlot::Zone(Zone { seat: int(p[1]), kind: zone_kind(p[2]), index: int(p[3]) }),
        "pile" => FocusSlot::Pile(int(p[1]), pile(p[2])),
        "hand" => FocusSlot::HandCard(int(p[1]), int(p[2])),
        "open" => FocusSlot::PileCard(int(p[1]), pile(p[2]), int(p[3])),
        _ => FocusSlot::Link(int(p[1])),
    })
}

fn shape_of(p: &[&str]) -> Shape {
    Shape { two_sided: p[0] == "true", far_hand: p[1] == "true", far_scale: float(p[2]), strip_per_row: int(p[3]) }
}

fn every_slot(s: &DuelState) -> Result<Vec<Option<FocusSlot>>, Thrown> {
    let mut out = vec![None];
    let mut put = |slot| out.push(Some(slot));
    let below = |n: usize| 0..i32::try_from(n).expect("a count");
    for seat in [0, 1] {
        for kind in [ZoneKind::Monster, ZoneKind::Spell] {
            for i in 0..5 {
                put(duel_focus::zone(seat, kind, i));
            }
        }
        put(duel_focus::zone(seat, ZoneKind::Field, 0));
        for kind in PileKind::ENTRIES.iter().copied().filter(|k| *k != PileKind::Hand) {
            put(FocusSlot::Pile(seat, kind));
            for i in [-2, 0, 1, 3, 4, 7, 40] {
                put(FocusSlot::PileCard(seat, kind, i));
            }
        }
        let hand = below(s.seat(seat)?.hand.len());
        [-1].into_iter().chain(hand).chain([9]).for_each(|i| put(FocusSlot::HandCard(seat, i)));
    }
    put(duel_focus::zone(1, ZoneKind::Emz, 0));
    put(duel_focus::zone(1, ZoneKind::Emz, 1));
    put(duel_focus::zone(0, ZoneKind::Monster, 7));
    [-1].into_iter().chain(below(s.chain.len())).chain([12]).for_each(|i| put(FocusSlot::Link(i)));
    Ok(out)
}

fn walked(s: &DuelState, viewer: i32, shape: &Shape, sees: &Eyes<'_>) -> Result<Value, Thrown> {
    let said = |r: Result<FocusSlot, Thrown>| r.map_or_else(|_| "throws".to_string(), slot_word);
    let rows = joined(duel_focus::rows(s, viewer, shape)?, ";", |row| {
        joined(row, " ", |c| format!("{}@{}", slot_word(c.slot), w(c.column)))
    });
    let from = every_slot(s)?
        .into_iter()
        .map(|f| {
            let steps = joined([Dir::Up, Dir::Down, Dir::Left, Dir::Right], " ", |d| {
                said(duel_focus::step(f, d, s, viewer, shape))
            });
            let start = said(duel_focus::row_start(f, s, viewer, shape));
            let end = said(duel_focus::row_end(f, s, viewer, shape));
            let Some(slot) = f else { return format!("- {steps} {start} {end}") };
            let card = duel_focus::uid_at(s, slot, sees)
                .map_or_else(|_| "throws".to_string(), |uid| uid.map_or_else(|| "null".to_string(), |u| u.to_string()));
            format!(
                "{} {steps} {start} {end} {} {card} {}",
                slot_word(slot),
                said(duel_focus::settle(slot, s, viewer, shape)),
                duel_focus::label(slot, viewer),
            )
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "rows": rows,
        "cells": joined(duel_focus::cells(s, viewer, shape)?, " ", |c| c.row.to_string()),
        "home": slot_word(duel_focus::home(s, viewer)?),
        "from": from,
    }))
}

fn focus_asked(ask: &Value, s: &DuelState, eyes: Asker<'_>, line: &Value) -> Result<Value, Thrown> {
    let p: Vec<&str> = line.as_str().expect("a line").split(' ').collect();
    let looks = |viewers: &str, viewer: &str| (seats(viewers), int_or(viewer));
    if text(ask, "op") == "hands" {
        let (viewers, viewer) = looks(p[0], p[1]);
        let sees = Eyes { viewers: &viewers, secret: eyes.secret, viewer };
        let hand = |seat: i32| Ok(joined(Eyes::hand(&sees, s, seat)?, " ", |u| u.to_string()));
        return Ok(json!([hand(0)?, hand(1)?]));
    }
    let shape = shape_of(&p);
    let (viewers, viewer) = looks(p[4], p[5]);
    let sees = Eyes { viewers: &viewers, secret: eyes.secret, viewer };
    if text(ask, "op") == "walk" {
        return walked(s, eyes.seat, &shape, &sees);
    }
    let strip = pile_at(p[6]);
    let at = slot_of(p[7]);
    let followed = |uid: Option<i32>| duel_focus::follow(at, uid, s, eyes.seat, &shape, strip, &sees).map(slot_or);
    let mut out = Vec::new();
    for uid in s.cards.uids().iter().copied().chain([9_999]) {
        let stands = slot_or(duel_focus::slot_of(s, uid, strip, &sees)?);
        out.push(format!("{uid} {stands} {}", followed(Some(uid))?));
    }
    out.push(format!("none {}", followed(None)?));
    Ok(json!(out))
}

/// `duel-focus`.
pub fn duel_focus(input: &Value) -> Value {
    if text(input, "op") == "shape" {
        let piles: Vec<&str> = PileKind::ENTRIES.iter().map(|k| duel_focus::pile_word(*k)).collect();
        let shapes: Vec<String> = words(input, "windows")
            .iter()
            .flat_map(|line| {
                let l = window(&line.split(' ').collect::<Vec<_>>());
                [0, 6].map(|n| {
                    let s = Shape::of(&l, n);
                    format!("{} {} {} {}", s.two_sided, s.far_hand, w(s.far_scale), s.strip_per_row)
                })
            })
            .collect();
        return json!({ "piles": piles, "shapes": shapes });
    }
    at_table(input, &|ask, s, eyes, line| focus_asked(ask, s, eyes, line))
}

// ---- duel-drop ------------------------------------------------------------------------------------------------------

fn drop_of(word: &str) -> Option<DropSpot> {
    let p: Vec<&str> = word.split('/').collect();
    Some(match p[0] {
        "-" => return None,
        "zone" => DropSpot::Zone(Zone { seat: int(p[1]), kind: zone_kind(p[2]), index: int(p[3]) }),
        "pile" => {
            let part = [DeckPart::Top, DeckPart::Shuffle, DeckPart::Bottom].into_iter().find(|d| screaming(d) == p[3]);
            DropSpot::Pile(int(p[1]), pile(p[2]), part)
        }
        "hand" => DropSpot::Hand(int(p[1]), int(p[2])),
        "chain" => DropSpot::Chain,
        _ => DropSpot::Score(int(p[1])),
    })
}

fn dropped(s: &Rc<DuelState>, eyes: Asker<'_>, uid: i32, asked: &str) -> Result<Value, Thrown> {
    let p: Vec<&str> = asked.split(' ').collect();
    let held = Held { alt: p[1] == "true", shift: p[2] == "true", actor: int_or(p[3]), unseen: p.len() > 4 };
    let i = drop::intent(s, uid, drop_of(p[0]), eyes.catalog, held)?;
    Ok(if i.none() { json!(i.label) } else { json!({ "says": i.label, "do": actions(&i.actions) }) })
}

/// `duel-drop`.
pub fn duel_drop(input: &Value) -> Value {
    if text(input, "op") == "parts" {
        let parts: Vec<&str> = words(input, "at")
            .iter()
            .flat_map(|y| [DeckPart::at(float(y), 100.0).label(), DeckPart::at(float(y), 0.0).label()])
            .collect();
        let zones: Vec<String> =
            ZoneKind::ENTRIES.iter().map(|kind| drop::zone_words(&Zone { seat: 1, kind: *kind, index: 1 })).collect();
        return json!({ "parts": parts, "zones": zones, "none": drop::Intent::default().none() });
    }
    at_table(input, &|ask, s, eyes, line| {
        let uid = number(line);
        Ok(packed(words(ask, "over").iter().map(|asked| or(dropped(s, eyes, uid, asked))).collect()))
    })
}

// ---- duel-past ------------------------------------------------------------------------------------------------------

/// What is put into the log after `at` entries: stamped, whether it re-deals what came later, and the log from there on.
fn put_in(r: &DuelRecord, at: i32, by: Option<&Provenance>, asked: &Value) -> Value {
    let played = &r.entries[..usize::try_from(r.cursor).expect("a cursor")];
    let seat = field(asked, "seat").as_i64().map(|s| i32::try_from(s).expect("a seat"));
    let stamped = past::stamp(&r.header, played, at, &actions_in(field(asked, "actions")));
    let after = replays::insert(r, at, &stamped, seat, 77, by).map(|made| {
        let from = usize::try_from(at - 1).unwrap_or(0);
        let rest = made.entries.iter().skip(from).map(written);
        Value::Array(std::iter::once(json!(made.cursor.to_string())).chain(rest).collect())
    });
    json!({
        "stamped": actions(&stamped),
        "redeals": or(past::redeals(&r.header, played, at, &stamped, seat).map(|why| json!(why))),
        "after": or(after),
    })
}

/// `duel-past`.
pub fn duel_past(input: &Value) -> Value {
    let r = DuelCodec::decode(text(input, "record")).expect("a duel");
    let by: Option<Provenance> = Some(field(input, "by")).filter(|v| !v.is_null()).map(read);
    let list = field(input, "put").as_array().expect("moves");
    let at = field(input, "at").as_array().expect("places");
    at.iter()
        .map(number)
        .flat_map(|k| list.iter().map(move |a| (k, a)))
        .map(|(k, a)| put_in(&r, k, by.as_ref(), a))
        .collect()
}
