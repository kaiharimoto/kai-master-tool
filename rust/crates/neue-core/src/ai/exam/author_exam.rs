//! `core/ai/exam/AuthorExam.kt`: the exam: each of the author's turns in a held-out replay a position ([`points`]), Ai's
//! plays graded against theirs ([`grade`]), and the sittings as they are kept, `exams/<deck>.json` ([`read`], `ExamLog`),
//! with one stopped part-way gone on from ([`resume`]) and two compared ([`compare`]). The log is kai's stored data: every
//! shape an older build wrote reads.
//!
//! `WorldStats.wilson` is R7.6's, borrowed here as `wilson`.
//!
//! Parity lane: `author-exam`.

use std::sync::LazyLock;

use super::exam_pairs::ExamPairs;
use super::exam_table::{ExamTable, Hand};
use crate::ai::course::course_reading::fnv;
use crate::ai::course::db_replay::{Action, DbReplay, Turn, or};
use crate::ai::course::replay_stats::{self, seats};
use crate::ai::course::{plural, words_of};
use crate::ai::memory::ai_memory::safe_id;
use crate::ai::{double_to_long, take_last};
use crate::duel::Thrown;
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// `AuthorExam.Point`: one of the author's turns: the duel so far, and their plays.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    /// The replay.
    pub replay: i32,
    /// The game.
    pub game: i32,
    /// The turn.
    pub turn: i32,
    /// The author.
    pub author: String,
    /// Who they played.
    pub opponent: Option<String>,
    /// The duel so far, as the author saw it.
    pub context: String,
    /// The author's plays this turn, in order: the answer key.
    pub target: Vec<Action>,
    /// The author's hand as the turn's first play is made; none when the record cannot say.
    pub hand: Option<Hand>,
    /// Every card the author played this turn, each once in order.
    pub played: Vec<String>,
}

impl Point {
    /// `id`.
    #[must_use]
    pub fn id(&self) -> String {
        format!("r{}-g{}-t{}", self.replay, self.game, self.turn)
    }

    /// `cards`: the cards the author played, each once: each play's own card, the first it names.
    #[must_use]
    pub fn cards(&self) -> Vec<String> {
        own_cards(&self.target)
    }
}

/// Each play's own card, each once by its words.
fn own_cards(plays: &[Action]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for card in plays.iter().filter_map(|a| a.cards.first()) {
        let words = norm(card);
        if !seen.contains(&words) {
            seen.push(words);
            out.push(card.clone());
        }
    }
    out
}

/// `AuthorExam.TARGET`: the author's plays a point grades.
pub const TARGET: usize = 6;
/// `AuthorExam.CONTEXT`: the duel so far, at most this long.
pub const CONTEXT: usize = 24_000;
/// `AuthorExam.MAX_POINTS`.
pub const MAX_POINTS: usize = 40;

/// `AuthorExam.points(n, r, author, raw)`: every turn of `author`'s in replay `n` that plays a card. `raw`, the document
/// it was read from, gives each position its table.
///
/// # Errors
///
/// Where Kotlin throws.
pub fn points(n: i32, r: &DbReplay, author: &str, raw: Option<&str>) -> Result<Vec<Point>, Thrown> {
    if !r.players.iter().any(|p| p == author) {
        return Ok(Vec::new());
    }
    let opponent = r.opponent_of(author);
    let table = ExamTable::of(raw, author)?;
    let mut out = Vec::new();
    for g in &r.games {
        let earlier: Vec<String> = r
            .games
            .iter()
            .filter(|e| e.n < g.n)
            .map(|e| {
                let result = match e.loser.as_deref() {
                    None => "result not recorded",
                    Some(l) if l == author => "you lost",
                    Some(_) => "you won",
                };
                format!("Game {}: {result}{}", e.n, went(e.first.as_deref(), author))
            })
            .collect();
        for (k, t) in g.turns.iter().enumerate() {
            if t.n < 1 || t.player != author {
                continue;
            }
            let is_play = |a: &Action| {
                !a.chat
                    && a.player == author
                    && a.phase.is_empty()
                    && !a.cards.is_empty()
                    && !drawn(a, author)
                    && !aside(a, author)
            };
            let Some(first_at) = t.actions.iter().position(is_play) else { continue };
            let plays: Vec<Action> = t.actions.iter().filter(|a| is_play(a)).cloned().collect();
            // The table at the turn's first play, found by the play's place in the document.
            let seen = match &table {
                Some(table) => table.at(plays[0].at)?,
                None => None,
            };
            let mut context: Vec<String> = Vec::new();
            let so_far = Turn { n: t.n, player: t.player.clone(), actions: t.actions[..first_at].to_vec() };
            for turn in g.turns[..k].iter().chain([&so_far]) {
                context.push(if turn.n == 0 {
                    "Before the first turn:".to_string()
                } else if turn.player == author {
                    format!("Turn {} — yours:", turn.n)
                } else {
                    format!("Turn {} — {}:", turn.n, opponent.unwrap_or(&turn.player))
                });
                context.extend(turn.actions.iter().filter_map(|a| line(a, author)).map(|l| format!("  {l}")));
            }
            // The table last, so a long duel cut from its start never loses it.
            context.push(format!("Now: your turn {}.", t.n));
            match &seen {
                None => context
                    .push("Your hand: the record does not show it; work it out from the duel so far.".to_string()),
                Some(seen) => {
                    context.push(format!("Your hand: {}.", seen.hand.words()));
                    context.extend(seen.lines.iter().cloned());
                }
            }
            context.push("What do you play?".to_string());
            // Who and which game always stand at the top; a long duel loses its oldest moves, never them.
            let against = opponent.map_or(String::new(), |o| format!(", playing against {o}"));
            let mut head = format!("You are {author}{against}. Game {}{}.\n", g.n, went(g.first.as_deref(), author));
            if !earlier.is_empty() {
                head.push_str(&earlier.join("\n"));
                head.push('\n');
            }
            out.push(Point {
                replay: n,
                game: g.n,
                turn: t.n,
                author: author.to_string(),
                opponent: opponent.map(str::to_string),
                context: head + &cut(&context.join("\n")),
                played: own_cards(&plays),
                target: plays.into_iter().take(TARGET).collect(),
                hand: seen.map(|s| s.hand),
            });
        }
    }
    Ok(out)
}

fn went(first: Option<&str>, author: &str) -> &'static str {
    match first {
        None => "",
        Some(f) if f == author => ", you went first",
        Some(_) => ", you went second",
    }
}

/// One action as the author saw it; none for what they could not see at all.
fn line(a: &Action, author: &str) -> Option<String> {
    let mine = a.player == author;
    let who = if mine { "You" } else { a.player.as_str() };
    let said = if a.chat {
        format!("{who} said: “{}”", a.words)
    } else if mine {
        format!("You: {}", or(&a.words, &a.play))
    } else if !kotlin::is_blank(&a.public) {
        format!("{who}: {}", a.public)
    } else if !kotlin::is_blank(&a.play) {
        format!("{who}: {}", a.play)
    } else {
        return None;
    };
    Some(said.replace('\n', " "))
}

/// An action's words without the author's name before them.
fn bare<'a>(a: &'a Action, author: &str) -> &'a str {
    kotlin::trim_start(a.words.strip_prefix(author).unwrap_or(&a.words))
}

/// A draw, which is never a play.
fn drawn(a: &Action, author: &str) -> bool {
    DRAW_PLAY.contains_match_in(&a.play) || DRAWN.contains_match_in(bare(a, author))
}

/// A play that is not the author playing a card of their own: a target, a reveal, a declaration, a coin, a die, life
/// points, thinking, an attack.
fn aside(a: &Action, author: &str) -> bool {
    ASIDE_PLAY.contains_match_in(kotlin::trim(&a.play)) || ASIDE_WORDS.contains_match_in(bare(a, author))
}

static ASIDE_PLAY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:target(?:ed)?\b|reveal|declare|(?:flip|toss)?\s*coin\b|(?:roll\s+)?(?:die|dice)\b|life\s*points\b|thinking\b|attack(?:\s+directly)?\b)",
        true,
    )
});
static ASIDE_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:target(?:s|ed)?\b|reveal(?:s|ed)?\b|declare(?:s|d)?\b|flip(?:s|ped)\s+a\s+coin|toss(?:es|ed)\s+a\s+coin|roll(?:s|ed)\s+a\s+die|attack(?:s|ed)?\b)",
        true,
    )
});
static DRAW_PLAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^draw\b", true));
static DRAWN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(drew|draws?)\b", true));

fn cut(text: &str) -> String {
    if kotlin::length(text) <= CONTEXT {
        text.to_string()
    } else {
        format!("(earlier moves left out)\n{}", take_last(text, CONTEXT))
    }
}

/// `AuthorExam.pick(points, max)`: the points a run asks: the same ones every time, spread by their id.
#[must_use]
pub fn pick(points: &[Point], max: usize) -> Vec<Point> {
    let mut out: Vec<Point> = points.to_vec();
    out.sort_by_cached_key(|p| fnv(&p.id()));
    out.truncate(max);
    out.sort_by_key(|p| (p.replay, p.game, p.turn));
    out
}

/// `AuthorExam.Graded`: one answer's grade.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Graded {
    /// The first play is the author's: the exam's score.
    pub first: bool,
    /// How much of the author's turn the plan holds.
    pub recall: f64,
    /// How much of the plan is the author's.
    pub precision: f64,
    /// The share of the cards both played put in the author's order.
    pub order: Option<f64>,
    /// The share of the cards the author kept that it kept too.
    pub held_back: Option<f64>,
}

fn f1(recall: f64, precision: f64) -> f64 {
    #[allow(clippy::float_cmp)]
    if recall + precision == 0.0 { 0.0 } else { 2.0 * recall * precision / (recall + precision) }
}

impl Graded {
    /// `f1`.
    #[must_use]
    pub fn f1(&self) -> f64 {
        f1(self.recall, self.precision)
    }
}

/// A count as a double.
fn d(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// `AuthorExam.grade(target, answer, hand, played)`; Kotlin's `played` left out is `target`.
#[must_use]
pub fn grade(target: &[String], answer: &[String], hand: Option<&[String]>, played: &[String]) -> Graded {
    let t = clean(target);
    let all = clean(answer);
    let a = &all[..all.len().min(TARGET + 2)];
    if t.is_empty() {
        return Graded { first: false, recall: 0.0, precision: 0.0, order: None, held_back: None };
    }
    let hit = a.iter().filter(|c| t.contains(c)).count();
    let turn = clean(played);
    let turn = if turn.is_empty() { t.clone() } else { turn };
    Graded {
        first: a.first() == t.first(),
        recall: d(hit) / d(t.len()),
        precision: if a.is_empty() { 0.0 } else { d(hit) / d(a.len()) },
        order: order(&turn, &all),
        held_back: held_back(hand, &turn, &all),
    }
}

/// `AuthorExam.order(author, ai)`: of every two cards both played, the share put in the author's order; none with fewer
/// than two in common.
#[must_use]
pub fn order(author: &[String], ai: &[String]) -> Option<f64> {
    let mine = clean(ai);
    let shared: Vec<usize> = clean(author).iter().filter_map(|c| mine.iter().position(|m| m == c)).collect();
    if shared.len() < 2 {
        return None;
    }
    let mut pairs = 0;
    let mut same = 0;
    for (i, at) in shared.iter().enumerate() {
        for later in &shared[i + 1..] {
            pairs += 1;
            if at < later {
                same += 1;
            }
        }
    }
    Some(d(same) / d(pairs))
}

/// `AuthorExam.heldBack(hand, played, ai)`: of the known hand's cards the author kept, the share `ai` kept too; none when
/// the hand is not known, nothing of it was kept, or no card was named.
#[must_use]
pub fn held_back(hand: Option<&[String]>, played: &[String], ai: &[String]) -> Option<f64> {
    let hand = hand?;
    let turn = clean(played);
    let mine = clean(ai);
    if mine.is_empty() {
        return None;
    }
    let kept: Vec<String> = clean(hand).into_iter().filter(|c| !turn.contains(c)).collect();
    if kept.is_empty() {
        return None;
    }
    Some(d(kept.iter().filter(|c| !mine.contains(c)).count()) / d(kept.len()))
}

fn clean(cards: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for card in cards {
        let words = norm(card);
        if !words.is_empty() && !out.contains(&words) {
            out.push(words);
        }
    }
    out
}

/// `AuthorExam.norm(s)`.
#[must_use]
pub fn norm(s: &str) -> String {
    words_of(s).join(" ")
}

kotlinx_class! {
    /// `ExamAnswer`: one position's result.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ExamAnswer {
        /// The position.
        "id" => pub id: String,
        /// The replay.
        "replay" => pub replay: i32,
        /// The game.
        "game" => pub game: i32,
        /// The turn.
        "turn" => pub turn: i32,
        /// The author's cards this turn, in order.
        "target" => pub target: Vec<String>,
        /// Ai's, in order.
        "answer" => pub answer: Vec<String> = Vec::new(),
        /// The first play agreed.
        "first" => pub first: bool = false,
        /// See [`Graded::recall`].
        "recall" => pub recall: f64 = 0.0,
        /// See [`Graded::precision`].
        "precision" => pub precision: f64 = 0.0,
        /// Ai's reason, in its words.
        "why" => pub why: String = String::new(),
        /// It did not answer: counted as wrong.
        "missed" => pub missed: bool = false,
        /// See [`Graded::order`].
        "order" => pub order: Option<f64> = None,
        /// See [`Graded::held_back`].
        "heldBack" => pub held_back: Option<f64> = None,
        /// The hand the position showed, by name; none where it showed none.
        "hand" => pub hand: Option<Vec<String>> = None,
    }
}

/// `ExamRun.FIRST`: the first exam, which never showed the hand.
pub const FIRST: i32 = 1;
/// `ExamRun.SHOWS_HAND`, `ExamRun.VERSION`: the exam a new sitting sits.
pub const SHOWS_HAND: i32 = 2;

kotlinx_class! {
    /// `ExamRun`: one sitting of the exam, with what Ai knew and how hard it thought.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ExamRun {
        /// When.
        "at" => pub at: i64,
        /// The deck.
        "deckId" => pub deck_id: String,
        /// The course whose held-out replays it asked.
        "course" => pub course: String = String::new(),
        /// The model.
        "model" => pub model: String = String::new(),
        /// Its effort.
        "effort" => pub effort: String = String::new(),
        /// The playbook's entries when it sat.
        "playbook" => pub playbook: i32 = 0,
        /// The guide's characters when it sat.
        "guide" => pub guide: i32 = 0,
        /// The answers.
        "answers" => pub answers: Vec<ExamAnswer> = Vec::new(),
        /// Which exam it sat: absent in every sitting of the first.
        "version" => pub version: i32 = FIRST,
        /// Sat with nothing learned.
        "control" => pub control: bool = false,
    }
}

/// Each position's first answer.
pub(crate) fn once(answers: &[ExamAnswer]) -> Vec<&ExamAnswer> {
    let mut out: Vec<&ExamAnswer> = Vec::new();
    for a in answers {
        if !out.iter().any(|o| o.id == a.id) {
            out.push(a);
        }
    }
    out
}

fn mean(xs: &[f64]) -> Option<(f64, usize)> {
    if xs.is_empty() { None } else { Some((xs.iter().sum::<f64>() / d(xs.len()), xs.len())) }
}

/// `WorldStats.wilson(k, n, z)`: Wilson's score interval for `k` of `n`.
fn wilson(k: usize, n: usize, z: f64) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let n = d(n);
    let p = d(k) / n;
    let z2 = z * z;
    let centre = (p + z2 / (2.0 * n)) / (1.0 + z2 / n);
    let half = z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt() / (1.0 + z2 / n);
    ((centre - half).max(0.0), (centre + half).min(1.0))
}

fn pct(x: f64) -> String {
    format!("{}%", double_to_long((x * 100.0).round_ties_even()))
}

impl ExamRun {
    /// `asked`.
    #[must_use]
    pub fn asked(&self) -> usize {
        self.answers.len()
    }

    /// `firsts`.
    #[must_use]
    pub fn firsts(&self) -> usize {
        self.answers.iter().filter(|a| a.first).count()
    }

    /// `f1`.
    #[must_use]
    pub fn f1(&self) -> f64 {
        mean(&self.answers.iter().map(|a| f1(a.recall, a.precision)).collect::<Vec<_>>()).map_or(0.0, |(m, _)| m)
    }

    /// `heldBack`: the mean where a position asked it, with how many did.
    #[must_use]
    pub fn held_back(&self) -> Option<(f64, usize)> {
        mean(&self.answers.iter().filter(|a| !a.missed).filter_map(|a| a.held_back).collect::<Vec<_>>())
    }

    /// `order`: the mean where a position asked it, with how many did.
    #[must_use]
    pub fn order(&self) -> Option<(f64, usize)> {
        mean(&self.answers.iter().filter(|a| !a.missed).filter_map(|a| a.order).collect::<Vec<_>>())
    }

    /// `handShown`: the positions whose hand the record showed.
    #[must_use]
    pub fn hand_shown(&self) -> usize {
        self.answers.iter().filter(|a| a.hand.is_some()).count()
    }

    /// `range()`: the first-play agreement with its 80 % range.
    #[must_use]
    pub fn range(&self) -> (f64, f64) {
        wilson(self.firsts(), self.asked(), 1.2816)
    }

    /// `words()`.
    #[must_use]
    pub fn words(&self) -> String {
        let asked = self.asked();
        if asked == 0 {
            let none = if self.control { "The control asked no position." } else { "No position was asked." };
            return none.to_string();
        }
        let (lo, hi) = self.range();
        let head = format!(
            "{}layed the author's first play in {} of {asked} turns ({}; 80% range {}–{})",
            if self.control { "With nothing learned (the control), p" } else { "P" },
            self.firsts(),
            pct(d(self.firsts()) / d(asked)),
            pct(lo),
            pct(hi)
        );
        if self.version < SHOWS_HAND {
            let recall = self.answers.iter().map(|a| a.recall).sum::<f64>() / d(asked);
            return format!("{head}; its plans held {} of the author's cards.", pct(recall));
        }
        let mut out = vec![head, format!("the record showed the hand in {} of {asked}", self.hand_shown())];
        out.extend(
            self.held_back()
                .map(|(m, k)| format!("kept {} of the cards the author kept in hand ({k} turn{})", pct(m), plural(k))),
        );
        out.extend(
            self.order()
                .map(|(m, k)| format!("put {} of the author's plays in their order ({k} turn{})", pct(m), plural(k))),
        );
        format!("{}.", out.join("; "))
    }
}

/// `ExamRun.versionWords(version)`.
#[must_use]
pub fn version_words(version: i32) -> String {
    match version {
        FIRST => "the first exam, which never showed the hand".to_string(),
        SHOWS_HAND => "the exam that shows the hand".to_string(),
        other => format!("exam {other}"),
    }
}

/// `ExamLog.DIR`.
pub const DIR: &str = "exams";

/// `ExamLog.path(deckId)`.
#[must_use]
pub fn path(deck_id: &str) -> String {
    format!("{DIR}/{}.json", safe_id(deck_id))
}

/// `ExamLog.sitting(deckId, course, control)`: where a sitting not finished yet is kept.
#[must_use]
pub fn sitting_path(deck_id: &str, course: &str, control: bool) -> String {
    if kotlin::is_blank(course) && !control {
        return old_sitting_path(deck_id);
    }
    let of = if kotlin::is_blank(course) { String::new() } else { format!(".{}", safe_id(course)) };
    format!("{DIR}/{}{of}{}.sitting.json", safe_id(deck_id), if control { ".control" } else { "" })
}

/// `ExamLog.oldSitting(deckId)`: where 1.1.46 and 1.1.47 kept a deck's unfinished sitting.
#[must_use]
pub fn old_sitting_path(deck_id: &str) -> String {
    format!("{DIR}/{}.sitting.json", safe_id(deck_id))
}

const JSON: Config = Config { ignore_unknown_keys: true, pretty_print: true, ..Config::DEFAULT };

/// `ExamLog.read(text)`: the sittings, a bare list; empty for nothing, blank or a file that does not read.
#[must_use]
pub fn read(text: Option<&str>) -> Vec<ExamRun> {
    text.filter(|t| !kotlin::is_blank(t)).and_then(|t| kotlinx::decode(t, &JSON).ok()).unwrap_or_default()
}

/// `ExamLog.write(runs)`.
///
/// # Errors
///
/// A grade that is not finite, which kotlinx refuses to write.
pub fn write(runs: &[ExamRun]) -> Result<String, Failure> {
    kotlinx::encode(&runs.to_vec(), &JSON)
}

fn read_one(text: Option<&str>) -> Option<ExamRun> {
    kotlinx::decode(text.filter(|t| !kotlin::is_blank(t))?, &JSON).ok()
}

/// `ExamLog.readSitting(text, old)`: the sitting a course goes on from: its own file's, else the deck's old one's.
#[must_use]
pub fn read_sitting(text: Option<&str>, old: Option<&str>) -> Option<ExamRun> {
    read_one(text).or_else(|| read_one(old))
}

/// `ExamLog.writeSitting(run)`.
///
/// # Errors
///
/// A grade that is not finite, which kotlinx refuses to write.
pub fn write_sitting(run: &ExamRun) -> Result<String, Failure> {
    kotlinx::encode(run, &JSON)
}

/// What a new sitting is sat with, which one stopped before must match to be gone on from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sitting {
    /// The deck.
    pub deck_id: String,
    /// The model.
    pub model: String,
    /// Its effort.
    pub effort: String,
    /// The course.
    pub course: String,
    /// The playbook's entries.
    pub playbook: i32,
    /// The guide's characters.
    pub guide: i32,
    /// Which exam.
    pub version: i32,
    /// Sat with nothing learned.
    pub control: bool,
}

/// `ExamLog.resume(sitting, …, ids)`: the answers a new sitting keeps: those to positions it still asks (`ids`), when it
/// was sat alike; else none, and it begins again.
#[must_use]
pub fn resume(sitting: Option<&ExamRun>, now: &Sitting, ids: &[String]) -> Vec<ExamAnswer> {
    match sitting {
        Some(s) if afresh(sitting, now).is_none() => {
            let asked: Vec<ExamAnswer> = s.answers.iter().filter(|a| ids.contains(&a.id)).cloned().collect();
            once(&asked).into_iter().cloned().collect()
        }
        _ => Vec::new(),
    }
}

/// `ExamLog.afresh(sitting, …)`: why a sitting found unfinished is not gone on from; none when it is, or there is none.
#[must_use]
pub fn afresh(sitting: Option<&ExamRun>, now: &Sitting) -> Option<String> {
    let s = sitting?;
    let kind = if s.control { "control" } else { "sitting" };
    if s.deck_id != now.deck_id {
        Some(format!("The {kind} stopped before was another deck's: this one begins again."))
    } else if s.version != now.version {
        Some(format!(
            "The {kind} stopped before was {}, this is {}: it begins again.",
            version_words(s.version),
            version_words(now.version)
        ))
    } else if s.control != now.control {
        let was = if s.control { "was the control" } else { "was not the control" };
        Some(format!("The sitting stopped before {was}: this one begins again."))
    } else if s.model != now.model || s.effort != now.effort {
        Some(format!("The {kind} stopped before was sat with another model or effort: it begins again."))
    } else if s.course != now.course {
        Some(format!("The {kind} stopped before was another course's: this one begins again."))
    } else if s.playbook != now.playbook || s.guide != now.guide {
        Some(format!("More was learned since the {kind} stopped: it begins again."))
    } else {
        None
    }
}

/// `ExamLog.compare(run, before, other)`: `run` beside the one before it, and beside the latest of the other kind (the
/// control beside a learned sitting, the learned beside a control), on the positions both asked.
#[must_use]
pub fn compare(run: &ExamRun, before: Option<&ExamRun>, other: Option<&ExamRun>) -> String {
    let mut out = vec![run.words()];
    if let Some(before) = before.filter(|b| b.asked() > 0) {
        out.push(since(run, before));
    }
    if let Some(other) = other.filter(|o| o.asked() > 0 && o.control != run.control) {
        let (learned, control) = if run.control { (other, run) } else { (run, other) };
        out.push(versus(learned, control));
    }
    out.join(" ")
}

/// `run` against `before`, a sitting of the same kind.
fn since(run: &ExamRun, before: &ExamRun) -> String {
    if before.version != run.version {
        return format!(
            "Last time was {}, this is {}, so the two do not compare.",
            version_words(before.version),
            version_words(run.version)
        );
    }
    let pair = ExamPairs::of(before, run);
    if pair.shared == 0 {
        return "Last time asked other positions, so the two do not compare.".to_string();
    }
    let knew = if run.control {
        String::new()
    } else {
        format!(" ({} playbook entries then, {} now)", before.playbook, run.playbook)
    };
    let sat = if before.model != run.model || before.effort != run.effort {
        format!(
            " Last time was sat with {} at {} effort: some of the change is that.",
            or(&before.model, "another model"),
            or(&before.effort, "its default")
        )
    } else {
        String::new()
    };
    format!(
        "On the {} positions both asked: {} now, {} last time{knew} — {}.{sat}",
        pair.shared,
        pct(pair.b()),
        pct(pair.a()),
        pair.call()
    )
}

/// What was learned against nothing learned, on the positions both asked.
fn versus(learned: &ExamRun, control: &ExamRun) -> String {
    if learned.version != control.version {
        return format!(
            "The control was {} and the exam {}, so the two do not compare.",
            version_words(control.version),
            version_words(learned.version)
        );
    }
    let pair = ExamPairs::of(control, learned);
    if pair.shared == 0 {
        return "The control asked other positions, so the two do not compare.".to_string();
    }
    let sat = if learned.model != control.model || learned.effort != control.effort {
        " The two were sat with different models or efforts."
    } else {
        ""
    };
    format!(
        "Against the control on the {} positions both asked: {} with what it learned, {} with nothing — {}.{sat}",
        pair.shared,
        pct(pair.b()),
        pct(pair.a()),
        pair.call()
    )
}

/// `ExamAuthor.lead(entries)`: the player in the most of the replays, only when ahead of every other.
#[must_use]
pub fn lead(entries: &[replay_stats::Entry]) -> Option<String> {
    let mut counts = seats(entries);
    counts.sort_by_key(|(_, k)| std::cmp::Reverse(*k));
    let (name, most) = counts.first()?;
    if counts.get(1).is_some_and(|(_, k)| k == most) { None } else { Some(name.clone()) }
}
