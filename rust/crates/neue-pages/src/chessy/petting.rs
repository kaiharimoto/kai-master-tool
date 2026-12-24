//! Chessy's petting mode (`ChessyAmieLayer.kt`; kai, 2026-10): held on in the chat box, she comes out large and sits on the
//! floor of a room of her own, looks at your hand and answers it, plays with a box of toys, and at full hearts gives you
//! something. This file is what happens there; [`super::room`] is what it looks like.
//!
//! - **One arbiter takes every press** ([`Out::press`]): a press is a gift's, the chest's, a toy's, a slot's, hers or the
//!   floor's, decided where it lands, and never two of them.
//! - **Every clock asks for its next step and no more** ([`Out::wakes`]): the room every frame while something in it moves and
//!   ten times a second while all is still, her aura thirty times a second, her mind twice. With nobody there all of them
//!   hold, and take up where they were with no jump.
//! - Times are the inputs' own, in milliseconds; her grammar counts in seconds.

use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chessy::chessy_amie::{AmieParticles, AmieReaction, AmieZone, ChessyAmie, HOLD, PLAY_WARM, zone_at};
use neue_core::ai::chessy::gifts::gift_catalog::{self, GiftCatalog, GiftItem};
use neue_core::ai::chessy::gifts::gift_collection::{GiftCollection, Progress};
use neue_core::ai::chessy::gifts::gift_play::{BOX_SIZE, GiftAt};
use neue_core::ai::chessy::toys::pet_toys::{PetRoom, PetToys, ToyHit, ToyKind, WIND};
use neue_core::ai::chessy::{chessy_amie, chessy_type};
use neue_core::audio::pet_sounds::PetSound;
use neue_core::duel::dice::math::V3;
use neue_core::kotlin::random::Random;

use super::LiveChessy;
use super::drawer::Tiles;
use super::prints::Prints;
use super::room::Place;
use super::sounds::{Audio, Speakers};
use crate::fingers::FingerPhase;
use crate::shell::{App, Held};

/// How long a press on the floor is held still before she comes to it, and how long a mouse rests before she does, seconds.
const NUZZLE_HOLD: f64 = 0.6;
const NUZZLE_REST: f64 = 1.6;
/// How long a gift you never had before wears its mark, seconds.
const NEW_FOR: f64 = 4.0;
/// A finger's or a mouse's stray, in dp, before it is a drag.
const SLOP: f32 = 10.0;
/// Between two frames, in milliseconds.
const FRAME_MS: i64 = 17;
/// Between her aura's steps while nothing else in the room moves: a wait of 16 and a frame.
const AURA_MS: i64 = 16 + FRAME_MS;
/// Between the room's steps while all is still, and between her mind's beats.
const STILL_MS: i64 = 100;
const MIND_MS: i64 = 500;
/// How many of a line's units are typed a second.
const TYPED: f64 = 26.0;
/// How long a paw print and a ripple last, in seconds.
pub(super) const PRINT_LIFE: f64 = 0.8;
pub(super) const RIPPLE_LIFE: f64 = 0.5;

/// Where a finger is on her and what it left (`TouchMarks`).
#[derive(Clone, Default)]
pub(super) struct TouchMarks {
    /// Where it is, while it is down, and since when.
    pub at: Option<((f32, f32), f64)>,
    last: Option<(f32, f32)>,
    /// Paw prints along a stroke: where, turned which way, and when.
    pub prints: Vec<((f32, f32), f32, f64)>,
    /// Where it landed and when.
    pub ripples: Vec<((f32, f32), f64)>,
}

impl TouchMarks {
    fn land(&mut self, at: (f32, f32), now: f64) {
        self.at = Some((at, now));
        self.last = Some(at);
        self.ripples.push((at, now));
    }

    fn stroke(&mut self, at: (f32, f32), step: f32, now: f64) {
        self.at = Some((at, self.at.map_or(now, |(_, since)| since)));
        let Some(last) = self.last else {
            self.last = Some(at);
            return;
        };
        let (dx, dy) = (at.0 - last.0, at.1 - last.1);
        if dx.hypot(dy) < step {
            return;
        }
        let turned = f64::from(dy).atan2(f64::from(dx)).to_degrees() + 90.0;
        self.prints.push((at, turned as f32, now));
        self.last = Some(at);
        if self.prints.len() > 24 {
            self.prints.remove(0);
        }
    }

    /// Whether any of it is still to be drawn at `now`; what has faded is let go.
    fn live(&mut self, now: f64) -> bool {
        self.prints.retain(|(.., born)| now - born <= PRINT_LIFE);
        self.ripples.retain(|(_, born)| now - born <= RIPPLE_LIFE);
        self.at.is_some() || !self.prints.is_empty() || !self.ripples.is_empty()
    }
}

/// What a press landed on, until it comes up.
enum On {
    /// A gift in the hand, and where in it the hand is.
    Gift((f32, f32)),
    /// The box she made, or the chest.
    Box,
    Chest,
    /// Nothing: held still, it calls her over. `false` once it strayed.
    Floor(bool),
    /// Her; `true` once the press was a hug.
    Her(AmieZone, bool),
    /// A toy in the room, or its slot in the box; and the toy the hand has.
    Toy {
        slot: bool,
        kind: ToyKind,
        taken: bool,
    },
}

/// A press in the room.
struct Press {
    on: On,
    from: (f32, f32),
    last: (f32, f32),
    since: i64,
    moved: f32,
    /// Its last tenth of a second, for a throw's speed.
    trail: Vec<(i64, f32, f32)>,
    finger: bool,
}

impl Press {
    fn follow(&mut self, time: i64, at: (f32, f32)) {
        self.trail.push((time, at.0, at.1));
        while self.trail.len() > 2 && time - self.trail[0].0 > 90 {
            self.trail.remove(0);
        }
    }

    /// How fast the hand was going, in pixels a second.
    fn speed(&self) -> (f32, f32) {
        match (self.trail.first(), self.trail.last()) {
            (Some(a), Some(b)) if self.trail.len() > 1 => {
                let dt = (b.0 - a.0).max(8) as f32 / 1000.0;
                ((b.1 - a.1) / dt, (b.2 - a.2) / dt)
            }
            _ => (0.0, 0.0),
        }
    }
}

/// Her, out.
pub(super) struct Out {
    amie: ChessyAmie,
    pub toys: PetToys,
    pub her: LiveChessy,
    pub particles: AmieParticles,
    pub touch: TouchMarks,
    pub place: Place,
    /// The chest's drawer of her gifts, open over the room.
    pub drawer: bool,
    /// What she says and since when, and how much of it is typed.
    pub line: String,
    line_at: f64,
    pub typed: i32,
    /// Her aura's clock, in seconds.
    pub aura: f32,
    /// A gift never had before, by its id, and since when.
    pub new_gift: Option<(String, f64)>,
    /// How many seconds until the catnip is full again.
    pub refill: i32,
    pub collected: Progress,
    had: GiftCollection,
    /// The gift looked at in the drawer, by its id, and how long it has turned, in seconds.
    looked: Option<String>,
    pub turns: f32,
    /// Her gifts' pictures, and the drawer's tiles that hold still.
    pub prints: Prints,
    pub tiles: Tiles,
    catalog: GiftCatalog,
    dice: Random,
    mood: Expression,
    mood_until: f64,
    talks_until: f64,
    last_fond: f32,
    last_heart: f64,
    last_purr: f64,
    scurry: i32,
    press: Option<Press>,
    /// The finger that has her.
    finger: Option<i32>,
    /// A press held on the floor, which she comes to.
    nuzzle: Option<(f32, f32)>,
    /// Where a mouse is, and where and when it last moved.
    mouse: Option<(f32, f32)>,
    hover: Option<((f32, f32), f64)>,
    clocks: Clocks,
}

/// When each of her room's clocks is next due.
struct Clocks {
    /// The room's own next step, and when it last had a frame.
    room: i64,
    framed: Option<i64>,
    aura: i64,
    mind: i64,
    particles: Option<i64>,
    /// The last tick with somebody there, and whether all has held since; and the last tick at all.
    here: i64,
    held: bool,
    ticked: i64,
    /// When the gift looked at last turned.
    turned: i64,
}

/// Her petting mode, out or not.
pub struct Petting {
    pub(super) out: Option<Box<Out>>,
    pub(super) audio: Audio,
}

impl Held for Petting {
    fn make(_app: &App) -> Self {
        Petting { out: None, audio: Audio::new(1) }
    }
}

fn seconds(time: i64) -> f64 {
    time as f64 / 1000.0
}

/// What a cat would say, looking like that.
fn voice_of(e: Expression) -> Option<PetSound> {
    Some(match e {
        Expression::Delighted => PetSound::Trill,
        Expression::Love | Expression::Sleeping => PetSound::Purr,
        Expression::Shy | Expression::Oops | Expression::Surprised | Expression::Sad => PetSound::Mew,
        Expression::Found => PetSound::Mrrp,
        Expression::Angry => PetSound::Hmph,
        Expression::Waiting => PetSound::Nya,
        _ => return None,
    })
}

impl Petting {
    /// Whether she is out.
    pub fn is_open(&self) -> bool {
        self.out.is_some()
    }

    /// Whether the drawer of her gifts is open over her room.
    pub fn drawer(&self) -> bool {
        self.out.as_ref().is_some_and(|out| out.drawer)
    }

    /// Where she is drawn on the window, while she is out: left, top and side.
    pub fn her(&self) -> Option<[f32; 3]> {
        self.out.as_ref().map(|out| out.at())
    }

    /// What she says.
    pub fn line(&self) -> Option<&str> {
        self.out.as_ref().map(|out| out.line.as_str())
    }

    /// Her aura's clock, in seconds.
    pub fn aura(&self) -> Option<f32> {
        self.out.as_ref().map(|out| out.aura)
    }

    /// How fond of you she has grown, 0 to 1.
    pub fn fondness(&self) -> Option<f32> {
        self.out.as_ref().map(|out| out.fondness())
    }

    /// Where a toy's slot stands, by its place in the box: left, top, width and height.
    pub fn slot(&self, at: usize) -> Option<[f32; 4]> {
        let r = self.out.as_ref()?.place.slot(*ToyKind::ENTRIES.get(at)?);
        Some([r.x, r.y, r.width, r.height].map(|v| v as f32))
    }

    /// Where to press her gifts' chest.
    pub fn chest(&self) -> Option<(f32, f32)> {
        let (place, chest) = self.out.as_ref().map(|out| (&out.place, &out.toys.gifts.chest))?;
        Some((chest.x, place.floor - chest.h * 0.5))
    }

    /// Which of her toys are out of their box, in its order.
    pub fn toys_out(&self) -> [bool; 4] {
        self.out
            .as_ref()
            .map_or([false; 4], |out| [out.toys.yarn.out, out.toys.wand.held, out.toys.mouse.out, out.toys.catnip.held])
    }

    /// How many of her gifts are out in the room.
    pub fn gifts_out(&self) -> usize {
        self.out.as_ref().map_or(0, |out| out.toys.gifts.out().len())
    }

    /// Whether a hand holds anything of hers, or her.
    pub fn in_hand(&self) -> bool {
        self.out.as_ref().is_some_and(|out| {
            let PetToys { yarn, mouse, wand, catnip, .. } = &out.toys;
            out.pressed() || yarn.held || mouse.held || wand.held || catnip.held || out.held_gift().is_some()
        })
    }

    /// Brings her out (`openAmie`), into a window `size` pixels at `density` pixels a dp.
    pub(super) fn open(&mut self, app: &App, (size, density): ((i32, i32), f32), time: i64) {
        if self.out.is_some() {
            return;
        }
        let seed = (time.unsigned_abs() % 100_000) as i32;
        let catalog = GiftCatalog::new(gift_catalog::cards(app.builder.cards.cards()));
        let place = Place::of(size, density);
        let mut out = Out {
            amie: ChessyAmie::new(seed),
            toys: PetToys::new(PetRoom::default(), seed),
            her: LiveChessy::new(place.side / density, seed, true),
            particles: AmieParticles::new(seed),
            touch: TouchMarks::default(),
            place,
            drawer: false,
            line: String::new(),
            line_at: 0.0,
            typed: 0,
            aura: 0.0,
            new_gift: None,
            refill: 0,
            collected: collection(app).progress(&catalog),
            had: collection(app),
            looked: None,
            turns: 0.0,
            prints: Prints::default(),
            tiles: Tiles::default(),
            catalog,
            dice: Random::new(i64::from(seed)),
            mood: Expression::Found,
            mood_until: 0.0,
            talks_until: 0.0,
            last_fond: 0.0,
            last_heart: 0.0,
            last_purr: 0.0,
            scurry: 0,
            press: None,
            finger: None,
            nuzzle: None,
            mouse: None,
            hover: None,
            clocks: Clocks {
                room: time,
                framed: None,
                aura: time,
                mind: time + MIND_MS,
                particles: None,
                here: time,
                held: false,
                ticked: time,
                turned: time,
            },
        };
        out.stand();
        self.sound(app);
        // She is on the floor before the first frame.
        let _ = out.toys.step(0.0);
        let hello = out.amie.greet(seconds(time));
        out.react(&mut self.audio, &hello, None, Some(PetSound::Nya), seconds(time));
        self.out = Some(Box::new(out));
    }

    /// She goes back to the chat box, waving (`closeAmie`): what she says there.
    pub(super) fn close(&mut self) -> Option<AmieReaction> {
        let mut out = self.out.take()?;
        self.audio.stop();
        Some(out.amie.bye())
    }

    /// Sound on while she is out, unless it is turned off or the window is not the one in front. Whether that changed.
    pub(super) fn sound(&mut self, app: &App) -> bool {
        let was = self.audio.on();
        let speaker = app.held::<Speakers>().and_then(|speakers| speakers.0.clone());
        self.audio.start(sounds(app), speaker.as_ref(), &app.waker);
        was != self.audio.on()
    }
}

/// Whether her copies and her room are shown at all: while Ai is on and she is the assistant.
pub(super) fn shown(app: &App) -> bool {
    let ai = &app.settings().ai;
    ai.enabled && ai.persona == "chessy"
}

/// Whether her room is heard now.
pub(super) fn sounds(app: &App) -> bool {
    shown(app) && app.settings().ai.pet_sound && app.ambient.looked_at()
}

fn collection(app: &App) -> GiftCollection {
    GiftCollection { counts: app.settings().ai.chessy_gifts.clone() }
}

impl Out {
    /// The room as the window is now.
    pub fn lay(&mut self, size: (i32, i32), density: f32) {
        let place = Place::of(size, density);
        if place != self.place {
            self.her.resize(place.side / density);
            self.place = place;
        }
        self.stand();
    }

    fn stand(&mut self) {
        let (place, sheet) = (&self.place, self.place.sheet);
        let room = &mut self.toys.room;
        (room.left, room.right, room.top) = (0.0, place.size.0, 0.0);
        (room.floor, room.unit) = (place.floor, place.px);
        // Her shape over the floor, from her sheet: her head's middle, her mouth, half her width, her bite's reach.
        (room.head_rise, room.head_r) = ((1660.0 - 760.0) * sheet, 520.0 * sheet);
        room.mouth_rise = (1660.0 - 1190.0) * sheet;
        room.half_w = 1320.0 * sheet / 2.0 * 0.92;
        room.reach = 230.0 * sheet;
        self.toys.scale(if place.compact { 0.6 } else { 1.0 });
        let chest = &mut self.toys.gifts.chest;
        (chest.x, chest.w, chest.h) = (place.chest.0, place.chest.1, place.chest.1 * 0.95);
    }

    /// Her canvas in the room: left, top and side.
    pub fn at(&self) -> [f32; 3] {
        let (_, sink) = self.toys.her.rolled();
        let side = self.place.side;
        [self.toys.room.her_x - side / 2.0, self.place.top - self.toys.her.hop() + sink, side]
    }

    /// Where in the room a part of her sheet is.
    fn part(&self, x: f32, y: f32) -> (f32, f32) {
        let [left, top, side] = self.at();
        let [scale, ox, oy] = chessy_amie::fit(side, side, false);
        (left + ox + x * scale, top + oy + y * scale)
    }

    fn head(&self) -> (f32, f32) {
        self.part(640.0, 560.0)
    }

    fn zone(&self, at: (f32, f32)) -> AmieZone {
        let [left, top, side] = self.at();
        let (x, y) = (at.0 - left, at.1 - top);
        if !(0.0..=side).contains(&x) || !(0.0..=side).contains(&y) {
            return AmieZone::None;
        }
        let (x, y) = chessy_amie::to_sheet(side, side, false, x, y);
        zone_at(x, y)
    }

    fn toward_her(&self, x: f32) -> f32 {
        if x < self.toys.room.middle() { 1.0 } else { -1.0 }
    }

    pub fn fondness(&self) -> f32 {
        self.amie.fondness()
    }

    /// How far catnip sways her, in degrees.
    pub fn sways(&self) -> f32 {
        self.amie.wobble(seconds(self.clocks.here))
    }

    /// Her mouth's caret now: half a second on, half off.
    pub fn caret(&self) -> bool {
        (self.aura * 2.0) as i32 % 2 == 0
    }

    /// The moment the room was last stepped, in seconds.
    pub fn now(&self) -> f64 {
        seconds(self.clocks.ticked)
    }

    fn burst(&mut self, at: Option<(f32, f32)>, hearts: i32, sparkles: i32) {
        if hearts + sparkles == 0 {
            return;
        }
        let (x, y) = at.unwrap_or_else(|| self.part(640.0, 520.0));
        let px = self.place.px;
        let unit = 16.0 * px * (self.place.side / (420.0 * px)).clamp(0.7, 1.4);
        self.particles.burst(x, y, hearts, sparkles, unit);
    }

    /// The face she makes, what she says, her voice and what flies: a pop for the face, a twinkle for sparkles, a ring, and a
    /// chime as she grows fond of you.
    fn react(
        &mut self,
        audio: &mut Audio,
        r: &AmieReaction,
        at: Option<(f32, f32)>,
        voice: Option<PetSound>,
        now: f64,
    ) {
        audio.play(PetSound::Pop, 0.35);
        if let Some(voice) = voice.or_else(|| voice_of(r.mood)) {
            let gain = match voice {
                PetSound::Purr if r.mood == Expression::Sleeping => 0.45,
                PetSound::Nya => 0.81,
                PetSound::Purr => 0.9,
                _ => 0.8,
            };
            audio.play(voice, gain);
        }
        if r.sparkles > 0 {
            audio.play(PetSound::Sparkle, 0.35);
        }
        if r.ring {
            audio.play(PetSound::Bell, 0.5);
            self.her.rig().ring(1.0);
        }
        if self.fondness() > self.last_fond + 0.001 {
            audio.take(PetSound::Chime, 0.45, Some((self.fondness() * 2.99) as usize));
        }
        self.last_fond = self.fondness();
        (self.mood, self.mood_until) = (r.mood, now + r.seconds);
        self.line.clone_from(&r.line);
        (self.line_at, self.typed) = (now, 0);
        let long = r.line.encode_utf16().count() as f64;
        self.talks_until = now + (0.3 + long * 0.038).min(2.2);
        if r.ear != 0 {
            self.her.rig().twitch(r.ear);
        }
        self.burst(at, r.hearts, r.sparkles);
    }

    /// The same where there may be nothing.
    fn answer(
        &mut self,
        audio: &mut Audio,
        r: Option<AmieReaction>,
        at: Option<(f32, f32)>,
        voice: Option<PetSound>,
        now: f64,
    ) -> bool {
        r.inspect(|r| self.react(audio, r, at, voice, now)).is_some()
    }

    /// A toy played with warms her too; a chime each time another half heart fills, so a long wave is not a peal.
    fn plays(&mut self, audio: &mut Audio, by: f32, now: f64) {
        if !self.amie.played(now, by) {
            return;
        }
        if (self.fondness() * 10.0) as i32 > (self.last_fond * 10.0) as i32 {
            audio.take(PetSound::Chime, 0.4, Some((self.fondness() * 2.99) as usize));
        }
        self.last_fond = self.fondness();
    }

    fn wind(&mut self, audio: &mut Audio) {
        self.toys.mouse.wind(WIND);
        audio.play(PetSound::Wind, 0.7);
        audio.cut(self.scurry);
        self.scurry = audio.play(PetSound::Scurry, 0.5);
    }

    /// Her gift (`makeGift`): at full hearts she makes a box, just beside her on the side with more room, clear of the chest.
    pub fn makes(&mut self, audio: &mut Audio, now: f64) {
        let r = &self.toys.room;
        let side = if r.her_x <= r.middle() { 1.0 } else { -1.0 };
        let x = r.her_x + side * (r.half_w * 0.78 + BOX_SIZE * r.unit * 0.55);
        let chest = &self.toys.gifts.chest;
        let x = x.min(chest.x - chest.w).max(r.left + 90.0 * r.unit);
        self.toys.gifts.make(x, &self.toys.room);
        let hello = self.amie.make_gift(now);
        let head = self.head();
        self.react(audio, &hello, Some(head), None, now);
        audio.play(PetSound::Pop, 0.5);
        audio.play(PetSound::Sparkle, 0.6);
    }

    /// The box opened (`openGift`): one gift drawn, kept for good, and her own line for it.
    pub fn opens(&mut self, app: &mut App, audio: &mut Audio, chosen: Option<GiftItem>, now: f64) {
        let item = chosen.unwrap_or_else(|| self.catalog.roll(&mut self.dice, |id| self.had.owned(id)));
        let new = !self.had.owned(&item.id);
        let PetToys { gifts, room, random, .. } = &mut self.toys;
        if !gifts.open(&item, room, random, &mut Vec::new()) {
            return;
        }
        let at = gifts.out().last().map(|g| (g.x, g.y));
        app.update_settings(|s| {
            s.ai.chessy_gifts = GiftCollection { counts: s.ai.chessy_gifts.clone() }.record(&item.id).counts;
        });
        self.had = collection(app);
        self.collected = self.had.progress(&self.catalog);
        audio.play(PetSound::Boing, 0.5);
        audio.take(PetSound::Chime, 0.6, Some(2));
        if new {
            self.new_gift = Some((item.id.clone(), now));
            audio.play(PetSound::Sparkle, 0.7);
        }
        let said = self.amie.gave(&item, now);
        self.react(audio, &said, at, Some(PetSound::Trill), now);
    }

    /// A gift out of the drawer, into the room (`takeOut`), and she is glad you brought it out.
    pub fn takes_out(&mut self, audio: &mut Audio, item: &GiftItem, now: f64) {
        self.draws(false);
        let PetToys { gifts, room, random, .. } = &mut self.toys;
        gifts.take_out(item, room, random, &mut Vec::new());
        let at = gifts.out().last().map(|g| (g.x, g.y));
        audio.play(PetSound::Pop, 0.5);
        let said = self.amie.admired(item, now, true);
        self.answer(audio, said, at, Some(PetSound::Trill), now);
    }

    pub fn catalog(&self) -> &GiftCatalog {
        &self.catalog
    }

    /// How many times she has given a gift.
    pub fn times(&self, id: &str) -> i32 {
        self.had.times(id)
    }

    /// The gift looked at: the first of yours until another is, and the first of all while none is.
    pub fn looked(&self) -> GiftItem {
        let all = self.catalog.all();
        let chosen = self.looked.as_ref().and_then(|id| self.catalog.by_id(id));
        let first = || all.iter().find(|item| self.had.owned(&item.id)).or(all.first());
        chosen.or_else(first).cloned().expect("she always has something to give")
    }

    /// Looks at a gift in the drawer. Whether it is another.
    pub fn looks_at(&mut self, id: &str) -> bool {
        if self.looked().id == id {
            return false;
        }
        self.looked = Some(id.to_string());
        true
    }

    /// The drawer opened or shut.
    pub fn draws(&mut self, open: bool) {
        if open {
            (self.looked, self.turns) = (None, 0.0);
            self.leaves();
        } else {
            self.tiles.forget();
        }
        self.drawer = open;
    }

    // ---- the hand ----

    /// The gift in the hand, among those out.
    fn held_gift(&self) -> Option<usize> {
        self.toys.gifts.out().iter().position(|g| g.held)
    }

    /// The one arbiter: a press is a toy's, a slot's or hers, decided where it lands.
    pub fn press(&mut self, audio: &mut Audio, at: (f32, f32), finger: bool, time: i64) {
        let now = seconds(time);
        let on = self.lands_on(at);
        let mut press = Press { on, from: at, last: at, since: time, moved: 0.0, trail: Vec::new(), finger };
        press.follow(time, at);
        match &press.on {
            On::Gift(_) => {
                // A gift of hers in your hand: she talks about it, happy you are holding it.
                let Some(i) = self.toys.gifts.at(at.0, at.1).and_then(|on| match on {
                    GiftAt::Out(i) => Some(i),
                    GiftAt::Box => None,
                }) else {
                    return;
                };
                let Some(g) = self.toys.gifts.out_mut(i) else { return };
                g.held = true;
                let (item, over) = (g.item.clone(), (g.x, g.y - g.size * 0.6));
                if let Some(item) = item {
                    let said = self.amie.admired(&item, now, false);
                    self.answer(audio, said, Some(over), None, now);
                }
            }
            On::Her(..) => {
                // A hand on her holds her still.
                self.toys.her.touched();
                if finger {
                    self.touch.land(at, now);
                }
            }
            On::Toy { slot: false, kind: ToyKind::Yarn, .. } => self.toys.yarn.held = true,
            On::Toy { slot: false, kind: ToyKind::Mouse, .. } => self.toys.mouse.held = true,
            _ => {}
        }
        self.press = Some(press);
    }

    fn lands_on(&self, at: (f32, f32)) -> On {
        let toys = &self.toys;
        let (x, y) = at;
        // A gift or her box first, then the chest: they are in front of everything on the floor.
        match toys.gifts.at(x, y) {
            Some(GiftAt::Out(i)) => {
                let g = &toys.gifts.out()[i];
                return On::Gift((x - g.x, y - g.y));
            }
            Some(GiftAt::Box) => return On::Box,
            None => {}
        }
        let (floor, px, chest) = (toys.room.floor, self.place.px, &toys.gifts.chest);
        if (x - chest.x).abs() < chest.w * 0.62 && y > floor - chest.h * 1.2 && y < floor + 8.0 * px {
            return On::Chest;
        }
        let (yarn, mouse) = (&toys.yarn, &toys.mouse);
        if yarn.out && (x - yarn.x).hypot(y - yarn.y) < yarn.radius * 1.6 {
            return On::Toy { slot: false, kind: ToyKind::Yarn, taken: true };
        }
        if mouse.out && (x - mouse.x).abs() < mouse.length * 0.6 && (y - mouse.y).abs() < mouse.height() * 1.2 {
            return On::Toy { slot: false, kind: ToyKind::Mouse, taken: true };
        }
        if let Some(kind) = self.place.slot_at(at) {
            return On::Toy { slot: true, kind, taken: false };
        }
        match self.zone(at) {
            AmieZone::None => On::Floor(true),
            zone => On::Her(zone, false),
        }
    }

    /// The hand moved, a button or a finger down or not.
    pub fn moves(&mut self, audio: &mut Audio, at: (f32, f32), mouse: bool, time: i64) {
        let now = seconds(time);
        let px = self.place.px;
        if mouse {
            let far = self.hover.is_none_or(|(was, _)| (at.0 - was.0).hypot(at.1 - was.1) > 3.0 * px);
            if far {
                self.hover = Some((at, now));
            }
            // A mouse only passing over her pets her too, as it does Ai's face.
            let from = self.mouse.replace(at).filter(|from| *from != at && self.press.is_none());
            if let Some(from) = from {
                let (dx, dy) = ((at.0 - from.0) / px, (at.1 - from.1) / px);
                let said = self.amie.stroke(self.zone(at), dx, dy, now);
                self.answer(audio, said, Some(at), None, now);
            }
        }
        let Some(mut press) = self.press.take() else { return };
        let d = (at.0 - press.last.0, at.1 - press.last.1);
        press.moved += d.0.hypot(d.1);
        press.last = at;
        press.follow(time, at);
        let strayed = press.moved >= SLOP * px;
        match &mut press.on {
            On::Gift(grab) => {
                let to = (at.0 - grab.0, at.1 - grab.1);
                if let Some(g) = self.held_gift().and_then(|i| self.toys.gifts.out_mut(i)) {
                    (g.x, g.y) = to;
                }
            }
            On::Box | On::Chest => {}
            On::Floor(still) => {
                if self.nuzzle.is_some() {
                    self.nuzzle = Some(at);
                } else if press.moved > SLOP * px {
                    *still = false;
                }
            }
            On::Her(..) => {
                self.toys.her.touched();
                if press.finger {
                    self.touch.stroke(at, 22.0 * px, now);
                }
                if d != (0.0, 0.0) {
                    let zone = self.zone(at);
                    let said = self.amie.stroke(zone, d.0 / px, d.1 / px, now);
                    self.answer(audio, said, Some(at), None, now);
                    if zone == AmieZone::Head && now - self.last_heart > 0.35 {
                        self.last_heart = now;
                        self.burst(Some(at), 1, 0);
                    }
                }
            }
            On::Toy { kind, taken, .. } => {
                let kind = *kind;
                if !*taken && strayed {
                    *taken = true;
                    self.takes(audio, kind, at);
                }
                if *taken {
                    self.carries(audio, kind, at, strayed, now);
                }
            }
        }
        self.press = Some(press);
    }

    /// A toy taken from its slot once the hand moves.
    fn takes(&mut self, audio: &mut Audio, kind: ToyKind, at: (f32, f32)) {
        let facing = self.toward_her(at.0);
        let PetToys { yarn, mouse, wand, catnip, room, .. } = &mut self.toys;
        match kind {
            ToyKind::Yarn => {
                yarn.out = true;
                yarn.place(at.0, at.1);
                yarn.held = true;
            }
            ToyKind::Mouse => {
                mouse.out = true;
                mouse.facing = facing;
                mouse.place(at.0, at.1);
                mouse.held = true;
            }
            ToyKind::Feather => wand.take(at.0, at.1, room),
            ToyKind::Catnip => {
                (catnip.held, catnip.x, catnip.y) = (true, at.0, at.1);
                audio.play(PetSound::Rustle, 0.5);
            }
        }
    }

    /// The toy in the hand goes where the hand goes.
    fn carries(&mut self, audio: &mut Audio, kind: ToyKind, at: (f32, f32), strayed: bool, now: f64) {
        let PetToys { yarn, mouse, wand, catnip, room, .. } = &mut self.toys;
        match kind {
            ToyKind::Yarn => {
                (yarn.x, yarn.y) = (at.0, at.1.min(room.floor - yarn.radius));
                (yarn.vx, yarn.vy) = (0.0, 0.0);
            }
            ToyKind::Mouse => (mouse.x, mouse.y) = (at.0, at.1.min(room.floor - mouse.height() / 2.0)),
            ToyKind::Feather => {
                (wand.hx, wand.hy) = at;
                if strayed {
                    self.plays(audio, PLAY_WARM * 0.5, now);
                }
            }
            ToyKind::Catnip => (catnip.x, catnip.y) = at,
        }
    }

    /// The hand let go.
    pub fn lets_go(&mut self, app: &mut App, audio: &mut Audio, time: i64) {
        let Some(press) = self.press.take() else { return };
        let now = seconds(time);
        let strayed = press.moved >= SLOP * self.place.px;
        let thrown = press.speed();
        match press.on {
            On::Gift(_) => self.lets_go_of_gift(audio, strayed, thrown, now),
            // The box: a tap opens it, once it is made. The chest: a tap opens its drawer.
            On::Box if !strayed => self.opens(app, audio, None, now),
            On::Chest if !strayed => self.draws(true),
            On::Box | On::Chest => {}
            On::Floor(_) => self.nuzzle = None,
            On::Her(zone, hugged) => {
                self.touch.at = None;
                if !hugged && !strayed {
                    let said = self.amie.tap(zone, now);
                    self.answer(audio, said, Some(press.from), None, now);
                }
            }
            On::Toy { slot, kind, taken } => {
                self.lets_go_of_toy(audio, (slot, kind, taken), strayed, thrown, now);
            }
        }
    }

    fn lets_go_of_gift(&mut self, audio: &mut Audio, strayed: bool, thrown: (f32, f32), now: f64) {
        let Some(i) = self.held_gift() else { return };
        if strayed {
            let PetToys { gifts, room, random, .. } = &mut self.toys;
            // Into the chest over it, else thrown.
            if gifts.release(i, thrown, room, random, &mut Vec::new()) {
                self.stores(audio, now);
            } else {
                self.plays(audio, PLAY_WARM, now);
            }
            return;
        }
        // A tap on a gift: a little toss toward her.
        let unit = self.toys.room.unit;
        let way = self.toys.gifts.out().get(i).map_or(1.0, |g| self.toward_her(g.x));
        if let Some(g) = self.toys.gifts.out_mut(i) {
            g.held = false;
            (g.vx, g.vy) = (way * 240.0 * unit, -720.0 * unit);
            g.w = V3::of(0.0, 4.0 * f64::from(way), 0.0);
        }
        self.plays(audio, PLAY_WARM, now);
    }

    /// A gift put away in the chest.
    fn stores(&mut self, audio: &mut Audio, now: f64) {
        audio.play(PetSound::Rustle, 0.5);
        audio.play(PetSound::Pop, 0.3);
        let (said, head) = (self.amie.stored(now), self.head());
        self.answer(audio, said, Some(head), None, now);
    }

    fn lets_go_of_toy(
        &mut self,
        audio: &mut Audio,
        (slot, kind, taken): (bool, ToyKind, bool),
        strayed: bool,
        thrown: (f32, f32),
        now: f64,
    ) {
        let unit = self.toys.room.unit;
        match kind {
            ToyKind::Yarn if taken && strayed => {
                let PetToys { yarn, room, random, .. } = &mut self.toys;
                yarn.release(thrown.0, thrown.1, room, random);
                if thrown.0.hypot(thrown.1) > 600.0 * unit {
                    audio.play(PetSound::Swish, 0.4);
                }
            }
            ToyKind::Mouse if taken && strayed => self.toys.mouse.release(thrown.0, thrown.1, &self.toys.room),
            ToyKind::Feather if taken => {
                self.toys.wand.held = false;
                return;
            }
            // The bag let go: back in its slot; what was poured stays on the floor.
            ToyKind::Catnip if taken => {
                self.toys.catnip.held = false;
                return;
            }
            // A tap on a toy in the room: the yarn hops toward her, the mouse is wound again.
            ToyKind::Yarn if !slot => {
                let way = self.toward_her(self.toys.yarn.x);
                let yarn = &mut self.toys.yarn;
                yarn.held = false;
                (yarn.vx, yarn.vy) = (way * 260.0 * unit, -700.0 * unit);
            }
            ToyKind::Mouse if !slot => {
                self.toys.mouse.held = false;
                self.toys.mouse.facing = self.toward_her(self.toys.mouse.x);
                self.wind(audio);
            }
            // A tap on a slot: a toy out to her, or back in the box.
            ToyKind::Yarn => {
                let (x, y) = self.place.rest(kind);
                let PetToys { yarn, room, random, .. } = &mut self.toys;
                yarn.out = !yarn.out;
                if !yarn.out {
                    return;
                }
                yarn.place(x, y);
                yarn.release((room.middle() - x) * 1.5, -1100.0 * unit, room, random);
            }
            ToyKind::Mouse => {
                let (x, _) = self.place.rest(kind);
                let facing = self.toward_her(x);
                let PetToys { mouse, room, .. } = &mut self.toys;
                mouse.out = !mouse.out;
                if !mouse.out {
                    return;
                }
                mouse.facing = facing;
                let across = x.min(room.right - mouse.length).max(room.left + mouse.length);
                mouse.place(across, room.floor - mouse.height() / 2.0);
                self.wind(audio);
            }
            // A tap on the bag: a pinch shaken out in front of her.
            ToyKind::Catnip => {
                let way = self.toward_her(self.toys.room.her_x);
                let PetToys { catnip, room, random, .. } = &mut self.toys;
                let at = room.her_x - way * room.reach * 2.0;
                if catnip.sprinkle(at, room.head_y(), 24, room, random) == 0 {
                    return;
                }
                audio.play(PetSound::Rustle, 0.6);
            }
            ToyKind::Feather => return,
        }
        self.plays(audio, PLAY_WARM, now);
    }

    /// The pointer left the window.
    pub fn leaves(&mut self) {
        (self.mouse, self.hover) = (None, None);
    }

    /// A finger taken from the glass by the system: what it held is let go of where it is, and nothing is tapped.
    pub fn loses(&mut self) {
        let held = self.held_gift();
        let PetToys { yarn, mouse, wand, catnip, gifts, .. } = &mut self.toys;
        (yarn.held, mouse.held, wand.held, catnip.held) = (false, false, false, false);
        if let Some(g) = held.and_then(|i| gifts.out_mut(i)) {
            g.held = false;
        }
        (self.press, self.nuzzle, self.touch.at) = (None, None, None);
    }

    /// Whether this finger is the one that has her: the first down, until it lifts.
    pub fn takes_finger(&mut self, id: i32, phase: FingerPhase) -> bool {
        match phase {
            FingerPhase::Down => *self.finger.get_or_insert(id) == id,
            FingerPhase::Moved => self.finger == Some(id),
            FingerPhase::Up | FingerPhase::Cancelled => self.finger.take_if(|mine| *mine == id).is_some(),
        }
    }

    /// Whether a hand holds something, for the paw drawn pressed.
    pub fn pressed(&self) -> bool {
        self.press.is_some()
    }

    // ---- the clocks ----

    /// A step of everything that is due at `time`. Whether anything is to be drawn again.
    pub fn tick(&mut self, app: &mut App, audio: &mut Audio, time: i64) -> bool {
        audio.follow();
        self.clocks.ticked = time;
        let now = seconds(time);
        let awake = app.ambient.awake(time);
        let mut again = false;
        if awake {
            if std::mem::take(&mut self.clocks.held) {
                // Her mind holds with her room and her face: the time held is none she was left alone.
                let held = seconds(time - self.clocks.here);
                self.amie.rested(held);
                self.mood_until += held;
                if let Some((_, since)) = &mut self.new_gift {
                    *since += held;
                }
                (self.clocks.framed, self.clocks.mind) = (None, time + MIND_MS);
            }
            self.clocks.here = time;
            again |= self.moves_on(audio, time);
            if time >= self.clocks.aura {
                if self.drawer {
                    self.turns += (time - self.clocks.turned).clamp(0, AURA_MS * 2) as f32 / 1000.0;
                }
                self.clocks.turned = time;
                self.aura = (time % 1_000_000) as f32 / 1000.0;
                let calm = !self.toys.moving() && self.particles.live().is_empty();
                self.clocks.aura = time + if calm { AURA_MS } else { FRAME_MS };
                again = true;
            }
            if time >= self.clocks.mind {
                self.clocks.mind = time + MIND_MS;
                again |= self.thinks(audio, now);
            }
        } else {
            self.clocks.held = true;
        }
        again |= self.held_still(audio, time);
        // Her line is typed to its end, a burst fades and a finger's marks go, whoever is there.
        let units = i32::try_from(chessy_type::layout(&self.line).units()).unwrap_or(i32::MAX);
        let typed = (((now - self.line_at) * TYPED) as i32).clamp(0, units);
        again |= std::mem::replace(&mut self.typed, typed) != typed;
        if self.particles.live().is_empty() {
            self.clocks.particles = None;
        } else {
            let since = self.clocks.particles.replace(time).map_or(1.0 / 60.0, |last| (time - last) as f32 / 1000.0);
            self.particles.step(since);
            again = true;
        }
        again |= self.touch.live(now);
        again | self.looks(app, time)
    }

    /// A press held still: a hug on her, and on the floor a call.
    fn held_still(&mut self, audio: &mut Audio, time: i64) -> bool {
        let slop = SLOP * self.place.px;
        let Some(press) = &mut self.press else { return false };
        let (held, now) = (seconds(time - press.since), seconds(time));
        match &mut press.on {
            On::Her(_, hugged) if !*hugged && press.moved < slop && held >= HOLD => {
                *hugged = true;
                let from = press.from;
                let said = self.amie.hold(self.zone(from), now);
                self.answer(audio, said, Some(from), None, now)
            }
            On::Floor(true) if self.nuzzle.is_none() && press.moved <= slop && held > NUZZLE_HOLD => {
                self.nuzzle = Some(press.last);
                true
            }
            _ => false,
        }
    }

    /// The room's own step (`roomClock`), when it is due.
    fn moves_on(&mut self, audio: &mut Audio, time: i64) -> bool {
        if time < self.clocks.room {
            return false;
        }
        if self.toys.moving() {
            let since = self.clocks.framed.map_or(1.0 / 60.0, |last| (time - last) as f32 / 1000.0);
            self.clocks.framed = Some(time);
            self.advance(audio, since, seconds(time));
        } else {
            self.clocks.framed = None;
            self.advance(audio, 0.1, seconds(time));
        }
        self.clocks.room = time + if self.toys.moving() { FRAME_MS } else { STILL_MS };
        true
    }

    /// `advance`: she and the toys go on by `dt` seconds; what happens, she answers and it sounds.
    fn advance(&mut self, audio: &mut Audio, dt: f32, now: f64) {
        self.toys.her.silly = self.amie.high(now);
        // A hand held still: a press on the floor, or the mouse left resting in the room and off her.
        let [left, top, side] = self.at();
        let resting = self.hover.filter(|((x, y), since)| {
            let on_her = (left..=left + side).contains(x) && (top..=top + side).contains(y);
            now - since > NUZZLE_REST && *y < self.toys.room.floor && !on_her
        });
        let hand = self.nuzzle.or(resting.map(|(at, _)| at));
        match hand.filter(|_| !self.drawer) {
            Some((x, _)) => self.toys.her.snuggle(x),
            None => self.toys.her.unsnuggle(),
        }
        if let Some(hand) = hand.filter(|_| self.toys.her.rubbing()) {
            if now - self.last_purr > 1.5 {
                self.last_purr = now;
                audio.play(PetSound::Purr, 0.55);
            }
            let said = self.amie.snuggled(now);
            if !self.answer(audio, said, Some(hand), Some(PetSound::Purr), now) && now - self.last_heart > 1.1 {
                self.last_heart = now;
                self.burst(Some(hand), 1, 1);
            }
        }
        for e in self.toys.step(dt) {
            let at = (e.x, e.y);
            match e.hit {
                ToyHit::Bounce => {
                    let soft = if e.kind == Some(ToyKind::Mouse) { 0.5 } else { 0.9 };
                    audio.play(PetSound::Thud, e.strength * soft);
                }
                ToyHit::Swish => {
                    audio.play(PetSound::Swish, e.strength * 0.55);
                }
                ToyHit::Pounce => {
                    audio.play(PetSound::Mrrp, 0.7);
                }
                ToyHit::Land => {
                    audio.play(PetSound::Land, e.strength * 0.8);
                }
                ToyHit::Bit => {
                    audio.play(PetSound::Nom, 0.9);
                    self.burst(Some(at), 0, 4);
                }
                ToyHit::Missed => {
                    audio.play(PetSound::Snap, 0.6);
                }
                ToyHit::Caught => {
                    audio.play(PetSound::Boing, 0.8);
                    self.burst(Some(at), 1, 5);
                }
                ToyHit::Near => {}
                ToyHit::Pour => {
                    audio.play(PetSound::Rustle, 0.2 * e.strength);
                    self.plays(audio, PLAY_WARM * 0.7, now);
                }
                // Down in the catnip: it has her, or she has had enough for now and says so.
                ToyHit::Roll if self.amie.nip_refill(now) <= 0.0 => {
                    audio.play(PetSound::Rustle, 0.8);
                    let (said, head) = (self.amie.nip(now), self.head());
                    let voice = if said.mood == Expression::Love { PetSound::Nyaa } else { PetSound::Hmph };
                    self.react(audio, &said, Some(head), Some(voice), now);
                }
                ToyHit::Roll => {
                    audio.play(PetSound::Trill, 0.6);
                }
                // She reached the hand and rubs against it.
                ToyHit::Snuggle => {
                    self.last_purr = now;
                    audio.play(PetSound::Purr, 0.55);
                    self.burst(Some(at), 2, 1);
                }
                ToyHit::Stored => self.stores(audio, now),
            }
            let said = self.amie.toy(e.kind, e.hit, now);
            let voice = (e.hit == ToyHit::Caught).then_some(PetSound::Giggle);
            self.answer(audio, said, Some(at), voice, now);
        }
        if !self.toys.mouse.out || self.toys.mouse.wound <= 0.0 {
            audio.cut(self.scurry);
            self.scurry = 0;
        }
    }

    /// Her mind's beat: left alone she wonders where you went, then dozes; catnip has beats of its own; a worn face goes back
    /// to listening; and every heart full, she makes you something.
    fn thinks(&mut self, audio: &mut Audio, now: f64) -> bool {
        let said = self.amie.idle(now);
        let voice = (said.is_some() && self.amie.high(now) > 0.0)
            .then(|| if self.dice.next_boolean() { PetSound::Nyaa } else { PetSound::Giggle });
        let head = self.head();
        let mut again = self.answer(audio, said, Some(head), voice, now);
        if now > self.mood_until && self.mood != Expression::Sleeping {
            again |= std::mem::replace(&mut self.mood, Expression::Listening) != Expression::Listening;
        }
        let refill = self.amie.nip_refill(now).ceil() as i32;
        again |= std::mem::replace(&mut self.refill, refill) != refill;
        if self.amie.gift_due(now) && self.toys.gifts.made_box().is_none() && !self.drawer {
            self.makes(audio, now);
            again = true;
        }
        if self.new_gift.as_ref().is_some_and(|(_, since)| now - since > NEW_FOR) {
            self.new_gift = None;
            again = true;
        }
        again
    }

    /// Her face's own step: she watches the toy in play, or your hand.
    fn looks(&mut self, app: &App, time: i64) -> bool {
        let worn = if self.toys.her.mouth_open() { Expression::Found } else { self.mood };
        self.her.says((seconds(time) < self.talks_until).then_some(""));
        let [x, y, side] = self.at();
        self.her.stands_at([x + side / 2.0, y + side * 0.45, side]);
        // Her room's walks and leaps carry her whole figure: her hair and her bell feel them, in her sheet's pixels.
        let (hop, (_, sink)) = (self.toys.her.hop(), self.toys.her.rolled());
        let sheet = self.place.sheet;
        self.her.rig().carry(self.toys.room.her_x / sheet, (sink - hop) / sheet);
        let settled = app.ambient.awake(time) || self.her.settles(&app.ambient).is_some();
        settled && self.her.tick(time, &app.ambient, worn, self.toys.focus().or(self.mouse))
    }

    /// When the next of them is due.
    pub fn wakes(&self, app: &App, time: i64) -> Option<i64> {
        let mut next: Option<i64> = None;
        let mut sooner = |at: i64| next = Some(next.map_or(at, |next| next.min(at)));
        if app.ambient.awake(time) {
            let c = &self.clocks;
            [c.room, c.aura, c.mind, self.her.due()].into_iter().for_each(&mut sooner);
        } else {
            self.her.settles(&app.ambient).into_iter().for_each(&mut sooner);
        }
        let units = i32::try_from(chessy_type::layout(&self.line).units()).unwrap_or(i32::MAX);
        let marks = self.touch.at.is_some() || !self.touch.prints.is_empty() || !self.touch.ripples.is_empty();
        if self.typed < units || !self.particles.live().is_empty() || marks {
            sooner(self.clocks.ticked + FRAME_MS);
        }
        if let Some(press) = &self.press {
            let waits = match press.on {
                On::Her(_, false) => Some(HOLD),
                On::Floor(true) if self.nuzzle.is_none() => Some(NUZZLE_HOLD),
                _ => None,
            };
            if let Some(waits) = waits.filter(|_| press.moved <= SLOP * self.place.px) {
                sooner(press.since + (waits * 1000.0) as i64 + 1);
            }
        }
        next
    }
}
