//! `core/ai/voice/Voice.kt`'s `Spoken`: what of a reply is said aloud. Its words, plainly, and in place of a table, a chart or
//! a layout of cards a line saying it is on screen.
//!
//! Parity lane: `voice`.

use std::sync::LazyLock;

use crate::ai::text::chat_markdown::{self, Block, Inline};
use crate::kotlin;
use crate::kotlin::regex::Regex;

static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new("\\s+", false));

/// `Spoken.of(reply, most)`: a long reply to its first paragraphs, the rest left on screen.
#[must_use]
pub fn of(reply: &str, most: usize) -> String {
    let mut said = String::new();
    let mut held = 0;
    let mut shown = 0;
    for block in chat_markdown::parse(reply, false) {
        if held >= most {
            break;
        }
        let line = match block {
            Block::Heading(..) | Block::Pending(_) | Block::Rule => continue,
            Block::Paragraph(inlines) | Block::Quote(inlines) => words(&inlines),
            Block::Bullets(items) | Block::Numbered(items, _) => {
                items.iter().map(|item| words(item)).collect::<Vec<_>>().join(". ")
            }
            Block::Table(..)
            | Block::Chart(_)
            | Block::Cards(..)
            | Block::Deck(_)
            | Block::Compare(..)
            | Block::Line(_)
            | Block::Board(_)
            | Block::Code(..) => {
                shown += 1;
                continue;
            }
        };
        let line = kotlin::trim(&line);
        if line.is_empty() {
            continue;
        }
        if !said.is_empty() {
            said.push(' ');
            held += 1;
        }
        said.push_str(line);
        held += kotlin::length(line);
        if !line.ends_with(['.', '!', '?', ':']) {
            said.push('.');
            held += 1;
        }
    }
    if held > most {
        let kept = take(&said, most);
        said = format!("{}.", kept.rfind(". ").map_or(kept.as_str(), |at| &kept[..at]));
    }
    match shown {
        0 => {}
        1 => said.push_str(" I've put it on screen."),
        _ => said.push_str(" The rest is on screen."),
    }
    kotlin::trim(&said).to_string()
}

/// `take(n)`: in UTF-16 units, as Kotlin counts. Kotlin leaves half a character where the cut falls inside one; no voice says
/// it, and it is left out here.
fn take(text: &str, n: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().take(n).collect();
    char::decode_utf16(units).filter_map(Result::ok).collect()
}

fn words(inlines: &[Inline]) -> String {
    let joined: String = inlines
        .iter()
        .map(|i| match i {
            Inline::Text(t) | Inline::Bold(t) | Inline::Italic(t) | Inline::Code(t) | Inline::Card(t) => t.as_str(),
        })
        .collect();
    SPACES.replace(&joined, " ")
}
