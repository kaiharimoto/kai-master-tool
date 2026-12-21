//! `core/ai/text/TableFit.kt`: how a table Ai drew fits the chat, as it is when it fits, its wide columns wrapped when
//! that is enough, and stacked a row at a time when even its longest words will not sit side by side. Never scrolled.
//!
//! Parity lane: `ai-text`.

/// `TableLayout`.
#[derive(Debug, Clone, PartialEq)]
pub enum TableLayout {
    /// `Widths`: the columns side by side, each this wide.
    Widths(Vec<f32>),
    /// `Stacked`: one row at a time.
    Stacked,
}

/// `List<Float>.sum()`: in order, in floats.
fn sum(xs: &[f32]) -> f32 {
    xs.iter().fold(0.0f32, |a, b| a + b)
}

/// `TableFit.fit(natural, minimum, available, gap)`.
#[must_use]
pub fn fit(natural: &[f32], minimum: &[f32], available: f32, gap: f32) -> TableLayout {
    if natural.is_empty() {
        return TableLayout::Widths(Vec::new());
    }
    let mins: Vec<f32> =
        natural.iter().enumerate().map(|(i, n)| minimum.get(i).copied().unwrap_or(*n).min(*n)).collect();
    let columns = i16::try_from(natural.len() - 1).map_or(f32::MAX, f32::from);
    let room = available - gap * columns;
    if sum(natural) <= room {
        return TableLayout::Widths(natural.to_vec());
    }
    if sum(&mins) > room {
        return TableLayout::Stacked;
    }
    let spare = room - sum(&mins);
    let over: Vec<f32> = natural.iter().zip(&mins).map(|(n, m)| n - m).collect();
    let total = sum(&over);
    TableLayout::Widths(
        mins.iter().zip(&over).map(|(m, o)| m + if total > 0.0 { o / total * spare } else { 0.0 }).collect(),
    )
}
