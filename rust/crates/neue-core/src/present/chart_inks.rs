//! `core/present/ChartInks.kt`: a chart's own colours, chosen so that no two series look the same: a flat theme's ramp
//! from its text toward its background, any other's four accents, each kept only where it can be told from those before
//! it and seen on the background; then the same again, hatched.
//!
//! Parity lane: `present-themes`.

use crate::present::themes::Theme;
use crate::present::themes::slide_color::{self, channel};
use crate::present::{Thrown, round, size};

/// `ChartInk`: a colour, and whether it is hatched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartInk {
    /// The colour.
    pub argb: i64,
    /// Drawn in lines.
    pub hatched: bool,
}

/// `MIN_CONTRAST`: how far apart in contrast two solid inks stand.
pub const MIN_CONTRAST: f64 = 1.5;
/// `MIN_DISTANCE`: or in colour.
pub const MIN_DISTANCE: f64 = 90.0;
/// `MIN_ON_BACKGROUND`: how far an ink stands out from the background.
pub const MIN_ON_BACKGROUND: f64 = 1.4;

const OPAQUE: i64 = 0xff00_0000;
const RAMP: [f32; 3] = [0.0, 0.42, 0.66];

fn solid(argb: i64) -> ChartInk {
    ChartInk { argb, hatched: false }
}

/// `of(theme)`: its inks in the order series take them, solid and then hatched.
#[must_use]
pub fn of(theme: &Theme) -> Vec<ChartInk> {
    let bg = slide_color::argb(Some("@bg"), theme).unwrap_or(OPAQUE);
    let text = slide_color::argb(Some("@text"), theme).unwrap_or(0xffff_ffff);
    let mut candidates: Vec<i64> = if theme.flat {
        Vec::new()
    } else {
        ["@accent", "@accent2", "@accent3", "@accent4"]
            .iter()
            .filter_map(|t| slide_color::argb(Some(t), theme))
            .collect()
    };
    candidates.extend(RAMP.iter().map(|t| mix(text, bg, *t)));
    let most = if theme.flat { 3 } else { 4 };
    let mut inks: Vec<i64> = Vec::new();
    for c in candidates {
        let opaque = c | OPAQUE;
        if !visible(opaque, bg) || inks.iter().any(|it| !apart_solid(*it, opaque)) {
            continue;
        }
        inks.push(opaque);
        if inks.len() == most {
            break;
        }
    }
    if inks.is_empty() {
        inks.push(text | OPAQUE);
    }
    let hatched = inks.iter().map(|argb| ChartInk { argb: *argb, hatched: true });
    inks.iter().map(|argb| solid(*argb)).chain(hatched).collect()
}

/// `at(inks, i)`: series `i`'s, round again once every ink is taken.
///
/// # Errors
///
/// There are no inks, where Kotlin divides by zero.
pub fn at(inks: &[ChartInk], i: i32) -> Result<ChartInk, Thrown> {
    let n = size(inks.len());
    if n == 0 {
        return Err(Thrown::Arithmetic);
    }
    Ok(inks[usize::try_from(i.rem_euclid(n)).unwrap_or(0)])
}

/// `apart(a, b)`: whether they can be told apart on a chart.
#[must_use]
pub fn apart(a: ChartInk, b: ChartInk) -> bool {
    a.hatched != b.hatched || apart_solid(a.argb, b.argb)
}

/// `visible(ink, bg)`.
#[must_use]
pub fn visible(ink: i64, bg: i64) -> bool {
    slide_color::contrast(ink, bg) >= MIN_ON_BACKGROUND || distance(ink, bg) >= MIN_DISTANCE
}

fn apart_solid(a: i64, b: i64) -> bool {
    slide_color::contrast(a, b) >= MIN_CONTRAST || distance(a, b) >= MIN_DISTANCE
}

/// `distance(a, b)`: how far apart two colours are, 0 to 441.
#[must_use]
pub fn distance(a: i64, b: i64) -> f64 {
    let d = |shift: u32| f64::from(channel(a, shift)) - f64::from(channel(b, shift));
    let (dr, dg, db) = (d(16), d(8), d(0));
    (dr * dr + dg * dg + db * db).sqrt()
}

/// `mix(a, b, t)`: `a` moved `t` of the way to `b`, opaque.
#[must_use]
pub fn mix(a: i64, b: i64, t: f32) -> i64 {
    let m = |shift: u32| {
        let (from, to) = (f32::from(channel(a, shift)), f32::from(channel(b, shift)));
        i64::from(round(from + (to - from) * t).clamp(0, 255)) << shift
    };
    OPAQUE | m(16) | m(8) | m(0)
}

/// `forGroups(labels, groups, groupColor, inks, bg)`: each slice about a deck's group in the group's own colour, unless
/// that cannot be told from one already used or seen on the background; then the chart's own next ink.
///
/// # Errors
///
/// An ink of the chart's own is needed and there are none.
pub fn for_groups(
    labels: i32,
    groups: Option<&[i32]>,
    group_color: impl Fn(i32) -> i64,
    inks: &[ChartInk],
    bg: i64,
) -> Result<Vec<ChartInk>, Thrown> {
    let mut out: Vec<ChartInk> = Vec::new();
    let mut next = 0;
    for i in 0..usize::try_from(labels).unwrap_or(0) {
        let group = groups.and_then(|g| g.get(i)).map(|g| solid(group_color(*g) | OPAQUE));
        if let Some(g) = group.filter(|g| visible(g.argb, bg) && out.iter().all(|it| apart(*it, *g))) {
            out.push(g);
            continue;
        }
        // The first of its inks not yet used and apart from every one used.
        let mut pick = at(inks, next)?;
        for k in 0..size(inks.len()) {
            let candidate = at(inks, next + k)?;
            if out.iter().all(|it| apart(*it, candidate)) {
                pick = candidate;
                next += k;
                break;
            }
        }
        next += 1;
        out.push(pick);
    }
    Ok(out)
}
