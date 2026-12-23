//! `core/world/apps/UiTree.kt`: an app's screen, read into widgets. Reading never fails: a node that will not read is
//! drawn in its place as broken, one from a newer build as unknown, and the limits are held here.
//!
//! Parity lane: `world-ui`.

use crate::ai::text::chat_chart::Unread;
use crate::ai::{double_to_int, take};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::world::desk::geometry::{at_least, at_most};
use crate::world::world::BoardKind;
use crate::world::world_show::{self, card_columns, content, list, said};

use super::app_limits::{DEPTH, NODES, OPTIONS, ROWS, STRING};
use super::ui_node::{Tone, Ui, UiNode, UiOption, allowed};

/// `MAX_COLUMNS`.
const MAX_COLUMNS: usize = 24;

/// `UiTree.KINDS`: the widgets this build draws.
pub const KINDS: &[&str] = &[
    "col",
    "row",
    "grid",
    "section",
    "divider",
    "space",
    "text",
    "kv",
    "stat",
    "note",
    "markdown",
    "button",
    "input",
    "stepper",
    "slider",
    "select",
    "segmented",
    "toggle",
    "checks",
    "cardPicker",
    "deckPicker",
    "table",
    "cards",
    "board",
    "progress",
    "empty",
];

/// `UiTree.BOARD_KINDS`: the boards an app may draw with `ui.board`.
pub const BOARD_KINDS: &[BoardKind] =
    &[BoardKind::Chart, BoardKind::Graph, BoardKind::Flow, BoardKind::Board, BoardKind::Line, BoardKind::Markdown];

/// `UiTree`.
#[derive(Debug, Clone, PartialEq)]
pub struct UiTree {
    /// The screen.
    pub root: UiNode,
    /// How many parts it has.
    pub nodes: i32,
    /// What did not read.
    pub problems: Vec<String>,
}

/// `UiTree.parse(json)`.
#[must_use]
pub fn parse(text: &str) -> UiTree {
    let Ok(el) = json::parse(text) else {
        let why = "the screen is not JSON".to_string();
        let root = Ui::Broken { kind: "view".to_string(), why: why.clone() }.into();
        return UiTree { root, nodes: 1, problems: vec![why] };
    };
    read(&el)
}

/// `UiTree.parse(el)`.
#[must_use]
pub fn read(el: &Element) -> UiTree {
    let mut r = Reader { count: 0, problems: Vec::new(), primary_seen: false, too_many: false };
    let root = r.node(el, 0);
    UiTree { root, nodes: r.count, problems: r.problems }
}

/// `str(s)`: a string as a widget may hold it, cut with an ellipsis.
fn held(s: &str) -> String {
    if kotlin::length(s) <= STRING { s.to_string() } else { format!("{}\u{2026}", take(s, STRING - 1)) }
}

/// `o.s(k)`.
fn word<'a>(o: &'a Object, k: &str) -> Option<&'a str> {
    content(o.get(k))
}

/// `o.t(k)`: anything as words.
fn text(o: &Object, k: &str) -> String {
    match o.get(k) {
        None | Some(Element::Null) => String::new(),
        Some(Element::Primitive { content, .. }) => held(content),
        Some(e) => held(&json::to_text(e)),
    }
}

/// `o.d(k)`.
fn double(o: &Object, k: &str) -> Option<f64> {
    word(o, k).and_then(kotlin::to_double_or_null).filter(|x| x.is_finite())
}

/// `o.i(k)`.
fn whole(o: &Object, k: &str) -> Option<i32> {
    double(o, k).map(double_to_int)
}

/// `o.b(k)`.
fn flag(o: &Object, k: &str) -> Option<bool> {
    let t = word(o, k)?;
    if t.eq_ignore_ascii_case("true") {
        Some(true)
    } else if t.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

fn gap(o: &Object) -> i32 {
    whole(o, "gap").unwrap_or(2).clamp(0, 6)
}

fn tone(s: Option<&str>) -> Tone {
    match s.map(kotlin::lowercase).as_deref() {
        Some("muted") => Tone::Muted,
        Some("strong") => Tone::Strong,
        _ => Tone::Body,
    }
}

fn id(o: &Object, kind: &str) -> Result<String, Unread> {
    match word(o, "id").map(|i| take(i, 64)).filter(|i| !i.is_empty()) {
        Some(id) => Ok(id),
        None => said(format!("a {kind} needs an id, the name its events carry")),
    }
}

fn cell(e: &Element) -> String {
    match e {
        Element::Null => String::new(),
        Element::Primitive { content, .. } => held(content),
        _ => held(&json::to_text(e)),
    }
}

fn options(o: &Object) -> Vec<UiOption> {
    let one = |e: &Element| match e {
        Element::Primitive { content, .. } => Some(UiOption { value: held(content), label: held(content) }),
        Element::Object(o) => {
            let v = word(o, "value")?;
            Some(UiOption { value: held(v), label: held(word(o, "label").unwrap_or(v)) })
        }
        _ => None,
    };
    list(o.get("options")).unwrap_or_default().iter().take(OPTIONS).filter_map(one).collect()
}

fn kv(e: Option<&Element>) -> Vec<(String, String)> {
    let one = |r: &Element| match r {
        Element::Array(r) => {
            Some((held(&r.first().map(cell).unwrap_or_default()), held(&r.get(1).map(cell).unwrap_or_default())))
        }
        Element::Object(r) => {
            let label = word(r, "label").or_else(|| word(r, "k")).unwrap_or_default();
            let value = r.get("value").map_or_else(|| word(r, "v").unwrap_or_default().to_string(), cell);
            Some((held(label), held(&value)))
        }
        _ => None,
    };
    match e {
        Some(Element::Array(rows)) => rows.iter().take(ROWS).filter_map(one).collect(),
        Some(Element::Object(rows)) => rows.entries().take(ROWS).map(|(k, v)| (held(k), cell(v))).collect(),
        _ => Vec::new(),
    }
}

/// Every primitive of the list under `k`, as words.
fn texts(o: &Object, k: &str) -> Vec<String> {
    list(o.get(k)).unwrap_or_default().iter().filter_map(|e| content(Some(e))).map(str::to_string).collect()
}

fn table(o: &Object) -> Ui {
    let name = |e: &Element| held(&content(Some(e)).map_or_else(|| json::to_text(e), str::to_string));
    let given = list(o.get("columns")).unwrap_or_default();
    let raw = list(o.get("rows")).unwrap_or_default();
    let mut columns: Vec<String> = given.iter().map(name).take(MAX_COLUMNS).collect();
    if columns.is_empty()
        && let Some(Element::Object(first)) = raw.first()
    {
        columns = first.keys().take(MAX_COLUMNS).map(str::to_string).collect();
    }
    let row = |r: &Element| match r {
        Element::Array(cells) => cells.iter().take(MAX_COLUMNS).map(cell).collect(),
        Element::Object(r) => columns.iter().map(|c| r.get(c).map(cell).unwrap_or_default()).collect(),
        _ => vec![cell(r)],
    };
    let rows = raw.iter().take(ROWS).map(row).collect();
    let page = |r: &Element| r.as_object().and_then(|r| word(r, "open")).filter(|a| allowed(a)).map(str::to_string);
    let open: Vec<Option<String>> = raw.iter().take(ROWS).map(page).collect();
    let card_columns = card_columns(o.get("cards").or_else(|| o.get("cardColumns")), &columns);
    Ui::Table {
        id: word(o, "id").map(str::to_string),
        rows,
        more: raw.len().saturating_sub(ROWS),
        pickable: flag(o, "pickable").unwrap_or(false),
        open: if open.iter().any(Option::is_some) { open } else { Vec::new() },
        card_columns,
        columns,
    }
}

fn card(o: &Object) -> Result<Ui, Unread> {
    let named = |k: &str| word(o, k).map(|c| kotlin::trim(&held(c)).to_string()).filter(|c| !c.is_empty());
    let Some(card) = named("card").or_else(|| named("name")) else {
        return said("ui.card needs a card: its name or its passcode");
    };
    Ok(Ui::Card {
        card,
        large: word(o, "size") == Some("large") || flag(o, "large") == Some(true),
        label: text(o, "label"),
        id: word(o, "id").map(|i| take(i, 64)),
        pickable: flag(o, "pickable").unwrap_or(false),
    })
}

fn board(o: &Object) -> Result<Ui, Unread> {
    let Some(asked) = word(o, "kind") else {
        return said("ui.board needs a kind: chart, graph, flow, board, line or markdown");
    };
    let body = match o.get("body") {
        None | Some(Element::Null) => return said("ui.board needs a body"),
        Some(Element::Primitive { content, .. }) => content.clone(),
        Some(b) => json::to_text(b),
    };
    if let Some(k) = world_show::kind_of(asked).filter(|k| !BOARD_KINDS.contains(k)) {
        return said(format!(
            "ui.board draws chart, graph, flow, board, line or markdown; use ui.table, ui.stat or ui.cards for a {}",
            k.serial_name()
        ));
    }
    let (kind, payload) = world_show::parse(asked, &body)?;
    Ok(Ui::Board { kind, payload, title: text(o, "title") })
}

/// `min`, `max` and `value` of a stepper or a slider, `most` where no `max` is given.
fn range(o: &Object, most: f64) -> (f64, f64, f64) {
    let min = double(o, "min").unwrap_or(0.0);
    let max = at_least(double(o, "max").unwrap_or(most), min);
    (min, max, at_most(at_least(double(o, "value").unwrap_or(min), min), max))
}

struct Reader {
    count: i32,
    problems: Vec<String>,
    primary_seen: bool,
    too_many: bool,
}

impl Reader {
    fn node(&mut self, el: &Element, depth: i32) -> UiNode {
        self.count += 1;
        let cut = || "\u{2026}".to_string();
        if self.count > NODES {
            if !self.too_many {
                self.problems.push(format!("the screen has more than {NODES} parts; the rest are not drawn"));
            }
            self.too_many = true;
            return Ui::Broken { kind: cut(), why: format!("more than {NODES} parts") }.into();
        }
        if depth >= DEPTH {
            return self.broken(&cut(), &format!("nested more than {DEPTH} deep")).into();
        }
        match el {
            Element::Null => Ui::Space { size: 0 }.into(),
            Element::Primitive { content, .. } => {
                Ui::Text { text: held(content), tone: Tone::Body, mono: false }.into()
            }
            Element::Array(all) => Ui::Col { children: self.kids(all, depth), gap: 2 }.into(),
            Element::Object(o) => self.object(o, depth),
        }
    }

    fn broken(&mut self, kind: &str, why: &str) -> Ui {
        self.problems.push(format!("{kind}: {why}"));
        Ui::Broken { kind: kind.to_string(), why: why.to_string() }
    }

    fn kids(&mut self, all: &[Element], depth: i32) -> Vec<UiNode> {
        let mut out = Vec::new();
        for k in all {
            if self.too_many {
                break;
            }
            out.push(self.node(k, depth + 1));
        }
        out
    }

    fn object(&mut self, o: &Object, depth: i32) -> UiNode {
        let Some(kind) = word(o, "ui").or_else(|| word(o, "type")) else {
            return self.broken("?", "a widget names its kind: ui.col(\u{2026}), ui.text(\u{2026})").into();
        };
        let weight = whole(o, "weight").map(|w| w.clamp(1, 12));
        match self.widget(kind, o, depth) {
            Ok(ui) => UiNode { weight, ui },
            Err(Unread::Said(why)) => self.broken(kind, &why).into(),
            Err(Unread::Json) => self.broken(kind, "not a JSON object").into(),
        }
    }

    fn children(&mut self, o: &Object, depth: i32) -> Vec<UiNode> {
        self.kids(list(o.get("children").or_else(|| o.get("kids"))).unwrap_or_default(), depth)
    }

    #[allow(clippy::too_many_lines)] // One arm a widget, as Kotlin has them.
    fn widget(&mut self, kind: &str, o: &Object, depth: i32) -> Result<Ui, Unread> {
        let t = |k: &str| text(o, k);
        let on = |k: &str| flag(o, k).unwrap_or(false);
        let owned = |k: &str| word(o, k).map(str::to_string);
        Ok(match kind {
            "col" => Ui::Col { children: self.children(o, depth), gap: gap(o) },
            "row" => Ui::Row { children: self.children(o, depth), gap: gap(o) },
            "grid" => Ui::Grid {
                children: self.children(o, depth),
                columns: whole(o, "columns").unwrap_or(2).clamp(2, 6),
                gap: gap(o),
            },
            "section" => Ui::Section { title: t("title"), children: self.children(o, depth) },
            "divider" => Ui::Divider,
            "space" => Ui::Space { size: whole(o, "size").unwrap_or(2).clamp(0, 6) },
            "text" => Ui::Text { text: t("text"), tone: tone(word(o, "tone")), mono: on("mono") },
            "kv" => Ui::Kv { rows: kv(o.get("rows").or_else(|| o.get("items"))) },
            "stat" => Ui::Stat { value: t("value"), label: t("label"), note: t("note") },
            "note" => Ui::Note { text: t("text") },
            "markdown" => Ui::Markdown { text: t("text") },
            "button" => self.button(o)?,
            "input" => {
                let bare = matches!(o.get("value"), Some(Element::Primitive { content, is_string: false })
                    if kotlin::to_double_or_null(content).is_some());
                Ui::Input {
                    id: id(o, kind)?,
                    label: t("label"),
                    value: t("value"),
                    number: word(o, "kind") == Some("number") || bare,
                    placeholder: t("placeholder"),
                    min: double(o, "min"),
                    max: double(o, "max"),
                    live: on("live"),
                    hint: t("hint"),
                }
            }
            "stepper" => {
                let (min, max, value) = range(o, 100.0);
                let step = double(o, "step").filter(|s| *s > 0.0).unwrap_or(1.0);
                Ui::Stepper { id: id(o, kind)?, label: t("label"), value, min, max, step, hint: t("hint") }
            }
            "slider" => {
                let (min, max, value) = range(o, 1.0);
                let step = at_least(double(o, "step").unwrap_or(0.0), 0.0);
                let live = on("live");
                Ui::Slider { id: id(o, kind)?, label: t("label"), value, min, max, step, live, hint: t("hint") }
            }
            "select" => Ui::Select { id: id(o, kind)?, label: t("label"), value: owned("value"), options: options(o) },
            "segmented" => {
                let options = options(o);
                if !(2..=5).contains(&options.len()) {
                    return said(format!("a segmented control has 2 to 5 choices (it had {})", options.len()));
                }
                Ui::Segmented { id: id(o, kind)?, label: t("label"), value: owned("value"), options }
            }
            "toggle" => Ui::Toggle { id: id(o, kind)?, label: t("label"), value: on("value") },
            "checks" => {
                let mut values = texts(o, "values");
                values.truncate(OPTIONS);
                Ui::Checks { id: id(o, kind)?, label: t("label"), options: options(o), values }
            }
            "cardPicker" => Ui::CardPicker { id: id(o, kind)?, label: t("label"), value: whole(o, "value") },
            "deckPicker" => Ui::DeckPicker { id: id(o, kind)?, label: t("label"), value: owned("value") },
            "table" => table(o),
            "cards" => {
                let cards = texts(o, "cards").iter().take(OPTIONS).map(|c| held(c)).collect();
                Ui::Cards { id: owned("id"), cards, pickable: on("pickable") }
            }
            "card" => card(o)?,
            "board" => board(o)?,
            "progress" => {
                let value = at_most(at_least(double(o, "value").unwrap_or(0.0), 0.0), 1.0);
                Ui::Progress { value, label: t("label") }
            }
            "empty" => {
                let said = Some(t("text")).filter(|s| !s.is_empty());
                Ui::Empty { text: said.unwrap_or_else(|| "Nothing here yet.".to_string()) }
            }
            _ => Ui::Unknown { kind: take(kind, 40) },
        })
    }

    fn button(&mut self, o: &Object) -> Result<Ui, Unread> {
        let copy = word(o, "copy").map(held);
        let open = word(o, "open").filter(|a| allowed(a)).map(str::to_string);
        let id = word(o, "id").map(|i| take(i, 64));
        if id.is_none() && copy.is_none() && open.is_none() {
            return said("a button needs an id (or copy, or open)");
        }
        let wants = word(o, "kind") == Some("primary")
            || word(o, "tone") == Some("primary")
            || flag(o, "primary") == Some(true);
        let primary = wants && !self.primary_seen;
        self.primary_seen = self.primary_seen || primary;
        let label = Some(text(o, "label")).filter(|l| !l.is_empty()).unwrap_or_else(|| text(o, "text"));
        let disabled = flag(o, "disabled").unwrap_or(false);
        Ok(Ui::Button { id: id.unwrap_or_default(), label, primary, copy, open, disabled })
    }
}
