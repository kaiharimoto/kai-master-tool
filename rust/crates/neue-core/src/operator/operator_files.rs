//! `core/operator/OperatorFiles.kt`: what the operator may never open, as paths under the data folder, and a long answer cut
//! to pages.
//!
//! The desk resolves the real path first and asks this of that one, relative to the data folder, as well as of what was typed.
//!
//! Parity lane: `operator-files`.

use super::operator_inbox::{AI_FILE, FILE};
use super::operator_log::{FOLDER, cut};
use crate::ai::web::untrusted::TAG;
use crate::backup::paths::{self, OfTable};
use crate::kotlin;

/// `REFUSED_FOLDERS`: refused whole: the keys, a command-line app's working folder, the study browser's logins.
pub const REFUSED_FOLDERS: &[&str] = &["secrets", "cli-run", "browser"];
/// Under `backups/`: the copies of the whole folder kept before it was taken over (`neue_store::adopt`), and what a way back put
/// aside. Every file of theirs stands in its own place too, where the rules below are asked of it.
const REFUSED_COPIES: &[&str] = &["before-", "replaced"];
/// Under `ai/`: the keys' old place, the phones' pins and a run's token.
const REFUSED_AI: &[&str] = &["credentials.", ".credentials", "remote/", "run/"];
/// The tables of two devices: their codes and the seats at them.
const TABLES: &str = "duel/net";
const REFUSED_NAMES: &[&str] = &["credentials.json", ".credentials.tmp", "members.json"];
/// Under `lounge/`: the duels on in its rooms, with both players' hands in them.
const REFUSED_LOUNGE: &str = "rooms";
const REFUSED_EXTENSIONS: &[&str] = &["jks", "p12", "pfx", "pem", "key", "keystore"];
const LONGEST: usize = 1024;

/// `THROUGH_THE_INBOX`: what is read only through the inbox, where Ai's words come in their envelope and end the lock's hold.
#[must_use]
pub fn through_the_inbox() -> Vec<String> {
    [FILE, AI_FILE].iter().flat_map(|f| [format!("{FOLDER}/{f}"), format!("{FOLDER}/.{f}.tmp")]).collect()
}

/// `normalise(typed)`: a relative path with `/` between its parts.
///
/// # Errors
///
/// Why it is refused, in words: absolute, a drive or a stream, `..` or `.`, a control character, too long.
pub fn normalise(typed: &str) -> Result<String, &'static str> {
    let t = kotlin::trim(typed).replace('\\', "/");
    if kotlin::length(&t) > LONGEST {
        return Err("Too long");
    }
    if t.chars().any(|c| c < ' ') {
        return Err("A control character in the path");
    }
    if t.starts_with(['/', '~']) || t.contains(':') {
        return Err("Paths are relative to the data folder: no absolute paths, drives or streams");
    }
    let parts: Vec<&str> = t.split('/').filter(|s| !s.is_empty()).collect();
    if parts.iter().any(|s| matches!(*s, "." | "..")) {
        return Err("No .. or . in a path");
    }
    Ok(parts.join("/"))
}

/// Whether `rel` is the folder of tables, or anything in it.
fn of_tables(rel: &str) -> bool {
    paths::of_a_table(rel) == Some(OfTable::Seats)
}

/// Whether a path is of the Lounge's rooms.
fn rooms(segments: &[&str]) -> bool {
    matches!(segments, [lounge, rooms, ..] if kotlin::equals_ignore_case(lounge, "lounge")
        && kotlin::equals_ignore_case(rooms, REFUSED_LOUNGE))
}

/// Whether what stands at `rel` holds keys, or the hashes of them, or the hands of a duel that is on: of what [`refusal`] refuses, the part that is nobody's to
/// read. A guide's review and Ai's messages are the person's own, and are refused to the operator alone.
#[must_use]
pub fn keys(rel: &str) -> bool {
    let segments: Vec<&str> = rel.split('/').collect();
    let name = kotlin::lowercase(segments[segments.len() - 1]);
    REFUSED_FOLDERS.contains(&segments[0])
        || rooms(&segments)
        || of_tables(rel)
        || rel.strip_prefix("ai/").is_some_and(|i| REFUSED_AI.iter().any(|r| i.starts_with(r)))
        || REFUSED_NAMES.contains(&name.as_str())
        || name.starts_with("credentials.")
        || name.rsplit_once('.').is_some_and(|(_, ending)| REFUSED_EXTENSIONS.contains(&ending))
}

/// `refusal(rel)`: why the operator may not open a path already normalised, or none.
#[must_use]
pub fn refusal(rel: &str) -> Option<String> {
    let segments: Vec<&str> = rel.split('/').collect();
    let first = segments[0];
    if REFUSED_FOLDERS.contains(&first) {
        return Some(format!("{first}/ is never opened: keys and logins live there"));
    }
    if let [backups, copy, ..] = segments[..]
        && kotlin::lowercase(backups) == "backups"
        && REFUSED_COPIES.iter().any(|r| kotlin::lowercase(copy).starts_with(r))
    {
        return Some(format!(
            "{backups}/{copy} is a copy of the data folder, never opened: read the file in its own place"
        ));
    }
    if let Some(inside) = rel.strip_prefix("ai/").filter(|i| REFUSED_AI.iter().any(|r| i.starts_with(r))) {
        return Some(format!("ai/{inside} is never opened: keys and pins live there"));
    }
    if of_tables(rel) {
        return Some(format!(
            "{TABLES}/ is never opened: a table's code and seats live there. Ask duel_state how the table stands"
        ));
    }
    // The author's private review, its half-written copies and sync's conflict copies among it.
    if let [ai, folder, name, ..] = segments[..]
        && kotlin::equals_ignore_case(ai, "ai")
        && ["guides", "guide-recovery"].contains(&kotlin::lowercase(folder).as_str())
        && kotlin::contains_ignore_case(name, ".notes.json")
    {
        return Some(
            "Guide reviews are private. Use reader_guide review_queue for pending items or outline for reader marks."
                .to_string(),
        );
    }
    let inbox = through_the_inbox();
    if inbox.iter().any(|f| f == rel) || inbox.contains(&kotlin::lowercase(rel)) {
        return Some(format!("{rel} is read through desk_inbox: Ai's words come in their envelope there"));
    }
    if !keys(rel) {
        return None;
    }
    if rooms(&segments) {
        return Some(format!("{rel} is never opened: a duel that is on is there, both hands with it"));
    }
    let name = kotlin::lowercase(segments[segments.len() - 1]);
    if REFUSED_NAMES.contains(&name.as_str()) || name.starts_with("credentials.") {
        return Some(format!("{name} is never opened: it holds keys or their hashes"));
    }
    let ending = name.rsplit_once('.').map(|(_, ending)| ending).filter(|e| REFUSED_EXTENSIONS.contains(e))?;
    Some(format!("A .{ending} file holds keys: never opened"))
}

/// `OperatorPaging.SIZE`: characters a page at most.
pub const PAGE: usize = 15_000;
const ROOM: usize = 300;

/// The opening tag of the envelope that `text` leaves open, and where an envelope's tag that was cut at its end begins.
fn left_open(text: &str) -> (Option<&str>, Option<usize>) {
    let (open, close) = (format!("<{TAG} source=\""), format!("</{TAG}>"));
    let opened = text.rfind(&open).filter(|at| text.rfind(&close).is_none_or(|closed| closed < *at));
    let tag = opened.and_then(|at| Some(&text[at..at + text[at..].find("\">")? + 2]));
    // One that is whole and has nothing in it yet goes with what it holds.
    let bare = |rest: &str| tag.is_none_or(|tag| rest.trim_end_matches('\n') == tag);
    let last = text.rfind('<').filter(|at| {
        let rest = &text[*at..];
        open.starts_with(rest) || close.starts_with(rest) && rest != close || opened == Some(*at) && bare(rest)
    });
    (tag, last)
}

/// `OperatorPaging.page(text, offset, more)`: a page of a text from `offset`, its footer saying what is left and naming the
/// argument that goes on. Words from outside stay in their envelope where a page ends or begins in it, which Kotlin's do not.
#[must_use]
pub fn page(text: &str, offset: i32, more: &str) -> String {
    let all = kotlin::length(text);
    let from = usize::try_from(offset).unwrap_or(0).min(all);
    let before = cut(text, 0, from);
    let begins = left_open(&before).0.map(|tag| format!("{tag}\n")).unwrap_or_default();
    let mut end = all.min(from + PAGE - ROOM - kotlin::length(&begins));
    let mut body = cut(text, from, end);
    let close = format!("</{TAG}>");
    // The page before ended it: nothing of it is left but its own end.
    let ended = if begins.is_empty() { None } else { body.trim_start_matches('\n').strip_prefix(&close) };
    body = match ended {
        Some(after) => after.to_string(),
        None => begins + &body,
    };
    // A tag is never cut in two: it goes whole to the page after.
    if end < all
        && let Some(at) = left_open(&body).1.filter(|at| *at > 0)
    {
        end -= kotlin::length(&body[at..]);
        body.truncate(at);
    }
    if left_open(&body).0.is_some() {
        body = format!("{}\n{close}", body.trim_end_matches('\n'));
    }
    if end < all {
        let left = all - end;
        format!("{body}\n\n[Characters {from}–{end} of {all}. {left} more: call again with {more}={end}.]")
    } else if from == 0 {
        body
    } else {
        format!("{body}\n\n[Characters {from}–{end} of {all}: the end.]")
    }
}
