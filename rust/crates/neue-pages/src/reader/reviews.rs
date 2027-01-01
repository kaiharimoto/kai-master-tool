//! A guide's reviews (`GuideReview.kt`, `ReviewCenter.kt`): what a chapter is checked against and marked reviewed for, and the
//! Review Center, where each passage's question is decided on. Every decision is the person's own.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use neue_core::ai::drafts::Draft;
use neue_core::ai::report::book::book_freshness::Status;
use neue_core::ai::report::book::book_notes::BookNotes;
use neue_core::ai::report::book::guide_book::{self, Chapter};
use neue_core::ai::report::book::guide_review::{self, Against, ReviewItem};
use neue_core::ai::report::book::own_words;
use neue_core::ai::report::book::review_record::{ReviewRecord, ReviewStatus};
use neue_core::kotlin;
use neue_core::model::deck::Deck;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::text::Caret;
use skia_safe::textlayout::TextAlign;

use super::cut;
use super::earlier;
use super::editing::{self, Place};
use super::editors::{TextEditor, act, along, first, lines, of_lines, one, plain, spaced};
use super::item::ALL;
use super::list::first_at;
use super::page::{NUMBERS, OWN_SHOWN, PASS, REMINDER, Reader, reminder_path};
use super::reviewing::{self, Change, Checked, Filter, label};
use super::shelf::{self, Books};
use crate::brought::{self, For};
use crate::desk::Input;
use crate::drafts;
use crate::library;
use crate::menus::Ask;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Drawn, Field};

fn on(on: bool) -> ActionStyle {
    ActionStyle { toggled: Some(on), ..ActionStyle::default() }
}

fn opens(disabled: bool) -> ActionStyle {
    ActionStyle { opens: true, disabled, ..ActionStyle::default() }
}

fn primary(disabled: bool) -> ActionStyle {
    ActionStyle { primary: true, disabled, ..ActionStyle::default() }
}

/// Words of Label, `most` lines of them.
fn small(kit: &Kit, words: &str, quiet: bool, most: usize) -> Node {
    kit.nu_text(words, Role::Label, if quiet { kit.colors.quiet } else { kit.colors.ink }, Some(most), TextAlign::Left)
}

/// Words of Text, `most` lines of them.
fn said(kit: &Kit, words: &str, medium: bool, quiet: bool, most: usize) -> Node {
    let role = if medium { Role::TextMedium } else { Role::Text };
    kit.nu_text(words, role, if quiet { kit.colors.quiet } else { kit.colors.ink }, Some(most), TextAlign::Left)
}

/// A passage without the signs its writer types for a card's name and for bold: it is only read here.
fn unsigned(text: &str) -> String {
    ["[[", "]]", "**"].iter().fold(text.to_string(), |text, sign| text.replace(sign, ""))
}

// ---- Update -----------------------------------------------------------------------------------------------------------

const REVIEWED: &str = "review:done";
const WRITE: &str = "review:write";
const CLOSE: &str = "review:close";
const TO: &str = "review:to:";

/// `GuideReview`: what the guide is older than, and the chapter in sight checked against the deck as it is.
#[allow(clippy::struct_excessive_bools)] // Kotlin's own, each said apart.
pub struct Update {
    deck: String,
    chapters: Vec<Chapter>,
    /// The chapter in sight, where it is one to review.
    chapter: Option<(usize, Chapter)>,
    status: Status,
    print: Option<String>,
    dismissed: bool,
    /// What a reminder put away is put away for.
    key: String,
    numbers: bool,
    /// How many passages are the person's, and whether any was ever noted; none where that is not known.
    own: Option<(usize, bool)>,
    /// Whether earlier versions of its chapters are kept.
    earlier: bool,
    on_builder: bool,
    ai: String,
    configured: bool,
    feedback: Option<String>,
}

impl Update {
    /// Of the guide `reader` shows, at the chapter it is at; none where it has none.
    pub fn new(reader: &Reader, app: &App, at: Option<usize>) -> Option<Self> {
        let (book, status) = (reader.book.as_ref()?, reader.fresh.clone()?);
        let chapter = at.and_then(|i| Some((i, book.chapters.get(i)?.clone())));
        Some(Update {
            deck: reader.deck.clone(),
            chapters: book.chapters.clone(),
            chapter: chapter.filter(|(_, c)| guide_book::kept(c)),
            status,
            print: reader.print.clone(),
            dismissed: reader.dismissed,
            key: reader.reminder(),
            numbers: reader.flag_numbers,
            earlier: earlier::any(app, &reader.deck),
            own: reader.own.as_ref().map(|own| {
                (
                    own.iter().filter(|key| !key.starts_with(ALL)).count(),
                    shelf::there(app, &own_words::path(&reader.deck)),
                )
            }),
            on_builder: reader.on_builder(app),
            ai: reader.assistant(app),
            configured: app.settings().ai.connection().is_some(),
            feedback: None,
        })
    }

    fn reviewed(&self, kit: &Kit, (at, chapter): &(usize, Chapter)) -> Node {
        let mut column =
            vec![kit.label(&format!("Chapter {:02}", at + 1), true), kit.words(&chapter.title, true, false)];
        if self.print.as_deref().is_none_or(kotlin::is_blank) {
            column.push(kit.words("Open the deck to compare this chapter.", false, true));
        } else if self.status.older_deck.contains(&chapter.id) || kotlin::is_blank(&chapter.deck_print) {
            column.push(kit.words(
                "After checking this chapter against the current deck, mark it reviewed. This keeps the text and all other \
                 chapters as they are.",
                false,
                false,
            ));
            column.push(first(kit, act(kit, "Mark reviewed", REVIEWED, primary(false), None)));
        } else {
            column.push(kit.words("This chapter matches the current deck.", false, true));
        }
        column.extend(self.feedback.as_ref().map(|why| kit.words(why, false, false)));
        Node::column(kit.px(8.0), Bias::START, column)
    }

    /// How many passages are the person's, with the way to see which; or that nothing is known of what they wrote before.
    fn whose(&self, kit: &Kit) -> Option<Node> {
        let (words, see) = match self.own? {
            (0, true) => return None,
            (0, false) => (
                format!(
                    "{} does not know yet what you wrote here before. Mark it as yours first, and it is left as it is.",
                    self.ai
                ),
                "Show the guide",
            ),
            (1, _) => ("1 passage is marked as yours.".to_string(), "Show it"),
            (n, _) => (format!("{n} passages are marked as yours."), "Show them"),
        };
        let see = first(kit, plain(kit, see, OWN_SHOWN));
        Some(Node::column(
            kit.px(8.0),
            Bias::START,
            vec![kit.label("Yours", true), kit.words(&words, false, false), see],
        ))
    }

    fn changes(&self, kit: &Kit) -> Node {
        let status = &self.status;
        let mut column = vec![kit.label("Changes to check", true)];
        let mut say = |when: bool, words: &str| column.extend(when.then(|| kit.words(words, false, false)));
        let older = !status.older_deck.is_empty();
        say(older, "The deck changed. Calculated odds are live. Check any numbers written into the text.");
        say(status.front_on_older_deck, "The card roles on the cover use an earlier deck.");
        say(!status.older_notes.is_empty(), "Teaching notes changed. A deck review leaves those reminders in place.");
        let words = if self.dismissed { "Show reminder" } else { "Dismiss reminder" };
        let press = Press::new(REMINDER).caption("On this device until the deck or teaching notes change");
        let mut row = vec![first(kit, kit.action(words, ActionStyle::default()).pressing(press))];
        if older {
            row.push(plain(kit, if self.numbers { "Hide number notes" } else { "Flag older numbers" }, NUMBERS));
        }
        column.push(along(row));
        Node::column(kit.px(8.0), Bias::START, column)
    }

    fn to_check(&self, kit: &Kit) -> Option<Node> {
        let (deck, notes) = (&self.status.older_deck, &self.status.older_notes);
        let mut column =
            vec![kit.label("Open a chapter to review it", true).with(Modifier::Padding(0, 0, 0, kit.px(8.0)))];
        for (i, chapter) in self.chapters.iter().enumerate() {
            let why = match (deck.contains(&chapter.id), notes.contains(&chapter.id)) {
                (true, true) => "Deck and notes",
                (true, false) => "Deck",
                (false, true) => "Notes",
                (false, false) => continue,
            };
            let goes = ActionStyle { goes: true, ..ActionStyle::default() };
            let words = format!("{:02}   {} \u{b7} {why}", i + 1, chapter.title);
            column.push(first(kit, act(kit, &words, format!("{TO}{}", chapter.id), goes, None)));
        }
        (column.len() > 1).then(|| Node::column(0, Bias::START, column))
    }
}

impl Dialog for Update {
    fn title(&self, _: &App) -> String {
        "Update guide".into()
    }

    fn body(&self, kit: &Kit, _: &App, _: i32) -> Option<Node> {
        let mut column: Vec<Node> = self.chapter.iter().map(|chapter| self.reviewed(kit, chapter)).collect();
        let why = if self.on_builder {
            format!("Set up {} first", self.ai)
        } else {
            "Open this deck in the builder first".to_string()
        };
        let can = self.on_builder && self.configured;
        let write = act(kit, &format!("Update with {}", self.ai), WRITE, opens(!can), Some(&why));
        column.extend(self.whose(kit));
        let mut writing = vec![first(kit, act(kit, "Writing pass", PASS, opens(false), None)), write];
        if self.earlier {
            writing.push(act(kit, "Earlier versions", earlier::OPEN, opens(false), None));
        }
        column.push(Node::column(
            kit.px(8.0),
            Bias::START,
            vec![
                kit.label("Writing", true),
                kit.words(
                    "Compare proposed edits to one chapter before applying them. A writing pass uses the guide\u{2019}s \
                     writing style.",
                    false,
                    false,
                ),
                kit.words(
                    &format!(
                        "{0} keeps what you wrote or changed yourself, word for word. If it would change something of yours, \
                         it asks you first. You see every chapter it changed, and Undo puts one back.",
                        self.ai
                    ),
                    false,
                    false,
                ),
                along(writing),
            ],
        ));
        if self.status.stale() {
            column.push(self.changes(kit));
            column.extend(self.to_check(kit));
        }
        Some(spaced(kit, column))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![plain(kit, "Close", CLOSE)]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if let Some(id) = name.strip_prefix(TO) {
            app.with(|books: &mut Books, _| books.jump = Some(id.to_string()));
            return After::Closes;
        }
        match name {
            REVIEWED => {
                let (Some((_, chapter)), Some(print)) = (&self.chapter, &self.print) else { return After::Stays };
                let why = "Pause the campaign before reviewing this chapter.";
                let done = editing::free(app, &self.deck, why)
                    .and_then(|()| reviewing::mark_reviewed(app, &self.deck, chapter, print));
                shelf::changed(app);
                match done {
                    Ok(()) => {
                        app.note("Chapter reviewed");
                        return After::Closes;
                    }
                    Err(why) => self.feedback = Some(why),
                }
            }
            REMINDER => {
                let said = if self.dismissed { "" } else { &self.key };
                if shelf::write(app, &reminder_path(&self.deck), said).is_ok() {
                    self.dismissed = !self.dismissed;
                    app.with(|books: &mut Books, _| books.asked = Some(name.to_string()));
                } else {
                    app.note("Could not save the reminder setting.");
                }
            }
            NUMBERS | PASS | OWN_SHOWN | earlier::OPEN => {
                app.with(|books: &mut Books, _| books.asked = Some(name.to_string()));
                return After::Closes;
            }
            WRITE => {
                app.with(|books: &mut Books, _| books.asked = Some(super::item::WRITE.to_string()));
                return After::Closes;
            }
            _ => return After::Closes,
        }
        After::Stays
    }
}

// ---- the Review Center ------------------------------------------------------------------------------------------------

const LIST: &str = "scroll:dialog:reviews";
const FIND: &str = "reviews:find";
const FILTER: &str = "reviews:filter:";
const PASSAGE: &str = "reviews:passage:";
const SETUP: &str = "reviews:setup";
const BACK: &str = "reviews:back";
const DISCARD: &str = "reviews:discard";
const KEEP: &str = "reviews:keep";
const SAVE: &str = "reviews:save";
const SCOPE: &str = "reviews:scope";
const DISCLOSURE: &str = "reviews:methodology";
const IMPORT: &str = "reviews:import";
const EXPORT: &str = "reviews:export";
const EDIT: &str = "reviews:edit";
const VISIT: &str = "reviews:visit";
const STATUS: &str = "reviews:status:";
const REASON: &str = "reviews:reason";
const EVIDENCE: &str = "reviews:evidence";
const REVIEWER: &str = "reviews:reviewer";
const INDEPENDENT: &str = "reviews:independent";
const COUNTER: &str = "reviews:counterexample";
/// The most of a scope that is kept.
const SCOPE_MOST: usize = 300;
/// The decisions, in the order Kotlin's enum has them.
const DECISIONS: [ReviewStatus; 7] = [
    ReviewStatus::Open,
    ReviewStatus::Author,
    ReviewStatus::External,
    ReviewStatus::Verified,
    ReviewStatus::Corrected,
    ReviewStatus::Testing,
    ReviewStatus::Remove,
];

/// A passage being decided on.
struct Deciding {
    item: ReviewItem,
    original: Option<ReviewRecord>,
    initial: ReviewRecord,
    draft: ReviewRecord,
}

/// What is written of a decision, each by its name.
fn written_of(record: &mut ReviewRecord) -> [(&'static str, &mut String); 5] {
    [
        ("reason", &mut record.reason),
        ("evidence", &mut record.evidence),
        ("reviewer", &mut record.reviewer),
        ("independent", &mut record.independent),
        ("counterexample", &mut record.counterexample),
    ]
}

/// What the dialog shows.
enum View {
    /// The passages.
    Queue,
    /// What the review covers, and its files.
    Setup(String),
    /// One of them.
    Passage(Box<Deciding>),
}

/// `ReviewCenter`.
pub struct Reviews {
    deck: String,
    print: String,
    current: Option<Deck>,
    hash: Option<String>,
    notes: BookNotes,
    /// The marks as they were when a passage or the scope was opened: what a save is checked against.
    baseline: BookNotes,
    items: Result<Vec<ReviewItem>, String>,
    filter: Filter,
    query: String,
    view: View,
    discard: bool,
    message: String,
    writing: Option<Writing>,
    version: u64,
    size: Cell<(i32, i32)>,
    /// The passages' heights by their keys, for the width they were measured at.
    tall: RefCell<(i32, HashMap<String, i32>)>,
}

impl Reviews {
    /// Over the guide `reader` shows.
    pub fn new(reader: &Reader, app: &App) -> Self {
        let mut center = Reviews {
            deck: reader.deck.clone(),
            print: reader.print.clone().unwrap_or_default(),
            current: reader.current.clone(),
            hash: reader.notes_hash.clone(),
            notes: reader.notes.clone(),
            baseline: reader.notes.clone(),
            items: Ok(Vec::new()),
            filter: Filter::Open,
            query: String::new(),
            view: View::Queue,
            discard: false,
            message: String::new(),
            writing: None,
            version: app.held::<Books>().map_or(0, |b| b.version),
            size: Cell::new((0, 0)),
            tall: RefCell::default(),
        };
        center.scan(app);
        center
    }

    /// The guide and the marks on it read again, and every passage of it.
    fn scan(&mut self, app: &App) {
        self.notes = shelf::marks(app, &self.deck);
        let book = guide_book::read(shelf::read(app, &guide_book::path(&self.deck)).as_deref()).map(|b| b.with_ids());
        let against = Against {
            deck_print: &self.print,
            deck: self.current.as_ref(),
            teaching_hash: self.hash.as_deref(),
            now: shelf::now(),
        };
        self.items = match book {
            Some(book) => guide_review::scan(&book, &self.notes, against).map_err(|why| why.to_string()),
            None => Err("The guide could not be read.".into()),
        };
        *self.tall.borrow_mut() = (0, HashMap::new());
    }

    fn all(&self) -> &[ReviewItem] {
        self.items.as_deref().unwrap_or_default()
    }

    fn checked(&self) -> Checked<'_> {
        Checked { print: &self.print, deck: self.current.as_ref() }
    }

    fn save(&mut self, app: &mut App, change: &Change<'_>) -> Option<usize> {
        let saved = reviewing::save(app, &self.deck, &self.baseline, self.checked(), change);
        shelf::changed(app);
        self.follow(app);
        match saved {
            Ok(count) => {
                (self.view, self.discard, self.writing) = (View::Queue, false, None);
                Some(count)
            }
            Err(why) => {
                self.message = why;
                None
            }
        }
    }

    fn follow(&mut self, app: &App) -> bool {
        let version = app.held::<Books>().map_or(0, |b| b.version);
        if version == self.version {
            return false;
        }
        self.version = version;
        self.scan(app);
        true
    }

    /// The passages shown from the top again.
    fn show(&mut self, app: &mut App, query: String, filter: Filter) {
        if query != self.query || filter != self.filter {
            (self.query, self.filter) = (query, filter);
            app.scrolls.remove(LIST);
        }
    }

    fn dirty(&self) -> bool {
        match &self.view {
            View::Queue => false,
            View::Setup(scope) => kotlin::trim(scope) != self.notes.review_scope,
            View::Passage(on) => on.draft != on.initial,
        }
    }

    /// What is written away from first, or put away.
    fn leave(&mut self) {
        if self.dirty() {
            self.discard = true;
        } else {
            self.queue_again();
        }
    }

    fn queue_again(&mut self) {
        (self.view, self.discard, self.writing, self.message) = (View::Queue, false, None, String::new());
    }

    fn kept_by(&self, key: &str) -> String {
        format!("review|{}|{key}", self.deck)
    }

    fn open(&mut self, app: &App, key: &str) {
        let Some(item) = self.all().iter().find(|i| i.key == key).cloned() else { return };
        self.baseline = self.notes.clone();
        let original = self.baseline.review(key).cloned();
        let fresh = || ReviewRecord {
            revision: item.revision.clone(),
            status: item.status,
            evidence: String::new(),
            reason: String::new(),
            reviewer: String::new(),
            independent: String::new(),
            counterexample: String::new(),
            at: 0,
        };
        let initial = original.clone().filter(|_| !item.stale).unwrap_or_else(fresh);
        let mut draft = initial.clone();
        // What was written as the app was ended. A decision changed elsewhere since stands, and is not put back.
        if let Some(had) = drafts::take(app, &self.kept_by(key)) {
            for (name, said) in written_of(&mut draft) {
                *said = had.over(name, said);
            }
            let status = had.words.get(STATUS).filter(|word| word.base == format!("{:?}", initial.status));
            let status = status.and_then(|word| DECISIONS.iter().find(|one| format!("{one:?}") == word.text));
            draft.status = status.copied().unwrap_or(draft.status);
        }
        self.view = View::Passage(Box::new(Deciding { item, original, initial, draft }));
        self.message = String::new();
        self.writing = None;
    }

    /// Where the passage called `item.key` is written, when a person's words stand there.
    fn place(item: &ReviewItem) -> Option<Place> {
        let none = Place::default();
        match item.key.as_str() {
            "front" => Some(none),
            "methodology" => Some(Place { methodology: true, ..none }),
            _ if kotlin::is_blank(&item.chapter_id) => None,
            _ if item.section_id.is_empty() => Some(Place { chapter: item.chapter_id.clone(), ..none }),
            _ => Some(Place {
                chapter: item.chapter_id.clone(),
                section: item.section_id.clone(),
                block: item.block_id.clone(),
                ..none
            }),
        }
    }

    fn words_at(&self, app: &App, place: &Place) -> Option<editing::Edit> {
        let book = guide_book::read(shelf::read(app, &guide_book::path(&self.deck)).as_deref())?.with_ids();
        editing::edit_at(&book, place)
    }

    fn written<'a>(&'a self, name: &str, kept: &'a str) -> (&'a str, Option<Caret>) {
        parts::written(self.writing.as_ref(), name, kept)
    }

    /// The text kept in the field called `name`.
    fn field_of(&mut self, name: &str) -> Option<&mut String> {
        match (&mut self.view, name) {
            (View::Queue, FIND) => Some(&mut self.query),
            (View::Setup(scope), SCOPE) => Some(scope),
            (View::Passage(on), REASON) => Some(&mut on.draft.reason),
            (View::Passage(on), EVIDENCE) => Some(&mut on.draft.evidence),
            (View::Passage(on), REVIEWER) => Some(&mut on.draft.reviewer),
            (View::Passage(on), INDEPENDENT) => Some(&mut on.draft.independent),
            (View::Passage(on), COUNTER) => Some(&mut on.draft.counterexample),
            _ => None,
        }
    }

    fn takes(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        let wrote = writing.takes(input);
        if wrote == Wrote::Changed && writing.name == SCOPE {
            let kept = cut(writing.field.text(), SCOPE_MOST);
            writing.kept(kept);
        }
        let (name, said) = (writing.name.clone(), writing.field.text().to_string());
        match wrote {
            Wrote::Nothing => return false,
            Wrote::Done => self.writing = None,
            Wrote::Changed if name == FIND => self.show(app, said, self.filter),
            Wrote::Changed => {
                if let Some(kept) = self.field_of(&name) {
                    *kept = said;
                }
            }
            Wrote::Moved => {}
        }
        true
    }

    // ---- what it draws ----

    fn overview(&self, kit: &Kit) -> Node {
        let all = self.all();
        let done = all.iter().filter(|i| i.complete).count();
        let gates = all.iter().filter(|i| i.release && !i.complete).count();
        let notes = &self.notes;
        let head = format!("{done} of {} reviewed   \u{b7}   {gates} release checks open", all.len());
        let mut column = vec![kit.words(&head, true, false)];
        let scope = "Publishing does not wait for this. To begin, set the region and list date in Scope and tools.";
        let scope = if kotlin::is_blank(&notes.review_scope) { scope } else { &notes.review_scope };
        column.push(kit.words(scope, false, true));
        if !notes.review_storage_readable() || !notes.unread_reviews.is_empty() {
            let words = "Some saved decisions cannot be read. Check recovered copies before continuing.";
            column.push(kit.words(words, true, false));
        }
        let failed = self.items.as_ref().err();
        column.extend(failed.map(|why| kit.words(why, false, false)));
        if !self.message.is_empty() {
            column.push(kit.words(&self.message, false, false));
        }
        Node::column(0, Bias::START, column).with(Modifier::FillMaxWidth)
    }

    fn filters(&self, kit: &Kit, shown: usize) -> Node {
        let (query, caret) = self.written(FIND, &self.query);
        let field = kit.field_typed(query, None, "Find a passage, card, finding or source", caret, None);
        let field = field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(FIND))]).named(FIND);
        let choose = |(i, (filter, words)): (usize, &(Filter, &str))| {
            act(kit, words, format!("{FILTER}{i}"), on(self.filter == *filter), None)
        };
        let about = match self.filter {
            Filter::Findings => "Open decisions, imported questions and blockers",
            Filter::External => "Includes author claims that need a second reviewer",
            Filter::Release => "Check the exact edition before publishing",
            _ => "Flags suggest what to check",
        };
        let mut column = vec![
            field,
            along(Filter::ALL.iter().enumerate().map(choose).collect()),
            small(kit, &format!("{shown} shown   \u{b7}   {about}"), true, 3),
        ];
        if shown == 0 {
            column.push(kit.words("No passages in this view. Try All or change the search.", false, false));
        }
        Node::column(0, Bias::START, column).with(Modifier::FillMaxWidth)
    }

    fn passage(&self, kit: &Kit, item: &ReviewItem) -> Node {
        let mut column = vec![small(kit, &item.location, false, 3), said(kit, &unsigned(&item.text), false, false, 3)];
        if !kotlin::is_blank(&item.blocker) {
            column.push(said(kit, &item.blocker, true, false, 3));
        }
        let finding = self.notes.review(&item.key).map(|r| r.reason.as_str());
        column.extend(finding.filter(|f| !kotlin::is_blank(f)).map(|f| said(kit, f, false, true, 2)));
        let status = if item.stale { "Changed \u{b7} Check again" } else { label(item.status) };
        let signals = item.signals.join(" \u{b7} ");
        let foot: Vec<&str> = [status, &signals].into_iter().filter(|w| !kotlin::is_blank(w)).collect();
        column.push(small(kit, &foot.join("   /   "), true, 2));
        let pad = kit.px(12.0);
        Node::column(kit.px(4.0), Bias::START, column).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Press(Press::new(format!("{PASSAGE}{}", item.key))),
            Modifier::Padding(0, pad, 0, pad),
        ])
    }

    /// The passages: only those in sight are made, each measured once.
    fn list(&self, kit: &Kit, app: &App, room: i32) -> Node {
        let shown = reviewing::queue(self.all(), &self.notes, self.filter, &self.query);
        let (gap, across) = (kit.px(8.0), Constraints { min_width: room, ..Constraints::up_to(room, INFINITY) });
        let height = |node: &Node| measure(node, across).bounds.height;
        let mut kept = self.tall.borrow_mut();
        if kept.0 != room {
            *kept = (room, HashMap::new());
        }
        let mut heads = [self.overview(kit), self.filters(kit, shown.len())];
        let mut talls: Vec<i32> = heads.iter().map(height).collect();
        for item in &shown {
            let of = || height(&self.passage(kit, item));
            talls.push(*kept.1.entry(item.key.clone()).or_insert_with(of));
        }
        let mut tops = vec![0];
        let mut down = 0;
        for (i, tall) in talls.into_iter().enumerate() {
            down += tall + if i > shown.len() { 0 } else { gap };
            tops.push(down);
        }
        let window = self.size.get().1.max(kit.px(400.0));
        let by = app.scrolled(LIST).min(down).max(0);
        let first = first_at(&tops, by.min(down - 1).max(0));
        let (mut at, mut nodes) = (Vec::new(), Vec::new());
        for i in (first..shown.len() + 2).take_while(|i| tops[*i] < by + window) {
            at.push((0, tops[i]));
            let node = match i.checked_sub(2) {
                None => std::mem::replace(&mut heads[i], Node::space()),
                Some(i) => self.passage(kit, shown[i]),
            };
            nodes.push(node.outside(vec![Modifier::Width(room)]));
        }
        let rows = Node::place(at, nodes).outside(vec![Modifier::Width(room), Modifier::Height(down)]);
        rows.outside(vec![Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(LIST))]).named(LIST)
    }

    fn setup(&self, kit: &Kit, scope: &str) -> Node {
        let hint = "North America \u{b7} TCG Advanced \u{b7} YYYY-MM-DD";
        let changed = kotlin::trim(scope) != self.notes.review_scope;
        let quiet = |words: &str| kit.words(words, false, true);
        let mut column = vec![
            one(kit, SCOPE, "Region, format and effective list", self.written(SCOPE, scope), hint),
            quiet(
                "Changing scope reopens every decision. A revised passage reopens its own review and the release checks.",
            ),
        ];
        if !kotlin::is_blank(&self.message) {
            column.push(kit.words(&self.message, false, false));
        }
        column.push(Node::column(
            0,
            Bias::START,
            vec![
                kit.label("Public guide", false),
                act(kit, "Methodology", DISCLOSURE, opens(changed), None),
                quiet("Only this disclosure appears on the published page. Put each HTTPS link on its own line."),
            ],
        ));
        column.push(Node::column(
            0,
            Bias::START,
            vec![
                kit.label("Private records", false),
                act(kit, "Import findings", IMPORT, opens(changed), None),
                quiet(
                    "Choose a matching triage JSON report. This adds open questions and leaves existing decisions alone.",
                ),
                act(kit, "Export private CSV", EXPORT, opens(changed), None),
                quiet(
                    "Includes names, sources and private reasons. Keep it out of the public release. Update all synced \
                     devices before recording decisions.",
                ),
            ],
        ));
        Node::column(kit.px(16.0), Bias::START, column).with(Modifier::FillMaxWidth)
    }

    /// Why the decision being written cannot be kept.
    fn problem(on: &Deciding) -> Option<String> {
        guide_review::problem(&on.item, &ReviewRecord { at: 1, ..on.draft.clone() }, shelf::now())
    }

    fn decided(&self, kit: &Kit, app: &App, deciding: &Deciding) -> Node {
        let Deciding { item, original, draft, .. } = deciding;
        let dirty = self.dirty();
        let words = |said: &str, medium: bool, quiet: bool| kit.words(said, medium, quiet);
        let mut column = vec![small(kit, &item.location, false, 4), words(&unsigned(&item.text), false, false)];
        let mut go = Vec::new();
        if Self::place(item).is_some_and(|place| self.words_at(app, &place).is_some()) {
            go.push(act(kit, "Edit passage", EDIT, opens(dirty), None));
        }
        if !item.chapter_id.is_empty() {
            let goes = ActionStyle { goes: true, disabled: dirty, ..ActionStyle::default() };
            go.push(act(kit, "Read in context", VISIT, goes, None));
        }
        if !go.is_empty() {
            column.push(along(go));
        }
        if !kotlin::is_blank(&item.blocker) {
            column.push(words(&item.blocker, true, false));
        }
        if let Some(was) = original {
            let earlier = if item.stale { "Earlier version \u{b7} " } else { "" };
            let date = library::written_day(app, was.at);
            column.push(words(&format!("{earlier}{} \u{b7} {date}", label(was.status)), false, true));
            if item.stale {
                let all = [&was.reason, &was.evidence, &was.counterexample];
                let all: Vec<&str> = all.into_iter().map(String::as_str).filter(|w| !kotlin::is_blank(w)).collect();
                let all = if all.is_empty() { "Recheck the new wording.".to_string() } else { all.join("\n") };
                column.push(words(&all, false, true));
            }
        }
        if !kotlin::is_blank(&self.message) {
            column.push(words(&self.message, true, false));
        }
        let choose = |(i, status): (usize, &ReviewStatus)| {
            act(kit, label(*status), format!("{STATUS}{i}"), on(draft.status == *status), None)
        };
        column.push(Node::column(
            0,
            Bias::START,
            vec![
                kit.label("Decision", false),
                along(DECISIONS.iter().enumerate().map(choose).collect()),
                words(
                    "Still testing and Remove keep the question open. Remove flags the passage for editing and leaves the \
                     text intact.",
                    false,
                    true,
                ),
            ],
        ));
        let several = |label: &str, name: &str, kept: &str| {
            let (least, most) = of_lines(kit, (2, 7));
            let tall = (least.max(kit.px(44.0)), most);
            let field = lines(kit, app, (name, label), self.written(name, kept), "", tall);
            Node::column(kit.px(6.0), Bias::START, vec![small(kit, label, false, 2), field])
                .with(Modifier::FillMaxWidth)
        };
        let line = |label: &str, name: &str, kept: &str| one(kit, name, label, self.written(name, kept), "");
        column.push(several("Reason or question", REASON, &draft.reason));
        column.push(line("Source, replay or evidence ID", EVIDENCE, &draft.evidence));
        column.push(line("Reviewer", REVIEWER, &draft.reviewer));
        if item.needs_second {
            column.push(line("Independent reviewer", INDEPENDENT, &draft.independent));
            column.push(several("Counterexample tested and outcome", COUNTER, &draft.counterexample));
        }
        column.extend(Self::problem(deciding).map(|why| words(&why, true, false)));
        Node::column(kit.px(16.0), Bias::START, column).with(Modifier::FillMaxWidth)
    }
}

impl Dialog for Reviews {
    fn title(&self, _: &App) -> String {
        match &self.view {
            View::Queue => "Review Center",
            View::Setup(_) => "Scope and tools",
            View::Passage(on) if on.item.release => "Release check",
            View::Passage(_) => "Review passage",
        }
        .into()
    }

    fn width(&self) -> f32 {
        match &self.view {
            View::Queue => 816.0,
            View::Passage(_) => 680.0,
            View::Setup(_) => {
                let grid = neue_kit::tokens::tokens().grid;
                (5 * grid.module + 4 * grid.gutter) as f32
            }
        }
    }

    fn scrolls(&self) -> bool {
        !matches!(self.view, View::Queue)
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        Some(match &self.view {
            View::Queue => self.list(kit, app, room),
            View::Setup(scope) => self.setup(kit, scope),
            View::Passage(on) => self.decided(kit, app, on),
        })
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        if self.discard {
            return vec![plain(kit, "Discard", DISCARD), act(kit, "Keep editing", KEEP, primary(false), None)];
        }
        match &self.view {
            View::Queue => {
                vec![act(kit, "Scope and tools", SETUP, opens(false), None), plain(kit, "Close", CLOSE)]
            }
            View::Setup(_) => {
                vec![plain(kit, "Back", BACK), act(kit, "Save scope", SAVE, primary(!self.dirty()), None)]
            }
            View::Passage(on) => {
                let problem = Self::problem(on);
                let save = primary(!self.dirty() || problem.is_some());
                vec![plain(kit, "Back", BACK), act(kit, "Save decision", SAVE, save, problem.as_deref())]
            }
        }
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if let Some(key) = name.strip_prefix(PASSAGE) {
            self.open(app, key);
            return After::Stays;
        }
        let chosen = |prefix: &str| name.strip_prefix(prefix).and_then(|at| at.parse::<usize>().ok());
        if let Some((filter, _)) = chosen(FILTER).and_then(|at| Filter::ALL.get(at)) {
            self.show(app, self.query.clone(), *filter);
            return After::Stays;
        }
        if let (Some(status), View::Passage(on)) = (chosen(STATUS).and_then(|at| DECISIONS.get(at)), &mut self.view) {
            on.draft.status = *status;
            return After::Stays;
        }
        if let Some(said) = self.field_of(name).map(|kept| kept.clone()) {
            self.writing = Some(Writing::new(name, &said, [REASON, COUNTER].contains(&name)));
            return After::Stays;
        }
        match name {
            CLOSE => return After::Closes,
            SETUP => {
                self.baseline = self.notes.clone();
                let (scope, had) = (&self.notes.review_scope, drafts::take(app, &self.kept_by(SCOPE)));
                self.view =
                    View::Setup(had.map_or_else(|| scope.clone(), |had| cut(&had.over(SCOPE, scope), SCOPE_MOST)));
                (self.message, self.writing) = (String::new(), None);
            }
            BACK => self.leave(),
            DISCARD => self.queue_again(),
            KEEP => self.discard = false,
            SAVE => self.keep(app),
            DISCLOSURE => {
                self.queue_again();
                let place = Place { methodology: true, ..Place::default() };
                if let Some(edit) = self.words_at(app, &place) {
                    app.open_dialog(TextEditor::new(app, &self.deck, edit));
                }
            }
            IMPORT => brought::ask(app, For::Dialog, Ask::ChooseFindings),
            EXPORT => {
                let bytes = guide_review::csv(self.all(), &self.notes).into_bytes();
                app.asked.push(Ask::KeepDocument { name: "Private guide review.csv".into(), bytes, missing: 0 });
            }
            EDIT => {
                let View::Passage(on) = &self.view else { return After::Stays };
                if let Some(edit) = Self::place(&on.item).and_then(|place| self.words_at(app, &place)) {
                    app.open_dialog(TextEditor::new(app, &self.deck, edit));
                    self.queue_again();
                }
            }
            VISIT => {
                let View::Passage(on) = &self.view else { return After::Stays };
                let block = &on.item.block_id;
                let id = if kotlin::is_blank(block) { on.item.chapter_id.clone() } else { block.clone() };
                app.with(|books: &mut Books, _| books.jump = Some(id));
                return After::Closes;
            }
            _ => {}
        }
        After::Stays
    }

    fn put_away(&mut self, app: &mut App) {
        app.scrolls.remove(LIST);
    }

    fn out_of_sight(&mut self, app: &mut App) {
        let of = Draft::of(&self.deck);
        match &mut self.view {
            View::Queue => {}
            View::Setup(scope) => {
                let draft = of.with(SCOPE, scope, &self.notes.review_scope);
                drafts::put(app, &self.kept_by(SCOPE), draft);
            }
            View::Passage(on) => {
                let (now, was) = (&mut on.draft, &mut on.initial);
                let mut draft = of.with(STATUS, &format!("{:?}", now.status), &format!("{:?}", was.status));
                for ((name, now), (_, was)) in written_of(now).into_iter().zip(written_of(was)) {
                    draft = draft.with(name, now, was);
                }
                let key = on.item.key.clone();
                drafts::put(app, &self.kept_by(&key), draft);
            }
        }
    }

    fn back(&mut self, _: &mut App) -> bool {
        let inside = !matches!(self.view, View::Queue);
        if inside {
            self.leave();
        }
        inside
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.takes(app, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    fn prepare(&mut self, _app: &mut App, size: (i32, i32)) {
        self.size.set(size);
    }

    fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let mut changed = self.size.replace(drawn.size) != drawn.size;
        changed |= self.follow(app);
        if let Some((_, bytes)) = app.with(|books: &mut Books, _| books.picked.take()) {
            let report = String::from_utf8_lossy(&bytes).into_owned();
            if let Some(count) = self.save(app, &Change::Findings(&report)) {
                self.show(app, String::new(), Filter::Findings);
                let many = if count == 1 { "" } else { "s" };
                self.message = format!("{count} finding{many} added for review");
            }
            changed = true;
        }
        changed
    }
}

impl Reviews {
    fn keep(&mut self, app: &mut App) {
        match &self.view {
            View::Queue => {}
            View::Setup(scope) => {
                let scope = scope.clone();
                if self.save(app, &Change::Scope(&scope)).is_some() {
                    self.message = "Review scope saved".into();
                }
            }
            View::Passage(on) => {
                let (key, record) = (on.item.key.clone(), ReviewRecord { at: shelf::now(), ..on.draft.clone() });
                let status = record.status;
                if self.save(app, &Change::Decision(&key, record)).is_some() {
                    self.message = format!("Decision saved \u{b7} {}", label(status));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_passage_is_read_without_its_writers_signs() {
        assert_eq!(super::unsigned("[[Made-up Lantern]] is the **starter**."), "Made-up Lantern is the starter.");
    }
}
