//! `core/ai/report/book/BookHtml.kt`: a book as one HTML page, laid out on the phone's grid, the desk's and the wide
//! desk's, every piece [`BookFlow`]'s drawing written as SVG. One file, each picture once, offline.
//!
//! Its style and its script are the Kotlin's, in `book_html.css` and `book_html.js`: the style's `[[NAME]]` are the grids'
//! numbers, put in here.
//!
//! Parity lane: `guide-export`.

use std::fmt::Write as _;

use super::book_flow::{self, BookFlow, CardKind, Decks, Gap, Item, Known, Piece, Scroll, noted};
use super::book_grid::{self, BookGrid, LINE};
use super::book_marks::BookMarks;
use super::book_notes::BookNotes;
use super::book_pdf;
use super::book_visuals;
use super::guide_book::{self, Chapter, GuideBook};
use super::guide_card_links::GuideCardLinks;
use super::guide_methodology_html;
use super::ink::Weight;
use super::pen::{Faces, clean, two, whole};
use super::svg_ink::{self, FALLBACK, FAMILY, Href, Writer, attr, esc, n, share};
use crate::kotlin;
use crate::kotlinx::Failure;
use crate::ydk::deck_exports::base64;

/// `BookHtml.DESK_FROM`: the window width from which the desk's layout shows.
pub const DESK_FROM: i32 = 800;
/// `BookHtml.RAIL_FROM`: and from which the rail stands beside it.
pub const RAIL_FROM: i32 = 1232;
/// `BookHtml.WIDE_FROM`: the wide desk's.
pub const WIDE_FROM: i32 = 1600;
const WIDE_RAIL: i32 = 256;
const WIDE_GAP: i32 = 64;
/// `BookHtml.CONTENTS`: the word that opens the contents.
pub const CONTENTS: &str = "Contents";
/// `BookHtml.DESK_ID`: what a desk layout's id starts with, the phone's being the book's own.
pub const DESK_ID: &str = "d-";
/// `BookHtml.WIDE_ID`.
pub const WIDE_ID: &str = "w-";

/// One layout of the page: its class, its grid and its scroll, the prefix its ids carry, and whether a rail stands by it.
struct Lay {
    name: &'static str,
    grid: BookGrid,
    scroll: Scroll,
    pre: &'static str,
    rail: bool,
}

const LAYS: [Lay; 3] = [
    Lay { name: "phone", grid: book_grid::PHONE, scroll: Scroll::PHONE, pre: "", rail: false },
    Lay { name: "desk", grid: book_grid::DESK, scroll: Scroll::DESK, pre: DESK_ID, rail: true },
    Lay { name: "wide", grid: book_grid::DESK, scroll: Scroll::WIDE, pre: WIDE_ID, rail: true },
];

/// A family's files by weight, embedded so the words set as they were measured.
pub type Fonts<'a> = &'a [(Weight, &'a [u8])];

/// What a page is written with, beside its book.
#[derive(Clone)]
pub struct Page<'a> {
    /// The book's family.
    pub fonts: Fonts<'a>,
    /// The faces for what the family lacks, embedded only when the page needs one.
    pub fallback: Fonts<'a>,
    /// The family as it measures.
    pub faces: &'a Faces,
    /// A card's picture, a `data:` address or a link.
    pub art: Href<'a>,
    /// The cover's larger one.
    pub hero: Href<'a>,
    /// The card back.
    pub back: Option<&'a str>,
    /// The day it was updated, in words.
    pub updated: &'a str,
    /// The deck it is drawn for.
    pub decks: Decks<'a>,
    /// What a card is, where it is known.
    pub kind: Option<CardKind<'a>>,
    /// The person's marks, which only their own copy carries.
    pub notes: &'a BookNotes,
    /// Who the names in the words are.
    pub marks: BookMarks<'a>,
    /// The names as links to their cards.
    pub links: Option<&'a GuideCardLinks<'a>>,
    /// The style of what a link opens.
    pub card_css: &'a str,
    /// And its script.
    pub card_js: &'a str,
}

impl<'a> Page<'a> {
    /// A page with no pictures, no deck and nobody known.
    #[must_use]
    pub fn plain(faces: &'a Faces, notes: &'a BookNotes) -> Self {
        Self {
            fonts: &[],
            fallback: &[],
            faces,
            art: &|_| None,
            hero: &|_| None,
            back: None,
            updated: "",
            decks: Decks::default(),
            kind: None,
            notes,
            marks: BookMarks::NONE,
            links: None,
            card_css: "",
            card_js: "",
        }
    }
}

/// `BookHtml.render(book, …)`: the page, of the chapters `kept` keeps ([`guide_book::kept`] for one to share).
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn render(book: &GuideBook, page: &Page, kept: &dyn Fn(&Chapter) -> bool) -> Result<String, Failure> {
    let book = &guide_book::for_export(book, kept);
    let svg = Writer::new(page.faces, page.art, page.hero, page.back, page.links);
    let mut body = String::new();
    for lay in &LAYS {
        let known = Known::of(book, page.decks, page.kind.clone(), page.marks);
        let flow = BookFlow::new(page.faces, book, known, lay.grid, false, Some(lay.scroll))?;
        let _ = write!(body, r#"<div class="lay {}"><div class="page">"#, lay.name);
        if lay.rail {
            let _ = write!(body, r#"<nav class="rail" aria-label="Contents">{}</nav>"#, list(book, lay.pre));
        }
        body.push_str("<main>");
        let toc = format!("toc-{}", lay.name);
        let mut scroll =
            Scrolling { out: &mut body, flow: &flow, svg: &svg, notes: page.notes, lay, toc: &toc, line: 1 };
        scroll.whole(page.updated);
        body.push_str(&guide_methodology_html::section(book, lay.pre));
        body.push_str("</main></div>");
        // The contents over the page, opened from the head's chapter name.
        if !book.chapters.is_empty() {
            let _ = write!(
                body,
                concat!(
                    r#"<div class="toc" id="{}" role="dialog" aria-label="Contents" hidden><div class="page">"#,
                    r#"<p class="lab"><span>{}</span><button type="button" class="x">Close</button></p>{}</div></div>"#
                ),
                toc,
                CONTENTS,
                list(book, lay.pre)
            );
        }
        body.push_str("</div>");
    }
    let mut out = concat!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8">"#,
        r#"<meta name="viewport" content="width=device-width, initial-scale=1">"#,
        r#"<meta name="generator" content="Neue Master Tool"><title>"#
    )
    .to_string();
    let _ = write!(out, "{} \u{b7} a guide</title><style>", esc(&book.title));
    faces(&mut out, FAMILY, page.fonts);
    if svg.fell_back() {
        faces(&mut out, FALLBACK, page.fallback);
    }
    let _ = write!(
        out,
        "{}{}</style></head><body>{body}<script>{SCRIPT}</script>",
        style(),
        page.card_css,
        SCRIPT = SCRIPT.trim_end_matches('\n')
    );
    // Every card's picture, once: the drawings of every layout use it.
    out.push_str(&svg.library());
    if page.links.is_some() {
        let _ = write!(out, "<script>{}</script>", page.card_js);
    }
    out.push_str("</body></html>");
    Ok(out)
}

/// The family's Regular and Medium; another weight handed in is left out.
fn faces(out: &mut String, family: &str, fonts: Fonts) {
    for (w, bytes) in fonts.iter().filter(|(w, _)| matches!(w, Weight::Regular | Weight::Medium)) {
        let _ = write!(
            out,
            "@font-face{{font-family:{family};font-weight:{};src:url(data:font/ttf;base64,{}) format(\"truetype\")}}",
            svg_ink::weight(*w),
            base64(bytes)
        );
    }
}

/// The contents as words a reader can jump from: each chapter its number and title, its sections under it.
fn list(book: &GuideBook, pre: &str) -> String {
    let mut out = r#"<ol class="lst">"#.to_string();
    let mut part = None;
    for (i, c) in book.chapters.iter().enumerate() {
        out.push_str("<li>");
        if !kotlin::is_blank(&c.part) && part != Some(&c.part) {
            let _ = write!(out, r#"<div class="guide-part">{}</div>"#, esc(&c.part));
        }
        part = Some(&c.part);
        let _ = write!(
            out,
            r##"<a href="#{}"><span class="n">{}</span><span class="t">{}</span></a>"##,
            attr(&format!("{pre}{}", c.id)),
            two(whole(i) + 1),
            esc(&clean(&c.title))
        );
        if !c.sections.is_empty() {
            out.push_str("<ol>");
            for s in &c.sections {
                let to = attr(&format!("{pre}{}", s.id));
                let _ = write!(out, r##"<li><a href="#{to}">{}</a></li>"##, esc(&clean(&s.title)));
            }
            out.push_str("</ol>");
        }
        out.push_str("</li>");
    }
    out + "</ol>" + &guide_methodology_html::link(book, pre)
}

/// The scroll being written: each item's pieces as figures, spaced by whole lines from the section's start.
struct Scrolling<'s, 'a> {
    out: &'s mut String,
    flow: &'s BookFlow<'a>,
    svg: &'s Writer<'s>,
    notes: &'s BookNotes,
    lay: &'s Lay,
    toc: &'s str,
    /// The first free line since the section began, from 1.
    line: i32,
}

/// How a piece is put down: the lines before it, its id, and whether it lies across the wide desk.
#[derive(Clone, Copy, Default)]
struct At<'i> {
    before: i32,
    id: Option<&'i str>,
    wide: bool,
}

fn known_as(i: &Item, k: usize) -> Option<String> {
    (k == 0 && !kotlin::is_blank(&i.id)).then(|| i.id.clone())
}

impl Scrolling<'_, '_> {
    fn id(&self, id: &str) -> String {
        attr(&format!("{}{id}", self.lay.pre))
    }

    fn whole(&mut self, updated: &str) {
        let flow = self.flow;
        self.cover();
        for (ci, c) in flow.book.chapters.iter().enumerate() {
            self.chapter(ci, c);
        }
        // The glossary at the back, where the contents' last line goes.
        let glossary = flow.glossary();
        if !glossary.is_empty() {
            let id = self.id(book_flow::GLOSSARY);
            let _ = write!(self.out, r#"<section class="back" id="{id}">"#);
            self.line = 1;
            for item in &glossary {
                self.item(item);
            }
            self.out.push_str("</section>");
        }
        if flow.book.sources.is_empty() && kotlin::is_blank(updated) {
            return;
        }
        self.out.push_str("<footer>");
        self.line = 1;
        // A guide with none has the day it was updated here alone (B167).
        if !flow.book.sources.is_empty() {
            self.item(&Item::one(flow.label_piece("Sources", flow.body())).gap(Gap::None));
        }
        for source in &flow.book.sources {
            self.item(&Item::one(flow.words_piece(source, flow.body(), false)).gap(Gap::None));
        }
        if !kotlin::is_blank(updated) {
            self.item(&Item::one(flow.label_piece(&format!("Updated {updated}"), flow.body())));
        }
        self.out.push_str("</footer>");
    }

    fn piece(&mut self, p: &Piece, at: At) {
        self.open(at);
        let d = &p.drawing;
        let refs: Vec<_> = d.tags().into_iter().filter_map(|(t, a)| Some((t.strip_prefix("link:")?, a))).collect();
        let web: Vec<_> =
            d.tags().into_iter().filter_map(|(t, a)| Some((t.strip_prefix(book_flow::WEB)?, a))).collect();
        let svg = self.svg.svg(d, None, true);
        if refs.is_empty() && web.is_empty() {
            self.out.push_str(&svg);
        } else {
            // A reference in the words is a link to where it goes, laid over its words by share of the drawing.
            self.out.push_str(r#"<div class="links">"#);
            for (to, a) in refs {
                let to = self.id(to);
                let _ = write!(
                    self.out,
                    r##"<a href="#{to}" style="top:{};height:{};left:{};width:{};right:auto"></a>"##,
                    share(a.top, d.height),
                    share(a.h, d.height),
                    share(a.x, d.width),
                    share(a.w, d.width)
                );
            }
            for (to, a) in web {
                let (to, words) = to.split_once(' ').unwrap_or((to, to));
                let (to, words) = (attr(to), attr(words));
                let _ = write!(
                    self.out,
                    r#"<a href="{to}" target="_blank" rel="noopener noreferrer" aria-label="{words}" style="top:{};height:{};left:{};width:{};right:auto"></a>"#,
                    share(a.top, d.height),
                    share(a.h, d.height),
                    share(a.x, d.width),
                    share(a.w, d.width)
                );
            }
            let _ = write!(self.out, "{svg}</div>");
        }
        self.out.push_str("</figure>");
    }

    fn open(&mut self, at: At) {
        self.out.push_str("<figure");
        if at.wide {
            self.out.push_str(r#" class="w""#);
        }
        if let Some(id) = at.id {
            let id = self.id(id);
            let _ = write!(self.out, r#" id="{id}""#);
        }
        if at.before > 0 {
            let _ = write!(self.out, r#" style="--b:{}""#, at.before);
        }
        self.out.push('>');
    }

    /// The contents: the drawing under transparent links on its lines, by share of its height so they stay on their words.
    fn contents(&mut self, p: &Piece) {
        self.open(At { before: 2, ..At::default() });
        self.out.push_str(r#"<div class="links">"#);
        let d = &p.drawing;
        for (tag, a) in d.tags() {
            let Some(to) = tag.strip_prefix("chapter:") else { continue };
            let title = self.flow.book.chapters.iter().find(|c| c.id == to).map_or("", |c| c.title.as_str());
            let to = self.id(to);
            let _ = write!(
                self.out,
                r##"<a href="#{to}" style="top:{};height:{}" aria-label="{}"></a>"##,
                share(a.top, d.height),
                share(a.h, d.height),
                attr(title)
            );
        }
        let _ = write!(self.out, "{}</div></figure>", self.svg.svg(d, None, false));
    }

    fn item(&mut self, i: &Item) {
        let before = self.flow.gap_lines(i.gap, self.line);
        let Some(side) = &i.side else {
            for (k, p) in i.pieces.iter().enumerate() {
                let before = if k == 0 { before } else { 0 };
                self.piece(p, At { before, id: known_as(i, k).as_deref(), wide: i.wide });
                self.line += before + p.lines;
            }
            return;
        };
        // The wide desk's margin: the item and what stands beside it, one row, its top on the item's first line.
        let space = if before > 0 { format!(r#" style="--b:{before}""#) } else { String::new() };
        let _ = write!(self.out, r#"<div class="r"{space}><div class="m">"#);
        for (k, p) in i.pieces.iter().enumerate() {
            self.piece(p, At { before: 0, id: known_as(i, k).as_deref(), wide: i.wide });
        }
        self.out.push_str("</div><aside>");
        for (k, p) in side.pieces.iter().enumerate() {
            self.piece(p, At { id: known_as(side, k).as_deref(), ..At::default() });
        }
        self.out.push_str("</aside></div>");
        self.line += before + i.lines().max(side.lines());
    }

    fn cover(&mut self) {
        let flow = self.flow;
        self.line = 1;
        self.out.push_str(r#"<header class="cover">"#);
        self.piece(&flow.cover_head(), At::default());
        let top = flow.cover_top(book_pdf::hero(flow.book).as_deref());
        self.piece(&top, At { before: 1, ..At::default() });
        self.line = 1 + top.lines;
        if let Some(f) = flow.cover_figure() {
            // The phone's figure on line 11; at a desk a line under the art.
            let phone = self.lay.name == "phone";
            let at = if phone { self.lay.grid.next_field(self.line + 1).max(11) } else { self.line + 1 };
            self.piece(&f, At { before: at - self.line, ..At::default() });
            self.line = at + f.lines;
        }
        if !flow.book.chapters.is_empty() {
            self.out.push_str(r#"<nav class="contents" aria-label="Contents">"#);
            let back = flow.back(&|_| String::new());
            self.contents(&flow.contents(&flow.book.chapters, &back, &|_| String::new()));
            let _ = write!(self.out, "{}</nav>", guide_methodology_html::link(flow.book, self.lay.pre));
        }
        self.out.push_str("</header>");
    }

    /// A title as data, where the names are links.
    fn titled(&mut self, title: &str) {
        if self.svg.indexed() {
            let _ = write!(self.out, r#" data-title="{}""#, attr(&clean(title)));
        }
    }

    fn chapter(&mut self, ci: usize, c: &Chapter) {
        let flow = self.flow;
        let laid = flow.chapter(ci, &flow.book.chapters[ci]);
        let _ = write!(self.out, r#"<section class="chapter" id="{}""#, attr(&format!("{}{}", self.lay.pre, c.id)));
        self.titled(&c.title);
        self.out.push_str(r#"><div class="opener">"#);
        self.line = 1;
        for item in &laid.opener {
            for item in &self.marked(item) {
                self.item(item);
            }
        }
        // The head that stands while the chapter is read, once its opener has gone under it: its name opens the contents.
        let number = whole(ci) + 1;
        let label = attr(&format!("{} {}: contents", two(number), clean(&c.title)));
        let head = self.svg.svg(&flow.running_head(Some(number), &c.title, CONTENTS).drawing, None, false);
        let _ = write!(
            self.out,
            concat!(
                r#"</div><div class="head"><div class="bar"><button type="button" class="tocb" aria-expanded="false" "#,
                r#"aria-controls="{}" aria-label="{}">{}</button></div></div>"#
            ),
            self.toc, label, head
        );
        for s in &laid.sections {
            let id = self.id(&s.id);
            let _ = write!(self.out, r#"<article id="{id}""#);
            if let Some(s) = c.sections.iter().find(|x| x.id == s.id) {
                self.titled(&s.title);
            }
            self.out.push('>');
            self.line = 1;
            for item in &s.items {
                for item in &self.marked(item) {
                    self.item(item);
                }
            }
            self.out.push_str("</article>");
        }
        self.out.push_str("</section>");
    }

    /// The person's marks on an item's block: "Highlighted" above it, "Your note" and their words under it.
    fn marked<'i>(&self, given: &Item<'i>) -> Vec<Item<'i>> {
        let mut item = given.clone();
        item.side = given.side.as_ref().map(|s| Box::new(self.side_marked(s)));
        let whole = !kotlin::is_blank(&item.id) && item.block.is_some_and(|b| b.id() == item.id);
        match self.notes.of(&item.id).filter(|_| whole) {
            Some(mark) => noted(self.flow, &item, mark),
            None => vec![item],
        }
    }

    /// A margin piece with the person's marks on its block, in the margin's own columns.
    fn side_marked<'i>(&self, s: &Item<'i>) -> Item<'i> {
        let mark = s.block.map(guide_book::Block::id).filter(|id| *id == s.id).and_then(|id| self.notes.of(&id));
        let (Some(m), Some(mark)) = (self.flow.margin(), mark) else { return s.clone() };
        let mut out = s.clone();
        if mark.highlight {
            out.pieces.insert(0, m.label_piece("Highlighted", 1));
        }
        if !kotlin::is_blank(&mark.note) {
            out.pieces.push(m.label_piece("Your note", 1));
            out.pieces.push(m.words_piece(&mark.note, 1, true));
        }
        out
    }
}

const SCRIPT: &str = include_str!("book_html.js");
const STYLE: &str = include_str!("book_html.css");

/// `u(v)`: points of a grid as CSS, scaled by the layout's unit.
fn u(v: f32) -> String {
    format!("calc({}*var(--u))", n(v))
}

/// `layout(grid, name)`: a layout's rules, its lengths in its grid's points.
fn layout(grid: &BookGrid, name: &str) -> String {
    let (l, m, head) = (LINE, grid.margin, u(grid.head_line));
    [
        format!(
            ".{name} .page{{width:{};max-width:100%;margin:0 auto;padding:0 {} {}}}",
            u(grid.width),
            u(m),
            u(6.0 * l)
        ),
        format!(".{name} figure{{margin:calc(var(--b,0)*{}*var(--u)) 0 0}}", n(l)),
        format!(".{name} .cover{{padding-top:{head}}}"),
        format!(".{name} .chapter{{margin-top:{}}}", u(4.0 * l)),
        format!(".{name} article{{margin-top:{}}}", u(2.0 * l)),
        format!(".{name} .head .bar{{left:{0};right:{0};padding:{head} {1} {2}}}", u(-m), u(m), u(l)),
        format!(".{name} .chapter,.{name} article,.{name} figure[id]{{scroll-margin-top:{}}}", u(3.0 * l)),
        format!(".{name} footer{{margin-top:{}}}", u(4.0 * l)),
        format!(".{name} .lst{{--c:{}}}", u(grid.column + grid.gutter)),
        format!(".{name} .toc .page{{padding-top:{head}}}"),
    ]
    .join("\n")
}

/// `BookHtml.STYLE`: the page's rules with the grids' numbers put in.
fn style() -> String {
    let (l, s, w) = (LINE, book_grid::SLIDES, book_grid::WIDE);
    let rail = s.span(3);
    let role = |(r, light, _): &(&str, i32, i32)| format!("--v-{r}:{}", book_visuals::hex(*light));
    let palette: Vec<String> = book_visuals::PALETTE.iter().map(role).collect();
    let put = [
        ("PALETTE", palette.join(";")),
        ("FAMILY", FAMILY.to_string()),
        ("FALLBACK", FALLBACK.to_string()),
        ("DESK_FROM", DESK_FROM.to_string()),
        ("RAIL_FROM", RAIL_FROM.to_string()),
        ("WIDE_FROM", WIDE_FROM.to_string()),
        ("WIDE_RAIL", WIDE_RAIL.to_string()),
        ("WIDE_GAP", WIDE_GAP.to_string()),
        ("LAY_PHONE", layout(&book_grid::PHONE, "phone")),
        ("LAY_DESK", layout(&book_grid::DESK, "desk")),
        ("LAY_WIDE", layout(&book_grid::DESK, "wide")),
        ("NUMBER", n(2.0 * l - 8.0)),
        ("TWO", n(2.0 * l)),
        ("SIX", n(6.0 * l)),
        ("TOP", n(book_grid::DESK.top)),
        ("MARGIN", n(book_grid::MARGIN.between_margins())),
        ("DESK", n(book_grid::DESK.between_margins())),
        ("PHONE", n(book_grid::PHONE.width)),
        ("LINE", n(l)),
        ("MAIN", n(w.between_margins())),
        ("RAIL", n(rail)),
        ("RAIL_GAP", n(s.col(5) - rail)),
        ("STEP", n(s.column + s.gutter)),
        ("SLIDE_MARGIN", n(s.margin)),
        ("SLIDE", n(s.width)),
        ("WIDE_GUTTER", n(w.gutter)),
        ("WIDE_MARGIN", n(w.margin)),
        ("U12", u(12.0)),
        ("U16", u(16.0)),
        ("ULINE", u(l)),
    ];
    let whole = put.iter().fold(STYLE.to_string(), |css, (name, value)| css.replace(&format!("[[{name}]]"), value));
    // The layouts' lines stand at no indent, so Kotlin's `trimIndent` takes none off the others.
    kotlin::trim_indent(&whole).replace('\n', "")
}
