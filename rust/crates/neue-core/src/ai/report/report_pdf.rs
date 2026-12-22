//! `core/ai/report/ReportPdf.kt`: a deck's living guide and a Fine Tuning session's report as PDFs, on the siding guide's
//! page. What reads first reads largest: the three scores with a meter each, then the key cards, then the sections.
//!
//! Parity lane: `session-report`.

use std::rc::Rc;
use std::sync::LazyLock;

use super::book::guide_book::capitalised;
use super::book::pen::count;
use super::report_measures::{self, Measured};
use super::session_report::{self, GuideDoc, SessionReport};
use crate::ai::text::chat_markdown::{self, Inline};
use crate::kotlin::{self, regex::Regex};
use crate::layout::{float, min};
use crate::pdf::pdf_document::{A4_HEIGHT as H, A4_WIDTH as W, Page, PdfDocument, PdfImage};
use crate::pdf::typeset::{Face, SheetFonts, Typeset};
use crate::ydk::deck_qr::Zlib;

/// `ReportPdf.KeyCard`: a card the guide names, by its passcode, and its name.
pub type KeyCard = (i32, String);

const ML: f32 = 40.0;
const CW: f32 = W - 2.0 * ML;
const MT: f32 = 34.0;
const TOP: f32 = MT + 62.0;
const BOTTOM: f32 = H - 44.0;
const INK: f32 = 0.0;
const INK70: f32 = 0.3;
const INK45: f32 = 0.55;
const INK25: f32 = 0.75;
const INK12: f32 = 0.88;
const INK06: f32 = 0.95;
const BODY: f32 = 9.5;
const LEAD: f32 = 13.5;

static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\S+", false));

/// How a sheet is printed: its faces, and what deflates its streams.
#[derive(Clone)]
pub struct Printing<'a> {
    /// Its faces.
    pub fonts: &'a SheetFonts,
    /// Deflates the streams, or none to leave them plain.
    pub zlib: Option<Rc<dyn Zlib>>,
}

/// `ReportPdf.guide(doc, deckName, reports, keyCards, updated, …)`: the living guide.
#[must_use]
pub fn guide(
    doc: &GuideDoc,
    deck_name: &str,
    reports: &[SessionReport],
    key_cards: &[KeyCard],
    updated: &str,
    image: &dyn Fn(i32) -> Option<Rc<PdfImage>>,
    with: &Printing,
) -> Vec<u8> {
    let mut pdf = PdfDocument::new(with.zlib.clone(), &format!("Deck guide \u{b7} {deck_name}"), "Neue Master Tool");
    let set = Typeset::new(&mut pdf, with.fonts);
    let plain = |text: &str, size: f32, gray: f32| rich(&set, vec![Inline::Text(text.to_string())], size, gray, LEAD);
    let mut blocks = vec![space(4.0)];
    let mut latest: Option<&SessionReport> = None;
    for r in reports {
        if latest.is_none_or(|l| r.at > l.at) {
            latest = Some(r);
        }
    }
    if let Some(latest) = latest {
        blocks.push(label("HOW WELL IT KNOWS THIS DECK \u{b7} ITS OWN ESTIMATE"));
        blocks.push(scores(latest, reports));
        if reports.len() >= 2 {
            blocks.push(history(&reports[reports.len().saturating_sub(8)..]));
            blocks.push(space(6.0));
        }
        blocks.push(if kotlin::is_blank(&latest.why) { space(0.0) } else { plain(&latest.why, BODY, INK70) });
        measured(&set, &latest.measured, &mut blocks);
    } else {
        let none =
            "No session has scored this deck yet: a Fine Tuning session ends with Ai's confidence, and it shows here.";
        blocks.push(plain(none, BODY, INK45));
    }
    blocks.push(space(10.0));
    if !key_cards.is_empty() {
        blocks.push(label("KEY CARDS"));
        blocks.push(cards(&key_cards[..key_cards.len().min(8)], image));
        blocks.push(space(8.0));
    }
    if doc.is_empty() {
        let empty = "The guide is empty. Teach Ai the deck, or let it study it, and what it learns is written here.";
        blocks.push(plain(empty, BODY + 1.0, INK45));
    }
    for (i, s) in doc.sections.iter().enumerate() {
        blocks.push(heading(i + 1, &s.name, s.entries.len()));
        blocks.extend(s.entries.iter().map(|e| bullet(&set, e, None)));
        blocks.push(space(8.0));
    }
    let sessions = reports.len();
    let meta =
        [format!("Updated {updated}"), format!("{sessions} {}", if sessions == 1 { "session" } else { "sessions" })];
    paginate(&mut pdf, &set, &blocks, ("DECK GUIDE", deck_name), &meta);
    pdf.write()
}

/// `ReportPdf.session(report, log, guide, date, …)`: one session: what it came to, its scores, what was asked.
#[must_use]
pub fn session(
    report: &SessionReport,
    log: &[SessionReport],
    guide: &GuideDoc,
    date: &str,
    with: &Printing,
) -> Vec<u8> {
    let title = format!("Session report \u{b7} {}", report.deck_name);
    let mut pdf = PdfDocument::new(with.zlib.clone(), &title, "Neue Master Tool");
    let set = Typeset::new(&mut pdf, with.fonts);
    let plain = |text: String| rich(&set, vec![Inline::Text(text)], BODY, INK70, LEAD);
    let matched = !kotlin::is_blank(&report.against);
    let mut blocks = vec![space(4.0)];
    if !kotlin::is_blank(&report.summary) {
        blocks.push(rich(&set, chat_markdown::inline(&report.summary), 12.5, INK, 17.0));
        blocks.push(space(if matched { 4.0 } else { 12.0 }));
    }
    if matched {
        blocks.push(plain(format!("With the matchup against {}.", report.against)));
        blocks.push(space(12.0));
    }
    blocks.push(label("CONFIDENCE \u{b7} ITS OWN ESTIMATE"));
    blocks.push(scores(report, log));
    if !kotlin::is_blank(&report.why) {
        blocks.push(rich(&set, chat_markdown::inline(&report.why), BODY, INK70, LEAD));
    }
    measured(&set, &report.measured, &mut blocks);
    blocks.push(space(12.0));
    let bullets = |items: &[String]| items.iter().map(|t| bullet(&set, t, None)).collect::<Vec<_>>();
    let numbered = report.insights.iter().enumerate().map(|(i, t)| bullet(&set, t, Some(two(i + 1)))).collect();
    let sections = [
        ("What it learned", bullets(&report.learned)),
        ("Insights for your deckbuilding", numbered),
        ("What it asked you", report.questions.iter().map(|a| asked(&set, a)).collect()),
        ("Still open", bullets(&report.open_questions)),
    ];
    let mut n = 0;
    for (name, items) in sections {
        if items.is_empty() {
            continue;
        }
        n += 1;
        blocks.push(heading(n, name, items.len()));
        blocks.extend(items);
        blocks.push(space(8.0));
    }
    blocks.push(heading(n + 1, "The guide now", guide.entry_count()));
    blocks.push(plain(if guide.is_empty() {
        "The guide is empty.".to_string()
    } else {
        let each: Vec<String> = guide.sections.iter().map(|s| format!("{} {}", s.name, s.entries.len())).collect();
        format!("{}. The whole guide is its own PDF: Guide \u{b7} PDF in the app.", each.join(" \u{b7} "))
    }));
    let mut meta = vec![session_report::mode_words(&report.mode).to_string()];
    meta.extend(Some(&report.intensity).filter(|i| !kotlin::is_blank(i)).map(|i| capitalised(i)));
    meta.push(date.to_string());
    meta.extend(Some(report.minutes()).filter(|m| *m > 0).map(|m| format!("{m} min")));
    paginate(&mut pdf, &set, &blocks, ("SESSION REPORT \u{b7} FINE TUNING", &report.deck_name), &meta);
    pdf.write()
}

fn two(n: usize) -> String {
    format!("{n:02}")
}

// ---- the page ----------------------------------------------------------------------------------------------------------

/// What draws a block with its top at a height.
type Draw<'a> = Box<dyn Fn(&mut Page, &Typeset, f32) + 'a>;

/// `ReportPdf.Block`.
struct Block<'a> {
    height: f32,
    /// It goes to the next page with what follows it rather than alone at the bottom.
    keep: bool,
    draw: Draw<'a>,
}

impl<'a> Block<'a> {
    fn new(height: f32, draw: impl Fn(&mut Page, &Typeset, f32) + 'a) -> Self {
        Self { height, keep: false, draw: Box::new(draw) }
    }

    fn kept(self) -> Self {
        Self { keep: true, ..self }
    }
}

fn paginate(pdf: &mut PdfDocument, set: &Typeset, blocks: &[Block], (label, title): (&str, &str), meta: &[String]) {
    let mut pages: Vec<Vec<(&Block, f32)>> = vec![Vec::new()];
    let mut y = TOP;
    for (i, b) in blocks.iter().enumerate() {
        let next = blocks.get(i + 1).filter(|_| b.keep).map_or(0.0, |n| n.height);
        let need = b.height + next;
        if y + need > BOTTOM && pages.last().is_some_and(|p| !p.is_empty()) {
            pages.push(Vec::new());
            y = TOP;
        }
        if let Some(page) = pages.last_mut() {
            page.push((b, y));
        }
        y += b.height;
    }
    let of = pages.len();
    for (i, list) in pages.iter().enumerate() {
        let page = pdf.page(W, H);
        let mut page = pdf.draw_on(page);
        chrome(&mut page, set, (label, title), meta, (i + 1, of));
        for (b, top) in list {
            (b.draw)(&mut page, set, *top);
        }
    }
}

fn chrome(page: &mut Page, set: &Typeset, (label, title): (&str, &str), meta: &[String], (n, of): (usize, usize)) {
    set.text(page, Face::Regular, 7.5, (ML, MT + 8.0), label, INK70);
    set.text(page, Face::Bold, 24.0, (ML, MT + 38.0), &set.fit(title, Face::Bold, 24.0, CW - 190.0), INK);
    set.right(page, Face::Mono, 7.5, (W - ML, MT + 26.0), &meta.join(" \u{b7} "), INK70);
    set.right(page, Face::Mono, 7.5, (W - ML, MT + 37.0), &format!("page {n} of {of}"), INK70);
    page.fill_rect(ML, MT + 46.0, CW, 1.5, INK);
    page.line((ML, H - 34.0), (W - ML, H - 34.0), INK12, 0.5, None);
    set.text(page, Face::Regular, 7.0, (ML, H - 22.0), "Made with Neue Master Tool", INK45);
    set.right(page, Face::Mono, 7.0, (W - ML, H - 22.0), &two(n), INK45);
}

// ---- rich text ---------------------------------------------------------------------------------------------------------

type Run = (String, Face);

/// Some words of a line, in their face, from the line's left.
struct Piece {
    text: String,
    face: Face,
    x: f32,
}

fn runs(inlines: Vec<Inline>) -> Vec<Run> {
    let one = |i: Inline| match i {
        Inline::Text(t) | Inline::Italic(t) => (t, Face::Regular),
        Inline::Bold(t) | Inline::Card(t) => (t, Face::Bold),
        Inline::Code(t) => (t, Face::Mono),
    };
    inlines.into_iter().map(one).collect()
}

fn opens_white(text: &str) -> bool {
    text.chars().next().is_some_and(kotlin::is_whitespace_char)
}

/// Runs broken into lines no wider than `width`, each word in its own face.
fn lines(set: &Typeset, runs: &[Run], size: f32, width: f32) -> Vec<Vec<Piece>> {
    let mut out: Vec<Vec<Piece>> = vec![Vec::new()];
    let mut x = 0.0;
    // A run that ended in a space owes the next run's first word one.
    let mut owed = false;
    for (text, face) in runs {
        let (text, face) = (text.replace('\n', " "), *face);
        // Words keep the space in front of them, so a bold name glues to its comma.
        for (i, m) in WORD.find_all(&text).iter().enumerate() {
            let word = if i == 0 && owed && !opens_white(m.value()) {
                format!(" {}", m.value())
            } else {
                m.value().to_string()
            };
            let bare = kotlin::trim_start(&word);
            let w = set.width(face, if x == 0.0 { bare } else { &word }, size);
            let fresh = x > 0.0 && x + w > width;
            if fresh {
                out.push(Vec::new());
                x = 0.0;
            }
            let text = if x == 0.0 { bare } else { &word }.to_string();
            let advance = if fresh { set.width(face, bare, size) } else { w };
            if let Some(line) = out.last_mut() {
                line.push(Piece { text, face, x });
            }
            x += advance;
        }
        let ends = text.chars().last().is_some_and(kotlin::is_whitespace_char);
        owed = ends || (owed && kotlin::is_blank(&text));
    }
    out.retain(|line| !line.is_empty());
    if out.is_empty() {
        out.push(Vec::new());
    }
    out
}

/// Lines set from a left edge, their first baseline a lead under `top`.
fn set_lines(page: &mut Page, set: &Typeset, lines: &[Vec<Piece>], at: (f32, f32), size: f32, lead: f32, gray: f32) {
    for (i, line) in lines.iter().enumerate() {
        for p in line {
            let base = at.1 + lead * count(i + 1) - 3.0;
            set.text(page, p.face, size, (at.0 + p.x, base), &p.text, gray);
        }
    }
}

fn rich<'a>(set: &Typeset, inlines: Vec<Inline>, size: f32, gray: f32, lead: f32) -> Block<'a> {
    let lines = lines(set, &runs(inlines), size, CW);
    Block::new(count(lines.len()) * lead + 4.0, move |page, set, top| {
        set_lines(page, set, &lines, (ML, top), size, lead, gray);
    })
}

fn space<'a>(height: f32) -> Block<'a> {
    Block::new(height, |_, _, _| {})
}

fn label(text: &str) -> Block<'_> {
    Block::new(16.0, move |page, set, top| {
        set.text(page, Face::Regular, 7.0, (ML, top + 9.0), text, INK70);
    })
    .kept()
}

/// `01  Goals` over a rule, and how many entries on the right.
fn heading<'a>(n: usize, name: &str, entries: usize) -> Block<'a> {
    let name = name.to_string();
    Block::new(26.0, move |page, set, top| {
        set.text(page, Face::Mono, 8.0, (ML, top + 15.0), &two(n), INK45);
        set.text(page, Face::Bold, 12.0, (ML + 20.0, top + 15.0), &name, INK);
        set.right(page, Face::Mono, 7.5, (W - ML, top + 15.0), &entries.to_string(), INK45);
        page.line((ML, top + 21.0), (W - ML, top + 21.0), INK, 0.75, None);
    })
    .kept()
}

/// One entry: a dash (or a number) and its words, hanging.
fn bullet<'a>(set: &Typeset, text: &str, mark: Option<String>) -> Block<'a> {
    let lines = lines(set, &runs(chat_markdown::inline(text)), BODY, CW - 20.0);
    Block::new(count(lines.len()) * LEAD + 3.0, move |page, set, top| {
        let base = top + LEAD - 3.0;
        match &mark {
            Some(mark) => set.text(page, Face::Mono, 7.5, (ML, base), mark, INK45),
            None => set.text(page, Face::Regular, BODY, (ML + 2.0, base), "\u{2013}", INK45),
        }
        set_lines(page, set, &lines, (ML + 20.0, top), BODY, LEAD, INK);
    })
}

/// What measured it, beside its own estimate, or that nothing has.
fn measured(set: &Typeset, measured: &[Measured], blocks: &mut Vec<Block<'_>>) {
    blocks.push(space(8.0));
    blocks.push(label("MEASURED"));
    if measured.is_empty() {
        blocks.push(rich(set, vec![Inline::Text(report_measures::NONE.to_string())], BODY, INK45, LEAD));
    }
    for m in measured {
        let detail = if kotlin::is_blank(&m.detail) { String::new() } else { format!(" \u{2014} {}", m.detail) };
        blocks.push(bullet(set, &format!("**{}:** {}{detail}", m.what, m.value), None));
    }
}

/// A question Ai asked, and the answer under it, indented.
fn asked<'a>(set: &Typeset, a: &session_report::Asked) -> Block<'a> {
    // The question is set in bold, and measured in bold.
    let bold = |(text, face): Run| (text, if face == Face::Regular { Face::Bold } else { face });
    let question: Vec<Run> = runs(chat_markdown::inline(&a.question)).into_iter().map(bold).collect();
    let question = lines(set, &question, BODY, CW - 20.0);
    let answer = if kotlin::is_blank(&a.answer) { "No answer" } else { &a.answer };
    let answer = lines(set, &runs(chat_markdown::inline(answer)), BODY, CW - 32.0);
    let height = count(question.len() + answer.len()) * LEAD + 8.0;
    Block::new(height, move |page, set, top| {
        set.text(page, Face::Mono, 7.5, (ML, top + LEAD - 3.0), "Q", INK45);
        set_lines(page, set, &question, (ML + 20.0, top), BODY, LEAD, INK);
        let at = top + count(question.len()) * LEAD;
        page.fill_rect(ML + 20.0, at + 3.0, 1.5, count(answer.len()) * LEAD, INK25);
        set_lines(page, set, &answer, (ML + 32.0, at), BODY, LEAD, INK70);
    })
}

/// One of a report's scores.
type Score = fn(&SessionReport) -> i32;

/// The three scores side by side: the number large, ten cells of meter, and the change since the session before.
fn scores<'a>(r: &'a SessionReport, log: &'a [SessionReport]) -> Block<'a> {
    let of: [(&str, Score, &str); 3] = [
        ("UNDERSTANDING", |r| r.understanding, "What the deck is for, and how its cards fit"),
        ("PLAYING IT", |r| r.playing, "Piloting it, turn by turn"),
        ("MIRROR MATCH", |r| r.mirror, "Matches it expects to win against the same deck"),
    ];
    Block::new(92.0, move |page, set, top| {
        let gap = 16.0;
        let w = (CW - 2.0 * gap) / 3.0;
        for (i, (label, value, caption)) in of.into_iter().enumerate() {
            let (delta, value) = (session_report::change(log, r, value), value(r));
            let x = ML + count(i) * (w + gap);
            let share = i == 2;
            page.fill_rect(x, top, w, 1.5, INK);
            set.text(page, Face::Regular, 7.0, (x, top + 13.0), label, INK70);
            let number = if share { format!("{value}%") } else { value.to_string() };
            set.text(page, Face::Mono, 30.0, (x, top + 46.0), &number, INK);
            if !share {
                let at = x + set.width(Face::Mono, &number, 30.0) + 3.0;
                set.text(page, Face::Mono, 9.0, (at, top + 46.0), "/100", INK45);
            }
            if let Some(d) = delta {
                let words = match d {
                    0 => "\u{b1}0 since last".to_string(),
                    d if d > 0 => format!("+{d} since last"),
                    d => format!("\u{2212}{} since last", d.wrapping_neg()),
                };
                set.right(page, Face::Mono, 7.5, (x + w, top + 46.0), &words, if d < 0 { INK45 } else { INK });
            }
            // Ten cells, filled to the score: a meter, not a gradient.
            let cell = (w - 9.0 * 2.0) / 10.0;
            for k in 0..10 {
                let cx = x + float(k) * (cell + 2.0);
                if k < (value + 5) / 10 {
                    page.fill_rect(cx, top + 54.0, cell, 7.0, INK);
                } else {
                    page.stroke_rect((cx, top + 54.0, cell, 7.0), INK25, 0.5, None);
                }
            }
            let caption = set.fit(caption, Face::Regular, 7.0, w);
            set.text(page, Face::Regular, 7.0, (x, top + 74.0), &caption, INK45);
        }
    })
}

/// The scores session by session: three bars a session, ink, mid grey and light grey.
fn history(reports: &[SessionReport]) -> Block<'_> {
    const HEIGHT: f32 = 96.0;
    Block::new(HEIGHT, move |page, set, top| {
        let (chart, tall) = (top + 14.0, 56.0);
        set.text(page, Face::Regular, 7.0, (ML, top + 8.0), "SESSION BY SESSION", INK70);
        for v in [0, 50, 100] {
            let y = chart + tall - tall * float(v) / 100.0;
            let (gray, width) = if v == 0 { (INK, 0.75) } else { (INK12, 0.5) };
            page.line((ML + 18.0, y), (W - ML, y), gray, width, None);
            set.text(page, Face::Mono, 6.0, (ML, y + 2.0), &v.to_string(), INK45);
        }
        let slot = (CW - 18.0) / count(reports.len());
        let bar = min(10.0, (slot - 10.0) / 3.0);
        for (i, r) in reports.iter().enumerate() {
            let left = ML + 18.0 + count(i) * slot;
            let x0 = left + (slot - 3.0 * bar - 4.0) / 2.0;
            for (k, (v, gray)) in [(r.understanding, INK), (r.playing, INK45), (r.mirror, INK25)].iter().enumerate() {
                let h = tall * float(*v) / 100.0;
                page.fill_rect(x0 + count(k) * (bar + 2.0), chart + tall - h, bar, h, *gray);
            }
            let tag = two(i + 1);
            let at = left + slot / 2.0 - set.width(Face::Mono, &tag, 6.5) / 2.0;
            set.text(page, Face::Mono, 6.5, (at, chart + tall + 10.0), &tag, INK45);
        }
        let mut x = ML + 18.0;
        for (name, gray) in [("Understanding", INK), ("Playing it", INK45), ("Mirror match", INK25)] {
            page.fill_rect(x, top + HEIGHT - 10.0, 7.0, 7.0, gray);
            set.text(page, Face::Regular, 7.0, (x + 10.0, top + HEIGHT - 4.0), name, INK70);
            x += 16.0 + set.width(Face::Regular, name, 7.0) + 12.0;
        }
    })
}

/// The key cards as pictures, named under them.
fn cards<'a>(cards: &'a [KeyCard], image: &'a dyn Fn(i32) -> Option<Rc<PdfImage>>) -> Block<'a> {
    let gap = 8.0;
    let w = (CW - 7.0 * gap) / 8.0;
    let h = w * 86.0 / 59.0;
    Block::new(h + 26.0, move |page, set, top| {
        for (i, (id, name)) in cards.iter().enumerate() {
            let x = ML + count(i) * (w + gap);
            match image(*id) {
                Some(picture) => page.image(&picture, x, top, w, h),
                None => page.fill_rect(x, top, w, h, INK06),
            }
            page.stroke_rect((x, top, w, h), INK12, 0.5, None);
            for (k, line) in wrapped(set, name, 6.5, w).iter().enumerate() {
                set.text(page, Face::Regular, 6.5, (x, top + h + 9.0 + count(k) * 8.0), line, INK);
            }
        }
    })
}

/// A name in at most two lines, the second cut with an ellipsis.
fn wrapped(set: &Typeset, name: &str, size: f32, width: f32) -> Vec<String> {
    let words: Vec<&str> = name.split(' ').collect();
    let mut first = String::new();
    let mut i = 0;
    while let Some(word) = words.get(i) {
        let trial = if first.is_empty() { (*word).to_string() } else { format!("{first} {word}") };
        if set.width(Face::Regular, &trial, size) > width {
            break;
        }
        first = trial;
        i += 1;
    }
    if first.is_empty() {
        return vec![set.fit(name, Face::Regular, size, width)];
    }
    let rest = words[i..].join(" ");
    if rest.is_empty() { vec![first] } else { vec![first, set.fit(&rest, Face::Regular, size, width)] }
}
