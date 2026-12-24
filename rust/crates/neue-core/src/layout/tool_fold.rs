//! A bar of tools that folds into More as its width runs out (`core/layout/ToolFold.kt`). A tool of rank 0 always stands;
//! of the rest the highest rank goes first, and among equals the rightmost. The bar keeps its order, and so does More.
//!
//! Parity lane: `panes`.

/// `ToolFold.Tool`: how wide it is, and how soon it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tool {
    /// Its width.
    pub width: f32,
    /// 0 never folds; the higher, the sooner.
    pub rank: i32,
}

/// `ToolFold.Fit`: which stand in the bar and which are in More, each in the bar's order, by place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fit {
    /// Those that stand.
    pub shown: Vec<usize>,
    /// Those that do not.
    pub folded: Vec<usize>,
}

impl Fit {
    /// Whether More is there.
    #[must_use]
    pub fn overflows(&self) -> bool {
        !self.folded.is_empty()
    }
}

/// How wide the tools that stand are, `gap` between neighbours, with More `more` wide after them where it is given.
fn width(tools: &[Tool], shown: &[bool], gap: f32, more: Option<f32>) -> f32 {
    let standing = tools.iter().zip(shown).filter(|(_, stands)| **stands);
    let sum: f64 = standing.clone().map(|(tool, _)| f64::from(tool.width)).fold(0.0, |sum, width| sum + width);
    let n = i32::try_from(standing.count()).unwrap_or(i32::MAX) + i32::from(more.is_some());
    crate::input::double_to_float(sum) + more.unwrap_or(0.0) + gap * crate::input::int_to_float((n - 1).max(0))
}

/// `ToolFold.fit(…)`: the tools that fit `available`. Those that never fold stand even past it.
#[must_use]
pub fn fit(tools: &[Tool], available: f32, gap: f32, more: f32) -> Fit {
    let mut shown = vec![true; tools.len()];
    if width(tools, &shown, gap, None) > available || available.is_nan() {
        let mut order: Vec<usize> = (0..tools.len()).filter(|i| tools[*i].rank > 0).collect();
        order.sort_by_key(|i| std::cmp::Reverse((tools[*i].rank, *i)));
        for i in order {
            if width(tools, &shown, gap, Some(more)) <= available {
                break;
            }
            shown[i] = false;
        }
    }
    let of = |stands: bool| (0..tools.len()).filter(|i| shown[*i] == stands).collect();
    Fit { shown: of(true), folded: of(false) }
}
