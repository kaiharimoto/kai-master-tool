//! The Library's window (`library/LibraryApp.kt`, `docs/world/DESKTOP.md` §10): shelves on the left, a document in the middle at
//! the reading measure, its contents on the right of a wide window. Read only: *Edit* is Ai's brain's, and the book is the
//! reader's. What it reads and how it searches is [`crate::world::Library`]'.

use neue_core::ai::evidence::evidence::{PERSON, proof_words};
use neue_core::ai::evidence::ledger::{self, Proven, Status};
use neue_core::ai::library::library_catalog::{self, LibraryKind, Shelf};
use neue_core::ai::library::library_search::{LibraryHit, LibraryQuery};
use neue_core::ai::library::library_sections::Section;
use neue_core::ai::report::book::guide_book;
use neue_core::ai::report::session_report::{self, SessionReport};
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Kind, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::text::{Look, Span};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::World;
use super::lazy::{AT_ONCE, List};
use super::view::View;
use crate::ai::hands;
use crate::library::fixed;
use crate::parts;
use crate::reader::page;
use crate::shell::{App, Drawn, Menu, Row};
use crate::world::{Opened, Worlds, day, on_worlds};

/// The line everything is searched on.
pub(super) const SEARCH: &str = "world:field:library";
/// What everything to press in the Library starts with.
pub(super) const LIBRARY: &str = "world:library:";
const CLEAR: &str = "world:library:clear";
const MORE: &str = "world:library:more";
const BACK: &str = "world:library:back";
const DECK: &str = "world:library:deck";
const EDIT: &str = "world:library:edit";
const CONTENTS: &str = "world:library:contents";
const READER: &str = "world:library:reader";
/// A shelf, by its place.
const SHELF: &str = "world:library:shelf:";
/// A document, by its path.
const DOC: &str = "world:library:doc:";
/// A line found, by its place among them.
const HIT: &str = "world:library:hit:";
/// A part of the document open, by where it starts.
const PART: &str = "world:library:part:";

/// The lists.
pub(super) const SHELVES: &str = "scroll:world:library:shelves";
pub(super) const PAGE: &str = "scroll:world:library:page";
pub(super) const HITS: &str = "scroll:world:library:hits";
pub(super) const PARTS: &str = "scroll:world:library:parts";

/// A line of ordinary prose, 72 letters of it: how wide words are read at (`readingMeasure`).
const SAMPLE: &str = "The deck opens a starter in most hands, but only a few of those survive ";

/// One row of a document as read (`DocRow`): a heading and how deep it is, or a block of it.
struct Part<'a> {
    offset: usize,
    heading: Option<(&'a str, usize)>,
    text: &'a str,
}

/// `rowsOf`.
fn parts_of(sections: &[Section]) -> Vec<Part<'_>> {
    let mut rows = Vec::new();
    for s in sections {
        if !s.title.is_empty() {
            rows.push(Part { offset: s.offset, heading: Some((&s.title, s.level)), text: "" });
        }
        rows.extend(s.blocks.iter().map(|b| Part { offset: b.offset, heading: None, text: &b.text }));
    }
    rows
}

/// Whether a document is words with headings, and none of the kinds with a drawing of their own.
fn is_words(kind: LibraryKind) -> bool {
    !matches!(kind, LibraryKind::Book | LibraryKind::Reports | LibraryKind::Evidence)
}

/// `editable`: whether Ai's brain edits this document.
fn editable(kind: LibraryKind) -> bool {
    use LibraryKind::{Guide, Lessons, Notes, Soul, User, Web};
    matches!(kind, Guide | Notes | Web | Lessons | Soul | User)
}

/// `size(bytes)`.
pub fn size_words(bytes: i64) -> String {
    match bytes {
        1_048_576.. => format!("{} MB", fixed(bytes as f64 / 1_048_576.0, 1)),
        1_024.. => format!("{} KB", bytes / 1_024),
        _ => format!("{bytes} B"),
    }
}

/// One line of what was found.
enum Line<'a> {
    /// How much there is.
    Head(String),
    /// A document, and how many of its lines.
    Doc(&'a str, usize),
    /// A line, by its place among all of them.
    Hit(usize, &'a LibraryHit),
    /// There is more.
    More,
}

impl View<'_> {
    pub(super) fn quiet(&self, words: &str) -> Node {
        self.kit.words(words, false, true)
    }

    /// Words cut after `lines` lines.
    fn cut(&self, words: &str, (role, quiet): (Role, bool), lines: usize) -> Node {
        let colour = if quiet { self.kit.colors.quiet } else { self.kit.colors.ink };
        self.kit.nu_text(words, role, colour, Some(lines), TextAlign::Left)
    }

    /// `readingMeasure()`, pixels.
    pub(super) fn reading(&self) -> i32 {
        self.kit.width_of(SAMPLE, Role::Text)
    }

    fn measure(&self) -> Modifier {
        Modifier::WidthIn(0, self.reading())
    }

    /// `LibraryApp`.
    pub(super) fn library(&self, (width, height): (i32, i32)) -> Node {
        let lib = &self.worlds.library;
        let dp = width as f32 / self.kit.density;
        let wide = dp >= 640.0 && !self.phone();
        let line = self.search_line();
        let bar = self.px(48.0);
        let room = (width, (height - bar).max(0));
        let aside = self.px(240.0);
        let searched = !kotlin::is_blank(&lib.query) && LibraryQuery::parse(&lib.query).is_some();
        let beside = |main: Node| Node::row(0, Bias::START, vec![self.shelves((aside, room.1)), main]);
        let main = (width - aside, room.1);
        let body = match (searched, wide) {
            (true, true) => beside(self.hits(main)),
            (true, false) => self.hits(room),
            (false, true) => beside(self.reader(main, dp >= 980.0)),
            (false, false) if lib.opened.is_some() || lib.reading.is_some() => {
                let back = self.act("\u{2039} The shelves", ActionStyle::default(), Press::new(BACK));
                let (across, down) = (self.px(4.0), self.px(6.0));
                let back = Node::row(0, Bias::START, vec![back])
                    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(across, down, across, down)]);
                let over = measure(&back, Constraints::up_to(room.0, INFINITY)).bounds.height;
                Node::column(0, Bias::START, vec![back, self.reader((room.0, room.1 - over), false)])
            }
            (false, false) => self.shelves(room),
        };
        Node::column(0, Bias::START, vec![line, body])
    }

    /// `SearchLine`.
    fn search_line(&self) -> Node {
        let lib = &self.worlds.library;
        let (said, caret) = parts::written(self.page.writing.as_ref(), SEARCH, &lib.query);
        let ai = crate::pages::duel::ai_name(self.app);
        let hint = format!("Search everything {ai} knows \u{2014} a \"quoted run\" matches whole");
        let field = self.kit.dense_typed(said, &hint, caret).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Named(SEARCH.into()),
            Modifier::Press(Press::field(SEARCH)),
        ]);
        let mut row = vec![field.weighted(1.0, true)];
        if lib.searching {
            row.push(self.kit.label("Searching", true));
        }
        if !lib.query.is_empty() {
            row.push(self.act("Clear", ActionStyle::default(), Press::new(CLEAR)));
        }
        row.push(self.kit.label(&format!("{} documents", lib.catalog.docs.len()), true));
        let across = self.px(16.0);
        Node::row(self.px(12.0), Bias::CENTER, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(self.px(48.0)),
            Modifier::Padding(across, 0, across, 0),
        ])
    }

    /// `Shelves`: the shelves with how much each holds, the deck the first is about, and the documents of the one in view.
    fn shelves(&self, size: (i32, i32)) -> Node {
        let lib = &self.worlds.library;
        let docs = lib.shelved();
        let ai = crate::pages::duel::ai_name(self.app);
        let across = self.px(14.0);
        let mut first = vec![self.shelf_rows()];
        if lib.shelf == Shelf::ThisDeck && !lib.decks.is_empty() {
            let chosen = lib.decks.iter().find(|(id, _)| Some(id) == lib.deck.as_ref());
            let shown = chosen.map_or("Choose a deck", |(_, name)| name.as_str());
            let press = Press::new(DECK).caption("Choose the deck");
            let down = self.px(8.0);
            first.push(self.kit.choice_menu(shown).outside(vec![
                Modifier::Padding(across, down, across, down),
                Modifier::FillMaxWidth,
                Modifier::Describes("deck".into()),
                Modifier::Press(press),
            ]));
        }
        let head = self.kit.label(lib.shelf.title(), true);
        first.push(head.outside(vec![Modifier::Padding(across, self.px(12.0), 0, self.px(4.0))]));
        let none = match (lib.ready, docs.is_empty(), lib.shelf) {
            (false, ..) => Some("Reading the catalogue\u{2026}".to_string()),
            (true, false, _) => None,
            (true, true, Shelf::ThisDeck) if lib.deck.is_none() => Some("No deck chosen.".to_string()),
            (true, true, Shelf::ThisDeck) => {
                Some(format!("{ai} knows nothing written down about this deck yet. Fine Tuning teaches it."))
            }
            (true, true, Shelf::Webs) => Some("No notes on any web yet.".to_string()),
            (true, true, Shelf::Ai) => Some(format!("{ai} has written nothing to itself yet.")),
            (true, true, Shelf::Everything) => Some("Nothing yet.".to_string()),
        };
        first.extend(none.map(|words| self.quiet(&words).with(Modifier::Padding(across, 0, across, 0))));
        let over = first.len();
        let mut first: Vec<Option<Node>> = first.into_iter().map(Some).collect();
        let open = lib.reading.as_ref().or(lib.opened.as_ref().map(|o| &o.doc)).map(|d| d.path.clone());
        let list = List {
            name: SHELVES,
            size,
            pad: (self.px(8.0), self.px(8.0), 0),
            many: over + docs.len(),
            at: self.app.scrolled(SHELVES),
            at_once: AT_ONCE,
            gone: 0,
            loose: false,
        };
        let paths: Vec<&str> = docs.iter().map(|d| d.path.as_str()).collect();
        self.page.lazy.column(
            &list,
            (lib.shelf.title(), &lib.deck, lib.ready, over, paths),
            |_| self.px(48.0),
            |i| {
                if let Some(node) = first.get_mut(i).and_then(Option::take) {
                    return node;
                }
                let doc = &docs[i - over];
                let on = open.as_ref() == Some(&doc.path);
                let role = if on { Role::TextMedium } else { Role::Text };
                let about = format!("{} \u{b7} {}", size_words(doc.bytes), day(self.app, doc.updated));
                let down = self.px(6.0);
                Node::column(0, Bias::START, vec![self.cut(&doc.title, (role, false), 2), self.kit.label(&about, true)])
                    .outside(vec![
                        Modifier::FillMaxWidth,
                        Modifier::Press(Press::new(format!("{DOC}{}", doc.path)).caption("Read")),
                        Modifier::Padding(across, down, across, down),
                    ])
            },
        )
    }

    /// `ShelfRow`: every shelf's name, medium for the one in view, and how much it holds.
    fn shelf_rows(&self) -> Node {
        let lib = &self.worlds.library;
        let row = |(i, shelf): (usize, &Shelf)| {
            let on = *shelf == lib.shelf;
            let many = lib.catalog.shelf(*shelf, lib.deck.as_deref()).len();
            let role = if on { Role::TextMedium } else { Role::Text };
            let name = self.cut(shelf.title(), (role, false), 1).weighted(1.0, true);
            let press = Press::new(format!("{SHELF}{i}"));
            let press = if on { press } else { press.caption("Show") };
            let (across, down) = (self.px(10.0), self.px(4.0));
            Node::row(0, Bias::CENTER, vec![name, self.kit.label(&many.to_string(), true)]).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Press(press),
                Modifier::Padding(across, down, across, down),
            ])
        };
        let (across, down) = (self.px(14.0), self.px(4.0));
        Node::column(0, Bias::START, Shelf::ENTRIES.iter().enumerate().map(row).collect())
            .with(Modifier::Padding(across, down, across, down))
    }

    /// `Reader`: the document open, or what there is to open.
    fn reader(&self, size: (i32, i32), contents: bool) -> Node {
        let lib = &self.worlds.library;
        let ai = crate::pages::duel::ai_name(self.app);
        let node = if let Some(doc) = &lib.reading {
            let pad = self.px(24.0);
            self.quiet(&format!("Reading {}\u{2026}", doc.title)).with(Modifier::Padding(pad, pad, pad, pad))
        } else if let Some(opened) = &lib.opened {
            return self.document(opened, size, contents);
        } else {
            let words = format!(
                "Pick a document from a shelf: the guide and its book, notes on decks and webs, {ai}'s lessons, its \
                 session reports, the evidence behind its numbers. Search reads all of it."
            );
            parts::empty(self.kit, &format!("Everything {ai} knows."), &words, None)
        };
        Node::stack((Bias::START, Bias::START), vec![node])
            .outside(vec![Modifier::Width(size.0), Modifier::Height(size.1)])
    }

    /// `Document`: its name, what may be done with it, and all of it.
    fn document(&self, o: &Opened, size: (i32, i32), contents: bool) -> Node {
        let words = is_words(o.doc.kind);
        let listed = words && o.sections.len() > 1;
        let beside = contents && listed;
        let aside = if beside { self.px(220.0) } else { 0 };
        let shown = !contents && self.page.contents.as_deref() == Some(o.doc.path.as_str());
        let rows = if words { parts_of(&o.sections) } else { Vec::new() };
        let mut first = vec![self.document_head(o, listed && !contents, shown)];
        if shown {
            let list = self.contents(&o.sections);
            first.push(list.outside(vec![self.measure(), Modifier::Padding(0, 0, 0, self.px(16.0))]));
        }
        match o.doc.kind {
            LibraryKind::Book => first.push(self.book_outline(&o.text)),
            LibraryKind::Reports => first.push(self.reports(&o.text)),
            LibraryKind::Evidence => first.push(self.evidence(&o.text)),
            _ => {}
        }
        let over = first.len();
        let mut first: Vec<Option<Node>> = first.into_iter().map(Some).collect();
        let across = self.px(if self.phone() { 16.0 } else { 32.0 });
        let list = List {
            name: PAGE,
            size: (size.0 - aside, size.1),
            pad: (self.px(20.0), self.px(20.0), across),
            many: over + rows.len(),
            at: self.app.scrolled(PAGE),
            at_once: AT_ONCE,
            gone: 0,
            loose: false,
        };
        let row_width = self.reading().min(list.size.0 - 2 * across);
        let line = self.px(20.0);
        let thought = |i: usize| match rows.get(i.wrapping_sub(over)) {
            // A line of it is about as many letters as it is read at.
            Some(row) => line * (1 + i32::try_from(row.text.len() / 72).unwrap_or(0)) + self.px(10.0),
            None => line,
        };
        let page = self.page.lazy.column(&list, (&o.doc.path, o.doc.updated, o.text.len(), shown), thought, |i| {
            first.get_mut(i).and_then(Option::take).unwrap_or_else(|| self.document_row(&rows[i - over], row_width))
        });
        if !beside {
            return page;
        }
        let pad = self.px(12.0);
        let parts = self.contents(&o.sections).outside(vec![
            Modifier::Width(aside),
            Modifier::Height(size.1),
            Modifier::Named(PARTS.into()),
            Modifier::VerticalScrolled(0, self.app.scrolled(PARTS)),
            Modifier::Padding(self.px(tokens().grid.pane as f32), pad, pad, pad),
        ]);
        Node::row(0, Bias::START, vec![page, parts])
    }

    fn document_head(&self, o: &Opened, listed: bool, shown: bool) -> Node {
        let mut acts = Vec::new();
        if editable(o.doc.kind) {
            acts.push(self.act("Edit", ActionStyle { opens: true, ..ActionStyle::default() }, Press::new(EDIT)));
        }
        if listed {
            let style = ActionStyle { toggled: Some(shown), ..ActionStyle::default() };
            acts.push(self.act("Contents", style, Press::new(CONTENTS)));
        }
        if o.doc.kind == LibraryKind::Book {
            let style = ActionStyle { primary: true, goes: true, ..ActionStyle::default() };
            acts.push(self.act("Open the reader", style, Press::new(READER)));
        }
        let about = vec![self.kit.label(&o.count, true), self.kit.label(&o.doc.path, true)];
        let said = vec![
            self.kit.label(o.doc.kind.title(), true),
            self.cut(&o.doc.title, (Role::Title, false), 3),
            Node::row(self.px(12.0), Bias::CENTER, about),
            self.kit.across(0, acts).outside(vec![self.kit.flush_start()]),
        ];
        Node::column(self.px(6.0), Bias::START, said)
            .outside(vec![self.measure(), Modifier::Padding(0, 0, 0, self.px(16.0))])
    }

    /// `RowView`.
    fn document_row(&self, row: &Part<'_>, width: i32) -> Node {
        let node = match row.heading {
            Some((title, level)) => {
                let (role, lines) = if level <= 2 { (Role::Title, 3) } else { (Role::TextMedium, usize::MAX) };
                let lines = (lines < usize::MAX).then_some(lines);
                self.kit.nu_text(title, role, self.kit.colors.ink, lines, TextAlign::Left).with(Modifier::Padding(
                    0,
                    self.px(12.0),
                    0,
                    0,
                ))
            }
            None => self.markdown(row.text, width),
        };
        node.outside(vec![self.measure(), Modifier::Padding(0, 0, 0, self.px(10.0))])
    }

    /// `Contents`: up to two hundred of a document's parts, each a way to it.
    fn contents(&self, sections: &[Section]) -> Node {
        let mut said = vec![self.kit.label("Contents", true)];
        said.extend(sections.iter().filter(|s| !s.title.is_empty()).take(200).map(|s| {
            let deep = i32::try_from(s.level.saturating_sub(1)).unwrap_or(0) * 10;
            let press = Press::new(format!("{PART}{}", s.offset)).caption("Go to it");
            self.act_flush(&s.title, ActionStyle::default(), press).outside(vec![Modifier::Padding(
                self.px(deep as f32),
                0,
                0,
                0,
            )])
        }));
        Node::column(0, Bias::START, said)
    }

    /// `BookOutline`: the reader's book, a chapter at a time; the reader draws it.
    fn book_outline(&self, text: &str) -> Node {
        let line = self.px(tokens().grid.line as f32);
        let said = match guide_book::read(Some(text)) {
            None => vec![self.quiet("This guide could not be read.")],
            Some(book) => {
                let idea = Some(&book.big_idea).filter(|idea| !kotlin::is_blank(idea));
                let mut said: Vec<Node> = idea.map(|idea| self.kit.words(idea, false, false)).into_iter().collect();
                said.extend(book.chapters.iter().enumerate().map(|(i, ch)| {
                    let title =
                        vec![self.kit.label(&format!("{:02}", i + 1), true), self.kit.words(&ch.title, true, false)];
                    let mut parts = vec![Node::row(self.px(8.0), Bias::CENTER, title)];
                    if !kotlin::is_blank(&ch.summary) {
                        parts.push(self.quiet(&ch.summary));
                    }
                    let of = if ch.written() {
                        ch.sections.iter().map(|s| s.title.as_str()).collect::<Vec<_>>().join(" \u{b7} ")
                    } else {
                        "planned, not written yet".to_string()
                    };
                    parts.push(self.cut(&of, (Role::Label, true), 3));
                    Node::column(self.px(4.0), Bias::START, parts).with(Modifier::FillMaxWidth)
                }));
                said
            }
        };
        Node::column(line, Bias::START, said).outside(vec![self.measure()])
    }

    /// `Reports`: each session's scores and why, what it learned and what it asked, the last first.
    fn reports(&self, text: &str) -> Node {
        let reports = session_report::read(Some(text));
        let mut said: Vec<Node> = reports.iter().rev().map(|r| self.report(r)).collect();
        if said.is_empty() {
            said.push(self.quiet("The reports could not be read."));
        }
        Node::column(self.px((tokens().grid.line * 2) as f32), Bias::START, said).outside(vec![self.measure()])
    }

    fn report(&self, r: &SessionReport) -> Node {
        let took = if r.minutes() > 0 { format!(" \u{b7} {} min", r.minutes()) } else { String::new() };
        let score = |(name, n): (&str, i32)| {
            let figure = self.cut(&format!("{n} / 100"), (Role::TextMedium, false), 1);
            Node::column(0, Bias::START, vec![self.kit.label(name, true), figure])
        };
        let scores = [("Understanding", r.understanding), ("Playing", r.playing), ("Mirror", r.mirror)];
        let mut said = vec![
            self.kit.label(&format!("{} \u{b7} {}{took}", day(self.app, r.at), r.mode), true),
            Node::row(self.px(24.0), Bias::START, scores.map(score).into()),
        ];
        for (words, quiet) in [(&r.summary, false), (&r.why, true)] {
            if !kotlin::is_blank(words) {
                said.push(self.kit.words(words, false, quiet));
            }
        }
        if !r.learned.is_empty() {
            said.push(self.kit.label("Learned", true));
            said.extend(r.learned.iter().map(|l| self.quiet(&format!("\u{2013} {l}"))));
        }
        if !r.questions.is_empty() {
            said.push(self.kit.label("Asked", true));
            said.extend(r.questions.iter().map(|q| self.quiet(&format!("{} \u{2014} {}", q.question, q.answer))));
        }
        Node::column(self.px(6.0), Bias::START, said).with(Modifier::FillMaxWidth)
    }

    /// `Evidence`: every number Ai wrote down, its proof, when, and whether it still stands.
    fn evidence(&self, text: &str) -> Node {
        let rows = ledger::read(Some(text));
        let stale = rows.iter().filter(|p| matches!(p.status, Status::Stale | Status::Contradicted)).count();
        let stale = if stale > 0 { format!(", {stale} stale") } else { String::new() };
        let head = self.kit.label(&format!("{} numbers{stale}", rows.len()), true);
        let (across, down) = (self.px(8.0), self.px(6.0));
        let line = |cells: [Node; 4]| {
            let cells = cells.into_iter().zip([3.0, 2.0, 1.0, 1.0]);
            let cells = cells
                .map(|(c, w)| c.outside(vec![Modifier::Padding(across, 0, across, 0)]).weighted(w, true))
                .collect();
            Node::row(0, Bias::START, cells).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
        };
        let mut said = vec![head.with(Modifier::Padding(0, 0, 0, across))];
        if self.app.builder.form.phone() {
            // Four columns left its status and its day two letters each on a phone: each claim over its own there.
            said.extend(rows.iter().map(|p| self.evidence_under(p)));
            return Node::column(self.px(12.0), Bias::START, said).with(Modifier::FillMaxWidth);
        }
        said.push(line(["Claim", "Proof", "When", "Status"].map(|words| self.kit.label(words, false))));
        said.extend(rows.iter().map(|p| {
            let when = if p.checked_at > 0 { day(self.app, p.checked_at) } else { String::new() };
            let checked = p.status == Status::Checked;
            let role = if checked { Role::Text } else { Role::TextMedium };
            line([
                self.cut(&p.entry, (Role::Text, false), 4),
                self.cut(&proof_of(p), (Role::Text, true), 3),
                self.kit.label(&when, true),
                self.cut(status_words(p.status), (role, checked), 1),
            ])
        }));
        Node::column(0, Bias::START, said).with(Modifier::FillMaxWidth)
    }

    /// A line of [`Self::evidence`] on a phone: the claim, its proof, then how it stands and since when.
    fn evidence_under(&self, p: &Proven) -> Node {
        let checked = p.status == Status::Checked;
        let role = if checked { Role::Text } else { Role::TextMedium };
        let mut stands = vec![self.cut(status_words(p.status), (role, checked), 1)];
        if p.checked_at > 0 {
            stands.push(self.kit.label(&day(self.app, p.checked_at), true));
        }
        let said = vec![
            self.cut(&p.entry, (Role::Text, false), 4),
            self.cut(&proof_of(p), (Role::Text, true), 3),
            Node::flow_across(self.px(12.0), Bias::CENTER, 0, stands),
        ];
        Node::column(0, Bias::START, said).with(Modifier::FillMaxWidth)
    }

    /// `Hits`: what was found, under the documents it is in.
    fn hits(&self, size: (i32, i32)) -> Node {
        let lib = &self.worlds.library;
        let groups = lib.grouped();
        let head = if lib.searching && lib.hits.is_empty() {
            "Searching\u{2026}".to_string()
        } else if lib.hits.is_empty() {
            "Nothing found.".to_string()
        } else {
            let (more, so_far) = (if lib.capped { "+" } else { "" }, if lib.searching { " so far" } else { "" });
            format!("{}{more} lines in {} documents{so_far}", lib.hits.len(), groups.len())
        };
        let mut lines = vec![Line::Head(head)];
        for (doc, hits) in &groups {
            lines.push(Line::Doc(&doc.title, hits.len()));
            for hit in hits {
                let at = lib.hits.iter().position(|h| std::ptr::eq(h, *hit)).unwrap_or(0);
                lines.push(Line::Hit(at, hit));
            }
        }
        if lib.capped && !lib.searching {
            lines.push(Line::More);
        }
        let list = List {
            name: HITS,
            size,
            pad: (self.px(16.0), self.px(16.0), self.px(24.0)),
            many: lines.len(),
            at: self.app.scrolled(HITS),
            at_once: AT_ONCE,
            gone: 0,
            loose: false,
        };
        let of = (&lib.query, lib.hits.len(), lib.searching, lib.capped);
        self.page.lazy.column(
            &list,
            of,
            |_| self.px(30.0),
            |i| match &lines[i] {
                Line::Head(words) => self.kit.label(words, true).with(Modifier::Padding(0, 0, 0, self.px(8.0))),
                Line::Doc(title, many) => {
                    let row =
                        vec![self.kit.label(title, false).weighted(1.0, true), self.kit.label(&many.to_string(), true)];
                    Node::row(self.px(8.0), Bias::START, row)
                        .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, self.px(14.0), 0, self.px(4.0))])
                }
                Line::Hit(at, hit) => {
                    let down = self.px(5.0);
                    Node::stack((Bias::START, Bias::START), vec![self.marked(hit)]).outside(vec![
                        Modifier::FillMaxWidth,
                        Modifier::Press(Press::new(format!("{HIT}{at}")).caption("Read")),
                        Modifier::Padding(0, down, 0, down),
                    ])
                }
                Line::More => self
                    .act_flush("More", ActionStyle::default(), Press::new(MORE))
                    .outside(vec![Modifier::Padding(0, self.px(12.0), 0, 0)]),
            },
        )
    }

    /// `marked`: a line that was found, each match of it in medium ink, the rest in quiet.
    fn marked(&self, hit: &LibraryHit) -> Node {
        let mut words = self.cut(&hit.line, (Role::Text, true), 3);
        let look = Look { medium: true, colour: Some(self.kit.colors.ink), ..Look::default() };
        // The matches are in the units Kotlin counts letters by.
        let mut byte = vec![0];
        for c in hit.line.chars() {
            let at = byte.last().copied().unwrap_or(0);
            byte.resize(byte.len() + c.len_utf16() - 1, at);
            byte.push(at + c.len_utf8());
        }
        let mut found: Vec<_> =
            hit.ranges.iter().filter_map(|(from, to)| Some(*byte.get(*from)?..*byte.get(*to)?)).collect();
        found.sort_by_key(|of| of.start);
        if let Kind::Text(words) = &mut words.kind {
            words.spans = found.into_iter().map(|of| Span { of, look, ..Span::default() }).collect();
        }
        words
    }
}

/// What a number was computed by, or whose word it is.
fn proof_of(p: &Proven) -> String {
    match p.proofs.first() {
        Some(proof) if proof.tool == PERSON => "the person said".to_string(),
        Some(proof) if !proof.code.is_empty() => proof_words(proof),
        Some(proof) => {
            let units: Vec<u16> = proof.input.encode_utf16().take(80).collect();
            format!("{} {}", proof.tool, String::from_utf16_lossy(&units))
        }
        None if p.status == Status::Estimate => "an estimate".to_string(),
        None => "\u{2014}".to_string(),
    }
}

fn status_words(status: Status) -> &'static str {
    match status {
        Status::Checked => "Checked",
        Status::Stale => "Stale",
        Status::Contradicted => "Contradicted",
        Status::Estimate => "Estimate",
        Status::Quoted => "Quoted",
    }
}

impl World {
    /// Something in the Library was pressed.
    pub(super) fn pressed_library(&mut self, app: &mut App, w: &mut Worlds, drawn: &Drawn<'_>, name: &str) {
        let of = |prefix: &str| name.strip_prefix(prefix);
        w.desk.touched();
        if let Some(shelf) = of(SHELF).and_then(|i| i.parse().ok()).and_then(|i: usize| Shelf::ENTRIES.get(i)) {
            w.library.shelf = *shelf;
        } else if let Some(doc) = of(DOC).and_then(|path| w.library.catalog.doc(path)).cloned() {
            app.scrolls.remove(PAGE);
            w.library.open(app, &doc, None);
        } else if let Some(hit) = of(HIT).and_then(|i| i.parse().ok()).and_then(|i: usize| w.library.hits.get(i)) {
            let (doc, at) = (hit.doc.clone(), hit.offset);
            app.scrolls.remove(PAGE);
            w.library.open(app, &doc, Some(at));
            self.search_library(app, w, "");
        } else if let Some(at) = of(PART).and_then(|at| at.parse::<usize>().ok()) {
            self.contents = None;
            if let Some(opened) = &w.library.opened {
                let row = parts_of(&opened.sections).iter().position(|row| row.offset >= at).unwrap_or(0);
                self.goes_to = Some(row + 1);
            }
        }
        match name {
            CLEAR => self.search_library(app, w, ""),
            MORE => w.library.more(app),
            BACK => w.library.close(),
            DECK => app.menu = Some(Menu::new("library", drawn.under_choice(DECK), decks(w))),
            EDIT => {
                let path = w.library.opened.as_ref().map(|o| o.doc.path.clone()).unwrap_or_default();
                hands::open_brain(app, path.strip_prefix("ai/").unwrap_or(&path));
            }
            READER => {
                let of = w.library.opened.as_ref().map(|o| o.doc.scope.clone()).unwrap_or_default();
                page::open(app, Some(of.strip_prefix(library_catalog::DECK).unwrap_or(&of)));
            }
            CONTENTS => {
                let open = w.library.opened.as_ref().map(|o| o.doc.path.clone());
                self.contents = if self.contents == open { None } else { open };
            }
            _ => {}
        }
    }

    /// Everything searched for `query`, its line saying so.
    pub(super) fn search_library(&mut self, app: &App, w: &mut Worlds, query: &str) {
        w.library.search(app, query);
        app_field(self, query);
    }

    /// Where a line that was found stands in the document it opened, and what moved over what is in view. Whether anything is
    /// scrolled for it.
    pub(super) fn settles_library(&mut self, app: &mut App, w: &mut Worlds) -> bool {
        let mut moved = false;
        for list in [SHELVES, PAGE, HITS] {
            let by = self.lazy.moved(list);
            if by != 0 {
                *app.scrolls.entry(list.into()).or_insert(0.0) += by as f32;
                moved = true;
            }
        }
        if let (Some(opened), Some(at)) = (&w.library.opened, w.library.jump.take_if(|_| w.library.reading.is_none())) {
            let rows = parts_of(&opened.sections);
            let at = usize::try_from(at).unwrap_or(0);
            if is_words(opened.doc.kind) && !rows.is_empty() {
                self.goes_to = Some(rows.iter().rposition(|row| row.offset <= at).unwrap_or(0) + 1);
            }
        }
        // Its rows are known once it has been laid out.
        if let Some(top) = self.goes_to.and_then(|row| self.lazy.top_of(PAGE, row)) {
            self.goes_to = None;
            app.scrolls.insert(PAGE.into(), top as f32);
            moved = true;
        }
        moved
    }
}

/// The search's line made to say `query`, the keys staying where they are.
fn app_field(page: &mut World, query: &str) {
    if let Some(writing) = page.writing.as_mut().filter(|w| w.name == SEARCH && w.field.text() != query) {
        writing.field = crate::shell::Field::new(query);
    }
}

/// The decks the first shelf may be about: the one it is first, then the rest by their names.
fn decks(w: &Worlds) -> Vec<Row> {
    let lib = &w.library;
    let mut all = lib.decks.clone();
    all.sort_by_cached_key(|(_, name)| kotlin::lowercase(name).encode_utf16().collect::<Vec<_>>());
    let chosen = all.iter().find(|(id, _)| Some(id) == lib.deck.as_ref()).cloned();
    let chosen = chosen.unwrap_or_else(|| (String::new(), "Choose a deck".to_string()));
    let rest = all.into_iter().filter(|deck| *deck != chosen);
    let row = |(i, (id, name)): (usize, (String, String))| {
        let to = Some(id).filter(|id| !id.is_empty());
        let choose = move |app: &mut App| on_worlds(app, |w, _| w.library.deck.clone_from(&to));
        Row::new(i.to_string(), name, choose).chosen(i == 0)
    };
    std::iter::once(chosen.clone()).chain(rest).enumerate().map(row).collect()
}
