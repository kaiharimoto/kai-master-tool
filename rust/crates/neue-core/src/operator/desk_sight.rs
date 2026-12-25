//! `core/operator/DeskSight.kt`: what Claude sees of the window beyond a picture: a part of it, what moved since an earlier
//! picture, and the window's own tree of what it shows. The desk hands in pixels and nodes.
//!
//! Parity lane: `operator-sight`.

use std::fmt;

use crate::ai::{double_to_int, double_to_long, long_to_double, take};
use crate::kotlin::{self, double_to_string};

/// `ShotBox`: a rectangle in the window's own pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShotBox {
    /// Its left edge.
    pub x: i32,
    /// Its top.
    pub y: i32,
    /// Its width.
    pub w: i32,
    /// Its height.
    pub h: i32,
}

impl fmt::Display for ShotBox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({},{} {}\u{d7}{})", self.x, self.y, self.w, self.h)
    }
}

impl ShotBox {
    /// `right`.
    #[must_use]
    pub fn right(&self) -> i32 {
        self.x.wrapping_add(self.w)
    }

    /// `bottom`.
    #[must_use]
    pub fn bottom(&self) -> i32 {
        self.y.wrapping_add(self.h)
    }

    /// `inside(x, y, w, h, width, height)`: a box held inside a window of `size`; none when nothing of it is.
    #[must_use]
    pub fn inside(asked: Self, size: (u32, u32)) -> Option<Self> {
        let held = |v: i32, most: u32| v.clamp(0, i32::try_from(most).unwrap_or(i32::MAX));
        let (left, top) = (held(asked.x, size.0), held(asked.y, size.1));
        let (right, bottom) = (held(asked.right(), size.0), held(asked.bottom(), size.1));
        (right > left && bottom > top).then_some(Self { x: left, y: top, w: right - left, h: bottom - top })
    }
}

/// `ShotDiff`: what changed between two pictures of one size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShotDiff {
    /// The pixels that moved.
    pub changed: i32,
    /// All of them.
    pub total: i32,
    /// Where, the largest first.
    pub regions: Vec<ShotBox>,
}

impl ShotDiff {
    /// `fraction`.
    #[must_use]
    pub fn fraction(&self) -> f64 {
        if self.total == 0 { 0.0 } else { f64::from(self.changed) / f64::from(self.total) }
    }

    /// `words(scale, dx, dy)`: how much moved and where, in the window's pixels when the pictures were a part of it, scaled
    /// down, whose corner is `(dx, dy)`.
    #[must_use]
    pub fn words(&self, scale: f64, dx: i32, dy: i32) -> String {
        if self.changed == 0 {
            return "Nothing changed.".to_string();
        }
        let percent = long_to_double(double_to_long(self.fraction() * 1000.0)) / 10.0;
        let scaled = |v: i32| double_to_int(f64::from(v) * scale);
        let regions: Vec<String> = self
            .regions
            .iter()
            .map(|r| {
                let at = ShotBox {
                    x: dx.wrapping_add(scaled(r.x)),
                    y: dy.wrapping_add(scaled(r.y)),
                    w: scaled(r.w),
                    h: scaled(r.h),
                };
                at.to_string()
            })
            .collect();
        let n = regions.len();
        let s = if n == 1 { "" } else { "s" };
        format!("Changed: {}% of the pixels, in {n} region{s}: {}", double_to_string(percent), regions.join("; "))
    }
}

/// `ShotCompare.CELL`: a change is located to a cell this many pixels a side.
pub const CELL: usize = 16;
/// `ShotCompare.TOLERANCE`: a channel moved by at most this much is the same pixel.
pub const TOLERANCE: i32 = 24;
/// `ShotCompare.REGIONS`: regions said at most.
pub const REGIONS: usize = 8;

/// `ShotCompare.compare(a, b, width, height, tolerance)`: two pictures of ARGB pixels; none when they are not of that size.
#[must_use]
pub fn compare(a: &[u32], b: &[u32], width: usize, height: usize, tolerance: i32) -> Option<ShotDiff> {
    if a.len() != width * height || b.len() != a.len() {
        return None;
    }
    let (cols, rows) = (width.div_ceil(CELL), height.div_ceil(CELL));
    let mut hot = vec![false; cols * rows];
    let mut changed = 0;
    for (i, (p, q)) in a.iter().zip(b).enumerate() {
        if differs(*p, *q, tolerance) {
            changed += 1;
            hot[i / width / CELL * cols + i % width / CELL] = true;
        }
    }
    let total = i32::try_from(a.len()).unwrap_or(i32::MAX);
    Some(ShotDiff { changed, total, regions: regions(&hot, cols, (width, height)) })
}

fn differs(p: u32, q: u32, tolerance: i32) -> bool {
    if p == q {
        return false;
    }
    let (p, q) = (p.to_be_bytes(), q.to_be_bytes());
    // The colours alone: never how opaque a pixel is.
    p[1..].iter().zip(&q[1..]).any(|(a, b)| {
        let d = i32::from(*a) - i32::from(*b);
        d > tolerance || d < tolerance.wrapping_neg()
    })
}

/// The hot cells joined where they touch, corners too, each group's box, the largest first.
fn regions(hot: &[bool], cols: usize, size: (usize, usize)) -> Vec<ShotBox> {
    let mut left = hot.to_vec();
    let mut out = Vec::new();
    for start in 0..left.len() {
        if !std::mem::take(&mut left[start]) {
            continue;
        }
        let (mut from, mut to) = ((start % cols, start / cols), (start % cols, start / cols));
        let mut stack = vec![(start % cols, start / cols)];
        while let Some((c, r)) = stack.pop() {
            from = (from.0.min(c), from.1.min(r));
            to = (to.0.max(c), to.1.max(r));
            for nr in r.saturating_sub(1)..=r + 1 {
                for nc in (c.saturating_sub(1)..=c + 1).filter(|nc| *nc < cols) {
                    if left.get_mut(nr * cols + nc).is_some_and(std::mem::take) {
                        stack.push((nc, nr));
                    }
                }
            }
        }
        let px = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        let (x, y) = (from.0 * CELL, from.1 * CELL);
        let (right, bottom) = (((to.0 + 1) * CELL).min(size.0), ((to.1 + 1) * CELL).min(size.1));
        out.push(ShotBox { x: px(x), y: px(y), w: px(right - x), h: px(bottom - y) });
    }
    out.sort_by_key(|b| std::cmp::Reverse(i64::from(b.w) * i64::from(b.h)));
    out.truncate(REGIONS);
    out
}

/// `SightNode`: one node of the window's accessibility tree.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SightNode {
    /// What it is.
    pub role: String,
    /// What a screen reader calls it.
    pub name: String,
    /// What more it says.
    pub description: String,
    /// Its states.
    pub states: Vec<String>,
    /// Where it is.
    pub bounds: Option<ShotBox>,
    /// What it holds.
    pub children: Vec<SightNode>,
}

/// `SightTree.LINES`: lines at most.
pub const LINES: usize = 1_500;
/// The roles that say nothing by themselves.
const QUIET: &[&str] =
    &["panel", "filler", "layered pane", "root pane", "viewport", "scroll pane", "unknown", "group", ""];
/// The states worth saying.
const SAID: &[&str] = &["focused", "selected", "checked", "pressed", "expanded", "collapsed", "disabled", "editable"];

struct Walk<'a> {
    under: Option<&'a str>,
    out: Vec<String>,
    dropped: usize,
}

impl Walk<'_> {
    fn node(&mut self, n: &SightNode, depth: usize, inside: bool) {
        let here = inside || self.under.is_none_or(|u| kotlin::contains_ignore_case(&n.name, u));
        let blank = kotlin::is_blank(&n.name) && kotlin::is_blank(&n.description);
        let says = here && !(blank && QUIET.contains(&n.role.as_str()));
        if says {
            if self.out.len() < LINES {
                self.out.push(format!("{}{}", "  ".repeat(depth), line(n)));
            } else {
                self.dropped += 1;
            }
        }
        for child in &n.children {
            self.node(child, depth + usize::from(says), here && self.under.is_some());
        }
    }
}

/// `SightTree.lines(root, under)`: a line a node worth saying, the quiet ones folded away; with `under`, only what stands under
/// a node whose name holds it.
#[must_use]
pub fn lines(root: &SightNode, under: Option<&str>) -> Vec<String> {
    let mut walk = Walk { under: under.filter(|u| !kotlin::is_blank(u)), out: Vec::new(), dropped: 0 };
    walk.node(root, 0, false);
    if walk.dropped > 0 {
        walk.out.push(format!("… and {} more: ask for a part with under.", walk.dropped));
    }
    walk.out
}

/// `text` on the one line a node has: whatever ends a line, or is a control character, as a space.
fn flat(text: &str) -> String {
    let ends = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    text.chars().map(|c| if ends(c) { ' ' } else { c }).collect()
}

/// `SightTree.line(n)`.
#[must_use]
pub fn line(n: &SightNode) -> String {
    let short = |t: &str| take(&flat(t), 120);
    let mut out = if kotlin::is_blank(&n.role) { "node".to_string() } else { n.role.clone() };
    if !kotlin::is_blank(&n.name) {
        out += &format!(" \"{}\"", short(&n.name));
    }
    if !kotlin::is_blank(&n.description) && n.description != n.name {
        out += &format!(" — {}", short(&n.description));
    }
    let states: Vec<&str> = n.states.iter().map(String::as_str).filter(|s| SAID.contains(s)).collect();
    if !states.is_empty() {
        out += &format!(" [{}]", states.join(", "));
    }
    if let Some(bounds) = n.bounds {
        out += &format!(" {bounds}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `DeskSightTest.noNameStartsALineOfItsOwn` (B606).
    #[test]
    fn no_name_starts_a_line_of_its_own() {
        for end in ["\n", "\r", "\u{2028}", "\u{2029}", "\u{85}", "\u{b}", "\u{c}"] {
            let said = |word: &str| format!("{word}{end}push button");
            let node =
                SightNode { role: "label".into(), name: said("One"), description: said("Two"), ..SightNode::default() };
            assert_eq!(lines(&node, None), ["label \"One push button\" — Two push button"], "{end:?}");
        }
    }
}
