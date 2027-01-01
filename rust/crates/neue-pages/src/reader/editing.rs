//! `GuideTextEdit.kt`, and what `KeyTaglineEditor.kt` and `GuideHomeEditor.kt` save: a guide's own words changed by hand.
//! Only what somebody wrote can be written; numbers worked out, cards, copies and layout are their own tools'. A save reads
//! the file as it is now, changes only what was changed, by its address, and keeps every field and block this build does not
//! know.

use neue_core::ai::report::book::book_prose;
use neue_core::ai::report::book::guide_book::{self, Block, Chapter, GuideBook};
use neue_core::ai::report::book::guide_home::{self, GuideHome};
use neue_core::ai::report::book::key_tagline::KeyTagline;
use neue_core::ai::report::book::own_words::{self, Spot};
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Typed};

use super::shelf;
use crate::remote;
use crate::shell::App;

/// A place in a guide that its edits and its reordering leave the same (`GuidePlace`). A card's note goes by its printed name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Place {
    /// The chapter's id; empty for the guide's own title.
    pub chapter: String,
    /// The section's.
    pub section: String,
    /// The block's.
    pub block: String,
    /// The card, in a block of notes on cards.
    pub card: String,
    /// Whether it is how the guide is written.
    pub style: bool,
    /// The hand, in a block of hands.
    pub hand: Option<usize>,
    /// Whether it is what the guide tells its readers of how it was made.
    pub methodology: bool,
}

/// A part of the words at a place (`GuideField`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Its key.
    pub key: String,
    /// What it is called.
    pub label: String,
    /// What it says.
    pub value: String,
    /// Whether it may not be empty.
    pub required: bool,
    /// Whether it is one line.
    pub line: bool,
}

/// The words at a place, as they stood when they were read (`GuideEdit`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// Where.
    pub place: Place,
    /// What it is.
    pub title: String,
    /// Its parts.
    pub parts: Vec<Part>,
    /// Its address in the file as it was read. A save finds its own.
    path: Vec<Step>,
    /// The card or deck it is about.
    subject: String,
    /// The title of the guide that is begun by writing down its style.
    pub begins: Option<String>,
}

/// What was typed, by the parts' keys.
pub type Draft = Vec<(String, String)>;

/// A step of an address.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    In(&'static str),
    At(usize),
}

fn typed<'d>(draft: &'d Draft, key: &str) -> Option<&'d str> {
    draft.iter().find(|(k, _)| k == key).map(|(_, said)| said.as_str())
}

impl Edit {
    /// The card or deck it is about; empty for none.
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// Whether `other` is the same place with the same parts.
    pub fn same_place(&self, other: &Edit) -> bool {
        let keys = |edit: &Edit| edit.parts.iter().map(|p| p.key.clone()).collect::<Vec<_>>();
        self.place == other.place
            && self.title == other.title
            && self.subject == other.subject
            && keys(self) == keys(other)
    }

    /// The parts that `latest` and the draft have both changed, and not to the same.
    pub fn conflicts(&self, latest: &Edit, draft: &Draft) -> Vec<Part> {
        let both = |(was, now): &(&Part, &Part)| {
            let mine = typed(draft, &now.key).unwrap_or(&was.value);
            now.value != was.value && mine != was.value && now.value != mine
        };
        self.parts.iter().zip(&latest.parts).filter(both).map(|(_, now)| now.clone()).collect()
    }
}

fn part(key: &str, label: &str, value: &str) -> Part {
    let [key, label, value] = [key, label, value].map(ToString::to_string);
    Part { key, label, value, required: false, line: false }
}

fn needed(key: &str, label: &str, value: &str) -> Part {
    Part { required: true, ..part(key, label, value) }
}

fn one_line(part: Part) -> Part {
    Part { line: true, ..part }
}

fn heading(text: &str) -> Part {
    one_line(needed("title", "Title", text))
}

fn label(text: &str) -> Part {
    one_line(part("label", "Label (optional)", text))
}

/// The one of `all` that is `is`; none when there are none or several.
fn single<T>(all: &[T], is: impl Fn(&T) -> bool) -> Option<usize> {
    let mut found = all.iter().enumerate().filter(|(_, one)| is(one)).map(|(i, _)| i);
    found.next().filter(|_| found.next().is_none())
}

/// `GuideBook.editAt(place)`: the words somebody wrote there; none where nothing written stands, or in a chapter that is
/// only shown.
pub fn edit_at(book: &GuideBook, place: &Place) -> Option<Edit> {
    let of = |title: &str, parts: Vec<Part>, path: Vec<Step>, subject: &str| {
        let [title, subject] = [title, subject].map(ToString::to_string);
        Some(Edit { place: place.clone(), title, parts, path, subject, begins: None })
    };
    if place.methodology {
        return of("Methodology", vec![part("methodology", "Public disclosure", &book.methodology)], Vec::new(), "");
    }
    if place.style {
        return of(
            "Writing style",
            vec![part("writingStyle", "Voice and perspective", &book.writing_style)],
            Vec::new(),
            "",
        );
    }
    if kotlin::is_blank(&place.chapter) {
        let parts = vec![
            heading(&book.title),
            one_line(part("subtitle", "Subtitle", &book.subtitle)),
            part("bigIdea", "Main idea", &book.big_idea),
        ];
        return of("Guide title", parts, Vec::new(), "");
    }
    let ci = book.chapters.iter().position(|c| c.id == place.chapter)?;
    let chapter = &book.chapters[ci];
    if guide_book::is_view(chapter) {
        return None;
    }
    let mut path = vec![Step::In("chapters"), Step::At(ci)];
    if kotlin::is_blank(&place.section) {
        return of("Chapter", vec![heading(&chapter.title), part("summary", "Summary", &chapter.summary)], path, "");
    }
    let si = chapter.sections.iter().position(|s| s.id == place.section)?;
    let section = &chapter.sections[si];
    path.extend([Step::In("sections"), Step::At(si)]);
    if kotlin::is_blank(&place.block) {
        return of("Section", vec![heading(&section.title)], path, "");
    }
    let bi = single(&section.blocks.0, |b| b.id() == place.block)?;
    path.extend([Step::In("blocks"), Step::At(bi)]);
    let body = |text: &str| vec![needed("text", "Text", text)];
    match &section.blocks.0[bi] {
        Block::Text(b) => of("Paragraph", vec![needed("text", "Text", &b.text), label(&b.label)], path, ""),
        Block::Callout(b) => of("Callout", body(&b.text), path, &b.card),
        Block::Lesson(b) => of("Lesson", vec![needed("maxim", "Main point", &b.maxim), label(&b.label)], path, &b.card),
        Block::Abstract(b) => of("Overview", body(&b.text), path, ""),
        Block::Caption(b) => of("Caption", body(&b.text), path, ""),
        Block::Note(b) => {
            of("Endnote", vec![needed("text", "Text", &b.text), part("source", "Source", &b.source)], path, "")
        }
        Block::Hands(b) => {
            let at = place.hand?;
            let hand = b.hands.get(at)?;
            path.extend([Step::In("hands"), Step::At(at)]);
            let parts = vec![part("verdict", "Verdict", &hand.verdict), part("answer", "Answer", &hand.answer)];
            of("Opening hand", parts, path, &hand.cards.join(", "))
        }
        Block::CardNotes(b) => {
            let at = single(&b.cards, |c| c.card == place.card)?;
            path.extend([Step::In("cards"), Step::At(at)]);
            of("Card note", vec![part("note", &b.cards[at].card, &b.cards[at].note)], path, &place.card)
        }
        Block::Checklist(b) => of("Checklist", listed(&b.title, &b.items), path, ""),
        Block::Objectives(b) => of("Objectives", listed(&b.title, &b.items), path, ""),
        Block::Claim(b) => {
            let parts = vec![
                needed("claim", "Claim", &b.claim),
                part("mechanism", "How it works", &b.mechanism),
                part("evidence", "Evidence", &b.evidence),
                part("consequence", "What follows", &b.consequence),
            ];
            of("Claim", parts, path, "")
        }
        Block::Choice(b) => {
            let parts = vec![part("why", "Why this card", &b.why), part("count", "Why this many", &b.count)];
            of("Card choice", parts, path, &b.card)
        }
        Block::Term(b) => of("Definition", vec![needed("definition", &b.term, &b.definition)], path, &b.term),
        Block::Board(b) => of("Board", vec![part("caption", "Caption", &b.caption)], path, ""),
        Block::Formula(b) => of("Formula", vec![part("words", "Explanation", &b.words)], path, ""),
        Block::Line(b) => {
            path.push(Step::In("line"));
            of("Line", named(&b.line.name, &b.line.note), path, "")
        }
        Block::Lanes(b) => {
            path.push(Step::In("line"));
            of("Timeline", named(&b.line.name, &b.line.note), path, "")
        }
        Block::Ledger(b) => {
            path.push(Step::In("side"));
            let parts = vec![part("plan", "Plan", &b.side.plan), part("why", "Reason", &b.side.why)];
            of("Matchup", parts, path, &b.side.matchup)
        }
        _ => None,
    }
}

fn named(name: &str, note: &str) -> Vec<Part> {
    vec![one_line(needed("name", "Name", name)), part("note", "Note", note)]
}

fn listed(title: &str, items: &[String]) -> Vec<Part> {
    let item = |(i, text): (usize, &String)| needed(&format!("items.{i}"), &format!("Item {}", i + 1), text);
    [one_line(part("title", "Title", title))].into_iter().chain(items.iter().enumerate().map(item)).collect()
}

const CHANGED: &str = "This passage changed. Compare the saved text with your draft before saving.";
const UNAVAILABLE: &str = "This passage moved or was removed. Copy your draft and reopen the passage.";
const UNVERIFIED: &str = "The guide edit could not be verified. Copy your draft and reopen the guide.";

/// `check(!swarmWritesOnDesk(ai, deckId)) { why }`: whether the person's edit of `deck`'s guide may be kept here: not while a
/// campaign on their desk writes it, which would leave two devices with a book each.
///
/// # Errors
///
/// `why`: the desk writes it now.
pub(super) fn free(app: &App, deck: &str, why: &str) -> Result<(), String> {
    if remote::desk_writes(app, deck) { Err(why.to_string()) } else { Ok(()) }
}

/// `saveGuideText`: `draft` put where `base` was read.
///
/// # Errors
///
/// It cannot be done without writing over something, in the words said to the person.
pub fn save_text(app: &App, deck: &str, base: &Edit, draft: &Draft) -> Result<(), String> {
    save_edits(app, deck, &[(base.clone(), draft.clone())], None)
}

/// `saveGuideEdits`: several at once, checked and written together or not at all. A `chapter` that changed since it was
/// read refuses them all, though the lines edited are the same.
///
/// # Errors
///
/// As [`save_text`].
pub fn save_edits(app: &App, deck: &str, edits: &[(Edit, Draft)], chapter: Option<&Chapter>) -> Result<(), String> {
    app.books.with(|| save_edits_held(app, deck, edits, chapter))
}

fn save_edits_held(app: &App, deck: &str, edits: &[(Edit, Draft)], chapter: Option<&Chapter>) -> Result<(), String> {
    let file = guide_book::path(deck);
    // A style may be written down before a first chapter. A guide that was removed is never begun again by an edit.
    let raw = match shelf::read(app, &file) {
        Some(raw) => raw,
        None => match edits {
            [(edit, _)] if edit.place.style && edit.begins.is_some() && !shelf::there(app, &file) => {
                let seed = kotlinx::constant::<GuideBook>(r#"{"title":""}"#);
                let title = edit.begins.clone().unwrap_or_default();
                guide_book::write(&GuideBook { title, ..seed }).map_err(|_| UNVERIFIED)?
            }
            _ => return Err("The guide could not be read. Copy your draft and reopen the guide.".to_string()),
        },
    };
    let read = |raw: &str| guide_book::read(Some(raw)).map(|book| book.with_ids());
    let book = read(&raw).ok_or("The saved guide could not be read. Update Neue before saving.")?;
    let of = |book: &GuideBook, id: &str| single(&book.chapters, |c| c.id == id).map(|i| book.chapters[i].clone());
    if let Some(chapter) = chapter {
        let mine = edits.iter().all(|(edit, _)| edit.place.chapter == chapter.id);
        if !mine || of(&book, &chapter.id).as_ref() != Some(chapter) {
            return Err("This chapter changed during the review. Run a new pass on the latest text.".to_string());
        }
    }
    let original = json::parse(&raw).map_err(|_| UNVERIFIED)?;
    let mut updated = original.clone();
    let mut any = false;
    for (base, draft) in edits {
        if let Some(next) = patched(&updated, &book, base, draft)? {
            (updated, any) = (next, true);
        }
    }
    if !any {
        return Ok(());
    }
    let result = json::write_pretty(&updated).map_err(|_| UNVERIFIED)?;
    let verified = read(&result).ok_or(UNVERIFIED)?;
    if let Some(chapter) = chapter {
        let proposed = of(&verified, &chapter.id).ok_or(UNVERIFIED)?;
        let issues = book_prose::check(chapter, &proposed).map_err(|_| UNVERIFIED)?;
        if let Some(issue) = issues.into_iter().next() {
            return Err(issue);
        }
    }
    for (base, draft) in edits {
        let saved = edit_at(&verified, &base.place).ok_or(UNVERIFIED)?;
        let there = |part: &Part| {
            let Some(said) = typed(draft, &part.key).filter(|said| *said != part.value) else { return true };
            saved.parts.iter().any(|p| p.key == part.key && p.value == said)
        };
        if !base.parts.iter().all(there) {
            return Err(UNVERIFIED.to_string());
        }
    }
    // What a pass of Ai's suggested is picked by the person, and is Ai's wording all the same.
    if chapter.is_none() {
        note_own(app, deck, &changed(edits))?;
    }
    shelf::write(app, &file, &result)
}

/// The places and the words of `edits` that the person changed.
fn changed(edits: &[(Edit, Draft)]) -> Vec<(Spot, &str)> {
    let mut all = Vec::new();
    for (base, draft) in edits {
        let place = &base.place;
        let spot = match (place.chapter.as_str(), place.section.as_str(), place.block.as_str()) {
            _ if place.methodology => continue,
            ("", ..) => Spot::Cover,
            (chapter, "", _) => Spot::Chapter(chapter.to_string()),
            (_, section, "") => Spot::Section(section.to_string()),
            (.., block) => Spot::Block(block.to_string()),
        };
        let said = base.parts.iter().filter_map(|p| typed(draft, &p.key).filter(|said| *said != p.value));
        all.extend(said.map(|said| (spot.clone(), said)));
    }
    all
}

/// What the person wrote, noted as their own before the guide has it: a note of words that never came to stand says nothing. One that a later
/// app wrote is left as it is.
pub(super) fn note_own(app: &App, deck: &str, wrote: &[(Spot, &str)]) -> Result<(), String> {
    let path = own_words::path(deck);
    let text = shelf::read(app, &path);
    if text.is_none() && shelf::there(app, &path) {
        return Err("Which words of this guide are yours could not be read, so nothing was saved. Try again.".into());
    }
    let Some(was) = own_words::read(text.as_deref()) else { return Ok(()) };
    let own = wrote.iter().fold(was.clone(), |own, (spot, said)| own.noted(spot, said, shelf::now()));
    if own == was {
        return Ok(());
    }
    shelf::write(app, &path, &own_words::write(&own).map_err(|why| why.what)?)
}

/// `patchGuideText`: `source` with the draft's changes at their address; none when it changes nothing.
fn patched(source: &Element, book: &GuideBook, base: &Edit, draft: &Draft) -> Result<Option<Element>, String> {
    let current = edit_at(book, &base.place).filter(|now| base.same_place(now)).ok_or(UNAVAILABLE)?;
    if !base.conflicts(&current, draft).is_empty() {
        return Err(CHANGED.to_string());
    }
    let mut changes: Vec<(&str, &str)> = Vec::new();
    for (part, now) in base.parts.iter().zip(&current.parts) {
        let Some(said) = typed(draft, &part.key).filter(|said| *said != part.value && *said != now.value) else {
            continue;
        };
        if part.required && kotlin::is_blank(said) {
            return Err(format!("{} cannot be empty.", part.label));
        }
        changes.push((&part.key, said));
    }
    if changes.is_empty() {
        return Ok(None);
    }
    let mut next = source.clone();
    let place = &base.place;
    patch(&mut next, &current.path, &changes, place)?;
    let Element::Object(root) = &mut next else { return Err(UNAVAILABLE.to_string()) };
    stamp(root, book);
    Ok(Some(next))
}

/// `updatedAt`: now, and always later than it was.
pub(super) fn stamp(root: &mut Object, book: &GuideBook) {
    root.put("updatedAt", Element::literal(shelf::now().max(book.updated_at.wrapping_add(1)).to_string()));
}

/// The changes put into `node`, the rest of `path` away.
fn patch(node: &mut Element, path: &[Step], changes: &[(&str, &str)], place: &Place) -> Result<(), String> {
    let gone = || UNAVAILABLE.to_string();
    match path {
        [Step::In(key), Step::At(at), rest @ ..] => {
            let Element::Object(fields) = node else { return Err(gone()) };
            let Some(Element::Array(mut items)) = fields.get(key).cloned() else { return Err(gone()) };
            if *key == "blocks" && !items.iter().all(|item| matches!(item, Element::Object(_))) {
                return Err(gone());
            }
            let child = items.get_mut(*at).ok_or_else(gone)?;
            // An old guide's ids may be only its titles: a title changed keeps the notes and links by the old one.
            let id = match *key {
                "chapters" => &place.chapter,
                "sections" => &place.section,
                "blocks" => &place.block,
                _ => "",
            };
            if let (false, Element::Object(own)) = (id.is_empty(), &mut *child) {
                own.put("id", Element::string(id));
            }
            patch(child, rest, changes, place)?;
            fields.put(*key, Element::Array(items));
        }
        [Step::In(key), rest @ ..] => {
            let Element::Object(fields) = node else { return Err(gone()) };
            let mut child = fields.get(key).cloned().ok_or_else(gone)?;
            patch(&mut child, rest, changes, place)?;
            fields.put(*key, child);
        }
        [] => {
            let Element::Object(fields) = node else { return Err(gone()) };
            for (key, said) in changes {
                let Some(at) = key.strip_prefix("items.").and_then(|at| at.parse::<usize>().ok()) else {
                    fields.put(*key, Element::string(*said));
                    continue;
                };
                let Some(Element::Array(mut items)) = fields.get("items").cloned() else { return Err(gone()) };
                *items.get_mut(at).ok_or_else(gone)? = Element::string(*said);
                fields.put("items", Element::Array(items));
            }
        }
        [Step::At(_), ..] => return Err(gone()),
    }
    Ok(())
}

/// The guide as it is now and its file's fields, for a save of one of them.
fn latest(app: &App, deck: &str) -> Result<(GuideBook, Object), String> {
    let path = guide_book::path(deck);
    let text = shelf::read(app, &path).ok_or("The guide could not be read. Reopen it to try again.")?;
    let unread = "The saved guide could not be read. Reopen it to try again.";
    let book = guide_book::read(Some(&text)).ok_or(unread)?;
    match json::parse(&text) {
        Ok(Element::Object(fields)) => Ok((book, fields)),
        _ => Err(unread.to_string()),
    }
}

/// `saveKeyTagline`: the cover's line, changed from `original`; a chapter changed meanwhile keeps its change.
///
/// # Errors
///
/// It is no tagline, or the saved one changed since: in the words said to the person.
pub fn save_tagline(app: &App, deck: &str, original: &KeyTagline, next: &KeyTagline) -> Result<(), String> {
    app.books.with(|| save_tagline_held(app, deck, original, next))
}

fn save_tagline_held(app: &App, deck: &str, original: &KeyTagline, next: &KeyTagline) -> Result<(), String> {
    if let Some(problem) = next.problem() {
        return Err(problem);
    }
    let (book, mut fields) = latest(app, deck)?;
    if book.key_tagline == *next {
        return Ok(());
    }
    if book.key_tagline != *original {
        return Err("The saved tagline changed. Reopen Key tagline to edit the latest version.".to_string());
    }
    let unsaved = "The tagline could not be saved. Try again.";
    fields.put("keyTagline", next.write(&guide_book::JSON).map_err(|_| unsaved)?);
    stamp(&mut fields, &book);
    let text = json::write_pretty(&Element::Object(fields)).map_err(|_| unsaved)?;
    shelf::write(app, &guide_book::path(deck), &text)
}

/// `saveGuideHome`: the home's design, changed from `original`; what a newer build keeps in it stays.
///
/// # Errors
///
/// It is no design, or the saved one changed since: in the words said to the person.
pub fn save_home(app: &App, deck: &str, original: &GuideHome, next: &GuideHome) -> Result<(), String> {
    app.books.with(|| save_home_held(app, deck, original, next))
}

fn save_home_held(app: &App, deck: &str, original: &GuideHome, next: &GuideHome) -> Result<(), String> {
    if let Some(problem) = next.problem() {
        return Err(problem);
    }
    let (book, mut fields) = latest(app, deck)?;
    if book.home == *next {
        return Ok(());
    }
    if book.home != *original {
        return Err("The design has changed. Copy your design and reopen this guide before editing.".to_string());
    }
    let unverified = "The design could not be verified.";
    let written = guide_home::write(next).map_err(|_| unverified)?;
    let Ok(Element::Object(written)) = json::parse(&written) else { return Err(unverified.to_string()) };
    let mut home = fields.get("home").and_then(Element::as_object).cloned().unwrap_or_default();
    for (key, value) in written.entries() {
        home.put(key, value.clone());
    }
    fields.put("home", Element::Object(home));
    stamp(&mut fields, &book);
    let text = json::write_pretty(&Element::Object(fields)).map_err(|_| unverified)?;
    if guide_book::read(Some(&text)).is_none_or(|book| book.home != *next) {
        return Err(unverified.to_string());
    }
    shelf::write(app, &guide_book::path(deck), &text)
}

/// `GuideHome.withPicks(text)`: the home finished by a tuner's named picks, or a plain JSON object.
///
/// # Errors
///
/// They are neither.
pub fn with_picks(home: &GuideHome, text: &str) -> Result<GuideHome, String> {
    let raw = kotlin::trim(text);
    if raw.is_empty() {
        return Ok(GuideHome { finish: None, ..home.clone() });
    }
    let (first, rest) = raw.split_once('\n').unwrap_or((raw, raw));
    let named = kotlin::lowercase(kotlin::trim(first)).ends_with(" picks v2");
    let picks = if named { kotlin::trim(rest) } else { raw };
    match json::parse_strict(picks) {
        Ok(Element::Object(finish)) => Ok(GuideHome { finish: Some(finish), ..home.clone() }),
        _ => Err("Paste the settings from Copy picks or a JSON object.".to_string()),
    }
}
