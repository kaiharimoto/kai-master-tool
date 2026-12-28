//! `core/ai/text/ChatChart.kt`: the charts Ai draws, a fenced block of small JSON read leniently and checked strictly
//! where a wrong chart would mislead, and how its values and axis are written.
//!
//! A chart that does not read says why in Kotlin's own words where Kotlin chose them ([`Unread::Said`]); where kotlinx
//! refused the JSON, its words are its own and not ported ([`Unread::Json`]).
//!
//! Parity lane: `ai-text`.

use crate::everywhere;
use crate::json::{self, Element};
use crate::kotlin;

/// `ChatChart.Type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    /// `BAR`.
    Bar,
    /// `HBAR`.
    Hbar,
    /// `LINE`.
    Line,
    /// `STACKED`.
    Stacked,
}

impl Type {
    /// The enum's name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Bar => "BAR",
            Self::Hbar => "HBAR",
            Self::Line => "LINE",
            Self::Stacked => "STACKED",
        }
    }
}

/// `ChatChart.Series`.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    /// Its name.
    pub name: String,
    /// One value a label.
    pub values: Vec<f64>,
}

/// `ChatChart.Chart`.
#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    /// What kind.
    pub kind: Type,
    /// Its title.
    pub title: String,
    /// Its labels.
    pub labels: Vec<String>,
    /// Its series.
    pub series: Vec<Series>,
    /// Its unit.
    pub unit: String,
    /// Whether the labels are cards' names.
    pub cards: bool,
}

/// `max` of a list of doubles as Kotlin's `maxOrNull` reads finite ones.
fn max_of(xs: impl Iterator<Item = f64>) -> Option<f64> {
    xs.reduce(f64::max)
}

impl Chart {
    /// `max`: the top of the value axis, the largest bar or the largest stack.
    #[must_use]
    pub fn max(&self) -> f64 {
        if self.kind == Type::Stacked {
            max_of((0..self.labels.len()).map(|i| self.series.iter().map(|s| s.values[i].max(0.0)).sum::<f64>()))
                .unwrap_or(0.0)
        } else {
            max_of(self.series.iter().map(|s| max_of(s.values.iter().copied()).unwrap_or(0.0))).unwrap_or(0.0)
        }
    }

    /// `min`: the bottom of the value axis, zero unless a value is below it.
    #[must_use]
    pub fn min(&self) -> f64 {
        let low = self
            .series
            .iter()
            .map(|s| s.values.iter().copied().reduce(f64::min).unwrap_or(0.0))
            .reduce(f64::min)
            .unwrap_or(0.0);
        0.0f64.min(low)
    }
}

/// `ChatChart.MAX_LABELS`.
pub const MAX_LABELS: usize = 30;
/// `ChatChart.MAX_SERIES`.
pub const MAX_SERIES: usize = 4;

/// Why a chart did not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// In Kotlin's own words.
    Said(String),
    /// kotlinx refused the JSON, or it was no object.
    Json,
}

fn said<T>(words: impl Into<String>) -> Result<T, Unread> {
    Err(Unread::Said(words.into()))
}

/// `(e as? JsonPrimitive)?.contentOrNull`.
fn content(e: Option<&Element>) -> Option<&str> {
    match e {
        Some(Element::Primitive { content, .. }) => Some(content),
        _ => None,
    }
}

/// `ChatChart.parse(text)`.
///
/// # Errors
///
/// The chart does not read: why.
pub fn parse(text: &str) -> Result<Chart, Unread> {
    let Ok(Element::Object(o)) = json::parse(kotlin::trim(text)) else { return Err(Unread::Json) };
    let kind = match content(o.get("type")).map(|t| kotlin::trim(&kotlin::lowercase(t)).to_string()).as_deref() {
        None | Some("" | "bar" | "column" | "columns") => Type::Bar,
        Some("hbar" | "barh" | "horizontal" | "horizontal bar" | "row" | "rows" | "pie" | "donut" | "doughnut") => {
            Type::Hbar
        }
        Some("line" | "lines") => Type::Line,
        Some("stacked" | "stack" | "stacked bar") => Type::Stacked,
        Some(_) => {
            let written = o.get("type").map(json::to_text).unwrap_or_default();
            return said(format!("unknown chart type {written}"));
        }
    };
    let labels: Vec<String> = match o.get("labels") {
        Some(Element::Array(xs)) => xs.iter().map(|x| content(Some(x)).unwrap_or("").to_string()).collect(),
        _ => return said("a chart needs labels"),
    };
    if labels.is_empty() {
        return said("a chart needs labels");
    }
    if labels.len() > MAX_LABELS {
        return said(format!("at most {MAX_LABELS} labels"));
    }
    let series: Vec<Series> = match o.get("series") {
        Some(Element::Array(raw)) => {
            let mut out = Vec::new();
            for el in raw {
                let Element::Object(s) = el else { return said("each series is an object") };
                out.push(Series {
                    name: content(s.get("name")).unwrap_or("").to_string(),
                    values: values(s.get("values").or_else(|| s.get("data")))?,
                });
            }
            out
        }
        None => vec![Series {
            name: content(o.get("name")).unwrap_or("").to_string(),
            values: values(o.get("values").or_else(|| o.get("data")))?,
        }],
        Some(_) => return said("series is a list"),
    };
    if series.is_empty() {
        return said("a chart needs a series");
    }
    if series.len() > MAX_SERIES {
        return said(format!("at most {MAX_SERIES} series"));
    }
    for s in &series {
        if s.values.len() != labels.len() {
            let name = if kotlin::is_blank(&s.name) { "values" } else { &s.name };
            return said(format!("\u{201c}{name}\u{201d} has {} values for {} labels", s.values.len(), labels.len()));
        }
    }
    Ok(Chart {
        kind,
        title: content(o.get("title")).unwrap_or("").to_string(),
        labels,
        series,
        unit: content(o.get("unit")).unwrap_or("").to_string(),
        cards: content(o.get("cards")).is_some_and(|c| kotlin::lowercase(c) == "true"),
    })
}

fn values(el: Option<&Element>) -> Result<Vec<f64>, Unread> {
    let Some(Element::Array(arr)) = el else { return said("values are a list of numbers") };
    let mut out = Vec::new();
    for v in arr {
        let (whole, inner) = match v {
            Element::Null => ("null", None),
            Element::Primitive { content, .. } => (content.as_str(), Some(content.as_str())),
            _ => return said("values are numbers"),
        };
        let d = kotlin::to_double_or_null(whole).or_else(|| {
            inner.and_then(|c| {
                let t = kotlin::trim(c);
                kotlin::to_double_or_null(t.strip_suffix('%').unwrap_or(t))
            })
        });
        let Some(d) = d else { return said(format!("\u{201c}{}\u{201d} is not a number", inner.unwrap_or("null"))) };
        if !d.is_finite() {
            return said("values are finite numbers");
        }
        out.push(d);
    }
    Ok(out)
}

fn with_unit(text: &str, unit: &str) -> String {
    if unit.is_empty() {
        text.to_string()
    } else if unit == "%" {
        format!("{text}%")
    } else {
        format!("{text} {unit}")
    }
}

/// `ChatChart.label(value, unit)`: a value as the axis and the bars write it.
#[must_use]
#[allow(clippy::float_cmp)] // Kotlin's `r == floor(r)`: whether the rounded value is whole.
pub fn label(value: f64, unit: &str) -> String {
    let r = (value * 100.0).round_ties_even() / 100.0;
    let text = if r == r.floor() {
        crate::ai::double_to_long(r).to_string()
    } else {
        kotlin::double_to_string(r).trim_end_matches('0').trim_end_matches('.').to_string()
    };
    with_unit(&text, unit)
}

/// `ChatChart.labels(values, unit)`: every value of one chart to the same number of places, at most two.
#[must_use]
pub fn labels(values: &[f64], unit: &str) -> Vec<String> {
    let places = values.iter().map(|v| places(*v)).max().unwrap_or(0);
    values.iter().map(|v| with_unit(&fixed(*v, places), unit)).collect()
}

fn places(value: f64) -> i32 {
    let hundredths = crate::ai::double_to_long((value.abs() * 100.0).round_ties_even());
    if hundredths % 100 == 0 {
        0
    } else if hundredths % 10 == 0 {
        1
    } else {
        2
    }
}

/// `ChatChart.fixed(value, places)`: `value` with exactly `places` places (0 to 2).
#[must_use]
pub fn fixed(value: f64, places: i32) -> String {
    let scale = everywhere::pow(10.0, f64::from(places));
    let n = crate::ai::double_to_long((value.abs() * scale).round_ties_even());
    let sign = if value < 0.0 && n != 0 { "-" } else { "" };
    if places == 0 {
        return format!("{sign}{n}");
    }
    let unit = crate::ai::double_to_long(scale);
    let width = usize::try_from(places).unwrap_or(0);
    format!("{sign}{}.{:0width$}", n / unit, n % unit)
}

/// `ChatChart.ticks(max, ticks)`: round axis steps, 1, 2, 5 times a power of ten, about `ticks` of them up to `max`.
#[must_use]
pub fn ticks(max: f64, ticks: i32) -> Vec<f64> {
    if max <= 0.0 {
        return vec![0.0];
    }
    let raw = max / f64::from(ticks);
    let mag = everywhere::pow(10.0, everywhere::log10(raw).floor());
    let step = [1.0, 2.0, 5.0, 10.0].into_iter().find(|f| f * mag >= raw).unwrap_or(10.0) * mag;
    let mut out = Vec::new();
    let mut v = 0.0;
    while v <= max + step * 0.001 {
        out.push(v);
        v += step;
    }
    if out.last().is_some_and(|l| *l < max) {
        let last = out[out.len() - 1];
        out.push(last + step);
    }
    out
}
