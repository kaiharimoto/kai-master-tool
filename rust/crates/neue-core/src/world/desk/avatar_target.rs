//! `core/world/desk/AvatarTarget.kt`: the places Ai's avatar goes, and where each is on screen now.
//!
//! Parity lane: `world-avatar`.

use crate::ai::first_min;

use super::avatar_status::AvatarStatus;
use super::geometry::{DeskPoint, DeskRect};

/// `Anchor`: the part of the desktop a target is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Anchor {
    /// The taskbar's Ai cell: where it sleeps.
    Home,
    /// An app's icon or its taskbar cell, whichever is in view and nearer.
    Launch,
    /// An app's desktop icon.
    Icon,
    /// An app's taskbar cell.
    Cell,
    /// A window's title bar.
    Title,
    /// The Editor's caret.
    Caret,
    /// The Terminal's line printing now.
    Line,
    /// The Browser's tab strip.
    Tabs,
    /// One tab.
    Tab,
    /// A page's head.
    Head,
    /// A widget in an app's window.
    Widget,
    /// Thoughts' composer.
    Composer,
    /// A window's body.
    Body,
    /// Wherever the avatar is now.
    Here,
}

/// `AvatarTarget`: one place the avatar goes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_field_names)]
pub struct AvatarTarget {
    /// Which part.
    pub anchor: Anchor,
    /// In which app's window.
    pub app: Option<String>,
    /// Which tab or widget.
    pub key: Option<String>,
    /// It squashes once on arrival.
    pub press: bool,
    /// It rides a moving point until the next target is due.
    pub follow: bool,
    /// The taskbar's line meanwhile.
    pub status: String,
    /// How long it stays at the least, ms.
    pub dwell: Option<i64>,
    /// What it goes there to do.
    pub doing: Option<AvatarStatus>,
}

impl AvatarTarget {
    /// `AvatarTarget(anchor, app, status = status)`.
    #[must_use]
    pub fn new(anchor: Anchor, app: Option<&str>, status: &str) -> Self {
        Self {
            anchor,
            app: app.map(str::to_string),
            key: None,
            press: false,
            follow: false,
            status: status.to_string(),
            dwell: None,
            doing: None,
        }
    }
}

/// `AvatarTargets.CARET_GAP`.
pub const CARET_GAP: f64 = 8.0;

/// `AvatarTargets`: where each target is, reported by the desktop as it lays out.
#[derive(Debug, Clone, Default)]
pub struct AvatarTargets {
    rects: Vec<(Place, DeskRect)>,
}

/// An app's key (empty for none), a part and a tab or widget (empty for none).
type Place = (String, Anchor, String);

fn place(app: Option<&str>, anchor: Anchor, key: Option<&str>) -> Place {
    (app.unwrap_or_default().to_string(), anchor, key.unwrap_or_default().to_string())
}

impl AvatarTargets {
    /// `report(app, anchor, rect, key)`.
    pub fn report(&mut self, app: Option<&str>, anchor: Anchor, rect: DeskRect, key: Option<&str>) {
        let at = place(app, anchor, key);
        match self.rects.iter_mut().find(|(p, _)| *p == at) {
            Some((_, r)) => *r = rect,
            None => self.rects.push((at, rect)),
        }
    }

    /// `forget(app)`: its window and everything in it is gone; its icon and cell stay.
    pub fn forget(&mut self, app: &str) {
        self.rects.retain(|((a, anchor, _), _)| a != app || matches!(anchor, Anchor::Icon | Anchor::Cell));
    }

    /// `drop(app, anchor, key)`.
    pub fn unreport(&mut self, app: Option<&str>, anchor: Anchor, key: Option<&str>) {
        let at = place(app, anchor, key);
        self.rects.retain(|(p, _)| *p != at);
    }

    /// `rect(app, anchor, key)`.
    #[must_use]
    pub fn rect(&self, app: Option<&str>, anchor: Anchor, key: Option<&str>) -> Option<DeskRect> {
        let at = place(app, anchor, key);
        self.rects.iter().find(|(p, _)| *p == at).map(|(_, r)| *r)
    }

    /// `point(t, from, size)`: where the avatar's centre goes for `t`; none when it is not on screen.
    #[must_use]
    pub fn point(&self, t: &AvatarTarget, from: DeskPoint, size: f64) -> Option<DeskPoint> {
        let app = t.app.as_deref();
        match t.anchor {
            Anchor::Here => Some(from),
            Anchor::Launch => {
                let there = [Anchor::Icon, Anchor::Cell]
                    .into_iter()
                    .filter_map(|a| self.rect(app, a, None).map(|r| stand(&r, a, size)));
                first_min(there, |p| p.distance_to(from))
            }
            anchor => self.rect(app, anchor, t.key.as_deref()).map(|r| stand(&r, anchor, size)),
        }
    }
}

/// `stand(r, anchor, size)`: where an avatar of `size` stands on a rectangle of the anchor's kind.
#[must_use]
pub fn stand(r: &DeskRect, anchor: Anchor, size: f64) -> DeskPoint {
    let half = size / 2.0;
    let middle = r.center();
    match anchor {
        Anchor::Caret | Anchor::Line => DeskPoint::new(r.right() + CARET_GAP + half, middle.y),
        Anchor::Cell | Anchor::Tab => DeskPoint::new(middle.x, r.y - half + 4.0),
        Anchor::Title | Anchor::Tabs => DeskPoint::new(r.x + (r.w * 0.3).min(120.0), r.y - half + 6.0),
        Anchor::Widget => DeskPoint::new(r.right() + 4.0 + half, middle.y),
        Anchor::Head | Anchor::Composer => DeskPoint::new(r.x + half, r.y - half + 4.0),
        Anchor::Body => DeskPoint::new(r.right() - size, r.y + size),
        Anchor::Home | Anchor::Icon | Anchor::Launch | Anchor::Here => middle,
    }
}
