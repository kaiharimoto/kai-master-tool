//! `core/ai/course/CourseExport.kt`: a course as kept on this computer, written out as one page the person can read
//! without the browser. The replays held out for the exam are named and never written out.
//!
//! Parity lane: `course-study`.

use std::sync::LazyLock;

use super::after;
use super::course::Course;
use super::db_replay::or;
use crate::ai::{take, text_of, units};
use crate::kotlin::{self, regex::Regex};

/// `CourseExport.ChapterDoc`: a chapter as kept: its words and each kept picture as a `data:` address by number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterDoc {
    /// Its number.
    pub n: i32,
    /// Its title.
    pub title: String,
    /// Its page.
    pub url: String,
    /// Its words.
    pub text: String,
    /// Its pictures.
    pub pictures: Vec<(i32, String)>,
    /// The study's notes.
    pub notes: String,
}

/// `CourseExport.ReplayDoc`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayDoc {
    /// Its number.
    pub n: i32,
    /// Its players.
    pub players: String,
    /// Its page.
    pub url: String,
    /// The duel in words.
    pub text: String,
    /// Held out for the exam: named only.
    pub held_out: bool,
}

/// `CourseExport.html(course, chapters, replays, notes)`.
#[must_use]
pub fn html(course: &Course, chapters: &[ChapterDoc], replays: &[ReplayDoc], notes: bool) -> String {
    let mut out: Vec<String> = Vec::new();
    let label = esc(course.label());
    out.push("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">".to_string());
    out.push("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">".to_string());
    out.push(format!("<title>{label}</title><style>{STYLE}</style></head><body><main><h1>{label}</h1>"));
    out.push("<p class=\"meta\">".to_string());
    if !kotlin::is_blank(&course.author) {
        out.push(format!("By {} · ", esc(&course.author)));
    }
    out.push(format!("Kept by Neue Master Tool for {} · ", esc(&course.deck_or("your deck"))));
    out.push(format!("<a href=\"{}\">{}</a></p>", attr(&course.start), esc(&course.start)));
    out.push("<nav><h2>Contents</h2><ol>".to_string());
    for c in chapters {
        out.push(format!("<li><a href=\"#ch{}\">{}</a></li>", c.n, esc(&c.title)));
    }
    if !replays.is_empty() {
        out.push("<li><a href=\"#replays\">Replays</a></li>".to_string());
    }
    out.push("</ol></nav>".to_string());
    for c in chapters {
        out.push(format!("<section id=\"ch{}\"><h2>{}. {}</h2>", c.n, c.n, esc(&c.title)));
        if !kotlin::is_blank(&c.url) {
            out.push(format!("<p class=\"meta\"><a href=\"{}\">On the course's page</a></p>", attr(&c.url)));
        }
        out.push(body(&c.text, &c.pictures));
        if notes && !kotlin::is_blank(&c.notes) {
            out.push(format!("<details><summary>The study's notes</summary>{}</details>", body(&c.notes, &[])));
        }
        out.push("</section>".to_string());
    }
    if !replays.is_empty() {
        out.push("<section id=\"replays\"><h2>Replays</h2>".to_string());
        for r in replays {
            let who = if kotlin::is_blank(&r.players) { String::new() } else { format!(" · {}", esc(&r.players)) };
            out.push(format!("<h3>Replay {}{who}</h3>", r.n));
            out.push(format!("<p class=\"meta\"><a href=\"{}\">{}</a></p>", attr(&r.url), esc(&r.url)));
            // The exam's duels are named only: what Ai is asked stays unread, here too.
            if r.held_out {
                out.push("<p class=\"meta\">Held out for Ai's exam: not written here.</p>".to_string());
            } else if !kotlin::is_blank(&r.text) {
                out.push(format!("<details><summary>The duel in words</summary><pre>{}</pre></details>", esc(&r.text)));
            }
        }
        out.push("</section>".to_string());
    }
    out.push("</main></body></html>".to_string());
    out.concat()
}

static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,6})\s+(.+)$", false));
static PICTURE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[Picture (\d{1,3})(?::\s*(.*))?]$", false));
static BOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*(.+?)\*\*", false));
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+", false));

/// The paragraph and the list being written.
#[derive(Default)]
struct Page {
    out: String,
    paragraph: String,
    list: bool,
}

impl Page {
    fn flush(&mut self) {
        let words = std::mem::take(&mut self.paragraph);
        if !kotlin::is_blank(&words) {
            self.out.push_str(&format!("<p>{}</p>", inline(kotlin::trim(&words))));
        }
    }

    fn close_list(&mut self) {
        if std::mem::take(&mut self.list) {
            self.out.push_str("</ul>");
        }
    }
}

/// `CourseExport.body(text, pictures)`: `text` as HTML: headings, lists, paragraphs, and each "[Picture N]" as its
/// picture when it was kept.
#[must_use]
pub fn body(text: &str, pictures: &[(i32, String)]) -> String {
    let mut page = Page::default();
    for raw in kotlin::lines(text) {
        let line = kotlin::trim_end(raw);
        let bare = kotlin::trim(line);
        let item = kotlin::trim_start(line);
        if line.is_empty() {
            page.flush();
            page.close_list();
        } else if let Some(m) = HEADING.find(line).filter(|_| HEADING.matches(line)) {
            page.flush();
            page.close_list();
            let level = (m.group(1).len() + 2).min(6);
            page.out.push_str(&format!("<h{level}>{}</h{level}>", inline(m.group(2))));
        } else if let Some(m) = PICTURE.find(bare).filter(|_| PICTURE.matches(bare)) {
            page.flush();
            page.close_list();
            let n = kotlin::to_int_or_null(m.group(1));
            if let Some((_, src)) = pictures.iter().find(|(k, _)| Some(*k) == n) {
                let alt = m.group(2);
                let caption = if kotlin::is_blank(alt) {
                    String::new()
                } else {
                    format!("<figcaption>{}</figcaption>", esc(alt))
                };
                page.out.push_str(&format!(
                    "<figure><img src=\"{}\" alt=\"{}\">{caption}</figure>",
                    attr(src),
                    attr(alt)
                ));
            } else {
                page.out.push_str(&format!("<p class=\"meta\">{}</p>", esc(bare)));
            }
        } else if item.starts_with("- ") || item.starts_with("* ") {
            page.flush();
            if !page.list {
                page.out.push_str("<ul>");
                page.list = true;
            }
            page.out.push_str(&format!("<li>{}</li>", inline(&item[2..])));
        } else {
            page.close_list();
            page.paragraph.push_str(line);
            page.paragraph.push(' ');
        }
    }
    page.flush();
    page.close_list();
    page.out
}

fn inline(s: &str) -> String {
    BOLD.replace(&esc(s), "<strong>$1</strong>")
}

/// `CourseExport.esc(s)`.
#[must_use]
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn attr(s: &str) -> String {
    esc(s).replace('"', "&quot;")
}

/// `CourseExport.fileName(course)`: a file name for the course's copy: its title, plain.
#[must_use]
pub fn file_name(course: &Course) -> String {
    let plain: Vec<u16> = units(after(course.label(), "://"))
        .into_iter()
        .map(|u| if kotlin::is_letter_or_digit(u) || u == 0x2d { u } else { 0x20 })
        .collect();
    let one = SPACES.replace(kotlin::trim(&text_of(&plain)), " ");
    format!("{}.html", or(&take(&one, 80), "course"))
}

const STYLE: &str = r#"
        :root { color-scheme: light dark; --paper: #fbfaf7; --ink: #141414; --soft: #6b6b6b; --rule: #d9d6cf; }
        @media (prefers-color-scheme: dark) { :root { --paper: #141414; --ink: #ecebe7; --soft: #9a9a9a; --rule: #333; } }
        html { background: var(--paper); color: var(--ink); }
        body { margin: 0; font: 17px/1.6 Inter, system-ui, -apple-system, "Segoe UI", sans-serif; }
        main { max-width: 760px; margin: 0 auto; padding: 32px 16px 96px; }
        h1 { font-size: 34px; line-height: 1.2; margin: 0 0 8px; }
        h2 { font-size: 24px; margin: 56px 0 8px; border-top: 1px solid var(--rule); padding-top: 24px; }
        h3, h4, h5, h6 { margin: 28px 0 6px; }
        .meta { color: var(--soft); font-size: 14px; }
        a { color: inherit; }
        figure { margin: 20px 0; }
        img { max-width: 100%; height: auto; display: block; border: 1px solid var(--rule); }
        figcaption { color: var(--soft); font-size: 14px; margin-top: 6px; }
        pre { white-space: pre-wrap; font: 13px/1.5 ui-monospace, "JetBrains Mono", monospace; }
        details { margin: 12px 0; } summary { cursor: pointer; color: var(--soft); }
        nav ol { padding-left: 22px; }
    "#;
