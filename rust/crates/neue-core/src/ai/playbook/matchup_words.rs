//! `core/ai/playbook/MatchupWords.kt`: what a playbook entry says of a matchup, read by code (B1391, B1393). A matchup has no
//! fields for siding, only words, so its plan stands in lines of a fixed form ([`FORM`]) which are judged as any plan is; one
//! that tells the person to side a card and gives no such line cannot be judged, and is refused. And what an opponent plays
//! rests on something that was read: real cards, and a source that is not Ai's own general knowledge.
//!
//! Parity lane: `swarm-keep`.

use super::playbook::{Kind, Play};
use super::playbook_names;
use super::siding_words::{self, Moves, THEIRS};
use crate::ai::siding_judge::{self, Sided};
use crate::ai::take;
use crate::kotlin;
use crate::model::card::CardId;
use crate::model::deck::Deck;
use crate::search::card_index::CardIndex;
use crate::siding::deck_siding::Turn;

/// `MatchupWords.Written`: a plan as the entry's lines have it; no turn where they do not say which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// Going first or second.
    pub turn: Option<Turn>,
    /// Out, a card with its count.
    pub out: Vec<String>,
    /// In, the same.
    pub into: Vec<String>,
}

/// `MatchupWords.FORM`.
pub const FORM: &str = "\u{201c}Going first, out: 2 Card Name, 1 Card Name\u{201d} and on the next line \u{201c}Going first, in: 3 Card Name\u{201d} (or Going second)";

/// `MatchupWords.Held`: what an entry is held to.
#[derive(Clone, Copy)]
pub struct Held<'a> {
    /// What is wrong with a plan on the playbook's own deck, out then in.
    pub sided: Sided<'a>,
    /// The cards of that deck and of the one across, printed.
    pub names: &'a [String],
    /// Those of its main deck, and those its side deck alone has: what may go out, and what may come in.
    pub main: &'a [String],
    /// See `main`.
    pub side: &'a [String],
    /// Whether a name is a card's; none while there are no cards to know it by.
    pub is_card: Option<&'a dyn Fn(&str) -> bool>,
}

/// `heldTo(deck, across, index)`: `does` with what a matchup's words are held to on `deck` against `across`: one way for a
/// playbook's write and for the gates.
pub fn on<T>(deck: Option<&Deck>, across: &[Deck], index: &CardIndex, does: impl FnOnce(&Held<'_>) -> T) -> T {
    let sided = |out: &[String], into: &[String]| match deck {
        Some(deck) => siding_judge::judge(deck, out, into, index).err().unwrap_or_default(),
        None => vec!["the deck it is for is not in the library".to_string()],
    };
    let mut names: Vec<String> = Vec::new();
    for id in deck.into_iter().chain(across).flat_map(|d| [&d.main, &d.extra, &d.side]).flatten() {
        if let Some(card) = index.by_id(*id)
            && !names.contains(&card.name)
        {
            names.push(card.name.clone());
        }
    }
    let called =
        |ids: &[CardId]| ids.iter().filter_map(|id| index.by_id(*id)).map(|c| c.name.clone()).collect::<Vec<_>>();
    let main = deck.map(|d| called(&d.main)).unwrap_or_default();
    let mut side = deck.map(|d| called(&d.side)).unwrap_or_default();
    side.retain(|name| !main.contains(name));
    let is_card = |name: &str| index.by_name(name).is_some();
    let known = !index.cards().is_empty();
    does(&Held { sided: &sided, names: &names, main: &main, side: &side, is_card: known.then_some(&is_card) })
}

/// `MatchupWords.aboutThem(p)`: whether it is about what an opponent plays: a matchup, or a card of theirs.
pub(in crate::ai) fn about_them(p: &Play) -> bool {
    p.kind == Kind::Matchup
        || p.kind == Kind::Card && !(kotlin::is_blank(&p.against) && kotlin::is_blank(&p.against_id))
}

/// `MatchupWords.changed(was, now)`: whether it says more than it did: one that only gained a source keeps what it was kept with.
#[must_use]
pub fn changed(was: Option<&Play>, now: &Play) -> bool {
    was.is_none_or(|was| {
        let was = Play {
            sources: now.sources.clone(),
            confidence: now.confidence,
            check: now.check.clone(),
            updated_at: now.updated_at,
            ..was.clone()
        };
        was != *now
    })
}

/// `MatchupWords.unnamed(p, held)`: why it names what is no card.
#[must_use]
pub fn unnamed(p: &Play, held: &Held<'_>) -> Option<String> {
    let is_card = held.is_card.filter(|_| about_them(p))?;
    let none = playbook_names::unknown(p, is_card);
    let shown: Vec<String> = none.iter().take(3).map(|n| format!("\u{201c}{}\u{201d}", take(n, 60))).collect();
    (!none.is_empty()).then(|| {
        format!(
            "it names {}, which no card is called: cards holds printed card names (card_info, search_cards)",
            shown.join(", ")
        )
    })
}

/// `MatchupWords.unsourced(p)`: why it rests on nothing that was read.
#[must_use]
pub fn unsourced(p: &Play) -> Option<String> {
    let first = p.sources.first().filter(|_| about_them(p) && p.sources.iter().all(|s| general(&s.ref_)))?;
    Some(format!(
        "its only source is \u{201c}{}\u{201d}: what an opponent plays is read somewhere first (their deck in the web, a list, \
         a replay), and that is named as the source",
        take(&first.ref_, 60)
    ))
}

/// `MatchupWords.missided(p, held)`: why the siding it tells of cannot be kept.
#[must_use]
pub fn missided(p: &Play, held: &Held<'_>) -> Option<String> {
    if p.kind != Kind::Matchup {
        return None;
    }
    let words = [p.title.as_str(), &p.body, &p.situation, &p.choice, &p.why].join("\n");
    let of = Moves { main: held.main, side: held.side };
    if let Some(line) = kotlin::lines(&words).into_iter().find(|raw| nearly(raw, of)) {
        let shown = take(kotlin::trim(line), 60);
        return Some(format!(
            "a line of it looks like a plan and cannot be read as one (\u{201c}{shown}\u{201d}). Write it so: {FORM}"
        ));
    }
    let plans = plans(&words);
    if plans.is_empty() {
        let names: Vec<String> = held.names.iter().chain(&p.cards).cloned().collect();
        let other = || {
            let way = |cell: &str| Way::said(cell).is_some();
            siding_words::signed(&words, of, self::words)
                .or_else(|| siding_words::moved(&words, of, self::words))
                .or_else(|| siding_words::tabled(&words, &way, self::words))
        };
        return (tells_to_side(&words, &names) || other().is_some()).then(|| {
            format!(
                "it says to side and gives no plan that can be checked. Write it in lines, each card with its count: {FORM}. Of \
                 another list's plan, say whose it is (\u{201c}the author sides out \u{2026}\u{201d})"
            )
        });
    }
    plans.iter().find_map(|w| {
        let mut wrong = (held.sided)(&w.out, &w.into);
        // A turn given twice is two plans, for two builds of theirs, where each can be played; and one, where they can be together.
        let parts: Vec<Written> = parts(&words).into_iter().filter(|p| p.turn == w.turn).collect();
        if !wrong.is_empty() && parts.len() > 1 {
            wrong = parts.iter().map(|p| (held.sided)(&p.out, &p.into)).find(|w| !w.is_empty()).unwrap_or_default();
        }
        let going = match w.turn {
            Some(Turn::First) => " going first",
            Some(Turn::Second) => " going second",
            None => "",
        };
        if siding_judge::unread(&wrong) {
            return Some(siding_judge::UNREAD.to_string());
        }
        (!wrong.is_empty()).then(|| format!("its plan{going} cannot be played: {}", wrong.join("; ")))
    })
}

/// `MatchupWords.plans(text)`: the plans its lines hold, a turn each, in the order they come. A line's head may say more than the
/// form does ("Game 2 going second (if they open slow), out:"): what counts is a stretch of it that says out or in and nothing
/// else, and a turn anywhere before the colon, or on a line of its own above ("Going first:").
#[must_use]
pub fn plans(text: &str) -> Vec<Written> {
    let mut found: Vec<Written> = Vec::new();
    for part in parts(text) {
        match found.iter_mut().find(|w| w.turn == part.turn) {
            Some(w) => {
                w.out.extend(part.out);
                w.into.extend(part.into);
            }
            None => found.push(part),
        }
    }
    found
}

/// The plans as they are given: a turn's second begins where the first has both its ways.
fn parts(text: &str) -> Vec<Written> {
    let mut found: Vec<Written> = Vec::new();
    let mut above = None;
    for raw in kotlin::lines(text) {
        let line = Line::of(raw);
        if line.titles {
            above = line.turn;
        }
        let Some(way) = line.way.filter(|_| line.plan) else { continue };
        let turn = line.turn.or(above);
        let whole = |w: &Written| !w.out.is_empty() && !w.into.is_empty();
        let at = found.iter().rposition(|w| w.turn == turn).filter(|at| !whole(&found[*at])).unwrap_or_else(|| {
            found.push(Written { turn, out: Vec::new(), into: Vec::new() });
            found.len() - 1
        });
        let list = if way == Way::Out { &mut found[at].out } else { &mut found[at].into };
        list.extend(listed(&line.rest));
    }
    found
}

/// `nearly(raw)`: whether a line sets a turn, a way and cards beside each other and is no line [`plans`] reads, or is one whose cards
/// are not on it (in a list below, where nothing reads them). True words of what they do are left.
fn nearly(raw: &str, of: Moves<'_>) -> bool {
    let line = Line::of(raw);
    if line.plan {
        return kotlin::is_blank(&line.rest);
    }
    let has = |word: &str| line.head.iter().enumerate().any(|(i, w)| w == word && !siding_words::idiom(&line.head, i));
    if kotlin::is_blank(&line.rest) && line.turns && !raw.contains(':') && !THEIRS.iter().any(|w| has(w)) {
        return siding_words::uncoloned(&line.head, of, words);
    }
    if kotlin::is_blank(&line.rest) || !line.turns || THEIRS.iter().any(|w| has(w)) {
        return false;
    }
    let counted = kotlin::trim_start(&line.rest).encode_utf16().next().is_some_and(kotlin::is_digit);
    let rest = words(&kotlin::lowercase(&line.rest));
    if rest.first().is_some_and(|w| w == "out")
        && rest.get(1).and_then(|w| w.encode_utf16().next()).is_some_and(kotlin::is_digit)
    {
        return true;
    }
    line.way.is_some()
        || counted && has("out")
        || line
            .head
            .last()
            .and_then(|w| Way::of(w))
            .is_some_and(|_| !siding_words::idiom(&line.head, line.head.len() - 1))
            && (counted || has("going"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Out,
    In,
}

impl Way {
    fn of(word: &str) -> Option<Self> {
        match word {
            "out" => Some(Self::Out),
            "in" => Some(Self::In),
            _ => None,
        }
    }

    /// `Line.way(part)`: where a part of a head says it and nothing more; "in game 2" says when.
    fn said(part: &str) -> Option<Self> {
        let w = words(part);
        let game = |i: Option<usize>| i.and_then(|i| w.get(i)).is_some_and(|w| w == "game" || w == "games");
        if (0..w.len()).any(|i| w[i] == "in" && game(Some(i + 1))) {
            return None;
        }
        let mut left = (0..w.len())
            .filter(|i| !fills(&w[*i]) && turn_of(&w[*i]).is_none() && !(digits(&w[*i]) && game(i.checked_sub(1))));
        let only = left.next().filter(|_| left.next().is_none())?;
        Self::of(&w[only])
    }
}

fn fills(word: &str) -> bool {
    matches!(word, "going" | "game" | "games" | "side" | "siding" | "you")
}

fn digits(word: &str) -> bool {
    word.encode_utf16().all(kotlin::is_digit)
}

fn turn_of(word: &str) -> Option<Turn> {
    match word {
        "first" | "1st" => Some(Turn::First),
        "second" | "2nd" => Some(Turn::Second),
        _ => None,
    }
}

/// The one thing they all are, or none.
fn one<T: PartialEq>(mut all: impl Iterator<Item = T>) -> Option<T> {
    let first = all.next()?;
    all.all(|x| x == first).then_some(first)
}

/// `MatchupWords.Line`: a line as [`plans`] reads it: its head in words, what the head says, and the rest after the colon.
struct Line {
    head: Vec<String>,
    turns: bool,
    turn: Option<Turn>,
    way: Option<Way>,
    titles: bool,
    rest: String,
    plan: bool,
}

impl Line {
    fn of(raw: &str) -> Self {
        let line: String = raw.chars().filter(|c| !matches!(c, '*' | '`')).collect();
        let line = kotlin::trim(&line).trim_start_matches(['-', '\u{2022}', ' ']);
        let parted = colon(line).map(|at| {
            // "Going first: out: 2 Card": the way stands between two colons.
            let next = line[at + 1..].find(':').map(|n| at + 1 + n);
            next.filter(|n| Way::said(&kotlin::lowercase(&line[at + 1..*n])).is_some()).unwrap_or(at)
        });
        let (said, rest) = parted.map_or((line, ""), |at| (&line[..at], &line[at + 1..]));
        // "On the play" is going first, and says nothing of what is played.
        let said = kotlin::lowercase(said).replace("on the play", "going first").replace("on the draw", "going second");
        let head = words(&said);
        let going = one((1..head.len()).filter(|i| head[i - 1] == "going").filter_map(|i| turn_of(&head[i])));
        let turns = head.iter().any(|w| turn_of(w).is_some());
        let turn = going.or_else(|| one(head.iter().filter_map(|w| turn_of(w))));
        let units: Vec<u16> = said.encode_utf16().collect();
        let kept = |u: &u16| {
            kotlin::is_letter_or_digit(*u)
                || char::from_u32(u32::from(*u))
                    .is_some_and(|c| kotlin::is_whitespace_char(c) || matches!(c, '\'' | '\u{2019}'))
        };
        let ways = units.split(|u| !kept(u)).filter_map(|part| Way::said(&String::from_utf16_lossy(part)));
        let way = one(ways).filter(|_| parted.is_some());
        let filled = |w: &String| fills(w) || digits(w);
        let titles = kotlin::is_blank(rest)
            && one(head.iter().filter_map(|w| turn_of(w))).is_some()
            && head.iter().all(|w| filled(w) || turn_of(w).is_some());
        // Without a turn of its own a plan's head says its way and nothing else.
        let alone = || head.iter().all(|w| filled(w) || Way::of(w).is_some());
        let plan = way.is_some() && (turn.is_some() || alone());
        Self { turns, turn, way, titles, rest: rest.into(), plan, head }
    }
}

/// `Line.colon(line)`: where the head ends: the first colon outside brackets, or the first of all.
fn colon(line: &str) -> Option<usize> {
    let mut deep = 0_i32;
    for (at, c) in line.char_indices() {
        match c {
            '(' => deep += 1,
            ')' => deep -= 1,
            ':' if deep <= 0 => return Some(at),
            _ => {}
        }
    }
    line.find(':')
}

/// "2 Card, 1 Other, the Second": apart at a semicolon, and at a comma a count comes after, since a name may hold a comma.
fn listed(list: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for (at, c) in list.char_indices() {
        let counted = || kotlin::trim_start(&list[at + 1..]).encode_utf16().next().is_some_and(kotlin::is_digit);
        if c == ';' || c == ',' && counted() {
            out.push(String::new());
        } else if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    let nothing = |s: &str| {
        ["nothing", "none", "no cards", "\u{2013}", "-"].contains(&&*kotlin::lowercase(s.trim_end_matches('.')))
    };
    out.iter().map(|s| kotlin::trim(s)).filter(|s| !s.is_empty() && !nothing(s)).map(String::from).collect()
}

/// `MatchupWords.tellsToSide(text, names)`: whether a sentence tells its reader to side a card, and not that the opponent does
/// or that it never should be: a count straight after it ("side out 3 Card"), whatever the card, or one of those cards, by its
/// name or by its first two words where it has more. In doubt it is no such sentence, and is left to whoever judges the entry,
/// who has the deck's list.
#[must_use]
pub fn tells_to_side(text: &str, names: &[String]) -> bool {
    let cards: Vec<Vec<String>> = names
        .iter()
        .map(|n| words(&kotlin::lowercase(n)).into_iter().take(2).collect::<Vec<_>>())
        .filter(|c| !c.is_empty())
        .collect();
    kotlin::lowercase(text).split(['.', ';', '!', '?', '\n']).any(|sentence| {
        let w = words(sentence);
        let sided = sides(&w);
        // "Side out the 3 slow cards" names none, and is left to whoever judges the entry.
        let vague =
            |i: usize| w.get(i).is_some_and(|n| ["the", "your", "another", "every", "both"].contains(&n.as_str()));
        let counted = |i: &usize| !vague(i + 2) && siding_words::counted(&w, i + 2).is_some();
        sided.iter().any(counted)
            || !sided.is_empty() && cards.iter().any(|c| w.windows(c.len()).any(|there| there == c))
    })
}

/// `sides(w)`: where the words say to side out or in; nowhere where they say anything of them.
fn sides(w: &[String]) -> Vec<usize> {
    const BEFORE: usize = 4;
    const NEVER: [&str; 4] = ["never", "not", "don", "dont"];
    let others = |i: usize| siding_words::of_others(w, i);
    let after = |i: usize| i.checked_sub(1).is_some_and(|i| w[i] == "after" || w[i] == "before");
    if w.iter().any(|w| THEIRS.contains(&&**w)) {
        return Vec::new();
    }
    (0..w.len())
        .filter(|&i| {
            let moves =
                (w[i] == "side" || w[i] == "siding" && !after(i)) && w.get(i + 1).is_some_and(|w| Way::of(w).is_some());
            moves && !others(i) && !w[i.saturating_sub(BEFORE)..i].iter().any(|b| NEVER.contains(&&**b))
        })
        .collect()
}

/// `MatchupWords.general(ref)`: whether a source is nothing that was read: "general knowledge" and its like, whatever date
/// or hour is written after it. An address or a citation never is, nor one with a number of its own ("game 2").
#[must_use]
pub fn general(reference: &str) -> bool {
    const GENERAL: &str = " general common own my model training data memory experience understanding theory reasoning inference \
                           analysis assumption assumed known well the of and a as from game format meta yugioh unknown none n \
                           ai sense commonly widely generally inferred deduced obvious intuition gut feeling guess educated \
                           estimate judgment judgement ";
    // "#3" numbers what is said of nothing: it is no place in anything.
    let numbered =
        |t: &&str| t.strip_prefix('#').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let said: Vec<&str> = reference.split(' ').filter(|t| !numbered(t)).map(hourless).collect();
    if said.iter().any(|t| cites(t)) {
        return false;
    }
    let w = undated(words(&kotlin::lowercase(&said.join(" "))));
    if w.iter().any(|w| w.encode_utf16().any(kotlin::is_digit)) {
        return false;
    }
    w.iter().any(|w| w == "knowledge") || w.iter().all(|w| GENERAL.contains(&format!(" {w} ")))
}

/// `hourless(token)`: the token without its hour: "10:20" leaves nothing, "2026-12-28T10:20Z" its date.
fn hourless(token: &str) -> &str {
    let (date, end) = token.rsplit_once('T').unwrap_or(("", token));
    if hour(end) { date } else { token }
}

/// `hour(token)`: "10:20", "(9:05:00)", "10:20Z".
fn hour(token: &str) -> bool {
    let parts: Vec<&str> = token.trim_matches(['(', ')', ',', '.', ';', 'Z']).split(':').collect();
    matches!(parts.len(), 2 | 3)
        && matches!(parts[0].len(), 1 | 2)
        && parts[1..].iter().all(|p| p.len() == 2)
        && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
}

/// `cites(token)`: "course:marsh", "made.up/list": a colon with something straight after it, or a slash after a dot.
fn cites(token: &str) -> bool {
    token.find(':').is_some_and(|at| at + 1 < token.len())
        || token.find('.').is_some_and(|dot| token[dot..].contains('/'))
}

/// `undated(w)`: the words without the dates in them: "2026", "2026 12 28", "28 december 2026", "december 28th".
fn undated(w: Vec<String>) -> Vec<String> {
    const MONTHS: [&str; 24] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
        "jan",
        "feb",
        "mar",
        "apr",
        "jun",
        "jul",
        "aug",
        "sep",
        "sept",
        "oct",
        "nov",
        "dec",
    ];
    let ascii = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let day = |at: usize| {
        w.get(at).is_some_and(|d| {
            let d = ["st", "nd", "rd", "th"].iter().fold(&**d, |d, end| d.strip_suffix(end).unwrap_or(d));
            d.len() <= 2 && ascii(d)
        })
    };
    let month = |at: usize| w.get(at).is_some_and(|m| MONTHS.contains(&&**m));
    let year = |at: usize| {
        w.get(at).is_some_and(|y| matches!(y.len(), 4 | 8) && ascii(y) && (y.starts_with("19") || y.starts_with("20")))
    };
    let mut kept = vec![true; w.len()];
    let mut i = 0;
    while i < w.len() {
        let dated = if year(i) {
            match (day(i + 1) || month(i + 1), day(i + 2)) {
                (false, _) => 1,
                (true, false) => 2,
                (true, true) => 3,
            }
        } else if day(i) && (day(i + 1) || month(i + 1)) && year(i + 2) {
            3
        } else if day(i) && month(i + 1) {
            2
        } else if month(i) {
            match (day(i + 1), year(i + 2)) {
                (false, _) => 1,
                (true, false) => 2,
                (true, true) => 3,
            }
        } else {
            0
        };
        kept.iter_mut().skip(i).take(dated).for_each(|k| *k = false);
        i += dated.max(1);
    }
    w.into_iter().zip(kept).filter_map(|(w, kept)| kept.then_some(w)).collect()
}

/// The runs of letters and digits, a UTF-16 unit at a time.
pub(in crate::ai) fn words(s: &str) -> Vec<String> {
    let units: Vec<u16> = s.encode_utf16().collect();
    let runs = units.split(|u| !kotlin::is_letter_or_digit(*u));
    runs.filter(|r| !r.is_empty()).map(String::from_utf16_lossy).collect()
}
