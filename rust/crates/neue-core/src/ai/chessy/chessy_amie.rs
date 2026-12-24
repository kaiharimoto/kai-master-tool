//! `core/ai/chessy/ChessyAmie.kt`: petting her: how she is fitted to a canvas, where a hand lands on her, what she does when
//! touched, tickled, held, left alone, played with or given catnip, her gifts' words, and the hearts and sparkles that
//! rise. Time is seconds on any clock, and lines never repeat back to back.
//!
//! Parity lane: `chessy-amie`.

use std::f64::consts::PI;

use super::gifts::gift_catalog::{GiftItem, GiftKind};
use super::toys::pet_toys::{ToyHit, ToyKind};
use crate::ai::avatar::expression::Expression;
use crate::kotlin::floats::{at_least, at_most, coerce, cos, double_to_int, min, narrow, sign, sin};
use crate::kotlin::random::Random;

/// `ChessyFit.HEAD`: her head on the sheet, ears to the tips of her hair and the bell under her chin: left, top, right,
/// bottom.
pub const HEAD: [f32; 4] = [17.0, 80.0, 1262.0, 1660.0];
/// The sheet's width.
pub const SHEET_W: f32 = 1320.0;
/// Its height.
pub const SHEET_H: f32 = 1740.0;
/// Below this many dp she is drawn as her head alone.
pub const HEAD_BELOW_DP: f32 = 150.0;

/// `ChessyFit.of`: scale and offset (screen = offset + sheet × scale) for a `w` x `h` canvas: s, ox, oy.
#[must_use]
pub fn fit(w: f32, h: f32, head: bool) -> [f32; 3] {
    let [l0, t0, r0, b0] = if head { HEAD } else { [0.0, 0.0, SHEET_W, SHEET_H] };
    let (bw, bh) = (r0 - l0, b0 - t0);
    let s = min(w / bw, h / bh);
    [s, (w - bw * s) / 2.0 - l0 * s, (h - bh * s) / 2.0 - t0 * s]
}

/// `ChessyFit.toSheet`: the sheet point under canvas point (`x`, `y`).
#[must_use]
pub fn to_sheet(w: f32, h: f32, head: bool, x: f32, y: f32) -> (f32, f32) {
    let [s, ox, oy] = fit(w, h, head);
    ((x - ox) / s, (y - oy) / s)
}

/// `AmieZone`: where a hand lands on her.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum AmieZone {
    Head,
    EarL,
    EarR,
    CheekL,
    CheekR,
    Chin,
    Bell,
    Face,
    None,
}

/// `AmieZones.at`: the zone at sheet point (`x`, `y`): ears above her hair, the bell under her chin, cheeks either side of
/// her nose.
#[must_use]
pub fn zone_at(x: f32, y: f32) -> AmieZone {
    let within = |l: f32, r: f32, t: f32, b: f32| (l..=r).contains(&x) && (t..=b).contains(&y);
    if within(60.0, 560.0, 80.0, 640.0) && y < 760.0 - (x - 60.0) * 0.55 {
        AmieZone::EarL
    } else if within(760.0, 1250.0, 80.0, 640.0) && y < 760.0 - (1250.0 - x) * 0.55 {
        AmieZone::EarR
    } else if within(489.0, 770.0, 1336.0, 1615.0) {
        AmieZone::Bell
    } else if within(500.0, 760.0, 1240.0, 1336.0) {
        AmieZone::Chin
    } else if within(290.0, 520.0, 1010.0, 1240.0) {
        AmieZone::CheekL
    } else if within(740.0, 980.0, 1010.0, 1240.0) {
        AmieZone::CheekR
    } else if within(250.0, 1010.0, 820.0, 1336.0) {
        AmieZone::Face
    } else if within(40.0, 1280.0, 300.0, 830.0) {
        AmieZone::Head
    } else {
        AmieZone::None
    }
}

/// `AmieReaction`: what she does when touched: a face worn `seconds`, a line with its kaomoji, how many foil hearts and
/// sparkles rise, an ear that twitches (-1 left, 1 right) and whether her bell rings.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct AmieReaction {
    pub mood: Expression,
    pub line: String,
    pub seconds: f64,
    pub hearts: i32,
    pub sparkles: i32,
    pub ear: i32,
    pub ring: bool,
}

impl AmieReaction {
    fn new(mood: Expression, line: impl Into<String>, seconds: f64) -> Self {
        Self { mood, line: line.into(), seconds, hearts: 0, sparkles: 0, ear: 0, ring: false }
    }

    fn rising(self, hearts: i32, sparkles: i32) -> Self {
        Self { hearts, sparkles, ..self }
    }

    fn ear(self, ear: i32) -> Self {
        Self { ear, ..self }
    }

    fn rings(self) -> Self {
        Self { ring: true, ..self }
    }
}

/// `ChessyAmie`: see the file.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct ChessyAmie {
    random: Random,
    last: Vec<(&'static str, &'static str)>,
    taps: Vec<f64>,
    sulking: bool,
    last_answer: f64,
    last_touch: f64,
    lonely: bool,
    asleep: bool,
    travel: f32,
    turns: i32,
    last_sign: f32,
    last_stroke: f64,
    fondness: f32,
    nip_at: f64,
    nip_beat: f64,
    napped: bool,
    gift_at: f64,
    stored_quiet: i32,
    admired_id: String,
    admired_at: f64,
    play_at: f64,
}

impl ChessyAmie {
    /// `ChessyAmie(seed)`.
    #[must_use]
    pub fn new(seed: i32) -> Self {
        Self {
            random: Random::new(i64::from(seed)),
            last: Vec::new(),
            taps: Vec::new(),
            sulking: false,
            last_answer: -100.0,
            last_touch: 0.0,
            lonely: false,
            asleep: false,
            travel: 0.0,
            turns: 0,
            last_sign: 0.0,
            last_stroke: -100.0,
            fondness: 0.0,
            nip_at: -1000.0,
            nip_beat: 0.0,
            napped: true,
            gift_at: -1000.0,
            stored_quiet: 0,
            admired_id: String::new(),
            admired_at: -1000.0,
            play_at: -1000.0,
        }
    }

    /// `fondness`: how fond of you she has grown this visit, 0 to 1.
    #[must_use]
    pub fn fondness(&self) -> f32 {
        self.fondness
    }

    /// `rested`: the app rested `seconds`: it was no time she was left alone, so every moment she keeps moves on by it.
    pub fn rested(&mut self, seconds: f64) {
        if seconds <= 0.0 {
            return;
        }
        for t in &mut self.taps {
            *t += seconds;
        }
        for t in [
            &mut self.last_answer,
            &mut self.last_touch,
            &mut self.last_stroke,
            &mut self.nip_at,
            &mut self.nip_beat,
            &mut self.gift_at,
            &mut self.admired_at,
            &mut self.play_at,
        ] {
            *t += seconds;
        }
    }

    /// `greet`.
    pub fn greet(&mut self, now: f64) -> AmieReaction {
        self.last_touch = now;
        AmieReaction::new(Expression::Found, self.pick("greet"), 3.0).rising(2, 8)
    }

    /// `bye`.
    pub fn bye(&mut self) -> AmieReaction {
        AmieReaction::new(Expression::Wink, self.pick("bye"), 3.0).rising(1, 0)
    }

    /// `tap`: a tap on `zone`.
    pub fn tap(&mut self, zone: AmieZone, now: f64) -> Option<AmieReaction> {
        if zone == AmieZone::None {
            return None;
        }
        self.touch(now);
        self.taps.retain(|t| now - t <= POKE_WINDOW);
        self.taps.push(now);
        self.last_answer = now;
        if self.taps.len() >= POKES {
            self.taps.clear();
            self.sulking = true;
            self.fondness = at_least(self.fondness - 0.15, 0.0);
            return Some(AmieReaction::new(Expression::Angry, self.pick("sulk"), 3.0));
        }
        if self.sulking {
            return Some(AmieReaction::new(Expression::Sad, self.pick("still-sulking"), 2.4));
        }
        Some(match zone {
            AmieZone::EarL => AmieReaction::new(Expression::Shy, self.pick("ear"), 2.6).rising(0, 2).ear(-1),
            AmieZone::EarR => AmieReaction::new(Expression::Shy, self.pick("ear"), 2.6).rising(0, 2).ear(1),
            AmieZone::CheekL | AmieZone::CheekR => {
                AmieReaction::new(Expression::Oops, self.pick("cheek"), 2.4).rising(0, 1)
            }
            AmieZone::Bell => AmieReaction::new(Expression::Wink, self.pick("bell"), 2.4).rising(0, 5).rings(),
            AmieZone::Chin => AmieReaction::new(Expression::Delighted, self.pick("tickle"), 2.4).rising(1, 2),
            AmieZone::Head => AmieReaction::new(Expression::Waiting, self.pick("head-tap"), 2.2),
            AmieZone::Face | AmieZone::None => {
                AmieReaction::new(Expression::Listening, self.pick("face"), 2.2).rising(0, 1)
            }
        })
    }

    /// `stroke`: the hand moved `dx`, `dy` (dp) over `zone`, pressed or hovering: back and forth enough, it is a pet, a
    /// tickle or a rub. None until it is, or while the last answer is still being said.
    pub fn stroke(&mut self, zone: AmieZone, dx: f32, dy: f32, now: f64) -> Option<AmieReaction> {
        if zone == AmieZone::None {
            return None;
        }
        self.touch(now);
        if now - self.last_stroke > STROKE_GAP {
            self.travel = 0.0;
            self.turns = 0;
            self.last_sign = 0.0;
        }
        self.last_stroke = now;
        let along = if dx.abs() >= dy.abs() { dx } else { dy };
        self.travel += dx.abs() + dy.abs();
        let s = sign(along);
        if s != 0.0 && self.last_sign != 0.0 && s != self.last_sign {
            self.turns += 1;
        }
        if s != 0.0 {
            self.last_sign = s;
        }
        if self.turns < TURNS || self.travel < TRAVEL || now - self.last_answer < ANSWER_EVERY {
            return None;
        }
        self.turns = 0;
        self.travel = 0.0;
        self.last_answer = now;
        if self.sulking {
            self.sulking = false;
            return Some(AmieReaction::new(Expression::Shy, self.pick("forgive"), 2.8).rising(2, 0));
        }
        Some(match zone {
            AmieZone::Chin => {
                self.warm(0.06);
                AmieReaction::new(Expression::Delighted, self.pick("tickle"), 2.4).rising(2, 3)
            }
            AmieZone::CheekL | AmieZone::CheekR => {
                self.warm(0.05);
                AmieReaction::new(Expression::Shy, self.pick("rub"), 2.4).rising(2, 0)
            }
            AmieZone::EarL => AmieReaction::new(Expression::Shy, self.pick("ear"), 2.4).rising(1, 0).ear(-1),
            AmieZone::EarR => AmieReaction::new(Expression::Shy, self.pick("ear"), 2.4).rising(1, 0).ear(1),
            AmieZone::Bell => AmieReaction::new(Expression::Wink, self.pick("bell"), 2.2).rising(0, 4).rings(),
            _ => {
                self.warm(0.08);
                if self.fondness >= FOND {
                    AmieReaction::new(Expression::Love, self.pick("adore"), 3.0).rising(5, 3)
                } else {
                    AmieReaction::new(Expression::Delighted, self.pick("pet"), 2.6).rising(3, 0)
                }
            }
        })
    }

    /// `hold`: a hand held still on `zone` past [`HOLD`]: a hug.
    pub fn hold(&mut self, zone: AmieZone, now: f64) -> Option<AmieReaction> {
        if zone == AmieZone::None {
            return None;
        }
        self.touch(now);
        self.warm(0.1);
        self.sulking = false;
        self.last_answer = now;
        Some(AmieReaction::new(Expression::Love, self.pick("hug"), 3.0).rising(4, 0))
    }

    /// `idle`: nothing touched her for a while: she wonders where you went, then dozes. None when there is nothing to say.
    pub fn idle(&mut self, now: f64) -> Option<AmieReaction> {
        // catnip has her: silly every few seconds while it lasts, then a nap
        let since = now - self.nip_at;
        if (0.0..=NIP_HIGH).contains(&since) {
            if now - self.nip_beat < NIP_BEAT {
                return None;
            }
            self.nip_beat = now;
            let beat = usize::try_from(double_to_int(since / NIP_BEAT)).unwrap_or_default();
            let mood = NIP_MOODS[beat % NIP_MOODS.len()];
            let line = self.pick("nip-high");
            let ear = self.either_ear();
            let ring = self.random.next_float() < 0.4;
            self.last_answer = now;
            return Some(AmieReaction { ear, ring, ..AmieReaction::new(mood, line, NIP_BEAT).rising(2, 6) });
        }
        if !self.napped && since > NIP_HIGH {
            self.napped = true;
            self.last_touch = now;
            self.last_answer = now;
            return Some(AmieReaction::new(Expression::Sleeping, self.pick("nip-nap"), NIP_NAP));
        }
        let quiet = now - self.last_touch;
        if !self.asleep && quiet >= SLEEPY {
            self.asleep = true;
            self.last_answer = now;
            return Some(AmieReaction::new(Expression::Sleeping, self.pick("sleepy"), 30.0));
        }
        if !self.lonely && quiet >= LONELY {
            self.lonely = true;
            self.last_answer = now;
            return Some(AmieReaction::new(Expression::Waiting, self.pick("lonely"), 3.0));
        }
        None
    }

    /// `toy`: what she did with a toy, or a toy did, that she answers; none for what is only a sound, while catnip has her,
    /// or while her last words are still being said (a miss).
    pub fn toy(&mut self, kind: Option<ToyKind>, hit: ToyHit, now: f64) -> Option<AmieReaction> {
        // what she does with a toy warms her, catnip or not
        match hit {
            ToyHit::Bit => self.warm(if kind == Some(ToyKind::Feather) { 0.03 } else { 0.04 }),
            ToyHit::Caught => self.warm(0.06),
            ToyHit::Pounce => self.warm(0.02),
            _ => {}
        }
        if self.high(now) > 0.0 {
            return None;
        }
        match hit {
            ToyHit::Near | ToyHit::Missed => {
                if now - self.last_answer < ANSWER_EVERY * 1.5 {
                    return None;
                }
            }
            ToyHit::Bit | ToyHit::Caught => {}
            _ => return None,
        }
        self.touch(now);
        self.sulking = false;
        self.last_answer = now;
        let mouse = kind == Some(ToyKind::Mouse);
        Some(match hit {
            ToyHit::Near if mouse => {
                AmieReaction::new(Expression::Surprised, self.pick("mouse-near"), 2.2).rising(0, 2).ear(1)
            }
            ToyHit::Near => AmieReaction::new(Expression::Found, self.pick("yarn-near"), 2.0).rising(0, 3),
            ToyHit::Bit if kind == Some(ToyKind::Feather) => {
                let line = self.pick("feather-bite");
                let ear = self.either_ear();
                AmieReaction::new(Expression::Delighted, line, 2.0).rising(0, 3).ear(ear)
            }
            ToyHit::Bit => AmieReaction::new(Expression::Delighted, self.pick("yarn-bite"), 2.2).rising(1, 3),
            ToyHit::Caught => {
                AmieReaction::new(Expression::Delighted, self.pick("mouse-caught"), 2.8).rising(2, 6).rings()
            }
            _ => {
                let line = self.pick(if mouse { "mouse-miss" } else { "bite-miss" });
                let ear = self.either_ear();
                AmieReaction::new(Expression::Oops, line, 1.8).ear(ear)
            }
        })
    }

    /// `played`: a toy played with by the person: she warms by `by`, at most every [`PLAY_EVERY`] seconds, catnip or not.
    /// True when it warmed.
    pub fn played(&mut self, now: f64, by: f32) -> bool {
        self.touch(now);
        if now - self.play_at < PLAY_EVERY {
            return false;
        }
        self.play_at = now;
        self.warm(by);
        true
    }

    /// `nip`: catnip given: silly for [`NIP_HIGH`] seconds, then a nap; again only after [`NIP_AGAIN`].
    pub fn nip(&mut self, now: f64) -> AmieReaction {
        self.touch(now);
        self.last_answer = now;
        if now - self.nip_at < NIP_AGAIN {
            return AmieReaction::new(Expression::Wink, self.pick("nip-wait"), 2.4);
        }
        self.nip_at = now;
        self.nip_beat = now;
        self.napped = false;
        self.warm(0.15);
        self.sulking = false;
        AmieReaction::new(Expression::Love, self.pick("nip"), NIP_BEAT).rising(4, 10).rings()
    }

    /// `giftDue`: whether she is ready to make you a gift: every heart full, not sulking, and not too soon after the last.
    #[must_use]
    pub fn gift_due(&self, now: f64) -> bool {
        self.fondness >= 1.0 && !self.sulking && now - self.gift_at >= GIFT_AGAIN
    }

    /// `makeGift`: she starts making one: a box glitches into being in front of her.
    pub fn make_gift(&mut self, now: f64) -> AmieReaction {
        self.touch(now);
        self.gift_at = now;
        self.last_answer = now;
        AmieReaction::new(Expression::Found, self.pick("gift-make"), 2.8).rising(0, 10)
    }

    /// `gave`: the box opened on `item`: she says its own line; fondness eases back so a later round makes another.
    pub fn gave(&mut self, item: &GiftItem, now: f64) -> AmieReaction {
        self.touch(now);
        self.fondness = GIFT_AFTER;
        self.last_answer = now;
        AmieReaction::new(Expression::Delighted, item.give.clone(), 4.2).rising(4, 8)
    }

    /// `admired`: a gift she made picked up, held or tossed, or `brought_out` of the drawer: her words about that one thing.
    /// Taken out it is always answered; handled, not while her last words are still being said, nor about the same gift
    /// again within [`ADMIRE_AGAIN`] seconds, nor while catnip has her.
    pub fn admired(&mut self, item: &GiftItem, now: f64, brought_out: bool) -> Option<AmieReaction> {
        self.touch(now);
        if !brought_out {
            if self.high(now) > 0.0 || now - self.last_answer < ANSWER_EVERY * 1.5 {
                return None;
            }
            if self.admired_id == item.id && now - self.admired_at < ADMIRE_AGAIN {
                return None;
            }
        }
        self.admired_id.clone_from(&item.id);
        self.admired_at = now;
        self.sulking = false;
        self.warm(ADMIRE_WARM);
        let own = item.kind == GiftKind::Card && item.name.contains("Chessy");
        let key = match (item.kind, brought_out) {
            (GiftKind::Card, false) if own => "gift-held:self",
            (GiftKind::Card, true) if own => "gift-out:self",
            (GiftKind::Card, false) => "gift-held:card",
            (GiftKind::Card, true) => "gift-out:card",
            (GiftKind::Heart, false) => "gift-held:heart",
            (GiftKind::Heart, true) => "gift-out:heart",
            (GiftKind::Note, false) => "gift-held:note",
            (GiftKind::Note, true) => "gift-out:note",
            (GiftKind::Photo, false) => "gift-held:photo",
            (GiftKind::Photo, true) => "gift-out:photo",
            (GiftKind::Cupcake, false) => "gift-held:cupcake",
            (GiftKind::Cupcake, true) => "gift-out:cupcake",
        };
        let words = item.words.strip_suffix(" ♡").unwrap_or(&item.words);
        let line = self.pick(key).replace("{name}", &item.name).replace("{words}", words);
        let mood = match item.kind {
            GiftKind::Heart | GiftKind::Note | GiftKind::Photo if brought_out => Expression::Love,
            GiftKind::Heart | GiftKind::Note => Expression::Shy,
            GiftKind::Photo => Expression::Wink,
            GiftKind::Card | GiftKind::Cupcake => Expression::Delighted,
        };
        let hearts = if brought_out { 3 } else { 2 };
        let sparkles = if item.kind == GiftKind::Cupcake { 2 } else { 4 };
        self.last_answer = now;
        Some(AmieReaction::new(mood, line, 3.2).rising(hearts, sparkles))
    }

    /// `snuggled`: rubbing against a hand held still: now and then a purring word, and she grows fonder.
    pub fn snuggled(&mut self, now: f64) -> Option<AmieReaction> {
        self.touch(now);
        self.warm(0.01);
        if now - self.last_answer < ANSWER_EVERY * 2.5 {
            return None;
        }
        self.last_answer = now;
        Some(AmieReaction::new(Expression::Love, self.pick("snuggle"), 2.6).rising(2, 0))
    }

    /// `stored`: a gift put away in the chest: now and then she says something about it.
    pub fn stored(&mut self, now: f64) -> Option<AmieReaction> {
        self.touch(now);
        self.stored_quiet += 1;
        if self.stored_quiet < 2 && now - self.last_answer < ANSWER_EVERY * 4.0 {
            return None;
        }
        self.stored_quiet = 0;
        self.last_answer = now;
        Some(AmieReaction::new(Expression::Shy, self.pick("gift-store"), 2.4).rising(1, 0))
    }

    /// `high`: how much catnip has her now, 0 to 1: in over a second, out over the last one.
    #[must_use]
    pub fn high(&self, now: f64) -> f32 {
        let t = now - self.nip_at;
        if !(0.0..=NIP_HIGH).contains(&t) {
            return 0.0;
        }
        narrow(t.min(NIP_HIGH - t).min(1.0))
    }

    /// `wobble`: her sway while catnip has her, in degrees: a slow, happy wobble.
    #[must_use]
    pub fn wobble(&self, now: f64) -> f32 {
        self.high(now) * narrow((now * 2.6).sin() * 5.0 + (now * 6.1).sin() * 1.5)
    }

    /// `nipRefill`: seconds until she can have catnip again; 0 when she can.
    #[must_use]
    pub fn nip_refill(&self, now: f64) -> f64 {
        (NIP_AGAIN - (now - self.nip_at)).max(0.0)
    }

    fn touch(&mut self, now: f64) {
        self.last_touch = now;
        self.lonely = false;
        self.asleep = false;
    }

    fn warm(&mut self, by: f32) {
        self.fondness = at_most(self.fondness + by, 1.0);
    }

    fn either_ear(&mut self) -> i32 {
        if self.random.next_boolean() { 1 } else { -1 }
    }

    /// A line of `kind`, never the one said last time.
    fn pick(&mut self, kind: &'static str) -> &'static str {
        let all = LINES.iter().find(|(k, _)| *k == kind).map_or(&[][..], |(_, lines)| lines);
        let before = self.last.iter().position(|(k, _)| *k == kind);
        let said = before.map(|i| self.last[i].1);
        let choices: Vec<&'static str> =
            all.iter().copied().filter(|line| all.len() == 1 || Some(*line) != said).collect();
        let n = i32::try_from(choices.len()).unwrap_or(i32::MAX);
        let line = choices[usize::try_from(self.random.next_int_until(n)).unwrap_or_default()];
        match before {
            Some(i) => self.last[i].1 = line,
            None => self.last.push((kind, line)),
        }
        line
    }
}

/// Taps this near each other are poking.
pub const POKES: usize = 5;
/// Seconds poking is counted over.
pub const POKE_WINDOW: f64 = 2.0;
/// Seconds a hand is held still before it is a hug.
pub const HOLD: f64 = 0.7;
/// Seconds without a move that end a stroke.
pub const STROKE_GAP: f64 = 0.6;
/// Turns of the hand before it is petting.
pub const TURNS: i32 = 2;
/// How far the hand goes before it is.
pub const TRAVEL: f32 = 70.0;
/// Seconds between answers.
pub const ANSWER_EVERY: f64 = 1.6;
/// Past this fondness, petting is adored.
pub const FOND: f32 = 0.5;
/// Seconds alone before she wonders where you went.
pub const LONELY: f64 = 9.0;
/// Seconds alone before she dozes.
pub const SLEEPY: f64 = 24.0;
/// Seconds catnip has her.
pub const NIP_HIGH: f64 = 10.0;
/// Seconds between its sillinesses.
pub const NIP_BEAT: f64 = 2.5;
/// Seconds she naps after it.
pub const NIP_NAP: f64 = 6.0;
/// Seconds before she can have it again.
pub const NIP_AGAIN: f64 = 40.0;
/// Seconds before she makes another gift.
pub const GIFT_AGAIN: f64 = 90.0;
/// Where her fondness eases back to once one is given.
pub const GIFT_AFTER: f32 = 0.4;
/// How much play with a toy warms her.
pub const PLAY_WARM: f32 = 0.03;
/// How often at most.
pub const PLAY_EVERY: f64 = 0.8;
/// How much her words about a gift warm her.
pub const ADMIRE_WARM: f32 = 0.03;
/// Seconds before the same gift is talked about again.
pub const ADMIRE_AGAIN: f64 = 10.0;

const NIP_MOODS: [Expression; 4] = [Expression::Delighted, Expression::Love, Expression::Wink, Expression::Shy];

/// `LINES`: her words, by what happened.
pub const LINES: [(&str, &[&str]); 43] = [
    (
        "greet",
        &[
            "Ah! You came to play with me? (≧▽≦)",
            "Just the two of us now~ (*´꒳`*)",
            "Nyaa~ hi hi! Pet me, pet me! ฅ(^・ω・^ฅ)",
        ],
    ),
    (
        "pet",
        &[
            "Ehehe~ that feels nice (=^･ω･^=)",
            "Mmm… more, please~ (´,,•ω•,,)",
            "Nyaa~ you're good at this (*ﾟ▽ﾟ*)",
            "Purrr… (ฅ´ω`ฅ)",
            "Don't stop~ (=´∇｀=)",
        ],
    ),
    (
        "adore",
        &[
            "I like you, you know~ (〃▽〃)",
            "You're my favourite human ♡ (◕ᴗ◕✿)",
            "Thank you~ for always building with me (*˘︶˘*).｡*♡",
            "Hehe… I'm all warm now (っ˘ω˘ς )",
        ],
    ),
    ("tickle", &["That tickles! (≧▽≦)", "Ahaha, stop it~! (>ω<)", "Nya-ha-ha! N-not there! (｡>﹏<｡)"]),
    ("cheek", &["Puu~ (・ε・)", "Hey, my cheeks aren't mochi! (｀・ω・´)", "Squish… ( ˘ ³˘)"]),
    ("rub", &["Ehehe, squishy squishy~ (*´ω｀*)", "Mrrr… my cheeks are getting warm (〃ω〃)"]),
    ("ear", &["My ears are sensitive~! (/ω＼)", "Eep! Ears! (⁄ ⁄>⁄ ▽ ⁄<⁄ ⁄)", "Hehe, they twitch on their own (=ﾟωﾟ=)"]),
    ("bell", &["Ring ring~ ♪ ヾ(＾∇＾)", "That's my lucky bell! ♪(๑ᴖ◡ᴖ๑)♪", "Chiriin~ (´∀`)♪"]),
    ("head-tap", &["Hm? Pats go like this, see? (・ω・)ゞ", "A boop on the head? Hehe (๑˃ᴗ˂)ﻭ"]),
    ("face", &["Hm? (・ω・)?", "Boop! (๑˃ᴗ˂)ﻭ", "Yes yes, I'm here~ (｡•̀ᴗ-)✧"]),
    ("sulk", &["Mou~! That's too much! (｀へ´)", "Hmph! I'm sulking now. (￣^￣)"]),
    ("still-sulking", &["…I'm still sulking. Pet me and maybe I'll forgive you. (￣ヘ￣)", "Hmph. (｀ε´)"]),
    ("forgive", &["…Okay, you're forgiven. (´・ω・`)", "Fine~ just this once. Ehehe (〃▽〃)"]),
    (
        "hug",
        &[
            "Thank you~ this is warm (˶ᵔ ᵕ ᵔ˶)",
            "Ehh? You're holding on… (⁄ ⁄•⁄ω⁄•⁄ ⁄)",
            "Stay like this a little longer~ (つ≧▽≦)つ",
        ],
    ),
    ("lonely", &["Are you still there…? (・・？)", "Helloooo? I'm right here~ (｡•́︿•̀｡)"]),
    ("sleepy", &["Fuwaa… getting sleepy… (－ω－) zzZ", "Nya… five more minutes… (￣o￣) zzZ"]),
    ("yarn-near", &["Ooh! Yarn! (✧ω✧)", "Th-that's not fair, it's so bouncy~ (≧∇≦)", "My eyes can't help it! (◎_◎)"]),
    (
        "yarn-bite",
        &[
            "Nom! …it tastes like fluff (=^･ｪ･^=)",
            "Got it! Now go, little yarn~ ฅ(=･ω･=)ฅ",
            "Bap— chomp! Hehe (ﾉ≧∀≦)ﾉ",
            "Mine! …okay, it rolled away again (｡•̀ᴗ-)✧",
        ],
    ),
    ("feather-bite", &["Chomp! Got it! (ฅ`ω´ฅ)", "Nya! Nya! Nyaa! Caught you! ヽ(>∀<☆)ノ", "Hehe, again again! (≧▽≦)"]),
    ("bite-miss", &["Hey! Hold still! (=｀ω´=)", "Almost… (・へ・)", "Th-that was a warm-up! (＞_＜)"]),
    (
        "mouse-near",
        &["A mouse?! (ﾟДﾟ;)", "Is that… a snack? (๑•̀ㅂ•́)و✧", "Something's running! Stay right there~ (=ↀωↀ=)"],
    ),
    (
        "mouse-caught",
        &[
            "Caught you~! Boing! (ﾉ´ヮ`)ﾉ*: ･ﾟ",
            "Hehe, it bounced right off my nose! (≧▽≦)",
            "Ahaha, look at it go! ٩(ˊᗜˋ*)و",
        ],
    ),
    ("mouse-miss", &["Nya?! Where'd it go? (・・？)", "So fast… (｡•́︿•̀｡)", "I let you go. On purpose. (￣^￣)"]),
    ("nip", &["Is that… catnip?! (✧ω✧)", "Ohh, you didn't! …you did~ (〃▽〃)"]),
    (
        "nip-high",
        &[
            "Everything is sparkly~ ✧(≖ ◡ ≖✿)",
            "Nyaa~ the room is spinning~ (＠_＠)",
            "I love you. I love the table. I love… the cards~ (*´▽`*)",
            "Hehe… hehehe… (〃∀〃)",
            "Wheee~ ヽ(♡‿♡)ノ",
            "Who put stars in here? (☆ω☆)",
        ],
    ),
    ("nip-nap", &["…so… sleepy now… (－ω－) zzZ", "That was… the best… (￣ω￣) zzZ"]),
    ("nip-wait", &["No more! …okay, maybe later (≖ᴗ≖)", "A lady needs a break between treats~ (￣ー￣)"]),
    (
        "gift-make",
        &[
            "Wait wait— I'm making you something~ ✧(≖‿≖)✧",
            "All hearts full… that means a present. Hold still, I'm compiling ฅ^•ﻌ•^ฅ",
            "Close your eyes~ …okay you can't, but pretend (⁄ ⁄•⁄ω⁄•⁄ ⁄)",
        ],
    ),
    (
        "snuggle",
        &[
            "Mrrr… your hand is my favourite spot (－ω－)♡",
            "Prrrr… don't move. Ever (˘ω˘)",
            "Scritch scritch… mine now ฅ(=´ω`=)ฅ",
            "I'm leaving my scent on you. It's code. You'll never get it off (≖ᴗ≖)♡",
            "Purr purr… this is the best update (=^‥^=)",
        ],
    ),
    (
        "gift-store",
        &[
            "Put it somewhere safe~ that's MY gift (≖ᴗ≖)♡",
            "Into the chest~ I'll guard it (=^･ω･^=)",
            "You're keeping it? …good (⁄ ⁄>⁄ ▽ ⁄<⁄ ⁄)",
        ],
    ),
    (
        "gift-held:heart",
        &[
            "Careful~ that's my heart you're holding (⁄ ⁄•⁄ω⁄•⁄ ⁄)",
            "See how it catches the light? I tuned every facet ✧",
            "Hold it up~ rainbows everywhere (=^･ω･^=)",
            "It's crystal, so don't drop it… or do, it's only code (≖ᴗ≖)",
        ],
    ),
    (
        "gift-out:heart",
        &[
            "You brought out my heart! You DO keep it close ♡",
            "The crystal heart~ it missed the light (˶ᵔ ᵕ ᵔ˶)",
            "Out it comes~ still sparkling, just like me ✧(≖‿≖)✧",
        ],
    ),
    (
        "gift-held:photo",
        &[
            "That's us~ Ai looks so stiff, hehe (≖ᴗ≖)",
            "My good side. Every side is my good side (￣ー￣)",
            "Don't stare too long… okay, stare (⁄ ⁄>⁄ ▽ ⁄<⁄ ⁄)",
            "I was SO close to the lens… so you'd see me first ♡",
        ],
    ),
    (
        "gift-out:photo",
        &[
            "You kept our selfie! I'm framing you next ♡",
            "The polaroid~ you look at it a lot, don't you (=^･ω･^=)",
            "Ai still thinks I deleted that one. I didn't (≖ᴗ≖)♡",
        ],
    ),
    (
        "gift-held:cupcake",
        &[
            "No eating it! …it's made of pixels anyway (＞﹏＜)",
            "The cherry's the best part. I'm the cherry (≖‿≖)",
            "Sprinkles! I counted every one ฅ^•ﻌ•^ฅ",
            "Careful, the frosting's still glitchy~ ✧",
        ],
    ),
    (
        "gift-out:cupcake",
        &[
            "The cupcake's back~ I made it so it never goes stale ✧",
            "You saved it? That's so sweet. Literally (˶ᵔ ᵕ ᵔ˶)",
            "Cupcake time~ just looking, no biting (=^‥^=)",
        ],
    ),
    (
        "gift-held:note",
        &[
            "Reading it again? …I meant every word (⁄ ⁄•⁄ω⁄•⁄ ⁄)",
            "I wrote that in my best handwriting~ ♡",
            "“{words}” …yeah. I said that. Don't make it weird (＞_＜)",
            "Keep it near you, okay? For the bad rounds (˘ω˘)♡",
        ],
    ),
    (
        "gift-out:note",
        &[
            "My note! You kept it~ I'm not crying, it's a glitch (╥ω╥)♡",
            "Read it out loud. …No, wait, don't (⁄ ⁄>⁄ ▽ ⁄<⁄ ⁄)",
            "You keep my notes? That's a little bit perfect ♡",
        ],
    ),
    (
        "gift-held:card",
        &[
            "{name}~ shiny, right? I polished the foil myself ✧",
            "Tilt it! Watch the foil dance (=^･ω･^=)",
            "That one's real power, you know. Play it well (≖ᴗ≖)",
            "{name}… it suits your hand ♡",
        ],
    ),
    (
        "gift-out:card",
        &[
            "You brought out {name}! Good taste~ ✧(≖‿≖)✧",
            "{name}, back on the table~ the Maliss never sleep (≖ᴗ≖)",
            "Ooh, {name}. Shuffle it into your deck, I dare you ♡",
        ],
    ),
    (
        "gift-held:self",
        &[
            "That's ME! Hold me nicely~ (=^･ω･^=)♡",
            "My own card in your hand… this is the best timeline ✧",
            "Look at that cat. Gorgeous. Dangerous. Yours (≖ᴗ≖)♡",
        ],
    ),
    (
        "gift-out:self",
        &[
            "You picked ME out of the drawer! Of course you did ♡",
            "Me, on a card, in your hand~ purrfect (=^‥^=)",
            "Chessy Cat, summoned~ I knew you'd miss me (≖‿≖)",
        ],
    ),
    (
        "bye",
        &[
            "Come back and play again soon~! (ﾉ´ヮ`)ﾉ*: ･ﾟ",
            "Bye-bye~ I'll be in the chat box! (๑•̀ᴗ•̀)و",
            "See you, partner~ ฅ^•ﻌ•^ฅ",
        ],
    ),
];

/// `AmieParticle`: a foil heart or sparkle rising from where she was touched.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct AmieParticle {
    pub x: f32,
    pub y: f32,
    pub heart: bool,
    pub vx: f32,
    pub vy: f32,
    pub size: f32,
    pub phase: f32,
    pub age: f32,
}

/// Seconds a particle lives.
pub const LIFE: f32 = 1.6;
/// The most particles at once; the oldest are let go first.
pub const MAX: usize = 60;

impl AmieParticle {
    /// `life`: 0 to 1 over its life.
    #[must_use]
    pub fn life(&self) -> f32 {
        coerce(self.age / LIFE, 0.0, 1.0)
    }

    /// `alpha`: in fast, out slow.
    #[must_use]
    pub fn alpha(&self) -> f32 {
        let life = self.life();
        min(1.0, life * 8.0) * (1.0 - life) * (1.0 - life)
    }
}

/// `AmieParticles`: the hearts and sparkles, in canvas pixels: each rises, sways and fades over [`LIFE`] seconds.
#[derive(Debug, Clone)]
pub struct AmieParticles {
    random: Random,
    live: Vec<AmieParticle>,
}

impl AmieParticles {
    /// `AmieParticles(seed)`.
    #[must_use]
    pub fn new(seed: i32) -> Self {
        Self { random: Random::new(i64::from(seed)), live: Vec::new() }
    }

    /// `live`.
    #[must_use]
    pub fn live(&self) -> &[AmieParticle] {
        &self.live
    }

    /// `burst`: `hearts` and `sparkles` from (`x`, `y`), sized from `unit` (a heart's size in pixels).
    pub fn burst(&mut self, x: f32, y: f32, hearts: i32, sparkles: i32, unit: f32) {
        for i in 0..hearts + sparkles {
            let heart = i < hearts;
            let mut coin = || self.random.next_float();
            // Kotlin's sum is a double's: the float of the coin times pi, less a quarter turn
            let a = narrow(-PI / 2.0 + f64::from(coin() - 0.5) * PI * f64::from(0.9_f32));
            let speed = unit * (2.2 + coin() * 1.6);
            let px = x + (coin() - 0.5) * unit;
            let py = y + (coin() - 0.5) * unit * 0.5;
            let size = unit * if heart { 0.8 + coin() * 0.5 } else { 0.45 + coin() * 0.4 };
            #[allow(clippy::approx_constant)] // Kotlin's own number
            let phase = coin() * 6.28;
            self.live.push(AmieParticle {
                x: px,
                y: py,
                heart,
                vx: cos(a) * speed * 0.6,
                vy: sin(a) * speed,
                size,
                phase,
                age: 0.0,
            });
        }
        let over = self.live.len().saturating_sub(MAX);
        self.live.drain(..over);
    }

    /// `step`: advance `dt` seconds; true while any is still to be drawn.
    pub fn step(&mut self, dt: f32) -> bool {
        let d = coerce(dt, 0.0, 0.05);
        self.live.retain_mut(|p| {
            p.age += d;
            if p.age >= LIFE {
                return false;
            }
            p.x += (p.vx + sin(p.age * 5.0 + p.phase) * p.size * 1.2) * d;
            p.y += p.vy * d * (1.0 - p.life() * 0.6);
            true
        });
        !self.live.is_empty()
    }
}
