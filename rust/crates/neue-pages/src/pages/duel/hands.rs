//! The table's one arbiter (`DuelTable.kt`'s `pointerInput`, `docs/classic`'s first rule): every press on the felt, on a
//! card, on a pile and on the chain's well is heard here and nowhere else, and what it holds is a card, by its number on the
//! table, never a place. What stands over the table and is pressed (a verb, a phase, a name) is chrome, which the window
//! keeps: such a press never comes here, so it closes nothing and carries nothing.

use neue_core::duel::action::{self, DuelAction, Place};
use neue_core::duel::drop::{self, DeckPart, DropSpot, Held, Intent};
use neue_core::duel::state::PileKind;
use neue_core::duel::text::spotlight::Mode;
use neue_core::duel::verbs::DuelVerb;
use neue_core::input::{desk_mouse, desk_touch};
use neue_core::layout::duel_frames::{self, CardFrame, StripGrid};
use neue_core::layout::slot::Slot;

use super::chrome;
use super::dice::{Fling, Lying, Piece};
use super::duels::{Aim, Duels, Ordering};
use super::scene::{Hit, Scene};
use crate::desk::Holding;
use crate::fingers::{LONG_PRESS_MS, SLOP_DP};
use crate::shell::App;

/// A finger's hold on the felt opens the command line only when it lifts within this many holds of its press.
const TABLE_HOLD_LIFT: i64 = 3;

/// What presses: the mouse's button, or a finger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Who {
    Mouse,
    Finger(i32),
}

/// A card carried across the table.
#[derive(Debug, Clone)]
pub(super) struct Carry {
    pub uid: i32,
    /// Where on the card it is held, dp from its corner.
    pub grab: (f32, f32),
    pub x: f32,
    pub y: f32,
    pub spot: Option<DropSpot>,
    pub intent: Intent,
    /// It came out of an open pile, and the pointer has left that pile's ground since.
    from_strip: bool,
    pub left: bool,
    /// The person was shown its face as it was picked up: an open Deck steps aside and shuts as its card is carried out.
    shown: bool,
}

impl Carry {
    /// It is over one of a Deck's three places, and would go there: it shrinks so they are seen under it.
    pub fn over_deck(&self) -> bool {
        !self.intent.none() && matches!(self.spot, Some(DropSpot::Pile(_, _, Some(_))))
    }
}

/// The attack an intent is, when that is all it is.
pub(super) fn attack_of(intent: &Intent) -> Option<&action::Attack> {
    match intent.actions.as_slice() {
        [DuelAction::Attack(a)] => Some(a),
        _ => None,
    }
}

/// What a press has become.
#[derive(Debug, Clone)]
enum Stage {
    /// Down, still, and not yet long enough to be a hold.
    Waiting,
    /// Held still on a card: its verbs stand beside it, and a move from here carries it.
    Card,
    /// Held still on anything else.
    Still {
        stirred: bool,
    },
    Carrying,
    Boxing,
    /// A finger turning an open pile's rows, from the row it was at.
    Rows {
        from: i32,
        grid: StripGrid,
    },
    /// Dice or a coin in the hand.
    Fling(Box<Fling>),
    /// The second click on a die or coin lying out: let go, it is put back.
    Stowing {
        seat: i32,
        coin: bool,
    },
    /// The Shortcut window asks: the table answers it where it was pressed, and does nothing else.
    Choosing {
        secondary: bool,
    },
    /// The gesture has done what it does; what is left of it means nothing.
    Spent,
}

/// A press on the table, until it comes up.
#[derive(Debug, Clone)]
struct Down {
    who: Who,
    hit: Hit,
    at: (f32, f32),
    time: i64,
    held: Holding,
    stage: Stage,
}

/// A card of the ordering strip dragged along it: which, and how far, dp.
#[derive(Debug, Clone, Copy)]
struct Slide {
    who: Who,
    card: usize,
    from: f32,
    by: f32,
    moved: bool,
}

/// A replay's timeline under a hand: whose, where it came down in the window's pixels, and whether it is a drag yet.
#[derive(Debug, Clone, Copy)]
struct Scrub {
    who: Who,
    from: (f32, f32),
    moved: bool,
}

/// The hands on the table.
#[derive(Default)]
pub(super) struct Hands {
    pub carry: Option<Carry>,
    /// The box being dragged over the felt.
    pub boxed: Option<Slot>,
    /// The last press was a finger's: a hand parts round the card it reads.
    pub finger_last: bool,
    down: Option<Down>,
    slide: Option<Slide>,
    scrub: Option<Scrub>,
    last_click: Option<(Hit, i64, bool)>,
    /// A die or coin lying out that was clicked, and when it is thrown again unless it is clicked twice.
    again: Option<(Lying, i64)>,
    /// The time of what is being heard.
    now: i64,
    /// Where the pointer was last, dp.
    pointer: Option<(f32, f32)>,
}

impl Hands {
    /// Whether a press is under way.
    pub fn busy(&self) -> bool {
        self.down.is_some() || self.slide.is_some() || self.scrub.is_some()
    }

    /// When a press held still is a hold, or a die clicked once is thrown again.
    pub fn due(&self) -> Option<i64> {
        self.hold_due().into_iter().chain(self.again.map(|(_, at)| at)).min()
    }

    fn hold_due(&self) -> Option<i64> {
        let down = self.down.as_ref().filter(|d| matches!(d.stage, Stage::Waiting))?;
        Some(down.time + hold_ms(down.who))
    }

    /// A press comes while a die clicked once waits on a second click: anywhere but on it, or too late, it is thrown again
    /// first. True where it was, the table being another then.
    pub fn thrown_again(&mut self, app: &App, duels: &mut Duels, scene: &Scene, at: (f32, f32), time: i64) -> bool {
        let Some((lying, _)) = self.again.take_if(|(l, due)| {
            let on = scene.piece_at(app, duels, at);
            let same = matches!(on, Some(Piece::Own { seat, coin, .. }) if seat == l.seat && coin == l.coin);
            !same || time >= *due
        }) else {
            return false;
        };
        lying.hop(app, duels, scene.state.solo);
        true
    }

    /// The card of the ordering strip being dragged, and how far, in pixels.
    pub fn sliding(&self) -> Option<(usize, f32)> {
        self.slide.filter(|s| s.moved).map(|s| (s.card, s.by))
    }

    /// The pointer moves over the table with nothing held.
    pub fn hover(&mut self, duels: &mut Duels, scene: &Scene, at: (f32, f32)) -> bool {
        let before = (duels.hovered, duels.keys_last, self.finger_last);
        if self.pointer != Some(at) {
            duels.keys_last = false;
        }
        self.finger_last = false;
        self.pointer = Some(at);
        duels.hovered = duel_frames::hit(&scene.frames, at.0, at.1).map(|f| f.uid);
        before != (duels.hovered, duels.keys_last, self.finger_last)
    }

    /// The pointer left the table.
    pub fn leave(duels: &mut Duels) -> bool {
        duels.hovered.take().is_some()
    }

    /// The wheel over a long open pile turns its rows.
    pub fn wheel(duels: &mut Duels, scene: &Scene, at: (f32, f32), notches: f32) -> bool {
        let Some(grid) = scene.grid(duels.strip).filter(|g| g.scrolls() && scene.on_ground(at.0, at.1)) else {
            return false;
        };
        let step = if notches > 0.0 { 1 } else { -i32::from(notches < 0.0) };
        duels.strip_row = (duels.strip_row + step).clamp(0, grid.rows - grid.visible_rows);
        true
    }

    /// A card of the ordering strip is pressed.
    pub fn slide_from(&mut self, who: Who, card: usize, x: f32) {
        self.slide = Some(Slide { who, card, from: x, by: 0.0, moved: false });
    }

    /// A replay's timeline is pressed: it goes there as the press comes up, or all along a drag.
    pub fn scrub_from(&mut self, who: Who, at: (f32, f32)) {
        if !self.busy() {
            self.scrub = Some(Scrub { who, from: at, moved: false });
        }
    }

    /// The hand that pressed the timeline moves: whether it is dragging along it.
    pub fn scrubs(&mut self, who: Who, at: (f32, f32), density: f32) -> bool {
        let Some(scrub) = self.scrub.as_mut().filter(|s| s.who == who) else { return false };
        scrub.moved |= (at.0 - scrub.from.0).hypot(at.1 - scrub.from.1) > SLOP_DP * density;
        scrub.moved
    }

    /// The hand that pressed the timeline comes up. Whether it was one.
    pub fn scrubbed(&mut self, who: Who) -> bool {
        self.scrub.take_if(|s| s.who == who).is_some()
    }

    /// Something comes down on the table: whether it did anything yet.
    #[allow(clippy::too_many_arguments)] // The press, and all it is read against.
    pub fn press(
        &mut self,
        app: &mut App,
        duels: &mut Duels,
        scene: &Scene,
        who: Who,
        at: (f32, f32),
        (secondary, held): (bool, Holding),
        time: i64,
    ) {
        if let Some(down) = &mut self.down {
            // A second finger before the first has done anything makes it the window's: two fingers undo, three redo.
            if matches!((down.who, who), (Who::Finger(a), Who::Finger(b)) if a != b)
                && matches!(down.stage, Stage::Waiting)
            {
                down.stage = Stage::Spent;
            }
            return;
        }
        duels.keys_last = false;
        self.now = time;
        let (x, y) = at;
        // The dice lie over everything else on the table, and either button picks them up.
        if let Some(piece) = scene.piece_at(app, duels, at) {
            let stage = match (self.again.take(), piece) {
                (Some(_), Piece::Own { seat, coin, .. }) => Stage::Stowing { seat, coin },
                _ => Stage::Fling(Box::new(Fling::pick(duels, piece, at, time))),
            };
            self.down = Some(Down { who, hit: Hit::Table, at, time, held, stage });
            return;
        }
        let hit = scene.hit(x, y);
        if let Some((seat, kind)) = duels.strip
            && hit != Hit::Pile(seat, kind)
            && !scene.on_ground(x, y)
        {
            duels.close_strip();
        }
        if let Some(seat) = duels.lp_pad {
            let score = scene.layout.score_of(seat).is_some_and(|s| s.contains(x, y));
            let pad = chrome::lp_pad_slot(&scene.layout, seat, app.builder.form.touch(), app.text_scale());
            if !score && !pad.contains(x, y) {
                duels.lp_pad = None;
            }
        }
        let mut stage = Stage::Waiting;
        if duels.choosing().is_some() {
            stage = Stage::Choosing { secondary };
        } else if secondary {
            right_click(app, duels, scene, &hit, x);
            stage = Stage::Spent;
        } else {
            self.finger_last = who != Who::Mouse;
        }
        self.down = Some(Down { who, hit, at, time, held, stage });
    }

    /// Time went by, or something moved: a press still where it was long enough is a hold.
    pub fn ripen(&mut self, app: &mut App, duels: &mut Duels, scene: &Scene, time: i64) -> bool {
        self.now = time;
        if let Some((lying, _)) = self.again.take_if(|(_, due)| time >= *due) {
            lying.hop(app, duels, scene.state.solo);
            return true;
        }
        let due = self.hold_due().is_some_and(|due| time >= due);
        let Some(down) = self.down.as_mut().filter(|_| due) else { return false };
        let finger = down.who != Who::Mouse;
        down.stage = Stage::Still { stirred: false };
        match down.hit {
            Hit::Card(f) => {
                down.stage = Stage::Card;
                duels.inspected = Some(f.uid);
                if finger && duels.selecting {
                    duels.toggle_select(f.uid);
                } else {
                    duels.selection = vec![f.uid];
                    duels.show_verbs(true);
                    duels.selecting |= finger;
                }
            }
            Hit::Chain if finger && !scene.state.chain.is_empty() => {
                duels.chain_menu = Some(scene.state.chain.len() - 1);
                duels.chain_cursor = 0;
                duels.chain_menu_by_hold = true;
            }
            Hit::Pile(seat, kind) if finger => {
                look_at_pile(app, duels, seat, kind);
            }
            _ => {}
        }
        true
    }

    /// What pressed moves.
    pub fn moved(
        &mut self,
        app: &mut App,
        duels: &mut Duels,
        scene: &Scene,
        who: Who,
        at: (f32, f32),
        held: Holding,
    ) -> bool {
        if let Some(slide) = self.slide.as_mut().filter(|s| s.who == who) {
            slide.by = at.0 - slide.from;
            if !slide.moved && slide.by.abs() > SLOP_DP {
                slide.moved = true;
                let card = slide.card;
                if let Some(o) = &mut duels.ordering {
                    o.cursor = card;
                }
            }
            return slide.moved;
        }
        let Some(down) = self.down.as_mut().filter(|d| d.who == who) else { return false };
        let far = (at.0 - down.at.0).hypot(at.1 - down.at.1) > SLOP_DP;
        match &mut down.stage {
            Stage::Waiting | Stage::Card if far => self.sets_off(app, duels, scene, at, held),
            Stage::Still { stirred } => {
                *stirred |= far;
                false
            }
            Stage::Carrying => {
                self.carry_to(app, duels, scene, at, held);
                true
            }
            Stage::Boxing => {
                self.boxed = Some(box_of(down.at, at));
                true
            }
            Stage::Rows { from, grid } => {
                duels.strip_row = rows_at(*from, grid, down.at.1, at.1);
                true
            }
            Stage::Fling(fling) => {
                fling.goes(duels, &scene.stage, at, self.now);
                true
            }
            _ => false,
        }
    }

    /// A press goes past the slop: it carries a card, turns an open pile's rows, or drags a box.
    fn sets_off(&mut self, app: &App, duels: &mut Duels, scene: &Scene, at: (f32, f32), held: Holding) -> bool {
        let Some(down) = &mut self.down else { return false };
        let (x0, y0) = down.at;
        let card = match down.hit {
            Hit::Card(f) => Some(f),
            Hit::Pile(seat, kind) => scene.frames.iter().copied().find(|f| top_of(scene, f, seat, kind)),
            _ => None,
        };
        let Some(f) = card else {
            let boxes = down.hit == Hit::Table;
            down.stage = if boxes { Stage::Boxing } else { Stage::Spent };
            if boxes {
                self.boxed = Some(box_of(down.at, at));
            }
            return boxes;
        };
        // A finger up or down an open pile that scrolls turns its rows; sideways first, or after a hold, it carries the card.
        let turns = down.who != Who::Mouse && matches!(down.stage, Stage::Waiting) && f.in_strip;
        if let Some(grid) = scene.grid(duels.strip).filter(|g| turns && g.scrolls())
            && (at.1 - y0).abs() > (at.0 - x0).abs()
        {
            let from = duels.strip_row;
            duels.strip_row = rows_at(from, &grid, y0, at.1);
            down.stage = Stage::Rows { from, grid };
            return true;
        }
        down.stage = Stage::Carrying;
        duels.carrying = true;
        duels.show_verbs(false);
        self.carry = Some(Carry {
            uid: f.uid,
            grab: ((x0 - f.x).clamp(0.0, scene.layout.card), (y0 - f.y).clamp(0.0, scene.layout.card_height)),
            x: at.0,
            y: at.1,
            spot: None,
            intent: Intent::default(),
            from_strip: f.in_strip,
            shown: duels.shows(app, f.uid),
            left: false,
        });
        self.carry_to(app, duels, scene, at, held);
        true
    }

    /// The card carried is at a point: where it would go, and what letting go would do.
    fn carry_to(&mut self, app: &App, duels: &Duels, scene: &Scene, (x, y): (f32, f32), held: Holding) {
        let Some(c) = &mut self.carry else { return };
        (c.x, c.y) = (x, y);
        c.left |= c.from_strip && duels.strip.is_some() && !scene.on_ground(x, y);
        c.spot = scene.drop_at(duels, c.uid, c.left, x, y);
        c.intent =
            drop::intent(&scene.state, c.uid, c.spot, &duels.pool(app), keys(duels, c.shown, held)).unwrap_or_default();
    }

    /// What pressed comes up.
    #[allow(clippy::too_many_arguments)] // The lift, and all it is read against.
    pub fn lifted(
        &mut self,
        app: &mut App,
        duels: &mut Duels,
        scene: &Scene,
        who: Who,
        at: (f32, f32),
        held: Holding,
        time: i64,
    ) -> bool {
        if let Some(slide) = self.slide.take_if(|s| s.who == who) {
            slid(duels, scene, slide);
            return true;
        }
        let Some(down) = self.down.take_if(|d| d.who == who) else { return false };
        let finger = down.who != Who::Mouse;
        match down.stage {
            Stage::Waiting => self.click(app, duels, scene, &down),
            Stage::Still { stirred } => {
                let still = !stirred && (at.0 - down.at.0).hypot(at.1 - down.at.1) <= SLOP_DP;
                let soon = time - down.time <= hold_ms(down.who) * TABLE_HOLD_LIFT;
                if finger && still && soon && down.hit == Hit::Table {
                    duels.open_spotlight("", Mode::Typing);
                }
            }
            Stage::Carrying => {
                self.carry_to(app, duels, scene, at, held);
                duels.carrying = false;
                if let Some(carry) = self.carry.take() {
                    put_down(app, duels, scene, &carry, held);
                }
            }
            Stage::Boxing => {
                if let Some(b) = self.boxed.take() {
                    picked_by(duels, scene, b, down.held.ctrl || down.held.shift);
                }
            }
            Stage::Rows { from, grid } => duels.strip_row = rows_at(from, &grid, down.at.1, at.1),
            Stage::Fling(fling) => {
                let clicked = fling.let_go(app, duels, scene, at, time);
                self.again = clicked.map(|lying| (lying, time + desk_mouse::DOUBLE_CLICK_MS));
            }
            Stage::Stowing { seat, coin } => {
                duels.stow_chance(app, seat, Some(coin));
            }
            Stage::Choosing { secondary } => answers(app, duels, scene, &down, secondary),
            Stage::Card | Stage::Spent => {}
        }
        true
    }

    /// The gesture was cut off: nothing is carried any more, and nothing happens.
    pub fn cut_off(&mut self, duels: &mut Duels) {
        self.down = None;
        self.slide = None;
        self.scrub = None;
        self.boxed = None;
        self.carry = None;
        self.again = None;
        super::dice::empty_handed(duels);
    }

    /// The right button on a card or a pile a screen reader named, wherever it is drawn.
    pub fn others(app: &App, duels: &mut Duels, scene: &Scene, hit: &Hit) {
        let x = match hit {
            Hit::Card(f) => f.center_x(),
            _ => 0.0,
        };
        right_click(app, duels, scene, hit, x);
    }

    /// A press let go where it was, before it was a hold.
    fn click(&mut self, app: &mut App, duels: &mut Duels, scene: &Scene, down: &Down) {
        let (x, y) = down.at;
        let hit = &down.hit;
        if let Some(from) = duels.link_target {
            if let Hit::Card(f) = hit
                && f.uid != from
            {
                duels.target_from_link(app, f.uid);
                return;
            }
            duels.link_target = None;
        }
        if let Some(attacker) = duels.attacking {
            let spot = scene.drop_at(duels, attacker, false, x, y);
            let intent = drop::intent(&scene.state, attacker, spot, &duels.pool(app), Held::default());
            if let Some(target) = intent.ok().as_ref().and_then(attack_of).map(|a| a.target) {
                duels.attack(app, target);
                return;
            }
            duels.attacking = None;
        }
        let twice = self.last_click.as_ref().is_some_and(|(last, at, double)| {
            last.same(hit) && down.time - at < desk_mouse::DOUBLE_CLICK_MS && !double
        });
        self.last_click = Some((*hit, down.time, twice));
        if twice {
            match hit {
                Hit::Card(_) => right_click(app, duels, scene, hit, x),
                // A pile's double-click is its click again; a finger's double-tap is its right-click, and the pile the
                // first tap opened is put away.
                Hit::Pile(seat, kind) if down.who != Who::Mouse => {
                    if duels.strip == Some((*seat, *kind)) {
                        duels.close_strip();
                    }
                    right_click(app, duels, scene, hit, x);
                }
                _ => {}
            }
            return;
        }
        match hit {
            Hit::Card(f) => click_card(app, duels, scene, f, down.held),
            Hit::Pile(seat, kind) if down.held.alt => look_at_pile(app, duels, *seat, *kind),
            Hit::Pile(seat, kind) => duels.open_pile(*seat, *kind),
            Hit::Chain => {
                if !scene.state.chain.is_empty() {
                    duels.resolve_chain(app, false);
                }
            }
            Hit::Table => {
                if duels.ordering.is_none() {
                    duels.clear_selection();
                }
                duels.attaching = None;
                duels.show_verbs(false);
                duels.chain_menu = None;
            }
        }
    }
}

/// How long a press is held for before it is a hold.
fn hold_ms(who: Who) -> i64 {
    if who == Who::Mouse { desk_mouse::HOLD_MS } else { desk_touch::hold_ms(LONG_PRESS_MS) }
}

fn keys(duels: &Duels, shown: bool, held: Holding) -> Held {
    Held { alt: held.alt, shift: held.shift, actor: duels.drag_actor(), unseen: !shown }
}

fn box_of(a: (f32, f32), b: (f32, f32)) -> Slot {
    Slot { left: a.0.min(b.0), top: a.1.min(b.1), width: (b.0 - a.0).abs(), height: (b.1 - a.1).abs() }
}

/// The row an open pile is at, a finger having gone from `y0` to `y`.
#[allow(clippy::cast_possible_truncation)] // A few rows.
fn rows_at(from: i32, grid: &StripGrid, y0: f32, y: f32) -> i32 {
    let rows = neue_kit::layout::kotlin_round((y0 - y) / grid.row_step);
    (from + rows).clamp(0, grid.rows - grid.visible_rows)
}

/// Whether a frame is the top card of a pile that is not open.
fn top_of(scene: &Scene, f: &CardFrame, seat: i32, kind: PileKind) -> bool {
    let place = scene.state.place_of(f.uid);
    f.shown
        && !f.in_strip
        && matches!(place, Some(Place::Pile(p)) if p.seat == seat && p.kind == kind && p.at == Some(0))
}

fn look_at_pile(app: &App, duels: &mut Duels, seat: i32, kind: PileKind) {
    let place = Some(Place::Pile(action::Pile { seat, kind, at: None }));
    let seen = action::Ping { seat: duels.bottom, kind: action::PING_LOOK.into(), uid: None, place };
    duels.do_one(app, DuelAction::Ping(seen));
}

/// `shortcutPress`: a press on the table while the Shortcut window asks: a card it lights is picked or let go, a zone takes the
/// card being placed, a pile holding some opens as a row; the right button reads the card.
fn answers(app: &App, duels: &mut Duels, scene: &Scene, down: &Down, secondary: bool) {
    match &down.hit {
        Hit::Card(f) if secondary => duels.inspected = Some(f.uid),
        Hit::Card(f) => duels.choose_card(f.uid),
        Hit::Pile(seat, kind) => {
            if !duels.choose_pile(*seat, *kind) {
                duels.inspected = None;
            }
        }
        _ => {
            if let Some(zone) = scene.zone_at(down.at.0, down.at.1) {
                duels.choose_zone(app, zone);
            }
        }
    }
}

/// The right button on something: what it does by itself, and first of all that a waiting attack is put away.
fn right_click(app: &App, duels: &mut Duels, scene: &Scene, hit: &Hit, x: f32) {
    if duels.attacking.take().is_some() {
        return;
    }
    match hit {
        Hit::Card(f) => {
            let seat = duels.seat_for(f.uid);
            if scene.plays(duels, f.uid, f.in_strip) {
                let verb = duels.default_verb(app, f.uid, seat);
                let zone = scene.zone_near(app, duels, f.uid, verb, x);
                duels.verb(app, f.uid, DuelVerb::Default, Aim { zone, ..Aim::default() });
            } else {
                let seat = Some(duels.bottom);
                duels.verb(app, f.uid, DuelVerb::Target, Aim { seat, ..Aim::default() });
            }
        }
        Hit::Pile(seat, PileKind::Deck) => {
            duels.act(app, &[DuelAction::Draw(action::Draw { seat: *seat, n: 1 })], Some(*seat));
        }
        Hit::Pile(seat, kind) => duels.open_pile(*seat, *kind),
        Hit::Chain => {
            if !scene.state.chain.is_empty() {
                duels.do_one(app, DuelAction::ChainClear);
            }
        }
        Hit::Table => duels.open_spotlight("", Mode::Typing),
    }
}

fn click_card(app: &App, duels: &mut Duels, scene: &Scene, f: &CardFrame, held: Holding) {
    let uid = f.uid;
    if let Some(card) = duels.attaching
        && card != uid
        && matches!(scene.state.place_of(uid), Some(Place::Zone(_)))
    {
        duels.attaching = None;
        duels.verb(app, card, DuelVerb::Attach, Aim { host: Some(uid), ..Aim::default() });
        return;
    }
    if held.alt {
        let kind = action::PING_LOOK.to_string();
        duels.do_one(app, DuelAction::Ping(action::Ping { seat: duels.bottom, kind, uid: Some(uid), place: None }));
    } else if held.ctrl || duels.selecting {
        duels.toggle_select(uid);
    } else if held.shift {
        duels.range_select(app, uid);
    } else {
        duels.inspected = Some(uid);
        duels.selection = vec![uid];
        duels.show_verbs(true);
    }
}

/// A carried card is let go.
fn put_down(app: &App, duels: &mut Duels, scene: &Scene, c: &Carry, held: Holding) {
    if !c.intent.none() {
        let several = duels.selection.contains(&c.uid) && duels.selection.len() > 1;
        let targets = match c.spot {
            Some(DropSpot::Pile(..)) if several => duels.selection.clone(),
            _ => vec![c.uid],
        };
        match c.spot {
            Some(DropSpot::Pile(_, PileKind::Deck, part)) if targets.len() > 1 && part != Some(DeckPart::Shuffle) => {
                // Several onto the Deck's top or bottom: their order first, in the ordering strip.
                let order: Vec<i32> = targets.into_iter().filter(|u| scene.state.card(*u).is_some()).collect();
                let bottom = part == Some(DeckPart::Bottom) || held.shift;
                duels.ordering = Some(Ordering { order, bottom, cursor: 0 });
            }
            _ => {
                let mut actions = Vec::new();
                for uid in &targets {
                    let shown = if *uid == c.uid { c.shown } else { duels.shows(app, *uid) };
                    let intent = drop::intent(&scene.state, *uid, c.spot, &duels.pool(app), keys(duels, shown, held));
                    actions.extend(intent.unwrap_or_default().actions);
                }
                let acted = duels.act(app, &actions, Some(duels.seat_for(c.uid)));
                if acted && (targets.len() > 1 || duels.selecting) {
                    duels.clear_selection();
                }
            }
        }
        duels.inspected = Some(c.uid);
    }
    // Carried out of an open pile and let go: the pile has done its work.
    if c.left {
        duels.close_strip();
    }
}

/// The box over the felt is let go: every card it touches is selected, beside what was when Ctrl or Shift is held.
fn picked_by(duels: &mut Duels, scene: &Scene, b: Slot, more: bool) {
    let mut picked = if more { duels.selection.clone() } else { Vec::new() };
    for f in &scene.frames {
        let lies = f.in_strip
            || match scene.state.place_of(f.uid) {
                Some(Place::Zone(_)) => true,
                Some(Place::Pile(p)) => p.kind == PileKind::Hand,
                _ => false,
            };
        let touched = f.x < b.right() && f.x + f.w > b.left && f.y < b.bottom() && f.y + f.h > b.top;
        if f.shown && lies && touched && !picked.contains(&f.uid) {
            picked.push(f.uid);
        }
    }
    if let [one] = picked.as_slice() {
        duels.inspected = Some(*one);
    }
    duels.show_verbs(picked.len() == 1);
    duels.selection = picked;
}

/// A card of the ordering strip is let go: a click chooses it, a drag moves it as many places as it went.
fn slid(duels: &mut Duels, scene: &Scene, slide: Slide) {
    let Some(o) = &mut duels.ordering else { return };
    if !slide.moved {
        o.cursor = slide.card;
        return;
    }
    let one = super::picks::order_card(&scene.layout, o.order.len()) + super::picks::ORDER_GAP;
    let steps = neue_kit::layout::kotlin_round(slide.by / one);
    if steps != 0 {
        duels.order_move(steps as isize, Some(slide.card));
    }
}
