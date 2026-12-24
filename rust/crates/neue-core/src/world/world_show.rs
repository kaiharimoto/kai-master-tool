//! `core/world/WorldShow.kt`: what a script or Ai asks a world to show, read strictly where a wrong picture would mislead
//! and leniently everywhere else, and written back the way the painters read it. The web is [`super::world_graph`]'s.
//!
//! Where kotlinx would say what is wrong with the JSON, the port says only that it did not read ([`Unread::Json`]).
//!
//! Parity lanes: `world-boards`, `world-shaken`.

use crate::ai::text::chat_chart::{self, Chart, MAX_LABELS, Series, Type, Unread};
use crate::ai::{distinct, double_to_int, take};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::shootout::{max_of, min_of};

use super::world::BoardKind;
use super::world_codec::safe;
use super::world_graph::WorldGraph;
use super::world_stats;

/// `ShowSpec.MAX_TEXT`.
pub const MAX_TEXT: usize = 20_000;

/// `Result.failure(IllegalArgumentException(words))`.
pub(crate) fn said<T>(words: impl Into<String>) -> Result<T, Unread> {
    Err(Unread::Said(words.into()))
}

/// `(e as? JsonPrimitive)?.contentOrNull`.
pub(crate) fn content(e: Option<&Element>) -> Option<&str> {
    match e {
        Some(Element::Primitive { content, .. }) => Some(content),
        _ => None,
    }
}

/// `ShowSpec.str(o, keys)`: the first of them that holds words or a number.
pub(crate) fn words(o: &Object, keys: &[&str]) -> String {
    keys.iter().find_map(|k| content(o.get(k))).unwrap_or_default().to_string()
}

/// `ShowSpec.num(e)`: a number, or one in quotes with a percent sign or without.
pub(crate) fn number(e: Option<&Element>) -> Option<f64> {
    let text = content(e)?;
    kotlin::to_double_or_null(text).or_else(|| {
        let bare = kotlin::trim(text);
        kotlin::to_double_or_null(bare.strip_suffix('%').unwrap_or(bare))
    })
}

/// `ShowSpec.obj(body)`.
pub(crate) fn object(body: &str) -> Result<Object, Unread> {
    match json::parse(kotlin::trim(body)) {
        Ok(Element::Object(o)) => Ok(o),
        _ => Err(Unread::Json),
    }
}

/// `(e as? JsonArray)`.
pub(crate) fn list(e: Option<&Element>) -> Option<&[Element]> {
    match e {
        Some(Element::Array(items)) => Some(items),
        _ => None,
    }
}

/// A row of text as JSON.
pub(crate) fn strings(xs: &[String]) -> Element {
    Element::Array(xs.iter().map(|x| Element::string(x.as_str())).collect())
}

/// `JsonPrimitive(Double)`.
pub(crate) fn double(x: f64) -> Element {
    Element::literal(kotlin::double_to_string(x))
}

/// An object of these entries, in this order.
pub(crate) fn entries<'a>(all: impl IntoIterator<Item = (&'a str, Element)>) -> Element {
    let mut out = Object::default();
    all.into_iter().for_each(|(k, v)| out.put(k, v));
    Element::Object(out)
}

/// `ShowSpec.kindOf(name)`.
#[must_use]
pub fn kind_of(name: &str) -> Option<BoardKind> {
    Some(match kotlin::lowercase(kotlin::trim(name)).as_str() {
        "markdown" | "md" | "text" | "note" => BoardKind::Markdown,
        "chart" | "bar" | "line-chart" | "plot" => BoardKind::Chart,
        "graph" | "web" | "network" => BoardKind::Graph,
        "flow" | "flowchart" | "tree" => BoardKind::Flow,
        "table" => BoardKind::Table,
        "stat" | "number" => BoardKind::Stat,
        "cards" => BoardKind::Cards,
        "board" | "field" => BoardKind::Board,
        "line" | "combo" => BoardKind::Line,
        "image" | "picture" | "png" => BoardKind::Image,
        _ => return None,
    })
}

/// `ShowSpec.parse(kind, body)`: a board's kind and its payload, normalised.
///
/// # Errors
///
/// Why not, in words a model can act on.
pub fn parse(kind: &str, body: &str) -> Result<(BoardKind, String), Unread> {
    let Some(k) = kind_of(kind) else {
        return said(format!(
            "unknown kind \u{201c}{kind}\u{201d} \u{2014} one of markdown, chart, graph, flow, table, stat, cards, board, line, image"
        ));
    };
    let bare = kotlin::trim(body);
    let payload = match k {
        BoardKind::Chart => WorldChart::parse(body)?.encode(),
        BoardKind::Graph | BoardKind::Flow => WorldGraph::parse(body)?.encode(),
        BoardKind::Table => WorldTable::parse(body)?.encode(),
        BoardKind::Stat => WorldStat::parse(body)?.encode(),
        BoardKind::Image => match safe(&format!("out/{}", bare.strip_prefix("out/").unwrap_or(bare))) {
            Some(path) => path,
            None => return said("an image is a path under out/, like out/plot.png"),
        },
        _ if bare.is_empty() => return said("nothing to show"),
        _ => take(bare, MAX_TEXT),
    };
    Ok((k, payload))
}

/// `WorldChart.Point`.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    /// Across.
    pub x: f64,
    /// Up.
    pub y: f64,
    /// Its name.
    pub label: String,
}

/// `WorldChart.Cloud`.
#[derive(Debug, Clone, PartialEq)]
pub struct Cloud {
    /// Its name.
    pub name: String,
    /// Its points.
    pub points: Vec<Point>,
}

/// `WorldChart.Scatter`.
#[derive(Debug, Clone, PartialEq)]
pub struct Scatter {
    /// Its title.
    pub title: String,
    /// The words along the bottom.
    pub x: String,
    /// The words up the side.
    pub y: String,
    /// The points, a cloud a series.
    pub series: Vec<Cloud>,
}

/// `WorldChart.Heatmap`.
#[derive(Debug, Clone, PartialEq)]
pub struct Heatmap {
    /// Its title.
    pub title: String,
    /// The rows' names.
    pub rows: Vec<String>,
    /// The columns' names.
    pub cols: Vec<String>,
    /// A number a cell, not a number for an empty one.
    pub values: Vec<Vec<f64>>,
    /// Its unit.
    pub unit: String,
}

impl Heatmap {
    /// The cells that hold a number: an empty one is no end of the scale.
    fn numbers(&self) -> impl Iterator<Item = f64> + '_ {
        self.values.iter().flatten().copied().filter(|v| !v.is_nan())
    }

    /// `min`.
    #[must_use]
    pub fn min(&self) -> f64 {
        self.numbers().reduce(min_of).unwrap_or(0.0)
    }

    /// `max`.
    #[must_use]
    pub fn max(&self) -> f64 {
        self.numbers().reduce(max_of).unwrap_or(0.0)
    }
}

/// `WorldChart`: the chat's bars, lines and stacks, and what a study needs beyond them.
#[derive(Debug, Clone, PartialEq)]
pub enum WorldChart {
    /// `WorldChart.Bars`.
    Bars(Chart),
    /// `WorldChart.Scatter`.
    Scatter(Scatter),
    /// `WorldChart.Heatmap`.
    Heatmap(Heatmap),
}

/// `WorldChart.MAX_POINTS`.
pub const MAX_POINTS: usize = 5000;
/// `WorldChart.MAX_CLOUDS`.
pub const MAX_CLOUDS: usize = 6;
/// `WorldChart.MAX_CELLS`.
pub const MAX_CELLS: usize = 60;

fn point(e: &Element) -> Result<Point, Unread> {
    match e {
        Element::Array(at) => {
            let (Some(x), Some(y)) = (number(at.first()), number(at.get(1))) else { return said("a point is [x, y]") };
            Ok(Point { x, y, label: content(at.get(2)).unwrap_or_default().to_string() })
        }
        Element::Object(o) => {
            let Some(x) = number(o.get("x")) else { return said("a point needs x") };
            let Some(y) = number(o.get("y")) else { return said("a point needs y") };
            Ok(Point { x, y, label: words(o, &["label", "name"]) })
        }
        _ => said("a point is [x, y] or {x, y}"),
    }
}

/// `o["a"] ?: o["b"]`.
fn either<'a>(o: &'a Object, a: &str, b: &str) -> Option<&'a Element> {
    o.get(a).or_else(|| o.get(b))
}

fn cloud(o: &Object) -> Result<Cloud, Unread> {
    let points =
        list(either(o, "points", "data")).unwrap_or_default().iter().map(point).collect::<Result<Vec<_>, _>>()?;
    if points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
        return said("points are finite numbers");
    }
    Ok(Cloud { name: words(o, &["name"]), points })
}

fn scatter(o: &Object) -> Result<Scatter, Unread> {
    let each = |e: &Element| match e {
        Element::Object(so) => cloud(so),
        _ => said("each series is an object"),
    };
    let series = match list(o.get("series")) {
        Some(all) => all.iter().map(each).collect::<Result<Vec<_>, _>>()?,
        None => vec![cloud(o)?],
    };
    if series.iter().all(|c| c.points.is_empty()) {
        return said("a scatter needs points");
    }
    if series.len() > MAX_CLOUDS {
        return said(format!("at most {MAX_CLOUDS} series"));
    }
    if series.iter().map(|c| c.points.len()).sum::<usize>() > MAX_POINTS {
        return said(format!("at most {MAX_POINTS} points \u{2014} sample them"));
    }
    Ok(Scatter { title: words(o, &["title"]), x: words(o, &["x", "xLabel"]), y: words(o, &["y", "yLabel"]), series })
}

fn heatmap(o: &Object) -> Result<Heatmap, Unread> {
    let names = |xs: &[Element]| -> Vec<String> {
        xs.iter().map(|x| content(Some(x)).unwrap_or_default().to_string()).collect()
    };
    let Some(rows) = list(o.get("rows")).map(names) else { return said("a heatmap needs rows") };
    let Some(cols) = list(either(o, "cols", "columns")).map(names) else { return said("a heatmap needs cols") };
    let Some(all) = list(either(o, "values", "data")) else { return said("a heatmap needs values") };
    let mut values = Vec::new();
    for r in all {
        let Element::Array(cells) = r else { return said("values are rows of numbers") };
        values.push(cells.iter().map(|v| number(Some(v)).unwrap_or(f64::NAN)).collect::<Vec<f64>>());
    }
    if rows.is_empty() || cols.is_empty() {
        return said("a heatmap needs rows and cols");
    }
    if rows.len() > MAX_CELLS || cols.len() > MAX_CELLS {
        return said(format!("at most {MAX_CELLS} rows and cols"));
    }
    if values.len() != rows.len() || values.iter().any(|r| r.len() != cols.len()) {
        return said(format!("values are {} rows of {} numbers", rows.len(), cols.len()));
    }
    Ok(Heatmap { title: words(o, &["title"]), rows, cols, values, unit: words(o, &["unit"]) })
}

/// Raw values binned into a bar chart, so a histogram is drawn and checked as one.
fn histogram(o: &Object) -> Result<Chart, Unread> {
    let Some(all) = list(either(o, "values", "data")) else { return said("a histogram needs values") };
    let mut xs = Vec::new();
    for v in all {
        let Some(x) = number(Some(v)) else { return said("values are numbers") };
        xs.push(x);
    }
    if xs.is_empty() {
        return said("a histogram needs values");
    }
    let most = i32::try_from(MAX_LABELS).unwrap_or(i32::MAX);
    let bins = number(o.get("bins")).map_or(10, double_to_int).clamp(1, most);
    let (edges, counts) = world_stats::histogram(&xs, bins);
    let width = if edges.len() > 1 { edges[1] - edges[0] } else { 1.0 };
    let label = |e: &f64| format!("{}\u{2013}{}", chat_chart::label(*e, ""), chat_chart::label(e + width, ""));
    let name = words(o, &["name"]);
    Ok(Chart {
        kind: Type::Bar,
        title: words(o, &["title"]),
        labels: edges.iter().map(label).collect(),
        series: vec![Series {
            name: if kotlin::is_blank(&name) { "count".to_string() } else { name },
            values: counts.into_iter().map(f64::from).collect(),
        }],
        unit: String::new(),
        cards: false,
    })
}

impl WorldChart {
    /// `title`.
    #[must_use]
    pub fn title(&self) -> &str {
        match self {
            Self::Bars(c) => &c.title,
            Self::Scatter(s) => &s.title,
            Self::Heatmap(h) => &h.title,
        }
    }

    /// `WorldChart.parse(body)`.
    ///
    /// # Errors
    ///
    /// Why it does not read.
    pub fn parse(body: &str) -> Result<Self, Unread> {
        let o = object(body)?;
        Ok(match kotlin::trim(&kotlin::lowercase(&words(&o, &["type"]))) {
            "scatter" | "points" | "xy" => Self::Scatter(scatter(&o)?),
            "heatmap" | "heat" | "matrix" | "grid" => Self::Heatmap(heatmap(&o)?),
            "histogram" | "hist" => Self::Bars(histogram(&o)?),
            _ => Self::Bars(chat_chart::parse(body)?),
        })
    }

    /// `WorldChart.encode(c)`.
    #[must_use]
    pub fn encode(&self) -> String {
        json::to_text(&match self {
            Self::Bars(c) => {
                let one = |s: &Series| {
                    let values = s.values.iter().map(|v| double(*v)).collect();
                    entries([("name", Element::string(s.name.as_str())), ("values", Element::Array(values))])
                };
                let mut out = vec![
                    ("type", Element::string(c.kind.name().to_lowercase())),
                    ("title", Element::string(c.title.as_str())),
                    ("unit", Element::string(c.unit.as_str())),
                ];
                if c.cards {
                    out.push(("cards", Element::literal("true")));
                }
                out.push(("labels", strings(&c.labels)));
                out.push(("series", Element::Array(c.series.iter().map(one).collect())));
                entries(out)
            }
            Self::Scatter(s) => {
                let at = |p: &Point| {
                    let mut out = vec![double(p.x), double(p.y)];
                    if !p.label.is_empty() {
                        out.push(Element::string(p.label.as_str()));
                    }
                    Element::Array(out)
                };
                let one = |c: &Cloud| {
                    let points = Element::Array(c.points.iter().map(at).collect());
                    entries([("name", Element::string(c.name.as_str())), ("points", points)])
                };
                entries([
                    ("type", Element::string("scatter")),
                    ("title", Element::string(s.title.as_str())),
                    ("x", Element::string(s.x.as_str())),
                    ("y", Element::string(s.y.as_str())),
                    ("series", Element::Array(s.series.iter().map(one).collect())),
                ])
            }
            Self::Heatmap(h) => {
                // An empty cell is null: JSON has no NaN.
                let cell = |v: &f64| if v.is_finite() { double(*v) } else { Element::Null };
                let rows = h.values.iter().map(|r| Element::Array(r.iter().map(cell).collect())).collect();
                entries([
                    ("type", Element::string("heatmap")),
                    ("title", Element::string(h.title.as_str())),
                    ("unit", Element::string(h.unit.as_str())),
                    ("rows", strings(&h.rows)),
                    ("cols", strings(&h.cols)),
                    ("values", Element::Array(rows)),
                ])
            }
        })
    }
}

/// `WorldTable`: columns over rows of text, `cards` the columns whose cells are cards' names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldTable {
    /// Its title.
    pub title: String,
    /// The columns' names.
    pub columns: Vec<String>,
    /// The rows, each as wide as the columns.
    pub rows: Vec<Vec<String>>,
    /// The columns of cards, by index.
    pub cards: Vec<i32>,
}

/// `WorldTable.MAX_ROWS`.
pub const MAX_ROWS: usize = 300;
/// `WorldTable.MAX_COLUMNS`.
pub const MAX_COLUMNS: usize = 20;

/// A cell: a primitive's text, nothing for null, anything else as its JSON.
fn cell(e: Option<&Element>) -> String {
    match e {
        None | Some(Element::Null) => String::new(),
        Some(Element::Primitive { content, .. }) => content.clone(),
        Some(e) => json::to_text(e),
    }
}

impl WorldTable {
    /// `WorldTable.parse(body)`: rows of objects name their own columns, in the order first seen.
    ///
    /// # Errors
    ///
    /// Why it does not read.
    pub fn parse(body: &str) -> Result<Self, Unread> {
        let o = object(body)?;
        let Some(raw) = list(either(&o, "rows", "data")) else { return said("a table needs rows") };
        let mut columns: Vec<String> = match list(o.get("columns")) {
            Some(given) => given.iter().map(|c| content(Some(c)).unwrap_or_default().to_string()).collect(),
            None => distinct(raw.iter().filter_map(Element::as_object).flat_map(Object::keys).map(str::to_string)),
        };
        let row = |r: &Element| match r {
            Element::Array(cells) => cells.iter().map(|c| cell(Some(c))).collect(),
            Element::Object(r) => columns.iter().map(|c| cell(r.get(c))).collect(),
            _ => vec![cell(Some(r))],
        };
        let mut rows: Vec<Vec<String>> = raw.iter().map(row).collect();
        if columns.is_empty() && rows.is_empty() {
            return said("a table needs columns or rows");
        }
        if rows.len() > MAX_ROWS {
            return said(format!("at most {MAX_ROWS} rows"));
        }
        let width = rows.iter().map(Vec::len).max().unwrap_or(0).max(columns.len());
        if width > MAX_COLUMNS {
            return said(format!("at most {MAX_COLUMNS} columns"));
        }
        columns.resize(width, String::new());
        for r in &mut rows {
            r.resize(width, String::new());
        }
        let cards = card_columns(either(&o, "cards", "cardColumns"), &columns);
        Ok(Self { title: words(&o, &["title"]), columns, rows, cards })
    }

    /// `WorldTable.encode(t)`.
    #[must_use]
    pub fn encode(&self) -> String {
        let mut out = vec![
            ("title", Element::string(self.title.as_str())),
            ("columns", strings(&self.columns)),
            ("rows", Element::Array(self.rows.iter().map(|r| strings(r)).collect())),
        ];
        if !self.cards.is_empty() {
            out.push(("cards", Element::Array(self.cards.iter().map(|c| Element::literal(c.to_string())).collect())));
        }
        json::to_text(&entries(out))
    }
}

/// `WorldTable.cardColumns(spec, columns)`: indexes, the columns' names, one of either, or `true` for the first column.
#[must_use]
pub fn card_columns(spec: Option<&Element>, columns: &[String]) -> Vec<i32> {
    let held = |i: &i32| usize::try_from(*i).is_ok_and(|i| i < columns.len());
    let one = |e: &Element| match e {
        Element::Primitive { content, is_string: false } => {
            kotlin::to_double_or_null(content).map(double_to_int).filter(held)
        }
        Element::Primitive { content, .. } => {
            columns.iter().position(|c| kotlin::equals_ignore_case(c, content)).and_then(|i| i32::try_from(i).ok())
        }
        _ => None,
    };
    match spec {
        Some(Element::Array(items)) => {
            let mut out = distinct(items.iter().filter_map(one));
            out.sort_unstable();
            out
        }
        Some(Element::Primitive { content, is_string: false }) if content == "true" => {
            Some(0).filter(held).into_iter().collect()
        }
        Some(e) => one(e).into_iter().collect(),
        None => Vec::new(),
    }
}

/// `WorldStat`: one number worth a board of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldStat {
    /// The number, as it is said.
    pub value: String,
    /// What it is.
    pub label: String,
    /// How it was made.
    pub detail: String,
}

impl WorldStat {
    /// `WorldStat.parse(body)`.
    ///
    /// # Errors
    ///
    /// Why it does not read.
    pub fn parse(body: &str) -> Result<Self, Unread> {
        let o = object(body)?;
        let value = words(&o, &["value"]);
        if value.is_empty() {
            return said("a stat needs a value");
        }
        let label = take(&words(&o, &["label", "title"]), 120);
        Ok(Self { value: take(&value, 24), label, detail: take(&words(&o, &["detail"]), 400) })
    }

    /// `WorldStat.encode(s)`.
    #[must_use]
    pub fn encode(&self) -> String {
        let mut out =
            vec![("value", Element::string(self.value.as_str())), ("label", Element::string(self.label.as_str()))];
        if !self.detail.is_empty() {
            out.push(("detail", Element::string(self.detail.as_str())));
        }
        json::to_text(&entries(out))
    }
}
