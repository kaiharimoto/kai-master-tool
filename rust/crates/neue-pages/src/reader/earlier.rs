//! *Earlier versions*: what a chapter was before Ai wrote over it or took it out ([`chapter_past`]), to read and to put back by the person's own press.
//! Only Ai could, until now, and whoever has none at hand did not get their words back. Not Kotlin's.

use neue_core::ai::report::book::chapter_past::{self, ChapterPast, Was};
use neue_core::ai::report::book::guide_book::{self, Chapter, GuideBook};
use neue_core::ai::report::book::guide_over;
use neue_core::ai::report::book::guide_quoted::Quoted;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};

use super::editing::free;
use super::editors::{act, first, plain, spaced};
use super::exports::date;
use super::shelf;
use crate::shell::{After, App, Dialog};

/// What opens it.
pub(super) const OPEN: &str = "reader:earlier";
const CLOSE: &str = "earlier:close";
const READ: &str = "earlier:read:";
const PUT: &str = "earlier:put:";
/// So many passages are shown of each side; the rest are counted.
const MOST: usize = 12;

/// The dialog, for one deck's guide.
pub struct Earlier {
    deck: String,
    /// The chapter in sight, whose versions come first.
    here: Option<String>,
    past: ChapterPast,
    book: GuideBook,
    /// The one opened to be read.
    read: Option<String>,
    said: Option<String>,
}

/// What the chapters of `deck`'s guide were; none where nothing is kept, or it does not read.
fn past(app: &App, deck: &str) -> Option<ChapterPast> {
    chapter_past::read(shelf::read(app, &chapter_past::path(deck)).as_deref()).filter(|past| !past.kept.is_empty())
}

/// Whether there is one to show.
pub(super) fn any(app: &App, deck: &str) -> bool {
    past(app, deck).is_some()
}

/// Said where no side has a word to show.
const SAME: &str = "The chapter stands as it was then.";
const SAME_WORDS: &str =
    "Its words are as they stand now. What differs is a number, an address behind a link, a picture or the order.";

impl Earlier {
    /// For `deck`'s guide, at the chapter called `here`.
    pub fn new(app: &App, deck: &str, here: Option<String>) -> Self {
        let mut all = Earlier {
            deck: deck.to_string(),
            here,
            past: ChapterPast::default(),
            book: GuideBook::new(""),
            read: None,
            said: None,
        };
        all.look(app);
        all
    }

    fn look(&mut self, app: &App) {
        self.past = past(app, &self.deck).unwrap_or_default();
        let text = shelf::read(app, &guide_book::path(&self.deck));
        self.book = guide_book::read(text.as_deref()).map_or_else(|| GuideBook::new(""), |book| book.with_ids());
    }

    fn now(&self, id: &str) -> Option<&Chapter> {
        self.book.chapters.iter().find(|c| c.id == id)
    }

    /// The chapters that have any: the one in sight, the others as they stand in the guide, and those that were taken out.
    fn chapters(&self) -> Vec<String> {
        let there = self.book.chapters.iter().map(|c| c.id.clone());
        let gone = self.past.kept.values().map(|w| w.chapter.clone());
        let mut out: Vec<String> = Vec::new();
        for id in self.here.iter().cloned().chain(there).chain(gone) {
            if !out.contains(&id) && self.past.kept.values().any(|w| w.chapter == id) {
                out.push(id);
            }
        }
        out
    }

    fn version(&self, kit: &Kit, app: &App, (key, was): (&str, &Was)) -> Node {
        let why = match was.by.as_str() {
            "write_chapter" => "before it was written again",
            "revise_prose" => "before its words were changed",
            "replace_block" => "before a passage was changed",
            "add_section" => "before a section was added",
            "remove_chapter" => "before it was taken out",
            "restore_chapter" => "before an earlier version was put back",
            _ => "before it was changed",
        };
        let words = format!("Until {}, {}, {why}", date(app, was.at), app.clock(was.at));
        let open = self.read.as_deref() == Some(key);
        let mut column = vec![kit.words(&words, false, false)];
        if open {
            let (back, gone) = chapter_past::differs(&was.text, self.now(&was.chapter));
            // What comes back is called as it would be then, and what goes as it is now.
            let all = || self.past.kept.values().map(|w| &w.text);
            let then = chapter_past::put_back(&self.book, was, was.at);
            let back = Self::side(kit, "Comes back", (&Quoted::by(&then, all()), &back));
            let gone = Self::side(kit, "Goes, and is kept here", (&Quoted::by(&self.book, all()), &gone));
            if back.is_none() && gone.is_none() {
                let same = self.now(&was.chapter) == Some(&was.text);
                column.push(kit.words(if same { SAME } else { SAME_WORDS }, false, true));
            }
            column.extend(back.into_iter().chain(gone));
        }
        let style = ActionStyle { toggled: Some(open), ..ActionStyle::default() };
        let read = act(kit, "What is different", format!("{READ}{key}"), style, None);
        let back = plain(kit, "Put it back", format!("{PUT}{key}"));
        column.push(Node::flow_plain(0, 0, vec![first(kit, read), back]).with(Modifier::FillMaxWidth));
        Node::column(kit.px(4.0), Bias::START, column).with(Modifier::FillMaxWidth)
    }

    /// The passages of one side, as they read and without the addresses behind their links.
    fn side(kit: &Kit, title: &str, (reads, texts): (&Quoted, &[String])) -> Option<Node> {
        let mut read: Vec<String> =
            texts.iter().filter(|t| !t.starts_with("https://")).map(|t| reads.said(t)).collect();
        read.retain(|text| !kotlin::is_blank(text));
        if read.is_empty() {
            return None;
        }
        let mut out = vec![kit.label(title, true)];
        out.extend(read.iter().take(MOST).map(|text| kit.words(text, false, false)));
        if read.len() > MOST {
            out.push(kit.words(&format!("And {} more.", read.len() - MOST), false, true));
        }
        Some(Node::column(kit.px(4.0), Bias::START, out).with(Modifier::Padding(0, kit.px(8.0), 0, kit.px(8.0))))
    }

    /// The version `key` in its chapter's place: what stood there is a version itself then, so that this can be taken back too.
    fn put(&self, app: &mut App, key: &str) -> Result<String, String> {
        free(app, &self.deck, "Pause the campaign on your desk before putting a chapter back.")?;
        let books = app.books.clone();
        let title = books.with(|| -> Result<String, String> {
            let (at, path) = (chapter_past::path(&self.deck), guide_book::path(&self.deck));
            let past =
                past(app, &self.deck).ok_or("The earlier versions cannot be read just now. Nothing was changed.")?;
            let was = past.kept.get(key).ok_or("That version is no longer kept.")?;
            let text = shelf::read(app, &path).ok_or("The guide could not be read. Nothing was changed.")?;
            let book = guide_book::read(Some(&text)).ok_or("The guide cannot be read by this version of Neue.")?;
            let book = book.with_ids();
            let at_now = shelf::now().max(book.updated_at.saturating_add(1));
            let next = chapter_past::put_back(&book, was, at_now);
            if next.chapters == book.chapters {
                return Err("This chapter already stands as it was then.".to_string());
            }
            let kept = chapter_past::remember(&past, (&book, &next), "restore_chapter", at_now);
            shelf::write(app, &at, &chapter_past::write(&kept).map_err(|why| why.what)?)?;
            shelf::write(app, &path, &guide_over::write_over(Some(&text), &next).map_err(|why| why.what)?)?;
            Ok(Quoted::by(&next, []).said(&was.text.title))
        })?;
        shelf::changed(app);
        Ok(title)
    }
}

impl Dialog for Earlier {
    fn title(&self, _: &App) -> String {
        "Earlier versions".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(format!(
            "Each chapter as it was before {} changed it: the last few, on this device. When you put one back, what stood there is kept \
             here too.",
            app.assistant()
        ))
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let mut column: Vec<Node> = self.said.iter().map(|said| kit.words(said, false, false)).collect();
        for id in self.chapters() {
            let versions = chapter_past::versions(&self.past, &id);
            let title = self.now(&id).map(|c| c.title.clone());
            let title = title.or_else(|| versions.first().map(|w| format!("{} \u{b7} taken out", w.text.title)));
            let mut one = vec![kit.label(&title.unwrap_or_default(), true)];
            for was in versions {
                let key = self.past.kept.iter().find(|(_, w)| *w == was).map(|(key, _)| key.as_str());
                one.extend(key.map(|key| self.version(kit, app, (key, was))));
            }
            column.push(Node::column(kit.px(12.0), Bias::START, one).with(Modifier::FillMaxWidth));
        }
        if column.is_empty() {
            column.push(kit.words("Nothing is kept of this guide any more.", false, false));
        }
        Some(spaced(kit, column))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![plain(kit, "Close", CLOSE)]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if let Some(key) = name.strip_prefix(READ) {
            self.read = Some(key.to_string()).filter(|key| self.read.as_ref() != Some(key));
        } else if let Some(key) = name.strip_prefix(PUT) {
            self.said = Some(match self.put(app, key) {
                Ok(title) => format!("\u{201c}{title}\u{201d} is back. What stood there is the newest version here."),
                Err(why) => why,
            });
            self.read = None;
            self.look(app);
        } else {
            return After::Closes;
        }
        After::Stays
    }
}
