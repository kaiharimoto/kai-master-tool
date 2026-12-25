//! `core/present/record/TakeLog.kt`: a take's events, written as the show goes: only what changed since the last look, so
//! that replaying them ([`super::take::state_at`]) shows the same picture.
//!
//! Parity lane: `take-log`.

use crate::layout::compare;
use crate::present::play::present_show::Cursor;
use crate::present::record::take::{Point, TakeEvent};

/// `PresenterView`: what the presenter shows at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct PresenterView {
    /// The slide and build.
    pub cursor: Cursor,
    /// The whole deck.
    pub overview: bool,
    /// A blank screen.
    pub blank: Option<String>,
    /// The laser's place.
    pub laser: Option<Point>,
    /// The pen's strokes.
    pub ink: Vec<Vec<Point>>,
}

/// `LASER_MS`: the laser's points at most this often.
pub const LASER_MS: i64 = 33;

/// `TakeLog`.
#[derive(Debug, Clone, Default)]
pub struct TakeLog {
    out: Vec<TakeEvent>,
    last: Option<PresenterView>,
    laser_at: i64,
    silenced: bool,
}

/// Two places as Kotlin's `Pair` compares them: a float by `Float.compare`.
fn same(a: Point, b: Point) -> bool {
    compare(a.0, b.0).is_eq() && compare(a.1, b.1).is_eq()
}

fn same_stroke(a: &[Point], b: &[Point]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(*a, *b))
}

fn moved(a: Point, b: Point) -> bool {
    (a.0 - b.0).abs() >= 1.0 || (a.1 - b.1).abs() >= 1.0
}

impl TakeLog {
    /// `events`.
    #[must_use]
    pub fn events(&self) -> &[TakeEvent] {
        &self.out
    }

    fn say(&mut self, at: i64, kind: &str) {
        self.out.push(TakeEvent::new(at, kind));
    }

    fn point(&mut self, at: i64, kind: &str, (x, y): Point) {
        self.out.push(TakeEvent { x, y, ..TakeEvent::new(at, kind) });
    }

    fn words(&mut self, at: i64, kind: &str, text: &str) {
        self.out.push(TakeEvent { text: text.to_string(), ..TakeEvent::new(at, kind) });
    }

    fn go(&mut self, at: i64, to: Cursor) {
        self.out.push(TakeEvent { slide: to.slide, step: to.step, ..TakeEvent::new(at, TakeEvent::GO) });
    }

    fn laser(&mut self, at: i64, to: Point) {
        self.point(at, TakeEvent::LASER, to);
        self.laser_at = at;
    }

    fn stroke(&mut self, at: i64, stroke: &[Point]) {
        for (i, p) in stroke.iter().enumerate() {
            self.point(at, if i == 0 { TakeEvent::INK_START } else { TakeEvent::INK }, *p);
        }
    }

    /// `observe(at, view)`: what the presenter shows, at a moment of the take. The first look sets where it begins.
    pub fn observe(&mut self, at: i64, mut view: PresenterView) {
        let Some(before) = self.last.take() else {
            self.go(at, view.cursor);
            if view.overview {
                self.say(at, TakeEvent::OVERVIEW);
            }
            if let Some(blank) = &view.blank {
                self.words(at, TakeEvent::BLANK, blank);
            }
            if let Some(laser) = view.laser {
                self.laser(at, laser);
            }
            for stroke in &view.ink {
                self.stroke(at, stroke);
            }
            self.last = Some(view);
            return;
        };
        if view.cursor != before.cursor {
            self.go(at, view.cursor);
        }
        if view.overview != before.overview {
            self.say(at, if view.overview { TakeEvent::OVERVIEW } else { TakeEvent::OVERVIEW_OFF });
        }
        if view.blank != before.blank {
            self.words(at, TakeEvent::BLANK, view.blank.as_deref().unwrap_or_default());
        }
        match (view.laser, before.laser) {
            (None, Some(_)) => self.say(at, TakeEvent::LASER_OFF),
            (Some(to), None) => self.laser(at, to),
            (Some(to), Some(was)) => {
                let soon = at.wrapping_sub(self.laser_at) < LASER_MS;
                if soon {
                    // A point kept back by the limit is still the laser's place: the next look writes it.
                    view.laser = before.laser;
                } else if moved(to, was) {
                    self.laser(at, to);
                }
            }
            (None, None) => {}
        }
        self.ink(at, &before.ink, &view.ink, view.cursor.slide != before.cursor.slide);
        self.last = Some(view);
    }

    /// `mark(at, text)`: a moment the creator marked.
    pub fn mark(&mut self, at: i64, text: &str) {
        self.words(at, TakeEvent::MARK, text);
    }

    /// `silenced(at, now)`: whether another app has the microphone, written down only as it changes.
    pub fn silenced(&mut self, at: i64, now: bool) {
        if std::mem::replace(&mut self.silenced, now) != now {
            self.say(at, if now { TakeEvent::MIC_OFF } else { TakeEvent::MIC_ON });
        }
    }

    /// `left(at)`: the app went out of sight, which ended the take.
    pub fn left(&mut self, at: i64) {
        self.say(at, TakeEvent::LEFT);
    }

    fn ink(&mut self, at: i64, was: &[Vec<Point>], now: &[Vec<Point>], slide_changed: bool) {
        let unchanged = was.len() == now.len() && was.iter().zip(now).all(|(a, b)| same_stroke(a, b));
        if unchanged && !slide_changed {
            return;
        }
        // A move to another slide takes the pen's lines with it on replay too: any still shown are written again (B35).
        let from = if slide_changed { &[] } else { was };
        let Some((last, whole)) = from.split_last() else {
            for stroke in now {
                self.stroke(at, stroke);
            }
            return;
        };
        let grows = now.len() >= from.len()
            && whole.iter().zip(now).all(|(a, b)| same_stroke(a, b))
            && now[whole.len()].len() >= last.len()
            && same_stroke(&now[whole.len()][..last.len()], last);
        if !grows {
            // Cleared, or anything else: begin again from nothing.
            self.say(at, TakeEvent::INK_CLEAR);
            for stroke in now {
                self.stroke(at, stroke);
            }
            return;
        }
        for p in &now[whole.len()][last.len()..] {
            self.point(at, TakeEvent::INK, *p);
        }
        for stroke in &now[from.len()..] {
            self.stroke(at, stroke);
        }
    }
}
