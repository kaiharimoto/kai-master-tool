//! `core/ai/swarm/rate/Parts.kt`: the parts of a deck and its field the swarm rates and works on, derived from the deck and
//! the web at each cycle, each weighing how much the event turns on it.
//!
//! Parity lane: `swarm-rate`.

use crate::ai::round_to_int;

/// `Part`.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Its id.
    pub id: String,
    /// One of [`KINDS`].
    pub kind: String,
    /// What it is about.
    pub target: String,
    /// How much the event turns on it.
    pub weight: f64,
    /// In words.
    pub words: String,
}

/// `Parts.PLAN`.
pub const PLAN: &str = "plan";
/// `Parts.LINES`.
pub const LINES: &str = "lines";
/// `Parts.DECISIONS`.
pub const DECISIONS: &str = "decisions";
/// `Parts.FIELD`.
pub const FIELD: &str = "field";
/// `Parts.MATCHUP`.
pub const MATCHUP: &str = "matchup";
/// `Parts.SIDING`.
pub const SIDING: &str = "siding";
/// `Parts.RULINGS`.
pub const RULINGS: &str = "rulings";
/// `Parts.GUIDE`.
pub const GUIDE: &str = "guide";
/// `Parts.KINDS`.
pub const KINDS: &[&str] = &[PLAN, LINES, DECISIONS, FIELD, MATCHUP, SIDING, RULINGS, GUIDE];

/// `Parts.WebDeck`: one deck of the web.
#[derive(Debug, Clone, PartialEq)]
pub struct WebDeck {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its share of the field, 0 to 1.
    pub share: f64,
    /// Whether it is the person's own.
    pub mine: bool,
}

/// `Parts.Starter`: a starter family, with the share of hands that open it.
#[derive(Debug, Clone, PartialEq)]
pub struct Starter {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The share of hands.
    pub share: f64,
}

/// `Parts.Inputs`: what the parts are derived from.
#[derive(Debug, Clone, PartialEq)]
pub struct Inputs {
    /// The deck.
    pub deck: String,
    /// The web.
    pub web: Vec<WebDeck>,
    /// The starter families.
    pub starters: Vec<Starter>,
    /// Decision kinds, each with how often it comes up a game.
    pub decisions: Vec<(String, f64)>,
    /// The share of a match's games played after siding.
    pub post_side: f64,
    /// The share of matchups the deck's rulings touch.
    pub rulings_share: f64,
    /// The book's chapters, each with the part it teaches.
    pub chapters: Vec<(String, String)>,
}

impl Inputs {
    /// `Inputs(deck)`.
    #[must_use]
    pub fn new(deck: &str) -> Self {
        Self {
            deck: deck.to_string(),
            web: Vec::new(),
            starters: Vec::new(),
            decisions: Vec::new(),
            post_side: 0.6,
            rulings_share: 0.0,
            chapters: Vec::new(),
        }
    }
}

fn part(id: String, kind: &str, target: &str, weight: f64, words: String) -> Part {
    Part { id, kind: kind.to_string(), target: target.to_string(), weight, words }
}

/// `associateBy { it.id }`: each id once where it was first, with the last part of that id.
fn by_id(parts: &[Part]) -> Vec<&Part> {
    let mut out: Vec<&Part> = Vec::new();
    for p in parts {
        match out.iter_mut().find(|was| was.id == p.id) {
            Some(was) => *was = p,
            None => out.push(p),
        }
    }
    out
}

/// `Parts.derive(i)`.
#[must_use]
pub fn derive(i: &Inputs) -> Vec<Part> {
    let mut out = vec![part(PLAN.into(), PLAN, &i.deck, 1.0, "the game plan and its openers".into())];
    for s in i.starters.iter().filter(|s| s.share > 0.0) {
        out.push(part(format!("{LINES}:{}", s.id), LINES, &s.id, s.share, format!("opening with {}", s.name)));
    }
    if i.starters.is_empty() {
        out.push(part(LINES.into(), LINES, &i.deck, 1.0, "the deck's lines".into()));
    }
    for (kind, per) in i.decisions.iter().filter(|(_, per)| *per > 0.0) {
        out.push(part(format!("{DECISIONS}:{kind}"), DECISIONS, kind, per.min(1.0), format!("deciding {kind}")));
    }
    if i.decisions.is_empty() {
        out.push(part(DECISIONS.into(), DECISIONS, &i.deck, 0.5, "the deck's key decisions".into()));
    }
    for d in i.web.iter().filter(|d| !d.mine && d.share > 0.0) {
        out.push(part(format!("{FIELD}:{}", d.id), FIELD, &d.id, d.share, format!("how {} plays", d.name)));
        out.push(part(
            format!("{MATCHUP}:{}", d.id),
            MATCHUP,
            &d.id,
            d.share,
            format!("the matchup against {}", d.name),
        ));
        let after = d.share * i.post_side;
        out.push(part(format!("{SIDING}:{}", d.id), SIDING, &d.id, after, format!("siding against {}", d.name)));
    }
    if i.rulings_share > 0.0 {
        out.push(part(RULINGS.into(), RULINGS, &i.deck, i.rulings_share, "rulings against the field".into()));
    }
    let weights: Vec<f64> = {
        let known = by_id(&out);
        let weight = |teaches: &String| known.iter().find(|p| p.id == *teaches).map_or(0.5, |p| p.weight);
        i.chapters.iter().map(|(_, teaches)| weight(teaches)).collect()
    };
    for ((chapter, _), weight) in i.chapters.iter().zip(weights) {
        let words = format!("the guide's chapter {chapter}");
        out.push(part(format!("{GUIDE}:{chapter}"), GUIDE, chapter, weight, words));
    }
    out
}

fn pct(x: f64) -> String {
    format!("{} %", round_to_int(x * 100.0))
}

/// `Parts.changes(before, after)`: what changed between two cycles, in words: parts added, gone, and weights that moved.
#[must_use]
pub fn changes(before: &[Part], after: &[Part]) -> Vec<String> {
    let (b, a) = (by_id(before), by_id(after));
    let of = |parts: &[&Part], id: &str| parts.iter().find(|p| p.id == id).map(|p| p.weight);
    let mut out: Vec<String> =
        a.iter().filter(|p| of(&b, &p.id).is_none()).map(|p| format!("new part: {}", p.words)).collect();
    out.extend(b.iter().filter(|p| of(&a, &p.id).is_none()).map(|p| format!("gone: {}", p.words)));
    out.extend(a.iter().filter_map(|p| {
        let was = of(&b, &p.id)?;
        ((p.weight - was).abs() >= 0.02).then(|| format!("{}: weight {} → {}", p.words, pct(was), pct(p.weight)))
    }));
    out
}
