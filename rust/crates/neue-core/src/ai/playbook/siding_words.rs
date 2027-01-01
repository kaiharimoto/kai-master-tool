//! Wordings of a siding plan that are not the form's ([`super::matchup_words::FORM`]): "-3 Card +1 Other", "Cut 3 Card", "Bring in all 3 Card", a
//! table, a line with no colon. They are not read as a plan, for a guess at one could judge what was never meant: they are found, so that whoever
//! wrote them is told the form and nothing stands unjudged (LATER 68).
//!
//! **In doubt nothing is found.** A verb that also tells of play ("bring in", "take out") counts only with a number and a card straight after it,
//! and only for a card that goes that way: out of the main deck, or in from the side deck and from nowhere else.
//!
//! Held by `tests/siding_words.rs`: no Kotlin came before it.

use crate::kotlin;

/// Words that say whose plan it is, when it is not the reader's.
pub(super) const THEIRS: [&str; 5] = ["they", "them", "their", "opponent", "opponents"];
/// What bars a move told of; "can't" and its like leave a "t" by itself.
const NEVER: [&str; 8] = ["never", "not", "don", "dont", "cannot", "cant", "t", "tried"];
/// All that may stand before "take out" and "swap" in a plan: these are said of play too, and there a card or a time stands before them.
const PLAIN: [&str; 12] =
    ["you", "should", "going", "first", "second", "on", "the", "play", "draw", "then", "and", "always"];
/// Who sides, in "most lists side out 3 Card": what others do, told, and nothing to do.
const OTHERS: [&str; 11] =
    ["lists", "decks", "builds", "players", "pilots", "people", "authors", "others", "many", "most", "some"];
/// What a number counts that is no card: "in 3 games", "3 of four rounds".
const NO_CARDS: [&str; 15] = [
    "game", "games", "round", "rounds", "match", "matches", "matchup", "matchups", "turn", "turns", "times", "minutes",
    "hands", "percent", "ways",
];

/// The cards a plan may move, by name: out of the main deck, and in from the side deck and nowhere else.
#[derive(Clone, Copy)]
pub(super) struct Moves<'a> {
    pub main: &'a [String],
    pub side: &'a [String],
}

fn digits(word: &str) -> bool {
    !word.is_empty() && word.len() <= 2 && word.bytes().all(|b| b.is_ascii_digit())
}

/// "3", "x3", "3x", "three".
fn number(word: &str) -> bool {
    let bare = word.strip_prefix('x').or_else(|| word.strip_suffix('x')).unwrap_or(word);
    digits(bare) || ["one", "two", "three", "four", "five"].contains(&word)
}

/// Where what is counted from `at` on begins: after "3", "all 3", "up to three copies of", "both". None where nothing is counted, or no card is.
pub(super) fn counted(w: &[String], at: usize) -> Option<usize> {
    let is = |i: usize, of: &[&str]| w.get(i).is_some_and(|w| of.contains(&w.as_str()));
    let mut i = at;
    while is(i, &["all", "up", "to", "your", "the", "another", "every", "both"]) {
        i += 1;
    }
    let whole = (at..i).any(|i| is(i, &["all", "every", "both"]));
    let said = w.get(i).is_some_and(|w| number(w));
    if said {
        i += 1;
    }
    // "3 of four rounds", "2 games of 3".
    let of_many = is(i, &["of"]) && w.get(i + 1).is_some_and(|w| number(w));
    if !(said || whole) || of_many || is(i, &NO_CARDS) {
        return None;
    }
    while is(i, &["copy", "copies", "of", "your", "the"]) {
        i += 1;
    }
    (i < w.len() && !is(i, &NO_CARDS)).then_some(i)
}

/// Whether one of `names` stands at `at`: by its first two words where it has more, one copy or many.
fn card(w: &[String], at: usize, names: &[String], words: fn(&str) -> Vec<String>) -> bool {
    past(w, at, names, words).is_some()
}

/// Where the words after the one of `names` that stands at `at` begin; none where none does.
fn past(w: &[String], at: usize, names: &[String], words: fn(&str) -> Vec<String>) -> Option<usize> {
    let called = |is: &String, called: &String, last: bool| {
        is == called || last && is.strip_suffix('s') == Some(called.as_str())
    };
    let ends = names.iter().filter_map(|name| {
        let whole = words(&kotlin::lowercase(name));
        let name: Vec<String> = whole.iter().take(2).cloned().collect();
        let there = w.get(at..at + name.len()).unwrap_or_default();
        let stands = !name.is_empty()
            && there.len() == name.len()
            && there.iter().zip(&name).enumerate().all(|(i, (is, of))| called(is, of, i + 1 == name.len()));
        let rest = whole.iter().enumerate().skip(2).zip(w.iter().skip(at + 2));
        let rest = rest.take_while(|((i, of), is)| called(is, of, i + 1 == whole.len())).count();
        stands.then_some(at + name.len() + rest)
    });
    ends.max()
}

/// Whether a card that ends at `end` is moved to or from a graveyard: "from the graveyard", "in your GY".
fn buried(w: &[String], end: usize) -> bool {
    let is = |i: usize, of: &[&str]| w.get(i).is_some_and(|w| of.contains(&w.as_str()));
    let at = end + 1 + usize::from(is(end + 1, &["the", "your"]));
    is(end, &["from", "in"]) && is(at, &["graveyard", "graveyards", "gy"])
}

/// Whether what follows a card, from `end` on, tells of a play and moves nothing between games: what it is done with or before, which is no game.
fn of_play(w: &[String], end: usize) -> bool {
    let is = |i: usize, of: &[&str]| w.get(i).is_some_and(|w| of.contains(&w.as_str()));
    is(end, &["with"]) && is(end + 1, &["the"])
        || is(end, &["before"]) && !is(end + 1, &["game", "games", "duel", "round", "siding"])
}

/// Whether `w` at `i` says what others side, and not what the reader does.
pub(super) fn of_others(w: &[String], i: usize) -> bool {
    i.checked_sub(1).is_some_and(|i| OTHERS.contains(&w[i].as_str()))
}

/// Where the words after a card of the side deck begin that comes in for what goes out, somewhere after `from`: "for 1 Card", "for the Card".
fn beside(w: &[String], from: usize, side: &[String], words: fn(&str) -> Vec<String>) -> Option<usize> {
    (from..w.len()).filter(|i| w[*i] == "for").find_map(|i| {
        let at = counted(w, i + 1).unwrap_or(i + 1 + usize::from(w.get(i + 1).is_some_and(|w| w == "a" || w == "the")));
        past(w, at, side, words)
    })
}

/// A sentence of `text` that moves cards in or out in other words than "side".
pub(super) fn moved(text: &str, of: Moves<'_>, words: fn(&str) -> Vec<String>) -> Option<String> {
    let moves = |sentence: &&str| {
        let w = words(&kotlin::lowercase(sentence));
        if w.iter().any(|w| THEIRS.contains(&w.as_str())) {
            return false;
        }
        (0..w.len()).any(|i| {
            let next = w.get(i + 1).map_or("", String::as_str);
            // Whether the verb is said of play as well, so that a count and a card are not enough.
            let (from, names, play) = match (w[i].as_str(), next) {
                ("take" | "swap", "out") => (i + 2, of.main, true),
                ("board", "out") => (i + 2, of.main, false),
                ("bring" | "board" | "swap", "in") => (i + 2, of.side, false),
                ("cut", _) => (i + 1, of.main, false),
                ("swap", _) => (i + 1, of.main, true),
                _ => return false,
            };
            let barred = of_others(&w, i) || w[i.saturating_sub(4)..i].iter().any(|b| NEVER.contains(&b.as_str()));
            // "Cut" and "board" are said of a list alone.
            let told = play || w[i] == "bring";
            let other = beside(&w, from, of.side, words);
            let plays = |end: usize| {
                told && (buried(&w, end) || other.map_or_else(|| of_play(&w, end), |other| buried(&w, other)))
            };
            let plain = || w[..i].iter().all(|w| PLAIN.contains(&w.as_str())) || other.is_some();
            let end = counted(&w, from).and_then(|at| past(&w, at, names, words));
            !barred && end.is_some_and(|end| !plays(end)) && (!play || plain())
        })
    };
    text.split(['.', ';', '!', '?', '\n']).find(moves).map(|s| kotlin::trim(s).to_string())
}

/// The line that takes cards out by a minus where another puts some in by a plus: "-3 Card +1 Other".
pub(super) fn signed(text: &str, of: Moves<'_>, words: fn(&str) -> Vec<String>) -> Option<String> {
    let line = |signs: &[char], names: &[String]| {
        kotlin::lines(text).into_iter().find(|line| {
            line.match_indices(signs).any(|(at, sign)| {
                let alone = line[..at].chars().next_back().is_none_or(|c| kotlin::is_whitespace_char(c) || c == '(');
                let after = &line[at + sign.len()..];
                let glued = after.starts_with(|c: char| c.is_ascii_digit());
                let w = words(&kotlin::lowercase(after));
                alone && glued && counted(&w, 0) == Some(1) && card(&w, 1, names, words)
            })
        })
    };
    let out = line(&['-', '\u{2212}', '\u{2013}'], of.main)?;
    line(&['+'], of.side).map(|_| kotlin::trim(out).to_string())
}

/// A row of a table whose columns are what goes out and what comes in. `way`: whether a column's head says one of them.
pub(super) fn tabled(text: &str, way: &dyn Fn(&str) -> bool, words: fn(&str) -> Vec<String>) -> Option<String> {
    let mut ways: Vec<usize> = Vec::new();
    for line in kotlin::lines(text) {
        let line = kotlin::trim(line);
        if !line.starts_with('|') {
            ways.clear();
            continue;
        }
        let cells: Vec<String> = line.trim_matches('|').split('|').map(kotlin::lowercase).collect();
        let theirs = cells.iter().flat_map(|c| words(c)).any(|w| THEIRS.contains(&w.as_str()));
        let heads: Vec<usize> = (0..cells.len()).filter(|i| way(&cells[*i])).collect();
        if !heads.is_empty() {
            ways = if theirs { Vec::new() } else { heads };
        } else if ways.iter().any(|i| cells.get(*i).is_some_and(|c| words(c).iter().any(|w| number(w)))) {
            return Some(line.to_string());
        }
    }
    None
}

/// Whether a line with no colon says a turn, and then "out" or "in" with a number of cards: "Going first, out 3 Card". The card is one that goes
/// that way, or "side" stands before it: a share of hands and a count of anything else come after those words as well.
pub(super) fn uncoloned(w: &[String], of: Moves<'_>, words: fn(&str) -> Vec<String>) -> bool {
    (1..w.len()).any(|i| {
        let names = match w[i].as_str() {
            "out" => of.main,
            "in" => of.side,
            _ => return false,
        };
        let digit = w.get(i + 1).is_some_and(|w| digits(w.trim_matches('x')));
        let sided = ["side", "siding", "sided"].contains(&w[i - 1].as_str());
        digit && !idiom(w, i) && counted(w, i + 1).is_some_and(|at| sided || card(w, at, names, words))
    })
}

/// "watch out", "a way out": no card goes anywhere.
pub(super) fn idiom(w: &[String], at: usize) -> bool {
    at.checked_sub(1).is_some_and(|i| ["watch", "look", "way", "ways"].contains(&w[i].as_str()))
}
