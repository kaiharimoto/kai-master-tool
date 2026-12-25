//! `core/world/desk/DeskReducer.kt`: one [`DeskOp`] at a time, pure. One window in front or none, a minimised one never;
//! at most twelve open and eight of Ai's apps; a window moves only where it was told, and its normal frame outlives every
//! snap and maximise.
//!
//! Parity lane: `world-desk`.

use crate::ai::first_min;
use crate::duel::Thrown;

use super::super::world::{AI, YOU};
use super::app_ref::AppRef;
use super::desk_model::{
    Desk, DeskOp, DeskStep, DeskWindow, Direction, Edge, IconCell, MAX_APP_WINDOWS, MAX_WINDOWS, TurnFacts, WindowMode,
};
use super::desk_placer::{self, MIN};
use super::desk_tidy;
use super::focus_policy::FocusDecision;
use super::geometry::{DeskArea, DeskPoint, DeskRect, DeskSize, coerce_in};
use super::snap_zones::{self, Snap};

/// `TITLE_GRIP`: how far below the pointer a window's top stands when it comes off a snap.
const TITLE_GRIP: f64 = 16.0;
/// `GRIP`: how much of a dragged window stays on the desktop, across.
const GRIP: f64 = 96.0;

/// `Desk.step(op, area)`.
///
/// # Errors
///
/// A desktop too small for a window, where Kotlin's `coerceIn` throws.
pub fn step(d: &Desk, op: &DeskOp, area: &DeskArea) -> Result<DeskStep, Thrown> {
    let desk = match op {
        DeskOp::Open { app, at, by, behind, size } => {
            return open(d.clone(), app, *at, by, *behind, *size, area);
        }
        DeskOp::Arrive { app, decision, at, size } => {
            let key = app.key();
            let mut marked = d.clone();
            marked.ai = Some(key.clone());
            marked.facts.last = Some(key);
            return match decision {
                FocusDecision::Mark => Ok(DeskStep { desk: marked, evicted: Vec::new() }),
                FocusDecision::Raise => open(marked, app, *at, AI, false, *size, area),
                FocusDecision::Behind => open(marked, app, *at, AI, true, *size, area),
            };
        }
        DeskOp::Focus { app, at, person } => focus(d.clone(), app, *at, *person),
        DeskOp::Unfocus => Desk { front: None, ..d.clone() },
        DeskOp::DragStart { app, pointer, at } => drag_start(d, app, *pointer, *at, area)?,
        DeskOp::Drag { app, dx, dy } => edit(d.clone(), app, |w| drag(w, *dx, *dy, area))?,
        DeskOp::DragEnd { app, pointer } => edit(d.clone(), app, |w| {
            match snap_zones::zone(*pointer, &area.full) {
                None => {}
                Some(Snap::Top) => (w.mode, w.snap) = (WindowMode::Maximised, None),
                Some(zone) => (w.mode, w.snap) = (WindowMode::Snapped, Some(zone)),
            }
            Ok(())
        })?,
        DeskOp::Resize { app, edge, dx, dy } => edit(d.clone(), app, |w| resize(w, *edge, *dx, *dy, area))?,
        DeskOp::ToggleMaximise { app, at } => toggle_max(d.clone(), app, *at),
        DeskOp::Minimise(app) => minimise(d.clone(), app),
        DeskOp::SnapKey { app, direction, at } => snap_key(d.clone(), app, *direction, *at),
        DeskOp::Close { app, person } => close(d.clone(), app, *person),
        DeskOp::Keep { app, kept } => changed(d.clone(), app, |w| w.kept = *kept),
        DeskOp::Cycle { forward, at } => cycle(d.clone(), *forward, *at),
        DeskOp::MinimiseAll => {
            let mut next = Desk { front: None, ..d.clone() };
            next.windows.iter_mut().for_each(|w| w.minimised = true);
            next
        }
        DeskOp::PutAway => d.windows.iter().filter(|w| !w.kept).fold(d.clone(), |acc, w| close(acc, &w.app, true)),
        DeskOp::MoveIcon { app, col, row } => move_icon(d, app, *col, *row),
        DeskOp::TidyIcons => Desk { icons: Vec::new(), ..d.clone() },
        DeskOp::TurnStart => Desk {
            turn: d.turn.wrapping_add(1),
            working: true,
            ai: None,
            closed_this_turn: Vec::new(),
            facts: TurnFacts::default(),
            ..d.clone()
        },
        DeskOp::AiShowed => {
            let mut next = d.clone();
            next.facts.pages = true;
            next
        }
        DeskOp::AiMadeApp(slug) => {
            let mut next = d.clone();
            add(&mut next.facts.apps, slug);
            next
        }
        DeskOp::TurnEnd => desk_tidy::end_turn(d),
        DeskOp::Tabs(tabs) => Desk { tabs: tabs.clone(), ..d.clone() },
    };
    Ok(DeskStep { desk, evicted: Vec::new() })
}

/// A set's `+`.
fn add(set: &mut Vec<String>, item: &str) {
    if !set.iter().any(|x| x == item) {
        set.push(item.to_string());
    }
}

/// `app`'s window changed in its place.
fn edit(mut d: Desk, app: &str, f: impl FnOnce(&mut DeskWindow) -> Result<(), Thrown>) -> Result<Desk, Thrown> {
    if let Some(w) = d.windows.iter_mut().find(|w| w.app == app) {
        f(w)?;
    }
    Ok(d)
}

fn changed(mut d: Desk, app: &str, f: impl FnOnce(&mut DeskWindow)) -> Desk {
    if let Some(w) = d.windows.iter_mut().find(|w| w.app == app) {
        f(w);
    }
    d
}

/// `lift(app)`: to the top of the stack.
fn lift(mut d: Desk, app: &str) -> Desk {
    if let Some(i) = d.windows.iter().position(|w| w.app == app) {
        let w = d.windows.remove(i);
        d.windows.push(w);
    }
    d
}

/// `tuck(app)`: just under the window in front, or on top when nothing is in front.
fn tuck(mut d: Desk, app: &str) -> Desk {
    let Some(i) = d.windows.iter().position(|w| w.app == app) else { return d };
    let w = d.windows.remove(i);
    let front = d.front.as_deref().filter(|f| *f != app);
    let at = front.and_then(|f| d.windows.iter().position(|w| w.app == f)).unwrap_or(d.windows.len());
    d.windows.insert(at, w);
    d
}

/// `nextFront(except)`: the topmost window that is drawn, other than `except`.
fn next_front(d: &Desk, except: &str) -> Option<String> {
    d.windows.iter().rev().find(|w| !w.minimised && w.app != except).map(|w| w.app.clone())
}

fn is_made(w: &DeskWindow) -> bool {
    matches!(w.app_ref(), Some(AppRef::Made(_)))
}

fn open(
    d: Desk,
    app: &AppRef,
    at: i64,
    by: &str,
    behind: bool,
    size: Option<DeskSize>,
    area: &DeskArea,
) -> Result<DeskStep, Thrown> {
    let key = app.key();
    let person = by == YOU;
    if d.is_open(&key) {
        let next = changed(d, &key, |w| {
            w.minimised = false;
            w.touched = w.touched || person;
            if !behind {
                w.used = at;
            }
        });
        let under = behind && next.front.as_deref().is_some_and(|f| f != key);
        let desk = if under { tuck(next, &key) } else { Desk { front: Some(key.clone()), ..lift(next, &key) } };
        return Ok(DeskStep { desk, evicted: Vec::new() });
    }
    let mut desk = d;
    let mut evicted = Vec::new();
    let made = matches!(app, AppRef::Made(_));
    if made && desk.windows.iter().filter(|w| is_made(w)).count() >= MAX_APP_WINDOWS {
        desk = evict(desk, &mut evicted, is_made);
    }
    if desk.windows.len() >= MAX_WINDOWS {
        desk = evict(desk, &mut evicted, |_| true);
    }
    let rect = desk_placer::place(app, area, desk.cascade, size)?;
    desk.windows.push(DeskWindow {
        app: key.clone(),
        mode: WindowMode::Normal,
        snap: None,
        minimised: false,
        frame: area.frame(&rect),
        by: by.to_string(),
        turn: if by == AI { desk.turn } else { 0 },
        touched: person,
        kept: false,
        used: at,
    });
    desk.cascade = desk.cascade.wrapping_add(1);
    let desk = if behind && desk.front.is_some() { tuck(desk, &key) } else { Desk { front: Some(key), ..desk } };
    Ok(DeskStep { desk, evicted })
}

/// The least recently used window of `pool` that may go: not kept, not in front, not Ai's own of this turn.
fn evict(d: Desk, evicted: &mut Vec<String>, pool: impl Fn(&DeskWindow) -> bool) -> Desk {
    let may_go = |w: &&DeskWindow| {
        let app = Some(w.app.as_str());
        pool(w)
            && !w.kept
            && app != d.front.as_deref()
            && app != d.ai.as_deref()
            && !(w.by == AI && d.working && w.turn == d.turn)
    };
    let Some(victim) = first_min(d.windows.iter().filter(may_go), |w| w.used).map(|w| w.app.clone()) else { return d };
    let next = close(d, &victim, false);
    evicted.push(victim);
    next
}

fn focus(d: Desk, app: &str, at: i64, person: bool) -> Desk {
    if d.window(app).is_none_or(|w| w.minimised) {
        return d;
    }
    let next = changed(d, app, |w| {
        w.used = at;
        w.touched = w.touched || person;
    });
    Desk { front: Some(app.to_string()), ..lift(next, app) }
}

fn drag_start(d: &Desk, app: &str, pointer: DeskPoint, at: i64, area: &DeskArea) -> Result<Desk, Thrown> {
    let Some(w) = d.window(app) else { return Ok(d.clone()) };
    let focused = focus(d.clone(), app, at, true);
    if w.mode == WindowMode::Normal {
        return Ok(focused);
    }
    // Off a snap or maximise: back to its normal size, the pointer keeping its place along the title bar.
    let now = w.rect(area)?;
    let normal = w.normal(area)?;
    let along = if now.w > 0.0 { coerce_in((pointer.x - now.x) / now.w, 0.0, 1.0)? } else { 0.5 };
    let r = DeskRect::new(pointer.x - along * normal.w, pointer.y - TITLE_GRIP, normal.w, normal.h)
        .inside(&area.full, MIN)?;
    Ok(changed(focused, app, |w| {
        w.mode = WindowMode::Normal;
        w.snap = None;
        w.frame = area.frame(&r);
    }))
}

fn drag(w: &mut DeskWindow, dx: f64, dy: f64, area: &DeskArea) -> Result<(), Thrown> {
    if w.mode != WindowMode::Normal {
        return Ok(());
    }
    // Free under the hand, but a grip of the title bar always stays on the desktop.
    let full = &area.full;
    let r = area.rect(&w.frame).moved(dx, dy);
    let x = coerce_in(r.x, full.x - r.w + GRIP, full.right() - GRIP)?;
    let y = coerce_in(r.y, full.y, full.bottom() - TITLE_GRIP * 2.0)?;
    w.frame = area.frame(&DeskRect { x, y, ..r });
    Ok(())
}

fn resize(w: &mut DeskWindow, e: Edge, dx: f64, dy: f64, area: &DeskArea) -> Result<(), Thrown> {
    let full = &area.full;
    let r0 = w.rect(area)?;
    let (mut x, mut y, mut right, mut bottom) = (r0.x, r0.y, r0.right(), r0.bottom());
    if e.left {
        x = coerce_in(x + dx, full.x, right - MIN.w)?;
    }
    if e.right {
        right = coerce_in(right + dx, x + MIN.w, full.right())?;
    }
    if e.top {
        y = coerce_in(y + dy, full.y, bottom - MIN.h)?;
    }
    if e.bottom {
        bottom = coerce_in(bottom + dy, y + MIN.h, full.bottom())?;
    }
    w.mode = WindowMode::Normal;
    w.snap = None;
    w.frame = area.frame(&DeskRect::new(x, y, right - x, bottom - y));
    Ok(())
}

fn toggle_max(d: Desk, app: &str, at: i64) -> Desk {
    let next = changed(d, app, |w| {
        w.mode = if w.mode == WindowMode::Maximised { WindowMode::Normal } else { WindowMode::Maximised };
        w.snap = None;
        w.minimised = false;
    });
    focus(next, app, at, true)
}

fn minimise(d: Desk, app: &str) -> Desk {
    let next = changed(d, app, |w| w.minimised = true);
    if next.is_open(app) && next.front.as_deref() == Some(app) {
        Desk { front: next_front(&next, app), ..next }
    } else {
        next
    }
}

fn snap_key(d: Desk, app: &str, direction: Direction, at: i64) -> Desk {
    let Some(w) = d.window(app) else { return d };
    let snapped = |to: Snap| w.mode == WindowMode::Snapped && w.snap == Some(to);
    let (mode, snap) = match direction {
        Direction::Up => return toggle_max(d, app, at),
        Direction::Left if snapped(Snap::Right) => (WindowMode::Normal, None),
        Direction::Left => (WindowMode::Snapped, Some(Snap::Left)),
        Direction::Right if snapped(Snap::Left) => (WindowMode::Normal, None),
        Direction::Right => (WindowMode::Snapped, Some(Snap::Right)),
        Direction::Down if w.mode == WindowMode::Normal => return minimise(d, app),
        Direction::Down => (WindowMode::Normal, None),
    };
    focus(changed(d, app, |w| (w.mode, w.snap) = (mode, snap)), app, at, true)
}

/// `DeskReducer.close(d, app, person)`: a window the person closes during Ai's turn is remembered.
pub(super) fn close(mut d: Desk, app: &str, person: bool) -> Desk {
    if !d.is_open(app) {
        return d;
    }
    d.windows.retain(|w| w.app != app);
    if d.front.as_deref() == Some(app) {
        d.front = next_front(&d, app);
    }
    if person && d.working {
        add(&mut d.closed_this_turn, app);
    }
    if d.ai.as_deref() == Some(app) {
        d.ai = None;
    }
    d
}

fn cycle(d: Desk, forward: bool, at: i64) -> Desk {
    let order = d.recent();
    let size = order.len();
    if size == 0 || (size < 2 && d.front.is_some()) {
        return d;
    }
    let target = match order.iter().position(|w| Some(&w.app) == d.front.as_ref()) {
        None => order[0],
        Some(i) if forward => order[(i + 1) % size],
        Some(i) => order[(i + size - 1) % size],
    };
    let app = target.app.clone();
    focus(changed(d, &app, |w| w.minimised = false), &app, at, true)
}

fn move_icon(d: &Desk, app: &str, col: i32, row: i32) -> Desk {
    let (col, row) = (col.max(0), row.max(0));
    let mine = d.icons.iter().find(|i| i.app == app);
    let there = d.icons.iter().find(|i| i.col == col && i.row == row && i.app != app);
    let mut icons: Vec<IconCell> = d.icons.iter().filter(|i| i.app != app && Some(*i) != there).cloned().collect();
    if let Some(there) = there {
        let (col, row) = mine.map_or((there.col, there.row.wrapping_add(1)), |m| (m.col, m.row));
        icons.push(IconCell { app: there.app.clone(), col, row });
    }
    icons.push(IconCell { app: app.to_string(), col, row });
    Desk { icons, ..d.clone() }
}
