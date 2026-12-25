//! `core/ai/text/ChatMarkdown.kt`: the markdown Ai writes, read into blocks the chat draws (headings, lists,
//! emphasis, code, rules, quotes, tables), card names in double brackets as chips, and the fenced blocks Ai draws as
//! card art (`cards`, `deck`, `compare`, `line`, `board`) or as a chart. Tolerant by design: a reply drawn while it
//! streams holds back what is half-written at its end ([`settled`]).
//!
//! Indices are Kotlin's, UTF-16 units, wherever a position is compared or cut.
//!
//! Parity lane: `ai-text`.

use std::sync::LazyLock;

use crate::ai::{text_of, units};
use crate::kotlin::{self, regex::Regex};

use super::chat_chart::{self, Chart};

/// `Inline`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    /// `Text`.
    Text(String),
    /// `Bold`.
    Bold(String),
    /// `Italic`.
    Italic(String),
    /// `Code`.
    Code(String),
    /// `Card`.
    Card(String),
}

/// `Align`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// `LEFT`.
    Left,
    /// `CENTER`.
    Center,
    /// `RIGHT`.
    Right,
}

/// `CardLine`: a count and a card's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardLine {
    /// Its copies, 1 to 3.
    pub count: i32,
    /// Its name.
    pub name: String,
}

/// `CardGroup`: cards under a label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardGroup {
    /// The label.
    pub label: String,
    /// The cards.
    pub lines: Vec<CardLine>,
}

/// `Step`: one step of a line, the card it turns on and what happens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The card, if the step names one first.
    pub card: Option<String>,
    /// What happens.
    pub action: Vec<Inline>,
}

/// `ChatBoard.Slot`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    /// The card.
    pub name: String,
    /// Set face-down.
    pub set: bool,
}

/// `ChatBoard`: a field, zone by zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatBoard {
    /// Five main monster zones.
    pub monsters: Vec<Option<Slot>>,
    /// Two extra monster zones.
    pub extra_monsters: Vec<Option<Slot>>,
    /// Five spell and trap zones.
    pub spells: Vec<Option<Slot>>,
    /// The field zone.
    pub field: Option<Slot>,
    /// The hand.
    pub hand: Vec<CardLine>,
    /// The graveyard.
    pub graveyard: Vec<CardLine>,
    /// The banished.
    pub banished: Vec<CardLine>,
}

impl ChatBoard {
    /// `isEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.monsters.iter().all(Option::is_none)
            && self.extra_monsters.iter().all(Option::is_none)
            && self.spells.iter().all(Option::is_none)
            && self.field.is_none()
            && self.hand.is_empty()
            && self.graveyard.is_empty()
            && self.banished.is_empty()
    }
}

/// `Block`.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// `Heading`.
    Heading(i32, Vec<Inline>),
    /// `Paragraph`.
    Paragraph(Vec<Inline>),
    /// `Bullets`.
    Bullets(Vec<Vec<Inline>>),
    /// `Numbered`: its items and where it starts.
    Numbered(Vec<Vec<Inline>>, i32),
    /// `Code`: its text and language.
    Code(String, String),
    /// `Quote`.
    Quote(Vec<Inline>),
    /// `Table`: its header, rows and each column's alignment.
    Table(Vec<Vec<Inline>>, Vec<Vec<Vec<Inline>>>, Vec<Align>),
    /// `Rule`.
    Rule,
    /// `Chart`.
    Chart(Chart),
    /// `Cards`: every card, and its labelled groups.
    Cards(Vec<CardLine>, Vec<CardGroup>),
    /// `Deck`: its sections.
    Deck(Vec<CardGroup>),
    /// `Compare`: cards out and cards in.
    Compare(CardGroup, CardGroup),
    /// `Line`: a combo, step by step.
    Line(Vec<Step>),
    /// `Board`.
    Board(ChatBoard),
    /// `Pending`: a block still being written.
    Pending(String),
}

const PENDING: &[(&str, &str)] = &[
    ("chart", "Drawing a chart"),
    ("cards", "Laying out cards"),
    ("deck", "Laying out the deck"),
    ("compare", "Laying out the changes"),
    ("line", "Drawing the line"),
    ("combo", "Drawing the line"),
    ("board", "Setting the board"),
];

static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new("#{1,6} .*", false));
static RULE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?$", false));
static BOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*", false));
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{1,3})[.)] (.*)", false));
static GROUP_HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{1,4}\s+(.+)$", false));
static GROUP_COLON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([A-Za-z][A-Za-z /&'-]{0,30}?)\s*(\(\s*\d+\s*\))?\s*:\s*(.*)$", false));
static LEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new("^(\\d{1,2})\\s*[x\u{d7}]?\\s+(.+)$", false));
static TAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new("^(.+?)\\s*[x\u{d7}]\\s*(\\d{1,2})$", false));
static STEP_MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new("^(\\d{1,2}[.)]|[-*\u{2022}\u{2192}])\\s*", false));
static CARD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]+)]]", false));
static SET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\((set|face-?down)\)", true));

/// `ChatMarkdown.parse(text, streaming)`.
#[must_use]
pub fn parse(text: &str, streaming: bool) -> Vec<Block> {
    blocks(text, streaming, None)
}

fn flush(paragraph: &mut Vec<String>, out: &mut Vec<Block>) {
    if !paragraph.is_empty() {
        out.push(Block::Paragraph(inline(&paragraph.join(" "))));
        paragraph.clear();
    }
}

/// `ChatMarkdown.blocks(text, streaming, marks)`: [`parse`], noting in `marks` each line where a block may begin
/// afresh, as (line, blocks so far).
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn blocks(text: &str, streaming: bool, mut marks: Option<&mut Vec<(usize, usize)>>) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let source = if streaming { settled(text) } else { text.to_string() };
    let joined = source.replace("\r\n", "\n");
    let lines: Vec<&str> = kotlin::lines(&joined);
    let mut i = 0usize;
    let mut paragraph: Vec<String> = Vec::new();
    while i < lines.len() {
        if let Some(m) = marks.as_deref_mut()
            && i > 0
            && paragraph.is_empty()
            && kotlin::is_blank(lines[i - 1])
        {
            m.push((i, out.len()));
        }
        let t = kotlin::trim(lines[i]);
        if let Some(info) = t.strip_prefix("```") {
            flush(&mut paragraph, &mut out);
            let lang = kotlin::lowercase(kotlin::trim(info));
            let mut code: Vec<&str> = Vec::new();
            i += 1;
            while i < lines.len() && !kotlin::trim(lines[i]).starts_with("```") {
                code.push(lines[i]);
                i += 1;
            }
            let closed = i < lines.len();
            let body = code.join("\n");
            let code_block = || Block::Code(body.clone(), lang.clone());
            out.push(match lang.as_str() {
                l if streaming && !closed && PENDING.iter().any(|(k, _)| *k == l) => {
                    Block::Pending(PENDING.iter().find(|(k, _)| *k == l).map_or("", |(_, v)| *v).to_string())
                }
                "chart" => chat_chart::parse(&body).map_or_else(|_| code_block(), Block::Chart),
                "cards" => {
                    let g = card_groups(&body);
                    if g.iter().any(|x| !x.lines.is_empty()) {
                        Block::Cards(
                            g.iter().flat_map(|x| x.lines.clone()).collect(),
                            g.into_iter().filter(|x| !x.lines.is_empty()).collect(),
                        )
                    } else {
                        code_block()
                    }
                }
                "deck" => deck(&body).unwrap_or_else(code_block),
                "compare" => compare(&body).unwrap_or_else(code_block),
                "line" | "combo" => line(&body).unwrap_or_else(code_block),
                "board" => board(&body).map_or_else(code_block, Block::Board),
                _ => code_block(),
            });
        } else if t.is_empty() {
            flush(&mut paragraph, &mut out);
        } else if HEADING.matches(t) {
            flush(&mut paragraph, &mut out);
            let level = t.chars().take_while(|c| *c == '#').count();
            out.push(Block::Heading(i32::try_from(level).unwrap_or(0), inline(kotlin::trim(&t[level..]))));
        } else if t == "---" || t == "***" || t == "___" {
            flush(&mut paragraph, &mut out);
            out.push(Block::Rule);
        } else if t.starts_with("> ") || t == ">" {
            flush(&mut paragraph, &mut out);
            let mut quoted: Vec<&str> = Vec::new();
            while i < lines.len() && kotlin::trim(lines[i]).starts_with('>') {
                let q = kotlin::trim(lines[i]);
                quoted.push(kotlin::trim(&q[1..]));
                i += 1;
            }
            out.push(Block::Quote(inline(&quoted.join(" "))));
            continue;
        } else if bullet(t).is_some() {
            flush(&mut paragraph, &mut out);
            let mut items: Vec<Vec<Inline>> = Vec::new();
            while i < lines.len() {
                let Some(b) = bullet(kotlin::trim(lines[i])) else { break };
                let mut item = b;
                i += 1;
                while i < lines.len()
                    && lines[i].starts_with("  ")
                    && !kotlin::is_blank(lines[i])
                    && bullet(kotlin::trim(lines[i])).is_none()
                {
                    item = format!("{item} {}", kotlin::trim(lines[i]));
                    i += 1;
                }
                items.push(inline(&item));
            }
            out.push(Block::Bullets(items));
            continue;
        } else if let Some((start, _)) = numbered(t) {
            flush(&mut paragraph, &mut out);
            let mut items: Vec<Vec<Inline>> = Vec::new();
            while i < lines.len() {
                let Some((_, n)) = numbered(kotlin::trim(lines[i])) else { break };
                let mut item = n;
                i += 1;
                while i < lines.len()
                    && lines[i].starts_with("  ")
                    && !kotlin::is_blank(lines[i])
                    && numbered(kotlin::trim(lines[i])).is_none()
                {
                    item = format!("{item} {}", kotlin::trim(lines[i]));
                    i += 1;
                }
                items.push(inline(&item));
            }
            out.push(Block::Numbered(items, start));
            continue;
        } else if t.contains('|') && i + 1 < lines.len() && is_rule(kotlin::trim(lines[i + 1])) {
            flush(&mut paragraph, &mut out);
            let header = cells(t);
            let align: Vec<Align> = split(kotlin::trim(lines[i + 1]))
                .iter()
                .map(|c| {
                    let x = kotlin::trim(c);
                    if x.starts_with(':') && x.ends_with(':') {
                        Align::Center
                    } else if x.ends_with(':') {
                        Align::Right
                    } else {
                        Align::Left
                    }
                })
                .collect();
            i += 2;
            let mut rows = Vec::new();
            while i < lines.len() && !kotlin::is_blank(lines[i]) && lines[i].contains('|') {
                rows.push(cells(kotlin::trim(lines[i])));
                i += 1;
            }
            out.push(Block::Table(header, rows, align));
            continue;
        } else {
            paragraph.push(t.to_string());
        }
        i += 1;
    }
    flush(&mut paragraph, &mut out);
    out
}

/// `isRule`: a table's rule line, with or without the outer pipes.
fn is_rule(t: &str) -> bool {
    t.contains('-') && RULE.matches(t)
}

fn cells(row: &str) -> Vec<Vec<Inline>> {
    split(row).iter().map(|c| inline(kotlin::trim(c))).collect()
}

/// A row's cells: split on `|`, but not on one inside `code` or written `\|`.
fn split(row: &str) -> Vec<String> {
    let mut r = kotlin::trim(row);
    if let Some(x) = r.strip_prefix('|') {
        r = x;
    }
    if r.ends_with('|') && !r.ends_with("\\|") {
        r = &r[..r.len() - 1];
    }
    let u = units(r);
    let mut out = Vec::new();
    let mut cell: Vec<u16> = Vec::new();
    let mut code = false;
    let mut i = 0;
    while i < u.len() {
        let c = u[i];
        if c == u16::from(b'\\') && i + 1 < u.len() && u[i + 1] == u16::from(b'|') {
            cell.push(u16::from(b'|'));
            i += 1;
        } else if c == u16::from(b'`') {
            code = !code;
            cell.push(c);
        } else if c == u16::from(b'|') && !code {
            out.push(text_of(&cell));
            cell.clear();
        } else {
            cell.push(c);
        }
        i += 1;
    }
    out.push(text_of(&cell));
    out
}

/// `ChatMarkdown.cardLines(body)`.
#[must_use]
pub fn card_lines(body: &str) -> Vec<CardLine> {
    kotlin::lines(body).into_iter().filter_map(card_line).collect()
}

/// `ChatMarkdown.cardGroups(body)`: a block's lines under their labels.
#[must_use]
pub fn card_groups(body: &str) -> Vec<CardGroup> {
    let mut out: Vec<CardGroup> = Vec::new();
    let mut label = String::new();
    let mut lines: Vec<CardLine> = Vec::new();
    let close = |out: &mut Vec<CardGroup>, label: &str, lines: &mut Vec<CardLine>| {
        if !lines.is_empty() || !label.is_empty() {
            out.push(CardGroup { label: label.to_string(), lines: std::mem::take(lines) });
        }
        lines.clear();
    };
    for raw in kotlin::lines(body) {
        let t = kotlin::trim(raw);
        if let Some(h) = GROUP_HEADING.find(t) {
            close(&mut out, &label, &mut lines);
            label = kotlin::trim(h.group(1)).to_string();
        } else if let Some(c) = GROUP_COLON.find(t).filter(|_| !t.starts_with("[[")) {
            close(&mut out, &label, &mut lines);
            label = kotlin::trim(c.group(1)).to_string();
            if !kotlin::is_blank(c.group(3)) {
                lines.extend(list(c.group(3)));
            }
        } else if let Some(l) = card_line(raw) {
            lines.push(l);
        }
    }
    close(&mut out, &label, &mut lines);
    out
}

fn list(text: &str) -> Vec<CardLine> {
    text.split([',', ';']).filter_map(card_line).collect()
}

fn card_line(raw: &str) -> Option<CardLine> {
    let mut t = kotlin::trim(raw);
    for p in ["- ", "* ", "+ "] {
        if let Some(x) = t.strip_prefix(p) {
            t = x;
        }
    }
    let t = kotlin::trim(t);
    if t.is_empty() || t == "-" || kotlin::equals_ignore_case(t, "none") || kotlin::equals_ignore_case(t, "empty") {
        return None;
    }
    let (count, name) = if let Some(m) = LEAD.find(t) {
        (kotlin::to_int(m.group(1)).unwrap_or(1), m.group(2).to_string())
    } else if let Some(m) = TAIL.find(t) {
        (kotlin::to_int(m.group(2)).unwrap_or(1), m.group(1).to_string())
    } else {
        (1, t.to_string())
    };
    let n = kotlin::trim(&name);
    let n = n.strip_prefix("[[").unwrap_or(n);
    let n = kotlin::trim(n.strip_suffix("]]").unwrap_or(n));
    (!n.is_empty()).then(|| CardLine { count: count.clamp(1, 3), name: n.to_string() })
}

/// `key(label)`: a label lowercased, its letters alone.
fn key(label: &str) -> String {
    let low = kotlin::lowercase(label);
    let kept: Vec<u16> = units(&low).into_iter().filter(|u| kotlin::is_letter_code_point(u32::from(*u))).collect();
    text_of(&kept)
}

/// `ChatMarkdown.deck(body)`: its sections in the order Main, Extra, Side.
#[must_use]
pub fn deck(body: &str) -> Option<Block> {
    let groups: Vec<CardGroup> = card_groups(body).into_iter().filter(|g| !g.lines.is_empty()).collect();
    if groups.is_empty() {
        return None;
    }
    let rank = |g: &CardGroup| {
        let k = key(&g.label);
        if k.starts_with("main") || k.is_empty() {
            0
        } else if k.starts_with("extra") {
            1
        } else if k.starts_with("side") {
            2
        } else {
            3
        }
    };
    let mut named: Vec<CardGroup> = groups
        .into_iter()
        .map(|g| if g.label.is_empty() { CardGroup { label: "Main".to_string(), ..g } } else { g })
        .collect();
    named.sort_by_key(|g| rank(g));
    Some(Block::Deck(named))
}

/// `ChatMarkdown.compare(body)`: `Out:`/`In:`, `-`/`+` lines, or `Before:`/`After:`; the first two groups otherwise.
#[must_use]
pub fn compare(body: &str) -> Option<Block> {
    let signed: Vec<&str> = kotlin::lines(body)
        .into_iter()
        .map(kotlin::trim)
        .filter(|l| l.starts_with('+') || (l.starts_with('-') && !l.starts_with("- ")) || l.starts_with('\u{2212}'))
        .collect();
    let all = card_groups(body);
    if !signed.is_empty() && all.iter().all(|g| g.label.is_empty()) {
        let drop1 = |l: &str| l.chars().skip(1).collect::<String>();
        let out: Vec<CardLine> = signed
            .iter()
            .filter(|l| l.starts_with('-') || l.starts_with('\u{2212}'))
            .filter_map(|l| card_line(&drop1(l)))
            .collect();
        let into: Vec<CardLine> =
            signed.iter().filter(|l| l.starts_with('+')).filter_map(|l| card_line(&drop1(l))).collect();
        return (!out.is_empty() || !into.is_empty()).then(|| {
            Block::Compare(
                CardGroup { label: "Out".to_string(), lines: out },
                CardGroup { label: "In".to_string(), lines: into },
            )
        });
    }
    let groups: Vec<CardGroup> = all.into_iter().filter(|g| !g.label.is_empty()).collect();
    if groups.is_empty() {
        return None;
    }
    let starts = |g: &CardGroup, words: &[&str]| {
        let k = key(&g.label);
        words.iter().any(|w| k.starts_with(w))
    };
    let out_at = groups.iter().position(|g| starts(g, &["out", "remove", "cut", "before"])).unwrap_or(0);
    let into = groups
        .iter()
        .enumerate()
        .find(|(i, g)| *i != out_at && starts(g, &["in", "add", "after"]))
        .or_else(|| groups.iter().enumerate().find(|(i, _)| *i != out_at))
        .map_or_else(|| CardGroup { label: "In".to_string(), lines: Vec::new() }, |(_, g)| g.clone());
    Some(Block::Compare(groups[out_at].clone(), into))
}

/// `ChatMarkdown.line(body)`: numbered or bulleted steps, each naming the card it turns on first.
#[must_use]
pub fn line(body: &str) -> Option<Block> {
    let mut steps = Vec::new();
    for raw in kotlin::lines(body) {
        let replaced = STEP_MARK.replace(kotlin::trim(raw), "");
        let t = kotlin::trim(&replaced);
        if t.is_empty() {
            continue;
        }
        let first = CARD.find(t);
        let card_at = first.as_ref().map(|f| f.units(t)).filter(|(start, _)| *start <= 2);
        let card = card_at.and(first.as_ref()).map(|f| kotlin::trim(f.group(1)).to_string());
        let rest = match (card_at, &card) {
            (Some((a, b)), Some(_)) => {
                let u = units(t);
                let mut kept = u[..a].to_vec();
                kept.extend_from_slice(&u[b..]);
                let cut = text_of(&kept);
                let stripped = cut.trim_start_matches([' ', ':', '\u{2014}', '\u{2013}', '-', ',', '\u{2192}']);
                kotlin::trim(stripped).to_string()
            }
            _ => t.to_string(),
        };
        steps.push(Step { card, action: inline(&rest) });
    }
    (!steps.is_empty()).then_some(Block::Line(steps))
}

/// `ChatMarkdown.board(body)`: the zones' lines of comma-separated cards.
#[must_use]
pub fn board(body: &str) -> Option<ChatBoard> {
    let mut zones: Vec<(&'static str, Vec<String>)> = Vec::new();
    for raw in kotlin::lines(body) {
        let row = kotlin::trim(raw);
        let line = kotlin::trim(row.strip_prefix("- ").unwrap_or(row));
        let Some(colon) = line.find(':').filter(|at| *at > 0) else { continue };
        let name = key(&line[..colon]);
        let cards: Vec<String> = line[colon + 1..].split([',', ';']).map(|c| kotlin::trim(c).to_string()).collect();
        let zone = if name.starts_with("extramonster") || name == "emz" || name.starts_with("extrazone") {
            "emz"
        } else if name.starts_with("monster") || name == "mmz" || name.starts_with("mainmonster") {
            "monsters"
        } else if name.starts_with("spell")
            || name.starts_with("st")
            || name.starts_with("backrow")
            || name.starts_with("trap")
        {
            "spells"
        } else if name.starts_with("field") {
            "field"
        } else if name.starts_with("hand") {
            "hand"
        } else if name == "gy" || name.starts_with("grave") {
            "gy"
        } else if name.starts_with("banish") || name.starts_with("removed") {
            "banished"
        } else {
            continue;
        };
        match zones.iter_mut().find(|(z, _)| *z == zone) {
            Some((_, v)) => *v = cards,
            None => zones.push((zone, cards)),
        }
    }
    if zones.is_empty() {
        return None;
    }
    let get = |zone: &str| zones.iter().find(|(z, _)| *z == zone).map(|(_, v)| v.clone());
    let slot = |s: &str| -> Option<Slot> {
        let set = SET.contains_match_in(s);
        let removed = SET.replace(s, "");
        let n = kotlin::trim(&removed);
        let n = n.strip_prefix("[[").unwrap_or(n);
        let n = kotlin::trim(n.strip_suffix("]]").unwrap_or(n));
        let empty = n.is_empty() || n == "-" || n == "\u{2014}" || kotlin::equals_ignore_case(n, "empty");
        (!empty).then(|| Slot { name: n.to_string(), set })
    };
    let row = |zone: &str, n: usize| -> Vec<Option<Slot>> {
        let mut given: Vec<Option<Slot>> = get(zone).unwrap_or_default().iter().map(|s| slot(s)).take(n).collect();
        given.resize(n, None);
        given
    };
    let pile =
        |zone: &str| -> Vec<CardLine> { get(zone).unwrap_or_default().iter().filter_map(|s| card_line(s)).collect() };
    let b = ChatBoard {
        monsters: row("monsters", 5),
        extra_monsters: row("emz", 2),
        spells: row("spells", 5),
        field: get("field").and_then(|v| v.iter().find_map(|s| slot(s))),
        hand: pile("hand"),
        graveyard: pile("gy"),
        banished: pile("banished"),
    };
    (!b.is_empty()).then_some(b)
}

/// `lastIndexOf` in UTF-16 units.
fn last_index_of(t: &[u16], what: &[u16]) -> Option<usize> {
    (0..=t.len().checked_sub(what.len())?).rev().find(|i| t[*i..*i + what.len()] == *what)
}

/// `indexOf(what, from)` in UTF-16 units.
fn index_of(t: &[u16], what: &[u16], from: usize) -> Option<usize> {
    (from..=t.len().checked_sub(what.len())?).find(|i| t[*i..*i + what.len()] == *what)
}

/// `ChatMarkdown.settled(text)`: the part of a reply still arriving that is safe to draw.
#[must_use]
pub fn settled(text: &str) -> String {
    let joined = text.replace("\r\n", "\n");
    let mut lines: Vec<String> = joined.split('\n').map(str::to_string).collect();
    let mut end = lines.len();
    while end > 0 && kotlin::trim(&lines[end - 1]).starts_with('|') {
        end -= 1;
    }
    let fence = lines[..end].iter().filter(|l| kotlin::trim(l).starts_with("```")).count() % 2 == 1;
    if !fence && end < lines.len() && !lines[end..].iter().any(|l| is_rule(kotlin::trim(l))) {
        lines.truncate(end);
    }
    if fence || lines.is_empty() {
        return lines.join("\n");
    }
    let mut last = units(&lines.pop().unwrap_or_default());
    let open = units("[[");
    if let Some(at) = last_index_of(&last, &open)
        && index_of(&last, &units("]]"), at + open.len()).is_none()
    {
        last.truncate(at);
    }
    if BOLD.find_all(&text_of(&last)).len() % 2 == 1
        && let Some(at) = last_index_of(&last, &units("**"))
    {
        last.truncate(at);
    }
    let tick = u16::from(b'`');
    if last.iter().filter(|u| **u == tick).count() % 2 == 1
        && let Some(at) = last.iter().rposition(|u| *u == tick)
    {
        last.truncate(at);
    }
    lines.push(text_of(&last));
    lines.join("\n")
}

fn bullet(t: &str) -> Option<String> {
    ((t.starts_with("- ") || t.starts_with("* ") || t.starts_with("\u{2022} ")) && kotlin::length(t) > 2).then(|| {
        let rest: String = t.chars().skip(2).collect();
        kotlin::trim(&rest).to_string()
    })
}

fn numbered(t: &str) -> Option<(i32, String)> {
    let m = NUMBERED.find(t)?;
    Some((kotlin::to_int(m.group(1)).unwrap_or(0), m.group(2).to_string()))
}

/// `ChatMarkdown.inline(text)`: inline marks, `[[card]]`, `**bold**`, `*italic*`/`_italic_` and `` `code` ``.
#[must_use]
pub fn inline(text: &str) -> Vec<Inline> {
    let t = units(text);
    let mut out: Vec<Inline> = Vec::new();
    let mut plain: Vec<u16> = Vec::new();
    let starts = |i: usize, w: &str| {
        let w = units(w);
        t.get(i..i + w.len()) == Some(w.as_slice())
    };
    // A mark that closes nowhere after one place closes nowhere after a later one: it is not looked for again.
    let mut none: Vec<Vec<u16>> = Vec::new();
    let mut close = |from: usize, marker: &[u16]| {
        if none.iter().any(|m| m == marker) {
            return None;
        }
        let at = index_of(&t, marker, from);
        if at.is_none() {
            none.push(marker.to_vec());
        }
        at
    };
    let mut i = 0usize;
    while i < t.len() {
        let c = t[i];
        let star = u16::from(b'*');
        let under = u16::from(b'_');
        let mark: Option<(Inline, usize)> = if starts(i, "[[") {
            close(i + 2, &units("]]"))
                .map(|end| (Inline::Card(kotlin::trim(&text_of(&t[i + 2..end])).to_string()), end + 2))
        } else if starts(i, "**") {
            close(i + 2, &units("**")).map(|end| (Inline::Bold(text_of(&t[i + 2..end])), end + 2))
        } else if c == u16::from(b'`') {
            close(i + 1, &units("`")).map(|end| (Inline::Code(text_of(&t[i + 1..end])), end + 1))
        } else if (c == star || c == under)
            && t.len() - i > 1
            && !kotlin::is_whitespace(t[i + 1])
            && (i == 0 || !kotlin::is_letter_or_digit(t[i - 1]))
        {
            close(i + 1, &[c])
                .filter(|end| *end > i + 1 && !kotlin::is_whitespace(t[end - 1]))
                .map(|end| (Inline::Italic(text_of(&t[i + 1..end])), end + 1))
        } else {
            None
        };
        match mark {
            Some((m, next)) if !matches!(&m, Inline::Card(n) if n.is_empty()) => {
                if !plain.is_empty() {
                    out.push(Inline::Text(text_of(&plain)));
                    plain.clear();
                }
                out.push(m);
                i = next;
            }
            _ => {
                plain.push(c);
                i += 1;
            }
        }
    }
    if !plain.is_empty() {
        out.push(Inline::Text(text_of(&plain)));
    }
    out
}

/// `ChatMarkdown.cards(text)`: the card names a reply mentions, in order, once each.
#[must_use]
pub fn cards(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in CARD.find_all(text) {
        let n = kotlin::trim(m.group(1)).to_string();
        if !n.is_empty() && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// `ChatMarkdown.plain(text)`: a reply as plain words, marks and card brackets gone.
#[must_use]
pub fn plain(text: &str) -> String {
    CARD.replace(text, "$1").replace("**", "").replace('`', "")
}
