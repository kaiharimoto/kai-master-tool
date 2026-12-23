//! `core/world/Study.kt`: one instrument's run as it is written up, the lines the terminal shows and the boards it pins.
//!
//! Parity lanes: `world-hands`, `world-decks`.

use crate::ai::take;
use crate::ai::text::chat_chart::{Chart, MAX_LABELS, MAX_SERIES, Series, Type};
use crate::json::{Element, Object};
use crate::kotlin;

use super::instruments::{Answer, DeckRead, shown};
use super::world::BoardKind;
use super::world_api::Shown;
use super::world_show::{MAX_ROWS, WorldChart, WorldStat, WorldTable, double, strings};

/// `Study`.
#[derive(Debug, Clone, Default)]
pub(crate) struct Study {
    lines: Vec<String>,
    boards: Vec<Shown>,
    warned: Vec<String>,
}

/// A chart as an instrument gives it.
pub(crate) struct Drawn<'a> {
    /// Its id.
    pub id: &'a str,
    /// Its title.
    pub title: &'a str,
    /// Its kind.
    pub kind: Type,
    /// Its unit.
    pub unit: &'a str,
    /// How it was made.
    pub note: &'a str,
}

/// A table as an instrument gives it, `cards` the columns that hold cards' names.
pub(crate) struct Tabled<'a> {
    /// Its id.
    pub id: &'a str,
    /// Its title.
    pub title: &'a str,
    /// How it was made.
    pub note: &'a str,
    /// The columns of cards.
    pub cards: &'a [i32],
}

/// Owned words.
pub(crate) fn owned(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|x| (*x).to_string()).collect()
}

impl Study {
    /// `say(text)`.
    pub(crate) fn say(&mut self, text: impl Into<String>) {
        self.lines.push(text.into());
    }

    /// `warn(read)`: what reading the deck found worth saying.
    pub(crate) fn warn_all(&mut self, read: &DeckRead) {
        for n in &read.notes {
            self.warn(n);
        }
    }

    /// `warn(text)`: once each, marked so it stands out from the findings.
    pub(crate) fn warn(&mut self, text: &str) {
        if !self.warned.iter().any(|w| w == text) {
            self.warned.push(text.to_string());
            self.lines.push(format!("  ! {text}"));
        }
    }

    /// `board(id, title, kind, payload, note)`.
    pub(crate) fn board(&mut self, id: &str, title: &str, kind: BoardKind, payload: String, note: &str) {
        self.boards.push(shown(id, title, kind, payload, note));
    }

    /// `stat(id, title, value, label, detail, note)`.
    pub(crate) fn stat(&mut self, id: &str, title: &str, [value, label, detail]: [&str; 3], note: &str) {
        let stat = WorldStat { value: take(value, 24), label: take(label, 120), detail: take(detail, 400) };
        self.board(id, title, BoardKind::Stat, stat.encode(), note);
    }

    /// `table(…)`.
    pub(crate) fn table(&mut self, t: &Tabled, columns: Vec<String>, mut rows: Vec<Vec<String>>) {
        rows.truncate(MAX_ROWS);
        let table = WorldTable { title: String::new(), columns, rows, cards: t.cards.to_vec() };
        self.board(t.id, t.title, BoardKind::Table, table.encode(), t.note);
    }

    /// `chart(…)`.
    pub(crate) fn chart(&mut self, d: &Drawn, labels: &[String], series: Vec<(&str, Vec<f64>)>) {
        let cut = |(name, mut values): (&str, Vec<f64>)| {
            values.truncate(MAX_LABELS);
            Series { name: name.to_string(), values }
        };
        let chart = Chart {
            kind: d.kind,
            title: String::new(),
            labels: labels.iter().take(MAX_LABELS).map(|l| take(l, 40)).collect(),
            series: series.into_iter().take(MAX_SERIES).map(cut).collect(),
            unit: d.unit.to_string(),
            cards: false,
        };
        self.board(d.id, d.title, BoardKind::Chart, WorldChart::Bars(chart).encode(), d.note);
    }

    /// `done(answer)`.
    pub(crate) fn done(self, answer: Element) -> Answer {
        Answer { lines: self.lines, boards: self.boards, answer }
    }
}

/// `Study.pc(p)`: a chance as a chart's percentage, to a tenth.
pub(crate) fn pc(p: f64) -> f64 {
    (p * 1000.0).round_ties_even() / 10.0
}

/// `Study.nums(xs)`.
pub(crate) fn nums(xs: &[f64]) -> Element {
    Element::Array(xs.iter().map(|x| if x.is_finite() { double(*x) } else { Element::Null }).collect())
}

/// `Study.strs(xs)`.
pub(crate) fn strs(xs: &[String]) -> Element {
    strings(xs)
}

/// `Study.slug(text)`: an id from words.
pub(crate) fn slug(text: &str) -> String {
    let mut out = String::new();
    for u in kotlin::lowercase(text).encode_utf16() {
        let c = char::from_u32(u32::from(u)).filter(|_| kotlin::is_letter_or_digit(u)).unwrap_or('-');
        if c != '-' || !out.ends_with('-') {
            out.push(c);
        }
    }
    let cut = take(out.trim_matches('-'), 32);
    if cut.is_empty() { "x".to_string() } else { cut }
}

/// `Study.obj(pairs)`: those with a value.
pub(crate) fn obj<const N: usize>(pairs: [(&str, Option<Element>); N]) -> Element {
    let mut out = Object::default();
    for (k, v) in pairs {
        if let Some(v) = v {
            out.put(k, v);
        }
    }
    Element::Object(out)
}

/// `JsonPrimitive(n)`, given.
#[allow(clippy::unnecessary_wraps)] // A value of `obj`, which may be none.
pub(crate) fn whole(n: impl ToString + Copy) -> Option<Element> {
    Some(Element::literal(n.to_string()))
}

/// `JsonPrimitive(x)`, given.
#[allow(clippy::unnecessary_wraps)] // A value of `obj`, which may be none.
pub(crate) fn real(x: f64) -> Option<Element> {
    Some(double(x))
}

/// `JsonPrimitive(text)`, given.
#[allow(clippy::unnecessary_wraps)] // A value of `obj`, which may be none.
pub(crate) fn said(text: &str) -> Option<Element> {
    Some(Element::string(text))
}
