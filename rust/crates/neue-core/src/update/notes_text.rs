//! `core/update/ReleaseNotesText.kt`: a release's notes as the update window says them. They are written in markdown for the
//! release's page, and here they are plain words under their headings, with no star, `#` or backtick left (B1086).

use crate::ai::text::chat_markdown::{self, Block, Inline};

/// One line of them. An empty one stands between two parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Its words.
    pub text: String,
    /// Whether it names what follows.
    pub heading: bool,
}

fn line(text: String) -> Line {
    Line { text, heading: false }
}

/// `lines`.
pub fn lines(notes: &str) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    for part in chat_markdown::parse(notes, false).iter().map(part).filter(|part| !part.is_empty()) {
        if !out.is_empty() {
            out.push(line(String::new()));
        }
        out.extend(part);
    }
    out
}

fn part(block: &Block) -> Vec<Line> {
    match block {
        Block::Heading(_, inlines) => vec![Line { text: plain(inlines), heading: true }],
        // A paragraph that is one bold run is how the notes name a part of a part.
        Block::Paragraph(inlines) => {
            vec![Line { text: plain(inlines), heading: matches!(inlines.as_slice(), [Inline::Bold(_)]) }]
        }
        Block::Bullets(items) => items.iter().map(|item| line(format!("\u{2013} {}", plain(item)))).collect(),
        Block::Numbered(items, start) => {
            items.iter().zip(*start..).map(|(item, n)| line(format!("{n}. {}", plain(item)))).collect()
        }
        Block::Code(text, _) => text.split('\n').map(|each| line(each.to_string())).collect(),
        Block::Quote(inlines) => vec![line(plain(inlines))],
        Block::Table(header, rows, _) => std::iter::once(header)
            .chain(rows)
            .map(|row| line(row.iter().map(|cell| plain(cell)).collect::<Vec<String>>().join(" \u{b7} ")))
            .collect(),
        // A rule is the space between two parts, and a drawn block is a conversation's.
        _ => Vec::new(),
    }
}

fn plain(inlines: &[Inline]) -> String {
    let said = |inline: &Inline| match inline {
        // Code or italics inside a bold run keep no mark of their own.
        Inline::Bold(text) | Inline::Italic(text) => plain(&chat_markdown::inline(text)),
        Inline::Text(text) | Inline::Code(text) | Inline::Card(text) => text.clone(),
    };
    inlines.iter().map(said).collect()
}
