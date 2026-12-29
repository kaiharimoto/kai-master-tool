//! R7.8a's lanes for petting Chessy, in the shapes `ParityPetting.kt` wrote Kotlin's answers: `chessy-amie`, `chessy-toys`,
//! `chessy-room` and `chessy-gifts`.
//!
//! A turn, a spin and a solid's corner went through `sin`, `cos` and `exp`: each is held within [`NEAR`], set before any of
//! these lanes ran.

use std::collections::BTreeSet;

use neue_core::ai::chessy::chessy_amie::{self, AmieParticles, AmieReaction, AmieZone, ChessyAmie};
use neue_core::ai::chessy::gifts::gift_body::{self, Chest, GiftBody};
use neue_core::ai::chessy::gifts::gift_catalog::{self, GiftCatalog, GiftItem, GiftKind};
use neue_core::ai::chessy::gifts::gift_collection::{self, GiftCollection, Progress};
use neue_core::ai::chessy::gifts::gift_meshes::{self, Mesh, Solid};
use neue_core::ai::chessy::gifts::gift_play::{self, GiftAt};
use neue_core::ai::chessy::toys::chessy_play::{self, PlayState};
use neue_core::ai::chessy::toys::pet_toys::{
    self, Catnip, Flakes, PetRoom, PetToys, Rope, ToyEvent, ToyHit, ToyKind, WindupMouse, Yarn,
};
use neue_core::duel::dice::math::{Quat, V3};
use neue_core::duel::rules::DuelRandom;
use neue_core::kotlin::{double_to_string as dec, float_to_string as flo};
use neue_core::kotlinx::{self, Config, Map};
use neue_core::model::card::{Attribute, BanStatus, Card, CardId};
use neue_core::stored::generated::AiPrefs;
use neue_parity::Within;
use serde_json::{Value, json};

use crate::chessy::held;
use crate::face::{bits, by_tens, float, floats, script};
use crate::input::text;
use crate::world_desk::{int, many, name, of, opt, or_null, real, sha, steps, words};

/// How near a double through `sin` and its kind must come: R4's bound.
const NEAR: Within = Within::CEILING;

pub(crate) fn near(x: f64) -> Value {
    neue_parity::near(x, NEAR)
}

fn nears(xs: &[f64]) -> Value {
    xs.iter().map(|x| near(*x)).collect()
}

fn turn(q: Quat, w: V3) -> Value {
    nears(&[q.w, q.x, q.y, q.z, w.x, w.y, w.z])
}

const STILL: V3 = V3 { x: 0.0, y: 0.0, z: 0.0 };

fn one(r: Option<AmieReaction>) -> String {
    let said = |r: AmieReaction| {
        let (face, line, seconds) = (name(&r.mood), held(&r.line), dec(r.seconds));
        format!("{face}|{line}|{seconds}|{}|{}|{}|{}", r.hearts, r.sparkles, r.ear, r.ring)
    };
    or_null(r.map(said))
}

const ZONES: [AmieZone; 9] = [
    AmieZone::Head,
    AmieZone::EarL,
    AmieZone::EarR,
    AmieZone::CheekL,
    AmieZone::CheekR,
    AmieZone::Chin,
    AmieZone::Bell,
    AmieZone::Face,
    AmieZone::None,
];

const HITS: [ToyHit; 12] = [
    ToyHit::Near,
    ToyHit::Bounce,
    ToyHit::Bit,
    ToyHit::Caught,
    ToyHit::Missed,
    ToyHit::Swish,
    ToyHit::Pounce,
    ToyHit::Land,
    ToyHit::Pour,
    ToyHit::Roll,
    ToyHit::Stored,
    ToyHit::Snuggle,
];

fn gift_of(id: &str) -> GiftItem {
    let race = Some("Spellcaster");
    let cards = vec![
        gift_catalog::card_item(900_000_001, "Pale {words} Conjurer", "Effect Monster", race, 0),
        gift_catalog::card_item(900_000_002, "Chessy's Pale Twin", "Normal Monster", None, 1),
    ];
    let blank = || GiftItem {
        id: id.to_string(),
        kind: GiftKind::Note,
        name: "A blank note".to_string(),
        description: String::new(),
        give: String::new(),
        weight: 1.0,
        passcode: 0,
        words: "Plain words".to_string(),
        tier: 0,
    };
    GiftCatalog::new(cards).by_id(id).cloned().unwrap_or_else(blank)
}

fn numbers_of_petting() -> Value {
    let amie = [
        chessy_amie::POKES.to_string(),
        dec(chessy_amie::POKE_WINDOW),
        dec(chessy_amie::HOLD),
        dec(chessy_amie::STROKE_GAP),
        chessy_amie::TURNS.to_string(),
        flo(chessy_amie::TRAVEL),
        dec(chessy_amie::ANSWER_EVERY),
        flo(chessy_amie::FOND),
        dec(chessy_amie::LONELY),
        dec(chessy_amie::SLEEPY),
        dec(chessy_amie::NIP_HIGH),
        dec(chessy_amie::NIP_BEAT),
        dec(chessy_amie::NIP_NAP),
        dec(chessy_amie::NIP_AGAIN),
        dec(chessy_amie::GIFT_AGAIN),
        flo(chessy_amie::GIFT_AFTER),
        flo(chessy_amie::PLAY_WARM),
        dec(chessy_amie::PLAY_EVERY),
        flo(chessy_amie::ADMIRE_WARM),
        dec(chessy_amie::ADMIRE_AGAIN),
    ];
    json!({
        "amie": amie.join(" "),
        "fit": format!("{} {}", floats(&chessy_amie::HEAD), floats(&[chessy_amie::SHEET_W, chessy_amie::SHEET_H, chessy_amie::HEAD_BELOW_DP])),
        "particles": format!("{} {}", flo(chessy_amie::LIFE), chessy_amie::MAX),
        "lines": chessy_amie::LINES
            .iter()
            .map(|(kind, lines)| format!("{kind} {} {}", lines.len(), held(&lines.join("\n"))))
            .collect::<Vec<_>>(),
    })
}

/// `chessy-amie`.
pub fn chessy_amie(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => numbers_of_petting(),
        "fit" => {
            let one = |w: &Vec<&str>| {
                let (width, height, head) = (float(w[0]), float(w[1]), w[2] == "1");
                let (x, y) = chessy_amie::to_sheet(width, height, head, float(w[3]), float(w[4]));
                format!("{} {}", floats(&chessy_amie::fit(width, height, head)), floats(&[x, y]))
            };
            steps(input, "asked").iter().map(one).collect()
        }
        "zones" => {
            let one = |w: &Vec<&str>| {
                let zone = chessy_amie::zone_at(float(w[0]), float(w[1]));
                ZONES.iter().position(|z| *z == zone).expect("a zone").to_string()
            };
            json!(steps(input, "at").iter().map(one).collect::<Vec<_>>().join(" "))
        }
        "particles" => {
            let mut p = AmieParticles::new(int(text(input, "seed")));
            let mut seen = Vec::new();
            for (i, w) in steps(input, "steps").iter().enumerate() {
                let any = if w[0] == "burst" {
                    p.burst(float(w[1]), float(w[2]), int(w[3]), int(w[4]), float(w[5]));
                    true
                } else {
                    p.step(float(w[1]))
                };
                let all = p.live().iter().map(|p| {
                    let rest = [p.vx, p.vy, p.size, p.phase, p.age, p.life(), p.alpha()];
                    format!("{} {} {}", floats(&[p.x, p.y]), p.heart, floats(&rest))
                });
                let all = all.collect::<Vec<_>>().join(";");
                let all = if i == 40 { all } else { sha(&all) };
                seen.push(format!("{any} {} {all}", p.live().len()));
            }
            json!(seen)
        }
        _ => amie_run(input),
    }
}

fn amie_run(input: &Value) -> Value {
    let mut a = ChessyAmie::new(int(text(input, "seed")));
    let mut at = 0.0;
    let mut seen = Vec::new();
    for w in steps(input, "steps") {
        match w[0] {
            "rested" | "bye" => {}
            "played" => at = real(w[1]),
            _ => at = real(w[w.len() - 1]),
        }
        let said = match w[0] {
            "greet" => one(Some(a.greet(at))),
            "bye" => one(Some(a.bye())),
            "tap" => one(a.tap(of(&ZONES, w[1]), at)),
            "stroke" => one(a.stroke(of(&ZONES, w[1]), float(w[2]), float(w[3]), at)),
            "hold" => one(a.hold(of(&ZONES, w[1]), at)),
            "idle" => one(a.idle(at)),
            "nip" => one(Some(a.nip(at))),
            "toy" => one(a.toy(opt(w[1]).map(|k| of(&ToyKind::ENTRIES, k)), of(&HITS, w[2]), at)),
            "admired" => one(a.admired(&gift_of(w[1]), at, w[2] == "true")),
            "make" => one(Some(a.make_gift(at))),
            "gave" => one(Some(a.gave(&gift_of(w[1]), at))),
            "played" => a.played(at, float(w[2])).to_string(),
            "due" => a.gift_due(at).to_string(),
            "snuggled" => one(a.snuggled(at)),
            "stored" => one(a.stored(at)),
            _ => {
                a.rested(real(w[1]));
                "-".to_string()
            }
        };
        let own = floats(&[a.fondness(), a.high(at), a.wobble(at)]);
        seen.push(format!("{said} {own} {}", dec(a.nip_refill(at))));
    }
    json!(seen)
}

fn laid(f: &Flakes) -> String {
    let one = |(i, x): (usize, &pet_toys::Flake)| {
        format!("{} {}", bits(&[x.x, x.y, x.vx, x.vy, x.turn, x.age, f.alpha(i)]), x.down)
    };
    f.all().iter().enumerate().map(one).collect::<Vec<_>>().join(";")
}

fn room_of(input: &Value) -> PetRoom {
    let v: Vec<f32> = words(input, "room").into_iter().map(float).collect();
    PetRoom {
        left: v[0],
        right: v[1],
        top: v[2],
        floor: v[3],
        head_rise: v[4],
        head_r: v[5],
        mouth_rise: v[6],
        half_w: v[7],
        reach: v[8],
        her_x: v[9],
        her_hop: 0.0,
        unit: v[10],
    }
}

fn numbers_of_toys(input: &Value) -> Value {
    let kind = |k: &ToyKind| format!("{}|{}", name(k), k.words().join("|"));
    let light = pet_toys::toy_light();
    let rests = GiftKind::ENTRIES.map(gift_body::rest_of).into_iter().chain([
        gift_body::box_rest(),
        gift_body::chest_rest(),
        gift_body::pose(33.0, -71.0, 140.0),
    ]);
    let bag = format!(
        "{} {most} {}",
        floats(&[
            pet_toys::POUR,
            pet_toys::SPILL,
            pet_toys::TIP_AFTER,
            pet_toys::FLOW,
            pet_toys::PER_BAG,
            pet_toys::REFILL
        ]),
        flo(pet_toys::MOUTH),
        most = pet_toys::MAX_FLAKES,
    );
    let her = {
        let first = floats(&[
            chessy_play::HOLD,
            chessy_play::STALK_FOR,
            chessy_play::POUNCE_UP,
            chessy_play::CROUCH,
            chessy_play::STRIKE,
            chessy_play::RECOVER,
            chessy_play::JUMP,
        ]);
        format!(
            "{first} {least} {}",
            floats(&[chessy_play::ROLL_FOR, chessy_play::ROLL_AGAIN, chessy_play::CATCH]),
            least = chessy_play::ROLL_MIN
        )
    };
    let gifts = format!(
        "{most} {}",
        floats(&[gift_play::MAKE, gift_play::FADE, gift_play::LID_LIFE, gift_play::BOX_SIZE, gift_body::SETTLE]),
        most = gift_play::MAX_OUT,
    );
    json!({
        "yarn": floats(&[pet_toys::GRAVITY, pet_toys::ROLL_DRAG, pet_toys::THROW_CAP]),
        "mouse": floats(&[pet_toys::RUN, pet_toys::WIND]),
        "catnip": bag,
        "flakes": floats(&[pet_toys::LIFE, pet_toys::FADE, pet_toys::FALL]),
        "sizes": floats(&[pet_toys::YARN_R, pet_toys::MOUSE_L, pet_toys::WAND_L, pet_toys::NIP_S]),
        "her": her,
        "gifts": gifts,
        "kinds": ToyKind::ENTRIES.iter().map(kind).collect::<Vec<_>>(),
        "shade": words(input, "lit").iter().map(|x| pet_toys::toy_shade(real(x)).to_string()).collect::<Vec<_>>(),
        "light": nears(&[light.x, light.y, light.z]),
        "rests": rests.map(|q| turn(q, STILL)).collect::<Vec<_>>(),
    })
}

/// Let go of a thing of this kind, thrown so.
#[allow(clippy::many_single_char_names)] // a place, a step and where it went
fn thrown(i: usize, w: &[&str], room: &PetRoom) -> Value {
    let mut random = DuelRandom::for_entry(i64::try_from(i).expect("a place"), 0);
    let (x, y) = (float(w[1]), float(w[2]));
    match w[0] {
        "0" => {
            let mut t = Yarn::new(50.0);
            t.held = true;
            t.release(x, y, room, &mut random);
            let is = format!("{} {} {} {}", floats(&[t.vx, t.vy]), t.held, t.moving(), t.on_floor(room));
            let was = turn(t.q, t.w);
            t.kick(x / 9.0, y / 9.0, &mut random);
            let at = t.anchor();
            json!({ "is": is, "turn": was, "bitten": turn(t.q, t.w), "at": nears(&[at.x, at.y, at.z]) })
        }
        "1" => {
            let mut t = WindupMouse::new(120.0);
            t.held = true;
            t.release(x, y, room);
            let is = format!("{} {} {}", floats(&[t.vx, t.vy, t.facing]), t.moving(), flo(t.height()));
            let was = turn(t.upright(), t.w);
            t.bounce(room, &mut random);
            json!({ "is": is, "turn": was, "bitten": floats(&[t.vx, t.vy]), "at": turn(t.q, t.w) })
        }
        _ => {
            let kind = GiftKind::ENTRIES[i % 5];
            let mut t = GiftBody::new(None, Solid::Gift(kind), 130.0, gift_body::rest_of(kind));
            t.held = true;
            t.place(300.0, 400.0);
            t.release(x, y, room, &mut random);
            let (low, high, wide) = (t.lowest(), t.highest(), t.half_width());
            let hits = [
                t.moving(),
                t.on_floor(room),
                t.hit(300.0, 400.0),
                t.hit(300.0 + wide * 1.1, 400.0),
                t.hit(300.0, 400.0 + low + 9.0),
                t.hit(300.0, 400.0 + high - 9.0),
                t.hit(300.0, 400.0 + high - 11.0),
            ];
            let is = format!("{} {}", floats(&[t.vx, t.vy, low, high, wide]), hits.map(|h| h.to_string()).join(" "));
            json!({ "is": is, "turn": turn(t.q, t.w) })
        }
    }
}

fn patch(p: Option<(f32, i32)>, say: impl Fn(String, i32) -> String) -> String {
    or_null(p.map(|(x, n)| say(flo(x), n)))
}

/// `chessy-toys`.
pub fn chessy_toys(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => numbers_of_toys(input),
        "room" => {
            let r = PetRoom::default();
            let own =
                [r.left, r.right, r.top, r.floor, r.head_rise, r.head_r, r.mouth_rise, r.half_w, r.reach, r.her_x];
            let more = [r.her_hop, r.middle(), r.head_y(), r.middle(), r.mouth_y(), r.unit, r.middle()];
            json!(format!("{} {}", floats(&own), floats(&more)))
        }
        "flakes" => {
            let room = room_of(input);
            let mut random = DuelRandom::for_entry(i64::from(int(text(input, "seed"))), 0);
            let mut f = Flakes::new(text(input, "most").parse().expect("a count"));
            let mut seen = Vec::new();
            for (i, w) in steps(input, "steps").iter().enumerate() {
                let v = |k: usize| float(w[k]);
                match w[0] {
                    "add" => {
                        for k in 0..int(w[5]) {
                            let k = f32::from(i16::try_from(k).expect("a few"));
                            f.add(v(1) + k, v(2), v(3), v(4), &mut random);
                        }
                    }
                    "kick" => f.kick(v(1), v(2), v(3), &room, &mut random),
                    _ => (0..int(w[2])).for_each(|_| f.step(v(1), &room, &mut random)),
                }
                let all = laid(&f);
                let all = if i == 70 { all } else { sha(&all) };
                let thick = patch(f.patch(&room), |x, n| format!("{x} {n}"));
                seen.push(format!("{} {} {thick} {all}", f.falling(), f.lying()));
            }
            json!(seen)
        }
        "thrown" => {
            let room = room_of(input);
            steps(input, "asked").iter().enumerate().map(|(i, w)| thrown(i, w, &room)).collect()
        }
        "sprinkle" => {
            let room = room_of(input);
            let one = |(i, w): (usize, &Vec<&str>)| {
                let mut c = Catnip::new(80.0);
                c.fill = float(w[1]);
                c.x = float(w[2]);
                c.y = 300.0;
                let mut random = DuelRandom::for_entry(i64::try_from(i).expect("a place"), 0);
                let n = c.sprinkle(c.x, 200.0, int(w[0]), &room, &mut random);
                let (mx, my) = c.mouth();
                let own = format!("{n} {} {} {}", flo(c.fill), laid(&c.flakes), floats(&[c.angle(), mx, my]));
                let thick = patch(c.patch(&room), |x, n| format!("({x}, {n})"));
                format!("{own} {} {} {thick}", c.over(&room), c.moving())
            };
            steps(input, "asked").iter().enumerate().map(one).collect()
        }
        _ => {
            let room = room_of(input);
            let none = Chest::default().over(0.0, 800.0, &room);
            let mut chest = Chest::default();
            (chest.x, chest.w, chest.h) = (800.0, 100.0, 200.0);
            let over = |w: &Vec<&str>| chest.over(float(w[0]), float(w[1]), &room).to_string();
            [none.to_string()].into_iter().chain(steps(input, "asked").iter().map(over)).collect()
        }
    }
}

fn events(xs: &[ToyEvent]) -> String {
    let one = |e: &ToyEvent| {
        let kind = or_null(e.kind.map(|k| name(&k)));
        format!("{kind}/{}/{}/{}/{}", name(&e.hit), flo(e.x), flo(e.y), flo(e.strength))
    };
    xs.iter().map(one).collect::<Vec<_>>().join(",")
}

fn gone(b: Option<&GiftBody>) -> String {
    let one = |b: &GiftBody| {
        let id = or_null(b.item.as_ref().map(|i| &i.id));
        let own = floats(&[b.size, b.x, b.y, b.vx, b.vy]);
        format!("{id} {own} {} {} {}", b.held, flo(b.age()), b.moving())
    };
    or_null(b.map(one))
}

fn strung(r: &Rope) -> String {
    format!("{} {}", bits(r.x()), bits(r.y()))
}

/// A pair as Kotlin prints one.
fn pair((x, y): (f32, f32)) -> String {
    format!("({}, {})", flo(x), flo(y))
}

/// All of it; each flake only when `whole`.
#[allow(clippy::many_single_char_names)] // each toy by its letter, as Kotlin
fn state(t: &PetToys, whole: bool) -> String {
    let (y, m, w, c, g, her, room) = (&t.yarn, &t.mouse, &t.wand, &t.catnip, &t.gifts, &t.her, &t.room);
    let yarn = format!(
        "{} {} {} {} {} {}",
        floats(&[y.x, y.y, y.vx, y.vy]),
        y.held,
        y.out,
        y.moving(),
        y.on_floor(room),
        strung(&y.strand)
    );
    let mouse = format!(
        "{} {} {} {} {} {}",
        floats(&[m.x, m.y, m.vx, m.vy, m.facing]),
        m.held,
        m.out,
        floats(&[m.wound, m.key, m.hop]),
        m.moving(),
        strung(&m.tail)
    );
    let (ex, ey) = w.end();
    let wand = format!(
        "{} {} {} {} {}",
        floats(&[w.hx, w.hy]),
        w.held,
        floats(&[ex, ey, w.speed()]),
        pair(w.tip(room)),
        strung(&w.string)
    );
    let (mx, my) = c.mouth();
    let catnip = format!(
        "{} {} {} {} {} {}",
        floats(&[c.x, c.y]),
        c.held,
        floats(&[c.angle(), c.fill, mx, my]),
        c.over(room),
        c.moving(),
        if whole { laid(&c.flakes) } else { c.flakes.all().len().to_string() }
    );
    let gifts = format!(
        "{} {} {} {} {} {} {} {} {}",
        g.out().iter().map(|b| gone(Some(b))).collect::<Vec<_>>().join("+"),
        gone(g.made_box()),
        gone(g.lid()),
        gone(g.opened()),
        g.making(),
        flo(g.made()),
        g.moving(),
        flo(g.chest.drawer()),
        g.chest.moving()
    );
    let (spin, sink) = her.rolled();
    let own = format!(
        "{} {} {} {} {} {} {} {} {}",
        floats(&[her.x(), her.hop()]),
        floats(&her.pose()),
        her.mouth_open(),
        floats(&[spin, sink]),
        name(&her.state()),
        or_null(her.target().map(|k| name(&k))),
        flo(her.goal()),
        her.rubbing(),
        her.moving()
    );
    let watched = format!("{} {} {}", floats(&[room.her_x, room.her_hop]), or_null(t.focus().map(pair)), t.moving());
    [yarn, mouse, wand, catnip, gifts, own, watched].join("|")
}

fn turns(t: &PetToys) -> Value {
    let g = &t.gifts;
    let bodies = g.out().iter().chain(g.made_box()).chain(g.lid()).chain(g.opened());
    let own = [turn(t.yarn.q, t.yarn.w), turn(t.mouse.q, t.mouse.w)];
    own.into_iter().chain(bodies.map(|b| turn(b.q, b.w))).collect()
}

/// What the hand has hold of. A gift is its place among those out, which nothing changes while it is held here.
#[derive(Clone, Copy, PartialEq)]
enum Hand {
    Nothing,
    Toy(ToyKind),
    Gift(usize),
}

const STATES: [PlayState; 9] = [
    PlayState::Sit,
    PlayState::Walk,
    PlayState::Stalk,
    PlayState::Pounce,
    PlayState::Lunge,
    PlayState::Amused,
    PlayState::Silly,
    PlayState::Roll,
    PlayState::Snuggle,
];

struct Visit {
    toys: PetToys,
    hand: Hand,
    /// What a hand's own doing made happen, apart from a step's.
    extra: Vec<ToyEvent>,
}

impl Visit {
    fn take(&mut self, what: &str, x: f32, y: f32) {
        let t = &mut self.toys;
        let kind = of(&ToyKind::ENTRIES, &what.to_uppercase());
        match kind {
            ToyKind::Yarn => {
                t.yarn.out = true;
                t.yarn.place(x, y);
                t.yarn.held = true;
            }
            ToyKind::Mouse => {
                t.mouse.out = true;
                t.mouse.place(x, y);
                t.mouse.held = true;
            }
            ToyKind::Feather => t.wand.take(x, y, &t.room),
            ToyKind::Catnip => (t.catnip.x, t.catnip.y, t.catnip.held) = (x, y, true),
        }
        self.hand = Hand::Toy(kind);
    }

    /// Takes hold of the gift at that place among those out.
    fn hold(&mut self, at: usize) {
        if let Some(g) = self.toys.gifts.out_mut(at) {
            g.held = true;
            self.hand = Hand::Gift(at);
        }
    }

    fn moved(&mut self, x: f32, y: f32) {
        let t = &mut self.toys;
        match self.hand {
            Hand::Toy(ToyKind::Yarn) => (t.yarn.x, t.yarn.y) = (x, y),
            Hand::Toy(ToyKind::Mouse) => (t.mouse.x, t.mouse.y) = (x, y),
            Hand::Toy(ToyKind::Feather) => (t.wand.hx, t.wand.hy) = (x, y),
            Hand::Toy(ToyKind::Catnip) => (t.catnip.x, t.catnip.y) = (x, y),
            Hand::Gift(at) => {
                let g = t.gifts.out_mut(at).expect("the gift in the hand");
                (g.x, g.y) = (x, y);
            }
            Hand::Nothing => t.her.snuggle(x),
        }
    }

    fn drop(&mut self, x: f32, y: f32) -> String {
        let PetToys { room, random, yarn, mouse, wand, catnip, gifts, .. } = &mut self.toys;
        let mut said = String::new();
        match self.hand {
            Hand::Toy(ToyKind::Yarn) => yarn.release(x, y, room, random),
            Hand::Toy(ToyKind::Mouse) => mouse.release(x, y, room),
            Hand::Toy(ToyKind::Feather) => wand.held = false,
            Hand::Toy(ToyKind::Catnip) => catnip.held = false,
            Hand::Gift(at) => said = gifts.release(at, (x, y), room, random, &mut self.extra).to_string(),
            Hand::Nothing => {}
        }
        self.hand = Hand::Nothing;
        said
    }

    fn did(&mut self, w: &[&str]) -> String {
        let v = |k: usize| float(w[k]);
        let t = &mut self.toys;
        match w[0] {
            "chest" => (t.gifts.chest.x, t.gifts.chest.w, t.gifts.chest.h) = (v(1), v(2), v(3)),
            "take" => self.take(w[1], v(2), v(3)),
            "press" => {
                let at = t.gifts.at(v(1), v(2));
                let said = gone(match at {
                    Some(GiftAt::Out(i)) => t.gifts.out().get(i),
                    Some(GiftAt::Box) => t.gifts.made_box(),
                    None => None,
                });
                if let Some(GiftAt::Out(i)) = at {
                    self.hold(i);
                }
                return said;
            }
            "make" => t.gifts.make(v(1), &t.room),
            "open" => {
                return t.gifts.open(&gift_of(w[1]), &t.room, &mut t.random, &mut self.extra).to_string();
            }
            "out" => {
                t.gifts.take_out(&gift_of(w[1]), &t.room, &mut t.random, &mut self.extra);
                let newest = t.gifts.out().iter().rposition(|g| g.age() == 0.0 && !g.held);
                if let Some(at) = newest {
                    self.hold(at);
                }
            }
            "throw" => t.gifts.take_out(&gift_of(w[1]), &t.room, &mut t.random, &mut self.extra),
            "hand" => self.moved(v(1), v(2)),
            "drop" => return self.drop(v(1), v(2)),
            "wind" => {
                t.mouse.out = true;
                t.mouse.wind(v(1));
            }
            "pinch" => {
                let from = t.room.floor - 100.0;
                return t.catnip.sprinkle(v(1), from, int(w[2]), &t.room, &mut t.random).to_string();
            }
            "snuggle" => {
                self.hand = Hand::Nothing;
                t.her.snuggle(v(1));
            }
            "unsnuggle" => t.her.unsnuggle(),
            "silly" => t.her.silly = v(1),
            "touched" => t.her.touched(),
            "away" => match w[1] {
                "yarn" => t.yarn.out = false,
                _ => t.mouse.out = false,
            },
            "spin" => {
                let by = V3 { x: 0.0, y: 0.0, z: w[2].parse().expect("a turn") };
                match w[1] {
                    "yarn" => (t.yarn.vx, t.yarn.vy, t.yarn.w) = (0.0, 0.0, by),
                    "mouse" => (t.mouse.vx, t.mouse.vy, t.mouse.w) = (0.0, 0.0, by),
                    _ => {
                        for at in 0..t.gifts.out().len() {
                            let g = t.gifts.out_mut(at).expect("a gift");
                            (g.vx, g.vy, g.w) = (0.0, 0.0, by);
                        }
                    }
                }
            }
            _ => return events(&t.step(v(1))),
        }
        String::new()
    }
}

/// `chessy-room`.
pub fn chessy_room(input: &Value) -> Value {
    let mut toys = PetToys::new(room_of(input), int(text(input, "seed")));
    toys.scale(float(text(input, "scale")));
    let mut visit = Visit { toys, hand: Hand::Nothing, extra: Vec::new() };
    let todo = script(input, "steps");
    let (mut seen, mut whole, mut near_turns) = (Vec::new(), Vec::new(), Vec::new());
    for (i, w) in todo.iter().enumerate() {
        visit.extra.clear();
        let said = visit.did(w);
        if i % 150 == 149 || i == todo.len() - 1 {
            near_turns.push(turns(&visit.toys));
        }
        let now = state(&visit.toys, i % 10 == 0 || i == todo.len() - 1);
        seen.push(format!("{said} {} {} {now}", events(&visit.extra), name(&visit.toys.her.state())));
        if i % 520 == 100 {
            whole.push(now);
        }
    }
    json!({ "seen": by_tens(&seen), "whole": whole, "turns": near_turns, "states": STATES.iter().map(name).collect::<Vec<_>>() })
}

fn item(i: &GiftItem) -> String {
    let said = held(&[i.name.as_str(), &i.description, &i.give, &i.words].join(" "));
    format!("{}|{}|{}|{}|{}|{said}", i.id, name(&i.kind), dec(i.weight), i.passcode, i.tier)
}

pub(crate) fn blank_card() -> Card {
    Card {
        id: CardId(0),
        name: String::new(),
        type_name: String::new(),
        frame_type: String::new(),
        description: String::new(),
        race: None,
        attribute: Attribute::from_api(None),
        atk: None,
        def: None,
        level: None,
        link_value: None,
        link_markers: Vec::new(),
        pendulum_scale: None,
        archetype: None,
        image_url: None,
        image_url_small: None,
        tcg_ban_status: BanStatus::from_api(None),
        ocg_ban_status: BanStatus::from_api(None),
        alternate_ids: Vec::new(),
        konami_id: None,
        tcg_date: None,
        ocg_date: None,
        formats: Vec::new(),
        genesys_points: None,
        absent_from: BTreeSet::new(),
    }
}

fn pool_of(input: &Value) -> Vec<Card> {
    let card = |w: &Vec<&str>| Card {
        id: CardId(int(w[0])),
        name: w[1].to_string(),
        type_name: w[4].to_string(),
        frame_type: "link".to_string(),
        description: String::new(),
        race: opt(w[3]).map(str::to_string),
        archetype: opt(w[2]).map(str::to_string),
        ..blank_card()
    };
    steps(input, "pool").iter().map(card).collect()
}

fn progress(p: &Progress) -> String {
    let kinds = p.per_kind.iter().map(|(k, (have, of))| format!("{}=({have}, {of})", name(k)));
    let kinds = kinds.collect::<Vec<_>>().join(", ");
    format!("{} {} {{{kinds}}} {} {}", p.have, p.of, p.received, flo(p.share()))
}

/// A map as Kotlin prints one.
fn counted(m: &Map<String, i32>) -> String {
    format!("{{{}}}", m.0.iter().map(|(k, n)| format!("{k}={n}")).collect::<Vec<_>>().join(", "))
}

const PARTS: [&str; 11] = [
    "Chessy Cat",
    "Dormouse",
    "White Rabbit",
    "March Hare",
    "White Binder",
    "Red Ransom",
    "Hearts Crypter",
    "Underground",
    "<C>",
    "nothing",
    "Chessy Cap",
];

fn kept(text: &str) -> Value {
    let lenient = Config { ignore_unknown_keys: true, ..Config::DEFAULT };
    let Ok(prefs) = kotlinx::decode::<AiPrefs>(text, &lenient) else { return json!("threw") };
    let c = GiftCollection { counts: gift_collection::sanitised(&prefs.chessy_gifts) };
    let more = c.record("heart").record("later");
    let none: AiPrefs = kotlinx::constant("{}");
    let written = kotlinx::encode(&AiPrefs { chessy_gifts: more.counts.clone(), ..none }, &Config::DEFAULT);
    let owned = ["heart", "", "photo", "none"].map(|id| format!("{} {}", c.owned(id), c.times(id)));
    json!({
        "safe": counted(&c.counts),
        "more": counted(&more.counts),
        "owned": owned,
        "progress": progress(&c.progress(&GiftCatalog::new(Vec::new()))),
        "written": written.expect("it writes"),
    })
}

fn points(vs: impl IntoIterator<Item = V3>) -> Value {
    vs.into_iter().flat_map(|v| [near(v.x), near(v.y), near(v.z)]).collect()
}

fn solid(input: &Value) -> Value {
    let which = match text(input, "solid") {
        "BOX" => Solid::Box,
        "CHEST" => Solid::Chest,
        kind => Solid::Gift(of(&GiftKind::ENTRIES, kind)),
    };
    let model = gift_meshes::model(which);
    let part: &Mesh = model.parts()[text(input, "part").parse::<usize>().expect("a part")];
    let faces = part.faces();
    let face =
        |f: &gift_meshes::Face| format!("{} {} {}", many(&f.idx), name(&f.mat), or_null(f.tex.map(|t| name(&t))));
    let some = faces.iter().enumerate().filter(|(k, _)| k % 7 == 0 || faces.len() < 30);
    json!({
        "points": points(part.points().iter().copied()),
        "faces": faces.iter().map(face).collect::<Vec<_>>(),
        "corners": points(part.corners()),
        "volume": near(part.volume()),
        "normals": points(some.flat_map(|(_, f)| [part.normal(f), part.centroid(f)])),
        "all": points(*model.corners()),
    })
}

/// `chessy-gifts`.
pub fn chessy_gifts(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => {
            let c = GiftCatalog::new(Vec::new());
            let kind =
                |k: GiftKind| format!("{}|{}|{}|{}", name(&k), k.title(), dec(k.weight()), flo(gift_meshes::size(k)));
            let ids = [
                "heart",
                "photo",
                "cupcake",
                "note:petting",
                "note:forever",
                "note:nothing",
                "card:900000001",
                "card:900000002",
                "",
            ];
            json!({
                "UNOWNED": dec(gift_catalog::UNOWNED),
                "none of nothing": flo(Progress { have: 0, of: 0, per_kind: Vec::new(), received: 0 }.share()),
                "TIER_WEIGHT": gift_catalog::TIER_WEIGHT.map(dec),
                "TIER_NAME": gift_catalog::TIER_NAME,
                "kinds": GiftKind::ENTRIES.map(kind),
                "all": c.all().iter().map(item).collect::<Vec<_>>(),
                "byId": ids.map(|id| or_null(c.by_id(id).map(|i| &i.id))),
            })
        }
        "cards" => {
            let made = gift_catalog::cards(&pool_of(input));
            let said = made.iter().map(item).collect::<Vec<_>>();
            let all = GiftCatalog::new(made).all().iter().map(|i| i.id.clone()).collect::<Vec<_>>();
            json!({ "cards": said, "all": all })
        }
        "line" => {
            let one = |w: &Vec<&str>| {
                let (part, k) = (PARTS[w[0].parse::<usize>().expect("a part")], w[1].parse().expect("a place"));
                let line = gift_catalog::card_line(&format!("A pale {part} of tests"), k);
                let weight = gift_catalog::card_item(1, &format!("A pale {part}"), "Spell", None, k).weight;
                format!("{} {}", held(&line), dec(weight))
            };
            steps(input, "asked").iter().map(one).collect()
        }
        "roll" => {
            let catalog = GiftCatalog::new(gift_catalog::cards(&pool_of(input)));
            let mut random = DuelRandom::for_entry(i64::from(int(text(input, "seed"))), 0);
            let mut kept = GiftCollection::default();
            let mut seen = Vec::new();
            for _ in 0..int(text(input, "rolls")) {
                let g = catalog.roll(&mut random, |id| kept.owned(id));
                kept = kept.record(&g.id);
                let p = kept.progress(&catalog);
                let kinds = many(p.per_kind.iter().map(|(_, (have, of))| format!("({have}, {of})")));
                let share = flo(p.share());
                seen.push(format!("{} {} {} {} {} {share} {kinds}", g.id, kept.times(&g.id), p.have, p.of, p.received));
            }
            seen.push(counted(&kept.counts));
            json!(seen)
        }
        "kept" => kept(text(input, "text")),
        "solid" => solid(input),
        _ => {
            let one = |n: &&str| {
                let outline = gift_meshes::heart_outline(n.parse().expect("a count"));
                outline.into_iter().flat_map(|(x, y)| [near(x), near(y)]).collect::<Value>()
            };
            words(input, "n").iter().map(one).collect()
        }
    }
}
