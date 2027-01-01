//! The slide being made (`SlideCanvas.kt`): drawn as it will be shown, with what is selected on it, and one arbiter of every
//! press on it. A press is described as a [`PresentPress`] and done as [`present_input::classify`] reads it, so the help's
//! tables are what the canvas does.

use neue_core::input::desk_touch;
use neue_core::input::present_input::{self, PresentAction, PresentPress, PresentTarget};
use neue_core::present::edit::present_edits;
use neue_core::present::edit::slide_zoom;
use neue_core::present::edit::snap;
use neue_core::present::edit::transform::{self, Handle};
use neue_core::present::present_codec::geometry;
use neue_core::present::present_model::{Element, Presentation, Slide};
use neue_core::present::stage::slide_camera;
use neue_core::present::stage::webcam_layout::{self, Box};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node, Painter, Rect as Bounds};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use skia_safe::textlayout::TextAlign;
use std::rc::Rc;

use super::aloud;
use super::menus;
use super::words::{self, Words};
use crate::desk::{Button, Wheel};
use crate::fingers::{Finger, FingerPhase, LONG_PRESS_MS, SLOP_DP};
use crate::parts;
use crate::present::actions;
use crate::present::holder::{Presentations, Tab};
use crate::present::marks::{self, Marks, Selected};
use crate::present::stand::{self, Cards, Look, Place};
use crate::shell::{App, Drawn, MOUSE_SLOP};

/// The box presses are read in.
pub(super) const CANVAS: &str = "present:canvas";
/// A thing on the slide, by its id, as its page's own hands know it.
pub(super) const ITEM: &str = "present:item:";
/// The same thing while its words are written in, as a reader knows it.
const WORDS: &str = "present:words:";
const ZOOM_OUT: &str = "present:zoom:out";
const ZOOM_IN: &str = "present:zoom:in";
const ZOOM_FIT: &str = "present:zoom:fit";
const SEVERAL: &str = "present:several";
const SHAPE: &str = "present:shape";
/// The header on a phone, which runs along.
const HEADER: &str = "scroll:across:present:header";
/// The room over the slide, in dp, that has some for the hint beside what a finger presses.
const HINTED: f32 = 480.0;

/// How far a notch of the wheel moves a zoomed slide, in pixels.
const WHEEL_PAN: f32 = 48.0;
/// Two clicks no further apart than this, in milliseconds, are a double one.
const DOUBLE: i64 = 380;
/// How near a handle a press takes it, in pixels: a finger's, and a mouse's.
const REACH: (f32, f32) = (22.0, 10.0);

/// What a press turned into.
#[derive(Debug, Clone, PartialEq)]
enum Drag {
    /// What is selected, each by where it stood.
    Move(Vec<(String, Box)>),
    /// One by a handle.
    Resize(String, Handle, Box, f32),
    /// One turned.
    Rotate(String, Box),
    /// A box that picks what it touches.
    Marquee,
    /// The camera on this slide, whole or by a handle.
    Camera(Box, Option<Handle>),
}

/// Where a press landed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Landed {
    Handle,
    Round,
    Camera,
    CameraHandle,
    Element,
    Canvas,
}

/// A press until it is over.
struct Hand {
    /// The finger, or none for the mouse.
    finger: Option<i32>,
    /// Where it came down: on the box, and on the slide.
    from: (f32, f32),
    at: (f32, f32),
    began: i64,
    press: PresentPress,
    landed: Landed,
    hit: Option<String>,
    drag: Option<Drag>,
    /// What was selected before it.
    before: Vec<String>,
    /// Whether it has gone past the slop, and then whether a copy is still to be left behind and whether the shape is kept.
    moved: Option<(bool, bool)>,
    /// It opened a menu, or a second finger joined it: nothing more comes of it.
    spent: bool,
}

/// The canvas's hands.
#[derive(Default)]
pub(super) struct Canvas {
    hand: Option<Hand>,
    /// Fingers down on it, and what the two of them were at: their middle, how far apart, and whether they have spread.
    fingers: Vec<(i32, (f32, f32))>,
    two: Option<((f32, f32), f32)>,
    spread: bool,
    gestures: u64,
    /// The last click, for a second on the same thing.
    clicked: Option<(String, i64)>,
}

/// The slide in view with what stands on it.
struct Seen {
    slide: Slide,
    stage: Box,
    zone: Option<Box>,
}

fn seen(present: &Presentations) -> Option<Seen> {
    let show = present.stands.show(present.open()?);
    let at = i32::try_from(present.slide_index()).ok()?;
    Some(Seen { slide: present.slide()?.clone(), stage: show.stage(at), zone: show.zone(at) })
}

fn near(a: (f32, f32), b: (f32, f32), reach: f32) -> bool {
    (a.0 - b.0).abs() < reach && (a.1 - b.1).abs() < reach
}

/// The handle of a box under `at`.
fn handle_at(b: &Box, rotation: f32, at: (f32, f32), reach: f32) -> Option<Handle> {
    Handle::ENTRIES.into_iter().find(|handle| near(at, transform::handle_point(b, rotation, *handle), reach))
}

fn is_corner(handle: Handle) -> bool {
    handle.hx() != 0 && handle.hy() != 0
}

/// `at` on the slide, of a place on the box.
fn on_slide(present: &Presentations, at: (f32, f32)) -> (f32, f32) {
    let (w, h) = present.view;
    (present.zoom.to_canvas_x(at.0, w, h), present.zoom.to_canvas_y(at.1, w, h))
}

/// Where a press at `at` lands, what it would drag, and whether it is on a corner: a handle of the one selected, the camera, which
/// stands over everything, something (`hit`), or the slide.
fn landing(
    present: &Presentations,
    on: &Seen,
    hit: Option<&Element>,
    (at, reach, s): ((f32, f32), f32, f32),
) -> (Landed, Option<Drag>, bool) {
    let mut landed = Landed::Canvas;
    let mut drag = None;
    let mut on_corner = false;
    let selected = actions::selected(present);
    if let [only] = selected[..]
        && !only.locked
        && present.writing.is_none()
    {
        let b = geometry::of(only, &on.stage);
        if near(at, marks::knob(&b, only.rotation, s), reach) {
            (landed, drag) = (Landed::Round, Some(Drag::Rotate(only.id.clone(), b)));
        } else if let Some(handle) = handle_at(&b, only.rotation, at, reach) {
            (landed, on_corner) = (Landed::Handle, is_corner(handle));
            drag = Some(Drag::Resize(only.id.clone(), handle, b, only.rotation));
        }
    }
    if let (None, true, Some(zone)) = (&drag, present.camera_picked, &on.zone)
        && let Some(handle) = handle_at(zone, 0.0, at, reach)
    {
        (landed, on_corner) = (Landed::CameraHandle, is_corner(handle));
        drag = Some(Drag::Camera(zone.clone(), Some(handle)));
    }
    if drag.is_none() {
        landed = if on.zone.as_ref().is_some_and(|zone| zone.contains(at.0, at.1)) {
            Landed::Camera
        } else if hit.is_some() {
            Landed::Element
        } else {
            Landed::Canvas
        };
    }
    (landed, drag, on_corner)
}

impl Canvas {
    /// Whether a press on it is under way.
    pub(super) fn held(&self) -> bool {
        self.hand.is_some() || !self.fingers.is_empty()
    }

    /// When a finger held still opens the menu.
    pub(super) fn wakes(&self) -> Option<i64> {
        let hand = self.hand.as_ref().filter(|hand| hand.finger.is_some() && hand.moved.is_none() && !hand.spent)?;
        Some(hand.began + desk_touch::hold_ms(LONG_PRESS_MS))
    }

    /// Whatever it was at is let go of where it stands.
    pub(super) fn let_go(&mut self, present: &mut Presentations) {
        (self.hand, self.two, self.spread) = (None, None, false);
        self.fingers.clear();
        present.guides.clear();
        present.marquee = None;
    }

    /// The wheel over the slide: with Ctrl it zooms round the pointer, else it moves a zoomed slide, across with Shift.
    pub(super) fn wheel(present: &mut Presentations, wheel: Wheel, at: (f32, f32), ctrl: bool) -> bool {
        let mut press = PresentPress::new(PresentTarget::Canvas);
        (press.wheel, press.ctrl, press.shift) = (true, ctrl, wheel.shift);
        let (w, h) = present.view;
        match present_input::classify(press) {
            Some(PresentAction::Zoom) if wheel.notches != 0.0 => {
                let factor = if wheel.notches < 0.0 { slide_zoom::STEP } else { 1.0 / slide_zoom::STEP };
                present.zoom = present.zoom.zoom_around(factor, at, (w, h));
                true
            }
            Some(PresentAction::Pan) if present.zoom.zoom > 1.0 => {
                let by = -wheel.notches * WHEEL_PAN;
                let (dx, dy) = if wheel.shift { (by, 0.0) } else { (0.0, by) };
                present.zoom = present.zoom.panned(dx, dy, w, h);
                true
            }
            _ => false,
        }
    }

    /// A press at `from` on the box, by the mouse's `button` or a finger.
    pub(super) fn pressed(
        &mut self,
        app: &mut App,
        present: &mut Presentations,
        (from, corner): ((f32, f32), (f32, f32)),
        (finger, button): (Option<i32>, Button),
        time: i64,
    ) {
        let Some(on) = seen(present) else { return };
        self.gestures += 1;
        present.sorter_focused = false;
        let at = on_slide(present, from);
        let s = present.zoom.scale(present.view.0, present.view.1);
        let held = app.holding;
        let after_duplicate = std::mem::take(&mut present.just_duplicated);
        let before = present.selection.clone();
        let reach = if finger.is_some() { REACH.0 } else { REACH.1 } / s;
        let under = |e: &&Element| transform::hit(&geometry::of(e, &on.stage), e.rotation, at.0, at.1, 6.0 / s);
        let hit = on.slide.elements.iter().rev().find(under);
        if present.writing.is_some() && hit.map(|e| &e.id) != present.writing.as_ref() {
            present.writing = None;
        }
        let (landed, drag, on_corner) = landing(present, &on, hit, (at, reach, s));
        let press = PresentPress {
            finger: finger.is_some(),
            secondary: button == Button::Secondary,
            shift: held.shift,
            ctrl: held.ctrl,
            alt: held.alt,
            round_handle: landed == Landed::Round,
            corner: on_corner,
            select_several: present.select_several,
            keep_shape: present.keep_shape,
            after_duplicate,
            ..PresentPress::new(match landed {
                Landed::Handle | Landed::Round | Landed::CameraHandle => PresentTarget::Handle,
                Landed::Element | Landed::Camera => PresentTarget::Element,
                Landed::Canvas => PresentTarget::Canvas,
            })
        };
        let hit = hit.map(|e| e.id.clone());
        let mut hand =
            Hand { finger, from, at, began: time, press, landed, hit, drag, before, moved: None, spent: false };
        if present_input::classify(press) == Some(PresentAction::Menu) {
            open_menu(app, present, &hand, (from.0 + corner.0, from.1 + corner.1));
            hand.spent = true;
            self.hand = Some(hand);
            return;
        }
        // What is under it is selected at the press, so that a drag carries it.
        let adding = PresentPress { target: PresentTarget::Element, ..press };
        let adds = present_input::classify(adding) == Some(PresentAction::AddToSelection);
        match (landed, &hand.hit, &on.zone) {
            (Landed::Camera, _, Some(zone)) => {
                present.selection.clear();
                present.camera_picked = true;
                hand.drag = Some(Drag::Camera(zone.clone(), None));
            }
            (Landed::Element, Some(id), _) => {
                pick(present, id, adds);
                let moving = |e: &&Element| present.selection.contains(&e.id) && !e.locked;
                let moving: Vec<_> = on.slide.elements.iter().filter(moving).collect();
                if !moving.is_empty() {
                    let from = moving.into_iter().map(|e| (e.id.clone(), geometry::of(e, &on.stage)));
                    hand.drag = Some(Drag::Move(from.collect()));
                }
                if matches!(present.tab, Tab::Deck | Tab::Theme | Tab::Slide) {
                    present.tab = Tab::Element;
                }
            }
            (Landed::Canvas, ..) => {
                if !adds {
                    present.selection.clear();
                }
                present.camera_picked = false;
                hand.drag = Some(Drag::Marquee);
            }
            _ => {}
        }
        self.hand = Some(hand);
    }

    /// The press at `to` on the box now. Whether anything changed.
    pub(super) fn moved(&mut self, app: &App, present: &mut Presentations, to: (f32, f32), density: f32) -> bool {
        let gesture = format!("drag-{}", self.gestures);
        let Some(hand) = self.hand.as_mut().filter(|hand| !hand.spent) else { return false };
        if hand.moved.is_none() {
            let slop = if hand.finger.is_some() { SLOP_DP } else { MOUSE_SLOP } * density;
            if (to.0 - hand.from.0).hypot(to.1 - hand.from.1) < slop {
                return false;
            }
            let does = present_input::classify(PresentPress { moved: true, ..hand.press });
            let copies = does == Some(PresentAction::DuplicateMove) && !hand.press.after_duplicate;
            hand.moved = Some((copies, does == Some(PresentAction::ResizeKeepShape)));
        }
        let Some(on) = seen(present) else { return false };
        let now = on_slide(present, to);
        let by = (now.0 - hand.at.0, now.1 - hand.at.1);
        let (mut copies, keep) = hand.moved.unwrap_or_default();
        let held = app.holding;
        let near = 8.0 / present.zoom.scale(present.view.0, present.view.1);
        match &mut hand.drag {
            None => return false,
            Some(Drag::Move(from)) => {
                if std::mem::take(&mut copies) {
                    leave_copies(present, &on, from, &gesture);
                    hand.moved = Some((false, keep));
                }
                carry(present, &on, from, (by, near, !held.ctrl), &gesture);
            }
            Some(Drag::Resize(id, handle, from, rotation)) => {
                let own = [Element::IMAGE, Element::CARD];
                let pictured = on.slide.element(id).is_some_and(|e| own.contains(&e.kind.as_str()));
                let keep_aspect = keep || held.shift || is_corner(*handle) && pictured;
                let drag = transform::Drag { dx: by.0, dy: by.1, keep_aspect, from_centre: held.alt };
                let b = transform::resize(from, *rotation, *handle, drag);
                let place = |e: Element| geometry::place(&e, &b, &on.stage);
                actions::on_elements(present, std::slice::from_ref(id), "Resize", Some(&gesture), place);
            }
            Some(Drag::Rotate(id, from)) => {
                let rotation = transform::rotation(from, now.0, now.1, held.shift);
                let turn = |e: Element| Element { rotation, ..e };
                actions::on_elements(present, std::slice::from_ref(id), "Turn", Some(&gesture), turn);
            }
            Some(Drag::Camera(from, handle)) => {
                let b = match handle {
                    None => {
                        let mut targets = vec![Box::canvas(), webcam_layout::safe()];
                        targets.extend(on.slide.elements.iter().map(|e| geometry::of(e, &on.stage)));
                        let b = transform::moved(from, by.0, by.1);
                        let (dx, dy) = caught(present, &b, &targets, (near, !held.ctrl));
                        transform::moved(&b, dx, dy)
                    }
                    Some(handle) => {
                        let keep_aspect = keep || held.shift;
                        let drag = transform::Drag { dx: by.0, dy: by.1, keep_aspect, from_centre: held.alt };
                        transform::resize(from, 0.0, *handle, drag)
                    }
                };
                let moved = |slide: Slide| slide_camera::moved(slide, &b);
                actions::on_slide(present, "Move the camera", Some(&gesture), moved);
            }
            Some(Drag::Marquee) => {
                let (x, y) = (hand.at.0.min(now.0), hand.at.1.min(now.1));
                let picks = Box::new(x, y, by.0.abs(), by.1.abs());
                let adds = hand.press.shift || hand.press.ctrl;
                let mut selection = if adds { hand.before.clone() } else { Vec::new() };
                for e in &on.slide.elements {
                    let stands = transform::bounds(&geometry::of(e, &on.stage), e.rotation);
                    if stands.intersects(&picks) && !selection.contains(&e.id) {
                        selection.push(e.id.clone());
                    }
                }
                present.selection = selection;
                present.marquee = Some(picks);
            }
        }
        true
    }

    /// The press is over: what a click does, when it never moved.
    pub(super) fn lifted(&mut self, present: &mut Presentations, time: i64) {
        let Some(hand) = self.hand.take() else { return };
        present.guides.clear();
        present.marquee = None;
        present.seal();
        if hand.spent || hand.moved.is_some() {
            return;
        }
        let last = self.clicked.take();
        let double = last.is_some_and(|(id, at)| hand.hit.as_ref() == Some(&id) && time - at < DOUBLE);
        self.clicked = hand.hit.clone().map(|id| (id, time));
        let Some(slide) = present.slide() else { return };
        // A card of a slide of the deck, with nothing selected: talked about here, or not.
        let on_deck = hand.landed == Landed::Canvas && slide.deck.is_some() && hand.before.is_empty();
        let card = Some(on_deck && !present.camera_picked).filter(|on| *on).and_then(|_| {
            let show = present.stands.show(present.open()?);
            let frame = show.deck_frame(i32::try_from(present.slide_index()).ok()?, false)?;
            frame.cards.iter().find(|card| card.place.contains(hand.at.0, hand.at.1)).map(|card| card.id)
        });
        let press = match card {
            Some(_) => PresentPress { target: PresentTarget::StageCard, ..hand.press },
            None => PresentPress { taps: if double { 2 } else { 1 }, ..hand.press },
        };
        match (present_input::classify(press), card, hand.hit) {
            (Some(PresentAction::EditText), _, Some(id)) if hand.landed == Landed::Element => {
                let worded = |e: &Element| [Element::TEXT, Element::SHAPE].contains(&e.kind.as_str()) && !e.locked;
                if slide.element(&id).is_some_and(worded) {
                    present.selection = vec![id.clone()];
                    present.writing = Some(id);
                }
            }
            (Some(PresentAction::FocusCard), Some(card), _) => actions::toggle_focus(present, card),
            // What a click selects was selected at the press.
            _ => {}
        }
    }

    /// Time passed under a finger held still: its menu, once it is time.
    pub(super) fn tick(&mut self, app: &mut App, present: &mut Presentations, corner: (f32, f32), time: i64) -> bool {
        if self.wakes().is_none_or(|at| time < at) {
            return false;
        }
        let Some(hand) = &mut self.hand else { return false };
        hand.spent = true;
        if present_input::classify(PresentPress { held: true, ..hand.press }) == Some(PresentAction::Menu) {
            open_menu(app, present, hand, (hand.from.0 + corner.0, hand.from.1 + corner.1));
        }
        true
    }

    /// A finger on it: the first is a press, and a second beside it zooms and carries the slide.
    pub(super) fn finger(
        &mut self,
        app: &mut App,
        present: &mut Presentations,
        (finger, corner, density): (Finger, (f32, f32), f32),
        time: i64,
    ) -> bool {
        let at = (finger.x - corner.0, finger.y - corner.1);
        match finger.phase {
            FingerPhase::Down => {
                self.fingers.push((finger.id, at));
                match self.fingers.len() {
                    1 => self.pressed(app, present, (at, corner), (Some(finger.id), Button::Primary), time),
                    2 => {
                        let taken = self.hand.as_ref().is_some_and(|hand| hand.moved.is_none() && !hand.spent);
                        (self.two, self.spread) = (None, false);
                        if let Some(hand) = &mut self.hand {
                            if hand.moved.is_some() {
                                present.guides.clear();
                                present.marquee = None;
                                present.seal();
                            }
                            hand.spent = true;
                        }
                        if taken {
                            self.two = self.pair();
                        }
                    }
                    _ => self.two = None,
                }
                true
            }
            FingerPhase::Moved => {
                if let Some(one) = self.fingers.iter_mut().find(|(id, _)| *id == finger.id) {
                    one.1 = at;
                }
                if self.fingers.len() == 2 {
                    return self.together(present);
                }
                let first = self.hand.as_ref().is_some_and(|hand| hand.finger == Some(finger.id));
                first && self.moved(app, present, at, density)
            }
            FingerPhase::Up => {
                self.fingers.retain(|(id, _)| *id != finger.id);
                self.two = None;
                if self.fingers.is_empty() {
                    self.lifted(present, time);
                }
                true
            }
            FingerPhase::Cancelled => {
                self.let_go(present);
                true
            }
        }
    }

    /// Where the middle of two fingers is, and how far apart they are.
    fn pair(&self) -> Option<((f32, f32), f32)> {
        let [(_, a), (_, b)] = self.fingers[..] else { return None };
        Some(((f32::midpoint(a.0, b.0), f32::midpoint(a.1, b.1)), (a.0 - b.0).hypot(a.1 - b.1).max(1.0)))
    }

    /// Two fingers moved: spread or pinched they zoom round their middle, together they carry the zoomed slide.
    fn together(&mut self, present: &mut Presentations) -> bool {
        let (Some((was, apart)), Some((now, far))) = (self.two, self.pair()) else { return false };
        self.two = Some((now, far));
        self.spread |= (far - apart).abs() > 0.5;
        let press = PresentPress {
            finger: true,
            fingers: 2,
            spread: self.spread,
            moved: true,
            ..PresentPress::new(PresentTarget::Canvas)
        };
        let (w, h) = present.view;
        if present_input::classify(press) == Some(PresentAction::Zoom) {
            present.zoom = present.zoom.zoom_around(far / apart, now, (w, h));
        }
        present.zoom = present.zoom.panned(now.0 - was.0, now.1 - was.1, w, h);
        true
    }
}

/// `id` and its group selected, or put in or out of what is.
fn pick(present: &mut Presentations, id: &str, adds: bool) {
    let group = present.group_of(id);
    present.camera_picked = false;
    let on = present.selection.iter().any(|it| it == id);
    if adds && on {
        present.selection.retain(|it| !group.contains(it));
    } else if adds {
        let new: Vec<String> = group.into_iter().filter(|it| !present.selection.contains(it)).collect();
        present.selection.extend(new);
    } else if !on {
        present.selection = group;
    }
}

/// The menu of what a press is on, which is selected first, or of the slide.
fn open_menu(app: &mut App, present: &mut Presentations, hand: &Hand, at: (f32, f32)) {
    app.menu = Some(match (hand.landed, &hand.hit) {
        (Landed::Camera | Landed::CameraHandle, _) => {
            present.selection.clear();
            present.camera_picked = true;
            menus::camera(at)
        }
        (Landed::Canvas, _) => {
            present.selection.clear();
            present.camera_picked = false;
            menus::canvas(present, at)
        }
        (_, hit) => {
            if let Some(id) = hit.as_ref().filter(|id| !present.selection.contains(id)) {
                present.selection = present.group_of(id);
            }
            present.camera_picked = false;
            menus::element(present, at)
        }
    });
}

/// How much further `b` goes to what catches it, its guides drawn; nowhere while nothing may.
fn caught(present: &mut Presentations, b: &Box, targets: &[Box], (near, catches): (f32, bool)) -> (f32, f32) {
    if !catches {
        present.guides.clear();
        return (0.0, 0.0);
    }
    let snapped = snap::moving(b, targets, near);
    present.guides = snapped.guides;
    (snapped.dx, snapped.dy)
}

/// Copies of what is carried left in its place, and the copies carried on.
fn leave_copies(present: &mut Presentations, on: &Seen, from: &mut Vec<(String, Box)>, gesture: &str) {
    let ids: Vec<String> = from.iter().map(|(id, _)| id.clone()).collect();
    let mut made = Vec::new();
    present.edit("Copy", Some(gesture), |p, random| {
        let (next, copies) = present_edits::duplicate_elements(p, &on.slide.id, &ids, 0.0, random);
        made = copies;
        next
    });
    let copies = present.slide().map(|slide| slide.elements.iter().filter(|e| made.contains(&e.id)));
    *from = copies.into_iter().flatten().map(|e| (e.id.clone(), geometry::of(e, &on.stage))).collect();
    present.selection = made;
}

/// What was picked up from `from`, `by` so far on.
fn carry(
    present: &mut Presentations,
    on: &Seen,
    from: &[(String, Box)],
    ((dx, dy), near, catches): ((f32, f32), f32, bool),
    gesture: &str,
) {
    let moved: Vec<Box> = from.iter().map(|(_, b)| transform::moved(b, dx, dy)).collect();
    let Some(whole) = Box::around(&moved) else { return };
    let mut targets = vec![Box::canvas(), webcam_layout::safe(), on.stage.clone()];
    targets.extend(on.zone.clone());
    let others = on.slide.elements.iter().filter(|e| from.iter().all(|(id, _)| *id != e.id));
    targets.extend(others.map(|e| geometry::of(e, &on.stage)));
    let further = caught(present, &whole, &targets, (near, catches));
    let ids: Vec<String> = from.iter().map(|(id, _)| id.clone()).collect();
    actions::on_elements(present, &ids, "Move", Some(gesture), |e| {
        let Some((_, b)) = from.iter().find(|(id, _)| *id == e.id) else { return e };
        geometry::place(&e, &transform::moved(b, dx + further.0, dy + further.1), &on.stage)
    });
}

// ---- how it is drawn -------------------------------------------------------------------------------------------------

/// The canvas as the page hands it out.
pub(super) struct Sheet<'a> {
    pub kit: &'a Kit,
    pub app: &'a App,
    pub present: &'a Presentations,
    pub writing: Option<&'a Words>,
}

/// How high the header over it is, in dp.
pub(super) fn header_high(touch: bool) -> f32 {
    if touch { 48.0 } else { 32.0 }
}

/// The room round the slide's box: either side and under it, in dp.
pub(super) const ROUND: f32 = 20.0;

impl Sheet<'_> {
    /// The header, and the slide under it in `size` pixels.
    pub(super) fn draw(&self, size: (i32, i32)) -> Node {
        let kit = self.kit;
        let head = kit.px(header_high(self.app.builder.form.touch()));
        let round = kit.px(ROUND);
        let within = ((size.0 - 2 * round).max(1), (size.1 - head - round).max(1));
        Node::column(
            0,
            Bias::START,
            vec![
                self.header(size.0).outside(vec![Modifier::Width(size.0), Modifier::Height(head)]),
                // A slide drawn close runs on to the pane's own edges.
                self.slide(within).outside(vec![Modifier::Clip, Modifier::Padding(round, 0, round, round)]),
            ],
        )
    }

    /// What a click does here, a finger's two switches, and the zoom.
    fn header(&self, width: i32) -> Node {
        let (kit, present) = (self.kit, self.present);
        let form = self.app.builder.form;
        // An upright tablet's slide is as narrow as a phone's lying down: the hint gives way to what can be pressed.
        let (touch, phone) = (form.touch(), form.phone() || form.touch() && parts::under(kit, width, HINTED));
        let press = |words: &str, name: &str| {
            let on = kit.action(words, ActionStyle::default());
            on.pressing(Press::new(name))
        };
        let mut row = Vec::new();
        let dropping = self.app.dropping;
        if !phone || dropping {
            let role = if dropping { Role::TextMedium } else { Role::Text };
            let colour = if dropping { kit.colors.ink } else { kit.colors.quiet };
            let words = kit.nu_text(&self.hint(touch), role, colour, Some(1), TextAlign::Left);
            row.push(if phone { words } else { words.weighted(1.0, true) });
        }
        if touch {
            row.push(kit.toggle(present.select_several, "Select several", true).pressing(Press::new(SEVERAL)));
            row.push(kit.toggle(present.keep_shape, "Keep shape", true).pressing(Press::new(SHAPE)));
        }
        let zoom = present.zoom.zoom;
        let step = |glyph: &str, name: &str, label: &str, off: bool, why: &str| {
            kit.glyph(glyph, off, false).pressing(Press::labelled(name, label).unless(off, Some(why)))
        };
        row.push(step("\u{2212}", ZOOM_OUT, "Zoom out", zoom <= slide_zoom::MIN, "The whole slide shows"));
        let percent = kit.words_line(&format!("{}%", present.zoom.percent()), false, TextAlign::Center);
        row.push(percent.with(Modifier::WidthIn(kit.px(40.0), neue_kit::layout::INFINITY)));
        row.push(step("+", ZOOM_IN, "Zoom in", zoom >= slide_zoom::MAX, "As close as it goes"));
        if !present.zoom.is_fitted() {
            row.push(press("Fit", ZOOM_FIT));
        }
        let round = kit.px(if phone { 12.0 } else { ROUND });
        let row = Node::row(0, Bias::CENTER, row);
        if phone {
            let runs = vec![Modifier::Named(HEADER.into()), Modifier::HorizontalScrolled(self.app.scrolled(HEADER))];
            return row.outside(runs).with(Modifier::Padding(round, 0, round, 0));
        }
        row.with(Modifier::FillMaxWidth).with(Modifier::Padding(round, 0, round, 0))
    }

    fn hint(&self, touch: bool) -> String {
        let present = self.present;
        let click = if touch { "Tap" } else { "Click" };
        let decked = present.slide().is_some_and(|slide| slide.deck.is_some());
        let camera = seen(present).is_some_and(|on| on.zone.is_some());
        if self.app.dropping {
            "Drop the picture to add it to this slide".into()
        } else if present.camera_picked {
            "Drag the frame or a corner. Delete hides it.".into()
        } else if present.writing.is_some() {
            "Press Esc to finish editing.".into()
        } else if decked && present.selection.is_empty() {
            format!("{click} a card to focus on it.")
        } else if !present.selection.is_empty() {
            format!("Drag to move. {} for more.", if touch { "Hold" } else { "Right-click" })
        } else if camera {
            format!("{click} the camera frame to move it.")
        } else {
            format!("{click} to edit or drag to select.")
        }
    }

    /// The slide where the zoom has it, its edge, and the marks over it.
    fn slide(&self, (w, h): (i32, i32)) -> Node {
        let present = self.present;
        let (Some(open), Some(on)) = (present.open(), seen(present)) else { return Node::space() };
        let view = (w as f32, h as f32);
        let zoom = present.zoom.kept(view.0, view.1);
        let s = zoom.scale(view.0, view.1);
        let corner = (zoom.origin_x(view.0, view.1), zoom.origin_y(view.0, view.1));
        let round = |v: f32| neue_kit::layout::kotlin_round(v);
        let size = (round(Presentation::WIDTH * s).max(1), round(Presentation::HEIGHT * s).max(1));
        let cards = Cards::new(self.kit, self.app, present, Place::Canvas, open);
        let look = Look { editing: true, ..Look::default() };
        let slide = marks::edged(self.kit, stand::node(&cards, open, present.slide_index(), size, &look), size, false);
        let marks = self.marks(&on);
        let (ink, paper) = (self.kit.colors.ink, self.kit.colors.paper);
        let draw = Painter::still(Rc::new(move |canvas: &skia_safe::Canvas, b: Bounds| {
            canvas.save();
            canvas.translate((b.x as f32 + corner.0, b.y as f32 + corner.1));
            marks.draw(canvas, s, (ink, paper));
            canvas.restore();
        }));
        let fill = || vec![Modifier::Width(w), Modifier::Height(h)];
        let slide = Node::place(vec![(round(corner.0), round(corner.1))], vec![slide]).outside(fill());
        // The words being written here, a field's as any other is; whoever hears the page has them where they stand (`told`).
        let written = present.slide().zip(present.writing.as_ref()).and_then(|(slide, id)| slide.element(id));
        let written = written.filter(|_| !self.app.listened).map(|e| Modifier::Editable(words::plain(e)));
        let over = Node::space().outside(fill().into_iter().chain([Modifier::Draw(draw)]).chain(written).collect());
        let mut layers = vec![slide, over];
        if self.app.listened {
            layers.push(self.told(&on, corner, s).outside(fill()));
        }
        Node::stack((Bias::START, Bias::START), layers).outside([fill(), vec![Modifier::Named(CANVAS.into())]].concat())
    }

    /// What stands on the slide, each where it is drawn, for whoever hears the page: a press on one is a click there.
    fn told(&self, on: &Seen, corner: (f32, f32), s: f32) -> Node {
        let round = |v: f32| neue_kit::layout::kotlin_round(v);
        let each = on.slide.elements.iter().enumerate().map(|(i, e)| {
            let b = geometry::of(e, &on.stage);
            let named = format!("{ITEM}{}", e.id);
            let mut size = vec![Modifier::Width(round(b.w * s).max(1)), Modifier::Height(round(b.h * s).max(1))];
            // Written in, it is another thing to a reader, a field, or it would hear nothing of having come to it.
            let is = if self.present.writing.as_ref() == Some(&e.id) {
                size.push(Modifier::Editable(words::plain(e)));
                Is::a(What::Field).called(aloud::place(&on.slide, i)).known(&format!("{WORDS}{}", e.id))
            } else {
                let picked = self.present.selection.contains(&e.id);
                Is::a(What::Item).called(aloud::element(self.app, &on.slide, i)).on(picked)
            };
            let is = is.hands(named, "Its menu");
            ((round(corner.0 + b.x * s), round(corner.1 + b.y * s)), Node::space().outside(size).is(is))
        });
        let (places, items) = each.unzip();
        Node::place(places, items)
    }

    fn marks(&self, on: &Seen) -> Marks {
        let present = self.present;
        let selected = actions::selected(present);
        let writing = self.writing.and_then(|words| words::marks(present, words, &on.stage, self.kit.raster));
        Marks {
            handles: selected.first().is_some_and(|e| !e.locked) && present.writing.is_none(),
            selected: selected
                .iter()
                .map(|e| Selected { at: geometry::of(e, &on.stage), rotation: e.rotation })
                .collect(),
            camera: on.zone.clone().filter(|_| present.camera_picked),
            guides: present.guides.clone(),
            marquee: present.marquee.clone(),
            writing,
        }
    }
}

/// Something of the header's pressed. Whether it was.
pub(super) fn chose(present: &mut Presentations, name: &str) -> bool {
    match name {
        ZOOM_OUT => present.zoom_step(false),
        ZOOM_IN => present.zoom_step(true),
        ZOOM_FIT => present.zoom_by(None),
        SEVERAL => present.select_several = !present.select_several,
        SHAPE => present.keep_shape = !present.keep_shape,
        _ => return false,
    }
    true
}

/// The corner of the slide's box in the window, and whether `at` is in it.
pub(super) fn corner(drawn: &Drawn<'_>, at: (f32, f32)) -> Option<((f32, f32), bool)> {
    let r = drawn.placed.whole(CANVAS)?;
    Some(((r[0], r[1]), at.0 >= r[0] && at.0 < r[2] && at.1 >= r[1] && at.1 < r[3]))
}
