//! The names in a list a person or Ai wrote, `any(a, b, c)`'s, where a name may hold commas of its own
//! (`docs/improve/names-with-commas.md`). Not Kotlin's: it cuts such a list at every comma.
//!
//! A name in quotes is one name, whatever it holds. The rest is cut at its commas, and the pieces are joined again into
//! the names the deck has, in a way that uses every piece. Two such ways that count different cards are refused, never
//! chosen between.

use crate::kotlin;

/// What a refusal adds where quotes would have helped.
pub(crate) const ADVICE: &str = "Put a name that holds a comma in quotes.";

/// The most brackets inside each other that are read: each list in a list is read inside the one round it.
const DEEPEST: usize = 64;

/// What stands between two commas of a list.
#[derive(Debug, PartialEq, Eq)]
struct Piece<'a> {
    /// What it says, without the quotes round it.
    text: &'a str,
    /// Whether it stood in quotes.
    quoted: bool,
}

/// A name that is cut by its own commas, and what it stands for.
pub(crate) struct LongName<T> {
    name: String,
    members: Vec<T>,
}

impl<T> LongName<T> {
    /// `name` and its members; none for a name a list never cuts.
    pub(crate) fn of(name: &str, members: impl FnOnce() -> Vec<T>) -> Option<Self> {
        (pieces(name).len() > 1).then(|| Self { name: name.to_string(), members: members() })
    }
}

/// The members of every name in `list`: `one` reads a name that is a piece by itself, and `long` holds the names that
/// commas cut.
///
/// # Errors
///
/// A piece that is part of no name, in `one`'s words; or a list that can be read two ways.
pub(crate) fn read<T: Clone + PartialEq>(
    list: &str,
    long: &[LongName<T>],
    one: impl Fn(&str) -> Result<Vec<T>, String>,
) -> Result<Vec<T>, String> {
    not_too_deep(list)?;
    let pieces = pieces(list);
    let end = pieces.len();
    let cut: Vec<(Vec<Piece>, &Vec<T>)> = long.iter().map(|n| (self::pieces(&n.name), &n.members)).collect();
    let mut alone: Vec<Result<Vec<T>, String>> = pieces.iter().map(|p| one(p.text)).collect();
    // The ways on from each piece: how many pieces a name takes, and its members.
    let ways: Vec<Vec<(usize, &Vec<T>)>> = (0..end)
        .map(|i| {
            let joined =
                cut.iter().filter(|(parts, _)| begins(&pieces[i..], parts)).map(|(parts, m)| (parts.len(), *m));
            joined.chain(alone[i].as_ref().ok().map(|m| (1, m))).collect()
        })
        .collect();
    // Whether the list can be read from its start to each piece, and from each piece to its end.
    let mut from_start = vec![false; end + 1];
    from_start[0] = true;
    for i in 0..end {
        if from_start[i] {
            ways[i].iter().for_each(|(n, _)| from_start[i + n] = true);
        }
    }
    let to_end = backwards(&ways, |_| true);
    if !to_end[0] {
        // The farthest any reading came: nothing goes on from there, so the piece by itself is no name either.
        let i = from_start.iter().rposition(|r| *r).unwrap_or(0);
        let why = alone.swap_remove(i).err().unwrap_or_default();
        return Err(if pieces[i].quoted || long.is_empty() {
            why
        } else {
            format!("{}. {ADVICE}", why.trim_end_matches('.'))
        });
    }
    let (ways, to_end) = (&ways, &to_end);
    let open = |i: usize| ways[i].iter().filter(move |(n, _)| to_end[i + n]);
    // Every name here stands in a full reading. A member two readings differ by is one that some full reading is without.
    let mut asked: Vec<&T> = Vec::new();
    for (_, members) in (0..end).filter(|i| from_start[*i]).flat_map(open) {
        members.iter().for_each(|m| {
            if !asked.contains(&m) {
                asked.push(m);
            }
        });
    }
    let two_ways = asked.iter().any(|m| backwards(ways, |members| !members.contains(m))[0]);
    if two_ways {
        let list = kotlin::trim(list);
        return Err(format!("\u{201c}{list}\u{201d} can be read two ways. Put each name in quotes."));
    }
    let mut all = Vec::new();
    let mut i = 0;
    while let Some((n, members)) = (i < end).then(|| open(i).next()).flatten() {
        all.extend(members.iter().cloned());
        i += n;
    }
    Ok(all)
}

/// Whether `word` can be read, a list inside a list, without running out of room to do it in.
///
/// # Errors
///
/// More than [`DEEPEST`] brackets are open at once.
pub(crate) fn not_too_deep(word: &str) -> Result<(), String> {
    if depth(word) > DEEPEST { Err("too many brackets inside each other".to_string()) } else { Ok(()) }
}

/// The most brackets open at once.
fn depth(list: &str) -> usize {
    let (mut open, mut most) = (0_usize, 0);
    for c in list.bytes() {
        match c {
            b'(' => open += 1,
            b')' => open = open.saturating_sub(1),
            _ => {}
        }
        most = open.max(most);
    }
    most
}

/// From each piece, whether the rest can be read to its end by names whose members `keep` takes.
fn backwards<T>(ways: &[Vec<(usize, &Vec<T>)>], keep: impl Fn(&Vec<T>) -> bool) -> Vec<bool> {
    let mut reads = vec![false; ways.len() + 1];
    reads[ways.len()] = true;
    for i in (0..ways.len()).rev() {
        reads[i] = ways[i].iter().any(|(n, members)| reads[i + n] && keep(members));
    }
    reads
}

/// Whether `pieces` begin with a name's own, whatever the case.
fn begins(pieces: &[Piece], parts: &[Piece]) -> bool {
    let same = |(a, b): (&Piece, &Piece)| a.quoted == b.quoted && kotlin::equals_ignore_case(a.text, b.text);
    pieces.len() >= parts.len() && pieces.iter().zip(parts).all(same)
}

/// A list cut at its commas, but not at one in quotes or in brackets. A piece is quoted when its quotes stand round the
/// whole of it: a name may have quotes inside. A bracket that never closes is a letter like any other.
fn pieces(list: &str) -> Vec<Piece<'_>> {
    let mut closes = vec![0; list.len()];
    let mut opened = Vec::new();
    for (i, c) in list.char_indices() {
        match c {
            '(' => opened.push(i),
            ')' => {
                if let Some(at) = opened.pop() {
                    closes[at] = i;
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    let mut from = 0;
    while from <= list.len() {
        let rest = &list[from..];
        let start = from + (rest.len() - kotlin::trim_start(rest).len());
        let quoted = list[start..].strip_prefix('"').and_then(|inner| {
            let (text, after) = inner.split_once('"')?;
            let after_it = kotlin::trim_start(after);
            (after_it.is_empty() || after_it.starts_with(',')).then_some((text, list.len() - after_it.len()))
        });
        let (piece, end) = quoted.map_or_else(
            || {
                let mut at = start;
                while let Some(c) = list[at..].chars().next().filter(|c| *c != ',') {
                    at = if c == '(' { closes[at].max(at) + 1 } else { at + c.len_utf8() };
                }
                (Piece { text: kotlin::trim(&list[start..at]), quoted: false }, at)
            },
            |(text, end)| (Piece { text: kotlin::trim(text), quoted: true }, end),
        );
        if !piece.text.trim_matches('"').is_empty() {
            out.push(piece);
        }
        from = end + 1;
    }
    out
}
