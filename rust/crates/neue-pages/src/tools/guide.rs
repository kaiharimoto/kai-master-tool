//! The reader's guide (`AiMemoryTools.readerGuide`): a book about a deck, written a chapter at a time and checked as it goes, and
//! the writer's side of what its editor suggested. A book this version cannot read is never written over.

use std::collections::HashMap;
use std::sync::Arc;

use neue_core::ai::check::disputed;
use neue_core::ai::evidence::evidence::{self, Source};
use neue_core::ai::lint::claim::Claim;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::providers::model_names;
use neue_core::ai::report::book::book_notes::{self, BookNotes};
use neue_core::ai::report::book::book_suggestions::{self, Signed};
use neue_core::ai::report::book::book_writer::Context;
use neue_core::ai::report::book::chapter_past;
use neue_core::ai::report::book::guide_book::{self, Block, GuideBook};
use neue_core::ai::report::book::guide_over;
use neue_core::ai::report::book::lookups::CardStats;
use neue_core::ai::report::book::reader_guide_tool::{self, Proofs, WRITES};
use neue_core::ai::report::book::said_again;
use neue_core::ai::report::book::suggestions_tool;
use neue_core::ai::report::reader_guide;
use neue_core::ai::siding_judge;
use neue_core::ai::swarm::keep::keep_gates;
use neue_core::ai::tool_spec;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::kotlinx;
use neue_core::model::card::{Card, CardId};

use super::decks::{print, stored};
use super::memory::{about, admitted_source};
use super::{Answer, Desk, Group, Reply, crews, files};
use crate::library::now;
use crate::lint;
use crate::shell::{App, Held};
use crate::{brain_work, remote};

/// The reader's guide.
pub(crate) struct Guide;

/// `ReaderGuideTool.REVIEW_QUEUE`.
const REVIEW_QUEUE: &str = "review_queue";

/// What a Heavy Swarm unit may ask of the guide: to read it, and to write its one chapter.
const CHAPTERS_OWN: [&str; 7] =
    ["outline", "read_chapter", "facts", "write_chapter", "replace_block", "add_section", "revise_prose"];

type Told = Result<Answer, String>;

impl Group for Guide {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let unit = desk.caller.agent.as_ref().and_then(|agent| agent.unit.clone());
        (name == "reader_guide").then(|| write(desk, i, unit.as_ref()).into())
    }
}

#[allow(clippy::unnecessary_wraps)] // What every refusal here is returned as.
fn no(why: impl Into<String>) -> Told {
    Ok(Answer::fail(why))
}

#[allow(clippy::too_many_lines)] // One path for every action, as Kotlin has it.
fn write(desk: &mut Desk<'_>, i: &Object, unit: Option<&Arc<dyn crews::Unit>>) -> Told {
    let (id, name) = if let Some(unit) = unit {
        // A Heavy Swarm unit's deck is its own, whatever deck is open.
        let of = unit.deck().to_string();
        let name = super::learn::known_name(desk.app, &of).unwrap_or_default();
        (of, name)
    } else {
        let (Some(id), name) = about(desk) else {
            return no("Save the deck first: the guide belongs to a saved deck.");
        };
        (id, name)
    };
    if desk.book.as_ref().is_some_and(|book| book.deck != id) {
        return no(
            "Another deck was opened meanwhile: nothing is written. Say which deck's guide this is for, and try again.",
        );
    }
    // The web's shares are the app's own numbers, as the person set them.
    let field: Vec<(String, f64)> = brain_work::web_of(desk.app, &id)
        .into_iter()
        .filter(|d| !d.mine && d.share > 0.0)
        .map(|d| (d.name, d.share * 100.0))
        .collect();
    let action = tool_spec::string(i, "action").unwrap_or_default();
    // Only what writes is held to the deck's rules.
    let mut broken = lint::Deck::none();
    if WRITES.contains(&action) {
        broken = match lint::of(desk.app, &id) {
            Ok(rules) => rules,
            Err(why) => return no(why),
        };
        let heard = lint::said_in(desk.ran());
        broken.hears(desk.app, &heard);
    }
    let app = &*desk.app;
    let path = guide_book::path(&id);
    let text = files::read(app, &path);
    if text.is_none() && files::there(app, &path) {
        return no("This deck's guide book could not be read from the disk just now: nothing is written. Try again.");
    }
    let Some(book) = guide_book::read(text.as_deref())
        .or_else(|| text.as_deref().is_none_or(kotlin::is_blank).then(|| GuideBook::new(&name)))
    else {
        return no(
            "This deck's guide book cannot be read by this version: it may have been written by a newer one, or be damaged. Nothing is written over it. Update Neue on this device, or restore the book from a backup.",
        );
    };
    if let Some(unit) = unit
        && !CHAPTERS_OWN.contains(&action)
    {
        let id = unit.chapter().map(|(id, _)| id).unwrap_or_default();
        return no(format!(
            "A Heavy Swarm unit reads the guide and writes its own chapter, {id}: {action} is not for it."
        ));
    }
    // Nothing of a suggestion writes the book: it is done by the chapter's actions first, and "done" is taken only when seen.
    if suggestions_tool::ACTIONS.contains(&action) {
        return suggestions(desk, &id, &book, i);
    }
    // A unit reads what is kept with its own chapter on top, and what it writes is a draft.
    let stored_book = book;
    let book = unit.map_or_else(|| stored_book.clone(), |unit| unit.guide(&stored_book));
    // A unit's guide is its own draft over the one that is kept.
    let reader = if unit.is_some() { None } else { reader(desk) };
    if let Some(who) = reader.as_ref().filter(|_| action == "replace_block") {
        let unseen = desk.app.with(|read: &mut ReadBlocks, _| read.changed((who, &id), &book, i));
        if let Some(block) = unseen {
            return no(changed_since(&block)?);
        }
    }
    let app = &*desk.app;
    if unit.is_none() && WRITES.contains(&action) && remote::desk_writes(app, &id) {
        return no(
            "Heavy Swarm is studying this deck on your desk, which writes its guide book while it runs: write the book there, or pause the campaign.",
        );
    }
    if WRITES.contains(&action)
        && let Some(why) = disputed::refusal(&disputed::texts(i), desk.ran())
    {
        return no(&why);
    }
    let builder = &app.builder;
    let list = if builder.deck_id.as_ref() == Some(&id) {
        builder.deck.clone()
    } else {
        match stored(app, &id)? {
            Some(kept) => kept.entry.deck,
            None => return no("The deck this guide is about is gone."),
        }
    };
    let cards = &builder.cards;
    let names = |ids: &[CardId]| -> Vec<String> {
        ids.iter().filter_map(|id| cards.by_id(*id)).map(|c| c.name.clone()).collect()
    };
    let (main, extra) = (names(&list.main), names(&list.extra));
    let notes = files::read(app, &ai_memory::path(MemoryKind::Guide, Some(&id))).unwrap_or_default();
    // What a write is stamped with: the deck and Ai's notes it was written on, for the reader to check against.
    let (deck_print, notes_hash) = (print(cards, &list), reader_guide::hash_of(&notes));
    let rules = builder.rules();
    let stats = |name: &str| cards.by_name(name).map(|card| stats(card, rules.status_of(card).max_copies()));
    let known = |name: &str| cards.by_name(name).map(|card| card.name.clone());
    let sided =
        |out: &[String], into: &[String]| siding_judge::judge(&list, out, into, cards).err().unwrap_or_default();
    let asked = |claim: &Claim| broken.asks(app, claim);
    let ctx = Context {
        known: &known,
        deck: Some(&main),
        now: now(),
        deck_print: &deck_print,
        notes_hash: &notes_hash,
        extra: Some(&extra),
        stats: &stats,
        app_version: &app.version,
        review_deck: Some(&list),
        sided: Some(&sided),
        ruled: Some(&asked),
    };
    let of_reader = |app: &crate::shell::App| files::read(app, &book_notes::path(&id));
    let review = if action == REVIEW_QUEUE {
        let saved = of_reader(app);
        if saved.is_none() && files::there(app, &book_notes::path(&id)) {
            return no("Could not read the review queue. Try again.");
        }
        Some(book_notes::read(saved.as_deref()))
    } else {
        None
    };
    // A chapter's numbers are held to the facts, to what the conversation computed and to the notes on the deck.
    // One of Ai's own code vouches only while its package is admitted on this device, as in the guide.
    let entries = ai_memory::parse(&notes).entries;
    let code = desk.prefs().code_proofs;
    let admitted = |s: &Source| code && admitted_source(app, &id, &s.content);
    let mut held = evidence::for_book(&evidence::sources(desk.ran()), &entries, &admitted);
    // The numbers of what a unit's chapter teaches are its own to say again.
    if let Some((_, teaches)) = unit.and_then(|unit| unit.chapter()) {
        let playbook = files::playbook(app, &id);
        let of = |entry: &String| playbook.as_ref()?.entry(entry).map(keep_gates::text);
        held.sources.extend(teaches.iter().filter_map(of));
    }
    let earlier = chapter_past::path(&id);
    let earlier_text = files::read(app, &earlier);
    let past = if earlier_text.is_none() && files::there(app, &earlier) {
        None
    } else {
        chapter_past::read(earlier_text.as_deref())
    };
    let proofs = Proofs {
        sources: &held.sources,
        calculated: &held.calculated,
        heard: &held.heard,
        field: &field,
        past: past.as_ref(),
        review_notes: review.as_ref(),
    };
    let result = reader_guide_tool::run(&book, i, &ctx, &proofs).map_err(|why| why.what)?;
    broken.keep(app, &format!("guide:{action}"), &lint::call(desk.caller, &id, "reader_guide", i))?;
    if !result.ok {
        return no(result.message);
    }
    if let Some(unit) = unit.filter(|_| result.book != book) {
        unit.chaptered(&stored_book, &result.book, &evidence::sources(desk.ran()))?;
        let said = format!("{}\n(A draft for the advisor's Keep: it is not in the guide until kept.)", result.message);
        return Ok(Answer::ok(said, "Drafted a chapter of the guide"));
    }
    if result.book != book {
        let saved = if only_dressed(&book, &result.book) {
            result.book.clone()
        } else {
            GuideBook { notes_hash: notes_hash.clone(), ..result.book.clone() }
        };
        let after = guide_over::write_over(text.as_deref(), &saved).map_err(|why| why.what)?;
        // What it was is on the disk before it is written over. One a later app wrote is left as it is, and said.
        let kept = past.as_ref().map(|past| chapter_past::remember(past, (&book, &saved), action, now()));
        // One that is wound up while something else writes it is read again and the write refused.
        let written = app.books.with(|| {
            let stands = files::read(app, &path) == text;
            if !stands {
                return Ok(false);
            }
            if let Some(kept) = kept.filter(|kept| Some(kept) != past.as_ref()) {
                files::write(app, &chapter_past::path(&id), &chapter_past::write(&kept).map_err(|why| why.what)?)?;
            }
            files::write(app, &path, &after).map(|()| true)
        });
        if !written? {
            return no(
                "The guide book changed while this was being written: read it again and write the chapter again.",
            );
        }
        if let Some(kept) = desk.book.as_mut() {
            (kept.before, kept.after) = (text, Some(after));
        }
    }
    // The person's own marks in the reader: with the outline all of them, with a chapter that chapter's.
    let marks = |chapter: Option<&str>| {
        let kept: BookNotes = book_notes::read(of_reader(app).as_deref());
        book_notes::words(&kept, &result.book, chapter)
    };
    let marks = match action {
        "outline" if matches!(tool_spec::string(i, "for"), Some("names" | "writing_style")) => String::new(),
        "outline" => marks(None),
        "read_chapter" => marks(tool_spec::string(i, "id")),
        _ => String::new(),
    };
    // Not Kotlin's: what the guide says over across its chapters, for whoever writes it to look at.
    let again = if action == "outline" && tool_spec::string(i, "for").is_none() {
        said_again::listed(&result.book)
    } else {
        String::new()
    };
    let no_way_back = if result.book != book && past.is_none() {
        "What the chapter was could not be kept beside it: this device cannot read the earlier versions."
    } else {
        ""
    };
    if let Some(who) = &reader {
        desk.app
            .with(|read: &mut ReadBlocks, _| read.heard((who, &id), (&book, &result.book), (action, &result.message)));
    }
    let parts = [result.message, marks, again, no_way_back.to_string()];
    let said = parts.into_iter().filter(|part| !kotlin::is_blank(part)).collect::<Vec<_>>().join("\n\n");
    Ok(Answer::ok(said, summary(action, &book, &result.book)))
}

/// Who reads a guide by a tool: Claude at the desk, an agent, a study or a conversation, each by what it was shown itself. None for nobody's own.
fn reader(desk: &Desk<'_>) -> Option<String> {
    let caller = desk.caller;
    if caller.operator.is_some() {
        return Some("claude".to_string());
    }
    if let Some(agent) = &caller.agent {
        return Some(format!("agent:{}/{}", agent.crew, agent.task));
    }
    if let Some(study) = &caller.study {
        return Some(format!("study:{}", study.course));
    }
    caller.of.clone().or_else(|| caller.speaks_in(desk.talk).map(|s| s.id.clone())).map(|id| format!("talk:{id}"))
}

/// The most blocks remembered: some guides' worth. Past them all is let go of, and a block that is not remembered is replaced as it always was.
const REMEMBERED: usize = 20_000;

/// A guide's blocks as each who reads it last read or wrote them, by the reader, the deck and the block's id. Others write in the same guide, the person
/// by hand among them, and a block that was changed since is not replaced before whoever replaces it has seen what stands there (B1894).
#[derive(Default)]
struct ReadBlocks(HashMap<(String, String, String), Block>);

impl Held for ReadBlocks {
    fn make(_: &App) -> Self {
        Self::default()
    }
}

fn blocks(book: &GuideBook) -> impl Iterator<Item = &Block> {
    book.chapters.iter().flat_map(|c| &c.sections).flat_map(|s| &s.blocks.0)
}

impl ReadBlocks {
    /// The block that `input` would replace, where it is another than the one that was read. It is read from now on.
    fn changed(&mut self, (who, deck): (&str, &str), book: &GuideBook, input: &Object) -> Option<Block> {
        let id = tool_spec::string(input, "block")?;
        let now = blocks(book).find(|block| block.id() == id)?;
        let read = self.0.get_mut(&(who.to_string(), deck.to_string(), id.to_string())).filter(|read| *read != now)?;
        *read = now.clone();
        Some(now.clone())
    }

    /// What an answer told of the guide, `said` being its action and its words, and what the call wrote.
    fn heard(&mut self, (who, deck): (&str, &str), (was, is): (&GuideBook, &GuideBook), (action, words): (&str, &str)) {
        if self.0.len() > REMEMBERED {
            self.0.clear();
        }
        let before: HashMap<String, &Block> = blocks(was).map(|block| (block.id(), block)).collect();
        for block in blocks(is) {
            let id = block.id();
            let wrote = before.get(&id).is_none_or(|old| *old != block);
            if wrote || action == "read_chapter" && words.contains(&format!("\"id\":\"{id}\"")) {
                self.0.insert((who.to_string(), deck.to_string(), id), block.clone());
            }
        }
    }
}

fn changed_since(block: &Block) -> Result<String, String> {
    let stands = kotlinx::encode(block, &kotlinx::Config::DEFAULT).map_err(|why| why.what)?;
    Ok(format!(
        "Not replaced: this block has changed since you read it, and may hold the person's own words. It says now: {stands} Replace it again if you \
         still mean to, with what of theirs is to stay."
    ))
}

/// What a card is, for a table the book works out from the deck (`AiDocs.stats`).
pub(crate) fn stats(card: &Card, limit: usize) -> CardStats {
    CardStats {
        frame: card.frame_type.clone(),
        level: card.level,
        race: card.race.clone(),
        attribute: Some(card.attribute.name().into()),
        atk: card.atk,
        def: card.def,
        limit: i32::try_from(limit).unwrap_or(i32::MAX),
    }
}

/// Whether a write changed the book's design, its names or its voice and nothing else: that does not refresh the notes its prose
/// was written on.
fn only_dressed(was: &GuideBook, is: &GuideBook) -> bool {
    let dressed = is.home != was.home
        || is.card_aliases != was.card_aliases
        || is.archetypes != was.archetypes
        || is.writing_style != was.writing_style;
    dressed
        && GuideBook {
            home: was.home.clone(),
            card_aliases: was.card_aliases.clone(),
            archetypes: was.archetypes.clone(),
            writing_style: was.writing_style.clone(),
            updated_at: was.updated_at,
            ..is.clone()
        } == *was
}

fn summary(action: &str, was: &GuideBook, is: &GuideBook) -> &'static str {
    match action {
        "write_chapter" => "Wrote a chapter of the guide",
        "revise_prose" => "Reworded a chapter of the guide",
        "replace_block" => "Fixed a block of the guide",
        "add_section" => "Added a section to the guide",
        "set_outline" => "Planned the guide's chapters",
        "set_front" if is.home != was.home => "Updated the guide home design",
        "set_front" if is.writing_style != was.writing_style => "Updated the guide\u{2019}s writing style",
        "set_front" if is.card_aliases != was.card_aliases || is.archetypes != was.archetypes => {
            "Updated card aliases and archetypes"
        }
        "set_front" => "Set the guide's front",
        "read_home" => "Read the guide home design",
        REVIEW_QUEUE => "Read the guide review queue",
        "facts" => "Read the deck's numbers",
        "remove_chapter" => "Removed a chapter",
        reader_guide_tool::RESTORE if was != is => "Put back an earlier version of a chapter",
        "plan_upgrade" => "Planned the guide's upgrade",
        _ => "Read the guide",
    }
}

/// Only answers and comments are written, and only over the file as it was read; the person's own words never are. Who wrote is
/// stamped here and never read from the call.
fn suggestions(desk: &Desk<'_>, of: &str, book: &GuideBook, i: &Object) -> Told {
    let app = &*desk.app;
    let path = book_suggestions::path(of);
    let text = files::read(app, &path);
    if text.is_none() && files::there(app, &path) {
        return no(
            "This deck's Editor Suggestions could not be read from the disk just now: nothing is written. Try again.",
        );
    }
    let doc = book_suggestions::read(text.as_deref());
    if doc.whole() {
        return no(
            "This deck's Editor Suggestions cannot be read by this version: they may have been written by a newer one. Nothing is written over them.",
        );
    }
    let told = suggestions_tool::run(&doc, &book.with_ids(), i, &signed(desk)).map_err(|why| why.what)?;
    if !told.ok {
        return no(told.message);
    }
    if told.changed {
        let after = book_suggestions::write(&told.doc).map_err(|why| why.what)?;
        let written = app.books.with(|| {
            let stands = files::read(app, &path) == text;
            if stands { files::write(app, &path, &after).map(|()| true) } else { Ok(false) }
        });
        if !written? {
            return no(
                "The person changed their suggestions while this was being written: read them again (action suggestions), then answer.",
            );
        }
    }
    let summary = match tool_spec::string(i, "action") {
        Some("answer_suggestion") => "Answered a suggestion on the guide",
        Some("comment_suggestion") => "Commented on a suggestion on the guide",
        _ => "Read the person's suggestions on the guide",
    };
    Ok(Answer::ok(told.message, summary))
}

/// Claude at the desk, with no model; else Ai by its name now, the model its provider said answered, or the one asked for and
/// said so, and its connection's label.
fn signed(desk: &Desk<'_>) -> Signed {
    let at = now();
    if desk.caller.operator.is_some() {
        let name = "Claude (operator)".to_string();
        let none = String::new;
        return Signed { by: "claude".into(), name, model: none(), connection: none(), asked: false, at };
    }
    let agent = desk.caller.agent.as_ref();
    let connection = agent
        .and_then(|a| a.connection.as_ref())
        .or(desk.talk.run_connection.as_ref())
        .or_else(|| desk.prefs().connection());
    // The provider's own word is the panel's run's: an agent answers on a connection of its own, so its model is the asked one.
    let served = desk.talk.served.as_ref().filter(|(on, _)| agent.is_none() && connection.is_some_and(|c| c.id == *on));
    let served = served.map(|(_, model)| model.as_str()).filter(|m| !kotlin::is_blank(m));
    let model = served.unwrap_or_else(|| connection.map_or("", |c| &c.model));
    let provider = connection.map_or("", |c| &c.provider);
    let label = connection.map(|c| c.label.as_str()).filter(|l| !l.is_empty()).unwrap_or(provider);
    Signed {
        by: "ai".into(),
        name: desk.name(),
        model: if kotlin::is_blank(model) { String::new() } else { model_names::label(model, provider) },
        connection: label.into(),
        asked: served.is_none() && !kotlin::is_blank(model),
        at,
    }
}
