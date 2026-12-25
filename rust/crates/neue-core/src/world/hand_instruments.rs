//! `core/world/HandInstruments.kt`: the instruments about hands: what a deck opens, what a card's or a group's copies
//! are worth, the best role counts, what is seen by a turn, the odds of each combo, and a side plan's effect. Every
//! number is exact; openings checks itself against a seeded simulation.
//!
//! Parity lane: `world-hands`.

use std::fmt::Write as _;
use std::sync::LazyLock;

use crate::ai::text::chat_chart::Type;
use crate::ai::{distinct, distinct_by, double_to_int, first_max, take};
use crate::deck::deck_validator::copy_limit;
use crate::hand::name_list::{self, LongName};
use crate::json::{Element, Object};
use crate::kotlin;
use crate::kotlin::random::Random;
use crate::kotlin::regex::Regex;
use crate::kotlinx::Set;

use super::goals::{self, Goal, NO_MAX};
use super::hand_math::{Bound, HandCounter, MAX_SETS, RoleOdds, TooBig, hall, meets};
use super::instruments::{
    Answer, DeckRead, any_of, cards_text, conditions_of, counted, deck_for, group_named, group_names, int, long, meant,
    pct, points, unquoted,
};
use super::study::{Drawn, Study, Tabled, nums, obj, owned, pc, real, said, slug, strs, whole};
use super::world::BoardKind;
use super::world_api::{WorldHost, str_of};
use super::world_show::{Cloud, MAX_POINTS, Point, Scatter, WorldChart, content, entries};
use super::world_stats::wilson;

/// `HandInstruments.MAX_TRIALS`.
pub const MAX_TRIALS: i32 = 1_000_000;
const FIRST: i32 = 5;
const SECOND: i32 = 6;

/// `HandInstruments.BLANK`: a card that stands in for a slot no condition names, what a sweep adds to keep the size.
pub const BLANK: &str = "(a card no condition names)";

/// `coerceIn`, which refuses an empty range.
fn coerce(n: i32, low: i32, high: i32) -> Result<i32, String> {
    if low > high {
        return Err(format!("Cannot coerce value to an empty range: maximum {high} is less than minimum {low}."));
    }
    Ok(n.clamp(low, high))
}

fn as_int(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// Whether `n` copies could be meant: a card said two thousand million times is that many names made.
fn many(n: i32) -> Result<(), String> {
    if n > 1_000 { Err(format!("{n} copies is more than any deck holds")) } else { Ok(()) }
}

fn times(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

/// `HandCounter.of`, its refusal in words.
fn counter(deck: &[String], sets: &[Vec<String>]) -> Result<HandCounter, String> {
    if sets.len() > MAX_SETS {
        return Err(format!("at most {MAX_SETS} groups and cards at once"));
    }
    Ok(HandCounter::of(deck, sets))
}

fn odds_of(c: &HandCounter, goal: &[Vec<Bound>], hand: i32) -> Result<f64, String> {
    c.probability(goal, hand).map_err(|TooBig| TooBig::WORDS.to_string())
}

fn mark(check: Option<bool>) -> &'static str {
    match check {
        Some(true) => "ok",
        Some(false) => "OFF",
        None => "\u{2014}",
    }
}

fn or_dash(p: Option<f64>) -> String {
    p.map_or_else(|| "\u{2014}".to_string(), pct)
}

fn counts_in_line(xs: &[(String, i32)]) -> String {
    xs.iter().map(|(n, k)| format!("{k} {n}")).collect::<Vec<_>>().join(", ")
}

/// `commas(n)`: a comma each three characters from the end.
fn commas(n: impl ToString + Copy) -> String {
    let back: Vec<char> = n.to_string().chars().rev().collect();
    let parts: Vec<String> = back.chunks(3).map(|c| c.iter().collect()).collect();
    parts.join(",").chars().rev().collect()
}

struct Row {
    text: String,
    first: f64,
    second: f64,
    exact: [Option<f64>; 2],
    sim: [Option<f64>; 2],
    check: Option<bool>,
}

fn how_made(trials: i32, seed: i64) -> String {
    let mut out = "Exact (hypergeometric).".to_string();
    if trials > 0 {
        let _ = write!(
            out,
            " Checked by {trials} seeded hands each way (seed {seed}): 'ok' when the simulation falls inside its 99.9% interval."
        );
    }
    out
}

fn row(c: &HandCounter, text: &str, goal: &[Vec<Bound>], trials: i32, seed: i64) -> Row {
    let exact = [FIRST, SECOND].map(|h| c.probability(goal, h).ok());
    let sim = [(FIRST, 0), (SECOND, 1)].map(|(h, k)| {
        (trials > 0).then(|| f64::from(c.simulate(goal, h, trials, seed.wrapping_add(k))) / f64::from(trials))
    });
    // The check: is the simulation inside its own 99.9 % interval round the exact number?
    let inside = |p: f64, s: f64| {
        let (lo, hi) = wilson(double_to_int(s * f64::from(trials)), trials, 3.29);
        p >= lo && p <= hi
    };
    let check = match (exact, sim) {
        ([Some(first), Some(second)], [Some(one), Some(other)]) => Some(inside(first, one) && inside(second, other)),
        _ => None,
    };
    let best = |k: usize| exact[k].or(sim[k]).unwrap_or(0.0);
    Row { text: text.to_string(), first: best(0), second: best(1), exact, sim, check }
}

/// `HandInstruments.openings`.
///
/// # Errors
///
/// No deck, no condition, or one that does not read.
pub fn openings(args: &Object, host: &dyn WorldHost) -> Result<Answer, String> {
    let mut read = deck_for(args, host)?;
    let goals = conditions_of(args, &read)?;
    let asked = long(args, "trials").unwrap_or(50_000);
    let trials = i32::try_from(asked.clamp(0, i64::from(MAX_TRIALS))).unwrap_or(0);
    let seed = long(args, "seed").unwrap_or(1);
    let samples = int(args, "samples").unwrap_or(3).clamp(0, 6);
    let focus = times(int(args, "goal").unwrap_or(1).wrapping_sub(1).clamp(0, as_int(goals.len()) - 1));
    let mut s = Study::default();
    let name = read.entry.name.clone();
    s.say(format!(
        "openings: {name} ({} cards) \u{2014} how often does each condition hold in the opening hand, going first (5) and second (6)?",
        read.main.len()
    ));
    let checked =
        if trials > 0 { format!("; checked by {trials} seeded hands each way, seed {seed}") } else { String::new() };
    s.say(format!("  method: exact (the hypergeometric over the deck's cards, groups overlapping or not){checked}"));
    if asked > i64::from(MAX_TRIALS) {
        s.warn(&format!(
            "trials: at most {} a run (asked {}); the odds are exact either way",
            commas(MAX_TRIALS),
            commas(asked)
        ));
    }
    if asked < 0 {
        s.warn("trials cannot be negative: 0 is exact only");
    }
    let main = read.main.clone();
    let resolved = read.resolve(&goals, &main, true)?;
    s.warn_all(&read);
    let hands = counter(&main, &resolved.sets)?;
    let rows: Vec<Row> =
        goals.iter().zip(&resolved.goals).map(|(g, b)| row(&hands, &g.text, b, trials, seed)).collect();
    for r in &rows {
        let how = match r.check {
            Some(true) => " (check ok)",
            Some(false) => " (check OFF: the simulation disagrees \u{2014} say so)",
            None if r.exact[0].is_none() => " (simulated: too many groups at once to count)",
            None => "",
        };
        s.say(format!("  {}: first {}, second {}{how}", r.text, pct(r.first), pct(r.second)));
    }
    let goal = &goals[focus];
    // This condition's own words, resolved apart from the others', so that each count stands beside its own word.
    let own = read.resolve(std::slice::from_ref(goal), &main, false)?;
    let bricks = bricks(&read, &own.goals[0], &own.sets, goal);
    let worth = contribution(&mut read, goal);
    if let Some((hand, p)) = bricks.first() {
        s.say(format!(
            "  when \u{201c}{}\u{201d} fails going first, the hand most often holds: {hand} ({} of all hands)",
            goal.text,
            pct(*p)
        ));
    }
    if let Some(w) = worth.first() {
        s.say(format!(
            "  one more copy adds most with {}: {} points going first, {} going second",
            w.name,
            points(w.more[0]),
            points(w.more[1])
        ));
    }
    let costs = worth.iter().min_by(|a, b| a.less[0].total_cmp(&b.less[0])).filter(|w| w.less[0] < 0.0);
    if let Some(w) = costs {
        s.say(format!("  one fewer costs most with {}: {} points going first", w.name, points(w.less[0])));
    }
    openings_boards(&mut s, &read, &rows, focus, (trials, seed));
    findings(&mut s, &goals::words(&goal.text), &rows[focus], &bricks, &worth);
    if samples > 0 {
        let dealt = seed.wrapping_add(101);
        let mut random = Random::new(dealt);
        let hands: Vec<(String, Vec<String>)> =
            (1..=samples).map(|k| (format!("Hand {k}"), draw(&main, FIRST, &mut random))).collect();
        s.board(
            "openings-samples",
            &format!("{} hands, seed {dealt}", hands.len()),
            BoardKind::Cards,
            cards_text(&hands),
            "Dealt by the same seeded shuffle the check uses: what the numbers look like in the hand.",
        );
    }
    let answer = obj([
        ("rows", Some(Element::Array(rows.iter().map(|r| row_answer(r, trials, seed)).collect()))),
        (
            "bricks",
            Some(Element::Array(
                bricks.iter().take(8).map(|(h, p)| obj([("hand", said(h)), ("p", real(*p))])).collect(),
            )),
        ),
        ("worth", Some(Element::Array(worth.iter().map(Worth::answer).collect()))),
    ]);
    Ok(s.done(answer))
}

fn row_answer(r: &Row, trials: i32, seed: i64) -> Element {
    obj([
        ("condition", said(&r.text)),
        ("exactFirst", r.exact[0].and_then(real)),
        ("exactSecond", r.exact[1].and_then(real)),
        ("simFirst", r.sim[0].and_then(real)),
        ("simSecond", r.sim[1].and_then(real)),
        ("check", r.check.and_then(whole)),
        ("trials", whole(trials)),
        ("seed", whole(seed)),
    ])
}

fn openings_boards(s: &mut Study, read: &DeckRead, rows: &[Row], focus: usize, (trials, seed): (i32, i64)) {
    let name = &read.entry.name;
    let made = how_made(trials, seed);
    let top = &rows[focus];
    let second = format!("going first; {} going second", pct(top.second));
    s.stat("openings-headline", &goals::words(&top.text), [&pct(top.first), &second, name], &made);
    s.table(
        &Tabled { id: "openings", title: &format!("Opening hands \u{2014} {name}"), note: &made, cards: &[] },
        owned(&["Condition", "First (5)", "Second (6)", "Simulated first", "Simulated second", "Check"]),
        rows.iter()
            .map(|r| {
                vec![
                    goals::words(&r.text),
                    pct(r.first),
                    pct(r.second),
                    or_dash(r.sim[0]),
                    or_dash(r.sim[1]),
                    mark(r.check).to_string(),
                ]
            })
            .collect(),
    );
    if rows.len() > 1 {
        s.chart(
            &Drawn {
                id: "openings-chart",
                title: "Going first or second",
                kind: Type::Hbar,
                unit: "%",
                note: "Exact odds.",
            },
            &rows.iter().map(|r| goals::words(&r.text)).collect::<Vec<_>>(),
            vec![
                ("Going first (5)", rows.iter().map(|r| pc(r.first)).collect()),
                ("Going second (6)", rows.iter().map(|r| pc(r.second)).collect()),
            ],
        );
    }
}

fn findings(s: &mut Study, goal: &str, top: &Row, bricks: &[(String, f64)], worth: &[Worth]) {
    if !bricks.is_empty() {
        s.table(
            &Tabled {
                id: "openings-bricks",
                title: &format!("When \u{201c}{goal}\u{201d} fails"),
                note: "Exact, going first: the failing hands by how many of each group they hold, commonest first.",
                cards: &[],
            },
            owned(&["The hand holds", "Of all hands"]),
            bricks.iter().take(8).map(|(h, p)| vec![h.clone(), pct(*p)]).collect(),
        );
    }
    if !worth.is_empty() {
        s.table(
            &Tabled {
                id: "openings-worth",
                title: &format!("One copy more or fewer, for \u{201c}{goal}\u{201d}"),
                note: &format!(
                    "Exact: the goal's chance with one copy of the card cut (a deck one smaller) or one more added (one larger), in points against the deck's {} going first and {} going second.",
                    pct(top.first),
                    pct(top.second)
                ),
                cards: &[0],
            },
            owned(&["Card", "Copies", "\u{2212}1 first", "+1 first", "\u{2212}1 second", "+1 second"]),
            worth.iter().take(20).map(Worth::row).collect(),
        );
    }
}

/// The failing hands going first, by how many of each of the deck's groups, and the goal's words, they hold: `sets` are the
/// words' of `g` alone, in its order.
fn bricks(read: &DeckRead, goal: &[Vec<Bound>], sets: &[Vec<String>], g: &Goal) -> Vec<(String, f64)> {
    let held = |v: &Set<String>| read.main.iter().any(|c| v.0.contains(c));
    let groups: Vec<&(String, Set<String>)> = read.groups.iter().filter(|(_, v)| held(v)).take(6).collect();
    let all: Vec<Vec<String>> = sets.iter().cloned().chain(groups.iter().map(|(_, v)| v.0.clone())).collect();
    let labels: Vec<&str> = g.words().into_iter().chain(groups.iter().map(|(k, _)| k.as_str())).collect();
    if all.len() > 12 {
        return Vec::new();
    }
    // Each label once, the goal's own words first; a word that is also a group is said once.
    let once = distinct_by(0..labels.len(), |i| kotlin::lowercase(labels[*i]));
    let mut out: Vec<(String, f64)> = Vec::new();
    for (counts, p) in HandCounter::of(&read.main, &all).distribution(FIRST).unwrap_or_default() {
        if meets(&counts, goal) {
            continue;
        }
        let key = once.iter().map(|i| format!("{} {}", counts[*i], labels[*i])).collect::<Vec<_>>().join(", ");
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some((_, had)) => *had += p,
            None => out.push((key, 0.0 + p)),
        }
    }
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out
}

/// A card's marginal worth to a goal: its change with one copy fewer and one more, going first and second.
struct Worth {
    name: String,
    copies: i32,
    less: [f64; 2],
    more: [f64; 2],
}

impl Worth {
    fn row(&self) -> Vec<String> {
        vec![
            self.name.clone(),
            self.copies.to_string(),
            points(self.less[0]),
            points(self.more[0]),
            points(self.less[1]),
            points(self.more[1]),
        ]
    }

    fn answer(&self) -> Element {
        obj([
            ("card", said(&self.name)),
            ("copies", whole(self.copies)),
            ("lessFirst", real(self.less[0])),
            ("moreFirst", real(self.more[0])),
            ("lessSecond", real(self.less[1])),
            ("moreSecond", real(self.more[1])),
        ])
    }
}

fn contribution(read: &mut DeckRead, goal: &Goal) -> Vec<Worth> {
    let names = counted(&read.main);
    if names.len() > 60 {
        return Vec::new();
    }
    let main = read.main.clone();
    let Ok(base) = read.resolve(std::slice::from_ref(goal), &main, false) else { return Vec::new() };
    let both = |deck: &[String]| -> Option<[f64; 2]> {
        let c = counter(deck, &base.sets).ok()?;
        Some([c.probability(&base.goals[0], FIRST).ok()?, c.probability(&base.goals[0], SECOND).ok()?])
    };
    let Some(now) = both(&main) else { return Vec::new() };
    let one = |(name, copies): (String, i32)| {
        let mut less = main.clone();
        if let Some(at) = less.iter().position(|c| *c == name) {
            less.remove(at);
        }
        let mut more = main.clone();
        more.push(name.clone());
        let (less, more) = (both(&less)?, both(&more)?);
        Some(Worth {
            name,
            copies,
            less: [less[0] - now[0], less[1] - now[1]],
            more: [more[0] - now[0], more[1] - now[1]],
        })
    };
    let mut out: Vec<Worth> = names.into_iter().filter_map(one).collect();
    out.sort_by(|a, b| b.more[0].total_cmp(&a.more[0]));
    out
}

fn draw(deck: &[String], n: i32, random: &mut Random) -> Vec<String> {
    let mut a = deck.to_vec();
    let n = times(n).min(a.len());
    for i in 0..n {
        let j = i + times(random.next_int_until(as_int(a.len() - i)));
        a.swap(i, j);
    }
    a.truncate(n);
    a
}

/// What a sweep changes and each deck it makes.
struct Sweep {
    what: String,
    steps: Vec<(String, Vec<String>)>,
    notes: Vec<String>,
    warned: Option<String>,
}

/// How a sweep keeps the deck's size.
struct Keep<'a> {
    holds: bool,
    size: usize,
    cut: Option<&'a str>,
    named: Vec<String>,
}

impl Keep<'_> {
    /// `resize`: the deck brought back to its size, slots filled, or taken, with `cut`, else blanks or cards no
    /// condition names.
    fn resize(&self, mut d: Vec<String>, read: &DeckRead) -> Result<Vec<String>, String> {
        if !self.holds {
            return Ok(d);
        }
        while d.len() < self.size {
            d.push(self.cut.filter(|c| read.group(c).is_none()).unwrap_or(BLANK).to_string());
        }
        while d.len() > self.size {
            let of_group = |c: &str| read.group(c).and_then(|g| d.iter().rposition(|x| g.0.contains(x)));
            let given = self.cut.and_then(|c| of_group(c).or_else(|| d.iter().rposition(|x| x == c)));
            let commonest = || {
                let free = counted(&d).into_iter().filter(|(n, _)| !self.named.contains(n));
                first_max(free, |(_, k)| *k).and_then(|(n, _)| d.iter().rposition(|x| *x == n))
            };
            let victim = given.or_else(commonest).ok_or(
                "no card left to cut that the condition does not name: give cut: a card or group, or keep_size: false",
            )?;
            d.remove(victim);
        }
        Ok(d)
    }
}

fn sweep_card(args: &Object, host: &dyn WorldHost, read: &DeckRead, k: &mut Keep) -> Result<Sweep, String> {
    let raw = str_of(args, "card").unwrap_or_default();
    let name = read.canonical(raw).ok_or_else(|| {
        format!("no card \u{201c}{raw}\u{201d}{}: give a Main Deck card's full name", meant(read.suggest(raw)))
    })?;
    let card = read.card(&name).or_else(|| host.card_named(&name));
    if card.is_some_and(crate::model::card::Card::is_extra_deck) {
        return Err(format!(
            "\u{201c}{name}\u{201d} is an Extra Deck card: a sweep changes the Main Deck. Sweep a Main Deck card, or a group"
        ));
    }
    // Swept no further than the list in force allows: a Limited card at 2 and 3 copies is a deck nobody can register.
    let limit = card.map_or(3, |c| as_int(copy_limit(c, host.format(), None)));
    let mut notes = Vec::new();
    if limit < 3 {
        let status = card.map(|c| kotlin::lowercase(c.ban_status(host.format()).name())).unwrap_or_default();
        notes.push(format!("{name} is {status} in the {}: swept to {limit}, its limit", host.format().name()));
    }
    // A card the condition never names counts toward nothing: its sweep is flat, and says nothing of the card.
    if !k.named.contains(&name) {
        notes.push(format!(
            "{name} is in no group or card the condition names: its copies count toward nothing here \u{2014} put it in a group (groups: {{\"Hand traps\": [\"{name}\", \u{2026}]}}) or name it in the condition"
        ));
    }
    let from = int(args, "from").unwrap_or(0).clamp(0, limit);
    let to = int(args, "to").unwrap_or(limit).clamp(from, limit);
    k.named.push(name.clone());
    let rest: Vec<String> = read.main.iter().filter(|c| **c != name).cloned().collect();
    let steps = (from..=to)
        .map(|n| {
            let mut deck = rest.clone();
            deck.extend(std::iter::repeat_n(name.clone(), times(n)));
            Ok((n.to_string(), k.resize(deck, read)?))
        })
        .collect::<Result<_, String>>()?;
    Ok(Sweep { what: format!("copies of {name}"), steps, notes, warned: None })
}

fn sweep_group(args: &Object, read: &DeckRead, k: &mut Keep, goals: &[&Goal]) -> Result<Sweep, String> {
    let raw = str_of(args, "group").unwrap_or_default();
    let (name, members) = group_named(&read.groups, raw).ok_or_else(|| {
        format!("no group \u{201c}{raw}\u{201d} \u{2014} the deck's groups are {}", group_names(&read.groups, "none"))
    })?;
    let have = as_int(read.main.iter().filter(|c| members.0.contains(c)).count());
    let from = int(args, "from").unwrap_or_else(|| (have - 3).max(0)).max(0);
    let to = coerce(int(args, "to").unwrap_or(have + 3), from, as_int(read.main.len()))?;
    let token = format!("\u{27e8}{name}\u{27e9}");
    let shares = |w: &str| {
        kotlin::lowercase(w) != kotlin::lowercase(name)
            && read.members(w).is_ok_and(|m| m.iter().any(|c| members.0.contains(c)))
    };
    let warned = goals.iter().flat_map(|g| g.words()).any(shares).then(|| {
        format!("the condition names cards of {name} on their own: a group sweep counts the group as one kind of card")
    });
    k.named.push(token.clone());
    let rest: Vec<String> = read.main.iter().filter(|c| !members.0.contains(c)).cloned().collect();
    let steps = (from..=to)
        .map(|n| {
            let mut deck = rest.clone();
            deck.extend(std::iter::repeat_n(token.clone(), times(n)));
            Ok((n.to_string(), k.resize(deck, read)?))
        })
        .collect::<Result<_, String>>()?;
    Ok(Sweep { what: format!("cards in {name}"), steps, notes: Vec::new(), warned })
}

/// `HandInstruments.ratios`.
///
/// # Errors
///
/// No deck, no condition, no such card or group, or nothing left to cut.
pub fn ratios(args: &Object, host: &dyn WorldHost) -> Result<Answer, String> {
    let mut read = deck_for(args, host)?;
    let listed = || match args.get("conditions") {
        Some(Element::Array(items)) => content(items.first()),
        _ => None,
    };
    let text =
        str_of(args, "condition").or_else(listed).ok_or("ratios needs a condition, like condition: 'Starters>=1'")?;
    let goal = goals::parse(text)?;
    let also = str_of(args, "also").map(goals::parse).transpose()?;
    let keep = args.get("keep_size").is_none_or(|e| content(Some(e)) != Some("false"));
    let all: Vec<Goal> = std::iter::once(&goal).chain(&also).cloned().collect();
    let main = read.main.clone();
    let named = distinct(read.resolve(&all, &main, false)?.sets.into_iter().flatten());
    let cut = match str_of(args, "cut") {
        None => None,
        Some(c) => Some(
            read.canonical(c).or_else(|| group_named(&read.groups, c).map(|(k, _)| k.clone())).ok_or_else(|| {
                format!("cut: \u{201c}{c}\u{201d} is neither a card in the deck nor a group{}", meant(read.suggest(c)))
            })?,
        ),
    };
    let mut s = Study::default();
    let mut k = Keep { holds: keep, size: main.len(), cut: cut.as_deref(), named };
    let grows = str_of(args, "grow").is_some();
    let sweep = if str_of(args, "card").is_some() {
        sweep_card(args, host, &read, &mut k)?
    } else if str_of(args, "group").is_some() {
        sweep_group(args, &read, &mut k, &all.iter().collect::<Vec<_>>())?
    } else {
        let grow = int(args, "grow").unwrap_or(5).clamp(1, 20);
        let deck = |n: i32| {
            let blanks = std::iter::repeat_n(BLANK.to_string(), times(n));
            main.iter().cloned().chain(blanks).collect::<Vec<_>>()
        };
        let steps = (0..=grow).map(|n| (deck(n).len().to_string(), deck(n))).collect();
        Sweep { what: "the deck growing".to_string(), steps, notes: Vec::new(), warned: None }
    };
    if let Some(w) = &sweep.warned {
        s.warn(w);
    }
    let what = &sweep.what;
    s.say(format!(
        "ratios: {} \u{2014} how do the odds of \u{201c}{}\u{201d} move with {what}?",
        read.entry.name, goal.text
    ));
    sweep.notes.iter().for_each(|n| s.warn(n));
    let how = if keep && !grows {
        let by =
            cut.as_ref().map_or_else(|| "a card no condition names".to_string(), |c| format!("cutting or adding {c}"));
        format!("the deck kept at {} cards by {by}", main.len())
    } else {
        "the deck's size changing".to_string()
    };
    s.say(format!("  method: exact at every step; {how}"));
    s.warn_all(&read);
    sweep_answer(s, &read, &sweep, (&goal, also.as_ref()), keep)
}

fn sweep_answer(
    mut s: Study,
    read: &DeckRead,
    sweep: &Sweep,
    (goal, also): (&Goal, Option<&Goal>),
    keep: bool,
) -> Result<Answer, String> {
    let steps = &sweep.steps;
    // The group's token, looked for in every step: a sweep that begins at none of the group has none in its first (B137).
    let token = steps.iter().find_map(|(_, d)| d.iter().find(|c| c.starts_with('\u{27e8}')).cloned());
    let mut standing = match &token {
        None => read.grouped(read.groups.clone()),
        Some(token) => {
            let g = token.strip_prefix('\u{27e8}').unwrap_or(token);
            let g = g.strip_suffix('\u{27e9}').unwrap_or(g);
            let one =
                |(k, v): &(String, Set<String>)| (k.clone(), if k == g { Set(vec![token.clone()]) } else { v.clone() });
            read.grouped(read.groups.iter().map(one).collect())
        }
    };
    let mut odds = |g: &Goal, hand: i32| -> Result<Vec<f64>, String> {
        steps
            .iter()
            .map(|(_, d)| {
                let r = standing.resolve(std::slice::from_ref(g), d, false)?;
                odds_of(&counter(d, &r.sets)?, &r.goals[0], hand)
            })
            .collect()
    };
    let first = odds(goal, FIRST)?;
    let second = odds(goal, SECOND)?;
    let also_first = also.map(|a| odds(a, FIRST)).transpose()?;
    let also = also.zip(also_first.as_ref());
    for (i, (label, d)) in steps.iter().enumerate() {
        let step = if i > 0 { format!(" ({})", points(first[i] - first[i - 1])) } else { String::new() };
        let beside = also.map(|(g, p)| format!(", \u{201c}{}\u{201d} {}", g.text, pct(p[i]))).unwrap_or_default();
        s.say(format!(
            "  {label}: first {}{step}, second {}{beside} \u{2014} {} cards",
            pct(first[i]),
            pct(second[i]),
            d.len()
        ));
    }
    let named = also.map(|(g, _)| format!("\u{201c}{}\u{201d} first", g.text)).unwrap_or_default();
    let cut = |xs: &[f64]| xs.iter().map(|p| pc(*p)).collect::<Vec<_>>();
    let mut series = vec![("Going first (5)", cut(&first)), ("Going second (6)", cut(&second))];
    series.extend(also.map(|(_, p)| (named.as_str(), cut(p))));
    let labels: Vec<String> = steps.iter().map(|(l, _)| l.clone()).collect();
    let kept = if keep { format!("; the deck kept at {}.", read.main.len()) } else { ".".to_string() };
    s.chart(
        &Drawn {
            id: &format!("ratios-{}", slug(&sweep.what)),
            title: &format!("\u{201c}{}\u{201d} by {}", goal.text, sweep.what),
            kind: Type::Line,
            unit: "%",
            note: &format!("Exact at every step{kept}"),
        },
        &labels,
        series,
    );
    let sizes = steps.iter().filter_map(|(_, d)| whole(d.len())).collect();
    Ok(s.done(obj([
        ("steps", Some(strs(&labels))),
        ("first", Some(nums(&first))),
        ("second", Some(nums(&second))),
        ("alsoFirst", also_first.as_ref().map(|p| nums(p))),
        ("sizes", Some(Element::Array(sizes))),
    ])))
}

fn as_double(e: &Element) -> Option<f64> {
    content(Some(e)).and_then(kotlin::to_double_or_null)
}

fn ints(items: &[Element]) -> Vec<i32> {
    items.iter().filter_map(as_double).map(double_to_int).collect()
}

/// Which turn a goal is scored on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    First,
    Second,
    Both,
}

impl Turn {
    fn of(self, first: f64, second: f64) -> f64 {
        match self {
            Self::First => first,
            Self::Second => second,
            Self::Both => f64::midpoint(first, second),
        }
    }

    fn going(self, mean: &str) -> String {
        match self {
            Self::First => "going first".to_string(),
            Self::Second => "going second".to_string(),
            Self::Both => mean.to_string(),
        }
    }
}

/// What `optimize` was asked, checked.
struct Asked {
    names: Vec<String>,
    ranges: Vec<(i32, i32)>,
    sizes: Vec<i32>,
    turn: Turn,
    goal: Goal,
    versus: Option<Goal>,
}

fn asked(args: &Object) -> Result<Asked, String> {
    let Some(Element::Object(roles)) = args.get("roles") else {
        return Err(
            "optimize needs roles, like roles: {\"Starters\": [8, 15], \"Hand traps\": [9, 12], \"Bricks\": 2}"
                .to_string(),
        );
    };
    let names: Vec<String> = roles.keys().map(str::to_string).collect();
    if names.is_empty() || names.len() > 8 {
        return Err("give 1 to 8 roles".to_string());
    }
    let range = |(k, v): (&str, &Element)| match v {
        Element::Array(items) => match ints(items)[..] {
            [low, high] if (0..=high).contains(&low) => Ok((low, high)),
            _ => Err(format!("roles.{k} is [min, max], like [8, 15]")),
        },
        one => as_double(one)
            .map(|n| (double_to_int(n), double_to_int(n)))
            .ok_or_else(|| format!("roles.{k} is a count or [min, max]")),
    };
    let ranges = roles.entries().map(range).collect::<Result<_, _>>()?;
    let sizes = match args.get("size") {
        None => vec![40],
        Some(Element::Array(items)) => match ints(items)[..] {
            [low, high] if (40..=high).contains(&low) && high <= 60 => (low..=high).collect(),
            _ => return Err("size is 40\u{2013}60, or [40, 42]".to_string()),
        },
        Some(Element::Object(_)) => return Err("size is a number or [min, max]".to_string()),
        Some(one) => {
            let n = as_double(one).map_or(40, double_to_int);
            if !(40..=60).contains(&n) {
                return Err("size is 40\u{2013}60".to_string());
            }
            vec![n]
        }
    };
    let turn = match str_of(args, "turn").map(kotlin::lowercase).as_deref() {
        Some("first") => Turn::First,
        Some("second") => Turn::Second,
        None | Some("both") => Turn::Both,
        Some(_) => return Err("turn is first, second or both".to_string()),
    };
    let goal = goals::parse(
        str_of(args, "goal").ok_or("optimize needs a goal over the roles, like goal: 'Starters>=1 & Hand traps>=1'")?,
    )?;
    let versus = str_of(args, "versus").map(goals::parse).transpose()?;
    Ok(Asked { names, ranges, sizes, turn, goal, versus })
}

/// A goal's odds over the roles, going first and second.
fn role_odds(names: &[String], g: &Goal) -> Result<[RoleOdds; 2], String> {
    let words = g.words();
    let role = |p: &str| {
        names
            .iter()
            .position(|n| kotlin::equals_ignore_case(n, kotlin::trim(p)))
            .ok_or_else(|| format!("\u{201c}{p}\u{201d} is not a role \u{2014} the roles are {}", names.join(", ")))
    };
    let long: Vec<LongName<usize>> =
        names.iter().enumerate().filter_map(|(i, n)| LongName::of(n, || vec![i])).collect();
    let sets = words
        .iter()
        .map(|w| {
            let one = |p: &str| role(&unquoted(p)).map(|i| vec![i]);
            any_of(kotlin::trim(w))
                .map_or_else(|| role(w).map(|i| vec![i]), |list| name_list::read(&list, &long, one).map(distinct))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let low: Vec<String> = words.iter().map(|w| kotlin::lowercase(w)).collect();
    let bound = |c: &goals::Clause| Bound {
        set: low.iter().position(|w| *w == kotlin::lowercase(&c.word)).unwrap_or(0),
        min: c.min,
        max: c.max,
    };
    let goal: Vec<Vec<Bound>> = g.any.iter().map(|all| all.iter().map(bound).collect()).collect();
    Ok([FIRST, SECOND].map(|h| RoleOdds::new(names.len(), &sets, &goal, h)))
}

struct Scored {
    first: f64,
    second: f64,
    score: f64,
}

fn score(o: &[RoleOdds; 2], counts: &[i32], size: i32, turn: Turn) -> Scored {
    let (first, second) = (o[0].probability(counts, size), o[1].probability(counts, size));
    Scored { first, second, score: turn.of(first, second) }
}

struct Tried {
    counts: Vec<i32>,
    size: i32,
    a: Scored,
    b: Option<f64>,
}

impl Tried {
    fn against(&self) -> f64 {
        self.b.unwrap_or(0.0)
    }

    fn said(&self, names: &[String]) -> String {
        in_line(&self.counts, names)
    }

    fn cells(&self) -> Vec<String> {
        self.counts.iter().map(ToString::to_string).chain([self.size.to_string()]).collect()
    }

    fn answer(&self, names: &[String]) -> Element {
        let counts = names.iter().zip(&self.counts).map(|(n, k)| (n.as_str(), Element::literal(k.to_string())));
        obj([
            ("counts", Some(entries(counts))),
            ("size", whole(self.size)),
            ("first", real(self.a.first)),
            ("second", real(self.a.second)),
            ("score", real(self.a.score)),
            ("versus", self.b.and_then(real)),
        ])
    }
}

fn in_line(counts: &[i32], names: &[String]) -> String {
    counts.iter().zip(names).map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ")
}

/// The most decks tried in one asking. Kotlin runs out of its own memory past it, and says so; here that would be the end of
/// the app.
const MOST_TRIED: usize = 2_000_000;

/// What is done with each deck gone through, by its counts and its size.
type Met<'a> = &'a mut dyn FnMut(&[i32], i32) -> Result<(), String>;

fn every_deck(q: &Asked, odds: &[RoleOdds; 2], versus: Option<&[RoleOdds; 2]>) -> Result<Vec<Tried>, String> {
    fn rec(q: &Asked, c: &mut Vec<i32>, met: Met<'_>) -> Result<(), String> {
        let held = c.iter().fold(0_i32, |a, b| a.wrapping_add(*b));
        let Some((low, high)) = q.ranges.get(c.len()) else {
            return q.sizes.iter().filter(|size| held <= **size).try_for_each(|size| met(c, *size));
        };
        // No more of a role than the deck still has room for, where there is a range of them to go through.
        let through = q.ranges.iter().all(|(low, _)| *low >= 0) && q.ranges.iter().any(|(low, high)| low < high);
        let room = q.sizes.iter().max().filter(|_| through).map_or(i32::MAX, |size| size.saturating_sub(held));
        for x in *low..=(*high).min(room) {
            c.push(x);
            rec(q, c, met)?;
            c.pop();
        }
        Ok(())
    }
    let mut out = Vec::new();
    rec(q, &mut Vec::new(), &mut |c, size| {
        if out.len() >= MOST_TRIED {
            return Err("that is more decks than can be tried: narrow the ranges".to_string());
        }
        let b = versus.map(|o| score(o, c, size, q.turn).score);
        out.push(Tried { counts: c.to_vec(), size, a: score(odds, c, size, q.turn), b });
        Ok(())
    })?;
    Ok(out)
}

/// The decks no other beats on both goals, by the first.
fn frontier(tried: &[Tried]) -> Vec<&Tried> {
    let beaten = |t: &Tried| {
        tried.iter().any(|o| {
            o.a.score >= t.a.score && o.against() >= t.against() && (o.a.score > t.a.score || o.against() > t.against())
        })
    };
    let mut out: Vec<&Tried> = tried.iter().filter(|t| !beaten(t)).collect();
    out.sort_by(|a, b| a.a.score.total_cmp(&b.a.score));
    distinct_by(out, |t| (pc(t.a.score).to_bits(), pc(t.against()).to_bits()))
}

/// `HandInstruments.optimize`.
///
/// # Errors
///
/// The roles, the size, the turn or a goal does not read, or no deck fits.
pub fn optimize(args: &Object, host: &dyn WorldHost) -> Result<Answer, String> {
    let q = asked(args)?;
    let odds = role_odds(&q.names, &q.goal)?;
    let against = q.versus.as_ref().map(|v| role_odds(&q.names, v)).transpose()?;
    let wide = |(low, high): &(i32, i32)| i64::from(high.wrapping_sub(*low).wrapping_add(1));
    let sizes = i64::from(as_int(q.sizes.len()));
    let combos = q.ranges.iter().fold(1_i64, |a, r| a.wrapping_mul(wide(r))).wrapping_mul(sizes);
    if combos > 300_000 {
        return Err(format!("that is {combos} decks to try: narrow the roles' ranges (at most 300,000)"));
    }
    let tried = every_deck(&q, &odds, against.as_ref())?;
    if tried.is_empty() {
        return Err("no deck fits: the roles' minimums hold more cards than the deck".to_string());
    }
    let top = times(int(args, "top").unwrap_or(10).clamp(1, 50));
    let mut best: Vec<&Tried> = tried.iter().collect();
    best.sort_by(|a, b| b.a.score.total_cmp(&a.a.score));
    let mut s = Study::default();
    s.say(format!(
        "optimize: which role counts give the best chance of \u{201c}{}\u{201d} ({})?",
        q.goal.text,
        q.turn.going("the mean of going first and second")
    ));
    s.say(format!(
        "  method: every one of {} decks tried exactly (deck sizes {}; the rest of each deck is cards in no role)",
        tried.len(),
        q.sizes.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
    ));
    let lead = best[0];
    s.say(format!(
        "  best: {} in {}: first {}, second {}",
        lead.said(&q.names),
        lead.size,
        pct(lead.a.first),
        pct(lead.a.second)
    ));
    // The deck's own counts, where its groups are the roles.
    if let Some(read) = str_of(args, "deck").and_then(|_| deck_for(args, host).ok()) {
        let held = |n: &String| {
            let group = group_named(&read.groups, n);
            as_int(group.map_or(0, |(_, g)| read.main.iter().filter(|c| g.0.contains(c)).count()))
        };
        let now: Vec<i32> = q.names.iter().map(held).collect();
        let yours = score(&odds, &now, as_int(read.main.len()), q.turn);
        s.say(format!(
            "  your deck now: {}: first {}, second {}",
            in_line(&now, &q.names),
            pct(yours.first),
            pct(yours.second)
        ));
    }
    s.stat(
        "optimize-best",
        &format!("Best for \u{201c}{}\u{201d}", q.goal.text),
        [
            &pct(lead.a.score),
            &format!("{} in {}", lead.said(&q.names), lead.size),
            &format!("first {}, second {}", pct(lead.a.first), pct(lead.a.second)),
        ],
        &format!("Exact over {} decks.", tried.len()),
    );
    let heads = |more: [&str; 3]| q.names.iter().cloned().chain(owned(&more)).collect::<Vec<_>>();
    s.table(
        &Tabled {
            id: "optimize-top",
            title: &format!("The best {} decks", top.min(best.len())),
            note: &format!("Exact; ranked by {}.", q.turn.going("the mean")),
            cards: &[],
        },
        heads(["Size", "First", "Second"]),
        best.iter()
            .take(top)
            .map(|t| t.cells().into_iter().chain([pct(t.a.first), pct(t.a.second)]).collect())
            .collect(),
    );
    let edge = if q.versus.is_some() { frontier(&tried) } else { Vec::new() };
    if let Some(versus) = &q.versus {
        frontier_boards(&mut s, &q, versus, &tried, &edge)?;
    }
    let all = |ts: &mut dyn Iterator<Item = &&Tried>| Element::Array(ts.map(|t| t.answer(&q.names)).collect());
    Ok(s.done(obj([
        ("tried", whole(tried.len())),
        ("best", Some(all(&mut best.iter().take(top)))),
        ("frontier", Some(all(&mut edge.iter()))),
    ])))
}

fn frontier_boards(s: &mut Study, q: &Asked, versus: &Goal, tried: &[Tried], edge: &[&Tried]) -> Result<(), String> {
    let goal = &q.goal;
    s.say(format!(
        "  the frontier between \u{201c}{}\u{201d} and \u{201c}{}\u{201d}: {} decks where neither can rise without the other falling",
        goal.text,
        versus.text,
        edge.len()
    ));
    let room = MAX_POINTS.checked_sub(edge.len()).ok_or_else(|| {
        format!("Requested element count {} is less than zero.", as_int(MAX_POINTS) - as_int(edge.len()))
    })?;
    let point = |t: &Tried, label: String| Point { x: pc(t.a.score), y: pc(t.against()), label };
    let counts = |t: &Tried| t.counts.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
    let chart = WorldChart::Scatter(Scatter {
        title: String::new(),
        x: goal.text.clone(),
        y: versus.text.clone(),
        series: vec![
            Cloud {
                name: "every deck".to_string(),
                points: tried.iter().take(room).map(|t| point(t, String::new())).collect(),
            },
            Cloud { name: "the frontier".to_string(), points: edge.iter().map(|t| point(t, counts(t))).collect() },
        ],
    });
    s.board(
        "optimize-frontier",
        &format!("\u{201c}{}\u{201d} against \u{201c}{}\u{201d}", goal.text, versus.text),
        BoardKind::Chart,
        chart.encode(),
        "Exact for every deck tried; the frontier is the decks no other beats on both.",
    );
    let heads = q.names.iter().cloned().chain(["Size".to_string(), take(&goal.text, 30), take(&versus.text, 30)]);
    s.table(
        &Tabled {
            id: "optimize-frontier-table",
            title: "The frontier",
            note: "Each a deck where one goal can rise only by the other falling.",
            cards: &[],
        },
        heads.collect(),
        edge.iter()
            .take(30)
            .map(|t| t.cells().into_iter().chain([pct(t.a.score), pct(t.against())]).collect())
            .collect(),
    );
    Ok(())
}

/// `HandInstruments.draws`.
///
/// # Errors
///
/// No deck, no condition, or `extra` no number.
pub fn draws(args: &Object, host: &dyn WorldHost) -> Result<Answer, String> {
    let mut read = deck_for(args, host)?;
    let goals = match str_of(args, "target") {
        Some(t) => vec![goals::parse(&format!("\"{t}\">=1"))?],
        None => conditions_of(args, &read)?,
    };
    let turns = int(args, "turns").unwrap_or(5).clamp(1, 20);
    let extra: Vec<i32> = match args.get("extra") {
        None => vec![0; times(turns)],
        Some(Element::Array(items)) => {
            let n = |i: usize| items.get(i).and_then(as_double).map_or(0, double_to_int);
            (0..times(turns)).map(n).collect()
        }
        Some(Element::Object(_)) => return Err("extra is a number, or a list per turn".to_string()),
        Some(one) => vec![as_double(one).map_or(0, double_to_int); times(turns)],
    };
    let mut s = Study::default();
    let asked: Vec<String> = goals.iter().map(|g| format!("\u{201c}{}\u{201d}", g.text)).collect();
    s.say(format!(
        "draws: {} \u{2014} by each of my turns, how often have I seen {}?",
        read.entry.name,
        asked.join(" / ")
    ));
    let plus = if extra.iter().any(|n| *n > 0) {
        let each = extra.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
        format!("; plus extra cards seen: {each}")
    } else {
        String::new()
    };
    s.say(format!(
        "  method: exact; going first sees 5 then a card a turn from turn 2, going second 6 then a card a turn{plus}"
    ));
    let main = read.main.clone();
    let resolved = read.resolve(&goals, &main, true)?;
    s.warn_all(&read);
    let hands = counter(&main, &resolved.sets)?;
    let seen = |from: i32, t: i32| {
        let more = extra.iter().take(times(t)).fold(0_i32, |a, b| a.wrapping_add(*b));
        (from + t - 1).wrapping_add(more)
    };
    let labels: Vec<String> = (1..=turns).map(|t| format!("T{t}")).collect();
    let mut out: Vec<(&Goal, Vec<f64>, Vec<f64>)> = Vec::new();
    for (g, b) in goals.iter().zip(&resolved.goals) {
        let by = |from: i32| (1..=turns).map(|t| odds_of(&hands, b, seen(from, t))).collect::<Result<Vec<_>, _>>();
        let (first, second) = (by(FIRST)?, by(SECOND)?);
        let line = |xs: &[f64]| xs.iter().map(|p| pct(*p)).collect::<Vec<_>>().join(" \u{2192} ");
        s.say(format!("  {}: first {}; second {}", g.text, line(&first), line(&second)));
        out.push((g, first, second));
    }
    for (i, (g, first, second)) in out.iter().enumerate() {
        let cut = |xs: &[f64]| xs.iter().map(|p| pc(*p)).collect::<Vec<_>>();
        s.chart(
            &Drawn {
                id: &format!("draws-{}", i + 1),
                title: &format!("\u{201c}{}\u{201d} by turn", g.text),
                kind: Type::Line,
                unit: "%",
                note: "Exact: the chance of having seen it by each of your turns.",
            },
            &labels,
            vec![("Going first", cut(first)), ("Going second", cut(second))],
        );
    }
    let heads = labels.iter().flat_map(|l| [format!("{l} first"), format!("{l} second")]).take(18);
    let cells = |(g, first, second): &(&Goal, Vec<f64>, Vec<f64>)| {
        let each = first.iter().zip(second).flat_map(|(a, b)| [pct(*a), pct(*b)]).take(18);
        std::iter::once(g.text.clone()).chain(each).collect()
    };
    s.table(
        &Tabled { id: "draws-table", title: "Seen by turn", note: "Exact.", cards: &[] },
        std::iter::once("Condition".to_string()).chain(heads).collect(),
        out.iter().map(cells).collect(),
    );
    let one = |(g, first, second): &(&Goal, Vec<f64>, Vec<f64>)| {
        obj([("condition", said(&g.text)), ("first", Some(nums(first))), ("second", Some(nums(second)))])
    };
    Ok(s.done(Element::Array(out.iter().map(one).collect())))
}

fn combos_given(items: &[Element]) -> Result<Vec<(String, Vec<String>)>, String> {
    let one = |e: &Element| {
        let o = e.as_object().ok_or("each combo is {name, needs: [cards or groups]}")?;
        let name = str_of(o, "name");
        let Some(Element::Array(needs)) = o.get("needs") else {
            return Err(format!(
                "combo \u{201c}{}\u{201d} needs needs: a list of cards or groups",
                name.unwrap_or("null")
            ));
        };
        let needs: Vec<String> = needs.iter().filter_map(|n| content(Some(n))).map(str::to_string).collect();
        Ok((name.map_or_else(|| needs.join(" + "), str::to_string), needs))
    };
    items.iter().map(one).collect()
}

/// `HandInstruments.combos`.
///
/// # Errors
///
/// No deck, no combo, or a need that is neither a card nor a group.
pub fn combos(args: &Object, host: &dyn WorldHost) -> Result<Answer, String> {
    let read = deck_for(args, host)?;
    let given = match args.get("combos") {
        Some(Element::Array(items)) => combos_given(items)?,
        _ => host.combos(&read.entry.id).into_iter().map(|c| (c.name, c.needs)).collect(),
    };
    if given.is_empty() {
        return Err("no combos: give combos: [{name: 'Ash line', needs: ['Snake-Eye Ash', 'Starters']}], or save combos at the Duel table".to_string());
    }
    if given.len() > 12 {
        return Err("at most 12 combos at once".to_string());
    }
    let mut s = Study::default();
    s.say(format!(
        "combos: {} \u{2014} how often do I open every card each combo needs, and any of them?",
        read.entry.name
    ));
    s.say("  method: exact; a combo's needs are filled by different cards (Hall's theorem turns that into counts)");
    // Every need resolved, then each combo as at-least clauses on unions of its needs.
    let clauses = given
        .iter()
        .map(|(_, needs)| {
            let members = needs.iter().map(|n| read.members(n).map(Set)).collect::<Result<Vec<_>, _>>()?;
            hall(&counted(&members))
        })
        .collect::<Result<Vec<_>, String>>()?;
    s.warn_all(&read);
    let sets = distinct(clauses.iter().flatten().map(|(set, _)| set.clone()));
    let bound = |(set, n): &(Set<String>, i32)| Bound {
        set: sets.iter().position(|x| x == set).unwrap_or(0),
        min: *n,
        max: NO_MAX,
    };
    let goals: Vec<Vec<Bound>> = clauses.iter().map(|c| c.iter().map(bound).collect()).collect();
    let named: Vec<Vec<String>> = sets.iter().map(|x| x.0.clone()).collect();
    let hands = counter(&read.main, &named)?;
    let both = |g: &[Vec<Bound>]| Ok::<_, String>([odds_of(&hands, g, FIRST)?, odds_of(&hands, g, SECOND)?]);
    let each = goals.iter().map(|g| both(std::slice::from_ref(g))).collect::<Result<Vec<_>, _>>()?;
    let any = both(&goals)?;
    let mut adds = Vec::new();
    for i in 0..goals.len() {
        let without: Vec<Vec<Bound>> =
            goals.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, g)| g.clone()).collect();
        adds.push(any[0] - if without.is_empty() { 0.0 } else { odds_of(&hands, &without, FIRST)? });
    }
    for (i, (name, _)) in given.iter().enumerate() {
        s.say(format!(
            "  {name}: first {}, second {}; adds {} to opening any",
            pct(each[i][0]),
            pct(each[i][1]),
            points(adds[i])
        ));
    }
    s.say(format!("  any of them: first {}, second {}", pct(any[0]), pct(any[1])));
    s.stat(
        "combos-any",
        "Opens a combo",
        [
            &pct(any[0]),
            &format!("going first; {} going second", pct(any[1])),
            &format!("any of {} combos", given.len()),
        ],
        "Exact.",
    );
    let cells = |(i, (name, needs)): (usize, &(String, Vec<String>))| {
        vec![name.clone(), needs.join(" + "), pct(each[i][0]), pct(each[i][1]), points(adds[i])]
    };
    s.table(
        &Tabled {
            id: "combos-table",
            title: "Each combo",
            note: "Exact. 'Adds to any': how much lower the chance of opening any combo would be without this one.",
            cards: &[],
        },
        owned(&["Combo", "Needs", "First", "Second", "Adds to any"]),
        given.iter().enumerate().map(cells).collect(),
    );
    let one = |(i, (name, _)): (usize, &(String, Vec<String>))| {
        obj([("name", said(name)), ("first", real(each[i][0])), ("second", real(each[i][1])), ("adds", real(adds[i]))])
    };
    Ok(s.done(obj([
        ("combos", Some(Element::Array(given.iter().enumerate().map(one).collect()))),
        ("anyFirst", real(any[0])),
        ("anySecond", real(any[1])),
    ])))
}

/// A side plan's cards under `key`: a list of names, each with its copies before it or not, or copies by name.
fn planned(args: &Object, key: &str, read: &DeckRead) -> Result<Vec<String>, String> {
    static COPIES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)\s*x?\s+(.+)$", false));
    let known = |raw: &str, hint: bool| {
        read.canonical(raw).ok_or_else(|| {
            let near = if hint { meant(read.suggest(raw)) } else { String::new() };
            format!("{key}: no card \u{201c}{raw}\u{201d}{near}")
        })
    };
    let mut out = Vec::new();
    match args.get(key) {
        None => {}
        Some(Element::Array(items)) => {
            for t in items.iter().filter_map(|e| content(Some(e))).map(kotlin::trim) {
                let counted = COPIES.find(t).filter(|_| read.canonical(t).is_none());
                let (n, raw) = match &counted {
                    Some(m) => {
                        let n = m.group(1);
                        (kotlin::to_int(n).map_err(|_| format!("For input string: \"{n}\""))?, m.group(2))
                    }
                    None => (1, t),
                };
                many(n)?;
                out.extend(std::iter::repeat_n(known(raw, true)?, times(n)));
            }
        }
        Some(Element::Object(o)) => {
            for (raw, n) in o.entries() {
                let name = known(raw, false)?;
                let n = as_double(n).map_or(1, double_to_int);
                if n < 0 {
                    return Err(format!("Illegal Capacity: {n}"));
                }
                many(n)?;
                out.extend(std::iter::repeat_n(name, times(n)));
            }
        }
        Some(_) => {
            return Err(format!("{key} is a list like ['2 Called by the Grave'] or {{card: copies}}"));
        }
    }
    Ok(out)
}

/// `HandInstruments.siding`.
///
/// `deckFor` reads `out` and `in` too, as a change to study the deck with: a list is taken out before this reads it.
/// Kotlin's.
///
/// # Errors
///
/// No deck, no plan, or one the deck does not hold.
pub fn siding(args: &Object, host: &dyn WorldHost) -> Result<Answer, String> {
    // The deck as it is: `out` and `in` are the plan here, read below in every form, and no change to the deck studied.
    let mut asked = Object::default();
    for (key, value) in args.entries().filter(|(key, _)| !["out", "in"].contains(key)) {
        asked.push(key, value.clone());
    }
    let mut read = deck_for(&asked, host)?;
    let out = planned(args, "out", &read)?;
    let into = planned(args, "in", &read)?;
    if out.is_empty() && into.is_empty() {
        return Err(
            "siding needs out and in, like out: ['2 Called by the Grave'], in: ['2 Droll & Lock Bird']".to_string()
        );
    }
    let main = read.main.clone();
    let mut after = main.clone();
    for n in &out {
        let at = after
            .iter()
            .position(|c| c == n)
            .ok_or_else(|| format!("out: there are not that many \u{201c}{n}\u{201d} in the Main Deck"))?;
        after.remove(at);
    }
    let mut side: Vec<String> = read.entry.deck.side.iter().map(|id| read.name(*id)).collect();
    let mut s = Study::default();
    for n in &into {
        match side.iter().position(|c| c == n) {
            Some(at) => drop(side.remove(at)),
            None => s.warn(&format!("in: \u{201c}{n}\u{201d} is not in the Side Deck (counted anyway)")),
        }
    }
    after.extend(into.iter().cloned());
    if after.len() != main.len() {
        s.warn(&format!("the deck goes from {} to {} cards", main.len(), after.len()));
    }
    let goals = conditions_of(args, &read)?;
    // A card brought in that no condition names counts toward nothing: said, so a flat answer is read as the
    // condition's, not the card's.
    let named: Vec<String> = read.resolve(&goals, &main, false)?.sets.into_iter().flatten().collect();
    for n in distinct(into.iter().cloned()).iter().filter(|n| !named.contains(n)) {
        s.warn(&format!(
            "in: \u{201c}{n}\u{201d} is in no group or card a condition names: it counts toward nothing here"
        ));
    }
    s.say(format!(
        "siding: {} \u{2014} out {}; in {}. What does it do to each condition?",
        read.entry.name,
        counts_in_line(&counted(&out)),
        counts_in_line(&counted(&into))
    ));
    s.say("  method: exact, before and after, going first and second");
    let mut rows = Vec::new();
    let mut answers = Vec::new();
    for g in &goals {
        let mut both = |deck: &[String]| -> Result<[f64; 2], String> {
            let r = read.resolve(std::slice::from_ref(g), deck, false)?;
            let c = counter(deck, &r.sets)?;
            Ok([odds_of(&c, &r.goals[0], FIRST)?, odds_of(&c, &r.goals[0], SECOND)?])
        };
        let (b, a) = (both(&main)?, both(&after)?);
        let said_of = |k: usize| [pct(b[k]), pct(a[k]), points(a[k] - b[k])];
        let (first, second) = (said_of(0), said_of(1));
        s.say(format!(
            "  {}: first {} \u{2192} {} ({}), second {} \u{2192} {} ({})",
            g.text, first[0], first[1], first[2], second[0], second[1], second[2]
        ));
        rows.push(std::iter::once(g.text.clone()).chain(first).chain(second).collect());
        answers.push(obj([
            ("condition", said(&g.text)),
            ("beforeFirst", real(b[0])),
            ("afterFirst", real(a[0])),
            ("beforeSecond", real(b[1])),
            ("afterSecond", real(a[1])),
        ]));
    }
    s.table(
        &Tabled { id: "siding", title: "The side plan, before and after", note: "Exact.", cards: &[] },
        owned(&["Condition", "First before", "First after", "Change", "Second before", "Second after", "Change"]),
        rows,
    );
    Ok(s.done(Element::Array(answers)))
}
