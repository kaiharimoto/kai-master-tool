//! The light on the cards' foil (`NeueCard.kt`): each card's own, following the pointer over it and settling back when it
//! goes (`FollowLight`), and a phone's tilt, which every card no hand is over takes. It is read as a card is painted and
//! nowhere else, so a pointer that moves draws the page again and lays nothing out; and a card whose light stands still is
//! kept as it was drawn (`HoloCache`), so only the ones the light moves on are shaded anew.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use neue_kit::part;
use skia_safe::{Contains, Image};

use crate::faces::Slot;
use crate::foil::Mask;
use crate::motion::{ease, gone};

/// `NuMotion.BASE`: how long the light takes to where it is going, in milliseconds.
const OVER: i64 = 180;

/// The masks kept (`NameMasks.CAPACITY`, `BUDGET`): as many cards, and as many bytes.
const MASKS: usize = 600;
const MASK_BYTES: usize = 24 * 1024 * 1024;

/// A place across a card, or a light on it: -1 to 1 each way, nought in the middle.
pub(crate) type At = (f32, f32);

/// One card's light: where the pointer is over it, and the light on its way there.
#[derive(Debug, Clone, Copy, Default)]
struct Light {
    feel: Option<At>,
    from: At,
    to: At,
    at: At,
    since: Option<i64>,
}

impl Light {
    fn moving(&self) -> bool {
        self.at != self.to
    }

    fn feel(&mut self, feel: Option<At>) {
        self.feel = feel;
        let to = feel.unwrap_or_default();
        if to != self.to {
            (self.from, self.to, self.since) = (self.at, to, None);
        }
    }

    fn step(&mut self, time: i64) {
        let since = *self.since.get_or_insert(time);
        let gone = gone(time, since, OVER);
        self.at = if gone >= 1.0 {
            self.to
        } else {
            let k = ease(gone);
            (self.from.0 + (self.to.0 - self.from.0) * k, self.from.1 + (self.to.1 - self.from.1) * k)
        };
    }
}

/// What a kept face was drawn from: its picture, its size, its light, and how it is foiled and named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Key {
    pub picture: u32,
    pub ground: Option<skia_safe::Color>,
    pub size: (i32, i32),
    /// The part of it that is kept, in its own pixels: all of it, or what showed of one that hangs over an edge.
    pub part: [i32; 4],
    /// Whether it was drawn in a layer of its own, where nothing of the page is behind it.
    pub faded: bool,
    pub light: Option<(u32, u32)>,
    pub shine: crate::foil::Shine,
    pub lies: Lies,
}

/// How a face lies on what it is drawn on, but for how many whole pixels along: how it is turned and scaled, and the part of a
/// pixel it is off the grid by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Lies([u32; 6]);

impl Lies {
    /// Of what `matrix` draws from the corner `at`, and the whole pixel that corner lies in.
    pub(crate) fn of(matrix: &skia_safe::Matrix, at: At) -> (Lies, (i32, i32)) {
        let corner = matrix.map_point(at);
        let whole = (corner.x.floor(), corner.y.floor());
        let part = [corner.x - whole.0, corner.y - whole.1];
        let turned = [matrix.scale_x(), matrix.skew_x(), matrix.skew_y(), matrix.scale_y()];
        let [a, b, c, d] = turned.map(f32::to_bits);
        (Lies([a, b, c, d, part[0].to_bits(), part[1].to_bits()]), (whole.0 as i32, whole.1 as i32))
    }

    /// Whether it lies as it was laid out, on whole pixels.
    pub(crate) fn upright(self) -> bool {
        self.0 == [1.0f32, 0.0, 0.0, 1.0, 0.0, 0.0].map(f32::to_bits)
    }
}

/// A face as it came out, and where its corner is from the whole pixel its card's lies in.
pub(crate) type Drawn = (Image, (i32, i32));

/// The faces kept, as many bytes of them: three times what the builder shows on a screen of 3840 by 2160. One that is on the
/// page is never let go of.
const FACE_BYTES: usize = 64 * 1024 * 1024;
/// How many paintings one that is no longer on the page is kept for.
const FACE_PAINTS: u64 = 600;

/// The faces kept, one a card: what each was drawn from, and the painting it was last put down in.
#[derive(Default)]
struct Kept {
    faces: Vec<(Slot, Key, Drawn, u64)>,
    bytes: usize,
}

fn bytes((image, _): &Drawn) -> usize {
    image.image_info().compute_min_byte_size()
}

impl Kept {
    fn retain(&mut self, stays: impl Fn(&Slot, u64) -> bool) {
        self.faces.retain(|(slot, _, _, used)| stays(slot, *used));
        self.bytes = self.faces.iter().map(|(_, _, drawn, _)| bytes(drawn)).sum();
    }
}

/// How many frames the foil of a card that floats is drawn from the sheet it was last shaded on: the light on it is that far
/// behind at most, which nobody sees, and a deck of them is shaded a few cards a frame and not all.
const SHEET: u32 = 10;

/// The foil of a card afloat, alone on nothing, shaded for the light it had: what it was shaded from, and how many frames more
/// it does for. None while its first is still to come, and the card is shaded where it stands.
struct Sheet {
    slot: Slot,
    of: Key,
    left: u32,
    image: Option<Image>,
}

/// How a card afloat is foiled this frame.
pub(crate) enum Foil {
    /// Where it stands.
    Here,
    /// On a new sheet.
    Anew,
    /// From the sheet it has.
    Kept(Image),
}

/// How a card is lit, as it is painted.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Lit {
    pub light: Option<At>,
    /// Whether it stands still.
    pub still: bool,
    /// One that leans is shaded a frame in so many ([`Lights::afloat`]), and is drawn otherwise in any: a number for this one.
    turn: Option<u64>,
}

impl PartialEq for Lit {
    fn eq(&self, other: &Self) -> bool {
        let bits = |light: Option<At>| light.map(|(x, y)| (x.to_bits(), y.to_bits()));
        (bits(self.light), self.still, self.turn) == (bits(other.light), other.still, other.turn)
    }
}

/// Every card's light, and what is kept of the cards drawn.
#[derive(Default)]
pub struct Lights {
    cards: RefCell<Vec<(Slot, Light)>>,
    /// The foiled cards as last painted, the topmost last: where each is, and how much of it can be seen.
    drawn: RefCell<Vec<(Slot, skia_safe::Rect, skia_safe::Rect)>>,
    /// Where the page itself stands on what it is painted on.
    page: RefCell<skia_safe::Matrix>,
    /// The boxes painted, in pixels of what the page is painted on, while only a part of it is (`neue_kit::part`).
    partly: RefCell<Option<Vec<skia_safe::IRect>>>,
    /// The page was laid out since: what was painted before it may be gone.
    stale: Cell<bool>,
    /// The page says where its cards stand ([`Lights::asks`]): painting them tells nothing.
    told: Cell<bool>,
    pointer: Cell<Option<At>>,
    /// It moved before the page was painted again.
    moved: Cell<bool>,
    over: Cell<Option<Slot>>,
    /// Where the pointer is on the page, over a card or not; and whether something drawn follows it there ([`Lights::hand`]).
    hand: Cell<Option<At>>,
    follows: Cell<bool>,
    tilt: Cell<Option<At>>,
    /// The tilt the cards are lit by, which is held while a card shown full screen covers them: a light nobody can see is
    /// every card painted fifty times a second.
    shown: Cell<Option<At>>,
    held: Cell<bool>,
    /// The light each card's lean catches, for the ones that lean ([`Lights::leans`]).
    leans: RefCell<Vec<(Slot, At)>>,
    repaint: Cell<bool>,
    /// How many times the page was painted.
    paintings: Cell<u64>,
    faces: RefCell<Kept>,
    /// How many times a card was shaded and not put down from what was kept.
    anew: Cell<u64>,
    /// The sheets of the cards afloat.
    sheets: RefCell<Vec<Sheet>>,
    masks: RefCell<Masks>,
}

/// A name as it was read, none where there is none, and when it was last asked for.
type Read = (Option<Rc<Mask>>, u64);

/// `NameMasks`' cache: the names read, by picture and width, the one read longest ago let go first. One with no letters is
/// remembered too.
#[derive(Default)]
struct Masks {
    kept: HashMap<(i32, i32), Read>,
    bytes: usize,
    clock: u64,
}

impl Lights {
    /// The page laid out anew. The faces kept stay: it is laid out several times between two paintings.
    pub(crate) fn laid_out(&self) {
        self.stale.set(true);
        self.told.set(false);
        self.follows.set(false);
        self.leans.replace(Vec::new());
    }

    /// The page is painted on `canvas` from here on, as it stands there.
    pub fn paints(&self, canvas: &skia_safe::Canvas) {
        *self.page.borrow_mut() = canvas.local_to_device_as_3x3();
        self.partly.replace(None);
        let now = self.paintings.get() + 1;
        self.paintings.set(now);
        if now.is_multiple_of(FACE_PAINTS / 10) {
            self.faces.borrow_mut().retain(|_, used| used + FACE_PAINTS >= now);
        }
    }

    /// The page is asked how it stands, and says of every card on it where that is: what was known of them is forgotten.
    pub fn asks(&self) {
        self.told.set(true);
        self.stale.set(false);
        self.drawn.replace(Vec::new());
    }

    /// It could not say, or is painted without being asked: painting a card tells where it stands.
    pub fn is_not_told(&self) {
        self.told.set(false);
    }

    /// The card in `slot` stands at `bounds` on the page, `seen` of it within what clips it, over those that said so before.
    pub(crate) fn stands(&self, slot: Slot, bounds: skia_safe::Rect, seen: skia_safe::Rect) {
        let mut drawn = self.drawn.borrow_mut();
        drawn.retain(|(other, ..)| *other != slot);
        drawn.push((slot, bounds, seen));
    }

    /// Only `boxes` of the page are painted from here on, as it was laid out and painted before: every card on it is where it was.
    pub fn paints_in(&self, boxes: &[skia_safe::IRect]) {
        self.partly.replace(Some(boxes.to_vec()));
    }

    /// The part of the page is painted.
    pub fn painted_in(&self) {
        self.partly.replace(None);
    }

    /// Whether all of the box `left`, `top`, `right`, `bottom` is painted now: what stands under a card is there to be read back. In a
    /// page painted in part it is only inside its boxes.
    pub(crate) fn is_whole(&self, (left, top, right, bottom): (i32, i32, i32, i32)) -> bool {
        let own = skia_safe::IRect::new(left, top, right, bottom);
        self.partly.borrow().as_ref().is_none_or(|boxes| boxes.iter().any(|one| one.contains(own)))
    }

    /// How the card in `slot` would be lit now ([`Lights::on`]).
    pub(crate) fn lit(&self, slot: Slot, eased: bool) -> Lit {
        let (light, still) = self.on(slot, eased);
        let leans = self.leans.borrow().iter().any(|(other, _)| *other == slot);
        Lit { light, still, turn: leans.then(part::another) }
    }

    /// A foiled card painted at `bounds`, `seen` of it within what clips it, in the layer `at` on what the page is painted on.
    pub(crate) fn painted(&self, slot: Slot, bounds: skia_safe::Rect, seen: skia_safe::Rect, at: &skia_safe::Matrix) {
        if self.told.get() {
            return;
        }
        let within = self.page.borrow().invert().map(|back| skia_safe::Matrix::concat(&back, at)).unwrap_or_default();
        let on = |r: skia_safe::Rect| if within.is_identity() { r } else { within.map_rect(r).0 };
        let (bounds, seen) = (on(bounds), if seen.is_empty() { seen } else { on(seen) });
        let mut drawn = self.drawn.borrow_mut();
        if self.stale.replace(false) {
            *drawn = Vec::new();
        }
        drawn.retain(|(other, ..)| *other != slot);
        drawn.push((slot, bounds, seen));
    }

    /// Everything painted before it is covered: the pointer finds none of it.
    pub(crate) fn covered(&self) {
        self.stale.set(false);
        self.drawn.replace(Vec::new());
    }

    /// The pointer is at `at` on the page, whatever is under it.
    pub(crate) fn held_at(&self, at: Option<At>) {
        if self.hand.replace(at) != at && self.follows.get() {
            self.repaint.set(true);
        }
    }

    /// Where the pointer is on the page, asked by what is drawn after it: it is painted again when the pointer moves.
    pub(crate) fn hand(&self) -> Option<At> {
        self.follows.set(true);
        self.hand.get()
    }

    /// The light the lean of the card in `slot` catches, as it is painted; none for one that does not lean.
    pub(crate) fn leans(&self, slot: Slot, light: Option<At>) {
        let mut leans = self.leans.borrow_mut();
        leans.retain(|(other, _)| *other != slot);
        leans.extend(light.map(|light| (slot, light)));
        if light.is_none() {
            self.sheets.borrow_mut().retain(|sheet| sheet.slot != slot);
        }
    }

    /// The card in `slot` tipped that much more, as it is painted after what else leans it.
    pub(crate) fn tips(&self, slot: Slot, (x, y): At) {
        let was = self.leans.borrow().iter().find(|(other, _)| *other == slot).map_or((0.0, 0.0), |(_, light)| *light);
        self.leans(slot, Some(((was.0 + x).clamp(-1.0, 1.0), (was.1 + y).clamp(-1.0, 1.0))));
    }

    /// How the card in `slot` is foiled in this frame, `key` what it is drawn from: one that floats from a sheet that is shaded
    /// anew every so often, each in a frame of its own, and any other where it stands.
    pub(crate) fn afloat(&self, slot: Slot, key: &Key) -> Foil {
        if self.leans.borrow().iter().all(|(other, _)| *other != slot) {
            return Foil::Here;
        }
        let of = Key { light: None, part: [0; 4], faded: false, lies: Lies::default(), ..*key };
        let mut sheets = self.sheets.borrow_mut();
        let turn = u32::try_from(sheets.len()).unwrap_or(0) % SHEET;
        let Some(sheet) = sheets.iter_mut().find(|sheet| sheet.slot == slot) else {
            sheets.push(Sheet { slot, of, left: turn, image: None });
            return Foil::Here;
        };
        if sheet.of != of {
            (sheet.of, sheet.image) = (of, None);
            return Foil::Here;
        }
        if sheet.left == 0 {
            return Foil::Anew;
        }
        sheet.left -= 1;
        sheet.image.clone().map_or(Foil::Here, Foil::Kept)
    }

    /// The sheet the card in `slot` was shaded on.
    pub(crate) fn shaded(&self, slot: Slot, image: Image) {
        if let Some(sheet) = self.sheets.borrow_mut().iter_mut().find(|sheet| sheet.slot == slot) {
            (sheet.image, sheet.left) = (Some(image), SHEET - 1);
        }
    }

    /// The card the pointer is over, and where across it.
    fn hit(&self) -> Option<(Slot, At)> {
        let (x, y) = self.pointer.get()?;
        let drawn = self.drawn.borrow();
        let (slot, card, _) =
            drawn.iter().rev().find(|(.., s)| x >= s.left && x < s.right && y >= s.top && y < s.bottom)?;
        let (width, height) = (card.width().max(1.0), card.height().max(1.0));
        Some((*slot, ((x - card.left) / width * 2.0 - 1.0, (y - card.top) / height * 2.0 - 1.0)))
    }

    /// The pointer is at `at`, or on no card: the light goes to the card under it, and the last one's back. The move that
    /// brings it onto a card only says that it is there (Compose's `Enter`): the light follows from the next.
    pub(crate) fn point(&self, at: Option<At>) {
        let moved = self.pointer.replace(at) != at;
        self.find(moved);
    }

    /// What is under a pointer that did not move, once the page is painted again.
    pub fn settle(&self) {
        self.find(false);
    }

    fn find(&self, moved: bool) {
        // Laid out and not painted yet: where the cards stand is not known, and every light stays as it is.
        let moved = moved || self.moved.take();
        if self.stale.get() && self.pointer.get().is_some() {
            self.moved.set(moved);
            return;
        }
        let hit = self.hit();
        let mut lights = self.cards.borrow_mut();
        let over = self.over.replace(hit.map(|(slot, _)| slot));
        if let Some(gone) = over.filter(|slot| hit.is_none_or(|(now, _)| now != *slot))
            && let Some((_, light)) = lights.iter_mut().find(|(slot, _)| *slot == gone)
        {
            light.feel(None);
            self.repaint.set(true);
        }
        let Some((slot, feel)) = hit else { return };
        let at = lights.iter().position(|(other, _)| *other == slot).unwrap_or_else(|| {
            lights.push((slot, Light::default()));
            lights.len() - 1
        });
        let light = &mut lights[at].1;
        let follows = if over == Some(slot) { moved || light.feel.is_some() } else { false };
        if follows && light.feel != Some(feel) {
            light.feel(Some(feel));
            self.repaint.set(true);
        }
    }

    /// A frame at `time`: every light on its way a step further, and the ones back at rest forgotten.
    pub(crate) fn step(&self, time: i64) {
        let mut lights = self.cards.borrow_mut();
        for (_, light) in lights.iter_mut().filter(|(_, light)| light.moving()) {
            light.step(time);
            self.repaint.set(true);
        }
        lights.retain(|(_, light)| light.feel.is_some() || light.moving());
    }

    /// Whether a light is on its way: the next frame is wanted.
    pub(crate) fn moving(&self) -> bool {
        self.cards.borrow().iter().any(|(_, light)| light.moving())
    }

    /// How a phone is tipped, or none where nothing says.
    pub fn tip(&self, tilt: Option<At>) {
        if self.tilt.replace(tilt) != tilt {
            self.repaint.set(true);
        }
        if !self.held.get() {
            self.shown.set(tilt);
        }
    }

    /// How the phone is tipped, for the card shown full screen.
    pub(crate) fn tilt(&self) -> Option<At> {
        self.tilt.get()
    }

    /// The light on the cards held where it is, while a card shown full screen covers them, or let go again.
    pub(crate) fn hold(&self, held: bool) {
        self.held.set(held);
        if !held {
            self.shown.set(self.tilt.get());
        }
    }

    /// The page is to be painted again, with nothing laid out.
    pub(crate) fn again(&self) {
        self.repaint.set(true);
    }

    /// Whether the cards are to be painted again with nothing laid out, since this was last asked.
    pub fn take_repaint(&self) -> bool {
        self.repaint.take()
    }

    /// The light on the card in `slot`: the phone's tilt while no pointer is over it, else its own, where it has come to
    /// (`eased`, the holographic foil's) or where the pointer is; and what its lean catches with it. And whether it stands
    /// still.
    pub(crate) fn on(&self, slot: Slot, eased: bool) -> (Option<At>, bool) {
        let lights = self.cards.borrow();
        let light = lights.iter().find(|(other, _)| *other == slot).map(|(_, light)| *light).unwrap_or_default();
        // The card shown full screen turns with the tilt itself.
        let tilt = if slot == Slot::Shown { None } else { self.shown.get() };
        let (own, still) = match tilt.filter(|_| light.feel.is_none()) {
            Some(tilt) => (Some(tilt), false),
            None if eased => (Some(light.at), light.feel.is_none() && !light.moving()),
            None => (light.feel, light.feel.is_none()),
        };
        let lean = self.leans.borrow().iter().find(|(other, _)| *other == slot).map(|(_, lean)| *lean);
        // A card that can lean is lit where it lies flat, so the classic foil shimmers in the middle of every card of the deck
        // and the pool; one that cannot is lit by the pointer alone.
        let flat = matches!(slot, Slot::Deck(..) | Slot::Pool(_) | Slot::Carried).then_some((0.0, 0.0));
        match (own, lean.or(flat)) {
            (own, None) => (own, still),
            (None, lit) => (lit, still && lean.is_none()),
            (own, _) if lean.is_none() => (own, still),
            (Some(own), Some(lean)) => {
                let both = ((own.0 + lean.0).clamp(-1.0, 1.0), (own.1 + lean.1).clamp(-1.0, 1.0));
                (Some(both), false)
            }
        }
    }

    /// The face kept for `slot`, when it was drawn from `key`.
    pub(crate) fn kept(&self, slot: Slot, key: &Key) -> Option<Drawn> {
        let mut kept = self.faces.borrow_mut();
        let (_, _, drawn, used) = kept.faces.iter_mut().find(|(other, was, ..)| *other == slot && was == key)?;
        *used = self.paintings.get();
        Some(drawn.clone())
    }

    /// A card is shaded: how many were so far is what [`Lights::shaded_anew`] says.
    pub(crate) fn shades(&self) {
        self.anew.set(self.anew.get() + 1);
    }

    /// How many times a card was shaded and not put down from what was kept, which is most of what a page costs a processor.
    #[must_use]
    pub fn shaded_anew(&self) -> u64 {
        self.anew.get()
    }

    /// `drawn` kept for `slot`, drawn from `key`, in place of what was; past [`FACE_BYTES`], the ones that left the page longest
    /// ago are let go.
    pub(crate) fn keep(&self, slot: Slot, key: Key, drawn: Drawn) {
        let now = self.paintings.get();
        let mut kept = self.faces.borrow_mut();
        kept.retain(|other, _| *other != slot);
        kept.bytes += bytes(&drawn);
        kept.faces.push((slot, key, drawn, now));
        while kept.bytes > FACE_BYTES {
            let old = kept.faces.iter().enumerate().min_by_key(|(_, (.., used))| *used);
            let Some((old, _)) = old.filter(|(_, (.., used))| used + 1 < now) else { break };
            let (_, _, gone, _) = kept.faces.remove(old);
            kept.bytes -= bytes(&gone);
        }
    }

    /// The name read off the picture `passcode` at `width` (`NameMasks.read`): `read` the first time, then as it was.
    pub(crate) fn mask(&self, passcode: i32, width: i32, read: impl FnOnce() -> Option<Mask>) -> Option<Rc<Mask>> {
        let mut masks = self.masks.borrow_mut();
        masks.clock += 1;
        let now = masks.clock;
        if let Some((mask, used)) = masks.kept.get_mut(&(passcode, width)) {
            *used = now;
            return mask.clone();
        }
        let mask = read().map(Rc::new);
        masks.bytes += mask.as_ref().map_or(0, |m| m.bytes());
        masks.kept.insert((passcode, width), (mask.clone(), now));
        while masks.kept.len() > MASKS || masks.bytes > MASK_BYTES {
            let Some(old) = masks.kept.iter().min_by_key(|(_, (_, used))| *used).map(|(key, _)| *key) else { break };
            let Some((gone, _)) = masks.kept.remove(&old) else { break };
            masks.bytes -= gone.map_or(0, |m| m.bytes());
        }
        mask
    }

    /// The names read off the picture `passcode`, let go: it is another now.
    pub(crate) fn forget(&self, passcode: i32) {
        let mut masks = self.masks.borrow_mut();
        let gone: Vec<(i32, i32)> = masks.kept.keys().filter(|(p, _)| *p == passcode).copied().collect();
        for key in gone {
            let mask = masks.kept.remove(&key).and_then(|(mask, _)| mask);
            masks.bytes -= mask.map_or(0, |m| m.bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: Slot = Slot::Pool(1);
    const TWO: Slot = Slot::Pool(2);

    /// Two cards side by side, a hundred pixels wide each, painted once.
    fn lights() -> Lights {
        let lights = Lights::default();
        let at = |left: f32| skia_safe::Rect::new(left, 0.0, left + 100.0, 200.0);
        lights.drawn.replace(vec![(ONE, at(0.0), at(0.0)), (TWO, at(100.0), at(100.0))]);
        lights
    }

    fn key(picture: u32) -> Key {
        Key {
            picture,
            ground: None,
            size: (100, 146),
            part: [0, 0, 100, 146],
            faded: false,
            light: None,
            shine: crate::foil::Shine::default(),
            lies: Lies::default(),
        }
    }

    fn image() -> Image {
        let info = skia_safe::ImageInfo::new_n32_premul((2, 2), None);
        skia_safe::surfaces::raster(&info, None, None).expect("a surface").image_snapshot()
    }

    fn near(a: At, b: At) {
        assert!((a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4, "{a:?} for {b:?}");
    }

    #[test]
    fn a_light_is_its_own_card_s_and_goes_where_the_pointer_is_across_it() {
        let lights = lights();
        lights.point(Some((50.0, 100.0)));
        near(lights.hit().expect("a card").1, (0.0, 0.0));
        lights.point(Some((75.0, 50.0)));
        assert_eq!(lights.hit().map(|(slot, _)| slot), Some(ONE));
        near(lights.on(ONE, false).0.expect("lit"), (0.5, -0.5));
        assert!(!lights.on(ONE, true).1 && lights.on(TWO, true).1, "the other stands still");
        for time in [0, OVER / 2, OVER] {
            lights.step(time);
        }
        near(lights.on(ONE, true).0.expect("lit"), (0.5, -0.5));
        // On to the next: the first goes back by itself, and is then forgotten.
        lights.point(Some((150.0, 100.0)));
        assert_eq!(lights.over.get(), Some(TWO));
        assert!(lights.moving());
        for time in [1_000, 1_000 + OVER] {
            lights.step(time);
        }
        assert!(!lights.moving() && lights.cards.borrow().iter().all(|(slot, _)| *slot == TWO));
        lights.point(None);
        assert!(lights.hit().is_none() && lights.over.get().is_none());
    }

    #[test]
    fn a_lean_adds_to_a_card_s_own_light_and_a_flat_card_is_lit_in_its_middle() {
        let lights = lights();
        // At rest: a card that can lean is lit in its middle and stands still, another not at all.
        assert_eq!(lights.on(ONE, false), (Some((0.0, 0.0)), true));
        assert_eq!(lights.on(Slot::Carried, false), (Some((0.0, 0.0)), true));
        assert_eq!(lights.on(Slot::Inspector, false), (None, true));
        lights.leans(ONE, Some((0.75, -0.25)));
        assert_eq!(lights.on(ONE, false), (Some((0.75, -0.25)), false));
        assert_eq!(lights.on(TWO, false).0, Some((0.0, 0.0)), "its own lean alone");
        lights.tips(ONE, (-0.25, 0.5));
        near(lights.on(ONE, false).0.expect("lit"), (0.5, 0.25));
        lights.tip(Some((0.75, 0.25)));
        near(lights.on(ONE, false).0.expect("lit"), (1.0, 0.5));
        assert_eq!(lights.on(Slot::Shown, false).0, None, "the card shown turns with the tilt itself");
        lights.leans(ONE, None);
        assert_eq!(lights.on(ONE, false).0, Some((0.75, 0.25)));
    }

    #[test]
    fn a_card_afloat_is_shaded_in_a_frame_of_its_own_and_kept_between() {
        let lights = lights();
        assert!(matches!(lights.afloat(ONE, &key(7)), Foil::Here), "one that lies flat is shaded where it stands");
        for slot in [ONE, TWO] {
            lights.leans(slot, Some((0.1, 0.0)));
            assert!(matches!(lights.afloat(slot, &key(7)), Foil::Here), "its first sheet is still to come");
        }
        // The first card's sheet comes a frame before the second's.
        assert!(matches!(lights.afloat(ONE, &key(7)), Foil::Anew));
        lights.shaded(ONE, image());
        assert!(matches!(lights.afloat(TWO, &key(7)), Foil::Here));
        assert!(matches!(lights.afloat(TWO, &key(7)), Foil::Anew));
        for _ in 1..SHEET {
            assert!(matches!(lights.afloat(ONE, &key(7)), Foil::Kept(_)));
        }
        assert!(matches!(lights.afloat(ONE, &key(7)), Foil::Anew));
        lights.shaded(ONE, image());
        // Another picture is no sheet of the first's, and neither is a card that has lain flat meanwhile.
        assert!(matches!(lights.afloat(ONE, &key(8)), Foil::Here));
        lights.shaded(ONE, image());
        lights.leans(ONE, None);
        lights.leans(ONE, Some((0.1, 0.0)));
        assert!(matches!(lights.afloat(ONE, &key(8)), Foil::Here));
    }

    #[test]
    fn a_card_painted_again_alone_is_not_put_over_the_one_that_lies_on_it() {
        let lights = Lights::default();
        let mut surface = skia_safe::surfaces::raster_n32_premul((300, 300)).expect("a surface");
        lights.paints(surface.canvas());
        let at = |left: f32| skia_safe::Rect::new(left, 0.0, left + 100.0, 200.0);
        lights.asks();
        lights.stands(ONE, at(0.0), at(0.0));
        lights.stands(TWO, at(50.0), at(50.0));
        lights.point(Some((75.0, 50.0)));
        assert_eq!(lights.hit().map(|(slot, _)| slot), Some(TWO));
        lights.paints_in(&[skia_safe::IRect::new(0, 0, 60, 60)]);
        lights.painted(ONE, at(0.0), at(0.0), &skia_safe::Matrix::default());
        assert_eq!(lights.hit().map(|(slot, _)| slot), Some(TWO));
        assert!(lights.is_whole((0, 0, 60, 60)) && !lights.is_whole((0, 0, 61, 60)), "past the box is rubbish");
        lights.painted_in();
        assert!(lights.is_whole((0, 0, 61, 60)));
        // Laid out again and painted without being asked, painting tells once more.
        lights.laid_out();
        lights.painted(ONE, at(0.0), at(0.0), &skia_safe::Matrix::default());
        assert_eq!(lights.hit().map(|(slot, _)| slot), Some(ONE));
    }

    #[test]
    fn a_card_that_is_gone_from_a_page_that_says_where_its_cards_stand_is_not_found_there() {
        let lights = Lights::default();
        let at = |left: f32| skia_safe::Rect::new(left, 0.0, left + 100.0, 200.0);
        lights.asks();
        lights.stands(ONE, at(0.0), at(0.0));
        lights.stands(TWO, at(100.0), at(100.0));
        lights.point(Some((150.0, 50.0)));
        assert_eq!(lights.hit().map(|(slot, _)| slot), Some(TWO));
        // Laid out again without it, and asked again.
        lights.laid_out();
        lights.asks();
        lights.stands(ONE, at(0.0), at(0.0));
        assert!(lights.hit().is_none());
    }

    #[test]
    fn a_card_is_drawn_otherwise_when_its_light_is_another_and_one_that_leans_every_time() {
        let lights = lights();
        lights.point(Some((50.0, 100.0)));
        let was = lights.lit(ONE, false);
        assert!(was == lights.lit(ONE, false) && lights.lit(TWO, false) == lights.lit(TWO, false));
        lights.point(Some((75.0, 50.0)));
        lights.point(Some((76.0, 50.0)));
        assert_ne!(was, lights.lit(ONE, false));
        lights.leans(TWO, Some((0.0, 0.0)));
        assert_ne!(lights.lit(TWO, false), lights.lit(TWO, false), "its foil is shaded anew every so many");
    }

    #[test]
    fn a_face_is_kept_for_its_own_slot_and_what_it_was_drawn_from() {
        let lights = lights();
        let image = || (image(), (0, 0));
        lights.keep(ONE, key(7), image());
        lights.keep(TWO, key(7), image());
        assert!(lights.kept(ONE, &key(7)).is_some() && lights.kept(ONE, &key(8)).is_none());
        lights.keep(ONE, key(8), image());
        assert!(lights.kept(ONE, &key(8)).is_some() && lights.kept(TWO, &key(7)).is_some());
        assert_eq!(lights.faces.borrow().faces.len(), 2, "one a slot");
        assert_eq!(lights.faces.borrow().bytes, 32);
    }

    #[test]
    fn a_face_outlives_the_layouts_between_two_paintings_and_one_long_gone_does_not_outlive_its_page() {
        let lights = lights();
        let mut surface = skia_safe::surfaces::raster_n32_premul((2, 2)).expect("a surface");
        lights.keep(ONE, key(7), (image(), (0, 0)));
        for _ in 0..9 {
            lights.laid_out();
        }
        assert!(lights.kept(ONE, &key(7)).is_some());
        lights.keep(TWO, key(7), (image(), (0, 0)));
        for _ in 0..FACE_PAINTS + FACE_PAINTS / 10 {
            lights.paints(surface.canvas());
            assert!(lights.kept(ONE, &key(7)).is_some());
        }
        assert!(lights.kept(TWO, &key(7)).is_none());
    }

    #[test]
    fn past_their_bytes_the_faces_off_the_page_are_let_go_and_never_one_on_it() {
        let lights = lights();
        let mut surface = skia_safe::surfaces::raster_n32_premul((2, 2)).expect("a surface");
        // Four megabytes each: sixteen are what is kept.
        let large = skia_safe::surfaces::raster_n32_premul((1024, 1024)).expect("a surface").image_snapshot();
        for card in 0..40 {
            lights.keep(Slot::Pool(card), key(7), (large.clone(), (0, 0)));
        }
        assert_eq!(lights.faces.borrow().faces.len(), 40, "all on the page");
        for card in 40..44 {
            lights.paints(surface.canvas());
            lights.keep(Slot::Pool(card), key(7), (large.clone(), (0, 0)));
        }
        let kept: Vec<Slot> = lights.faces.borrow().faces.iter().map(|(slot, ..)| *slot).collect();
        assert_eq!(kept, (28..44).map(Slot::Pool).collect::<Vec<_>>());
    }
}
