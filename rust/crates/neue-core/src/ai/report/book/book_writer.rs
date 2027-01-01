//! `core/ai/report/book/BookWriter.kt`: how Ai writes a book: the outline first, then a chapter at a time, each checked
//! before it is kept ([`super::book_checks`]). Pure: the app stores what comes back.
//!
//! Where a chapter, a section or a block does not read, Kotlin's answer carries kotlinx's own message; the port says why
//! in its own words, and the lane compares everything round them.
//!
//! Parity lane: `guide-writer`.

use super::book_checks::{TYPES, check, dangling, number_texts, repeated, ruled, ruled_front, version_guard};
use super::guide_book::{self, Block, Chapter, GuideBook, Section, from_tree, guide_name_key, is_iso_control};
use super::guide_facts;
use super::guide_home::{self, GuideHome};
use super::key_tagline::KeyTagline;
use super::lookups::Stats;
use super::{book_freshness, book_prose, book_style, guide_pages};
use crate::ai::lint::claim::Ruled;
use crate::ai::report::reader_guide::{self, Line, Role};
use crate::ai::siding_judge::Sided;
use crate::ai::style::writing_style::letter_or_digit;
use crate::ai::web::one_line;
use crate::ai::{take, tool_spec};
use crate::json::{Element, Object};
use crate::kotlin;
use crate::kotlinx::{Failure, Map, Typed};
use crate::model::deck::Deck;

/// `BookWriter.Context`: what a write is judged by.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    /// A card's printed name for a name as written, or none when there is no such card.
    pub known: &'a dyn Fn(&str) -> Option<String>,
    /// The open deck's main deck, a name a copy.
    pub deck: Option<&'a [String]>,
    /// When it is.
    pub now: i64,
    /// The deck's print, stamped on what is written.
    pub deck_print: &'a str,
    /// Ai's notes' print, stamped too.
    pub notes_hash: &'a str,
    /// The deck's Extra Deck by name, every copy.
    pub extra: Option<&'a [String]>,
    /// What each card is.
    pub stats: Stats<'a>,
    /// The app's own version.
    pub app_version: &'a str,
    /// All three ordered zones, for the private review queue alone.
    pub review_deck: Option<&'a Deck>,
    /// What is wrong with a siding plan on the guide's deck, out then in (`siding_judge`, B1391); none where no deck is at hand to
    /// judge by.
    pub sided: Option<Sided<'a>>,
    /// What the deck's rules say of something written, a sentence a rule (`ai/lint`); none where nothing holds them. Asked last, of
    /// what everything else lets through.
    pub ruled: Option<Ruled<'a>>,
}

/// `BookWriter.Result`: the book as it is now, unchanged when refused, and the words Ai reads back.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The book.
    pub book: GuideBook,
    /// The words.
    pub message: String,
    /// Whether it was done.
    pub ok: bool,
}

/// What an action answers: a refusal is an answer too, and an error is where Kotlin throws.
pub type Answer = Result<Written, Failure>;

pub(crate) fn done(book: GuideBook, message: String) -> Written {
    Written { book, message, ok: true }
}

pub(crate) fn refused(book: &GuideBook, message: impl Into<String>) -> Written {
    Written { book: book.clone(), message: message.into(), ok: false }
}

fn blank(text: &str) -> bool {
    kotlin::is_blank(text)
}

/// `o[key]?.jsonPrimitive?.content`, null's `null` too.
fn primitive<'a>(o: &'a Object, key: &str) -> Result<Option<&'a str>, Failure> {
    match o.get(key) {
        None | Some(Element::Null) => Ok(None),
        Some(e) => e.content().map(Some).ok_or_else(|| Failure::new(format!("{key:?} is no primitive"))),
    }
}

fn titles<'a>(chapters: impl Iterator<Item = &'a Chapter>) -> String {
    chapters.map(|c| c.title.as_str()).collect::<Vec<_>>().join(", ")
}

fn list(problems: &[String]) -> String {
    problems.iter().map(|p| format!("- {p}")).collect::<Vec<_>>().join("\n")
}

fn twice(sentences: Vec<String>) -> impl Iterator<Item = String> {
    sentences.into_iter().map(|s| format!("said twice in the chapter: \"{}\". Say it once.", take(&s, 80)))
}

fn nothing(refs: Vec<String>) -> impl Iterator<Item = String> {
    refs.into_iter()
        .map(|r| format!("{r} names nothing. Use a chapter or section ID, or the ref of a caption, formula or note."))
}

/// `BookWriter.chapterAt(book, id, title)`: the place of the chapter with this id, else of the one with this title: by its id
/// first, since its title may be the new one, and another's.
pub(super) fn chapter_at(book: &GuideBook, id: &str, title: &str) -> Option<usize> {
    let known = book.chapters.iter().position(|c| !blank(id) && c.id == id);
    known.or_else(|| book.chapters.iter().position(|c| !blank(title) && same_title(&c.title, title)))
}

fn same_title(a: &str, b: &str) -> bool {
    kotlin::equals_ignore_case(kotlin::trim(a), kotlin::trim(b))
}

/// `BookWriter.titleTaken(book, title, of)`: what stops a new `title` on the chapter at `of`: chapters are found by their
/// titles and ids too, so none takes another's. The title it has already is let stand: a guide may have two of one title
/// from before.
fn title_taken(book: &GuideBook, title: &str, of: Option<usize>) -> Vec<String> {
    if of.and_then(|at| book.chapters.get(at)).is_some_and(|c| same_title(&c.title, title)) {
        return Vec::new();
    }
    let others = book.chapters.iter().enumerate().filter(|(i, _)| Some(*i) != of);
    others
        .filter_map(|(_, c)| {
            if same_title(&c.title, title) {
                Some(format!("another chapter is titled \"{}\".", c.title))
            } else if same_title(&c.id, title) {
                Some(format!("\"{}\" is the id of another chapter, \"{}\".", kotlin::trim(title), c.title))
            } else {
                None
            }
        })
        .collect()
}

/// `BookWriter.outline(book, ctx)`: the book's plan for Ai.
///
/// # Errors
///
/// None a book can hold: no block is written here.
pub(crate) fn outline(book: &GuideBook, ctx: Option<&Context>) -> String {
    let older =
        ctx.map_or_else(Vec::new, |c| book_freshness::of(book, Some(c.deck_print), Some(c.notes_hash), &[]).older_deck);
    let mut head = format!("# {}", one_line::joined(&book.title));
    if !blank(&book.subtitle) {
        head.push_str(&format!(" \u{2014} {}", one_line::joined(&book.subtitle)));
    }
    head.push('\n');
    if !blank(&book.big_idea) {
        head.push_str(&format!("Big idea: {}\n", one_line::joined(&book.big_idea)));
    }
    head.push_str(&format!("{}\n", guide_pages::tagline(book)));
    let mut rest = String::new();
    if !blank(&book.reader_theme) {
        rest.push_str(&format!("Reader theme \u{2014} {}\n", one_line::joined(&book.reader_theme)));
    }
    rest.push_str(&format!("{}\n{}\n", guide_pages::home(book), guide_pages::names(book)));
    let roles: Vec<String> = book
        .roles
        .iter()
        .map(|r| format!("{} {}", one_line::joined(&r.name), r.cards.iter().map(|c| c.copies).sum::<i32>()))
        .collect();
    let roles = if roles.is_empty() { "none yet (set_front)".to_string() } else { roles.join("; ") };
    rest.push_str(&format!("Roles: {roles}\n"));
    if book.chapters.is_empty() {
        rest.push_str("No chapters yet: set_outline first.\n");
    }
    let mut part: Option<&str> = None;
    for (i, c) in book.chapters.iter().enumerate() {
        if !blank(&c.part) && Some(c.part.as_str()) != part {
            rest.push_str(&format!("Part \u{2014} {}\n", one_line::joined(&c.part)));
        }
        part = Some(&c.part);
        let size = if c.written() {
            format!("{} sections, {} blocks", c.sections.len(), c.blocks().count())
        } else {
            "planned".to_string()
        };
        let stale =
            if older.contains(&c.id) { " \u{2014} written on an older deck: check it and write it again" } else { "" };
        rest.push_str(&format!("{}. [{}] {} \u{2014} {size}{stale}\n", i + 1, c.id, one_line::joined(&c.title)));
        for s in &c.sections {
            let kinds = s.blocks.0.iter().map(Block::kind).collect::<Vec<_>>().join(", ");
            rest.push_str(&format!("   - [{}] {} ({kinds})\n", s.id, one_line::joined(&s.title)));
        }
    }
    let gaps = gaps(book, ctx);
    if !gaps.is_empty() {
        rest.push_str("\nStill to do for a textbook:\n");
        rest.push_str(&list(&gaps));
        rest.push('\n');
    }
    guide_pages::with_style(book, &head, &rest)
}

/// `BookWriter.gaps(book, ctx)`: what a textbook still lacks, said once the book has begun to be one.
#[must_use]
pub(crate) fn gaps(book: &GuideBook, ctx: Option<&Context>) -> Vec<String> {
    if !book.blocks().any(|b| matches!(b, Block::Claim(_) | Block::Choice(_) | Block::Abstract(_))) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some((ctx, deck)) = ctx.and_then(|c| c.deck.map(|d| (c, d))) {
        let explained: Vec<String> = book
            .blocks()
            .filter_map(|b| match b {
                Block::Choice(b) => Some(kotlin::lowercase(&(ctx.known)(&b.card).unwrap_or_else(|| b.card.clone()))),
                _ => None,
            })
            .collect();
        let mut missing = reader_guide::distinct(deck.to_vec());
        missing.retain(|c| !explained.contains(&kotlin::lowercase(c)));
        if !missing.is_empty() {
            out.push(format!("cards no \"choice\" explains yet: {}.", missing.join(", ")));
        }
    }
    let lacking =
        |wrong: &dyn Fn(&Chapter) -> bool| titles(book.chapters.iter().filter(|c| guide_book::kept(c) && wrong(c)));
    let opens = |c: &Chapter| matches!(c.sections.first().and_then(|s| s.blocks.0.first()), Some(Block::Abstract(_)));
    let without = lacking(&|c| !opens(c));
    if book.chapters.iter().any(|c| guide_book::kept(c) && !opens(c)) {
        out.push(format!("chapters with no \"abstract\" first: {without}."));
    }
    let ends = |c: &Chapter| c.blocks().any(|b| matches!(b, Block::Objectives(_)));
    let without = lacking(&|c| !ends(c));
    if book.chapters.iter().any(|c| guide_book::kept(c) && !ends(c)) {
        out.push(format!("chapters with no \"objectives\": {without}."));
    }
    out
}

/// The most chapters one outline sets: many times a long guide's.
const MOST_CHAPTERS: usize = 500;

/// `BookWriter.setOutline(book, chapters)`: the order of the chapters and the ones still to write. None is dropped here.
///
/// # Errors
///
/// A title, an id, a summary or a part that is a list or an object.
pub(crate) fn set_outline(book: &GuideBook, chapters: &[&Object], ctx: &Context) -> Answer {
    if chapters.is_empty() {
        return Ok(refused(book, "set_outline needs chapters: each a title, and a summary of what it will hold."));
    }
    if chapters.len() > MOST_CHAPTERS {
        return Ok(refused(book, format!("That is too many chapters for a guide: at most {MOST_CHAPTERS}.")));
    }
    let mut placed: Vec<Chapter> = Vec::new();
    let mut used: Vec<usize> = Vec::new();
    for o in chapters {
        let Some(title) = primitive(o, "title")?.filter(|t| !blank(t)) else { continue };
        let id = primitive(o, "id")?.unwrap_or_default();
        let at = chapter_at(book, id, title);
        // Not Kotlin's: it stood there twice, each of its blocks under the same id, and whatever is done by an id was done to one of them.
        if let Some(c) = at.filter(|at| used.contains(at)).and_then(|at| book.chapters.get(at)) {
            return Ok(refused(
                book,
                format!(
                    "Not set: two of these are the one chapter \"{}\" [{}]. Name each chapter once.",
                    c.title, c.id
                ),
            ));
        }
        used.extend(at);
        let mut chapter = at.and_then(|at| book.chapters.get(at).cloned()).unwrap_or_else(|| Chapter::new(id, title));
        chapter.title = title.to_string();
        if let Some(summary) = primitive(o, "summary")?.filter(|s| !blank(s)) {
            chapter.summary = summary.to_string();
        }
        if let Some(part) = primitive(o, "part")? {
            chapter.part = kotlin::trim(part).to_string();
        }
        placed.push(chapter);
    }
    let kept: Vec<Chapter> = book
        .chapters
        .iter()
        .enumerate()
        // By the chapters they are: one given another's title does not stand for the other.
        .filter(|(i, c)| c.written() && !used.contains(i))
        .map(|(_, c)| c.clone())
        .collect();
    let note = if kept.is_empty() {
        String::new()
    } else {
        format!(
            " Written chapters not in the outline were kept at the end: {} (remove_chapter to drop one).",
            titles(kept.iter())
        )
    };
    let mut next = book.clone();
    next.chapters = placed;
    next.chapters.extend(kept);
    let next = next.with_ids();
    let broken = ruled_front(book, &next, ctx)?;
    if !broken.is_empty() {
        return Ok(refused(book, format!("Not set: {}", broken.join(" "))));
    }
    let message = format!(
        "Outline set: {} chapters, {} written.{note}\n\n{}",
        next.chapters.len(),
        next.chapters.iter().filter(|c| c.written()).count(),
        outline(&next, None)
    );
    Ok(done(next, message))
}

/// The home `set_front` asks for, or the refusal.
fn front_home(book: &GuideBook, input: &Object) -> Result<Result<GuideHome, String>, Failure> {
    if tool_spec::bool(input, "reset_home") == Some(true) {
        return Ok(if input.get("home").is_some() {
            Err("Use home or reset_home in one edit.".to_string())
        } else {
            Ok(GuideHome::default())
        });
    }
    if input.get("home").is_none() {
        return Ok(Ok(book.home.clone()));
    }
    let Some(patch) = tool_spec::obj(input, "home") else {
        return Ok(Err("home needs a design object.".to_string()));
    };
    let Some(next) = guide_home::patch(&book.home, patch)? else {
        let why = "Check the field names and types in home. Use read_home for the current design.";
        return Ok(Err(why.to_string()));
    };
    Ok(match next.problem() {
        Some(why) => Err(why),
        None => Ok(next),
    })
}

fn front_tagline(book: &GuideBook, input: &Object) -> Result<KeyTagline, String> {
    let Some(raw) = input.get("key_tagline") else { return Ok(book.key_tagline.clone()) };
    if raw.as_object().is_none_or(|o| o.get("template").is_none()) {
        return Err("key_tagline needs an object with a template.".to_string());
    }
    let read: KeyTagline = from_tree(raw)
        .map_err(|_| "key_tagline did not read. Supply template and optional text and value as strings.".to_string())?;
    match read.problem() {
        Some(why) => Err(why),
        None => Ok(read),
    }
}

fn front_roles(input: &Object) -> Result<Option<Vec<Role>>, String> {
    let Some(Element::Array(items)) = input.get("roles") else { return Ok(None) };
    items.iter().map(from_tree::<Role>).collect::<Result<Vec<_>, _>>().map(Some).map_err(|e| {
        format!(
            "roles did not read: each is {{\"name\": \"Starters\", \"cards\": [{{\"card\": \"\u{2026}\", \"copies\": 3, \"note\": \"\u{2026}\"}}]}}. {e}"
        )
    })
}

/// What `set_front` is asked for beside its three words, or why it is refused.
struct Front {
    home: GuideHome,
    tagline: KeyTagline,
    reader_theme: String,
    writing_style: String,
    roles: Option<Vec<Role>>,
    aliases: Map<String, String>,
    archetypes: Map<String, String>,
}

fn front(book: &GuideBook, input: &Object, ctx: &Context) -> Result<Result<Front, String>, Failure> {
    let home = match front_home(book, input)? {
        Ok(home) => home,
        Err(why) => return Ok(Err(why)),
    };
    let words = |key: &str| match input.get(key) {
        Some(Element::Primitive { content, is_string: true }) => Some(Some(content.as_str())),
        Some(_) => Some(None),
        None => None,
    };
    Ok((|| {
        let tagline = front_tagline(book, input)?;
        let reader_theme = match words("reader_theme") {
            None => book.reader_theme.clone(),
            Some(Some(theme)) if ["", "light", "dark"].contains(&theme) => theme.to_string(),
            Some(_) => return Err("Use light, dark or an empty string for reader_theme.".to_string()),
        };
        let writing_style = match words("writing_style") {
            None => book.writing_style.clone(),
            Some(Some(style)) => kotlin::trim(style).to_string(),
            Some(None) => return Err("writing_style needs text. An empty string clears it.".to_string()),
        };
        let mut roles = front_roles(input)?;
        let unknown: Vec<&str> = roles
            .iter()
            .flatten()
            .flat_map(|r| &r.cards)
            .map(|c| c.card.as_str())
            .filter(|c| (ctx.known)(c).is_none())
            .collect();
        if !unknown.is_empty() {
            return Err(format!("Not cards: {}. Use names as printed (resolve_cards finds them).", unknown.join(", ")));
        }
        for c in roles.iter_mut().flatten().flat_map(|r| &mut r.cards) {
            if let Some(printed) = (ctx.known)(&c.card) {
                c.card = printed;
            }
        }
        let (aliases, archetypes) = patch_names(book, input, ctx)?;
        Ok(Front { home, tagline, reader_theme, writing_style, roles, aliases, archetypes })
    })())
}

/// `BookWriter.setFront(book, input, ctx)`: the title, the line under it, the big idea, the deck by role, and the
/// front's other parts, each left as it is unless it is given.
///
/// # Errors
///
/// A title, a subtitle or a big idea that is a list or an object.
pub(crate) fn set_front(book: &GuideBook, input: &Object, ctx: &Context) -> Answer {
    let f = match front(book, input, ctx)? {
        Ok(f) => f,
        Err(why) => return Ok(refused(book, why)),
    };
    let mut next = book.clone();
    if let Some(title) = primitive(input, "title")?.filter(|t| !blank(t)) {
        next.title = title.to_string();
    }
    if let Some(subtitle) = primitive(input, "subtitle")? {
        next.subtitle = subtitle.to_string();
    }
    if let Some(big_idea) = primitive(input, "big_idea")? {
        next.big_idea = big_idea.to_string();
    }
    next.key_tagline = f.tagline;
    next.writing_style = f.writing_style;
    next.reader_theme = f.reader_theme;
    next.home = f.home;
    next.card_aliases = f.aliases;
    next.archetypes = f.archetypes;
    if let Some(roles) = f.roles {
        next.roles = roles;
        // The roles are what the deck is read through: they were set on this deck.
        next.deck_print = ctx.deck_print.to_string();
    }
    if input.get("writing_style").is_some() && next.same(book) {
        return Ok(done(book.clone(), "Writing style unchanged.".to_string()));
    }
    let broken = ruled_front(book, &next, ctx)?;
    if !broken.is_empty() {
        return Ok(refused(book, format!("Not set: {}", broken.join(" "))));
    }
    next.updated_at = ctx.now;
    let message = format!("Front set.{}", mismatch(&next, ctx));
    Ok(done(next, message))
}

/// A card's printed name, when a name is one but for its case and its apostrophes.
fn printed(ctx: &Context, name: &str) -> Option<String> {
    (ctx.known)(name).filter(|p| guide_name_key(p) == guide_name_key(name))
}

/// The last entry whose key compares as `key`.
fn by_key<'a, V>(m: &'a Map<String, V>, key: &str) -> Option<&'a str> {
    m.0.iter().rev().map(|(k, _)| k.as_str()).find(|k| guide_name_key(k) == key)
}

/// One field of names edited a key at a time: a null takes an entry out.
fn patch(
    field: &str,
    saved: &Map<String, String>,
    input: &Object,
    ctx: &Context,
) -> Result<Map<String, String>, String> {
    let Some(changes) = input.get(field) else { return Ok(saved.clone()) };
    let Element::Object(changes) = changes else {
        return Err(format!("{field} needs an object. Use null for an entry to remove it."));
    };
    let mut seen: Vec<String> = Vec::new();
    let mut next = saved.clone();
    for (raw, value) in changes.entries() {
        let name = kotlin::trim(raw);
        let key = guide_name_key(name);
        if !name.chars().any(letter_or_digit)
            || name.chars().any(is_iso_control)
            || name.contains("[[")
            || name.contains("]]")
        {
            return Err(format!("Each name in {field} must be plain text on one line."));
        }
        if key.starts_with('#') || key.starts_with('^') {
            return Err("The prefixes # and ^ are reserved for guide references.".to_string());
        }
        if seen.contains(&key) {
            return Err(format!("Give {name} only once in {field}. Capitalization and apostrophe style are ignored."));
        }
        seen.push(key.clone());
        if let Some(old) = by_key(saved, &key) {
            next.0.retain(|(k, _)| k != old);
        }
        if matches!(value, Element::Null) {
            continue;
        }
        let Element::Primitive { content, is_string: true } = value else {
            return Err(format!("Use a string for {name} in {field} or null to remove it."));
        };
        if blank(content) {
            return Err(format!("Use a string for {name} in {field} or null to remove it."));
        }
        // A printed name may register itself when it only occurs in plain prose, and is never redirected.
        if printed(ctx, name).is_some() && !(field == "card_aliases" && key == guide_name_key(content)) {
            return Err(format!("{name} already names a card. Choose a distinct name in {field}."));
        }
        let to = kotlin::trim(content).to_string();
        match next.0.iter_mut().find(|(k, _)| k == name) {
            Some((_, v)) => *v = to,
            None => next.0.push((name.to_string(), to)),
        }
    }
    Ok(next)
}

/// `patchNames(book, input, ctx)`: just the supplied keys, each alias resolved against the archetypes as they will be.
#[allow(clippy::type_complexity)]
fn patch_names(
    book: &GuideBook,
    input: &Object,
    ctx: &Context,
) -> Result<(Map<String, String>, Map<String, String>), String> {
    if input.get("card_aliases").is_none() && input.get("archetypes").is_none() {
        return Ok((book.card_aliases.clone(), book.archetypes.clone()));
    }
    let archetypes = patch("archetypes", &book.archetypes, input, ctx)?;
    let mut aliases = patch("card_aliases", &book.card_aliases, input, ctx)?;
    for (name, target) in &mut aliases.0 {
        if by_key(&archetypes, &guide_name_key(name)).is_some() {
            return Err(format!("{name} already names an archetype. Choose a distinct short form."));
        }
        let key = guide_name_key(target);
        if let Some(family) = by_key(&archetypes, &key) {
            *target = family.to_string();
            continue;
        }
        // A card this device's pool lacks stays linked through an edit of something else.
        let held = book.card_aliases.0.iter().any(|(k, v)| k == name && v == target);
        if held && by_key(&book.archetypes, &key).is_none() {
            continue;
        }
        let Some(card) = printed(ctx, target) else {
            return Err(format!("For {name}, use a printed card name or a registered archetype instead of {target}."));
        };
        *target = card;
    }
    Ok((aliases, archetypes))
}

/// The chapter an element holds, or what to answer when it is none.
fn chapter_of(raw: Option<&Element>, needs: &str, tail: &str) -> Result<(Chapter, bool), String> {
    let Some(obj) = raw.and_then(Element::as_object) else { return Err(needs.to_string()) };
    let read = from_tree::<Chapter>(&Element::Object(obj.clone()))
        .map_err(|e| format!("The chapter did not read: {}.{tail}", take(&e.what, 400)))?;
    Ok((read, obj.get("part").is_some()))
}

fn sizes(c: &Chapter) -> String {
    format!("{} sections, {} blocks", c.sections.len(), c.blocks().count())
}

/// `c` with its cards as printed, stamped with the deck and the notes it is written on.
fn stamped(c: &Chapter, ctx: &Context) -> Chapter {
    let mut next = canonical(c, ctx);
    next.deck_print = ctx.deck_print.to_string();
    next.notes_hash = ctx.notes_hash.to_string();
    next
}

/// The deck's rules, asked of what every other check lets through: what one refuses, it alone refused.
fn last(problems: &mut Vec<String>, rules: impl FnOnce() -> Vec<String>) {
    if problems.is_empty() {
        problems.extend(rules());
    }
}

/// `BookWriter.writeChapter(book, chapter, ctx)`: replaces the chapter of the same id or title, or fills the planned one.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write, or an app version whose number is no `Int`.
pub(crate) fn write_chapter(book: &GuideBook, chapter: Option<&Element>, ctx: &Context) -> Answer {
    let needs =
        "write_chapter needs chapter: {\"title\", \"summary\", \"sections\": [{\"title\", \"blocks\": [...]}]}.";
    let tail = format!(" Each block needs \"type\": one of {}.", TYPES.join(", "));
    let (mut read, said_part) = match chapter_of(chapter, needs, &tail) {
        Ok(read) => read,
        Err(why) => return Ok(refused(book, why)),
    };
    read.title = kotlin::trim(&read.title).to_string();
    let at = chapter_at(book, &read.id, &read.title);
    let had = at.and_then(|at| book.chapters.get(at));
    let mut problems = version_guard(&read, ctx);
    problems.extend(check(&read, ctx, None));
    problems.extend(title_taken(book, &read.title, at));
    // What the chapter it replaces already said twice passes again.
    problems.extend(twice(repeated(&read, had)));
    problems.extend(nothing(dangling(book, &read)?));
    last(&mut problems, || ruled(&read, ctx, had));
    if !problems.is_empty() {
        return Ok(refused(book, format!("Not kept \u{2014} fix these and write it again:\n{}", list(&problems))));
    }
    let mut c = stamped(&read, ctx);
    c.part =
        if said_part { kotlin::trim(&read.part).to_string() } else { had.map(|h| h.part.clone()).unwrap_or_default() };
    let mut next = book.clone();
    match at.and_then(|at| next.chapters.get_mut(at)) {
        Some(place) => {
            c.id.clone_from(&place.id);
            *place = c;
        }
        None => next.chapters.push(c),
    }
    next.updated_at = ctx.now;
    let next = next.with_ids();
    let written = at
        .map_or_else(|| next.chapters.last(), |at| next.chapters.get(at))
        .ok_or_else(|| Failure::new("no such chapter"))?;
    let left = titles(next.chapters.iter().filter(|x| !x.written()));
    let more = if left.is_empty() && next.chapters.iter().all(Chapter::written) {
        " Every chapter in the outline is written.".to_string()
    } else {
        format!(" Still to write: {left}.")
    };
    let message = format!("Kept \"{}\": {}.{more}{}", written.title, sizes(written), mismatch(&next, ctx));
    Ok(done(next, message))
}

/// `BookWriter.reviseProse(book, chapter, ctx)`: a written chapter again with its words rewritten, kept only when
/// everything else is as it was ([`book_prose::check`]).
///
/// # Errors
///
/// As [`write_chapter`].
pub(crate) fn revise_prose(book: &GuideBook, chapter: Option<&Element>, ctx: &Context) -> Answer {
    let needs = "revise_prose needs chapter: the whole chapter as read_chapter gave it, its words rewritten.";
    let (mut read, _) = match chapter_of(chapter, needs, "") {
        Ok(read) => read,
        Err(why) => return Ok(refused(book, why)),
    };
    read.title = kotlin::trim(&read.title).to_string();
    let at = chapter_at(book, &read.id, &read.title);
    let Some((at, was)) = at.and_then(|at| book.chapters.get(at).map(|c| (at, c))).filter(|(_, c)| c.written()) else {
        return Ok(refused(
            book,
            "revise_prose rewrites the words of a chapter already written: write_chapter first, then read_chapter, then this.",
        ));
    };
    let mut problems = book_prose::check(was, &read)?;
    problems.extend(title_taken(book, &read.title, Some(at)));
    problems.extend(twice(repeated(&read, Some(was))));
    last(&mut problems, || ruled(&read, ctx, Some(was)));
    if !problems.is_empty() {
        return Ok(refused(book, format!("Not kept \u{2014} the pass may change words only:\n{}", list(&problems))));
    }
    let kept = book_prose::kept(was, &read);
    let words: usize = was
        .sections
        .iter()
        .zip(&kept.sections)
        .map(|(a, b)| {
            a.blocks.0.iter().zip(&b.blocks.0).filter(|(x, y)| !x.same(y)).count() + usize::from(a.title != b.title)
        })
        .sum();
    let changed = words + usize::from(was.title != kept.title);
    // Reported, never a gate: how the words measure before and after.
    let style = book_style::report(&book_prose::paragraphs(was)?, &book_prose::paragraphs(&kept)?);
    let message = format!(
        "Kept the rewritten words of \"{}\": {changed} of its blocks and titles reworded, every number, card, reference and quote as before.\n{style}",
        kept.title
    );
    let mut next = book.clone();
    next.chapters[at] = kept;
    next.updated_at = ctx.now;
    Ok(done(next, message))
}

/// `BookWriter.readChapter(book, id, from, forProse)`: a page of the chapter; read for the prose pass, the last page is
/// followed by what to do and the style it writes to.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub(crate) fn read_chapter(book: &GuideBook, id: &str, from: i32, for_prose: bool) -> Answer {
    let Some(c) = guide_pages::find(book, id) else {
        return Ok(refused(book, format!("No chapter {id}. {}", outline(book, None))));
    };
    if !for_prose {
        return Ok(done(book.clone(), guide_pages::json(c, from, 0)?.text));
    }
    let brief = format!(
        "\n\nRewrite its words for how they read, then revise_prose with the whole chapter (every page's sections, joined) and this base: every block, id, number, card, reference and quote as it is here.\n\n{}",
        book_style::prose_header()
    );
    let room = guide_pages::len(&brief) + guide_pages::len(book_style::READ_STYLE);
    let page = guide_pages::json(c, from, room)?;
    if page.next.is_some() {
        return Ok(done(book.clone(), page.text));
    }
    let left = guide_pages::PAGE - guide_pages::len(&page.text) - guide_pages::len(&brief);
    let voice = book_style::tool_preference(book, left);
    Ok(done(book.clone(), format!("{}{brief}{voice}", page.text)))
}

/// `BookWriter.baseRefusal(book, chapter, base)`: why writing over a written chapter needs reading it first, or none.
///
/// # Errors
///
/// An id or a title that is a list or an object, or a block kotlinx cannot write.
pub(crate) fn base_refusal(
    book: &GuideBook,
    chapter: Option<&Element>,
    base: Option<&str>,
) -> Result<Option<String>, Failure> {
    let Some(o) = chapter.and_then(Element::as_object) else { return Ok(None) };
    let id = primitive(o, "id")?.unwrap_or_default();
    let title = primitive(o, "title")?.unwrap_or_default();
    let had = chapter_at(book, id, title).and_then(|at| book.chapters.get(at)).filter(|c| c.written());
    let Some(had) = had else { return Ok(None) };
    let now = guide_pages::stamp(had)?;
    Ok(match base.filter(|b| !blank(b)) {
        None => Some(format!(
            "Not kept: \"{}\" is written, and a whole rewrite names the base its read's last page gave. read_chapter {} to its end (from=next_from until a page gives base), then write it again with base \u{2014} or fix one block with replace_block.",
            had.title, had.id
        )),
        Some(base) if kotlin::trim(base) != now => Some(format!(
            "Not kept: \"{}\" changed since that read (its base is no longer {base}). Read it again to its end, then write.",
            had.title
        )),
        Some(_) => None,
    })
}

/// How many of the blocks a rewrite leaves out are shown with their words; the rest by their ids.
const LOST_SHOWN: usize = 12;

/// The blocks of `had` that `now` has neither under their id nor word for word, each by its id.
#[must_use]
pub fn lost<'a>(had: &'a Chapter, now: &Chapter) -> Vec<&'a Block> {
    let bare = |b: &Block| b.with_id("");
    let kept: Vec<Block> = now.blocks().map(bare).collect();
    let there = |b: &Block| {
        let id = b.id();
        (!blank(&id) && now.blocks().any(|n| n.id() == id)) || kept.iter().any(|k| k.same(&bare(b)))
    };
    had.blocks().filter(|b| !there(b)).collect()
}

/// Why a whole rewrite of a written chapter is refused for the blocks it would take out; none where each is named in `drops`.
///
/// Whoever wrote it may have had its text cut short on the way, by a long result, by a full context or by its own summary, and then takes
/// out what it never saw. No reading proves otherwise, so what would go is asked of what is written. Not Kotlin's.
///
/// # Errors
///
/// As [`base_refusal`].
pub(crate) fn left_out(
    book: &GuideBook,
    chapter: Option<&Element>,
    drops: &[String],
) -> Result<Option<String>, Failure> {
    let Some(o) = chapter.and_then(Element::as_object) else { return Ok(None) };
    let id = primitive(o, "id")?.unwrap_or_default();
    let title = primitive(o, "title")?.unwrap_or_default();
    // One written before blocks had ids is given them, as its next write would.
    let book = book.with_ids();
    let had = chapter_at(&book, id, title).and_then(|at| book.chapters.get(at)).filter(|c| c.written());
    // One that does not read is refused for that.
    let Some((had, now)) = had.zip(chapter_of(chapter, "", "").ok().map(|(c, _)| c)) else { return Ok(None) };
    let gone: Vec<&Block> =
        lost(had, &now).into_iter().filter(|b| !drops.iter().any(|d| kotlin::trim(d) == b.id())).collect();
    if gone.is_empty() {
        return Ok(None);
    }
    let shown = gone.iter().take(LOST_SHOWN).map(|b| {
        let mut words = guide_book::tree(*b).map(|t| number_texts(Some(&t))).unwrap_or_default();
        words.retain(|w| *w != b.kind() && *w != b.id());
        format!("{} ({}: \u{201c}{}\u{201d})", b.id(), b.kind(), one_line::flat(&words.join(" "), 70))
    });
    let mut each: Vec<String> = shown.collect();
    each.extend(gone.iter().skip(LOST_SHOWN).map(|b| b.id()));
    Ok(Some(format!(
        "Not kept: this would take {} of the {} blocks out of \"{}\". If your read of it was cut short, read_chapter it again from the start and send them with the rest, each under its id, or use replace_block and add_section. Name in drops the ids of those that are meant to go.\n{}",
        gone.len(),
        had.blocks().count(),
        had.title,
        list(&each)
    )))
}

/// `BookWriter.replaceBlock(book, chapterId, blockId, with, ctx)`: one block replaced, checked as a chapter write is.
pub(crate) fn replace_block(
    book: &GuideBook,
    chapter_id: &str,
    block_id: &str,
    with: Option<&Element>,
    ctx: &Context,
) -> Written {
    let Some(at) = guide_pages::find_at(book, chapter_id) else {
        return refused(book, format!("No chapter {chapter_id}."));
    };
    let read = with
        .filter(|e| e.as_object().is_some())
        .ok_or_else(|| Failure::new("with must be a block object"))
        .and_then(from_tree::<Block>);
    let block = match read {
        Ok(block) => block,
        Err(e) => {
            return refused(
                book,
                format!(
                    "The block did not read: {}. It needs \"type\": one of {}.",
                    take(&e.what, 300),
                    TYPES.join(", ")
                ),
            );
        }
    };
    let c = &book.chapters[at];
    let (next, words) = guide_pages::replace_block(c, block_id, &block);
    let Some(next) = next else { return refused(book, words) };
    let mut problems = version_guard(&next, ctx);
    problems.extend(check(&next, ctx, Some(c)));
    last(&mut problems, || ruled(&next, ctx, Some(c)));
    if !problems.is_empty() {
        return refused(book, format!("Not kept \u{2014} fix these and replace it again:\n{}", list(&problems)));
    }
    let mut out = book.clone();
    out.chapters[at] = stamped(&next, ctx);
    out.updated_at = ctx.now;
    let words = words + &mismatch(book, ctx);
    done(out.with_ids(), words)
}

/// `BookWriter.addBaseRefusal(book, id, base)`: why a section is added only over the chapter as it was read, or none.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub(crate) fn add_base_refusal(book: &GuideBook, id: &str, base: Option<&str>) -> Result<Option<String>, Failure> {
    let Some(c) = guide_pages::find(book, id).filter(|c| c.written()) else { return Ok(None) };
    let now = guide_pages::stamp(c)?;
    Ok(match base.filter(|b| !blank(b)) {
        None => Some(format!(
            "Not kept: a section is added to \"{}\" with the base its read's last page gave. read_chapter {} to its end (from=next_from until a page gives base), then add_section with that base.",
            c.title, c.id
        )),
        Some(base) if kotlin::trim(base) != now => Some(format!(
            "Not kept: \"{}\" changed since that read (its base is no longer {base}). Read it again to its end, then add the section.",
            c.title
        )),
        Some(_) => None,
    })
}

/// An id for a new section no section or block of the book has, nor stands under.
fn section_id(book: &GuideBook, c: &Chapter, title: &str) -> String {
    let taken: Vec<String> = book
        .chapters
        .iter()
        .flat_map(|c| &c.sections)
        .flat_map(|s| std::iter::once(s.id.clone()).chain(s.blocks.0.iter().map(Block::id)))
        .collect();
    let slug = guide_book::slug(title);
    let name = if blank(&slug) { format!("s{}", c.sections.len() + 1) } else { slug };
    let stem = format!("{}/{name}", c.id);
    let mut id = stem.clone();
    let mut n = 1;
    while taken.iter().any(|t| *t == id || t.starts_with(&format!("{id}/"))) {
        n += 1;
        id = format!("{stem}-{n}");
    }
    id
}

/// `BookWriter.addSection(book, chapterId, after, section, ctx)`: a section added to a written chapter, every other block
/// as it was. What the chapter already got wrong passes again; what the new section gets wrong is refused.
///
/// # Errors
///
/// As [`write_chapter`].
pub(crate) fn add_section(
    book: &GuideBook,
    chapter_id: &str,
    after: Option<&str>,
    section: Option<&Element>,
    ctx: &Context,
) -> Answer {
    let Some(chapter_at) = guide_pages::find_at(book, chapter_id) else {
        return Ok(refused(book, format!("No chapter {chapter_id}. {}", outline(book, None))));
    };
    let c = &book.chapters[chapter_at];
    if !c.written() {
        return Ok(refused(book, format!("\"{}\" is not written yet: write_chapter writes it whole.", c.title)));
    }
    let Some(raw) = section.filter(|e| e.as_object().is_some()) else {
        return Ok(refused(book, "add_section needs section: {\"title\", \"blocks\": [...]}."));
    };
    let read = match from_tree::<Section>(raw) {
        Ok(read) => read,
        Err(e) => {
            return Ok(refused(
                book,
                format!(
                    "The section did not read: {}. It needs a \"title\" and \"blocks\", each with \"type\": one of {}.",
                    take(&e.what, 400),
                    TYPES.join(", ")
                ),
            ));
        }
    };
    if blank(&read.title) {
        return Ok(refused(book, "A section needs its title."));
    }
    if c.sections.iter().any(|s| kotlin::equals_ignore_case(&s.title, &read.title)) {
        return Ok(refused(
            book,
            format!(
                "\"{}\" already has a section \"{}\": give this one its own title, or replace_block that one's blocks.",
                c.title, read.title
            ),
        ));
    }
    let at = match after.filter(|a| !blank(a)) {
        None => c.sections.len(),
        Some(after) => {
            let name = kotlin::trim(after);
            let found = c.sections.iter().position(|s| s.id == name || kotlin::equals_ignore_case(&s.title, name));
            let Some(i) = found else {
                let all: Vec<String> = c.sections.iter().map(|s| format!("[{}] {}", s.id, s.title)).collect();
                return Ok(refused(
                    book,
                    format!("No section {after} in \"{}\": its sections are {}.", c.title, all.join(", ")),
                ));
            };
            i + 1
        }
    };
    // Ids of its own: an id Ai sent could name another block, and a person's marks find blocks by id.
    let mut fresh = read.clone();
    fresh.id = section_id(book, c, &read.title);
    fresh.blocks.0 = read.blocks.0.iter().map(|b| b.with_id("")).collect();
    let mut next = c.clone();
    next.sections.insert(at, fresh);
    let (had_problems, had_dangling) = (check(c, ctx, Some(c)), dangling(book, c)?);
    let mut problems = version_guard(&next, ctx);
    problems.extend(check(&next, ctx, Some(c)).into_iter().filter(|p| !had_problems.contains(p)));
    problems.extend(twice(repeated(&next, Some(c))));
    let lost = dangling(book, &next)?.into_iter().filter(|d| !had_dangling.contains(d)).collect();
    problems.extend(nothing(lost));
    last(&mut problems, || ruled(&next, ctx, Some(c)));
    if !problems.is_empty() {
        return Ok(refused(book, format!("Not kept \u{2014} fix these and add it again:\n{}", list(&problems))));
    }
    let mut out = book.clone();
    out.chapters[chapter_at] = stamped(&next, ctx);
    out.updated_at = ctx.now;
    let out = out.with_ids();
    // The first chapter with this id, as Kotlin looks it up.
    let holder = out.chapters.iter().find(|x| x.id == c.id).ok_or_else(|| Failure::new("no such chapter"))?;
    let added = holder.sections.get(at).ok_or_else(|| Failure::new("no such section"))?;
    let place = match at.checked_sub(1).and_then(|i| c.sections.get(i)) {
        Some(before) => format!("after \"{}\"", before.title),
        None => "first".to_string(),
    };
    let message = format!(
        "Added \"{}\" [{}] to \"{}\", {place}: {} blocks. The chapter now has {} sections, every other block as it was.{}",
        added.title,
        added.id,
        c.title,
        added.blocks.0.len(),
        c.sections.len() + 1,
        mismatch(&out, ctx)
    );
    Ok(done(out, message))
}

/// `BookWriter.removeChapter(book, id)`.
#[must_use]
pub(crate) fn remove_chapter(book: &GuideBook, id: &str) -> Written {
    let Some(at) = chapter_at(book, id, id) else {
        return refused(book, format!("No chapter {id}."));
    };
    let mut next = book.clone();
    let c = next.chapters.remove(at);
    done(next, format!("Removed \"{}\".", c.title))
}

/// `BookWriter.facts(book, ctx)`: the numbers to quote, worked out.
#[must_use]
pub(crate) fn facts(book: &GuideBook, ctx: &Context) -> String {
    let f = guide_facts::of(&book.roles, ctx.deck, &[], guide_facts::SEED);
    let Some(first) = f.roles.first().filter(|_| f.deck_size > 0) else {
        return "No deck to count: set_front with roles first (the deck by job, every card with its copies)."
            .to_string();
    };
    let size = f.deck_size;
    let percent = guide_facts::percent;
    let low = kotlin::lowercase;
    let roles: Vec<String> = f.roles.iter().map(|r| format!("{} {}", r.name, r.count)).collect();
    let mut out = format!("Deck: {size} cards. {}\n", roles.join("; "));
    out.push_str(&format!(
        "At least one {} card: {} going first (5 cards), {} going second (6).\n",
        low(&first.name),
        percent(f.start_first),
        percent(f.start_second)
    ));
    out.push_str(&format!("No {} card at all: {} of five-card hands.\n", low(&first.name), percent(f.brick)));
    for r in &f.roles {
        out.push_str(&format!(
            "At least one of the {} {} in five: {}.\n",
            r.count,
            low(&r.name),
            percent(guide_facts::odds(r.count, size, 5))
        ));
    }
    out.push_str("\nBy role, five cards (going first) and six (going second):\n");
    for r in &f.roles {
        let n = r.count;
        let p = |k: i32, hand: i32| percent(guide_facts::at_least(k, n, size, hand).p());
        let dist: Vec<String> = guide_facts::distribution(n, size, 5)
            .iter()
            .enumerate()
            .map(|(k, c)| format!("{k}: {}", percent(c.p())))
            .collect();
        let sens: Vec<String> = guide_facts::sensitivity(n, size, 5)
            .iter()
            .map(|(k, c)| format!("{k} copies {}", percent(c.p())))
            .collect();
        out.push_str(&format!(
            "- {} ({n}): at least one {} / {}; at least two {} / {}; none {}; exactly, in five: {}; one fewer or more: {}.\n",
            r.name,
            p(1, 5),
            p(1, 6),
            p(2, 5),
            p(2, 6),
            percent(guide_facts::none(n, size, 5).p()),
            dist.join(", "),
            sens.join(", ")
        ));
    }
    for b in f.roles.iter().skip(1) {
        let both = |hand: i32| percent(guide_facts::both(first.count, b.count, size, hand).p());
        out.push_str(&format!(
            "At least one of {} and one of {}: {} in five, {} in six.\n",
            low(&first.name),
            low(&b.name),
            both(5),
            both(6)
        ));
    }
    out.push_str("A card or role not listed: chart and worked blocks with \"compute\" draw its numbers from the deck; never type them.\n");
    out.push_str(kotlin::trim(&mismatch(book, ctx)));
    kotlin::trim(&out).to_string()
}

/// Card names as printed, wherever a block names one.
fn canonical(c: &Chapter, ctx: &Context) -> Chapter {
    let one = |name: &mut String| {
        if !blank(name)
            && let Some(printed) = (ctx.known)(name)
        {
            *name = printed;
        }
    };
    let all = |names: &mut Vec<String>| names.iter_mut().for_each(one);
    let line = |l: &mut Line| {
        for s in &mut l.steps {
            one(&mut s.card);
            all(&mut s.stopped_by);
        }
        all(&mut l.end_board);
        all(&mut l.end_set);
    };
    let side = |s: &mut guide_book::BoardSide| {
        all(&mut s.monsters);
        all(&mut s.spells);
    };
    let mut next = c.clone();
    for b in next.sections.iter_mut().flat_map(|s| s.blocks.0.iter_mut()) {
        match b {
            Block::Lesson(b) => one(&mut b.card),
            Block::Odds(b) => b.rows.iter_mut().for_each(|r| all(&mut r.cards)),
            Block::Engine(b) => b.edges.iter_mut().for_each(|e| {
                one(&mut e.from);
                one(&mut e.to);
            }),
            Block::Line(b) => line(&mut b.line),
            Block::Lanes(b) => line(&mut b.line),
            Block::Board(b) => {
                all(&mut b.up);
                all(&mut b.down);
            }
            Block::Ledger(b) => {
                all(&mut b.side.side_in);
                all(&mut b.side.side_out);
                one(&mut b.side.their_choke);
            }
            Block::Hands(b) => b.hands.iter_mut().for_each(|h| all(&mut h.cards)),
            Block::CardNotes(b) => b.cards.iter_mut().for_each(|x| one(&mut x.card)),
            Block::Callout(b) => one(&mut b.card),
            Block::Chart(b) => all(&mut b.cards),
            Block::Worked(b) => {
                all(&mut b.cards);
                all(&mut b.other_cards);
            }
            Block::Choice(b) => {
                one(&mut b.card);
                all(&mut b.instead);
            }
            Block::Lookup(b) => all(&mut b.cards),
            Block::Stepper(b) => {
                if let Some(p) = &mut b.position {
                    side(&mut p.you);
                    side(&mut p.them);
                }
                one(&mut b.target);
                for f in &mut b.frames {
                    f.you.iter_mut().for_each(side);
                    f.them.iter_mut().for_each(side);
                    all(&mut f.cards);
                    all(&mut f.lit);
                }
            }
            _ => {}
        }
    }
    next
}

/// The roles against the deck: a card the deck runs that no role names, a role's card the deck does not run.
fn mismatch(book: &GuideBook, ctx: &Context) -> String {
    let Some(deck) = ctx.deck.filter(|_| !book.roles.is_empty()) else { return String::new() };
    let cards: Vec<&String> = book.roles.iter().flat_map(|r| r.cards.iter().map(|c| &c.card)).collect();
    let in_roles: Vec<String> = cards.iter().map(|c| kotlin::lowercase(c)).collect();
    let in_deck: Vec<String> = deck.iter().map(|c| kotlin::lowercase(c)).collect();
    let mut missing = reader_guide::distinct(deck.to_vec());
    missing.retain(|c| !in_roles.contains(&kotlin::lowercase(c)));
    let extra: Vec<&str> =
        cards.iter().filter(|c| !in_deck.contains(&kotlin::lowercase(c))).map(|c| c.as_str()).collect();
    let mut out = String::new();
    if !missing.is_empty() {
        out.push_str(&format!("\nIn the deck but in no role: {} (set_front to place them).", missing.join(", ")));
    }
    if !extra.is_empty() {
        out.push_str(&format!("\nIn a role but not in the deck: {}.", extra.join(", ")));
    }
    out
}
