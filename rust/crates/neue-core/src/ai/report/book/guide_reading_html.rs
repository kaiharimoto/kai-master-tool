//! `core/ai/report/book/GuideReadingHtml.kt`: the guide as words that reflow, select and search, for a custom home's page:
//! each chapter an article, each title keeping its book id for a deep link.
//!
//! Parity lane: `guide-reading`.

use std::cell::Cell;
use std::fmt::Write as _;
use std::sync::LazyLock;

use super::book_flow::{CardKind, Decks, GLOSSARY, Known, MAX_COPIES, Named, frame_id};
use super::book_kinds::frame_states;
use super::book_marks::BookMarks;
use super::book_notes::{BookNotes, Mark};
use super::book_refs::{BookRefs, TERM, glossary_id};
use super::guide_book::{
    self, Block, BoardSide, Callout, Cells, Chart, Choice, GuideBook, Hands, Lookup, Odds, Section, Stepper, Text,
    Visual, Worked,
};
use super::guide_card_art::{GuideCardArt, Strip};
use super::guide_card_links::GuideCardLinks;
use super::guide_deck_fit::GuideDeckFit;
use super::guide_facts::{self, Asked, WorkStep};
use super::lookups::{self, Cannons, CardStats};
use super::pen::{clean, whole};
use super::svg_ink::{Href, attr, esc};
use super::{book_charts, book_glossary, book_math, book_visuals, guide_methodology_html};
use crate::ai::report::reader_guide::{self, Line, Side};

use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::Failure;
use crate::ydk::deck_exports::base64;

const DOT: &str = "<span class=\"dot\"> \u{b7} </span>";

static LIST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(-|\d+\.)\s+(.+)", false));
static CUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\*\*([^*\r\n]+:)\*\*(.)", false));
static EMPHASIS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*([^*\n]+)\*\*|\*([^*\n]+)\*", false));
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]\n]+)]]", false));
static SET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bSet\b", false));

/// Repeated references in an imported guide never expand beyond the artwork pack's decoded budget.
const IMAGE_BYTES: usize = 40 * 1024 * 1024;

/// What a guide's words are read with.
#[derive(Clone)]
pub struct Reading<'a> {
    /// The deck.
    pub decks: Decks<'a>,
    /// The person's marks, which only their own copy carries.
    pub notes: &'a BookNotes,
    /// A card's picture, a `data:` address.
    pub art: Href<'a>,
    /// The card back.
    pub back: Option<&'a str>,
    /// Who the names in the words are.
    pub marks: BookMarks<'a>,
    /// What a card is, where it is known; else guessed.
    pub kind: Option<CardKind<'a>>,
    /// The names as links to their cards.
    pub links: Option<&'a GuideCardLinks<'a>>,
    /// A photo of the guide's own by its name.
    pub image: &'a dyn Fn(&str) -> Option<Vec<u8>>,
    /// The deck as the builder shows it.
    pub fit: Option<&'a GuideDeckFit>,
    /// The day it was last changed, in words; nothing for none.
    pub updated: &'a str,
}

impl<'a> Reading<'a> {
    /// Read with no pictures, no deck and nobody known.
    #[must_use]
    pub fn plain(notes: &'a BookNotes) -> Self {
        Self {
            decks: Decks::default(),
            notes,
            art: &|_| None,
            back: None,
            marks: BookMarks::NONE,
            kind: None,
            links: None,
            image: &|_| None,
            fit: None,
            updated: "",
        }
    }
}

/// `GuideReadingHtml.render(book, …)`: the chapters it is given, whole.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn render(book: &GuideBook, with: &Reading) -> Result<String, Failure> {
    made(&book.with_ids(), with, None)
}

/// `GuideReadingHtml.line(book, text, marks, links)`: a home's own words as the reading sets a line, names and references
/// read and emphasis kept; with no pictures, whose library is the reading's.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn line(book: &GuideBook, text: &str, with: &Reading) -> Result<String, Failure> {
    let bare = Reading { marks: with.marks, links: with.links, ..Reading::plain(with.notes) };
    made(&book.with_ids(), &bare, Some(text))
}

/// The whole reading, or one line of words as it sets them.
fn made(book: &GuideBook, with: &Reading, line: Option<&str>) -> Result<String, Failure> {
    let known = Known::of(book, with.decks, None, with.marks);
    let stats = |name: &str| with.marks.stats_of(name);
    let guess: CardKind = Known::of(book, Decks::default(), None, with.marks).kind;
    let reader = Reader {
        book,
        refs: BookRefs::new(book, true)?,
        kind: with.kind.clone().unwrap_or(guess),
        known,
        art: GuideCardArt::new(with.art, with.marks, with.back, with.links),
        cannons: Cannons::of(with.decks.extra.unwrap_or_default(), &stats),
        room: Cell::new(IMAGE_BYTES),
        with: with.clone(),
        aloud: false,
    };
    Ok(line.map_or_else(|| reader.render(), |text| reader.inline(text, false)))
}

pub(super) struct Reader<'a> {
    book: &'a GuideBook,
    refs: BookRefs,
    kind: CardKind<'a>,
    known: Known<'a>,
    art: GuideCardArt<'a>,
    cannons: Cannons,
    /// The photos' bytes left to spend.
    room: Cell<usize>,
    with: Reading<'a>,
    /// Whether it is heard and not seen: a label is parted from its words by more than its weight.
    aloud: bool,
}

fn joined(names: &[String]) -> String {
    names.join(", ")
}

/// A card and its copies, one alone by its name.
fn counted(names: &[(String, i32)]) -> String {
    let one = |(name, n): &(String, i32)| if *n > 1 { format!("{name} \u{d7} {n}") } else { name.clone() };
    names.iter().map(one).collect::<Vec<_>>().join(", ")
}

fn math(text: &str) -> String {
    if kotlin::is_blank(text) {
        return String::new();
    }
    let lines: Vec<String> = kotlin::lines(text).iter().map(|l| esc(&book_math::plain(l))).collect();
    format!("<p>{}</p>", lines.join("<br>"))
}

/// Whether a table's first two columns are short whole numbers, which share a line on the phone.
fn numeric(header: &[String], rows: &[Vec<String>], cols: usize) -> bool {
    let short = |v: &String| kotlin::length(v) <= 3 && kotlin::to_int_or_null(v).is_some();
    cols >= 3
        && !rows.is_empty()
        && header.len() >= 2
        && header[..2].iter().all(|h| kotlin::length(h) <= 16)
        && rows.iter().all(|r| r.len() >= 2 && r[..2].iter().all(short))
}

const PRINTS: Strip = Strip { full: true, down: false, keep_missing: false };

impl<'a> Reader<'a> {
    /// `book` as it is said a block at a time ([`super::guide_aloud`]), what is `known` of its deck worked out already.
    pub(super) fn aloud(book: &'a GuideBook, known: Known<'a>, refs: BookRefs, with: Reading<'a>) -> Self {
        let stats = |name: &str| known.marks.stats_of(name);
        Self {
            book,
            refs,
            kind: with.kind.clone().unwrap_or_else(|| known.kind.clone()),
            art: GuideCardArt::new(with.art, with.marks, with.back, with.links),
            cannons: Cannons::of(with.decks.extra.unwrap_or_default(), &stats),
            room: Cell::new(0),
            known,
            with,
            aloud: true,
        }
    }

    /// A block with the person's marks on it; `ticked` whether what they ticked and answered is said in it.
    pub(super) fn marked(&self, b: &Block, ticked: bool) -> String {
        let mark = self.with.notes.of(&b.id());
        let lit = if mark.is_some_and(|m| m.highlight) { "<p>Highlighted</p>" } else { "" };
        let note = mark.map(|m| self.label("Your note", &m.note)).unwrap_or_default();
        format!("{lit}{}{note}", self.inside(b, mark.filter(|_| ticked)))
    }
}

impl Reader<'_> {
    fn render(&self) -> String {
        let book = self.book;
        let mut out = r#"<div class="cg-reader new b">"#.to_string();
        let mut part = None;
        for (i, chapter) in book.chapters.iter().enumerate() {
            let (n, id) = (i + 1, format!("d-{}", attr(&chapter.id)));
            let _ = write!(out, r#"<article class="cg-chapter" id="chapter-{n}" aria-labelledby="{id}">"#);
            if !kotlin::is_blank(&chapter.part) && part != Some(&chapter.part) {
                let _ = write!(out, r#"<div class="guide-part">{}</div>"#, esc(&chapter.part));
            }
            part = Some(&chapter.part);
            let _ = write!(
                out,
                concat!(
                    r#"<header class="cg-heading"><span class="cg-num" aria-label="Chapter {n}">{n:02}</span>"#,
                    r#"<h2 id="{id}">{title}</h2></header>"#
                ),
                n = n,
                id = id,
                title = self.inline(&chapter.title, false)
            );
            if !kotlin::is_blank(&chapter.summary) {
                let _ = write!(out, r#"<p class="cg-summary">{}</p>"#, self.inline(&chapter.summary, false));
            }
            for section in &chapter.sections {
                out.push_str(&self.section(section));
            }
            out.push_str("</article>");
        }
        let (sources, dated) = (!book.sources.is_empty(), !kotlin::is_blank(self.with.updated));
        if self.refs.has_glossary() || sources || dated || !kotlin::is_blank(&book.methodology) {
            out.push_str(r#"<footer class="cg-back">"#);
            if self.refs.has_glossary() {
                out.push_str(&self.glossary());
            }
            if sources {
                out.push_str(r#"<section class="cg-section"><h3>Sources</h3><div class="cg-block"><ul>"#);
                for source in &book.sources {
                    let _ = write!(out, "<li>{}</li>", self.inline(source, false));
                }
                out.push_str("</ul></div></section>");
            }
            // Under the sources, as on the ordinary page and in print (B1783).
            if dated {
                let day = esc(self.with.updated);
                let _ = write!(
                    out,
                    r#"<section class="cg-section"><div class="cg-block"><p>Updated {day}</p></div></section>"#
                );
            }
            let _ = write!(out, "{}</footer>", guide_methodology_html::section(book, ""));
        }
        out + &self.art.library() + "</div>"
    }

    fn section(&self, section: &Section) -> String {
        let mut out = format!(
            r#"<section class="cg-section"><h3 id="d-{}">{}</h3>"#,
            attr(&section.id),
            self.inline(&section.title, false)
        );
        let (notes, body): (Vec<&Block>, Vec<&Block>) =
            section.blocks.0.iter().partition(|b| matches!(b, Block::Note(_)));
        // One aside can share the height of the prose; a ruling alone needs the whole measure.
        let alone = |b: &&Block| match b {
            Block::Cells(_) => true,
            Block::Text(b) => b.image_name().is_some() || b.representative_name().is_some(),
            _ => false,
        };
        let shares = body.iter().any(|b| matches!(b, Block::Text(_))) && !body.iter().any(alone);
        let margin = body.iter().position(|b| shares && matches!(b, Block::Callout(_)));
        for (i, b) in body.iter().enumerate() {
            out.push_str(&self.block(b, if Some(i) == margin { body.len() - 1 } else { 0 }));
        }
        if let Some(first) = notes.first() {
            let _ = write!(out, r#"<span id="d-{}/notes"></span>"#, attr(&first.id()));
        }
        for b in notes {
            out.push_str(&self.block(b, 0));
        }
        out + "</section>"
    }

    fn glossary(&self) -> String {
        let mut out = format!(r#"<section class="cg-section"><h3 id="d-{GLOSSARY}">Glossary</h3>"#);
        let texts = self.book.blocks().filter_map(|b| match b {
            Block::Text(b) => Some(book_glossary::marked(&b.text)),
            _ => None,
        });
        let words = kotlin::lowercase(&texts.collect::<Vec<_>>().join("\n"));
        let mut entries: Vec<(String, String, String)> = Vec::new();
        let mut add = |name: &str, definition: &str| {
            let slug = guide_book::slug(name);
            if !entries.iter().any(|(s, ..)| *s == slug) {
                entries.push((slug, name.to_string(), definition.to_string()));
            }
        };
        for t in &self.refs.terms {
            add(&t.term, &t.definition);
        }
        for t in book_glossary::TERMS {
            if t.names.iter().any(|n| words.contains(&format!("[[{}]]", kotlin::lowercase(n)))) {
                add(t.names[0], t.definition);
            }
        }
        entries.sort_by(|a, b| kotlin::compare(&kotlin::lowercase(&a.1), &kotlin::lowercase(&b.1)));
        for (slug, name, definition) in &entries {
            let anchor = attr(&glossary_id(slug));
            let _ = write!(
                out,
                r#"<div class="cg-block" id="d-{anchor}"><h4>{}</h4>{}</div>"#,
                esc(name),
                self.prose(definition, false)
            );
        }
        out + "</section>"
    }

    /// The names in `[[…]]`, everything between them through `words`. Neither ever becomes markup.
    fn names(&self, text: &str, words: &dyn Fn(&str) -> String) -> String {
        let chars: Vec<char> = text.chars().collect();
        let part = |from: usize, to: usize| words(&chars[from..to].iter().collect::<String>());
        let (mut out, mut start) = (String::new(), 0);
        for m in NAME.find_all(text) {
            out.push_str(&part(start, m.start));
            let name = m.group(1);
            let unsaid = name.starts_with(TERM) && !name.contains('|');
            let link = if unsaid { None } else { self.refs.link(name).ok().flatten() };
            if let Some((said, to)) = link {
                let _ = write!(out, r##"<a href="#d-{}">{}</a>"##, attr(&to), esc(&said));
            } else if name.starts_with(['#', '^']) {
                out.push_str(&esc(m.value()));
            } else {
                let _ = write!(out, r#"<span class="cg-card">{}</span>"#, self.art.named(name));
            }
            start = m.end;
        }
        out + &part(start, chars.len())
    }

    /// `inline(text, body)`: the first Set of body words takes a card back.
    fn inline(&self, text: &str, body: bool) -> String {
        let unmarked = Cell::new(body && self.known.marks.terms);
        let words = |run: &str| {
            let Some(m) = SET.find(run).filter(|_| unmarked.get()) else { return self.art.words(run) };
            unmarked.set(false);
            let all: Vec<char> = run.chars().collect();
            let part = |all: &[char]| self.art.words(&all.iter().collect::<String>());
            let before = part(&all[..m.start]);
            before + &self.art.set_mark() + &part(&all[m.start..])
        };
        let chars: Vec<char> = text.chars().collect();
        let part = |from: usize, to: usize| self.names(&chars[from..to].iter().collect::<String>(), &words);
        let (mut out, mut start) = (String::new(), 0);
        for m in EMPHASIS.find_all(text) {
            out.push_str(&part(start, m.start));
            let (bold, soft) = (m.group(1), m.group(2));
            let _ = if bold.is_empty() {
                write!(out, "<em>{}</em>", self.names(soft, &words))
            } else {
                write!(out, "<strong>{}</strong>", self.names(bold, &words))
            };
            start = m.end;
        }
        out + &part(start, chars.len())
    }

    /// Consecutive list lines together; a lead-in beside its explanation.
    pub(super) fn prose(&self, text: &str, labels: bool) -> String {
        let mut out = String::new();
        let mut tag = "";
        let mut lines: Vec<String> = Vec::new();
        for line in kotlin::lines(kotlin::trim(text)) {
            if kotlin::is_blank(line) {
                self.flush(&mut out, tag, &mut lines, labels);
                continue;
            }
            let item = LIST.match_entire(line);
            let next = match item.as_ref().map(|m| m.group(1)) {
                None => "p",
                Some("-") => "ul",
                Some(_) => "ol",
            };
            if next != tag {
                self.flush(&mut out, tag, &mut lines, labels);
            }
            tag = next;
            lines.push(item.as_ref().map_or(line, |m| m.group(2)).to_string());
        }
        self.flush(&mut out, tag, &mut lines, labels);
        out
    }

    fn flush(&self, out: &mut String, tag: &str, lines: &mut Vec<String>, labels: bool) {
        if lines.is_empty() {
            return;
        }
        let _ = write!(out, "<{tag}>");
        if tag == "p" {
            let mut words = lines.join("\n");
            let cue = CUE.find(&lines[0]).filter(|_| labels);
            if let Some(cue) = &cue {
                let label = self.names(cue.group(1), &esc);
                let _ = write!(out, r#"<strong class="cue">{label}</strong><span class="explanation">"#);
                // Past the label and its stars, `**…**`.
                words = words.chars().skip(cue.group(1).chars().count() + 4).collect();
            }
            out.push_str(&self.inline(&words, true).replace('\n', "<br>"));
            if cue.is_some() {
                out.push_str("</span>");
            }
        } else {
            for line in lines.iter() {
                let _ = write!(out, "<li>{}</li>", self.inline(line, true));
            }
        }
        let _ = write!(out, "</{tag}>");
        lines.clear();
    }

    fn head(&self, title: &str) -> String {
        if kotlin::is_blank(title) { String::new() } else { format!("<h4>{}</h4>", self.inline(title, false)) }
    }

    fn label(&self, title: &str, text: &str) -> String {
        if kotlin::is_blank(text) {
            return String::new();
        }
        let parted = if self.aloud { ":" } else { "" };
        format!("<p><strong>{}</strong>{parted} {}</p>", esc(title), self.inline(text, false))
    }

    fn text(&self, b: &Text) -> String {
        let mut out = self.head(&b.label);
        if let Some(name) = b.image_name() {
            let bytes = (self.with.image)(name).filter(|b| (1..=self.room.get()).contains(&b.len()));
            if let Some(bytes) = bytes {
                self.room.set(self.room.get() - bytes.len());
                let format = kotlin::lowercase(name.rsplit('.').next().unwrap_or_default());
                let _ = write!(
                    out,
                    r#"<img class="cg-photo" loading="lazy" decoding="async" alt="{}" src="data:image/{};base64,{}">"#,
                    attr(&b.image_alt),
                    if format == "jpg" { "jpeg" } else { &format },
                    base64(&bytes)
                );
            }
        }
        if let Some(name) = b.representative_name() {
            let print = self.art.strip(&[name.to_string()], PRINTS);
            if !print.is_empty() {
                let _ = write!(out, r#"<div class="cg-representative">{print}</div>"#);
            }
        }
        out.push_str(&self.prose(&self.refs.text(b), kotlin::is_blank(&b.label)));
        let links: Vec<_> = b.links.iter().filter(|l| l.safe()).collect();
        if links.is_empty() {
            return out;
        }
        out.push_str(r#"<div class="cg-links">"#);
        for link in links {
            let _ = write!(out, r#"<a href="{}" target="_blank" rel="noopener noreferrer">"#, attr(&link.url));
            if let Some(path) = link.youtube_mark() {
                let _ = write!(
                    out,
                    concat!(
                        r#"<svg class="cg-youtube" aria-hidden="true" focusable="false" viewBox="0 0 24 17" width="16" height="12" "#,
                        r#"fill="currentColor"><path fill-rule="evenodd" d="{}"/></svg>"#
                    ),
                    path
                );
            }
            let _ = write!(out, "{}<span aria-hidden=\"true\"> \u{2192}</span></a>", esc(&link.label));
        }
        out + "</div>"
    }

    fn block(&self, b: &Block, beside: usize) -> String {
        let id = b.id();
        let mark = self.with.notes.of(&id);
        let margin = if beside > 0 { format!(r#" style="--note-rows:{beside}" data-margin"#) } else { String::new() };
        // A later edit can turn a comparison back into a longer list or a wider table.
        let comparison = match b {
            Block::Table(b) if b.comparison && b.header.len() == 2 && b.rows.iter().all(|r| r.len() == 2) => {
                r#" data-comparison="table""#
            }
            Block::CardNotes(b) if b.comparison && b.cards.len() == 2 => r#" data-comparison="cards""#,
            _ => "",
        };
        let mut out = format!(r#"<div class="cg-block" id="d-{}"{margin}{comparison}>"#, attr(&id));
        if mark.is_some_and(|m| m.highlight) {
            out.push_str("<p><strong>Highlighted</strong></p>");
        }
        out.push_str(&self.inside(b, mark));
        if let Some(mark) = mark {
            out.push_str(&self.label("Your note", &mark.note));
        }
        out + "</div>"
    }

    /// The strings joined in the order they are written, which is the order their links are numbered in.
    fn inside(&self, whole: &Block, mark: Option<&Mark>) -> String {
        let prose = |text: &str| self.prose(text, false);
        match whole {
            Block::Text(b) => self.text(b),
            Block::Callout(b) => self.callout(b),
            Block::Table(b) => self.table(&b.header, &b.rows, Some(b)),
            Block::CardNotes(b) => {
                let mut out = r#"<dl class="cg-cards">"#.to_string();
                for c in &b.cards {
                    let copies = if c.copies > 0 { format!(" \u{d7} {}", c.copies) } else { String::new() };
                    let _ = write!(
                        out,
                        "<div><dt>{}{copies}</dt><dd>{}</dd></div>",
                        self.art.entry(&c.card),
                        prose(&c.note)
                    );
                }
                out + "</dl>"
            }
            Block::Checklist(b) => self.checklist(&b.title, &b.items, mark),
            Block::Objectives(b) => {
                let title = if kotlin::is_blank(&b.title) { "You should now be able to" } else { &b.title };
                self.checklist(title, &b.items, mark)
            }
            Block::Odds(b) => self.odds(b),
            Block::Line(b) => {
                let shown = b.frames || !b.line.end_board.is_empty() || !b.line.end_set.is_empty();
                self.line(&b.line, shown)
            }
            Block::Lanes(b) => self.line(&b.line, false),
            Block::Lesson(b) => {
                let mut out = String::new();
                if !kotlin::is_blank(&b.card) {
                    let _ = write!(out, "<h4>{}</h4>", self.art.entry(&b.card));
                }
                out + &prose(&b.maxim) + &prose(&format!("{} {}", b.number, b.label))
            }
            Block::Cells(b) => self.deck_list(b),
            Block::Engine(b) => {
                let rows: Vec<Vec<String>> =
                    b.edges.iter().map(|e| vec![e.from.clone(), e.verb.clone(), e.to.clone()]).collect();
                self.table(&["From", "Action", "To"].map(ToString::to_string), &rows, None)
            }
            Block::Board(b) => {
                self.card_row("Face up", &b.up, false) + &self.card_row("Set", &b.down, true) + &prose(&b.caption)
            }
            Block::Ledger(b) => self.matchup(&b.side),
            Block::Hands(b) => self.hands(b, mark),
            Block::Chart(b) => self.chart(b),
            Block::Formula(b) => {
                let number = self.refs.equations.get(&b.id).map_or("", String::as_str);
                self.head(number) + &math(&b.math) + &prose(&b.words)
            }
            Block::Worked(b) => self.worked(b),
            Block::Matrix(b) => {
                let header: Vec<String> = std::iter::once(&b.rows.label).chain(&b.cols.heads).cloned().collect();
                let row = |i: usize| -> Vec<String> {
                    let head = b.rows.heads.get(i).cloned().unwrap_or_default();
                    std::iter::once(head).chain(b.cells.get(i).cloned().unwrap_or_default()).collect()
                };
                let rows: Vec<Vec<String>> = (0..b.rows.heads.len().max(b.cells.len())).map(row).collect();
                self.head(&b.title) + &prose(&b.cols.label) + &self.table(&header, &rows, None)
            }
            Block::Lookup(b) => self.lookup(b),
            Block::Stepper(b) => self.stepper(b),
            Block::Claim(b) => {
                self.head(&b.kind_label())
                    + &prose(&b.claim)
                    + &self.label("How", &b.mechanism)
                    + &self.label("Evidence", &b.evidence)
                    + &self.label("What follows", &b.consequence)
            }
            Block::Choice(b) => self.choice(b),
            Block::Abstract(b) => self.head("In this chapter") + &prose(&b.text),
            Block::Term(b) => self.head(&b.term) + &prose(&b.definition),
            Block::Caption(b) => self.head(self.refs.captions.get(&b.id).map_or("", String::as_str)) + &prose(&b.text),
            Block::Note(b) => {
                let number = self.refs.notes.get(&b.id).map(ToString::to_string).unwrap_or_default();
                let number = if self.aloud { format!("Note {number}") } else { number };
                self.head(&number) + &prose(&b.text) + &self.label("Source", &b.source)
            }
            Block::Visual(b) => self.visual(b),
            Block::Unknown(_) => "<p>This block requires a newer reader.</p>".to_string(),
        }
    }

    fn callout(&self, b: &Callout) -> String {
        let (kind, carded) = (b.kind_label(), !kotlin::is_blank(&b.card));
        let mut out = r#"<aside class="cg-callout">"#.to_string();
        if !kotlin::is_blank(&kind) || carded {
            let mut title = self.art.tile(&b.card) + &esc(&kind);
            if carded {
                let dot = if kotlin::is_blank(&kind) { "" } else { DOT };
                let _ = write!(title, r#"{dot}<span class="subject">{}</span>"#, esc(&b.card));
            }
            let _ = write!(out, "<h4>{}</h4>", self.art.mention(&b.card, &title));
        }
        let _ = write!(out, r#"<div class="cg-callout-copy">{}</div></aside>"#, self.prose(&b.text, false));
        out
    }

    fn odds(&self, b: &Odds) -> String {
        let mut out = self.head(&b.title) + r#"<dl class="cg-odds">"#;
        for r in &b.rows {
            let n = self.group(&r.role, &r.cards).count;
            let chance = guide_facts::percent(guide_facts::odds(n, self.known.facts.deck_size, b.hand));
            let label = self.inline(&r.label, false);
            let icons = self.art.strip(&r.cards, Strip { full: false, ..PRINTS });
            let _ = write!(out, "<div><dt>{label}{icons}</dt><dd>{chance}</dd></div>");
        }
        out + "</dl>"
    }

    fn matchup(&self, side: &Side) -> String {
        let counts = |cards: &[String]| counted(&guide_facts::counted(cards));
        self.head(&self.known.marks.titled(&side.matchup))
            + &self.label("Their key card", &side.their_choke)
            + &self.label("Plan", &side.plan)
            + &self.label("In", &counts(&side.side_in))
            + &self.label("Out", &counts(&side.side_out))
            + &self.prose(&side.why, false)
    }

    fn hands(&self, b: &Hands, mark: Option<&Mark>) -> String {
        let written = b.hands.iter().map(|h| (h.cards.clone(), h.verdict.clone(), h.answer.clone()));
        let mut hands: Vec<(Vec<String>, String, String)> = written.collect();
        if hands.is_empty() {
            let dealt = self.known.facts.hands.iter();
            let one = |h: &guide_facts::SampleHand| {
                (h.cards.clone(), h.verdict.label().to_string(), h.starter.clone().unwrap_or_default())
            };
            hands = dealt.map(one).collect();
        }
        let mut out = "<ol>".to_string();
        for (i, (cards, verdict, answer)) in hands.iter().enumerate() {
            let words = self.inline(&joined(cards), false);
            let _ = write!(out, "<li>{words}{}", self.art.strip(cards, PRINTS));
            if !kotlin::is_blank(verdict) || !kotlin::is_blank(answer) {
                let verdict = self.prose(verdict, false);
                let _ =
                    write!(out, "<details><summary>Answer</summary>{verdict}{}</details>", self.prose(answer, false));
            }
            if let Some(got) = mark.and_then(|m| m.graded(whole(i))) {
                out.push_str(if got { "Got it" } else { "Missed it" });
            }
            out.push_str("</li>");
        }
        out + "</ol>"
    }

    fn checklist(&self, title: &str, items: &[String], mark: Option<&Mark>) -> String {
        let mut out = self.head(title) + r#"<ul class="cg-checklist">"#;
        for (i, text) in items.iter().enumerate() {
            let done = mark.is_some_and(|m| m.ticks.contains(&whole(i)));
            let done = if done { "<strong>Done</strong> " } else { "" };
            let _ = write!(out, "<li>{done}{}</li>", self.inline(text, false));
        }
        out + "</ul>"
    }

    fn line(&self, line: &Line, shown: bool) -> String {
        let mut out = self.head(&line.name) + &self.prose(&line.note, false) + r#"<ol class="cg-steps">"#;
        for s in &line.steps {
            let _ = write!(out, "<li><strong>{}</strong>", self.art.named(&s.card));
            if !kotlin::is_blank(&s.phase) {
                let _ = write!(out, r#"{DOT}<span class="phase">{}</span>"#, self.inline(&s.phase, false));
            }
            out.push_str(&self.prose(&s.action, false));
            if !s.stopped_by.is_empty() {
                let names: Vec<String> = s.stopped_by.iter().map(|c| self.art.named(c)).collect();
                let parted = if self.aloud { ":" } else { "" };
                let _ = write!(out, "<p><strong>Stopped by</strong>{parted} {}</p>", names.join(", "));
            }
            let _ = write!(out, "{}</li>", self.prose(&s.if_stopped, false));
        }
        out.push_str("</ol>");
        out.push_str(&self.label("End board", &joined(&line.end_board)));
        out.push_str(&self.label("Set", &joined(&line.end_set)));
        if let Some(board) = frame_states(line, &*self.kind).last().filter(|_| shown) {
            out.push_str(&self.art.strip(&board.up, PRINTS));
            out.push_str(&self.art.strip(&board.down, Strip { down: true, ..PRINTS }));
        }
        out
    }

    fn table(&self, header: &[String], rows: &[Vec<String>], block: Option<&guide_book::Table>) -> String {
        let cols = header.len().max(rows.iter().map(Vec::len).max().unwrap_or(0));
        if cols == 0 {
            return String::new();
        }
        let cell = |row: &[String], i: usize| row.get(i).cloned().unwrap_or_default();
        let mut out = format!(
            r#"<div class="cg-table-wrap{}" tabindex="0" role="region" aria-label="{}"><table><thead><tr>"#,
            if numeric(header, rows, cols) { " numeric" } else { "" },
            attr(&clean(&header.join(" \u{b7} ")))
        );
        let heads: Vec<String> = (0..cols).map(|i| cell(header, i)).collect();
        for h in &heads {
            let _ = write!(out, r#"<th scope="col">{}</th>"#, self.inline(h, false));
        }
        out.push_str("</tr></thead><tbody>");
        let pictured = block.filter(|b| cols >= 3 && !b.mobile_cards.0.is_empty());
        for row in rows {
            let cards = pictured.map(|b| self.art.strip(&b.cards_for(row), PRINTS)).unwrap_or_default();
            out.push_str("<tr>");
            for (i, h) in heads.iter().enumerate() {
                let label = attr(&clean(h));
                let _ = write!(out, r#"<td data-label="{label}">{}"#, self.inline(&cell(row, i), false));
                if i == 0 && !cards.is_empty() {
                    let _ = write!(out, r#"<span class="cg-table-art">{cards}</span>"#);
                }
                out.push_str("</td>");
            }
            out.push_str("</tr>");
        }
        out + "</tbody></table></div>"
    }

    /// The deck, in the builder's own pieces where they are known. A card still reads by name with no picture.
    fn deck_list(&self, b: &Cells) -> String {
        const DECK: Strip = Strip { keep_missing: true, ..PRINTS };
        let Decks { main, extra, side } = self.with.decks;
        let rows = guide_facts::deck_rows(b, self.book, &*self.known.copies, extra, side, main);
        let mut out = String::new();
        if b.overview && !rows.is_empty() {
            out.push_str(r#"<div class="cg-deck-overview" role="group" aria-label="Full deck">"#);
            for (label, cards) in guide_facts::guide_overview_bands(&rows, extra, side) {
                let main_deck = label == "Main Deck";
                let columns = if main_deck { guide_facts::guide_overview_columns(whole(cards.len())) } else { 15 };
                let zone = match label.as_str() {
                    "Main Deck" => main,
                    "Extra Deck" => extra,
                    _ => side,
                };
                let same = |zone: &&[String]| {
                    let sorted = |cards: &[String]| {
                        let mut all = cards.to_vec();
                        all.sort();
                        all
                    };
                    sorted(zone) == sorted(&cards)
                };
                let others = [extra, side].iter().filter(|z| z.is_some_and(|c| !c.is_empty())).count();
                let fitted = zone
                    .filter(same)
                    .and_then(|zone| self.with.fit.and_then(|f| f.html(zone, main_deck, whole(others), &self.art)));
                let _ = write!(
                    out,
                    r#"<div role="group" aria-label="{} ({})" style="--columns:{columns}">{}</div>"#,
                    attr(&label),
                    cards.len(),
                    fitted.unwrap_or_else(|| self.art.strip(&cards, DECK))
                );
            }
            out.push_str("</div>");
        }
        for (role, names) in &rows {
            let n = whole(names.len());
            let packed = if guide_facts::has_guide_layout(b) {
                let (wide, narrow) =
                    (guide_facts::guide_group_columns(n, false), guide_facts::guide_group_columns(n, true));
                format!(r#" data-packed style="--columns:{wide};--compact:{narrow}""#)
            } else {
                String::new()
            };
            let title = self.inline(role, false);
            let _ = write!(
                out,
                r#"<div class="cg-deck-row"{packed}><h4>{title}<span>{n}</span></h4>{}"#,
                self.art.strip(names, DECK)
            );
            let caption = guide_facts::caption(b, role);
            if !caption.is_empty() {
                let _ = write!(out, r#"<p class="cg-deck-caption">{}</p>"#, self.inline(&caption, true));
            }
            out.push_str("</div>");
        }
        out
    }

    fn card_row(&self, title: &str, names: &[String], down: bool) -> String {
        if names.is_empty() {
            return String::new();
        }
        self.label(title, &joined(names)) + &self.art.strip(names, Strip { down, ..PRINTS })
    }

    fn limit(&self, name: &str) -> i32 {
        self.known.marks.stats_of(name).map_or(MAX_COPIES, |s| s.limit).clamp(0, MAX_COPIES)
    }

    /// How many cards a role or a list of cards is, a card once whatever its case.
    fn group(&self, role: &str, cards: &[String]) -> Named {
        if !kotlin::is_blank(role) {
            let known = self.known.facts.roles.iter().find(|r| kotlin::equals_ignore_case(&r.name, role));
            let low = kotlin::lowercase(kotlin::trim(role));
            let many = if low.ends_with('s') { low } else { format!("{low} cards") };
            return Named {
                count: known.map_or(0, |r| r.count),
                one: guide_facts::singular(&many),
                of: format!("of the {many}"),
                many,
            };
        }
        let mut names: Vec<String> = Vec::new();
        for card in cards {
            if !names.iter().any(|n| kotlin::lowercase(n) == kotlin::lowercase(card)) {
                names.push(card.clone());
            }
        }
        let one = names.join(" or ");
        let count = names.iter().map(|n| (self.known.copies)(n)).sum();
        Named { count, many: names.join(" and "), one: one.clone(), of: one }
    }

    fn choice(&self, b: &Choice) -> String {
        let n = if b.copies > 0 { b.copies } else { (self.known.copies)(&b.card) };
        let copies = if n > 0 { format!(" \u{d7} {n}") } else { String::new() };
        let mut out = format!("<h4>{}{copies}</h4>", self.art.entry(&b.card));
        out.push_str(&self.prose(&b.why, false));
        out.push_str(&self.label("Copies", &b.count));
        let deck = self.known.facts.deck_size;
        if n > 0 && deck >= 5 {
            let most = self.limit(&b.card);
            let five = guide_facts::sensitivity(n, deck, 5).into_iter().filter(|(k, _)| (1..=most).contains(k));
            let rows: Vec<Vec<String>> = five.map(|(k, c)| vec![k.to_string(), guide_facts::percent(c.p())]).collect();
            if !rows.is_empty() {
                let header = ["Copies", "At least one in five cards"].map(ToString::to_string);
                out.push_str(&self.table(&header, &rows, None));
            }
        }
        out + &self.label("Considered", &joined(&b.instead))
    }

    /// The fixed page's chart as a table of its values.
    fn chart(&self, b: &Chart) -> String {
        let (named, deck) = (self.group(&b.role, &b.cards), self.known.facts.deck_size);
        let most = if kotlin::is_blank(&b.role) {
            reader_guide::distinct(b.cards.clone()).iter().map(|c| self.limit(c)).sum()
        } else {
            deck
        };
        let Some(m) = book_charts::model(b, deck, named.count, &named.of, most) else {
            return self.head(&b.title) + &self.prose("No chart data is available for this deck.", false);
        };
        let name = |s: &book_charts::Series| {
            if kotlin::is_blank(&s.name) { "Share".to_string() } else { s.name.clone() }
        };
        let header: Vec<String> = std::iter::once(m.x_name.clone()).chain(m.series.iter().map(name)).collect();
        let row = |(i, category): (usize, &String)| {
            let key = if m.marked == Some(i) { format!("{category} \u{b7} {}", m.mark_word) } else { category.clone() };
            let value = |s: &book_charts::Series| {
                let at = |all: &[Option<f64>]| all.get(i).copied().flatten().map(guide_facts::percent);
                let v = at(&s.values).unwrap_or_default();
                match (at(&s.low), at(&s.high)) {
                    (Some(low), Some(high)) => format!("{v} ({low}\u{2013}{high})"),
                    _ => v,
                }
            };
            std::iter::once(key).chain(m.series.iter().map(value)).collect()
        };
        let rows: Vec<Vec<String>> = m.categories.iter().enumerate().map(row).collect();
        self.head(&m.title) + &self.table(&header, &rows, None) + &self.prose(&m.proof, false)
    }

    fn worked(&self, b: &Worked) -> String {
        let computes = !kotlin::is_blank(&b.compute);
        let mut out = self.head(if kotlin::is_blank(&b.title) { "Worked example" } else { &b.title });
        let calculation = if computes {
            let (a, o) = (self.group(&b.role, &b.cards), self.group(&b.other, &b.other_cards));
            let asked = Asked {
                name: &a.many,
                copies: a.count,
                deck: self.known.facts.deck_size,
                hand: b.hand,
                k: b.k,
                other: o.count,
                other_name: &o.many,
                one: Some(&a.one),
            };
            guide_facts::worked(&b.compute, &asked)
        } else {
            None
        };
        let (steps, value, words) = calculation.map_or_else(
            || {
                let steps = b.steps.iter().map(|s| WorkStep { math: s.math.clone(), words: s.words.clone() });
                let result = b.result.clone();
                let (value, words) = result.map(|r| (r.value, r.words)).unwrap_or_default();
                (steps.collect(), value, words)
            },
            |c| (c.steps, c.value, c.words),
        );
        if !steps.is_empty() {
            out.push_str("<ol>");
            for s in &steps {
                let _ = write!(out, "<li>{}{}</li>", math(&s.math), self.prose(&s.words, false));
            }
            out.push_str("</ol>");
        } else if computes {
            out.push_str(&self.prose("This deck has no result for the requested calculation.", false));
        }
        if !kotlin::is_blank(&value) || !kotlin::is_blank(&words) {
            let value = self.inline(&value, false);
            let _ = write!(out, "<p><strong>{value}</strong> {}</p>", self.inline(&words, false));
        }
        out
    }

    fn lookup(&self, b: &Lookup) -> String {
        let stats = |name: &str| -> Option<CardStats> { self.known.marks.stats_of(name) };
        let mut out = self.head(&b.title);
        if b.of == lookups::SMALL_WORLD {
            return out + &self.small_world(b, &stats);
        }
        let extra = self.with.decks.extra;
        let Some(t) = lookups::of(&b.of, extra.unwrap_or_default(), &stats, b.from, b.to) else {
            let why = if extra.is_none() {
                "Open the guide with its Extra Deck to see the table."
            } else {
                "This deck has no applicable rows."
            };
            return out + &self.prose(why, false);
        };
        out.push_str(&self.prose(&t.cols_label, false));
        let cell = |c: &lookups::Cell| {
            let said = [&c.main, &c.under].into_iter().filter(|v| !kotlin::is_blank(v));
            said.cloned().collect::<Vec<_>>().join(" \u{b7} ")
        };
        let row = |(head, cells): (&String, &Vec<lookups::Cell>)| {
            let mut cells: Vec<String> = cells.iter().map(cell).collect();
            if cells.iter().all(|c| kotlin::is_blank(c)) {
                cells = vec![t.none.clone()];
            }
            std::iter::once(head.clone()).chain(cells).collect()
        };
        let rows: Vec<Vec<String>> = t.row_heads.iter().zip(&t.cells).map(row).collect();
        let header: Vec<String> = std::iter::once(&t.rows_label).chain(&t.col_heads).cloned().collect();
        out.push_str(&self.table(&header, &rows, None));
        out.push_str(&self.prose(&t.note, false));
        for k in &t.key {
            out.push_str(&self.label(&k.head, &counted(&k.cards)));
        }
        out
    }

    fn small_world(&self, b: &Lookup, stats: &dyn Fn(&str) -> Option<CardStats>) -> String {
        let roles = || self.book.roles.iter().flat_map(|r| r.cards.iter().map(|c| c.card.clone())).collect();
        let main: Vec<String> = self.with.decks.main.map_or_else(roles, <[String]>::to_vec);
        if main.iter().all(|c| stats(c).is_none()) {
            return self.prose("Open the guide with its main deck to see the routes.", false);
        }
        let mut out = String::new();
        for (target, routes) in lookups::small_world(&main, stats, &b.cards) {
            out.push_str(&self.label("To find", &target));
            if routes.is_empty() {
                out.push_str(&self.prose("No card in this deck reaches it.", false));
            } else {
                let rows: Vec<Vec<String>> = routes.into_iter().map(|r| vec![r.reveal, r.bridge]).collect();
                out.push_str(&self.table(&["Reveal", "Bridge"].map(ToString::to_string), &rows, None));
            }
        }
        out
    }

    fn side(&self, who: &str, side: Option<&BoardSide>) -> String {
        let Some(side) = side else { return String::new() };
        let all = |cards: &[String]| {
            let said = joined(cards);
            if kotlin::is_blank(&said) { "None".to_string() } else { said }
        };
        self.label(&format!("{who} hand"), &side.hand.to_string())
            + &self.label(&format!("{who} monsters"), &all(&side.monsters))
            + &self.label(&format!("{who} spells and traps"), &all(&side.spells))
    }

    fn stepper(&self, b: &Stepper) -> String {
        let stats = |name: &str| self.known.marks.stats_of(name);
        let mut out = self.head(&b.title);
        let walked = b.position.as_ref().filter(|_| b.of == lookups::CANNONS);
        let walked = walked.and_then(|p| lookups::cannons_frames(&self.cannons, p, &b.target, &stats, &b.equation));
        let frames = walked.unwrap_or_else(|| b.frames.clone());
        if frames.is_empty() {
            out.push_str(&self.side("Their", b.position.as_ref().map(|p| &p.them)));
            out.push_str(&self.side("Your", b.position.as_ref().map(|p| &p.you)));
            out.push_str(&self.label("Target", &b.target));
            return out + &self.prose("No steps are available for this position.", false);
        }
        out.push_str("<ol>");
        for (i, frame) in frames.iter().enumerate() {
            let id = frame_id(b, i);
            if i == 0 {
                out.push_str("<li>");
            } else {
                let _ = write!(out, r#"<li id="d-{}">"#, attr(&id));
            }
            out.push_str(&self.prose(&frame.words, false));
            out.push_str(&math(&frame.math));
            out.push_str(&self.side("Their", frame.them.as_ref()));
            out.push_str(&self.side("Your", frame.you.as_ref()));
            out.push_str(&self.card_row("Cards", &frame.cards, false));
            out.push_str(&self.label("New", &joined(&frame.lit)));
            if let Some(mark) = self.with.notes.of(&id).filter(|_| i > 0) {
                if mark.highlight {
                    out.push_str("<p><strong>Highlighted</strong></p>");
                }
                out.push_str(&self.label("Your note", &mark.note));
            }
            out.push_str("</li>");
        }
        out + "</ol>"
    }

    fn visual(&self, b: &Visual) -> String {
        if b.of != book_visuals::CANNONS {
            return self.prose("This illustration requires a newer reader.", false);
        }
        let mut rows: Vec<Vec<String>> = Vec::new();
        for target in book_visuals::targets(&self.cannons, &b.targets) {
            for s in book_visuals::paid(&self.cannons, target) {
                rows.push([s.n, target, s.rank, s.level].map(|n| n.to_string()).to_vec());
            }
        }
        if rows.is_empty() {
            return self.prose("No valid pairs are available for this Extra Deck.", false);
        }
        let header = ["Total", "Their monster", "Xyz Rank", "Fusion Level"].map(ToString::to_string);
        self.table(&header, &rows, None)
    }
}
