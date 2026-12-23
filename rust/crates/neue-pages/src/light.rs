//! The light on the cards' foil (`NeueCard.kt`): each card's own, following the pointer over it and settling back when it
//! goes (`FollowLight`), and a phone's tilt, which every card no hand is over takes. It is read as a card is painted and
//! nowhere else, so a pointer that moves draws the page again and lays nothing out; and a card whose light stands still is
//! kept as it was drawn (`HoloCache`), so only the ones the light moves on are shaded anew.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use neue_kit::layout::Rect;
use skia_safe::Image;

use crate::faces::Slot;
use crate::foil::Mask;
use crate::motion::ease;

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
        let gone = (time - since) as f32 / OVER as f32;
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
    pub light: Option<(u32, u32)>,
    pub shine: crate::foil::Shine,
}

/// Every card's light, and what is kept of the cards drawn.
#[derive(Default)]
pub struct Lights {
    cards: RefCell<Vec<(Slot, Light)>>,
    /// The foiled cards as last painted, the topmost last: where each is, and how much of it can be seen.
    drawn: RefCell<Vec<(Slot, Rect, skia_safe::Rect)>>,
    /// The page was laid out since: what was painted before it may be gone.
    stale: Cell<bool>,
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
    still: Cell<bool>,
    repaint: Cell<bool>,
    /// How many times the page was laid out.
    laid: Cell<u64>,
    /// The faces kept: whose, what each was drawn from, and in which layout it was last put down.
    faces: RefCell<Vec<(Slot, Key, Image, u64)>>,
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
    /// The page laid out anew: a face not painted since the one before is let go.
    pub(crate) fn laid_out(&self) {
        self.stale.set(true);
        let laid = self.laid.get() + 1;
        self.laid.set(laid);
        self.faces.borrow_mut().retain(|(.., used)| *used + 2 >= laid);
        self.follows.set(false);
        self.leans.borrow_mut().truncate(0);
    }

    /// A foiled card painted at `bounds`, `seen` of it within what clips it.
    pub(crate) fn painted(&self, slot: Slot, bounds: Rect, seen: skia_safe::Rect) {
        let mut drawn = self.drawn.borrow_mut();
        if self.stale.replace(false) {
            drawn.truncate(0);
        }
        drawn.retain(|(other, ..)| *other != slot);
        drawn.push((slot, bounds, seen));
    }

    /// Everything painted before it is covered: the pointer finds none of it.
    pub(crate) fn covered(&self) {
        self.stale.set(false);
        self.drawn.borrow_mut().truncate(0);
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
    }

    /// The card the pointer is over, and where across it.
    fn hit(&self) -> Option<(Slot, At)> {
        let (x, y) = self.pointer.get()?;
        let drawn = self.drawn.borrow();
        let (slot, card, _) =
            drawn.iter().rev().find(|(.., s)| x >= s.left && x < s.right && y >= s.top && y < s.bottom)?;
        let (width, height) = (card.width.max(1) as f32, card.height.max(1) as f32);
        Some((*slot, ((x - card.x as f32) / width * 2.0 - 1.0, (y - card.y as f32) / height * 2.0 - 1.0)))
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
            if self.still.get() {
                light.at = light.to;
            }
            self.repaint.set(true);
        }
    }

    /// A frame at `time`: every light on its way a step further, and the ones back at rest forgotten.
    pub(crate) fn step(&self, time: i64) {
        let mut lights = self.cards.borrow_mut();
        for (_, light) in lights.iter_mut().filter(|(_, light)| light.moving()) {
            if self.still.get() {
                light.at = light.to;
            } else {
                light.step(time);
            }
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

    /// Whether the light goes to its place at once (*Motion*, off).
    pub fn stand_still(&self, still: bool) {
        self.still.set(still);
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
    pub(crate) fn kept(&self, slot: Slot, key: &Key) -> Option<Image> {
        let mut faces = self.faces.borrow_mut();
        let (_, was, image, used) = faces.iter_mut().find(|(other, ..)| *other == slot)?;
        *used = self.laid.get();
        (was == key).then(|| image.clone())
    }

    /// `image` kept for `slot`, drawn from `key`.
    pub(crate) fn keep(&self, slot: Slot, key: Key, image: Image) {
        let mut faces = self.faces.borrow_mut();
        faces.retain(|(other, ..)| *other != slot);
        faces.push((slot, key, image, self.laid.get()));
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
