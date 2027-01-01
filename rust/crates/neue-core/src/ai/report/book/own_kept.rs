//! What Ai writes over the person's own words in a guide ([`super::own_words`]) is held: theirs stand, and the change waits as a question with both
//! texts. Not Kotlin's.
//!
//! Everything else of the write goes in. What is held is a place as it stands and as Ai would have it ([`Stand`]), each enough to put the one in
//! the other's stead: a yes does it, and taking the yes back undoes it.

use super::guide_book::{self, Block, Chapter, GuideBook, Section};
use super::guide_quoted::Quoted;
use super::own_words::{OwnWords, Replaced, Spot, texts};
use crate::ai::questions::tray::Deed;
use crate::ai::take;
use crate::json::{self, Element, Object};
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::sync::sha256;

/// The kind of the question.
pub const KIND: &str = "guide-words";

/// The guide's cover.
pub const COVER: &str = "cover";
/// A chapter's title and summary.
const HEAD: &str = "chapter";
/// A section's title.
const HEADING: &str = "section";
/// A block.
const BLOCK: &str = "block";
/// A section, all of it.
const PART: &str = "part";
/// A chapter, all of it.
pub const WHOLE: &str = "whole";

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

kotlinx_class! {
    /// A place of a guide as it stands, or as Ai would have it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Stand {
        /// What is there: [`COVER`], [`WHOLE`] and the others.
        "what" => pub what: String,
        /// Its id.
        "id" => pub id: String = String::new(),
        /// The id of the chapter it is in.
        "chapter" => pub chapter: String = String::new(),
        /// That chapter's title.
        "called" => pub called: String = String::new(),
        /// The id of its section.
        "section" => pub section: String = String::new(),
        /// That section's title.
        "heading" => pub heading: String = String::new(),
        /// What stands before it, the nearest first: it goes back after the first of these that is there.
        "after" => pub after: Vec<String> = Vec::new(),
        /// The place as JSON; empty for nothing there.
        "text" => pub text: String = String::new(),
        /// The person's own words in it.
        "own" => pub own: Vec<String> = Vec::new(),
        /// What the person is shown of it, as the reader says it: their words as it stands, and the new ones as Ai would have it.
        "shown" => pub shown: String = String::new(),
        /// The other words that would go with theirs, so too.
        "goes" => pub goes: String = String::new(),
    }
}

/// A change of Ai's that waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// The place as it stands, the person's words in it.
    pub was: Stand,
    /// As Ai would have it.
    pub now: Stand,
}

impl Held {
    /// What a yes does.
    ///
    /// # Errors
    ///
    /// Never, for what this class holds.
    pub fn deed(&self) -> Result<Deed, Failure> {
        Ok(Deed {
            kind: KIND.into(),
            of: format!("{}:{}", self.was.what, self.was.id),
            data: kotlinx::encode(&self.now, &JSON)?,
            key: take(&sha256::hex_text(&self.now.text), 16),
            was: kotlinx::encode(&self.was, &JSON)?,
            deck: String::new(),
        })
    }

    /// What [`Self::deed`] wrote; none for another kind, or one that does not read.
    #[must_use]
    pub fn of(deed: &Deed) -> Option<Self> {
        let read = |text: &str| kotlinx::decode::<Stand>(text, &JSON).ok();
        (deed.kind == KIND).then(|| Some(Self { was: read(&deed.was)?, now: read(&deed.data)? })).flatten()
    }

    /// The words Ai would have there and that are not there now; empty where the place would go.
    #[must_use]
    pub fn new_words(&self) -> String {
        let stood = said(&self.was);
        said(&self.now).into_iter().filter(|text| !stood.contains(text)).collect::<Vec<_>>().join(" ")
    }

    /// The other words that stand there and would go with the person's.
    #[must_use]
    pub fn gone_words(&self) -> String {
        let (after, own) = (said(&self.now), &self.was.own);
        let goes = |text: &String| !after.contains(text) && !own.contains(text);
        said(&self.was).into_iter().filter(goes).collect::<Vec<_>>().join(" ")
    }

    /// Whether something would be otherwise there that is no words: a number in a table, a count, a mark.
    #[must_use]
    pub fn figures(&self) -> bool {
        figures(&self.was) != figures(&self.now)
    }
}

fn said(stand: &Stand) -> Vec<String> {
    json::parse(&stand.text).map(|tree| texts(&tree)).unwrap_or_default()
}

/// What stands at a place that is no words, in its order.
fn figures(stand: &Stand) -> Vec<(String, String)> {
    fn all(key: &str, e: &Element, out: &mut Vec<(String, String)>) {
        match e {
            Element::Object(o) => o.entries().for_each(|(k, e)| all(k, e, out)),
            Element::Array(items) => items.iter().for_each(|e| all(key, e, out)),
            Element::Primitive { content, is_string: false } => out.push((key.to_string(), content.clone())),
            _ => {}
        }
    }
    let mut out = Vec::new();
    if let Ok(tree) = json::parse(&stand.text) {
        all("", &tree, &mut out);
    }
    out
}

/// `next` with the person's words that `was` has and it has not, and what of it is held for them. All of it is, whoever writes and whatever a model
/// says they asked for: where they did, their yes is one press away.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn keep(own: &OwnWords, (was, next): (&GuideBook, &GuideBook)) -> Result<(GuideBook, Vec<Held>), Failure> {
    let (was, next) = (was.with_ids(), next.with_ids());
    let (mut book, mut held) = (next.clone(), Vec::<Held>::new());
    for gone in own.taken(&was, &next) {
        let Some(place) = Place::of(&was, &next, &gone) else { continue };
        if let Some(there) = held.iter_mut().find(|h| (&*h.was.what, &h.was.id) == (place.what, &place.id)) {
            there.was.own.extend(gone.was.texts);
            continue;
        }
        let now = Stand { text: place.text(&next)?, ..place.stand(&was) };
        let stood = Stand { text: place.kept(&was, &next, &gone)?, own: gone.was.texts, ..place.stand(&was) };
        book = put(&book, &stood)?.unwrap_or(book);
        held.push(Held { was: stood, now });
    }
    if !held.is_empty() {
        let (theirs, ais) = (Quoted::by(&book, &was.chapters), Quoted::by(&next, &was.chapters));
        for one in &mut held {
            (one.was.shown, one.was.goes) = (theirs.said(&one.was.own.join(" ")), theirs.said(&one.gone_words()));
            one.now.shown = ais.said(&one.new_words());
        }
    }
    Ok((book, held))
}

/// What came of putting a change in the place of what stands.
#[derive(Debug, Clone, PartialEq)]
pub enum Done {
    /// The guide with it.
    Changed(Box<GuideBook>),
    /// It stands already.
    Stands,
    /// Something else stands there by now, and is left.
    Another,
}

/// `to` put where `from` stands in `book`.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn turn(book: &GuideBook, from: &Stand, to: &Stand) -> Result<Done, Failure> {
    let book = book.with_ids();
    let place = Place { what: kind(&from.what), id: from.id.clone(), chapter: from.chapter.clone() };
    let there = place.text(&book)?;
    if there == to.text {
        return Ok(Done::Stands);
    }
    if there != from.text {
        return Ok(Done::Another);
    }
    Ok(put(&book, to)?.map_or(Done::Another, |book| Done::Changed(Box::new(book))))
}

/// One of the names above; the cover for one this version does not know, where nothing of it will fit.
fn kind(what: &str) -> &'static str {
    [HEAD, HEADING, BLOCK, PART, WHOLE].into_iter().find(|k| *k == what).unwrap_or(COVER)
}

/// Where a change is held.
struct Place {
    what: &'static str,
    id: String,
    chapter: String,
}

fn chapter<'a>(book: &'a GuideBook, id: &str) -> Option<&'a Chapter> {
    book.chapters.iter().find(|c| c.id == id)
}

fn section<'a>(book: &'a GuideBook, id: &str) -> Option<&'a Section> {
    book.chapters.iter().flat_map(|c| &c.sections).find(|s| s.id == id)
}

fn object(parts: &[(&str, &str)]) -> Result<String, Failure> {
    let mut out = Object::default();
    for (key, text) in parts {
        out.put(*key, Element::string(*text));
    }
    json::write_pretty(&Element::Object(out)).map_err(|why| Failure::new(why.to_string()))
}

fn cover(book: &GuideBook) -> [(&'static str, &String); 4] {
    [
        ("title", &book.title),
        ("subtitle", &book.subtitle),
        ("bigIdea", &book.big_idea),
        ("writingStyle", &book.writing_style),
    ]
}

impl Place {
    /// Where `gone` is held. A chapter or a section that is not in `next` at all is held whole, and a heading whose section Ai made into another goes
    /// over that one.
    fn of(was: &GuideBook, next: &GuideBook, gone: &Replaced) -> Option<Self> {
        let at = |what, id: &str, chapter: &str| Some(Self { what, id: id.into(), chapter: chapter.into() });
        let whose = |has: &dyn Fn(&Chapter) -> bool| was.chapters.iter().find(|c| has(c));
        let home = match &gone.was.spot {
            Spot::Cover => return at(COVER, "", ""),
            Spot::Chapter(id) => whose(&|c| c.id == *id),
            Spot::Section(id) => whose(&|c| c.sections.iter().any(|s| s.id == *id)),
            Spot::Block(id) => whose(&|c| c.blocks().any(|b| b.id() == *id)),
        }?;
        if gone.now.is_none() && chapter(next, &home.id).is_none() {
            return at(WHOLE, &home.id, &home.id);
        }
        match &gone.was.spot {
            Spot::Section(id) if section(next, id).is_none() => {
                let of = section(was, id)?;
                let has = |s: &Section| s.blocks.0.iter().any(|b| of.blocks.0.iter().any(|o| o.id() == b.id()));
                match next.chapters.iter().flat_map(|c| &c.sections).find(|s| has(s)) {
                    Some(other) => at(HEADING, &other.id, &home.id),
                    None => at(PART, id, &home.id),
                }
            }
            Spot::Section(id) => at(HEADING, id, &home.id),
            Spot::Block(id) => at(BLOCK, id, &home.id),
            Spot::Cover | Spot::Chapter(_) => at(HEAD, &home.id, &home.id),
        }
    }

    /// What stands there, as JSON; empty for nothing.
    fn text(&self, book: &GuideBook) -> Result<String, Failure> {
        let none = || Ok(String::new());
        match self.what {
            HEAD => {
                chapter(book, &self.id).map_or_else(none, |c| object(&[("title", &c.title), ("summary", &c.summary)]))
            }
            HEADING => section(book, &self.id).map_or_else(none, |s| object(&[("title", &s.title)])),
            BLOCK => {
                book.blocks().find(|b| b.id() == self.id).map_or_else(none, |b| kotlinx::encode(b, &guide_book::JSON))
            }
            PART => section(book, &self.id).map_or_else(none, |s| kotlinx::encode(s, &guide_book::JSON)),
            WHOLE => chapter(book, &self.id).map_or_else(none, |c| kotlinx::encode(c, &guide_book::JSON)),
            _ => object(&cover(book).map(|(key, text)| (key, text.as_str()))),
        }
    }

    /// What stays there. Of a title beside a summary, and of the cover, only what is the person's: the rest is Ai's to change.
    fn kept(&self, was: &GuideBook, next: &GuideBook, gone: &Replaced) -> Result<String, Failure> {
        let theirs = |had: &String, now: &String| {
            if gone.was.texts.contains(had) { had.clone() } else { now.clone() }
        };
        match self.what {
            HEAD => {
                let (Some(had), Some(now)) = (chapter(was, &self.id), chapter(next, &self.id)) else {
                    return self.text(was);
                };
                let (title, summary) = (theirs(&had.title, &now.title), theirs(&had.summary, &now.summary));
                object(&[("title", &title), ("summary", &summary)])
            }
            HEADING => object(&[("title", gone.was.texts.first().map_or("", String::as_str))]),
            COVER => {
                let (had, now) = (cover(was), cover(next));
                let all: Vec<(&str, String)> =
                    had.iter().zip(now).map(|((key, had), (_, now))| (*key, theirs(had, now))).collect();
                object(&all.iter().map(|(key, text)| (*key, text.as_str())).collect::<Vec<_>>())
            }
            _ => self.text(was),
        }
    }

    /// Where it stood in `was`, with nothing in it.
    fn stand(&self, was: &GuideBook) -> Stand {
        let none = String::new;
        let mut out = Stand {
            what: self.what.into(),
            id: self.id.clone(),
            chapter: self.chapter.clone(),
            called: none(),
            section: none(),
            heading: none(),
            after: Vec::new(),
            text: none(),
            own: Vec::new(),
            shown: none(),
            goes: none(),
        };
        let before = |ids: Vec<String>, id: &str| -> Vec<String> {
            let at = ids.iter().position(|i| i == id).unwrap_or(0);
            ids[..at].iter().rev().cloned().collect()
        };
        let Some(home) = chapter(was, &self.chapter) else { return out };
        out.called.clone_from(&home.title);
        match self.what {
            WHOLE => out.after = before(was.chapters.iter().map(|c| c.id.clone()).collect(), &self.id),
            PART => out.after = before(home.sections.iter().map(|s| s.id.clone()).collect(), &self.id),
            BLOCK => {
                if let Some(s) = home.sections.iter().find(|s| s.blocks.0.iter().any(|b| b.id() == self.id)) {
                    (out.section, out.heading) = (s.id.clone(), s.title.clone());
                    out.after = before(s.blocks.0.iter().map(Block::id).collect(), &self.id);
                }
            }
            _ => {}
        }
        out
    }
}

/// `book` with `to` in its place; none where there is no place for it any more.
fn put(book: &GuideBook, to: &Stand) -> Result<Option<GuideBook>, Failure> {
    let mut next = book.clone();
    let tree = json::parse(&to.text).ok();
    let said = |key: &str| {
        let text = tree.as_ref().and_then(Element::as_object).and_then(|o| o.get(key)).and_then(Element::content);
        text.unwrap_or_default().to_string()
    };
    let there = || -> Result<Element, Failure> { tree.clone().ok_or_else(|| Failure::new("the change does not read")) };
    match kind(&to.what) {
        HEAD => {
            let Some(c) = next.chapters.iter_mut().find(|c| c.id == to.id) else { return Ok(None) };
            (c.title, c.summary) = (said("title"), said("summary"));
        }
        HEADING => {
            let mut all = next.chapters.iter_mut().flat_map(|c| &mut c.sections);
            let Some(s) = all.find(|s| s.id == to.id) else { return Ok(None) };
            s.title = said("title");
        }
        WHOLE if to.text.is_empty() => next.chapters.retain(|c| c.id != to.id),
        WHOLE => {
            let whole = kotlinx::from_tree::<Chapter>(&there()?, &guide_book::JSON)?;
            placed(&mut next.chapters, whole, &to.after, |c| c.id.clone());
        }
        PART => {
            let Some(c) = next.chapters.iter_mut().find(|c| c.id == to.chapter) else { return Ok(None) };
            if to.text.is_empty() {
                c.sections.retain(|s| s.id != to.id);
            } else {
                let part = kotlinx::from_tree::<Section>(&there()?, &guide_book::JSON)?;
                placed(&mut c.sections, part, &to.after, |s| s.id.clone());
            }
        }
        BLOCK => {
            let all = || book.chapters.iter().flat_map(|c| &c.sections);
            // Where it is, else where it was: that section begun again where Ai left it out.
            let of = all().find(|s| s.blocks.0.iter().any(|b| b.id() == to.id)).map_or(&to.section, |s| &s.id);
            if to.text.is_empty() {
                for c in &mut next.chapters {
                    c.sections.iter_mut().for_each(|s| s.blocks.0.retain(|b| b.id() != to.id));
                    c.sections.retain(|s| s.id != *of || !s.blocks.0.is_empty());
                }
            } else {
                let block = kotlinx::from_tree::<Block>(&there()?, &guide_book::JSON)?;
                if !all().any(|s| s.id == *of) {
                    let Some(c) = next.chapters.iter_mut().find(|c| c.id == to.chapter) else { return Ok(None) };
                    let again = object(&[("id", of), ("title", &to.heading)])?;
                    let again = json::parse(&again).map_err(|why| Failure::new(why.to_string()))?;
                    c.sections.push(kotlinx::from_tree::<Section>(&again, &guide_book::JSON)?);
                }
                let mut sections = next.chapters.iter_mut().flat_map(|c| &mut c.sections);
                let Some(s) = sections.find(|s| s.id == *of) else { return Ok(None) };
                placed(&mut s.blocks.0, block, &to.after, Block::id);
            }
        }
        _ => {
            (next.title, next.subtitle) = (said("title"), said("subtitle"));
            (next.big_idea, next.writing_style) = (said("bigIdea"), said("writingStyle"));
        }
    }
    Ok(Some(next))
}

/// `one` where it is in `all`; else after the first of `after` that is there, or first.
fn placed<T>(all: &mut Vec<T>, one: T, after: &[String], id: impl Fn(&T) -> String) {
    if let Some(there) = all.iter_mut().find(|t| id(t) == id(&one)) {
        *there = one;
        return;
    }
    let before = after.iter().find_map(|a| all.iter().position(|t| id(t) == *a));
    all.insert(before.map_or(0, |at| at + 1), one);
}
