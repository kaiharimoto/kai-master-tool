//! The table as it is drawn, for whoever asks where something is (`DuelTable.kt`): where everything sits, every card's
//! frame, and what is under a point of it. Everything here is in dp from the table's own corner.

use std::rc::Rc;

use neue_core::duel::Thrown;
use neue_core::duel::action::{Place, Zone};
use neue_core::duel::dice::stage::DiceStage;
use neue_core::duel::drop::{DeckPart, DropSpot};
use neue_core::duel::seats::DuelSeats;
use neue_core::duel::state::{DuelState, PileKind, ZoneKind};
use neue_core::duel::verbs::{self, DuelVerb};
use neue_core::layout::duel_focus::{self, FocusSlot};
use neue_core::layout::duel_frames::{self, CardFrame, STRIP_HEAD, Seen, StripGrid};
use neue_core::layout::duel_layout::{Asked, DuelLayout, DuelSpot, HAND_CUT, INSPECTOR_MIN, solve};
use neue_core::layout::form_factor::FormFactor;
use neue_core::layout::slot::Slot;
use neue_core::stored::generated::DuelPrefs;

use super::dice::Out;
use super::duels::Duels;
use super::shortcut_window;
use crate::builder::Form;
use crate::shell::App;

/// What is under a point of the table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Hit {
    /// A card in a zone, a hand or an open pile.
    Card(CardFrame),
    /// A pile, its top card or its place.
    Pile(i32, PileKind),
    /// The chain's well.
    Chain,
    /// The felt.
    Table,
}

impl Hit {
    /// The same thing pressed twice: a card by itself, wherever it has moved to.
    pub fn same(&self, other: &Hit) -> bool {
        match (self, other) {
            (Hit::Card(a), Hit::Card(b)) => a.uid == b.uid,
            _ => self == other,
        }
    }
}

/// The table as last drawn.
#[derive(Debug, Clone)]
pub(super) struct Scene {
    pub layout: Rc<DuelLayout>,
    pub state: Rc<DuelState>,
    pub frames: Vec<CardFrame>,
    /// The ground of the pile laid open, its head included.
    pub ground: Option<Slot>,
    /// The seats looking.
    pub viewers: Vec<i32>,
    /// One person plays both seats.
    pub both: bool,
    /// The table's corner, in the window's pixels, and how many of them a dp is.
    pub at: (i32, i32),
    pub density: f32,
    /// The table the dice are thrown on, and those lying out on it.
    pub stage: DiceStage,
    pub out: Vec<Out>,
}

/// One person plays both seats at this table: both hands face-up, and nobody else at the other seat.
pub(super) fn plays_both(app: &App, duels: &Duels) -> bool {
    let prefs = DuelPrefs { knowledge: duels.hands(app).to_string(), ..app.settings().duel.clone() };
    DuelSeats::plays_both(&prefs, duels.between_two(), duels.ai_engaged(app).is_some())
}

/// The builder's form as the layout takes it.
fn form_of(form: Form) -> FormFactor {
    match form {
        Form::Desk => FormFactor::Desk,
        Form::Tablet => FormFactor::Tablet,
        Form::Phone { .. } => FormFactor::Phone,
    }
}

/// The ground an open pile of `n` cards covers, its head included: a press outside it closes the pile.
fn strip_ground(l: &DuelLayout, n: usize) -> Slot {
    let area = duel_frames::strip_band(l, n).inflated(l.gap);
    Slot { top: area.top - STRIP_HEAD, height: area.height + STRIP_HEAD, ..area }
}

/// A little more than a coin's width against a card's.
const COIN_WIDE: f32 = 0.6;

/// `layout` with `room` dp right of the score column, for the far seat's die and coin (`dice::stage`'s `home_for`), which lie over
/// its Extra Deck without it: the table goes over for it, and the card's column is so much narrower where it can be.
fn with_room_beside(mut layout: DuelLayout, room: f32) -> DuelLayout {
    let right = layout.score.iter().flatten().map(Slot::right).fold(layout.phases.right(), f32::max);
    let by = room - (layout.log.map_or(layout.width, |log| log.left) - right);
    let Some(card) = layout.inspector.as_mut().filter(|card| by > 0.0 && card.width - by >= INSPECTOR_MIN) else {
        return layout;
    };
    card.width -= by;
    let table = layout.spots.iter_mut().map(|(_, slot)| slot);
    let column = layout.score.iter_mut().flatten().chain([&mut layout.turn, &mut layout.phases, &mut layout.field]);
    for slot in table.chain(column) {
        slot.left -= by;
    }
    layout
}

/// The box a card is seen in: its frame, turned as it lies.
pub(super) fn seen_box(f: &CardFrame) -> Slot {
    let (w, h) = if f.rotation % 180.0 == 0.0 { (f.w, f.h) } else { (f.h, f.w) };
    Slot { left: f.center_x() - w / 2.0, top: f.center_y() - h / 2.0, width: w, height: h }
}

impl Scene {
    /// The table `size` dp big, its corner at `at`: `riffle` the card a hand parts round, and `beside` whether it has the height of
    /// the page, its rows over the card's column.
    pub fn of(
        app: &App,
        duels: &Duels,
        size: (f32, f32),
        at: (i32, i32),
        density: f32,
        riffle: Option<i32>,
        beside: bool,
    ) -> Option<Self> {
        let state = duels.state()?.clone();
        let prefs = &app.settings().duel;
        let asked = shortcut_window::beside_the_table(app, duels);
        let two_sided = prefs.two_sided && !state.solo;
        let lying = app.builder.form == (Form::Phone { tall: false });
        // Over a phone's foot there is no window's edge to run past: the hand was cut there, and is read whole. Not at a table for
        // two on a phone lying down that has not the height of the page: a whole hand took its room from the cards and the phases.
        let whole = app.builder.form.phone() && (beside || !(lying && two_sided));
        let layout = solve(&Asked {
            width: size.0,
            height: size.1,
            two_sided,
            form: form_of(app.builder.form),
            bottom: duels.bottom,
            // A question on a phone lying down stands in the card's column, and the table is seen whole (B998). Where there is
            // no such column one is made.
            want_rails: prefs.log_shown || asked,
            column: asked,
            cut: if whole { 0.0 } else { HAND_CUT },
        });
        let layout = if beside && layout.two_sided {
            let coin = layout.card * COIN_WIDE + 2.0 * layout.gap.max(6.0);
            with_room_beside(layout, coin)
        } else {
            layout
        };
        let layout = Rc::new(layout);
        let viewers = duels.viewers(app);
        let seen = Seen {
            viewers: &viewers,
            strip: duels.strip,
            facing: prefs.facing,
            strip_row: duels.strip_row,
            secret: duels.secret(),
            viewer: Some(duels.bottom),
            riffle,
        };
        let frames = duel_frames::of(&state, &layout, &seen).ok()?;
        let ground = duels.strip.and_then(|(seat, kind)| {
            let n = state.seat(seat).ok()?.pile(kind).len();
            Some(strip_ground(&layout, n))
        });
        let (dice_table, both) = (DiceStage::new(&layout), plays_both(app, duels));
        Some(Scene { layout, state, frames, ground, viewers, both, at, density, stage: dice_table, out: Vec::new() })
    }

    /// A point of the window as a point of the table.
    pub fn point(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.at.0 as f32) / self.density, (y - self.at.1 as f32) / self.density)
    }

    /// Whether a point is on the table at all.
    pub fn covers(&self, x: f32, y: f32) -> bool {
        x >= 0.0 && y >= 0.0 && x < self.layout.width && y < self.layout.height
    }

    pub fn frame(&self, uid: i32) -> Option<&CardFrame> {
        self.frames.iter().find(|f| f.uid == uid)
    }

    pub fn shown(&self, uid: i32) -> Option<&CardFrame> {
        self.frames.iter().find(|f| f.uid == uid && f.shown)
    }

    /// How a pile laid open stands.
    pub fn grid(&self, strip: Option<(i32, PileKind)>) -> Option<StripGrid> {
        let (seat, kind) = strip?;
        let n = self.state.seat(seat).ok()?.pile(kind).len();
        Some(duel_frames::strip_grid(n, &self.layout))
    }

    pub fn on_ground(&self, x: f32, y: f32) -> bool {
        self.ground.is_some_and(|g| g.contains(x, y))
    }

    /// What a press there is on.
    pub fn hit(&self, x: f32, y: f32) -> Hit {
        if let Some(f) = duel_frames::hit(&self.frames, x, y) {
            return match self.state.place_of(f.uid) {
                Some(Place::Pile(p)) if !f.in_strip && p.kind != PileKind::Hand => Hit::Pile(p.seat, p.kind),
                _ => Hit::Card(*f),
            };
        }
        match self.layout.spot_at(x, y) {
            Some(DuelSpot::Pile(seat, kind)) => Hit::Pile(seat, kind),
            Some(DuelSpot::Chain) => Hit::Chain,
            _ => Hit::Table,
        }
    }

    /// The zone at a point.
    pub fn zone_at(&self, x: f32, y: f32) -> Option<Zone> {
        if let Some(DuelSpot::Zone(z)) = self.layout.spot_at(x, y) { Some(z) } else { None }
    }

    /// A Deck is three places: its upper third the top, the middle shuffled in, the lower third the bottom.
    fn pile_spot(&self, seat: i32, kind: PileKind, y: f32) -> DropSpot {
        let slot = self.layout.pile(seat, kind).filter(|_| kind == PileKind::Deck);
        DropSpot::Pile(seat, kind, slot.map(|s| DeckPart::at(y - s.top, s.height)))
    }

    fn hand_spot(&self, seat: i32, x: f32) -> DropSpot {
        let hand = self.state.seat(seat).map(|s| s.hand.to_vec()).unwrap_or_default();
        DropSpot::Hand(seat, i32::try_from(duel_frames::hand_index(&self.frames, &hand, x)).unwrap_or(0))
    }

    /// Where a card carried there would go: the open pile's ground while it is over it, a card under it, else the spot.
    pub fn drop_at(&self, duels: &Duels, uid: i32, left: bool, x: f32, y: f32) -> Option<DropSpot> {
        if let Some((seat, kind)) = duels.strip.filter(|_| !left && self.on_ground(x, y)) {
            return Some(DropSpot::Pile(seat, kind, None));
        }
        let mut under: Option<&CardFrame> = None;
        for f in self.frames.iter().filter(|f| f.uid != uid && f.shown && !f.in_strip && f.contains(x, y)) {
            if under.is_none_or(|u| f.z > u.z) {
                under = Some(f);
            }
        }
        match under.and_then(|f| self.state.place_of(f.uid)) {
            Some(Place::Zone(z)) => return Some(DropSpot::Zone(z)),
            Some(Place::Pile(p)) if p.kind == PileKind::Hand => return Some(self.hand_spot(p.seat, x)),
            Some(Place::Pile(p)) => return Some(self.pile_spot(p.seat, p.kind, y)),
            _ => {}
        }
        // A player's life points: in the Battle Phase, somewhere to aim a direct attack.
        for seat in 0..2 {
            if self.layout.score_of(seat).is_some_and(|s| s.contains(x, y)) {
                return Some(DropSpot::Score(seat));
            }
        }
        Some(match self.layout.spot_at(x, y)? {
            DuelSpot::Zone(z) if z.kind == ZoneKind::Emz => DropSpot::Zone(Zone { seat: duels.seat_for(uid), ..z }),
            DuelSpot::Zone(z) => DropSpot::Zone(z),
            DuelSpot::Pile(seat, kind) => self.pile_spot(seat, kind, y),
            DuelSpot::Hand(seat) => self.hand_spot(seat, x),
            DuelSpot::Chain => DropSpot::Chain,
        })
    }

    /// The free zone of the kind a verb needs nearest the pointer's column, for a right-click on a hand card.
    pub fn zone_near(&self, app: &App, duels: &Duels, uid: i32, verb: DuelVerb, x: f32) -> Option<Zone> {
        let seat = duels.seat_for(uid);
        let kind =
            verbs::zone_kind(&self.state, seat, uid, verb, &duels.pool(app)).filter(|k| *k != ZoneKind::Field)?;
        let away = |z: &Zone| self.layout.zone(*z).map_or(f32::MAX, |s| (s.center_x() - x).abs());
        let mut near: Option<(Zone, f32)> = None;
        for z in self.state.free_zones(seat, kind).ok()? {
            let d = away(&z);
            if near.is_none_or(|(_, least)| d < least) {
                near = Some((z, d));
            }
        }
        near.map(|(z, _)| z)
    }

    /// Whether the person plays a card, or only points at it: an open pile of the other seat's is target-only.
    pub fn plays(&self, duels: &Duels, uid: i32, in_strip: bool) -> bool {
        let seat = duels.seat_for(uid);
        if in_strip {
            DuelSeats::strip_plays(&self.state, seat, duels.bottom, self.both)
        } else {
            self.state.solo || seat == duels.bottom
        }
    }

    /// The card a slot of the focus's grid holds.
    pub fn uid_at(&self, duels: &Duels, slot: FocusSlot) -> Result<Option<i32>, Thrown> {
        duel_focus::uid_at(&self.state, slot, &duels.eyes(&self.viewers))
    }

    /// Where a slot of the focus's grid is drawn: its card as it lies, else the zone or the pile's frame.
    pub fn box_of(&self, duels: &Duels, slot: FocusSlot) -> Option<Slot> {
        if matches!(slot, FocusSlot::Link(_)) {
            return self.layout.get(DuelSpot::Chain);
        }
        if let Some(f) = self.uid_at(duels, slot).ok().flatten().and_then(|u| self.shown(u)) {
            return Some(seen_box(f));
        }
        match slot {
            FocusSlot::Zone(z) => self.layout.zone(z),
            FocusSlot::Pile(seat, kind) => self.layout.pile(seat, kind),
            _ => None,
        }
    }
}
