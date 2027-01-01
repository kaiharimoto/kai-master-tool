//! Editor Suggestions in the reader (`SuggestionsState`, `BookSuggestionsUi.kt`): the person marks the guide up in named
//! passes, each change kept as it is made. **Never an edit**: nothing here changes the book, and nothing here tells anyone. This
//! is the only place that writes the person's side; a suggestion clears where code sees its change in the guide, never here.

use neue_core::ai::report::book::book_suggestions::{
    self, BookSuggestions, CHANGE, DELETE, MOVE, OPEN, RETITLE, Suggestion, TEXT_MAX, TITLE_MAX, Target, change, editor,
};
use neue_core::ai::report::book::guide_book::{Block, GuideBook};
use neue_core::kotlin;

use super::cut;
use super::shelf::{self, Books};
use crate::desk::Input;
use crate::library;
use crate::parts::{Writing, Wrote};
use crate::shell::App;

/// What every one of their controls' names begins with.
pub const NAMED: &str = "suggest:";
/// The strip's own.
pub const CLOSE: &str = "suggest:close";
pub(super) const SAVE: &str = "suggest:save";
pub(super) const DONE: &str = "suggest:done";
pub(super) const NEW: &str = "suggest:new";
pub(super) const RECORD: &str = "suggest:record";
/// Words for a pass or a part, opened: then what for, `|`, and the part or the suggestion.
pub(super) const ASK: &str = "suggest:ask:";
pub(super) const OPENED: &str = "suggest:pass:";
pub(super) const KEEP: &str = "suggest:keep:";
pub(super) const CANCEL: &str = "suggest:cancel:";
pub(super) const SAVED: &str = "suggest:use-saved:";
pub(super) const DRAFT: &str = "suggest:keep-draft:";
pub(super) const FIELD: &str = "suggest:field:";
pub(super) const BACK: &str = "suggest:take-back:";
pub(super) const WITHDRAW: &str = "suggest:withdraw:";
/// A row's number, by which it is dragged: then the part it is in, `|`, and it.
pub(super) const MOVES: &str = "grip:suggest:move:";
/// A block's words, of which some are chosen.
pub(super) const CHOOSE: &str = "grip:suggest:words:";
/// What the pointer is over.
pub(super) const OVER: &str = "suggest:over:";

const NOT_WRITTEN: &str = "This guide's suggestions cannot be read by this version of Neue, so nothing is written over \
                           them. Update Neue on this device.";
const BUSY: &str = "This guide's suggestions could not be read just now, so nothing is written over them. Try again.";

/// `target` as it is named in a control.
pub(super) fn named(target: &Target) -> String {
    let parts = [&target.chapter, &target.section, &target.block];
    let full: Vec<&str> = parts.into_iter().map(String::as_str).take_while(|id| !id.is_empty()).collect();
    full.join("|")
}

/// The part a control's name says.
fn target(name: &str) -> Target {
    let mut parts = name.split('|').map(str::to_string);
    let mut next = || parts.next().unwrap_or_default();
    Target { chapter: next(), section: next(), block: next() }
}

/// Words being written: for a pass, a part or a suggestion, by what they are for and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asking {
    /// What for, `|`, and the part or the suggestion.
    pub key: String,
    /// What is typed.
    pub text: String,
    /// What it began as.
    pub base: String,
    /// The run of the block's words it is about.
    pub quote: Option<(usize, usize)>,
    /// Those words, as they were chosen.
    pub quoted: String,
}

impl Asking {
    /// The run of `words` it is about, while they still say there what they did.
    pub fn run(&self, words: &str) -> Option<(usize, usize)> {
        self.quote.filter(|(from, to)| words.get(*from..*to) == Some(self.quoted.as_str()))
    }
}

/// `SuggestionsState`: a deck's suggestions, and what is being done with them.
pub struct Suggestions {
    path: String,
    /// The document, as the file last was.
    pub doc: BookSuggestions,
    /// The pass worked in: the latest until another is opened or begun.
    pub pass: String,
    /// When the person last pressed Save; none yet, 0.
    pub saved: i64,
    /// Whether the pass's record is unfolded.
    pub record: bool,
    pub(super) asking: Vec<Asking>,
    pub(super) writing: Option<Writing>,
    /// The parts and blocks the pointer is over.
    pub(super) hot: Vec<String>,
    /// Where a hand is on a block's words, in their own pixels: whose they are, the letter it began at, and whether it has
    /// just come down.
    sweep: Option<(String, usize, (f32, f32), bool)>,
    /// Whether it is still to be read off them, laid out: once, or words rewritten since would be chosen in their place.
    unread: bool,
    drag: Option<(String, f32, f32)>,
    /// The device's zone, for a time said.
    pub(super) zone: fn(i64) -> i64,
    count: u32,
}

impl Suggestions {
    /// Those of `deck`'s guide.
    pub fn new(app: &App, deck: &str) -> Self {
        let path = book_suggestions::path(deck);
        let doc = book_suggestions::read(shelf::read(app, &path).as_deref());
        let (pass, mut asking) =
            app.held::<Books>().and_then(|b| b.left.get(deck)).map(|left| left.asking.clone()).unwrap_or_default();
        // They go on in the pass they were begun in; its own name's are nothing without it.
        let pass = Some(pass).filter(|pass| !asking.is_empty() && doc.pass(pass).is_some());
        if pass.is_none() {
            asking.retain(|a| a.key != "pass");
        }
        Suggestions {
            path,
            pass: pass.or_else(|| doc.latest().map(|p| p.id.clone())).unwrap_or_default(),
            doc,
            saved: 0,
            record: false,
            asking,
            writing: None,
            hot: Vec::new(),
            sweep: None,
            unread: false,
            drag: None,
            zone: app.zone,
            count: 0,
        }
    }

    /// Whether the name of the pass is being written, which is done in the strip.
    pub fn names_pass(&self) -> bool {
        self.asked("pass").is_some()
    }

    /// The words neither kept nor cancelled, and the pass worked in.
    pub fn left(&self) -> (String, Vec<Asking>) {
        let written = self.asking.iter().filter(|a| a.text != a.base || a.quote.is_some()).cloned();
        (self.pass.clone(), written.collect())
    }

    /// The file as it is now; none when it is there and could not be read just now.
    fn load(&self, app: &App) -> Option<BookSuggestions> {
        let there = shelf::read(app, &self.path);
        (there.is_some() || !shelf::there(app, &self.path)).then(|| book_suggestions::read(there.as_deref()))
    }

    /// The file read again; what is shown stays where it cannot be. A remote reply or a change to the book never turns to
    /// another pass.
    pub fn refresh(&mut self, app: &App) {
        let Some(disk) = self.load(app) else { return };
        if disk != self.doc {
            self.doc = disk;
            if self.doc.pass(&self.pass).is_none() {
                self.pass = self.doc.latest().map(|p| p.id.clone()).unwrap_or_default();
            }
        }
    }

    /// The person's change put into the file as it is now, by entry: an answer that arrived meanwhile is kept. A file this
    /// version cannot read, or that could not be read just now, is never written over. Whether the file holds the change now:
    /// the words it was made of are let go only then.
    fn keep(&mut self, app: &mut App, next: BookSuggestions) -> bool {
        self.keep_if(app, next, |_| Ok(()))
    }

    /// The same for words of the suggestion `id`, where `holds` finds them in what is to be kept: it may have been answered or
    /// taken back meanwhile, and which is said.
    fn keep_of(&mut self, app: &mut App, next: BookSuggestions, id: &str, holds: impl Fn(&Suggestion) -> bool) -> bool {
        self.keep_if(app, next, |all| match all.of(id) {
            None => Err("This suggestion was taken back meanwhile, so nothing was added to it.".to_string()),
            Some(one) if holds(one) => Ok(()),
            Some(one) => Err(format!(
                "This suggestion was {} meanwhile: reply to it or reopen it to say more.",
                one.state.to_lowercase()
            )),
        })
    }

    fn keep_if(
        &mut self,
        app: &mut App,
        next: BookSuggestions,
        held: impl Fn(&BookSuggestions) -> Result<(), String>,
    ) -> bool {
        // From the file read to the file written.
        app.books.clone().with(|| self.kept_if(app, next, held))
    }

    fn kept_if(
        &mut self,
        app: &mut App,
        next: BookSuggestions,
        held: impl Fn(&BookSuggestions) -> Result<(), String>,
    ) -> bool {
        if next == self.doc {
            return held(&next).map_err(|why| app.note(why)).is_ok();
        }
        let Some(disk) = self.load(app) else {
            app.note(BUSY);
            return false;
        };
        if disk.whole() || self.doc.whole() {
            app.note(NOT_WRITTEN);
            return false;
        }
        let write = |s: &BookSuggestions| book_suggestions::write(s).ok();
        let out = if disk == self.doc {
            next
        } else {
            let merged = write(&self.doc)
                .zip(write(&next))
                .zip(write(&disk))
                .and_then(|((base, mine), theirs)| book_suggestions::merge(Some(&base), &mine, &theirs).ok().flatten());
            merged.map_or(next, |text| book_suggestions::read(Some(&text)))
        };
        if let Err(why) = held(&out) {
            app.note(why);
            return false;
        }
        let written = write(&out).ok_or_else(|| "it could not be written".to_string());
        match written.and_then(|text| shelf::write(app, &self.path, &text)) {
            Ok(()) => {
                self.doc = out;
                shelf::changed(app);
                true
            }
            Err(why) => {
                app.failed(format!("Your suggestion could not be saved: {why}"));
                false
            }
        }
    }

    /// `id(prefix)`: no other's, by the clock and by chance.
    fn id(&mut self, prefix: &str) -> String {
        self.count += 1;
        let chance = u32::from_str_radix(&library::new_id()[..8], 16).unwrap_or(self.count);
        format!("{prefix}{}-{}", in_36(library::now()), in_36(i64::from(chance % 46_656)))
    }

    /// The document with the pass a new suggestion goes in: the one worked in, else a new one.
    fn working(&mut self) -> (BookSuggestions, String) {
        if self.doc.pass(&self.pass).is_some() {
            return (self.doc.clone(), self.pass.clone());
        }
        let id = self.id("p-");
        (editor::new_pass(&self.doc, &id, "", library::now()), id)
    }

    fn new_pass(&mut self, app: &mut App) {
        let id = self.id("p-");
        if self.keep(app, editor::new_pass(&self.doc, &id, "", library::now())) {
            self.pass = id;
            self.record = false;
        }
    }

    /// Save: every change is written already; this stamps the pass and says so.
    pub fn save_now(&mut self, app: &mut App) {
        let at = library::now();
        if self.doc.pass(&self.pass).is_none() || self.keep(app, editor::save(&self.doc, &self.pass, at)) {
            self.saved = at;
        }
    }

    /// `pending`: the open one of `kind` on `target` in this pass, changed rather than another added.
    pub fn pending(&self, kind: &str, target: &Target) -> Option<&Suggestion> {
        let mine = |s: &&Suggestion| s.pass == self.pass && s.kind == kind && s.target == *target && s.state == OPEN;
        self.doc.items.iter().find(mine)
    }

    /// `on(id)`: every open suggestion on a part, from any pass.
    pub fn on(&self, id: &str) -> Vec<&Suggestion> {
        self.doc.items.iter().filter(|s| s.target.id() == id && s.kind != MOVE && s.state == OPEN).collect()
    }

    /// `moves(target)`: the open moves of a part's own parts, from any pass.
    pub fn moves(&self, target: &Target) -> Vec<&Suggestion> {
        self.doc.items.iter().filter(|s| s.kind == MOVE && s.target == *target && s.state == OPEN).collect()
    }

    /// A suggestion no writer has spoken on taken back; else withdrawn.
    fn take_back(&mut self, app: &mut App, id: &str) -> bool {
        let without = editor::remove(&self.doc, id);
        let next = if without == self.doc { editor::withdraw(&self.doc, id, "", library::now()) } else { without };
        self.keep(app, next)
    }

    /// `suggest`: made in the pass worked in, or in a new one, which is worked in once the file has it.
    fn suggest(&mut self, app: &mut App, book: &GuideBook, asked: editor::Asked<'_>) -> bool {
        let (doc, pass) = self.working();
        let id = self.id("s-");
        let asked = editor::Asked { id: &id, pass: &pass, at: library::now(), ..asked };
        let kept = editor::suggest(&doc, book, &asked).is_ok_and(|next| self.keep(app, next));
        if kept {
            self.pass = pass;
        }
        kept
    }

    /// `retitle`: a title wanted, one a part a pass, taken back where the title is put back.
    fn retitle(&mut self, app: &mut App, book: &GuideBook, target: Target, title: &str) -> bool {
        let title = kotlin::trim(title);
        let was = change::title(book, &target).unwrap_or_default();
        let pending = self.pending(RETITLE, &target).map(|s| s.id.clone());
        match pending {
            Some(id) if title.is_empty() || title == was => self.take_back(app, &id),
            None if title.is_empty() || title == was => true,
            Some(id) => {
                self.keep_of(app, editor::edit(&self.doc, &id, None, Some(title), None, library::now()), &id, |_| true)
            }
            None => {
                let asked = editor::Asked { kind: RETITLE, target, title, was, ..editor::Asked::default() };
                self.suggest(app, book, asked)
            }
        }
    }

    /// `add`: a comment, a part struck out with its reason, or a change wanted.
    fn add(&mut self, app: &mut App, book: &GuideBook, kind: &str, target: Target, (text, was): (&str, &str)) -> bool {
        (!kotlin::is_blank(text) || kind == DELETE)
            && self.suggest(app, book, editor::Asked { kind, target, text, was, ..editor::Asked::default() })
    }

    /// The parts' order now, and as this pass would have it.
    pub fn order(&self, book: &GuideBook, target: &Target) -> (Vec<String>, Vec<String>) {
        let present = match book.chapters.iter().find(|c| c.id == target.chapter) {
            _ if target.chapter.is_empty() => book.chapters.iter().map(|c| c.id.clone()).collect(),
            Some(chapter) => chapter.sections.iter().map(|s| s.id.clone()).collect::<Vec<_>>(),
            None => Vec::new(),
        };
        let same = |order: &Vec<String>| {
            order.iter().all(|id| present.contains(id)) && present.iter().all(|id| order.contains(id))
        };
        let wanted = self.pending(MOVE, target).map(|s| s.order.clone()).filter(same);
        (present.clone(), wanted.unwrap_or(present))
    }

    /// `order(target, present, wanted)`: a part moved from its place in the order wanted to another; the present order takes
    /// the suggestion back.
    fn moved(&mut self, app: &mut App, book: &GuideBook, target: Target, (id, by): (&str, i32)) {
        let (present, mut wanted) = self.order(book, &target);
        let Some(from) = wanted.iter().position(|one| one == id) else { return };
        let last = i32::try_from(wanted.len()).unwrap_or(i32::MAX) - 1;
        let to = usize::try_from(i32::try_from(from).unwrap_or(0).saturating_add(by).clamp(0, last)).unwrap_or(0);
        if to == from {
            return;
        }
        let one = wanted.remove(from);
        wanted.insert(to, one);
        let pending = self.pending(MOVE, &target).map(|s| s.id.clone());
        match pending {
            Some(id) if wanted == present => _ = self.take_back(app, &id),
            None if wanted == present => {}
            Some(id) => _ = self.keep(app, editor::edit(&self.doc, &id, None, None, Some(&wanted), library::now())),
            None => {
                self.suggest(
                    app,
                    book,
                    editor::Asked { kind: MOVE, target, order: wanted, ..editor::Asked::default() },
                );
            }
        }
    }

    // ---- words being written ----

    pub(super) fn asked(&self, key: &str) -> Option<&Asking> {
        self.asking.iter().find(|a| a.key == key)
    }

    /// What the words for `key` begin as.
    fn begins(&self, book: &GuideBook, key: &str) -> String {
        let (what, of) = key.split_once('|').unwrap_or((key, ""));
        match what {
            "pass" => self.doc.pass(&self.pass).map(|p| p.name.clone()).unwrap_or_default(),
            "rename" => {
                let target = target(of);
                let wanted = self.retitled(&target).map(|s| s.title.clone());
                wanted.or_else(|| change::title(book, &target).map(str::to_string)).unwrap_or_default()
            }
            "edit" => self.doc.of(of).map(|s| s.text.clone()).unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// The last open title wanted for a part, from any pass.
    pub(super) fn retitled(&self, target: &Target) -> Option<&Suggestion> {
        self.doc.items.iter().rfind(|s| s.kind == RETITLE && s.target == *target && s.state == OPEN)
    }

    pub(super) fn ask(&mut self, book: &GuideBook, key: &str) {
        let text = self.begins(book, key);
        self.asking.retain(|a| a.key != key);
        self.asking.push(Asking { key: key.into(), base: text.clone(), text, quote: None, quoted: String::new() });
    }

    fn drop(&mut self, key: &str) {
        self.asking.retain(|a| a.key != key);
        if self.writing.as_ref().is_some_and(|w| w.name == format!("{FIELD}{key}")) {
            self.writing = None;
        }
    }

    /// Whether the words for `asking` may be kept.
    pub(super) fn may_keep(asking: &Asking) -> bool {
        let what = asking.key.split_once('|').map_or(asking.key.as_str(), |(what, _)| what);
        // Whatever is struck out may be so without a word.
        matches!(what, "pass" | "rename" | "reopen" | DELETE) || !kotlin::is_blank(&asking.text)
    }

    /// The words for `key` kept, and let go once the file has them.
    fn done(&mut self, app: &mut App, book: &GuideBook, key: &str) {
        let Some(asking) = self.asked(key).filter(|a| Self::may_keep(a)).cloned() else { return };
        let (what, of) = key.split_once('|').unwrap_or((key, ""));
        let (text, now) = (asking.text.as_str(), library::now());
        let kept = match what {
            "pass" => self.keep(app, editor::rename(&self.doc, &self.pass, text, now)),
            "rename" => self.retitle(app, book, target(of), text),
            "edit" => {
                let said = cut(kotlin::trim(text), TEXT_MAX);
                self.keep_of(app, editor::edit(&self.doc, of, Some(&said), None, None, now), of, |s| s.text == said)
            }
            "reply" => self.keep_of(app, editor::comment(&self.doc, of, text, now), of, |_| true),
            // On one that is open already, meanwhile, its words are a reply.
            "reopen" if self.doc.of(of).is_some_and(|s| s.state == OPEN && !s.declined()) => {
                self.keep_of(app, editor::comment(&self.doc, of, text, now), of, |_| true)
            }
            "reopen" => {
                editor::reopen(&self.doc, book, of, text, now).is_ok_and(|next| self.keep_of(app, next, of, |_| true))
            }
            kind => {
                let target = target(of);
                let words = block(book, &target).map(words_of).unwrap_or_default();
                let quote = if asking.run(&words).is_some() { asking.quoted.clone() } else { String::new() };
                self.add(app, book, kind, target, (text, &quote))
            }
        };
        if kept {
            self.drop(key);
        }
    }

    /// One of their controls was pressed.
    pub fn chose(&mut self, app: &mut App, book: &GuideBook, name: &str) {
        if let Some(key) = name.strip_prefix(FIELD) {
            let text = self.asked(key).map(|a| a.text.clone()).unwrap_or_default();
            self.writing = Some(Writing::new(name, &text, false));
        } else if let Some(key) = name.strip_prefix(ASK) {
            self.ask(book, key);
        } else if let Some(key) = name.strip_prefix(KEEP) {
            self.done(app, book, key);
        } else if let Some(key) = name.strip_prefix(CANCEL) {
            self.drop(key);
        } else if let Some((key, saved)) =
            name.strip_prefix(SAVED).map(|k| (k, true)).or_else(|| name.strip_prefix(DRAFT).map(|k| (k, false)))
        {
            let now = self.begins(book, key);
            if saved {
                self.writing = None;
            }
            if let Some(asking) = self.asking.iter_mut().find(|a| a.key == key) {
                if saved {
                    asking.text.clone_from(&now);
                }
                asking.base = now;
            }
        } else if let Some(id) = name.strip_prefix(OPENED) {
            if self.doc.pass(id).is_some() {
                self.pass = id.to_string();
            }
            self.record = false;
            self.drop("pass");
        } else if let Some(id) = name.strip_prefix(BACK) {
            self.keep(app, editor::remove(&self.doc, id));
        } else if let Some(id) = name.strip_prefix(WITHDRAW) {
            self.keep(app, editor::withdraw(&self.doc, id, "", library::now()));
        } else {
            match name {
                SAVE => self.save_now(app),
                DONE => {
                    let done = self.doc.pass(&self.pass).is_some_and(|p| !p.done);
                    self.keep(app, editor::mark_done(&self.doc, &self.pass, done, library::now()));
                }
                NEW => self.new_pass(app),
                RECORD => self.record = !self.record,
                _ => {}
            }
        }
    }

    /// An input for the field that has the keys, and whether it was its.
    pub fn takes(&mut self, app: &mut App, book: &GuideBook, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        let key = writing.name[FIELD.len()..].to_string();
        let title = key == "pass" || key.starts_with("rename|");
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Done if title => self.done(app, book, &key),
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                writing.kept(cut(writing.field.text(), if title { TITLE_MAX } else { TEXT_MAX }));
                let text = writing.field.text().to_string();
                if let Some(asking) = self.asking.iter_mut().find(|a| a.key == key) {
                    asking.text = text;
                }
            }
            Wrote::Moved => {}
        }
        true
    }

    /// The field that has the keys, and the block it stands under: none for one in the strip or the outline.
    pub fn written_on(&self) -> Option<(String, String)> {
        let name = &self.writing.as_ref()?.name;
        let (what, of) = name.strip_prefix(FIELD)?.split_once('|')?;
        let block = match what {
            "edit" | "reply" | "reopen" => self.doc.of(of)?.target.block.clone(),
            _ => target(of).block,
        };
        (!block.is_empty()).then(|| (name.clone(), block))
    }

    /// Whether the row the pointer is on hears the keys: not while its words are being written.
    fn part(&self) -> Option<Target> {
        let part = self.hot.iter().rev().map(|name| target(name)).find(|t| t.block.is_empty())?;
        let name = named(&part);
        let busy = self.asking.iter().any(|a| a.key.split_once('|').is_some_and(|(_, of)| of == name));
        (!busy && self.writing.is_none()).then_some(part)
    }

    /// Enter renames the row the pointer is on, C comments on it, Delete strikes it out, and Alt with an arrow moves it.
    pub fn chorded(&mut self, app: &mut App, book: &GuideBook, key: &str, alt: bool) -> bool {
        let Some(part) = self.part() else { return false };
        let name = named(&part);
        match key {
            "up" | "down" if alt => {
                let by = if key == "up" { -1 } else { 1 };
                let (over, id) = above(&part);
                self.moved(app, book, over, (&id, by));
            }
            "enter" if !alt => self.ask(book, &format!("rename|{name}")),
            "delete" | "backspace" if !alt => self.ask(book, &format!("{DELETE}|{name}")),
            "c" if !alt => self.ask(book, &format!("comment|{name}")),
            _ => return false,
        }
        true
    }

    // ---- a hand on a row's number, and on a block's words ----

    /// A hand at `at` on the row's number called `name`, or lifted from it.
    pub fn dragged(&mut self, app: &mut App, book: &GuideBook, (name, at): (&str, Option<f32>), density: f32) {
        let Some(at) = at else {
            let Some((name, from, to)) = self.drag.take() else { return };
            let Some((part, id)) = name.strip_prefix(MOVES).and_then(|rest| rest.split_once('|')) else { return };
            // `round(drag / rowPx)`, half to even.
            let rows = ((to - from) / (32.0 * density)).round_ties_even();
            let (part, id) = (target(part), id.to_string());
            self.moved(app, book, part, (&id, rows as i32));
            return;
        };
        match &mut self.drag {
            Some((held, _, to)) if held == name => *to = at,
            _ => self.drag = Some((name.to_string(), at, at)),
        }
    }

    /// A hand on the block's words called `name`: where, in their own pixels, and whether it has just come down.
    pub fn swept(&mut self, name: &str, at: (f32, f32), down: bool) {
        let from = self.sweep.as_ref().filter(|_| !down).map_or(0, |(_, from, ..)| *from);
        self.sweep = Some((name.to_string(), from, at, down));
        self.unread = true;
    }

    /// The words swept, once `caret` can say which are under the hand. Whether that changed what is chosen.
    pub fn choose(&mut self, book: &GuideBook, caret: impl Fn(&str, (f32, f32)) -> Option<usize>) -> bool {
        let Some((name, from, at, down)) = self.sweep.clone().filter(|_| self.unread) else { return false };
        let Some(to) = caret(&name, at) else { return false };
        self.unread = false;
        let from = if down { to } else { from };
        self.sweep = Some((name.clone(), from, at, false));
        let key = name.strip_prefix(CHOOSE).map(|of| format!("{CHANGE}|{of}")).unwrap_or_default();
        let Some(asking) = self.asking.iter_mut().find(|a| a.key == key) else { return false };
        let run = Some((from.min(to), from.max(to))).filter(|(from, to)| from < to);
        let words = block(book, &target(&name[CHOOSE.len()..])).map(words_of).unwrap_or_default();
        asking.quoted = run.and_then(|(from, to)| words.get(from..to)).unwrap_or_default().to_string();
        std::mem::replace(&mut asking.quote, run) != run
    }

    /// The blocks a change to their suggestions, or to words being written on them, may make taller.
    pub fn blocks(&self) -> Vec<String> {
        let of = |a: &Asking| {
            let of = a.key.split_once('|').map_or("", |(_, of)| of);
            self.doc.of(of).map_or_else(|| target(of), |s| s.target.clone()).block
        };
        let asked = self.asking.iter().map(of);
        let all = self.doc.items.iter().map(|s| s.target.block.clone()).chain(asked);
        let mut out: Vec<String> = all.filter(|id| !id.is_empty()).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// `clock(at)`: a time as the person reads it, `8 Dec, 22:41`.
    pub(super) fn clock(&self, at: i64) -> String {
        let here = at + (self.zone)(at);
        let (_, month, day) = library::civil(here.div_euclid(86_400_000));
        let minutes = here.rem_euclid(86_400_000) / 60_000;
        format!("{day} {}, {:02}:{:02}", library::short_month(month), minutes / 60, minutes % 60)
    }
}

/// The part a chapter or a section is ordered in, and it.
pub(super) fn above(part: &Target) -> (Target, String) {
    if part.section.is_empty() {
        (Target::default(), part.chapter.clone())
    } else {
        (Target { chapter: part.chapter.clone(), ..Target::default() }, part.section.clone())
    }
}

/// `n.toString(36)`.
fn in_36(n: i64) -> String {
    let (mut n, mut out) = (n.unsigned_abs(), Vec::new());
    loop {
        out.push(char::from_digit(u32::try_from(n % 36).unwrap_or(0), 36).unwrap_or('0'));
        n /= 36;
        if n == 0 {
            return out.into_iter().rev().collect();
        }
    }
}

/// The block a suggestion is on.
pub(super) fn block<'b>(book: &'b GuideBook, target: &Target) -> Option<&'b Block> {
    let chapter = book.chapters.iter().find(|c| c.id == target.chapter)?;
    let section = chapter.sections.iter().find(|s| s.id == target.section)?;
    section.blocks.0.iter().find(|b| b.id() == target.block)
}

/// `wordsOf(b)`: a block's words to quote from, for the kinds that are words.
pub fn words_of(block: &Block) -> String {
    let several = |parts: &[&String]| {
        let said: Vec<&str> = parts.iter().map(|p| p.as_str()).filter(|p| !kotlin::is_blank(p)).collect();
        said.join("\n")
    };
    let words = match block {
        Block::Text(b) => b.text.clone(),
        Block::Lesson(b) => b.maxim.clone(),
        Block::Callout(b) => b.text.clone(),
        Block::Abstract(b) => b.text.clone(),
        Block::Claim(b) => several(&[&b.claim, &b.mechanism, &b.evidence, &b.consequence]),
        Block::Choice(b) => several(&[&b.why, &b.count]),
        Block::Term(b) => b.definition.clone(),
        Block::Caption(b) => b.text.clone(),
        Block::Note(b) => b.text.clone(),
        Block::Formula(b) => b.words.clone(),
        _ => String::new(),
    };
    words.replace("[[", "").replace("]]", "").replace("**", "")
}
