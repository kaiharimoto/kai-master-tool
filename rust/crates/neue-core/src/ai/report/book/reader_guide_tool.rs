//! `core/ai/report/book/ReaderGuideTool.kt`: one call of `reader_guide` on a book, as the app runs it. A whole rewrite
//! names the base its read gave, and every number a write states is held to what was computed: the deck's facts, the
//! conversation's checks, or what the chapter already held. The file, its lock and the person's marks stay the app's.
//!
//! Parity lanes: `guide-writer`, and `ai-evidence` for [`REVIEW_QUEUE`], whose passages prove nothing.

use super::book_checks::number_texts;
use super::book_notes::BookNotes;
use super::book_writer::{self, Answer, Context, Written, done, refused};
use super::chapter_past::{self, ChapterPast};
use super::guide_book::{self, GuideBook};
use super::guide_review::{self, Against};
use super::{book_upgrade, guide_pages};
use crate::ai::evidence::evidence;
use crate::ai::evidence::numbers::{self, Claimed};
use crate::ai::report::reader_guide;
use crate::ai::{text_of, tool_spec, units};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::Failure;

/// `ReaderGuideTool.REVIEW_QUEUE`.
pub(crate) const REVIEW_QUEUE: &str = "review_queue";

/// A chapter as it was before it was written over, listed and put back. Not Kotlin's.
pub const RESTORE: &str = "restore_chapter";

/// `ReaderGuideTool.ACTIONS`.
pub const ACTIONS: &[&str] = &[
    "outline",
    "set_outline",
    "set_front",
    "write_chapter",
    "read_chapter",
    "replace_block",
    "add_section",
    "remove_chapter",
    "facts",
    "revise_prose",
    "plan_upgrade",
    "read_home",
    REVIEW_QUEUE,
    RESTORE,
];

/// `ReaderGuideTool.WRITES`: the actions that change the book.
pub const WRITES: &[&str] = &[
    "set_outline",
    "set_front",
    "write_chapter",
    "replace_block",
    "add_section",
    "remove_chapter",
    "revise_prose",
    RESTORE,
];

/// `ReaderGuideTool.NUMBERS_REFUSAL`: how a refusal of a number nothing computed begins.
pub(crate) const NUMBERS_REFUSAL: &str = "Not written: the book's numbers";

/// `ReaderGuideTool.numbersRefusal(written)`.
#[must_use]
pub fn numbers_refusal(written: &[String]) -> String {
    let named: Vec<String> =
        reader_guide::distinct(written.to_vec()).iter().map(|w| format!("\u{201c}{w}\u{201d}")).collect();
    format!(
        "{NUMBERS_REFUSAL} are the deck's facts (the facts action) or a check's, and nothing computed {}. Compute it first, or leave the number out, or mark the line \u{201c}(estimate)\u{201d}.",
        named.join(", ")
    )
}

/// The words by which a line says that its number is a deck's share of the field: a chance to win against that deck is none.
const SHARES: [&str; 6] = ["share", "shares", "field", "room", "meta", "web"];

/// Why each number of a write is refused, beside what is asked of it: where it was looked for, and what was found there. The same words with
/// the same number pass in one conversation and not in another, and whoever wrote them could not tell why. Not Kotlin's.
fn looked_for(unsourced: &[(String, Claimed)], proofs: &Proofs) -> String {
    let heard: Vec<f64> = proofs.heard.iter().flat_map(|s| numbers::values(s, false)).collect();
    let mut lines: Vec<String> = Vec::new();
    for (text, c) in unsourced {
        let named = proofs.field.iter().find(|(name, _)| names(text, name));
        let why = match named {
            Some((name, share)) if (c.value * 100.0 - share).abs() < 10.0 => {
                format!("in your web {name} has a share of {share:.0}, in percent, which stands in a line that says it is its share")
            }
            _ if numbers::found(c, &heard) => {
                "it was read here or stands in the notes, and nothing worked it out: work it out, or say in the line whose it is, (per \u{2026})".to_string()
            }
            _ if evidence::attributed(text) => "the line says whose it is, and nothing read here has it".to_string(),
            _ => "nothing here has it".to_string(),
        };
        let line = format!("- \u{201c}{}\u{201d}: {why}.", c.written);
        if !lines.contains(&line) {
            lines.push(line);
        }
    }
    let worked = proofs.sources.len() + proofs.calculated.len();
    let of_here = match worked {
        0 => "this conversation, which has worked nothing out yet (what another one worked out does not count here)"
            .to_string(),
        n => format!("the {n} answers and notes this conversation can show"),
    };
    format!("\nLooked in {of_here}, the deck's facts, and the chapter as it stands.\n{}", lines.join("\n"))
}

/// Whether `text` names `deck`, whole words in any letters.
fn names(text: &str, deck: &str) -> bool {
    let (text, deck) = (kotlin::lowercase(text), kotlin::lowercase(kotlin::trim(deck)));
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    !deck.is_empty()
        && text
            .match_indices(&deck)
            .any(|(at, _)| edge(text[..at].chars().next_back()) && edge(text[at + deck.len()..].chars().next()))
}

/// The web's shares, for the facts. They are said without a sign of a percentage: one of them stands behind a line that names its deck
/// and says it is its share, and behind no other number that happens to be the same.
fn field_words(field: &[(String, f64)]) -> String {
    let each: Vec<String> = field.iter().map(|(name, share)| format!("{name} {share:.0}")).collect();
    if each.is_empty() {
        return String::new();
    }
    format!(
        "\nThe field, each deck's share of your web in percent, for a line that names the deck and says it is its share: {}.\n",
        each.join("; ")
    )
}

/// What a call is handed beside its input: what tools computed, and the notes on the deck.
#[derive(Clone, Copy, Default)]
pub struct Proofs<'a> {
    /// What tools computed and the notes say.
    pub sources: &'a [String],
    /// The answers of tools whose whole answer is a number.
    pub calculated: &'a [String],
    /// What was only read outside or read back: it stands behind a line that says whose number it is.
    pub heard: &'a [String],
    /// The decks of the web the guide's deck is in, each with its share in percent: the app's own, as the person set them.
    pub field: &'a [(String, f64)],
    /// The chapters as they were, for one to be put back; none where they cannot be read.
    pub past: Option<&'a ChapterPast>,
    /// The person's marks and decisions, handed in for a queue read alone.
    pub review_notes: Option<&'a BookNotes>,
}

/// At most `limit` units of a text, half a pair never left before the dots.
fn excerpt(s: &str, limit: usize) -> String {
    let all = units(s);
    if all.len() <= limit {
        return s.to_string();
    }
    let mut cut = &all[..limit - 1];
    while let Some((last, rest)) = cut.split_last()
        && (0xd800..0xdc00).contains(last)
    {
        cut = rest;
    }
    format!("{}\u{2026}", text_of(cut))
}

/// The open items and stale decisions, in pages of whole findings: an explicit projection, never a decision, a revision
/// or a note.
fn queue(book: &GuideBook, input: &Object, ctx: &Context, notes: &BookNotes) -> Answer {
    let fail = |why: &str| Ok(refused(book, why));
    if input.keys().any(|k| k != "action" && k != "id" && k != "from") {
        return fail("review_queue is read-only. Only id and from are optional.");
    }
    if !notes.review_storage_readable() {
        return fail("The review file needs attention in the app. Nothing changed.");
    }
    let chapter = if input.get("id").is_some() {
        let Some(id) = tool_spec::string(input, "id") else {
            return fail("Supply a chapter id or omit id for the whole guide.");
        };
        let Some(chapter) = guide_pages::find(book, id) else {
            return fail("No such chapter. Check the outline for its id.");
        };
        Some(chapter)
    } else {
        None
    };
    let start = match input.get("from") {
        None => 0,
        Some(from) => match from.int_or_null().and_then(|n| usize::try_from(n).ok()) {
            Some(n) => n,
            None => return fail("Use the previous page\u{2019}s next_from or omit from to start."),
        },
    };
    let deck_print = if kotlin::is_blank(ctx.deck_print) { &book.deck_print } else { ctx.deck_print };
    let against = Against { deck_print, deck: ctx.review_deck, teaching_hash: Some(ctx.notes_hash), now: ctx.now };
    let mut open = guide_review::scan(book, notes, against)?;
    open.retain(|i| (i.stale || !i.complete) && chapter.is_none_or(|c| i.chapter_id == c.id));
    if start > open.len() {
        return fail("The queue may have changed. Start again without from.");
    }
    let mut page: Vec<Element> = Vec::new();
    let mut room = guide_pages::PAGE - 200;
    for item in &open[start..] {
        let mut entry = Object::default();
        entry.put("key", Element::string(item.key.clone()));
        if !kotlin::is_blank(&item.chapter_id) {
            entry.put("id", Element::string(item.chapter_id.clone()));
            if !kotlin::is_blank(&item.block_id) {
                entry.put("block", Element::string(item.block_id.clone()));
            }
        }
        entry.put("location", Element::string(excerpt(&item.location, 180)));
        entry.put("signals", Element::Array(item.signals.iter().map(|s| Element::string(s.clone())).collect()));
        entry.put("stale", Element::literal(item.stale.to_string()));
        entry.put("text", Element::string(excerpt(&item.text, 350)));
        let entry = Element::Object(entry);
        room -= guide_pages::len(&json::to_text(&entry)) + 1;
        if room < 0 {
            if page.is_empty() {
                return fail("A review identifier is too long to show. Check the guide in the app.");
            }
            break;
        }
        page.push(entry);
    }
    let end = start + page.len();
    let mut out = Object::default();
    out.put(REVIEW_QUEUE, Element::literal("true"));
    out.put("total", Element::literal(open.len().to_string()));
    out.put("from", Element::literal(start.to_string()));
    if end < open.len() {
        out.put("next_from", Element::literal(end.to_string()));
    }
    out.put("items", Element::Array(page));
    Ok(done(book.clone(), json::to_text(&Element::Object(out))))
}

/// Why a write's numbers are refused, or none: each is one a tool computed, the deck's facts give, or the chapter it
/// changes already held.
fn number_problem(
    book: &GuideBook,
    input: &Object,
    action: &str,
    ctx: &Context,
    proofs: &Proofs,
) -> Result<Option<Written>, Failure> {
    let whole = action == "write_chapter";
    let sent = tool_spec::element(
        input,
        match action {
            "replace_block" => "with",
            "add_section" => "section",
            _ => "chapter",
        },
    );
    let said = |key: &str| {
        sent.and_then(Element::as_object).and_then(|o| o.get(key)).and_then(Element::content).unwrap_or_default()
    };
    let replaced = if whole {
        let (id, title) = (said("id"), said("title"));
        book_writer::chapter_at(book, id, title).and_then(|at| book.chapters.get(at))
    } else {
        guide_pages::find(book, tool_spec::string(input, "id").unwrap_or_default())
    };
    // An old import may use a block's id twice: one finding never changes two passages.
    if let Some(c) = replaced.filter(|_| action == "replace_block") {
        let unique =
            tool_spec::string(input, "block").is_some_and(|id| c.blocks().filter(|b| b.id() == id).count() <= 1);
        if !unique {
            let why = "A single edit needs a unique block id. Read the full chapter and fix its ids first.";
            return Ok(Some(refused(book, why)));
        }
    }
    let mut all: Vec<String> = proofs.sources.to_vec();
    all.push(book_writer::facts(book, ctx));
    let mut heard: Vec<String> = proofs.heard.to_vec();
    if let Some(c) = replaced {
        // One that said it was an estimate, or whose it was, passes only where the new words say so too.
        for t in number_texts(Some(&guide_book::tree(c)?)) {
            if evidence::plain(&t) { &mut all } else { &mut heard }.push(t);
        }
    }
    let mut unsourced: Vec<(String, Claimed)> = Vec::new();
    for text in number_texts(sent) {
        let one = std::slice::from_ref(&text);
        // A deck's share stands behind a line that names the deck and says it is a share, as a percentage alone.
        let of_the_web = |name: &str| names(&text, name) && SHARES.iter().any(|word| names(&text, word));
        let shares: Vec<f64> =
            proofs.field.iter().filter(|(name, _)| of_the_web(name)).map(|(_, share)| share / 100.0).collect();
        for c in evidence::unsourced(one, &all, proofs.calculated, &heard) {
            if !(c.written.contains('%') && numbers::found(&c, &shares)) {
                unsourced.push((text.clone(), c));
            }
        }
    }
    if unsourced.is_empty() {
        return Ok(None);
    }
    let written: Vec<String> = unsourced.iter().map(|(_, c)| c.written.clone()).collect();
    Ok(Some(refused(book, numbers_refusal(&written) + &looked_for(&unsourced, proofs))))
}

/// The versions kept of a chapter, or one of them put back in the chapter's place, over what the caller has read.
fn restore(
    book: &GuideBook,
    id: &str,
    (base, version): (Option<&str>, Option<i32>),
    now: i64,
    past: Option<&ChapterPast>,
) -> Answer {
    let Some(past) = past else {
        return Ok(refused(book, "What the chapters were before cannot be read by this version, so none is put back."));
    };
    // One taken out is asked for by the id or the title it had.
    let there = guide_pages::find(book, id);
    let gone = || past.kept.values().find(|w| w.chapter == id || w.text.titled(id)).map(|w| w.chapter.clone());
    let key = there.map(|c| c.id.clone()).or_else(gone).unwrap_or_default();
    let versions = chapter_past::versions(past, &key);
    if versions.is_empty() {
        return Ok(refused(
            book,
            format!("No earlier version of {id} is kept: only what the guide's writer wrote over is."),
        ));
    }
    let Some(n) = version else {
        let each: Vec<String> = versions
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let blocks = w.text.blocks().count();
                format!("- {}: \"{}\", {blocks} blocks, until {}", i + 1, w.text.title, when(w.at, now))
            })
            .collect();
        let how = "restore_chapter with version puts one back; over a chapter that is there, with its base as well.";
        return Ok(done(book.clone(), format!("{}\n{how}", each.join("\n"))));
    };
    let was = usize::try_from(n).ok().and_then(|n| versions.get(n.checked_sub(1)?));
    let Some(was) = was else { return Ok(refused(book, format!("Versions 1 to {} are kept.", versions.len()))) };
    if let Some(c) = there.filter(|c| c.written())
        && base.map(kotlin::trim) != Some(guide_pages::stamp(c)?.as_str())
    {
        let why = format!(
            "Not put back: \"{}\" is written, and what is there now goes with it. Read it to its end and give its base.",
            c.title
        );
        return Ok(refused(book, why));
    }
    let message = format!(
        "Put back \"{}\" as it was until {}. What it replaces is kept as version 1.",
        was.text.title,
        when(was.at, now)
    );
    Ok(done(chapter_past::put_back(book, was, now), message))
}

/// How long ago, for a list no person's clock is known to.
fn when(at: i64, now: i64) -> String {
    let minutes = now.saturating_sub(at).max(0) / 60_000;
    match minutes {
        0..=59 => format!("{minutes} min ago"),
        60..=2_879 => format!("{} h ago", minutes / 60),
        _ => format!("{} days ago", minutes / 1_440),
    }
}

/// `ReaderGuideTool.run(book, input, ctx, reviewNotes, sources, calculated)`: `input`'s action on `book`.
///
/// # Errors
///
/// Where Kotlin throws: a word of the input that is a list or an object, or a block kotlinx cannot write.
pub fn run(book: &GuideBook, input: &Object, ctx: &Context, proofs: &Proofs) -> Answer {
    let action = tool_spec::string(input, "action").unwrap_or_default();
    if ["methodology", "reviews", "reviewScope", "review_scope"].iter().any(|k| input.get(k).is_some()) {
        return Ok(refused(book, "Only the author can change reviews or methodology in the app."));
    }
    if action == REVIEW_QUEUE {
        let none = BookNotes::default();
        return queue(book, input, ctx, proofs.review_notes.unwrap_or(&none));
    }
    let id = tool_spec::string(input, "id").unwrap_or_default();
    let base = tool_spec::string(input, "base");
    let chapter = tool_spec::element(input, "chapter");
    let from = tool_spec::int(input, "from").unwrap_or(0);
    let which = tool_spec::string(input, "for");
    let unread = match action {
        "write_chapter" | "revise_prose" => book_writer::base_refusal(book, chapter, base)?,
        "add_section" => book_writer::add_base_refusal(book, id, base)?,
        _ => None,
    };
    if let Some(why) = unread {
        return Ok(refused(book, why));
    }
    if ["write_chapter", "replace_block", "add_section"].contains(&action)
        && let Some(refusal) = number_problem(book, input, action, ctx, proofs)?
    {
        return Ok(refusal);
    }
    if action == "write_chapter"
        && let Some(why) = book_writer::left_out(book, chapter, &tool_spec::strings(input, "drops"))?
    {
        return Ok(refused(book, why));
    }
    let say = |message: String| Ok(done(book.clone(), message));
    match action {
        "outline" => say(match which {
            Some("names") => guide_pages::names_json(book, from),
            Some("writing_style") => guide_pages::style_json(book, from),
            _ => book_writer::outline(book, Some(ctx)),
        }),
        "read_home" => say(guide_pages::home_json(&book.home, from)?),
        "set_outline" => book_writer::set_outline(book, &tool_spec::objects(input, "chapters"), ctx),
        "set_front" => book_writer::set_front(book, input, ctx),
        "write_chapter" => book_writer::write_chapter(book, chapter, ctx),
        "read_chapter" => book_writer::read_chapter(book, id, from, which == Some("prose")),
        "replace_block" => {
            let block = tool_spec::string(input, "block").unwrap_or_default();
            Ok(book_writer::replace_block(book, id, block, tool_spec::element(input, "with"), ctx))
        }
        "add_section" => {
            let after = tool_spec::string(input, "after");
            book_writer::add_section(book, id, after, tool_spec::element(input, "section"), ctx)
        }
        RESTORE => restore(book, id, (base, tool_spec::int(input, "version")), ctx.now, proofs.past),
        "remove_chapter" => Ok(book_writer::remove_chapter(book, id)),
        "facts" => say(book_writer::facts(book, ctx) + &field_words(proofs.field)),
        "revise_prose" => book_writer::revise_prose(book, chapter, ctx),
        "plan_upgrade" => {
            let titles: Vec<&str> = if id.is_empty() { book_upgrade::TEXTBOOK_TITLES.to_vec() } else { vec![id] };
            say(book_upgrade::words(&book_upgrade::plan(book, &titles)?))
        }
        _ => Ok(refused(book, format!("Actions: {}.", ACTIONS.join(", ")))),
    }
}
