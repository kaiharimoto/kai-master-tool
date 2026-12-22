//! `core/present/Placeholders.kt`: what an inserted number, table or chart holds until the person fills it in, so that
//! nothing on a slide reads as a result nobody measured.
//!
//! Parity lane: `present-layouts`.

use crate::present::present_model::{Chart, ChartSeries, Element, Stat};

/// `BLANK`: where a number goes.
pub const BLANK: &str = "\u{2014}";

/// `stat`.
#[must_use]
pub fn stat() -> Stat {
    Stat::of(BLANK, "What this number counts", "Type it in the Item tab")
}

/// `table`.
#[must_use]
pub fn table() -> Vec<Vec<String>> {
    [["Matchup", "Going first", "Going second"], ["Their deck", BLANK, BLANK], ["Their deck", BLANK, BLANK]]
        .iter()
        .map(|row| row.iter().map(ToString::to_string).collect())
        .collect()
}

/// `chart`: three labelled places and no values.
#[must_use]
pub fn chart() -> Chart {
    Chart {
        labels: ["First", "Second", "Third"].map(String::from).to_vec(),
        series: vec![ChartSeries { name: "Your numbers".to_string(), values: vec![0.0; 3], color: None }],
        max: Some(100.0),
        percent: true,
        ..Chart::new()
    }
}

/// `untouched(e)`: whether it still holds a placeholder.
#[must_use]
pub fn untouched(e: &Element) -> bool {
    match e.kind.as_str() {
        Element::STAT => e.stat.as_ref().is_some_and(|s| s.value == BLANK),
        Element::TABLE => e.table == table(),
        Element::CHART => e.chart.as_ref() == Some(&chart()),
        _ => false,
    }
}
