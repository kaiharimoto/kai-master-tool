//! An answer drawn (`AiChat.kt`'s `ReplyView`, `ChatBlocks.kt`): the blocks its markdown is read as, one under another. What a
//! model writes is words: nothing in it is markup of the page's, nothing in it is done, and a card it names opens by a press
//! alone.

use std::sync::Arc;

use neue_core::ai::text::chat_chart::{Chart, Series};
use neue_core::ai::text::chat_markdown::{self, Align, Block, Inline};
use neue_core::ai::text::table_fit::{self, TableLayout};
use neue_core::kotlin;
use neue_core::model::card::Card;
use neue_core::search::card_index::CardIndex;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::text::{HELD, Look, Span};
use neue_kit::tokens::tokens;
use skia_safe::Color;
use skia_safe::textlayout::TextAlign;

use super::cards::Names;
use super::chart;
use crate::builder::CARD_RATIO;
use crate::faces::{Corner, Faces};

/// What a press on a card of an answer begins with, then its passcode.
pub const CARD: &str = "ai:card:";

/// How many times the size of the words a card's picture among them is tall.
const PICTURED: f32 = 1.4;

/// What an answer is drawn with: the kit, the pool its cards are of, their faces, and whether the page is a phone's.
#[derive(Clone, Copy)]
pub struct Sheet<'a> {
    /// The kit.
    pub kit: &'a Kit,
    /// The pool.
    pub pool: &'a Arc<CardIndex>,
    /// The cards named in answers so far.
    pub names: &'a Names,
    /// The cards' pictures.
    pub faces: &'a Faces,
    /// What a card wears in its corner: its limit on the list of the format played.
    pub corner: &'a dyn Fn(&Card) -> Option<Corner>,
    /// Whether this is a phone.
    pub phone: bool,
    /// Whether a card named in the words has its picture before its name (`LocalCardChips`): Ai World's have, and the panel's are words.
    pub pictured: bool,
}

/// Words of an answer: what they say, and the runs of them set another way or pressed.
fn said(inlines: &[Inline], link: impl Fn(&str) -> Option<Press>) -> (String, Vec<Span>) {
    held(inlines, None, link)
}

/// The same with `room` in the line before each card that `link` knows, for its picture.
fn pictured(inlines: &[Inline], room: [f32; 2], link: impl Fn(&str) -> Option<Press>) -> (String, Vec<Span>) {
    held(inlines, Some(room), link)
}

fn held(inlines: &[Inline], room: Option<[f32; 2]>, link: impl Fn(&str) -> Option<Press>) -> (String, Vec<Span>) {
    let (mut text, mut spans) = (String::new(), Vec::new());
    for inline in inlines {
        let (words, look) = match inline {
            Inline::Text(words) => {
                text.push_str(words);
                continue;
            }
            Inline::Bold(words) => (words, Look { medium: true, ..Look::default() }),
            Inline::Italic(words) => (words, Look { italic: true, ..Look::default() }),
            Inline::Code(words) => (words, Look { code: true, ..Look::default() }),
            Inline::Card(words) => (words, Look { medium: true, underline: true, ..Look::default() }),
        };
        let press = matches!(inline, Inline::Card(_)).then(|| link(words)).flatten();
        if room.is_some() && press.is_some() {
            let from = text.len();
            text.push_str(HELD);
            spans.push(Span { of: from..text.len(), room, ..Span::default() });
        }
        let from = text.len();
        text.push_str(words);
        if from < text.len() {
            spans.push(Span { of: from..text.len(), look, press, room: None });
        }
    }
    (text, spans)
}

/// [`said`], with `tail` after it in `colour`.
fn tailed(inlines: &[Inline], tail: &str, colour: Color, link: impl Fn(&str) -> Option<Press>) -> (String, Vec<Span>) {
    let (mut text, mut spans) = said(inlines, link);
    let from = text.len();
    text.push_str(tail);
    spans.push(Span {
        of: from..text.len(),
        look: Look { colour: Some(colour), ..Look::default() },
        ..Span::default()
    });
    (text, spans)
}

/// `NUMBER`: whether a table's cell is a figure, and stands at its column's end: a sign, digits with their points, and a
/// percentage or what they count.
fn figure(words: &str) -> bool {
    let words = words.strip_prefix(['\u{2212}', '+', '-']).unwrap_or(words);
    let end = words.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(words.len());
    let unit = words[end..].trim_start_matches([' ', '\t', '\n', '\r', '\u{b}', '\u{c}']);
    end > 0 && matches!(unit, "" | "%" | "x" | "\u{d7}" | "card" | "cards" | "game" | "games")
}

/// What is said of `inlines` alone.
fn plain(inlines: &[Inline]) -> String {
    said(inlines, |_| None).0
}

/// The press that opens `card` large.
pub(super) fn opens(card: &Card) -> Press {
    Press::new(format!("{CARD}{}", card.id.0)).caption("Open").told(card.name.as_str())
}

impl Sheet<'_> {
    /// `InlineWords`: words of an answer that no table holds, with a small picture before each card the pool knows, where the page has
    /// them. It is as tall as a capital and a half, and opens the card as its name does.
    fn worded(&self, inlines: &[Inline], role: Role) -> Node {
        if !self.pictured {
            return self.inline(inlines, role, false, TextAlign::Left);
        }
        let tall = self.kit.size_of(role) * PICTURED;
        let wide = tall * CARD_RATIO;
        let room = [wide + 4.0 * self.kit.sp(role), tall];
        let (text, spans) = pictured(inlines, room, |name| self.names.of(self.pool, name).map(opens));
        let mut words = self.kit.runs(&text, spans, role, false, TextAlign::Left);
        let known = inlines.iter().filter_map(|inline| match inline {
            Inline::Card(name) if self.names.of(self.pool, name).is_some() => Some(self.small(name, wide)),
            _ => None,
        });
        words.children = known.collect();
        words
    }

    /// `styled`: words of an answer, a card's name in them a link where the pool knows it.
    fn inline(&self, inlines: &[Inline], role: Role, quiet: bool, align: TextAlign) -> Node {
        let (text, spans) = said(inlines, |name| self.names.of(self.pool, name).map(opens));
        self.kit.runs(&text, spans, role, quiet, align)
    }

    pub(super) fn text(&self, inlines: &[Inline]) -> Node {
        self.worded(inlines, Role::Text)
    }

    /// The same with `tail` after them, in quiet.
    pub(super) fn tailed(&self, inlines: &[Inline], tail: &str) -> Node {
        let (text, spans) =
            tailed(inlines, tail, self.kit.colors.quiet, |name| self.names.of(self.pool, name).map(opens));
        self.kit.runs(&text, spans, Role::Text, false, TextAlign::Left)
    }

    /// Words with their marks and nothing in them to press: a question's, or a point it heard (`styled` with no link).
    pub(super) fn marked(&self, words: &str, medium: bool) -> Node {
        let (text, spans) = said(&chat_markdown::inline(words), |_| None);
        self.kit.runs(&text, spans, if medium { Role::TextMedium } else { Role::Text }, false, TextAlign::Left)
    }

    /// The blocks of an answer, `width` pixels wide.
    pub fn blocks(&self, blocks: &[Block], width: i32) -> Node {
        let drawn = blocks.iter().map(|block| self.block(block, width)).collect();
        Node::column(self.kit.px(8.0), Bias::START, drawn)
    }

    /// A list: each item's mark, and its words in the room left.
    fn list<'b>(&self, items: impl Iterator<Item = (String, &'b Vec<Inline>)>) -> Node {
        let row = |(mark, item): (String, &Vec<Inline>)| {
            let words = self.text(item);
            Node::row(self.kit.px(8.0), Bias::START, vec![self.kit.words(&mark, false, true), words])
        };
        Node::column(self.kit.px(4.0), Bias::START, items.map(row).collect())
    }

    fn block(&self, block: &Block, width: i32) -> Node {
        let kit = self.kit;
        let grid = tokens().grid;
        match block {
            Block::Heading(_, inlines) => self.worded(inlines, Role::TextMedium),
            Block::Paragraph(inlines) => self.text(inlines),
            Block::Bullets(items) => self.list(items.iter().map(|item| ("\u{2013}".to_string(), item))),
            Block::Numbered(items, start) => {
                self.list(items.iter().zip(*start..).map(|(item, n)| (format!("{n:02}"), item)))
            }
            // Code is content: its own face, set apart by space.
            Block::Code(text, _) => {
                let apart = kit.px((grid.unit * 2) as f32);
                Node::stack((Bias::START, Bias::START), vec![kit.code(text)])
                    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, apart, 0, apart)])
            }
            Block::Quote(inlines) => {
                self.text(inlines).outside(vec![Modifier::Padding(kit.px(grid.gutter as f32), 0, 0, 0)])
            }
            Block::Table(header, rows, align) => self.table(header, rows, align, width),
            // A rule is space: half a line, where the line was.
            Block::Rule => Node::space().with(Modifier::Height(kit.px(grid.line as f32 / 2.0))),
            Block::Chart(chart) => self.chart(chart),
            Block::Cards(_, groups) => self.cards(groups, width),
            Block::Deck(sections) => self.deck(sections, width),
            Block::Compare(out, into) => self.compare((out, into), width),
            Block::Line(steps) => self.line(steps),
            Block::Board(board) => self.board(board, width),
            Block::Pending(what) => kit.working(&format!("{what}\u{2026}"), None),
        }
    }

    /// `TableBlock`: each column as wide as it asks where they fit side by side, the wide ones wrapped where that is
    /// enough, and else a row at a time; never out of sight. Figures stand at their column's end.
    fn table(&self, header: &[Vec<Inline>], rows: &[Vec<Vec<Inline>>], align: &[Align], width: i32) -> Node {
        let kit = self.kit;
        let tall = tokens().types.text.line_height as f32 * kit.text_scale;
        let all: Vec<&[Vec<Inline>]> = std::iter::once(header).chain(rows.iter().map(Vec::as_slice)).collect();
        let columns = all.iter().map(|row| row.len()).max().unwrap_or(0);
        let says: Vec<Vec<String>> = all.iter().map(|row| row.iter().map(|cell| plain(cell)).collect()).collect();
        let cell = |row: usize, column: usize| says[row].get(column).map_or("", String::as_str);
        let figures = |column: usize| {
            !rows.is_empty()
                && (1..says.len()).all(|row| {
                    let words = kotlin::trim(cell(row, column));
                    words.is_empty() || figure(words)
                })
        };
        let role = |row: usize| if row == 0 { Role::Label } else { Role::Text };
        // A little over, for a card's name in its medium weight.
        let wide = |words: &str, row: usize| {
            if kotlin::is_blank(words) { 0.0 } else { kit.width_of(words, role(row)) as f32 * 1.04 }
        };
        let pad = 16.0 * kit.density;
        let most = |of: &dyn Fn(usize) -> f32| (0..says.len()).map(of).fold(0.0, f32::max) + pad;
        let natural: Vec<f32> = (0..columns).map(|c| most(&|row| wide(cell(row, c), row))).collect();
        let least: Vec<f32> = (0..columns)
            .map(|c| most(&|row| cell(row, c).split(' ').map(|word| wide(word, row)).fold(0.0, f32::max)))
            .collect();
        let room = width as f32 - 2.0 * kit.density;
        let widths = match table_fit::fit(&natural, &least, room, 0.0) {
            TableLayout::Widths(widths) => widths,
            TableLayout::Stacked => return self.stacked(header, rows, columns, width),
        };
        let inset = kit.px(8.0);
        let line = |(row, cells): (usize, &&[Vec<Inline>])| {
            let cell = |(column, wide): (usize, &f32)| {
                let stands = match align.get(column) {
                    Some(Align::Right) => TextAlign::Right,
                    Some(Align::Center) => TextAlign::Center,
                    _ if row > 0 && figures(column) => TextAlign::Right,
                    _ => TextAlign::Left,
                };
                let words = cells.get(column).map_or(&[][..], Vec::as_slice);
                let said = self.inline(words, role(row), false, stands);
                // Compose cuts the height of a line with nothing on it to whole pixels, and takes any other up to them.
                let empty = words.is_empty() && row > 0;
                let cut = Modifier::Height((tall * kit.density) as i32);
                (if empty { said.with(cut) } else { said })
                    .outside(vec![Modifier::Width(chart::whole(*wide)), Modifier::Padding(inset, 0, inset, 0)])
            };
            let cells = widths.iter().enumerate().map(cell).collect();
            let apart = kit.px(6.0);
            Node::row(0, Bias::START, cells).outside(vec![Modifier::Padding(0, apart, 0, apart)])
        };
        Node::column(0, Bias::START, all.iter().enumerate().map(line).collect())
    }

    /// A table a row at a time: its first cell the title, each other one beside its header.
    fn stacked(&self, header: &[Vec<Inline>], rows: &[Vec<Vec<Inline>>], columns: usize, width: i32) -> Node {
        let kit = self.kit;
        let beside = chart::whole((width as f32 * 0.38).min(132.0 * kit.density));
        let empty = Vec::new();
        let row = |cells: &Vec<Vec<Inline>>| {
            let title = self.inline(cells.first().unwrap_or(&empty), Role::TextMedium, false, TextAlign::Left);
            let others = (1..columns).filter_map(|c| {
                let cell = cells.get(c).filter(|cell| !cell.is_empty())?;
                let head = self.inline(header.get(c).unwrap_or(&empty), Role::Label, true, TextAlign::Left);
                let words = self.inline(cell, Role::Text, false, TextAlign::Left).weighted(1.0, true);
                Some(Node::row(kit.px(8.0), Bias::START, vec![head.outside(vec![Modifier::Width(beside)]), words]))
            });
            let lines = std::iter::once(title).chain(others).collect();
            let (across, down) = (kit.px(10.0), kit.px(8.0));
            Node::column(kit.px(3.0), Bias::START, lines)
                .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(across, down, across, down)])
        };
        Node::column(0, Bias::START, rows.iter().map(row).collect()).with(Modifier::FillMaxWidth)
    }

    /// `ChartBlock`: a chart's title, its marks, and whose they are where it has more than one series or its one is named.
    fn chart(&self, of: &Chart) -> Node {
        let kit = self.kit;
        let mut parts = Vec::new();
        if !kotlin::is_blank(&of.title) {
            parts.push(kit.words(&of.title, true, false));
        }
        parts.push(chart::marks(kit, of));
        if of.series.len() > 1 || of.series.first().is_some_and(|series| !kotlin::is_blank(&series.name)) {
            let named = |(i, series): (usize, &Series)| {
                let numbered = format!("Series {}", i + 1);
                let name = if kotlin::is_blank(&series.name) { &numbered } else { &series.name };
                let parts = vec![chart::swatch(kit, i), kit.words(name, false, false)];
                Node::row(kit.px(6.0), Bias::CENTER, parts)
            };
            let named = of.series.iter().enumerate().map(named).collect();
            parts.push(Node::flow(kit.px(12.0), Along::Start, kit.px(4.0), named));
        }
        let pad = kit.px(12.0);
        Node::column(kit.px(8.0), Bias::START, parts)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(pad, pad, pad, pad)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tail_alone_is_in_its_own_colour() {
        let words = [Inline::Bold("Lantern".into()), Inline::Text(" waits".into())];
        let (text, spans) = tailed(&words, "  \u{b7}  odds-03", Color::GRAY, |_| None);
        assert_eq!(text, "Lantern waits  \u{b7}  odds-03");
        let coloured: Vec<&str> =
            spans.iter().filter(|s| s.look.colour.is_some()).map(|s| &text[s.of.clone()]).collect();
        assert_eq!(coloured, ["  \u{b7}  odds-03"]);
    }
}
