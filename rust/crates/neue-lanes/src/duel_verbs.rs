//! What a card can be told to do (R7.3a): the lanes `duel-verbs` and `duel-selection`, in the shapes `ParityDuelVerbs.kt`
//! wrote Kotlin's answers, asked on the tables `ParityTables.kt` lays.

use std::rc::Rc;

use neue_core::duel::Thrown;
use neue_core::duel::action::{DuelAction, Place, Zone};
use neue_core::duel::seats::DuelSeats;
use neue_core::duel::selection::{self, Plan};
use neue_core::duel::state::{DuelState, PileKind, ZoneKind};
use neue_core::duel::text::{Eyes, notation};
use neue_core::duel::verbs::{
    self, CachedCatalog, Cancels, CardKind, DuelCardInfo, DuelCatalog as _, DuelVerb, VerbResult, With,
};
use neue_core::duel::view::DuelSight;
use neue_core::model::card::Card;
use serde_json::{Map, Value, json};

use crate::duel::{field, int, place_word, text};
use crate::duel_tables::{actions, at_table, or, packed, screaming, words};
use crate::effects::card_in;

pub(crate) fn number(v: &Value) -> i32 {
    i32::try_from(v.as_i64().unwrap_or_else(|| panic!("no number: {v}"))).expect("an Int")
}

pub(crate) fn numbers(v: &Value) -> Vec<i32> {
    v.as_array().unwrap_or_else(|| panic!("no list: {v}")).iter().map(number).collect()
}

fn named(list: &[DuelVerb]) -> Value {
    json!(list.iter().map(|v| v.serial_name()).collect::<Vec<_>>())
}

fn verb_of(name: &str) -> DuelVerb {
    *DuelVerb::ENTRIES.iter().find(|v| v.serial_name() == name).unwrap_or_else(|| panic!("no verb {name:?}"))
}

// ---- duel-verbs -----------------------------------------------------------------------------------------------------

pub(crate) fn result_json(r: &VerbResult) -> Value {
    let mut out = Map::new();
    if !r.actions.is_empty() {
        out.insert("do".to_string(), actions(&r.actions));
    }
    if let Some(no) = &r.problem {
        out.insert("no".to_string(), json!(no));
    }
    for (key, yes) in [("host", r.needs_host), ("target", r.needs_target), ("cancelled", r.cancelled)] {
        if yes {
            out.insert(key.to_string(), json!(true));
        }
    }
    if !r.fx.is_empty() {
        out.insert("fx".to_string(), json!(r.fx.len()));
    }
    Value::Object(out)
}

/// The zone a word of `place_word`'s names, `zone 0 MONSTER 2`.
fn zone_of(word: &str) -> Zone {
    let parts: Vec<&str> = word.split(' ').collect();
    let kind = *ZoneKind::ENTRIES.iter().find(|k| k.serial_name() == parts[2]).expect("a zone's kind");
    Zone { seat: parts[1].parse().expect("a seat"), kind, index: parts[3].parse().expect("an index") }
}

/// Whether a card's face is shown: through no eyes in particular, each seat's and both, with one pile open or none.
fn faces(s: &DuelState, u: i32) -> String {
    let piles = (0..2).flat_map(|side| PileKind::ENTRIES.iter().map(move |kind| Some((side, *kind))));
    let of = |strip| {
        let eyes: [&[i32]; 4] = [&[], &[0], &[1], &[0, 1]];
        eyes.map(|eyes| if DuelSeats::shown(s, u, eyes, strip) { "1" } else { "0" }).concat()
    };
    std::iter::once(None).chain(piles).map(of).collect::<Vec<_>>().join(" ")
}

/// Whether a card lies in the Deck of nobody's eyes, each seat's and both.
fn own_decks(s: &DuelState, u: i32) -> String {
    let eyes: [&[i32]; 4] = [&[], &[0], &[1], &[0, 1]];
    eyes.map(|eyes| if DuelSeats::own_deck(s, u, eyes) { "1" } else { "0" }).concat()
}

fn made(s: &Rc<DuelState>, eyes: Eyes<'_>, uid: i32, verb: DuelVerb, with: &With<'_>) -> Result<Value, Thrown> {
    verbs::actions(s, eyes.seat, uid, verb, eyes.catalog, with, &mut Cancels).map(|r| result_json(&r))
}

fn verb_asked(ask: &Value, s: &Rc<DuelState>, eyes: Eyes<'_>, line: &Value) -> Result<Value, Thrown> {
    let (seat, catalog) = (eyes.seat, eyes.catalog);
    Ok(match text(ask, "op") {
        "offers" => {
            let u = number(line);
            let names = |list: Vec<DuelVerb>| list.iter().map(|v| v.serial_name()).collect::<Vec<_>>().join(" ");
            let zones = DuelVerb::ENTRIES
                .iter()
                .map(|v| verbs::zone_kind(s, seat, u, *v, catalog).map_or("-", ZoneKind::serial_name))
                .collect::<Vec<_>>();
            let to = [true, false].map(|shown| {
                let default = verbs::default_to(s, seat, u, catalog, shown).serial_name();
                format!("{default}: {}", names(verbs::offered_to(s, seat, u, catalog, None, shown, false)))
            });
            json!([
                verbs::default_verb(s, seat, u, catalog).serial_name(),
                names(verbs::offered(s, seat, u, catalog, None)),
                zones.join(" "),
                verbs::can_attack(s, seat, u).to_string(),
                s.card(u).map_or_else(|| "none".to_string(), |c| screaming(&verbs::kind_of(c, catalog))),
                verbs::field_zone(s.card(u).map(Rc::as_ref), catalog).unwrap_or("-"),
                to.join(" | "),
                names(verbs::offered_to(s, seat, u, catalog, None, false, true)),
            ])
        }
        "every" => {
            let all = DuelVerb::ENTRIES.iter().map(|v| or(made(s, eyes, number(line), *v, &With::default())));
            packed(all.collect())
        }
        "act" => {
            let with = With {
                zone: line.get("zone").and_then(Value::as_str).map(zone_of),
                host: line.get("host").map(number),
                direct: line.get("direct").is_some(),
                ..With::default()
            };
            made(s, eyes, int(line, "uid"), verb_of(text(line, "verb")), &with)?
        }
        "chain" => match number(line) {
            -1 => json!({
                "resolve": actions(&verbs::resolve(s, catalog, false)),
                "keep": actions(&verbs::resolve(s, catalog, true)),
                "all": or(verbs::resolve_all(s, catalog).map(|all| actions(&all))),
            }),
            n => result_json(&verbs::negate(s, seat, n, catalog)),
        },
        "free" => {
            let kind =
                *ZoneKind::ENTRIES.iter().find(|k| Some(k.serial_name()) == line.as_str()).expect("a zone's kind");
            let mut out = Vec::new();
            for emz in [false, true] {
                out.push(place_word(verbs::nearest_free(s, seat, kind, emz)?.map(Place::Zone)));
            }
            json!(out)
        }
        op => panic!("an ask this lane does not know: {op:?}"),
    })
}

fn info_el(i: &DuelCardInfo) -> Value {
    json!({
        "name": i.name, "kind": screaming(&i.kind), "pendulum": i.pendulum, "link": i.link, "sub": i.sub, "atk": i.atk,
        "def": i.def, "cost": i.hand_cost.map(PileKind::serial_name), "level": i.level, "xyz": i.xyz,
        "rating": i.link_rating, "attribute": i.attribute, "race": i.race, "type": i.type_line, "scale": i.scale,
        "leaves": i.leaves_on_resolve(),
    })
}

/// A card of the pool with its printed words.
fn pool_card(v: &Value) -> Card {
    Card { description: text(v, "text").to_string(), ..card_in(v) }
}

/// A pool of the names in `known`, from passcode 1, asked for each of `codes` in turn: the name it gives, and how often
/// its source was asked by then.
fn asked_once(known: Vec<String>, codes: &Value) -> Value {
    let cached = CachedCatalog::new(Box::new(move |c| {
        let name = usize::try_from(c - 1).ok().and_then(|i| known.get(i))?;
        Some(DuelCardInfo::new(name, CardKind::Monster))
    }));
    let one = |c: i32| {
        let name = cached.info(c).map(|i| i.name);
        json!([name, cached.asked()])
    };
    numbers(codes).into_iter().map(one).collect()
}

/// `duel-verbs`: what each kind of card is offered wherever it lies, what every verb of it comes to, and a chain resolved
/// and negated by hand; and what the pool says of a card.
pub fn duel_verbs(input: &Value) -> Value {
    if let Some(pool) = input.get("pool").and_then(Value::as_array) {
        return pool.iter().map(|c| info_el(&DuelCardInfo::of(&pool_card(c)))).collect();
    }
    if let Some(words) = input.get("words").and_then(Value::as_array) {
        let cost =
            |w: &Value| DuelCardInfo::hand_cost_of(w.as_str().expect("words")).map_or("-", PileKind::serial_name);
        return words.iter().map(cost).collect();
    }
    if let Some(codes) = input.get("asked") {
        return asked_once(words(input, "known"), codes);
    }
    at_table(input, &verb_asked)
}

// ---- duel-selection -------------------------------------------------------------------------------------------------

fn plan_json(p: &Plan) -> Value {
    let mut out = Map::new();
    if !p.actions.is_empty() {
        out.insert("do".to_string(), actions(&p.actions));
    }
    if !p.skipped.is_empty() {
        out.insert("skipped".to_string(), json!(p.skipped));
    }
    if p.needs_host {
        out.insert("host".to_string(), json!(true));
    }
    out.insert("ok".to_string(), json!(p.ok()));
    Value::Object(out)
}

fn selected(ask: &Value, s: &Rc<DuelState>, eyes: Eyes<'_>, line: &Value) -> Value {
    let (seat, catalog, secret) = (eyes.seat, eyes.catalog, eyes.secret);
    let sight = |u: i32| DuelSight::sees(s, u, Some(seat));
    let own = |u: i32| s.card(u).map_or(0, |c| c.controller);
    let (acting, yes, no) = (|_: i32| seat, |_: i32| true, |_: i32| false);
    let cards = || numbers(field(line, "cards"));
    match text(ask, "op") {
        "verbs" => {
            let u = cards();
            let mine = |c: i32| own(c) == seat;
            packed(vec![
                named(&selection::verbs(s, &u, catalog, &acting, &yes, &yes)),
                named(&selection::verbs(s, &u, catalog, &own, &yes, &yes)),
                named(&selection::verbs(s, &u, catalog, &acting, &mine, &sight)),
                named(&selection::verbs(s, &u, catalog, &acting, &yes, &sight)),
                named(&selection::verbs(s, &u, catalog, &acting, &yes, &no)),
            ])
        }
        "actions" => {
            let u = cards();
            let host = line.get("host").map(number);
            let others = [DuelVerb::Attack, DuelVerb::Move, DuelVerb::Default, DuelVerb::CounterDown];
            let mut out = Vec::new();
            for v in selection::MANY.iter().copied().chain(others) {
                let given = selection::actions(s, &u, v, catalog, seat, &acting, host, &yes);
                out.push(or(given.map(|p| plan_json(&p))));
                let seen = selection::actions(s, &u, v, catalog, seat, &own, None, &sight);
                out.push(or(seen.map(|p| plan_json(&p))));
            }
            packed(out)
        }
        "deck" => {
            let u = cards();
            let split = |sees: &dyn Fn(i32) -> bool| {
                let (fit, not) = selection::deckable(s, &u, catalog, sees);
                json!([fit, not])
            };
            let random =
                [selection::random_to_deck(s, seat, &u, false), selection::random_to_deck(s, 1 - seat, &u, true)]
                    .map(DuelAction::Pick);
            json!({
                "top": actions(&selection::to_deck(s, &u, false)),
                "bottom": actions(&selection::to_deck(s, &u, true)),
                "shuffled": actions(&selection::shuffled_in(s, &u)),
                "random": actions(&random),
                "sees": split(&yes),
                "sight": split(&sight),
                "blind": split(&no),
            })
        }
        "card" => {
            let u = number(line);
            let label = |sees: bool| {
                let l = selection::label(s, u, sees, catalog, seat, secret);
                json!([l.name, l.coord, l.named, l.to_string()])
            };
            let blind = selection::blind_verbs(s, u);
            let blind: Vec<DuelVerb> = DuelVerb::ENTRIES.iter().copied().filter(|v| blind.contains(v)).collect();
            let shown = |of: i32| notation::hand_order(s, of, seat, secret);
            json!([
                label(true),
                label(false),
                named(&blind),
                selection::row_of(s, u, &in_hand(s)),
                selection::row_of(s, u, &shown),
                faces(s, u),
                own_decks(s, u)
            ])
        }
        "range" => {
            let (was, to) = (cards(), int(line, "to"));
            let anchor = line.get("anchor").map(number);
            let shown = |of: i32| notation::hand_order(s, of, seat, secret);
            json!([
                selection::toggle(&was, to),
                selection::range(s, &was, anchor, to, &in_hand(s)),
                selection::range(s, &was, anchor, to, &shown),
            ])
        }
        op => panic!("an ask this lane does not know: {op:?}"),
    }
}

/// A hand in its own order, as `rowOf` reads it when it is told no other.
fn in_hand(s: &DuelState) -> impl Fn(i32) -> Vec<i32> + '_ {
    |seat| s.seat(seat).expect("one of the two seats").hand.to_vec()
}

/// `duel-selection`: several cards at once: what they are offered, what each verb comes to, and how they are said.
pub fn duel_selection(input: &Value) -> Value {
    if text(input, "op") == "table" {
        return at_table(input, &|ask, s, eyes, line| Ok(selected(ask, s, eyes, line)));
    }
    let orders: Vec<Vec<i32>> = field(input, "orders").as_array().expect("orders").iter().map(numbers).collect();
    let moves: Vec<Vec<i32>> = field(input, "moves").as_array().expect("moves").iter().map(numbers).collect();
    let after = |o: &Vec<i32>| moves.iter().map(|by| selection::reorder(o, by[0], by[1])).collect::<Vec<_>>();
    let ordered: Vec<DuelVerb> = DuelVerb::ENTRIES.iter().copied().filter(|v| selection::ORDERED.contains(v)).collect();
    json!({
        "many": named(selection::MANY),
        "ordered": named(&ordered),
        "heads": [selection::order_head(true), selection::order_head(false)],
        "moved": orders.iter().map(after).collect::<Vec<_>>(),
    })
}
