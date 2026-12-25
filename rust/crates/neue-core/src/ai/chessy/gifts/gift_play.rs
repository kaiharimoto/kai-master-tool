//! `core/ai/chessy/gifts/GiftPlay.kt`: the gifts in her room: the box she is making or has made, its lid flying off and the
//! opened box fading, the gifts out to play with and the chest they go back into.
//!
//! Parity lane: `chessy-room`.

use super::gift_body::{Chest, GiftBody, box_rest, rest_of};
use super::gift_catalog::GiftItem;
use super::gift_meshes::{Solid, size};
use crate::ai::chessy::toys::pet_toys::{PetRoom, ToyEvent, ToyHit};
use crate::duel::dice::math::V3;
use crate::kotlin::floats::coerce;
use crate::kotlin::random::Random;

/// `GiftPlay`: see the file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GiftPlay {
    out: Vec<GiftBody>,
    made_box: Option<GiftBody>,
    lid: Option<GiftBody>,
    opened: Option<GiftBody>,
    /// The chest.
    pub chest: Chest,
}

/// What a press lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GiftAt {
    /// The gift of this place among those out.
    Out(usize),
    /// The box she made.
    Box,
}

/// The most gifts out at once.
pub const MAX_OUT: usize = 3;
/// Seconds the box takes to glitch into being.
pub const MAKE: f32 = 1.4;
/// The opened box fades over this many.
pub const FADE: f32 = 0.9;
/// The lid is gone after this many.
pub const LID_LIFE: f32 = 2.2;
/// The box's size in room units.
pub const BOX_SIZE: f32 = 120.0;

fn spawn(item: &GiftItem, room: &PetRoom) -> GiftBody {
    let kind = item.kind;
    GiftBody::new(Some(item.clone()), Solid::Gift(kind), size(kind) * room.unit, rest_of(kind))
}

impl GiftPlay {
    /// `out`: the gifts out to play with, the one out longest first.
    #[must_use]
    pub fn out(&self) -> &[GiftBody] {
        &self.out
    }

    /// The gift of that place among those out, to be moved by a hand.
    pub fn out_mut(&mut self, at: usize) -> Option<&mut GiftBody> {
        self.out.get_mut(at)
    }

    /// `box`: the box she is making or has made.
    #[must_use]
    pub fn made_box(&self) -> Option<&GiftBody> {
        self.made_box.as_ref()
    }

    /// `lid`: its lid, flying off.
    #[must_use]
    pub fn lid(&self) -> Option<&GiftBody> {
        self.lid.as_ref()
    }

    /// `opened`: the opened box, fading.
    #[must_use]
    pub fn opened(&self) -> Option<&GiftBody> {
        self.opened.as_ref()
    }

    /// `making`: whether the box is still glitching into being (not yet to be opened).
    #[must_use]
    pub fn making(&self) -> bool {
        self.made_box.as_ref().is_some_and(|b| b.age() < MAKE)
    }

    /// `made`: how far the box has come into being, 0 to 1.
    #[must_use]
    pub fn made(&self) -> f32 {
        coerce(self.made_box.as_ref().map_or(MAKE, GiftBody::age) / MAKE, 0.0, 1.0)
    }

    /// `moving`.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.made_box.is_some()
            || self.lid.is_some()
            || self.opened.is_some()
            || self.chest.moving()
            || self.out.iter().any(GiftBody::moving)
    }

    /// `make`: she makes a box at `x`, landing on the floor in front of her.
    pub fn make(&mut self, x: f32, room: &PetRoom) {
        let mut b = GiftBody::new(None, Solid::Box, BOX_SIZE * room.unit, box_rest());
        b.place(x, room.floor - BOX_SIZE * room.unit * 1.4);
        self.made_box = Some(b);
    }

    /// `open`: the box opened on `item`: its lid flies, the box fades, and the gift jumps out. False when there is no box
    /// that is ready.
    pub fn open(&mut self, item: &GiftItem, room: &PetRoom, random: &mut Random, events: &mut Vec<ToyEvent>) -> bool {
        if self.making() {
            return false;
        }
        let Some(b) = self.made_box.take() else { return false };
        let u = room.unit;
        let mut lid = GiftBody::new(None, Solid::BoxLid, b.size, b.q);
        lid.place(b.x, b.y);
        let side = if random.next_boolean() { 1.0 } else { -1.0 };
        lid.vx = side * (200.0 + random.next_float() * 200.0) * u;
        lid.vy = -1300.0 * u;
        lid.w = tumble(random, [6.0, 4.0, 8.0]);
        self.lid = Some(lid);
        let mut opened = GiftBody::new(None, Solid::BoxBody, b.size, b.q);
        opened.place(b.x, b.y);
        self.opened = Some(opened);
        let mut g = spawn(item, room);
        g.place(b.x, b.y - b.size * 0.3);
        g.vy = -1150.0 * u;
        g.vx = coerce(room.middle() - b.x, -1.0, 1.0) * 120.0 * u;
        g.w = V3::of(0.0, random.next_double_range(-3.0, 3.0), 0.0);
        self.add(g, events);
        true
    }

    /// `takeOut`: a gift out of the chest's drawer, tossed into the room.
    pub fn take_out(&mut self, item: &GiftItem, room: &PetRoom, random: &mut Random, events: &mut Vec<ToyEvent>) {
        let mut g = spawn(item, room);
        let u = room.unit;
        g.place(self.chest.x, room.floor - self.chest.h * 1.2);
        g.vx = -(380.0 + random.next_float() * 240.0) * u;
        g.vy = -900.0 * u;
        g.w = tumble(random, [2.0, 2.0, 3.0]);
        self.chest.took();
        self.add(g, events);
    }

    /// One more out, the last among them. More than the room holds, and the one out longest goes back into the chest, never one in a
    /// hand nor the one just come.
    fn add(&mut self, g: GiftBody, events: &mut Vec<ToyEvent>) {
        self.out.push(g);
        while self.out.len() > MAX_OUT {
            let mut old: Option<usize> = None;
            for (i, g) in self.out.iter().enumerate().take(self.out.len() - 1) {
                if !g.held && old.is_none_or(|o| g.age() > self.out[o].age()) {
                    old = Some(i);
                }
            }
            let Some(i) = old else { break };
            self.put_away(i, events);
        }
    }

    fn put_away(&mut self, at: usize, events: &mut Vec<ToyEvent>) {
        let g = self.out.remove(at);
        self.chest.took();
        events.push(ToyEvent::new(None, ToyHit::Stored, g.x, g.y, 1.0));
    }

    /// `release`: let go of the gift at that place among those out, thrown at (`vx`, `vy`): over the chest it goes in
    /// (true), else it flies.
    pub fn release(
        &mut self,
        at: usize,
        (vx, vy): (f32, f32),
        room: &PetRoom,
        random: &mut Random,
        events: &mut Vec<ToyEvent>,
    ) -> bool {
        let Some(g) = self.out.get_mut(at) else { return false };
        if self.chest.over(g.x, g.y, room) {
            self.put_away(at, events);
            return true;
        }
        g.release(vx, vy, room, random);
        false
    }

    /// `at`: the gift (or the box) under a press at (`px`, `py`), the one drawn last first.
    #[must_use]
    pub fn at(&self, px: f32, py: f32) -> Option<GiftAt> {
        let out = self.out.iter().rposition(|g| g.hit(px, py)).map(GiftAt::Out);
        out.or_else(|| self.made_box.as_ref().filter(|b| b.hit(px, py)).map(|_| GiftAt::Box))
    }

    pub(crate) fn step(&mut self, dt: f32, room: &PetRoom, events: &mut Vec<ToyEvent>) {
        if let Some(b) = &mut self.made_box {
            b.step(dt, room, events);
        }
        for (going, life) in [(&mut self.opened, FADE), (&mut self.lid, LID_LIFE)] {
            if let Some(b) = going {
                b.step(dt, room, events);
                if b.age() > life {
                    *going = None;
                }
            }
        }
        for g in &mut self.out {
            g.step(dt, room, events);
        }
        let hovering = self.out.iter().any(|g| g.held && self.chest.over(g.x, g.y, room));
        self.chest.step(dt, hovering);
    }
}

/// A turn at random, up to so much about each axis.
fn tumble(random: &mut Random, most: [f64; 3]) -> V3 {
    let [x, y, z] = most.map(|m| random.next_double_range(-m, m));
    V3::of(x, y, z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::chessy::gifts::gift_catalog::GiftCatalog;

    /// `GiftsTest`: with all of them in a hand, one more out of the chest stays out, and the hands empty again the next sends the
    /// oldest back until the room holds them (B620, B623).
    #[test]
    fn a_gift_just_taken_out_never_goes_straight_back_in() {
        let catalog = GiftCatalog::new(Vec::new());
        let cupcake = catalog.by_id("cupcake").expect("a cupcake");
        let sake = catalog.all().iter().find(|gift| gift.id != "cupcake").expect("another");
        let (room, mut random, mut events) = (PetRoom::default(), Random::new(3), Vec::new());
        let mut play = GiftPlay::default();
        for _ in 0..MAX_OUT {
            play.take_out(cupcake, &room, &mut random, &mut events);
        }
        let hold = |play: &mut GiftPlay, held: bool| play.out.iter_mut().for_each(|gift| gift.held = held);
        hold(&mut play, true);
        play.take_out(sake, &room, &mut random, &mut events);
        assert_eq!((play.out().len(), events.len()), (MAX_OUT + 1, 0));
        hold(&mut play, false);
        play.take_out(sake, &room, &mut random, &mut events);
        assert_eq!((play.out().len(), events.len()), (MAX_OUT, 2));
    }
}
