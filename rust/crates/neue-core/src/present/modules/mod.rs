//! `core/present/modules/Modules.kt`: slides made from the app's data or from what a creator picks: ordinary elements
//! that remember how they were made, so a refresh makes them again and leaves what was changed by hand.
//!
//! Every element is anchored to the stage, and its id is its slide's and a slot, so a refresh finds what it made.
//!
//! Parity lane: `present-modules`.

use crate::kotlin;
use crate::kotlin::random::Random;
use crate::kotlinx::{self, Map};
use crate::layout::{float, min, narrow};
use crate::present::present_codec::JSON;
use crate::present::present_model::{
    Anim, Chart, ChartSeries, DeckFocus, Element, Fill, ModuleRef, Para, Run, RunStyle, Slide, Stat, Stroke,
};
use crate::present::slide_layouts::present_ids;
use crate::present::{Thrown, get, not_blank, put, round_double, size};
use crate::{kotlinx_class, present_class};

present_class! {
    /// `Pick`: a card picked by hand, with why.
    Pick {
        needs {
            /// The card.
            "card" => card: i32,
        }
        has {
            /// Why.
            "note" => note: String = String::new(),
        }
    }
}

present_class! {
    /// `SideTurn`: one turn's siding, each copy listed.
    SideTurn {
        needs {}
        has {
            /// What comes out.
            "out" => out: Vec<i32> = Vec::new(),
            /// What goes in.
            "into" => into: Vec<i32> = Vec::new(),
            /// Why.
            "note" => note: String = String::new(),
        }
    }
}

present_class! {
    /// `SideMatchup`: a siding plan against one deck.
    SideMatchup {
        needs {
            /// The deck.
            "name" => name: String,
        }
        has {
            /// Going first.
            "first" => first: SideTurn = SideTurn::new(),
            /// Going second.
            "second" => second: SideTurn = SideTurn::new(),
            /// About the matchup.
            "note" => note: String = String::new(),
            /// The cards that stand for it.
            "covers" => covers: Vec<i32> = Vec::new(),
        }
    }
}

present_class! {
    /// `MatchRow`: one opponent's practice record: rates from 0 to 1 with how many games each.
    MatchRow {
        needs {
            /// The opponent.
            "name" => name: String,
        }
        has {
            /// Won going first.
            "first" => first: f64 = 0.0,
            /// Of how many.
            "firstGames" => first_games: i32 = 0,
            /// Won going second.
            "second" => second: f64 = 0.0,
            /// Of how many.
            "secondGames" => second_games: i32 = 0,
            /// Won in game one.
            "game1" => game1: f64 = 0.0,
            /// Of how many.
            "game1Games" => game1_games: i32 = 0,
            /// Won after siding.
            "postSide" => post_side: f64 = 0.0,
            /// Of how many.
            "postSideGames" => post_side_games: i32 = 0,
            /// Won in all.
            "all" => all: f64 = 0.0,
            /// Of how many.
            "games" => games: i32 = 0,
            /// Its share of the field, percent.
            "share" => share: Option<i32> = None,
        }
    }
}

present_class! {
    /// `RoundRow`: one round of an event.
    RoundRow {
        needs {
            /// Which.
            "round" => round: i32,
            /// Against what.
            "opponent" => opponent: String,
            /// How it went.
            "result" => result: String,
        }
        has {}
    }
}

present_class! {
    /// `Shoutout`: someone to thank.
    Shoutout {
        needs {}
        has {
            /// Their logo, in the presentation's media folder.
            "media" => media: Option<String> = None,
            /// Their name.
            "name" => name: String = String::new(),
            /// Their handle.
            "handle" => handle: String = String::new(),
            /// A line about them.
            "line" => line: String = String::new(),
        }
    }
}

kotlinx_class! {
    /// `GroupOdds`: how often a group shows up in the opening hand.
    #[derive(Debug, Clone)]
    pub struct GroupOdds {
        /// The group.
        "name" => pub name: String,
        /// Going first.
        "opening" => pub opening: f64,
        /// Going second.
        "openingSecond" => pub opening_second: f64,
        /// How many cards it holds.
        "count" => pub count: i32,
        /// Its colour's index.
        "color" => pub color: i32 = 0,
    }
}

present_class! {
    /// `ModuleInput`: what a module is made from, read from the app or picked by hand.
    ModuleInput {
        needs {}
        has {
            /// The slide's title.
            "title" => title: String = String::new(),
            /// The line under it.
            "subtitle" => subtitle: String = String::new(),
            /// Siding plans.
            "matchups" => matchups: Vec<SideMatchup> = Vec::new(),
            /// The practice record.
            "rows" => rows: Vec<MatchRow> = Vec::new(),
            /// The match win to expect against the field, 0 to 1.
            "expected" => expected: Option<f64> = None,
            /// The cards that won games.
            "strong" => strong: Vec<Pick> = Vec::new(),
            /// The cards that sat dead.
            "weak" => weak: Vec<Pick> = Vec::new(),
            /// Tech choices, or a combo's cards in order.
            "picks" => picks: Vec<Pick> = Vec::new(),
            /// An event's rounds.
            "rounds" => rounds: Vec<RoundRow> = Vec::new(),
            /// Its record.
            "record" => record: String = String::new(),
            /// Where it finished.
            "placement" => placement: String = String::new(),
            /// The people to thank.
            "shoutouts" => shoutouts: Vec<Shoutout> = Vec::new(),
            /// Each group's odds.
            "odds" => odds: Vec<GroupOdds> = Vec::new(),
            /// How many cards are drawn.
            "handSize" => hand_size: i32 = 5,
            /// The deck's ydke code.
            "code" => code: String = String::new(),
            /// Where the data came from.
            "params" => params: Map<String, String> = Map::default(),
        }
    }
}

/// `SIDING`.
pub const SIDING: &str = "SIDING";
/// `MATCHUPS`.
pub const MATCHUPS: &str = "MATCHUPS";
/// `PERFORMERS`.
pub const PERFORMERS: &str = "PERFORMERS";
/// `TOURNAMENT`.
pub const TOURNAMENT: &str = "TOURNAMENT";
/// `SHOUTOUTS`.
pub const SHOUTOUTS: &str = "SHOUTOUTS";
/// `ODDS`.
pub const ODDS: &str = "ODDS";
/// `RATIOS`.
pub const RATIOS: &str = "RATIOS";
/// `GET_THE_DECK`.
pub const GET_THE_DECK: &str = "GET_THE_DECK";
/// `TECH`.
pub const TECH: &str = "TECH";
/// `COMBO`.
pub const COMBO: &str = "COMBO";
/// `DECKLIST`.
pub const DECKLIST: &str = "DECKLIST";
/// `PARAM_MATCHUP`: the matchup a siding slide is about, which a refresh follows.
pub const PARAM_MATCHUP: &str = "matchup";
/// `all`, in the order they are offered.
pub const ALL: [&str; 11] =
    [SIDING, MATCHUPS, PERFORMERS, TOURNAMENT, SHOUTOUTS, ODDS, RATIOS, TECH, COMBO, GET_THE_DECK, DECKLIST];

/// `name(type)`: the word itself for one it does not know.
#[must_use]
pub fn name(kind: &str) -> &str {
    match kind {
        SIDING => "Siding profile",
        MATCHUPS => "Matchup report",
        PERFORMERS => "Strong and weak performers",
        TOURNAMENT => "Tournament report",
        SHOUTOUTS => "Shoutouts",
        ODDS => "Opening odds",
        RATIOS => "The deck by job",
        GET_THE_DECK => "Get the deck",
        TECH => "Tech choices",
        COMBO => "A combo, step by step",
        DECKLIST => "Decklist",
        _ => kind,
    }
}

/// `line(type)`: what it makes, in a line.
#[must_use]
pub fn line(kind: &str) -> &'static str {
    match kind {
        SIDING => "What comes out and goes in, going first and second, per matchup",
        MATCHUPS => "Your practice record against the field, and the match win to expect",
        PERFORMERS => "The cards that won games and the ones that sat dead, with why",
        TOURNAMENT => "An event's rounds, the record and where it finished",
        SHOUTOUTS => "Logos, names and handles of the people to thank",
        ODDS => "How often each group shows up in the opening hand",
        RATIOS => "A chart of how many cards each group holds",
        TECH => "The unusual choices, and the reason for each",
        COMBO => "Cards played one by one, each on a click",
        GET_THE_DECK => "A QR code of the deck for viewers to scan",
        DECKLIST => "The whole list on one slide",
        _ => "",
    }
}

/// `manual(type)`: whether the creator picks what is in it.
#[must_use]
pub fn manual(kind: &str) -> bool {
    [PERFORMERS, SHOUTOUTS, TECH, COMBO].contains(&kind)
}

/// `generate(type, input, now, random)`: the slides it makes.
///
/// # Errors
///
/// The input holds a number that is not finite, which cannot be kept in the slide.
pub fn generate(kind: &str, input: &ModuleInput, now: i64, random: &mut Random) -> Result<Vec<Slide>, Thrown> {
    let mut making = Making { kind, encoded: kotlinx::encode(input, &JSON)?, now, random };
    let or = |other: &'static str| not_blank(&input.title).unwrap_or(other);
    Ok(match kind {
        SIDING if input.matchups.is_empty() => vec![making.siding(input, &SideMatchup::new("No matchups yet"), false)],
        SIDING => input.matchups.iter().map(|m| making.siding(input, m, true)).collect(),
        MATCHUPS => vec![making.slide(or("Matchups"), None, |b| matchups(b, input))],
        PERFORMERS => vec![making.slide(or("Performers"), None, |b| {
            b.title(or("Strong and weak performers"), 0.13);
            b.column("Strong", &input.strong, 0.0, "strong", "@accent3");
            b.column("Weak", &input.weak, 0.52, "weak", "@accent2");
        })],
        TECH => vec![making.slide(or("Tech choices"), None, |b| {
            b.title(or("Tech choices"), 0.13);
            b.picks_with_notes(&input.picks, "tech");
        })],
        COMBO => vec![making.slide(or("The combo"), None, |b| {
            b.title(or("The combo"), 0.13);
            b.combo(&input.picks);
        })],
        TOURNAMENT => vec![making.slide(or("Tournament report"), None, |b| tournament(b, input))],
        SHOUTOUTS => vec![making.slide(or("Shoutouts"), None, |b| {
            b.title(or("Shoutouts"), 0.13);
            b.shoutouts(&input.shoutouts);
        })],
        ODDS => vec![making.slide(or("Opening odds"), None, |b| odds(b, input))],
        RATIOS => vec![making.slide(or("The deck by job"), None, |b| ratios(b, input))],
        GET_THE_DECK => vec![making.slide("Get the deck", None, |b| {
            b.title(or("Get the deck"), 0.13);
            let code = not_blank(&input.code).unwrap_or("ydke://").to_string();
            b.add("qr", Element::QR, [0.04, 0.2, 0.42, 0.74], |e| e.qr = Some(code));
            b.add("how", Element::TEXT, [0.52, 0.24, 0.48, 0.6], |e| {
                e.role = Element::ROLE_BODY.to_string();
                e.v_align = Element::V_MIDDLE.to_string();
                e.paras = vec![
                    Para::plain(
                        "Scan it with Neue Master Tool's Import, or paste the ydke:// code from the description into \
                         your simulator.",
                    ),
                    Para::of("The list is in the description too.", colored("@muted"), Para::ALIGN_LEFT),
                ];
            });
        })],
        DECKLIST => vec![making.slide(or("Decklist"), None, |b| {
            // The title it is listed under is drawn too, in a band as slim as a title allows.
            b.title(or("Decklist"), 0.1);
            b.add("deck", Element::DECK, [0.0, 0.11, 1.0, 0.89], |e| e.focus = Some(DeckFocus::whole()));
        })],
        _ => Vec::new(),
    })
}

fn colored(color: &str) -> RunStyle {
    RunStyle { color: Some(color.to_string()), ..RunStyle::new() }
}

fn bold(color: Option<&str>) -> RunStyle {
    RunStyle { weight: Some(700), color: color.map(String::from), ..RunStyle::new() }
}

fn pct(rate: f64, games: i32) -> String {
    if games == 0 { "\u{2013}".to_string() } else { format!("{}%", round_double(rate * 100.0)) }
}

fn matchups(b: &mut Builder<'_>, input: &ModuleInput) {
    b.title(not_blank(&input.title).unwrap_or("Matchups"), 0.13);
    let rows = &input.rows;
    if rows.is_empty() {
        b.caption("Log practice games on Prep and refresh this slide.", [0.0, 0.3, 1.0, 0.1], "empty", Vec::new());
        return;
    }
    let mut table = vec![["Opponent", "1st", "2nd", "G1", "G2\u{2013}3", "Games"].map(String::from).to_vec()];
    table.extend(rows.iter().take(9).map(|r| {
        vec![
            r.name.clone(),
            pct(r.first, r.first_games),
            pct(r.second, r.second_games),
            pct(r.game1, r.game1_games),
            pct(r.post_side, r.post_side_games),
            r.games.to_string(),
        ]
    }));
    let tall = min(0.83, 0.09 * float(size(table.len())));
    b.add("table", Element::TABLE, [0.0, 0.17, 0.6, tall], |e| e.table = table);
    let shown = || rows.iter().take(6);
    let chart = Chart {
        kind: Chart::BAR.to_string(),
        labels: shown().map(|r| r.name.clone()).collect(),
        series: vec![ChartSeries {
            name: "Win rate".to_string(),
            values: shown().map(|r| narrow(r.all * 100.0)).collect(),
            color: None,
        }],
        max: Some(100.0),
        percent: true,
        groups: None,
    };
    b.add("chart", Element::CHART, [0.64, 0.17, 0.36, 0.52], |e| e.chart = Some(chart));
    if let Some(expected) = input.expected {
        let win = format!("{}%", round_double(expected * 100.0));
        b.add("expected", Element::STAT, [0.64, 0.72, 0.36, 0.28], |e| {
            e.stat = Some(Stat::of(&win, "match win to expect", "against the field, best of three"));
        });
    }
    let games = rows.iter().fold(0_i32, |sum, r| sum.wrapping_add(r.games));
    b.notes = format!("The practice record: {games} games against {} decks.", rows.len());
}

fn tournament(b: &mut Builder<'_>, input: &ModuleInput) {
    b.title(not_blank(&input.title).unwrap_or("Tournament report"), 0.13);
    if let Some(words) = not_blank(&input.subtitle) {
        b.caption(words, [0.0, 0.13, 1.0, 0.07], "sub", Vec::new());
    }
    let mut rounds: Vec<&RoundRow> = input.rounds.iter().collect();
    rounds.sort_by_key(|r| r.round);
    if rounds.is_empty() {
        let words = "Log rounds on Prep's day tab and refresh this slide.";
        b.caption(words, [0.0, 0.3, 0.6, 0.1], "empty", Vec::new());
    } else {
        let mut table = vec![["Round", "Opponent", "Result"].map(String::from).to_vec()];
        table.extend(rounds.iter().map(|r| vec![format!("Round {}", r.round), r.opponent.clone(), r.result.clone()]));
        let tall = min(0.78, 0.085 * float(size(table.len())));
        b.add("rounds", Element::TABLE, [0.0, 0.22, 0.6, tall], |e| e.table = table);
    }
    let record = not_blank(&input.record).unwrap_or("\u{2013}");
    b.add("record", Element::STAT, [0.64, 0.22, 0.36, 0.36], |e| e.stat = Some(Stat::of(record, "the record", "")));
    if let Some(words) = not_blank(&input.placement) {
        b.add("placed", Element::TEXT, [0.64, 0.62, 0.36, 0.3], |e| {
            e.role = Element::ROLE_SUBTITLE.to_string();
            e.paras = vec![Para::of(words, RunStyle::new(), Para::ALIGN_CENTER)];
            e.v_align = Element::V_MIDDLE.to_string();
        });
    }
}

/// How many columns and rows `n` tiles stand in, three across at most.
fn tiled(n: usize) -> (i32, i32) {
    let n = size(n);
    let cols = n.clamp(1, 3);
    (cols, ((n + cols - 1) / cols).max(1))
}

fn odds(b: &mut Builder<'_>, input: &ModuleInput) {
    b.title(not_blank(&input.title).unwrap_or("Opening odds"), 0.13);
    let words = format!("At least one in a {}-card hand going first (and six going second)", input.hand_size);
    b.caption(&words, [0.0, 0.13, 1.0, 0.07], "sub", Vec::new());
    let tiles = &input.odds[..input.odds.len().min(6)];
    let (cols, rows) = tiled(tiles.len());
    let (w, h) = (1.0 / float(cols), 0.76 / float(rows));
    for (i, g) in tiles.iter().enumerate() {
        let i = size(i);
        let stat = Stat {
            value: format!("{}%", round_double(g.opening * 100.0)),
            // Short enough for a third of the stage: the count goes with the name.
            label: format!("{} ({})", g.name, g.count),
            sub: format!("{}% going second", round_double(g.opening_second * 100.0)),
        };
        let trigger = if i == 0 { Anim::ON_CLICK } else { Anim::AFTER_PREVIOUS };
        let build = Anim { duration_ms: 350, ..b.build(Anim::RISE, trigger, i) };
        let place = [float(i % cols) * w + 0.01, 0.23 + float(i / cols) * h, w - 0.02, h - 0.02];
        b.add(&format!("odds{i}"), Element::STAT, place, |e| {
            e.stat = Some(stat);
            e.animations = vec![build];
        });
    }
}

fn ratios(b: &mut Builder<'_>, input: &ModuleInput) {
    b.title(not_blank(&input.title).unwrap_or("The deck by job"), 0.13);
    let parts: Vec<&GroupOdds> = input.odds.iter().filter(|g| g.count > 0).collect();
    let chart = Chart {
        kind: Chart::DONUT.to_string(),
        labels: parts.iter().map(|g| format!("{} ({})", g.name, g.count)).collect(),
        series: vec![ChartSeries {
            name: "Cards".to_string(),
            values: parts.iter().map(|g| float(g.count)).collect(),
            color: None,
        }],
        // Each slice in its group's own colour, as the deck draws it.
        groups: Some(parts.iter().map(|g| g.color).collect()),
        ..Chart::new()
    };
    b.add("donut", Element::CHART, [0.1, 0.17, 0.8, 0.8], |e| e.chart = Some(chart));
}

/// `refresh(old, fresh)`: `old` made again from newer data: what was changed or added by hand stays as it is, and what
/// the module made and nobody touched is replaced.
#[must_use]
pub fn refresh(old: &Slide, fresh: &Slide) -> Slide {
    let made: Vec<&str> = fresh.elements.iter().filter_map(|e| slot_of(&fresh.id, &e.id)).collect();
    // An element of the fresh slide with no slot of it stands for one that has none.
    let kept: Vec<&Element> = old
        .elements
        .iter()
        .filter(|e| e.edited || slot_of(&old.id, &e.id).is_none_or(|slot| !made.contains(&slot)))
        .collect();
    let kept_slots: Vec<&str> = kept.iter().filter_map(|e| slot_of(&old.id, &e.id)).collect();
    let mut elements = Vec::new();
    for e in &fresh.elements {
        match slot_of(&fresh.id, &e.id) {
            Some(slot) if kept_slots.contains(&slot) => {}
            Some(slot) => elements.push(Element { id: format!("{}-{slot}", old.id), ..e.clone() }),
            None => elements.push(e.clone()),
        }
    }
    elements.extend(kept.into_iter().cloned());
    Slide { elements, module: fresh.module.clone(), ..old.clone() }
}

/// `Refreshed`: a module's slide made again, or why it could not be.
#[derive(Debug, Clone, PartialEq)]
pub enum Refreshed {
    /// `Made`.
    Made(Box<Slide>),
    /// `Gone`: the slide is left as it was.
    Gone(String),
}

/// `refreshed(old, made)`: which of the slides the module makes today `old` is, and `old` refreshed from it. A siding
/// slide follows its own matchup, never its title, and says so when that matchup has no plan any more.
#[must_use]
pub fn refreshed(old: &Slide, made: &[Slide]) -> Refreshed {
    let gone = |why: &str| Refreshed::Gone(why.to_string());
    let Some(module) = &old.module else { return gone("This slide was not made by a module.") };
    let linked = |s: &Slide| s.module.as_ref().and_then(|m| get(&m.params, &PARAM_MATCHUP.to_string()).cloned());
    let fresh = if module.kind != SIDING {
        match made.first() {
            Some(fresh) => fresh,
            None => return Refreshed::Gone(format!("{} made nothing from the data there is now.", name(&module.kind))),
        }
    } else if let Some(name) = matchup_of(old) {
        match made.iter().find(|s| linked(s).is_some_and(|m| kotlin::equals_ignore_case(&m, &name))) {
            Some(fresh) => fresh,
            None => {
                return Refreshed::Gone(format!(
                    "\u{201c}{name}\u{201d} has no siding plan any more: it was renamed or deleted on 03 Siding. This \
                     slide was left as it was."
                ));
            }
        }
    } else {
        // The "No matchups yet" slide: the first matchup there is now.
        match made.iter().find(|s| linked(s).is_some()) {
            Some(fresh) => fresh,
            None => return gone("This deck has no siding plans yet. Make them on 03 Siding, then refresh."),
        }
    };
    Refreshed::Made(Box::new(refresh(old, fresh)))
}

/// `matchupOf(slide)`: the matchup a siding slide is about: its own link, or for a slide made before there was one the
/// matchup its untouched title names, else its slide's title, else the one matchup it was made from.
#[must_use]
pub fn matchup_of(slide: &Slide) -> Option<String> {
    let module = slide.module.as_ref()?;
    if let Some(name) = get(&module.params, &PARAM_MATCHUP.to_string()) {
        return Some(name.clone());
    }
    if module.kind != SIDING {
        return None;
    }
    let made: Vec<String> = input_of(Some(module)).matchups.into_iter().map(|m| m.name).collect();
    let known = |name: &str| made.iter().find(|m| *m == name).cloned();
    let title = format!("{}-title", slide.id);
    let words = slide.elements.iter().find(|e| e.id == title && !e.edited).map(Element::plain_text);
    let by_words = words.as_deref().and_then(|w| w.rsplit_once("vs ")).and_then(|(_, name)| not_blank(name));
    by_words
        .and_then(known)
        .or_else(|| slide.title.strip_prefix("Siding vs ").and_then(known))
        .or_else(|| if let [only] = made.as_slice() { Some(only.clone()) } else { None })
}

/// `missing(type, input)`: why it has nothing to show, and what to make first.
#[must_use]
pub fn missing(kind: &str, input: &ModuleInput) -> Option<&'static str> {
    let no_groups = "The deck has no groups to count. Make groups in the builder first.";
    match kind {
        SIDING if input.matchups.is_empty() => {
            Some("The deck has no siding plans (or none by those names). Make them on 03 Siding first.")
        }
        MATCHUPS if input.rows.is_empty() => {
            Some("No practice games are logged for this deck. Log them on 05 Prep first.")
        }
        ODDS if input.odds.is_empty() => Some(no_groups),
        RATIOS if input.odds.iter().all(|g| g.count <= 0) => Some(no_groups),
        _ => None,
    }
}

fn slot_of<'a>(slide_id: &str, element_id: &'a str) -> Option<&'a str> {
    element_id.strip_prefix(slide_id)?.strip_prefix('-')
}

/// `inputOf(ref)`: what a module's slide was made from, or nothing.
#[must_use]
pub fn input_of(module: Option<&ModuleRef>) -> ModuleInput {
    module
        .and_then(|m| get(&m.params, &"input".to_string()))
        .and_then(|text| kotlinx::decode(text, &JSON).ok())
        .unwrap_or_else(ModuleInput::new)
}

/// What every slide of one module shares.
struct Making<'a> {
    kind: &'a str,
    encoded: String,
    now: i64,
    random: &'a mut Random,
}

impl Making<'_> {
    fn slide(&mut self, title: &str, matchup: Option<&str>, build: impl FnOnce(&mut Builder<'_>)) -> Slide {
        let id = present_ids::next("s", self.random);
        let mut b = Builder { slide_id: id.clone(), random: self.random, elements: Vec::new(), notes: String::new() };
        build(&mut b);
        let (elements, notes) = (b.elements, b.notes);
        let mut params = Map(vec![("input".to_string(), self.encoded.clone())]);
        if let Some(name) = matchup {
            put(&mut params, PARAM_MATCHUP.to_string(), name.to_string());
        }
        let module = ModuleRef { kind: self.kind.to_string(), params, generated_at: self.now };
        Slide { title: title.to_string(), elements, module: Some(module), notes, ..Slide::new(id) }
    }

    fn siding(&mut self, input: &ModuleInput, m: &SideMatchup, real: bool) -> Slide {
        self.slide(&format!("Siding vs {}", m.name), real.then_some(m.name.as_str()), |b| {
            // The dialog's title stands before the matchup's name when one is given.
            match not_blank(&input.title) {
                None => b.title(&format!("vs {}", m.name), 0.13),
                Some(title) => b.title(&format!("{title} \u{b7} vs {}", m.name), 0.13),
            }
            // Bands that never touch: the note, then each turn's tags, cards and why.
            if let Some(note) = not_blank(&m.note) {
                b.caption(note, [0.0, 0.13, 1.0, 0.06], "note", Vec::new());
            }
            b.turn("Going first", &m.first, 0.26, "first", false);
            b.turn("Going second", &m.second, 0.64, "second", true);
            let mut notes = format!("Against {}. ", m.name);
            if let Some(note) = not_blank(&m.first.note) {
                notes.push_str(&format!("Going first: {note} "));
            }
            if let Some(note) = not_blank(&m.second.note) {
                notes.push_str(&format!("Going second: {note}"));
            }
            b.notes = kotlin::trim(&notes).to_string();
        })
    }
}

/// `Builder`: elements laid on a module's slide, each id the slide's and a slot.
struct Builder<'a> {
    slide_id: String,
    random: &'a mut Random,
    elements: Vec<Element>,
    notes: String,
}

impl Builder<'_> {
    fn add(&mut self, slot: &str, kind: &str, at: [f32; 4], change: impl FnOnce(&mut Element)) {
        let id = format!("{}-{slot}", self.slide_id);
        let mut e = Element::placed(id, kind, at[0], at[1], at[2], at[3]);
        e.anchor = Element::ANCHOR_STAGE.to_string();
        change(&mut e);
        self.elements.push(e);
    }

    fn build(&mut self, effect: &str, trigger: &str, order: i32) -> Anim {
        Anim {
            effect: effect.to_string(),
            trigger: trigger.to_string(),
            order,
            ..Anim::new(present_ids::next("a", self.random))
        }
    }

    fn title(&mut self, words: &str, h: f32) {
        self.add("title", Element::TEXT, [0.0, 0.0, 1.0, h], |e| {
            e.role = Element::ROLE_TITLE.to_string();
            e.v_align = Element::V_MIDDLE.to_string();
            e.paras = vec![Para::plain(words)];
        });
    }

    fn caption(&mut self, words: &str, at: [f32; 4], slot: &str, animations: Vec<Anim>) {
        self.add(slot, Element::TEXT, at, |e| {
            e.role = Element::ROLE_CAPTION.to_string();
            e.v_align = Element::V_MIDDLE.to_string();
            e.paras = vec![Para::plain(words)];
            e.animations = animations;
        });
    }

    /// One turn's band. A clicked turn comes in whole on its click: nothing of it shows before.
    fn turn(&mut self, label: &str, t: &SideTurn, top: f32, slot: &str, click: bool) {
        let anim = |b: &mut Self, order: i32| {
            let trigger = if order == 0 { Anim::ON_CLICK } else { Anim::WITH_PREVIOUS };
            if click { vec![b.build(Anim::RISE, trigger, order)] } else { Vec::new() }
        };
        let animations = anim(self, 0);
        self.add(&format!("{slot}-label"), Element::TEXT, [0.0, top, 0.16, 0.3], |e| {
            e.role = Element::ROLE_SUBTITLE.to_string();
            e.v_align = Element::V_MIDDLE.to_string();
            e.paras = vec![Para::plain(label)];
            e.animations = animations;
        });
        if t.out.is_empty() && t.into.is_empty() {
            let animations = anim(self, 1);
            self.caption("No change", [0.18, top, 0.8, 0.3], &format!("{slot}-none"), animations);
            return;
        }
        let tag = |b: &mut Self, side: &str, words: &str, color: &str, x: f32, order: i32| {
            let animations = anim(b, order);
            b.add(&format!("{slot}-{side}-tag"), Element::TEXT, [x, top - 0.04, 0.36, 0.05], |e| {
                e.role = Element::ROLE_CAPTION.to_string();
                e.paras = vec![Para::of(words, bold(Some(color)), Para::ALIGN_LEFT)];
                e.animations = animations;
            });
        };
        let cards = |b: &mut Self, side: &str, cards: &[i32], x: f32, w: f32, order: i32| {
            let animations = anim(b, order);
            b.add(&format!("{slot}-{side}"), Element::CARDS, [x, top + 0.01, w, 0.27], |e| {
                e.cards = cards.to_vec();
                e.animations = animations;
            });
        };
        tag(self, "out", "OUT", "@accent2", 0.18, 1);
        cards(self, "out", &t.out, 0.18, 0.36, 2);
        let animations = anim(self, 3);
        self.add(&format!("{slot}-arrow"), Element::SHAPE, [0.555, top + 0.11, 0.05, 0.06], |e| {
            e.shape = Element::SHAPE_ARROW.to_string();
            e.fill = Some(Fill::solid("@muted"));
            e.animations = animations;
        });
        tag(self, "in", "IN", "@accent3", 0.62, 4);
        cards(self, "in", &t.into, 0.62, 0.38, 5);
        if let Some(note) = not_blank(&t.note) {
            let animations = anim(self, 6);
            self.caption(note, [0.18, top + 0.285, 0.8, 0.06], &format!("{slot}-why"), animations);
        }
    }

    fn column(&mut self, label: &str, picks: &[Pick], left: f32, slot: &str, accent: &str) {
        self.add(&format!("{slot}-head"), Element::TEXT, [left, 0.16, 0.48, 0.08], |e| {
            e.role = Element::ROLE_SUBTITLE.to_string();
            e.paras = vec![Para::of(label, bold(Some(accent)), Para::ALIGN_LEFT)];
        });
        if picks.is_empty() {
            self.caption("None picked yet", [left, 0.26, 0.48, 0.08], &format!("{slot}-none"), Vec::new());
            return;
        }
        self.add(&format!("{slot}-cards"), Element::CARDS, [left, 0.25, 0.48, 0.4], |e| {
            e.cards = picks.iter().map(|p| p.card).collect();
        });
        let why = |p: &Pick| {
            not_blank(&p.note).map(|note| Para {
                runs: vec![Run::new(note)],
                list: Para::LIST_BULLET.to_string(),
                ..Para::new()
            })
        };
        let lines: Vec<Para> = picks.iter().filter_map(why).collect();
        if !lines.is_empty() {
            self.add(&format!("{slot}-why"), Element::TEXT, [left, 0.68, 0.48, 0.32], |e| {
                e.role = Element::ROLE_BODY.to_string();
                e.paras = lines;
            });
        }
    }

    fn picks_with_notes(&mut self, picks: &[Pick], slot: &str) {
        if picks.is_empty() {
            let at = [0.0, 0.3, 1.0, 0.1];
            self.caption("Pick the cards for this slide", at, &format!("{slot}-none"), Vec::new());
            return;
        }
        let picks = &picks[..picks.len().min(4)];
        let w = 1.0 / float(size(picks.len()));
        for (i, p) in picks.iter().enumerate() {
            let x = float(size(i)) * w;
            self.add(&format!("{slot}-card{i}"), Element::CARD, [x + w * 0.15, 0.16, w * 0.7, 0.5], |e| {
                e.cards = vec![p.card];
            });
            if let Some(note) = not_blank(&p.note) {
                self.add(&format!("{slot}-note{i}"), Element::TEXT, [x + 0.01, 0.69, w - 0.02, 0.3], |e| {
                    e.role = Element::ROLE_BODY.to_string();
                    e.paras = vec![Para::of(note, RunStyle::new(), Para::ALIGN_CENTER)];
                });
            }
        }
    }

    fn combo(&mut self, picks: &[Pick]) {
        if picks.is_empty() {
            let words = "Pick the cards in the order they are played";
            self.caption(words, [0.0, 0.3, 1.0, 0.1], "combo-none", Vec::new());
            return;
        }
        let picks = &picks[..picks.len().min(8)];
        let n = size(picks.len());
        let gap = 0.03;
        let w = (1.0 - gap * float(n - 1)) / float(n);
        for (i, p) in (0..n).zip(picks) {
            let x = float(i) * (w + gap);
            let build = self.build(Anim::RISE, Anim::ON_CLICK, i * 3);
            self.add(&format!("combo{i}"), Element::CARD, [x, 0.2, w, 0.5], |e| {
                e.cards = vec![p.card];
                e.animations = vec![build];
            });
            if let Some(note) = not_blank(&p.note) {
                let build = self.build(Anim::FADE, Anim::WITH_PREVIOUS, i * 3 + 1);
                self.add(&format!("comboNote{i}"), Element::TEXT, [x, 0.72, w, 0.27], |e| {
                    e.role = Element::ROLE_CAPTION.to_string();
                    let words = format!("{}. {note}", i + 1);
                    e.paras = vec![Para::of(&words, RunStyle::new(), Para::ALIGN_CENTER)];
                    e.animations = vec![build];
                });
            }
            if i < n - 1 {
                // The arrow to the next card comes in with that card, never pointing at nothing.
                let build = self.build(Anim::WIPE, Anim::WITH_PREVIOUS, (i + 1) * 3 + 2);
                self.add(&format!("comboArrow{i}"), Element::SHAPE, [x + w, 0.43, gap, 0.04], |e| {
                    e.shape = Element::SHAPE_ARROW_LINE.to_string();
                    e.stroke = Some(Stroke { color: "@muted".to_string(), width: 5.0, ..Stroke::new() });
                    e.animations = vec![build];
                });
            }
        }
    }

    fn shoutouts(&mut self, list: &[Shoutout]) {
        if list.is_empty() {
            let words = "Add the people to thank: a logo, a name and a handle";
            self.caption(words, [0.0, 0.3, 1.0, 0.1], "shout-none", Vec::new());
            return;
        }
        let tiles = &list[..list.len().min(6)];
        let (cols, rows) = tiled(tiles.len());
        let (w, h) = (1.0 / float(cols), 0.84 / float(rows));
        for (i, s) in (0..).zip(tiles) {
            let x = float(i % cols) * w;
            let y = 0.16 + float(i / cols) * h;
            let side = min(w * 0.5, h * 0.55);
            let logo = [x + (w - side * 0.5625) / 2.0, y, side * 0.5625, side];
            self.add(&format!("logo{i}"), Element::IMAGE, logo, |e| {
                e.media.clone_from(&s.media);
                e.shape = Element::SHAPE_ELLIPSE.to_string();
                e.stroke = Some(Stroke { color: "@accent".to_string(), ..Stroke::new() });
            });
            let who = |words: &str, style: RunStyle| Para::of(words, style, Para::ALIGN_CENTER);
            let mut paras = vec![who(&s.name, bold(None))];
            paras.extend(not_blank(&s.handle).map(|it| who(it, colored("@accent"))));
            paras.extend(not_blank(&s.line).map(|it| who(it, colored("@muted"))));
            self.add(&format!("who{i}"), Element::TEXT, [x, y + side + 0.01, w, h - side - 0.02], |e| {
                e.role = Element::ROLE_BODY.to_string();
                e.paras = paras;
            });
        }
    }
}
