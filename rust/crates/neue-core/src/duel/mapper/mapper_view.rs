//! `core/duel/mapper/MapperView.kt`: what Gameplay Mapper's page shows at a moment, the moment, how dense the library is
//! drawn, what it is ordered by, what each board leads with, its sections and what a board trades against the first.
//! Pure: nothing here ranks a board by itself.
//!
//! Parity lane: `mapper-view`.

use std::cmp::Ordering;

use crate::duel::effects::goldfish::words;
use crate::duel::search::regret::jcompare;

use super::board_library::BoardEntry;
use super::board_query::{self, BoardPreset, Ranked};
use super::board_read::{BoardTraits, HEADS, THROUGH};
use super::map_line::MapLine;
use super::mapper_words;

/// `Moment`: where the person is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Moment {
    NoDeck,
    Loading,
    Unreadable,
    FirstRun,
    Uncounted,
    Ready,
}

/// `moment(hasDeck, loaded, unreadable, boards, counted)`.
#[allow(clippy::fn_params_excessive_bools)] // Kotlin's signature: the page's five facts as they stand.
#[must_use]
pub fn moment(has_deck: bool, loaded: bool, unreadable: bool, boards: i32, counted: bool) -> Moment {
    if !has_deck {
        Moment::NoDeck
    } else if !loaded {
        Moment::Loading
    } else if unreadable {
        Moment::Unreadable
    } else if boards == 0 {
        Moment::FirstRun
    } else if !counted {
        Moment::Uncounted
    } else {
        Moment::Ready
    }
}

/// `Density`: how much of each board is drawn, densest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Density {
    Overview,
    Rows,
    Cards,
}

impl Density {
    const ENTRIES: [Self; 3] = [Self::Overview, Self::Rows, Self::Cards];

    fn ordinal(self) -> usize {
        Self::ENTRIES.iter().position(|d| *d == self).expect("an entry")
    }

    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Rows => "Rows",
            Self::Cards => "Cards",
        }
    }

    /// `denser()`.
    #[must_use]
    pub fn denser(self) -> Self {
        Self::ENTRIES[self.ordinal().saturating_sub(1)]
    }

    /// `looser()`.
    #[must_use]
    pub fn looser(self) -> Self {
        Self::ENTRIES[(self.ordinal() + 1).min(Self::ENTRIES.len() - 1)]
    }
}

/// `AUTO_OVERVIEW`.
pub const AUTO_OVERVIEW: i32 = 40;

/// `autoDensity(boards, phone)`.
#[must_use]
pub fn auto_density(boards: i32, phone: bool) -> Density {
    if boards > (if phone { 40 } else { AUTO_OVERVIEW }) { Density::Overview } else { Density::Cards }
}

/// `Order`: what the library is ordered by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Order {
    Asked,
    Often,
    Shortest,
}

impl Order {
    /// `entries`.
    pub const ENTRIES: [Self; 3] = [Self::Asked, Self::Often, Self::Shortest];

    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Asked => "What you asked",
            Self::Often => "Most often",
            Self::Shortest => "Shortest line",
        }
    }

    /// `help`.
    #[must_use]
    pub fn help(self) -> &'static str {
        match self {
            Self::Asked => "By your weights: the boards with more of what you asked for first",
            Self::Often => "By the share of dealt hands that make at least this much",
            Self::Shortest => "By the fewest moves to the board, then fewest starting cards",
        }
    }
}

/// `moves(l)`: moves a line takes, passes and resolutions not counted.
#[must_use]
pub fn moves(l: &MapLine) -> i32 {
    i32::try_from(l.steps.iter().filter(|s| s.kind != "x" && s.kind != "r").count()).expect("a line")
}

/// `shortest(e)`: the shortest line's moves.
#[must_use]
pub fn shortest(e: &BoardEntry) -> Option<i32> {
    e.lines.iter().map(moves).min()
}

/// `order(ranked, order, share)`: `ranked` in `order`, ties keeping the weights' order.
#[must_use]
pub fn order(ranked: &[Ranked], order: Order, share: &dyn Fn(&BoardEntry) -> Option<f64>) -> Vec<Ranked> {
    let mut out = ranked.to_vec();
    match order {
        Order::Asked => {}
        Order::Often => {
            out.sort_by(|a, b| jcompare(-share(&a.entry).unwrap_or(-1.0), -share(&b.entry).unwrap_or(-1.0)));
        }
        Order::Shortest => {
            let fewest = |e: &BoardEntry| {
                e.lines.iter().map(|l| i32::try_from(l.deal.hand.len()).expect("a hand")).min().unwrap_or(i32::MAX)
            };
            out.sort_by(|a, b| {
                shortest(&a.entry)
                    .unwrap_or(i32::MAX)
                    .cmp(&shortest(&b.entry).unwrap_or(i32::MAX))
                    .then(fewest(&a.entry).cmp(&fewest(&b.entry)))
            });
        }
    }
    out
}

/// `Lead`: one number a board leads with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lead {
    /// `head`.
    pub head: String,
    /// `value`.
    pub value: i32,
    /// `asked`.
    pub asked: bool,
}

fn head_order(head: &str) -> i32 {
    HEADS.iter().position(|h| *h == head).map_or(i32::MAX, |i| i32::try_from(i).expect("a head"))
}

/// `leads(t, weights, most)`: the traits weighted, heaviest first, then the plainly better ones it has.
#[must_use]
pub fn leads(t: &BoardTraits, weights: &[(String, f64)], most: usize) -> Vec<Lead> {
    let mut asked: Vec<&(String, f64)> = weights.iter().filter(|(_, w)| *w != 0.0 && w.is_finite()).collect();
    asked.sort_by(|a, b| jcompare(-a.1.abs(), -b.1.abs()).then(head_order(&a.0).cmp(&head_order(&b.0))));
    let mut out: Vec<Lead> = Vec::new();
    for (h, _) in asked {
        if let Some(v) = t.get(h)
            && out.len() < most
        {
            out.push(Lead { head: h.clone(), value: crate::layout::double_to_int(v), asked: true });
        }
    }
    for h in board_query::plainly_better(&[]) {
        if out.len() < most
            && !out.iter().any(|l| l.head == h)
            && let Some(v) = t.get(&h).map(crate::layout::double_to_int).filter(|v| *v > 0)
        {
            out.push(Lead { head: h, value: v, asked: false });
        }
    }
    if out.is_empty() {
        out.push(Lead { head: "interruptions".to_string(), value: t.interruptions, asked: false });
    }
    out
}

/// `rest(t, leads, name)`: the rest of what a board measures, zeros left out.
#[must_use]
pub fn rest(t: &BoardTraits, leads: &[Lead], name: Option<&dyn Fn(i32) -> String>) -> String {
    t.heads()
        .iter()
        .filter(|h| !leads.iter().any(|l| l.head == **h))
        .filter_map(|h| t.get(h).map(crate::layout::double_to_int).filter(|v| *v > 0).map(|v| unit(h, v, name)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `unit(head, n, name)`: "1 interruption", "3 kept in hand".
#[must_use]
pub fn unit(head: &str, n: i32, name: Option<&dyn Fn(i32) -> String>) -> String {
    format!("{n} {}", label(head, n, name))
}

/// `label(head, n, name)`: the words beside a number of `head`.
#[must_use]
pub fn label(head: &str, n: i32, name: Option<&dyn Fn(i32) -> String>) -> String {
    let one = n == 1;
    match head {
        "interruptions" => if one { "interruption" } else { "interruptions" }.to_string(),
        "negates" => if one { "negate" } else { "negates" }.to_string(),
        "removal" => "removal".to_string(),
        "bodies" => if one { "body" } else { "bodies" }.to_string(),
        "set" => "set".to_string(),
        "hand" => "kept in hand".to_string(),
        "gy" => "in the GY".to_string(),
        "banished" => "banished".to_string(),
        "handInterruptions" => if one { "hand trap kept" } else { "hand traps kept" }.to_string(),
        _ => match head.strip_prefix(THROUGH) {
            Some(k) => format!("kept through {}", mapper_words::through(k, name)),
            None => head.to_string(),
        },
    }
}

/// `Section`: a run of boards under one heading.
#[derive(Debug, Clone)]
pub struct Section {
    /// `title`.
    pub title: String,
    /// `boards`.
    pub boards: Vec<Ranked>,
}

/// `sections(boards, order, weights, coarse, share)`: the ordered library cut into consecutive sections; one section
/// is not cut at all.
#[must_use]
pub fn sections(
    boards: &[Ranked],
    order: Order,
    weights: &[(String, f64)],
    coarse: bool,
    share: &dyn Fn(&BoardEntry) -> Option<f64>,
) -> Vec<Section> {
    if boards.is_empty() {
        return Vec::new();
    }
    let key = |r: &Ranked| -> String {
        match order {
            Order::Asked => {
                let all = leads(&r.entry.traits, weights, 3);
                let mut l: Vec<Lead> = all.iter().filter(|x| x.asked).cloned().collect();
                if l.is_empty() {
                    l = all.into_iter().take(1).collect();
                }
                if coarse {
                    l.truncate(1);
                }
                l.iter().map(|x| unit(&x.head, x.value, None)).collect::<Vec<_>>().join(" \u{b7} ")
            }
            Order::Often => often(share(&r.entry)).to_string(),
            Order::Shortest => length(shortest(&r.entry)).to_string(),
        }
    };
    let mut out: Vec<Section> = Vec::new();
    let mut title = key(&boards[0]);
    let mut run: Vec<Ranked> = Vec::new();
    for r in boards {
        let k = key(r);
        if k != title && !run.is_empty() {
            out.push(Section { title: title.clone(), boards: std::mem::take(&mut run) });
        }
        title = k;
        run.push(r.clone());
    }
    out.push(Section { title, boards: run });
    if out.len() == 1 {
        return vec![Section { title: String::new(), boards: out.remove(0).boards }];
    }
    out
}

/// `often(share)`: how often, in a reader's words.
#[must_use]
pub fn often(share: Option<f64>) -> &'static str {
    match share {
        None => "Not counted yet",
        Some(s) if s >= 0.5 => "In most hands \u{b7} 50 % or more",
        Some(s) if s >= 0.2 => "Often \u{b7} 20 to 50 %",
        Some(s) if s >= 0.05 => "Sometimes \u{b7} 5 to 20 %",
        Some(s) if s > 0.0 => "Rarely \u{b7} under 5 %",
        Some(_) => "Not seen in the dealt hands",
    }
}

fn length(moves: Option<i32>) -> &'static str {
    match moves {
        None => "No line on the deck as it is",
        Some(m) if m <= 3 => "Up to 3 moves",
        Some(m) if m <= 6 => "4 to 6 moves",
        Some(m) if m <= 10 => "7 to 10 moves",
        Some(_) => "11 moves or more",
    }
}

const COUNTABLE: [&str; 8] =
    ["interruptions", "negates", "bodies", "handInterruptions", "hand", "set", "gy", "banished"];

/// `versus(board, top, weights)`: what `board` trades against the first board on screen, the weighted traits first.
#[must_use]
pub fn versus(board: &BoardTraits, top: &BoardTraits, weights: &[(String, f64)]) -> Vec<String> {
    let weight = |h: &str| weights.iter().rev().find(|(k, _)| k == h).map_or(0.0, |(_, w)| *w);
    let mut heads = board.heads();
    heads.sort_by(|a, b| {
        i32::from(weight(a) == 0.0).cmp(&i32::from(weight(b) == 0.0)).then(head_order(a).cmp(&head_order(b)))
    });
    heads
        .iter()
        .filter_map(|h| {
            let d = crate::layout::double_to_int(board.get(h).unwrap_or(0.0) - top.get(h).unwrap_or(0.0));
            match d.cmp(&0) {
                Ordering::Greater => Some(format!("{d} more {}", label(h, d, None))),
                Ordering::Less => Some(format!(
                    "{} {} {}",
                    -d,
                    if COUNTABLE.contains(&h.as_str()) { "fewer" } else { "less" },
                    label(h, -d, None)
                )),
                Ordering::Equal => None,
            }
        })
        .collect()
}

/// `pct(share)`: "28 %", one decimal under ten.
#[must_use]
pub fn pct(share: f64) -> String {
    let p = share * 100.0;
    if p >= 10.0 || p == 0.0 {
        format!("{} %", crate::layout::double_to_int(kotlin_round(p)))
    } else {
        words::pct(share)
    }
}

/// `kotlin.math.round`: to the nearest, halves to even.
fn kotlin_round(x: f64) -> f64 {
    x.round_ties_even()
}

/// `ASKS`: the questions the library answers in one press, the first the default preset.
#[must_use]
pub fn asks() -> Vec<BoardPreset> {
    let w = |pairs: &[(&str, f64)]| pairs.iter().map(|(h, x)| ((*h).to_string(), *x)).collect::<Vec<_>>();
    let ask = |id: &str, name: &str, weights: Vec<(String, f64)>| BoardPreset {
        id: id.to_string(),
        name: name.to_string(),
        weights: crate::kotlinx::Map(weights),
        ..BoardPreset::default()
    };
    vec![
        BoardPreset { name: "Most interruptions".to_string(), ..BoardPreset::default_preset() },
        ask("ask:negates", "Most negates", w(&[("negates", 2.0), ("interruptions", 1.0)])),
        ask("ask:spare", "Cards to spare", w(&[("interruptions", 1.0), ("hand", 1.0)])),
        ask("ask:handtraps", "Hand traps kept", w(&[("interruptions", 1.0), ("handInterruptions", 1.0)])),
        ask("ask:bodies", "Most bodies", w(&[("bodies", 1.0), ("interruptions", 0.5)])),
    ]
}

/// `askOf(weights)`: the ask `weights` are, or none when the person has moved them. Kotlin compares the maps as maps,
/// whatever their order.
#[must_use]
pub fn ask_of(weights: &[(String, f64)]) -> Option<BoardPreset> {
    let w: Vec<&(String, f64)> = weights.iter().filter(|(_, x)| *x != 0.0).collect();
    let same = |a: &[(String, f64)]| {
        a.len() == w.len() && a.iter().all(|(h, x)| w.iter().any(|(k, y)| k == h && same_double(*x, *y)))
    };
    asks().into_iter().find(|p| same(&p.weights.0))
}

/// `Double.equals`: by bits, NaN equal to itself.
fn same_double(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
}
