//! `core/ai/report/book/ReaderGuideTool.kt`: one call of `reader_guide` on a book, as the app runs it. A whole rewrite
//! names the base its read gave, and every number a write states is held to what was computed: the deck's facts, the
//! conversation's checks, or what the chapter already held. The file, its lock and the person's marks stay the app's.
//!
//! Parity lanes: `guide-writer`, and `ai-evidence` for [`REVIEW_QUEUE`], whose passages prove nothing.

use super::book_checks::number_texts;
use super::book_notes::BookNotes;
use super::book_writer::{self, Answer, Context, Written, done, refused};
use super::guide_book::{self, GuideBook};
use super::guide_review::{self, Against};
use super::{book_upgrade, guide_pages};
use crate::ai::evidence::evidence;
use crate::ai::report::reader_guide;
use crate::ai::{text_of, tool_spec, units};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::Failure;

/// `ReaderGuideTool.REVIEW_QUEUE`.
pub(crate) const REVIEW_QUEUE: &str = "review_queue";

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
];

/// `ReaderGuideTool.WRITES`: the actions that change the book.
pub const WRITES: &[&str] =
    &["set_outline", "set_front", "write_chapter", "replace_block", "add_section", "remove_chapter", "revise_prose"];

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

/// What a call is handed beside its input: what tools computed, and the notes on the deck.
#[derive(Clone, Copy, Default)]
pub struct Proofs<'a> {
    /// What tools computed and the notes say.
    pub sources: &'a [String],
    /// The answers of tools whose whole answer is a number.
    pub calculated: &'a [String],
    /// What was only read outside or read back: it stands behind a line that says whose number it is.
    pub heard: &'a [String],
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
    let unsourced = evidence::unsourced(&number_texts(sent), &all, proofs.calculated, &heard);
    let unsourced: Vec<String> = unsourced.into_iter().map(|c| c.written).collect();
    Ok((!unsourced.is_empty()).then(|| refused(book, numbers_refusal(&unsourced))))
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
        "remove_chapter" => Ok(book_writer::remove_chapter(book, id)),
        "facts" => say(book_writer::facts(book, ctx)),
        "revise_prose" => book_writer::revise_prose(book, chapter, ctx),
        "plan_upgrade" => {
            let titles: Vec<&str> = if id.is_empty() { book_upgrade::TEXTBOOK_TITLES.to_vec() } else { vec![id] };
            say(book_upgrade::words(&book_upgrade::plan(book, &titles)?))
        }
        _ => Ok(refused(book, format!("Actions: {}.", ACTIONS.join(", ")))),
    }
}
