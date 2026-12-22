//! `core/ai/report/book/GuideMethodologyHtml.kt`: how a guide was made, at the end of both HTML editions. Its text never
//! passes through guide markup, card links or the person's marks.
//!
//! Parity lane: `guide-export`.

use super::guide_book::{Block, GuideBook, GuideLink};
use super::svg_ink::{attr, esc};
use crate::kotlin;

const LINK: &str = concat!(
    "display:inline-flex;align-items:center;min-height:44px;margin-top:12px;color:inherit;font-size:14px;",
    "font-weight:500;text-decoration:underline;text-underline-offset:4px"
);
const SECTION: &str = concat!(
    "grid-column:1/-1;max-width:65ch;min-width:0;margin-top:var(--rhythm,48px);line-height:1.55;",
    "overflow-wrap:anywhere"
);

/// Its fragment; a chapter called "Guide methodology" may own the default one already.
fn anchor(book: &GuideBook, prefix: &str) -> String {
    let mut id = "guide-methodology".to_string();
    let held = |id: &str| {
        book.chapters.iter().any(|c| {
            c.id == id || c.sections.iter().any(|s| s.id == id || s.blocks.0.iter().any(|b: &Block| b.id() == id))
        })
    };
    while held(&id) {
        id.push_str("-note");
    }
    attr(&format!("{prefix}{id}"))
}

/// `link(book, prefix)`: after the ordered list, so it never becomes a numbered chapter.
#[must_use]
pub fn link(book: &GuideBook, prefix: &str) -> String {
    if kotlin::is_blank(&book.methodology) {
        return String::new();
    }
    format!(r##"<a href="#{}" style="{LINK}">Methodology</a>"##, anchor(book, prefix))
}

/// `section(book, prefix)`. Only a complete HTTPS address on its own line becomes a link.
pub(super) fn section(book: &GuideBook, prefix: &str) -> String {
    if kotlin::is_blank(&book.methodology) {
        return String::new();
    }
    let id = anchor(book, prefix);
    let line = |line: &&str| {
        let url = kotlin::trim(line);
        if (GuideLink { label: "Source".to_string(), url: url.to_string() }).safe() {
            format!(
                r#"<a href="{}" target="_blank" rel="noopener noreferrer" style="color:inherit;text-underline-offset:3px">{}</a>"#,
                attr(url),
                esc(url)
            )
        } else {
            esc(line)
        }
    };
    let lines: Vec<String> = kotlin::lines(&book.methodology).iter().map(line).collect();
    format!(
        concat!(
            r#"<section aria-labelledby="{id}" style="{section}">"#,
            r#"<h3 id="{id}" tabindex="-1" style="scroll-margin-top:var(--nav-offset,96px);margin:0 0 1em;font-size:1em;font-weight:500">Methodology</h3>"#,
            r#"<p style="margin:0;white-space:pre-wrap">{words}</p></section>"#
        ),
        id = id,
        section = SECTION,
        words = lines.join("\n")
    )
}
