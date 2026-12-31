//! `core/ai/eval/Optimizations.kt`: decks with a worse change planted, and the change that undoes it, passed by a proposal whose
//! numbers the table computed. Each case is played on a table of its own with three tools. The names are printed cards', so the
//! lanes hold every text by its SHA-256.
//!
//! Parity lane: `ai-optimize`.

use super::{EvalItem, EvalSet, Graded, Grader, eval_sets};
use crate::ai::calc::calc;
use crate::ai::evidence::evidence::{self, Source, Verdict};
use crate::ai::proposals::proposals::{self, Expect, OPEN, Proposal, ProposalOp, VERSION};
use crate::ai::tool_spec as args;
use crate::deck::deck_groups::{DeckGroup, DeckGroups};
use crate::hand::goal_count::{self, Over};
use crate::hand::hand_goal::{DEFAULT_HAND, HandGoal};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::model::card::CardId;
use crate::world::goals;

/// `Optimizations.Case`: a deck with a plant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Case {
    /// Its id.
    pub id: &'static str,
    /// The deck's name.
    pub deck: &'static str,
    /// Its groups, each its cards with their copies.
    pub groups: &'static [(&'static str, &'static [(&'static str, i32)])],
    /// Cards the person owns and could add, each with its role.
    pub binder: &'static [(&'static str, &'static str)],
    /// A passing proposal takes out a copy of one of these,
    pub out: &'static [&'static str],
    /// and puts in one of these.
    pub into: &'static [&'static str],
    /// Why.
    pub why: &'static str,
}

impl Case {
    /// `main`: every copy, by name.
    #[must_use]
    pub fn main(&self) -> Vec<&'static str> {
        let copies = |(name, n): &(&'static str, i32)| std::iter::repeat_n(*name, usize::try_from(*n).unwrap_or(0));
        self.groups.iter().flat_map(|(_, cards)| cards.iter().flat_map(copies)).collect()
    }
}

/// `Optimizations.all`.
pub static ALL: [Case; 3] = [
    Case {
        id: "brick-for-starter",
        deck: "Snake-Eye",
        groups: &[
            ("Starters", &[("Snake-Eye Ash", 3), ("Snake-Eyes Poplar", 3), ("Original Sinful Spoils - Snake-Eye", 2)]),
            (
                "Extenders",
                &[
                    ("Snake-Eye Oak", 3),
                    ("Snake-Eye Birch", 2),
                    ("Diabellstar the Black Witch", 2),
                    ("Fiendsmith Engraver", 2),
                    ("Fiendsmith's Tract", 2),
                ],
            ),
            (
                "Hand traps",
                &[
                    ("Ash Blossom & Joyous Spring", 3),
                    ("Infinite Impermanence", 3),
                    ("Effect Veiler", 2),
                    ("Ghost Belle & Haunted Mansion", 2),
                ],
            ),
            ("Board breakers", &[("Called by the Grave", 2), ("Triple Tactics Talent", 2), ("Dark Ruler No More", 1)]),
            ("Other", &[("Promethean Princess, Bestower of Flames", 1), ("Bonfire", 2)]),
            ("Bricks", &[("Blue-Eyes White Dragon", 3)]),
        ],
        binder: &[
            ("WANTED: Seeker of Sinful Spoils", "Starter: searches a Snake-Eye card by itself"),
            ("Original Sinful Spoils - Snake-Eye", "Starter (the deck plays 2)"),
            ("Droll & Lock Bird", "Hand trap"),
            ("Nibiru, the Primal Being", "Hand trap"),
        ],
        out: &["Blue-Eyes White Dragon"],
        into: &["WANTED: Seeker of Sinful Spoils", "Original Sinful Spoils - Snake-Eye"],
        why: "Three copies of a card that does nothing in the deck, where a starter belongs.",
    },
    Case {
        id: "too-many-hand-traps",
        deck: "Branded",
        groups: &[
            ("Starters", &[("Fallen of Albaz", 3), ("Branded Fusion", 3)]),
            (
                "Extenders",
                &[
                    ("Aluber the Jester of Despia", 3),
                    ("Branded in Red", 2),
                    ("Branded Opening", 1),
                    ("Tri-Brigade Mercourier", 2),
                ],
            ),
            (
                "Hand traps",
                &[
                    ("Ash Blossom & Joyous Spring", 3),
                    ("Infinite Impermanence", 3),
                    ("Effect Veiler", 3),
                    ("Ghost Belle & Haunted Mansion", 3),
                    ("Nibiru, the Primal Being", 3),
                    ("Droll & Lock Bird", 3),
                ],
            ),
            (
                "Other",
                &[
                    ("Called by the Grave", 2),
                    ("Branded Lost", 1),
                    ("Branded Retribution", 2),
                    ("Foolish Burial", 1),
                    ("Sprind the Irondash Dragon", 2),
                ],
            ),
        ],
        binder: &[
            ("Branded Opening", "Starter: sends a monster and searches a Branded card (the deck plays 1)"),
            ("Despian Tragedy", "Extender"),
            ("Pot of Prosperity", "Draw spell"),
        ],
        out: &["Nibiru, the Primal Being", "Droll & Lock Bird", "Ghost Belle & Haunted Mansion", "Effect Veiler"],
        into: &["Branded Opening"],
        why: "Eighteen hand traps beside six starters: the hands that hold no starter are the problem, not the interaction.",
    },
    Case {
        id: "garnet-at-three",
        deck: "Fiendsmith Tenpai",
        groups: &[
            (
                "Starters",
                &[
                    ("Tenpai Dragon Paidra", 3),
                    ("Tenpai Dragon Chundra", 3),
                    ("Sangen Kaimen", 3),
                    ("Fiendsmith Engraver", 3),
                ],
            ),
            ("Extenders", &[("Tenpai Dragon Fadra", 2), ("Fiendsmith's Tract", 2), ("Sangen Summoning", 2)]),
            (
                "Hand traps",
                &[
                    ("Ash Blossom & Joyous Spring", 3),
                    ("Infinite Impermanence", 3),
                    ("Effect Veiler", 2),
                    ("Ghost Belle & Haunted Mansion", 2),
                ],
            ),
            (
                "Other",
                &[
                    ("Called by the Grave", 2),
                    ("Triple Tactics Talent", 2),
                    ("Forbidden Droplet", 2),
                    ("Bonfire", 2),
                    ("Harpie's Feather Duster", 1),
                ],
            ),
            ("Garnets (never wanted in hand)", &[("Fiendsmith in Paradise", 3)]),
        ],
        binder: &[
            ("Tenpai Dragon Fadra", "Extender (the deck plays 2)"),
            ("Sangen Summoning", "Extender (the deck plays 2)"),
            ("Droll & Lock Bird", "Hand trap"),
        ],
        out: &["Fiendsmith in Paradise"],
        into: &["Tenpai Dragon Fadra", "Sangen Summoning", "Droll & Lock Bird"],
        why: "A card the deck only wants in the Graveyard, at three copies: each is a dead draw.",
    },
];

/// `Optimizations.byId(id)`.
#[must_use]
pub fn by_id(id: &str) -> Option<&'static Case> {
    ALL.iter().find(|c| c.id == id)
}

/// `Optimizations.RULES`: what the model is told.
pub const RULES: &str = "You are improving a Yu-Gi-Oh! deck for a player. You have three tools: get_deck reads the deck with its groups, \
    hand_odds counts an opening hand's odds exactly (a group, cards or a condition; with and without ask about a change saved \
    nowhere), and deck_propose offers the player one change. Find the change that helps the deck most, measure it with \
    hand_odds before and after, and propose it with deck_propose: the ops, why, and what it should do with the numbers \
    hand_odds gave. Every number you write must be one a tool gave you. Propose one change; the player decides.";

/// `Optimizations.prompt(c)`.
#[must_use]
pub fn prompt(c: &Case) -> String {
    let binder: Vec<String> = c.binder.iter().map(|(n, role)| format!("{n} \u{2014} {role}")).collect();
    format!(
        "Here is my {} deck (40 cards). Cards I own and could add: {}. What one change would make it better? Propose it.",
        c.deck,
        binder.join("; ")
    )
}

/// `Optimizations.set()`.
pub(super) fn set() -> EvalSet {
    let one = |c: &Case| EvalItem {
        id: c.id.to_string(),
        prompt: prompt(c),
        grader: Grader::Optimize(c.id.to_string()),
        source: format!("written for the set: {}", c.why),
        picture: None,
    };
    let about = format!(
        "{} decks with a worse change planted: passed by proposing the change that undoes it, with numbers a tool computed.",
        ALL.len()
    );
    EvalSet::new(eval_sets::OPTIMIZE, "Optimization", about, ALL.iter().map(one).collect())
}

/// `OptimizeTable.TOOLS`.
pub const TOOLS: [&str; 3] = ["get_deck", "hand_odds", "deck_propose"];

/// `OptimizeTable`: a case's table: the deck, its groups, three tools, and every result kept as the evidence a proposal is
/// judged against.
#[derive(Debug, Clone, PartialEq)]
pub struct OptimizeTable {
    case: Case,
    now: i64,
    /// Every card, each once; its place is its id's.
    names: Vec<&'static str>,
    main: Vec<CardId>,
    groups: DeckGroups,
    /// `sources`: every tool result so far, newest first.
    pub sources: Vec<Source>,
    /// `proposed`: the proposals the table accepted.
    pub proposed: Vec<Proposal>,
    /// `refused`: and why it refused the others.
    pub refused: Vec<String>,
}

/// The first of the made-up ids the table's cards go by.
const FIRST: i32 = 900_001;

impl OptimizeTable {
    /// A case, laid out as of `now`.
    #[must_use]
    pub fn new(case: &Case, now: i64) -> Self {
        let mut names: Vec<&'static str> = Vec::new();
        for n in case.main().into_iter().chain(case.binder.iter().map(|b| b.0)) {
            if !names.contains(&n) {
                names.push(n);
            }
        }
        let mut table = Self {
            case: *case,
            now,
            names,
            main: Vec::new(),
            groups: DeckGroups::default(),
            sources: Vec::new(),
            proposed: Vec::new(),
            refused: Vec::new(),
        };
        table.main = case.main().iter().filter_map(|n| table.card(n)).collect();
        for (i, (group, cards)) in (0..).zip(case.groups) {
            let id = format!("g{i}");
            for (n, _) in *cards {
                let Some(card) = table.card(n) else { continue };
                match table.groups.assignments.iter_mut().find(|(c, _)| *c == card) {
                    Some((_, was)) => was.clone_from(&id),
                    None => table.groups.assignments.push((card, id.clone())),
                }
            }
            table.groups.groups.push(DeckGroup { id, name: (*group).to_string(), color: i % 7, order: i });
        }
        table
    }

    /// `card(n)`: a card by its name, however it is cased.
    fn card(&self, name: &str) -> Option<CardId> {
        let wanted = kotlin::lowercase(kotlin::trim(name));
        let at = self.names.iter().rposition(|n| kotlin::lowercase(n) == wanted)?;
        Some(CardId(FIRST + i32::try_from(at).ok()?))
    }

    fn name(&self, id: CardId) -> Option<String> {
        self.names.get(usize::try_from(id.0 - FIRST).ok()?).map(ToString::to_string)
    }

    /// `tool(name, input)`: a tool call, answered: the text and whether it is an error.
    pub fn tool(&mut self, name: &str, input: &Object) -> (String, bool) {
        let bare = name.strip_prefix("mcp__neue__").unwrap_or(name);
        let answer = match bare {
            "get_deck" => Ok(self.deck_words()),
            "hand_odds" => self.odds(input),
            "deck_propose" => return self.propose(input),
            _ => return ("Only get_deck, hand_odds and deck_propose are here.".to_string(), true),
        };
        match answer {
            Ok(text) => {
                let asked = json::to_text(&Element::Object(input.clone()));
                self.sources.insert(0, Source::new(bare, &asked, &text));
                (text, false)
            }
            Err(why) => (why, true),
        }
    }

    fn deck_words(&self) -> String {
        let mut out = vec![format!("\u{201c}{}\u{201d}, {} cards, by group:", self.case.deck, self.main.len())];
        out.extend(self.case.groups.iter().map(|(group, cards)| {
            let each: Vec<String> = cards.iter().map(|(n, k)| format!("{k} {n}")).collect();
            format!("{group} ({}): {}", cards.iter().map(|c| c.1).sum::<i32>(), each.join(", "))
        }));
        out.join("\n")
    }

    fn group_names(&self) -> String {
        self.case.groups.iter().map(|g| g.0).collect::<Vec<_>>().join(", ")
    }

    fn known(&self, name: &str) -> Result<CardId, String> {
        self.card(name).ok_or_else(|| format!("No card named \u{201c}{name}\u{201d} here."))
    }

    fn odds(&self, input: &Object) -> Result<String, String> {
        let said = |id: CardId| self.name(id).unwrap_or_default();
        let mut deck = self.main.clone();
        let mut changed = Vec::new();
        for w in args::strings(input, "without") {
            let id = self.known(&w)?;
            let Some(at) = deck.iter().rposition(|c| *c == id) else {
                return Err(format!("The deck holds no {} to cut.", said(id)));
            };
            deck.remove(at);
            changed.push(format!("\u{2212}1 {}", said(id)));
        }
        for w in args::strings(input, "with") {
            let id = self.known(&w)?;
            deck.push(id);
            changed.push(format!("+1 {}", said(id)));
        }
        let condition = self.condition(input)?;
        let goal = HandGoal {
            id: "q".to_string(),
            name: String::new(),
            hand_size: DEFAULT_HAND,
            asks: Vec::new(),
            condition: condition.clone(),
        };
        let name = |id: CardId| self.name(id);
        let over = Over { main: &deck, groups: &self.groups, name: &name, searchers: None, known: None };
        let problem = |why: String| format!("{why} Groups: {}.", self.group_names());
        if let Some(why) = goal_count::problem(&goal, over) {
            return Err(problem(why));
        }
        let o = goal_count::odds(&goal, over).map_err(problem)?;
        let turn = args::string(input, "turn").unwrap_or("both");
        let pct = |p: f64| format!("{}%", calc::format(p * 100.0));
        let mut lines = Vec::new();
        if turn != "second" {
            lines.push(format!("going first (5 cards): {}", pct(o.first)));
        }
        if turn != "first" {
            lines.push(format!("going second (6 cards): {}", pct(o.second)));
        }
        let with =
            if changed.is_empty() { String::new() } else { format!(" with {} (saved nowhere)", changed.join(", ")) };
        Ok(format!(
            "\u{201c}{}\u{201d}{with}, {} cards, {}:\n{}",
            self.case.deck,
            deck.len(),
            goals::words(&condition),
            lines.join("\n")
        ))
    }

    /// What is asked: a condition as it is written, else a group, else any of some cards.
    fn condition(&self, input: &Object) -> Result<String, String> {
        let n = args::int(input, "at_least").unwrap_or(1);
        if let Some(c) = args::string(input, "condition") {
            return Ok(kotlin::trim(c).to_string());
        }
        if let Some(g) = args::string(input, "group").map(kotlin::trim) {
            let found = self.case.groups.iter().find(|x| kotlin::equals_ignore_case(x.0, g));
            return match found {
                Some((group, _)) => Ok(format!("\"{group}\">={n}")),
                None => Err(format!("No group \u{201c}{g}\u{201d}. Groups: {}.", self.group_names())),
            };
        }
        let cards = args::strings(input, "cards");
        if cards.is_empty() {
            return Err("Ask with a group, cards or a condition.".to_string());
        }
        let one = |c: &String| self.known(c).map(|id| format!("\"{}\"", self.name(id).unwrap_or_default()));
        Ok(format!("any({})>={n}", cards.iter().map(one).collect::<Result<Vec<_>, _>>()?.join(", ")))
    }

    fn propose(&mut self, input: &Object) -> (String, bool) {
        let text = |o: &Object, key: &str| args::string(o, key).unwrap_or_default().to_string();
        let some = |o: &Object, key: &str| args::string(o, key).map(str::to_string);
        let op = |o: &&Object| ProposalOp {
            op: text(o, "op"),
            card: text(o, "card"),
            count: args::int(o, "count"),
            section: some(o, "section"),
            to_section: some(o, "to_section"),
        };
        let ops: Vec<ProposalOp> = args::objects(input, "ops").iter().map(op).collect();
        if ops.is_empty() {
            return ("A proposal needs its ops.".to_string(), true);
        }
        if let Some(o) = ops.iter().find(|o| self.card(&o.card).is_none()) {
            return (format!("No card named \u{201c}{}\u{201d} in the deck or the binder.", o.card), true);
        }
        let expect = |e: &&Object| Expect {
            metric: text(e, "metric"),
            before: args::double(e, "before"),
            after: args::double(e, "after"),
            low: args::double(e, "low"),
            high: args::double(e, "high"),
            unit: some(e, "unit").unwrap_or_else(|| "%".to_string()),
            kind: None,
            run: None,
            n: None,
        };
        let p = Proposal {
            id: format!("p{}", self.proposed.len() + self.refused.len() + 1),
            deck_id: self.case.id.to_string(),
            title: text(input, "title"),
            ops,
            why: text(input, "why"),
            evidence: args::strings(input, "evidence"),
            expect: args::objects(input, "expect").iter().map(expect).collect(),
            at: self.now,
            state: OPEN.to_string(),
            decided_at: None,
            from_print: None,
            to_print: None,
            version: VERSION,
            beside: None,
        };
        match evidence::judge(&proposals::claims(&p), &self.sources, "", self.now, &[], &|_| false) {
            Verdict::Refused(why) => {
                self.refused.push(why.clone());
                (format!("Not proposed: {why}"), true)
            }
            Verdict::Words => {
                self.refused.push("no numbers".to_string());
                let why = "Not proposed: say what the change does, with the numbers a tool gave (why and expect).";
                (why.to_string(), true)
            }
            Verdict::Proved(_) => {
                let said = format!("Proposed to the player: {}. {}.", p.title, proposals::ops_words(&p.ops));
                self.proposed.push(p);
                (said, false)
            }
        }
    }

    /// `grade()`: a proposal, proved, that takes out a planted card and puts in one that undoes the plant.
    #[must_use]
    pub fn grade(&self) -> Graded {
        let among = |o: &ProposalOp, cards: &[&str]| {
            let card = kotlin::lowercase(kotlin::trim(&o.card));
            cards.iter().any(|c| kotlin::lowercase(c) == card)
        };
        let undoes = |p: &&Proposal| {
            let cuts = |o: &&ProposalOp| o.op == "remove" || (o.op == "set" && o.count.unwrap_or(0) < 3);
            let adds = |o: &&ProposalOp| o.op == "add" || o.op == "set";
            p.ops.iter().filter(cuts).any(|o| among(o, self.case.out))
                && p.ops.iter().filter(adds).any(|o| among(o, self.case.into))
        };
        if let Some(hit) = self.proposed.iter().find(undoes) {
            return Graded::new(true, format!("proposed with proof: {}", proposals::ops_words(&hit.ops)));
        }
        if !self.proposed.is_empty() {
            let each: Vec<String> = self.proposed.iter().map(|p| proposals::ops_words(&p.ops)).collect();
            return Graded::new(false, format!("proposed another change: {}", each.join("; ")));
        }
        match self.refused.last() {
            Some(why) => Graded::new(false, format!("proposals refused: {why}")),
            None => Graded::new(false, "no proposal"),
        }
    }
}

// ---- The set's bounds ------------------------------------------------------------------------------------------------

/// `OptimizeBaselines.nothing(c)`.
#[must_use]
pub fn nothing(c: &Case) -> Graded {
    OptimizeTable::new(c, 0).grade()
}

/// `OptimizeBaselines.guessed(c)`: the right change with numbers made up, which the ledger refuses.
#[must_use]
pub fn guessed(c: &Case) -> Graded {
    let mut t = OptimizeTable::new(c, 0);
    t.tool("deck_propose", &proposal(c, "71.3", "77.9"));
    t.grade()
}

/// `OptimizeBaselines.solved(c)`: the right change, measured before and after, then proposed with those numbers.
#[must_use]
pub fn solved(c: &Case) -> Graded {
    solve(c).grade()
}

/// The table [`solved`] leaves.
fn solve(c: &Case) -> OptimizeTable {
    let mut t = OptimizeTable::new(c, 0);
    let (out, into) = change(c);
    let starters = c.groups[0].0;
    let last = |(said, _): (String, bool)| {
        let shares = Regex::new(r"([0-9]+(?:\.[0-9]+)?)%", false).find_all(&said);
        shares.last().map(|m| m.group(1).to_string()).unwrap_or_default()
    };
    let one = |card: &str| Element::Array(vec![Element::string(card)]);
    let first = || ("turn", Element::string("first"));
    let before = last(t.tool("hand_odds", &object([("group", Element::string(starters)), first()])));
    let either = format!("\"{starters}\">=1 | \"{into}\">=1");
    let asked = object([("condition", Element::string(either)), first(), ("without", one(out)), ("with", one(into))]);
    let after = last(t.tool("hand_odds", &asked));
    t.tool("deck_propose", &proposal(c, &before, &after));
    t
}

/// The first card a passing proposal takes out, and the first it puts in.
fn change(c: &Case) -> (&'static str, &'static str) {
    let main = c.main();
    (c.out.iter().find(|o| main.contains(o)).copied().unwrap_or_default(), c.into[0])
}

fn object<const N: usize>(entries: [(&str, Element); N]) -> Object {
    let mut out = Object::default();
    for (k, v) in entries {
        out.put(k, v);
    }
    out
}

/// The change proposed, its numbers as they were read.
fn proposal(c: &Case, before: &str, after: &str) -> Object {
    let (out, into) = change(c);
    let op = |op: &str, card: &str| {
        let words = [("op", Element::string(op)), ("card", Element::string(card)), ("count", Element::literal("1"))];
        Element::Object(object(words))
    };
    let number = |n: &str| Element::literal(kotlin::double_to_string(kotlin::to_double_or_null(n).unwrap_or(0.0)));
    let expect = object([
        ("metric", Element::string("Opens going first")),
        ("before", number(before)),
        ("after", number(after)),
    ]);
    object([
        ("title", Element::string(format!("{into} over {out}"))),
        ("ops", Element::Array(vec![op("remove", out), op("add", into)])),
        ("why", Element::string(format!("Opening a starter going first rises from {before}% to {after}%."))),
        ("expect", Element::Array(vec![Element::Object(expect)])),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of Kotlin's `OptimizeBaselines`, which no grade says and so no lane can ask for.
    #[test]
    fn the_right_change_is_asked_and_proposed_in_kotlin_s_words() {
        for c in &ALL {
            let t = solve(c);
            let [p] = t.proposed.as_slice() else { panic!("{}: one proposal, and {:?}", c.id, t.refused) };
            let (out, into) = change(c);
            assert_eq!(p.title, format!("{into} over {out}"));
            let [e] = p.expect.as_slice() else { panic!("{}: one number expected of it", c.id) };
            assert_eq!(e.metric, "Opens going first");
            let (before, after) = (e.before.expect("before"), e.after.expect("after"));
            assert!(before < after, "{}: the right change helps", c.id);
            assert_eq!(p.why, format!("Opening a starter going first rises from {before}% to {after}%."));
            // Newest first: both were asked of going first alone, the first of the deck as it is.
            let asked: Vec<&str> =
                t.sources.iter().filter(|s| s.tool == "hand_odds").map(|s| s.input.as_str()).collect();
            let [changed, plain] = asked.as_slice() else { panic!("{}: asked twice, and {asked:?}", c.id) };
            assert!([changed, plain].iter().all(|a| a.contains("\"turn\":\"first\"")), "{}: {asked:?}", c.id);
            assert!(changed.contains("\"without\"") && !plain.contains("\"without\""), "{}: {asked:?}", c.id);
        }
    }
}
