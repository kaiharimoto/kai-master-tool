//! `BookFlow`'s tables: a table on the grid's columns, stacked a row at a time where it does not fit, and a matrix.

use std::sync::LazyLock;

use super::{BookFlow, Item, Piece};
use crate::ai::report::book::book_grid;
use crate::ai::report::book::guide_book::{Block, Matrix, Table};
use crate::ai::report::book::ink::Area;
use crate::ai::report::book::lookups;
use crate::ai::report::book::pen::{CARD, Pen, Setting, clean, whole as int};
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::Map;
use crate::layout::{float, max, min};

/// `BookFlow.NUMBER`: a table cell that is a number.
static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("[+\u{2212}\\-]?[\\d.,]+\\s?%?(\\s?[\u{2192}\u{2013}-]\\s?[\\d.,]+\\s?%?)?", false));

fn cell(row: &[String], k: usize) -> &str {
    row.get(k).map_or("", String::as_str)
}

fn columns(t: &Table) -> usize {
    t.header.len().max(t.rows.iter().map(Vec::len).max().unwrap_or(0))
}

/// A matrix as the table it is drawn as: its rows' heads in the first column.
fn table_of(b: &Matrix) -> Table {
    let header = std::iter::once(&b.rows.label).chain(&b.cols.heads).cloned().collect();
    let row = |(r, row): (usize, &Vec<String>)| {
        std::iter::once(cell(&b.rows.heads, r).to_string()).chain(row.iter().cloned()).collect()
    };
    Table {
        header,
        rows: b.cells.iter().enumerate().map(row).collect(),
        id: b.id.clone(),
        mobile_cards: Map::default(),
        comparison: false,
    }
}

impl<'a> BookFlow<'a> {
    /// Whether a block lies across the wide desk's ten columns: a table or a lookup only when the words' columns cannot
    /// hold it.
    pub(super) fn wide_on(&self, b: &Block) -> bool {
        match b {
            Block::CardNotes(_) | Block::Cells(_) => true,
            Block::Engine(b) => !b.edges.is_empty(),
            Block::Table(b) => !self.fits(b),
            Block::Matrix(b) => !b.cols.heads.is_empty() && !b.cells.is_empty() && !self.fits(&table_of(b)),
            Block::Lookup(b) => {
                let heads = self.lookup_table(b).map_or(0, |t| int(t.col_heads.len()));
                b.of != lookups::SMALL_WORLD && heads > self.grid.columns - 1
            }
            _ => false,
        }
    }

    /// The widest of what each column holds.
    fn natural(&self, t: &Table) -> Vec<f32> {
        let size = self.body_type().size;
        let wide = |text: &str| self.faces.regular.width(&clean(text), size, 0.0);
        let column = |k: usize| t.rows.iter().map(|r| wide(cell(r, k))).fold(wide(cell(&t.header, k)), max);
        (0..columns(t)).map(column).collect()
    }

    fn fits(&self, t: &Table) -> bool {
        columns(t) == 0 || self.spans(&self.natural(t)).is_some()
    }

    /// How many grid columns each of a table's columns takes, by what it holds; none when they cannot all fit.
    fn spans(&self, natural: &[f32]) -> Option<Vec<i32>> {
        let all = self.grid.columns;
        if int(natural.len()) > all {
            return None;
        }
        let need: Vec<i32> =
            natural.iter().map(|nw| (1..all).find(|k| self.between(1, *k) >= *nw).unwrap_or(all)).collect();
        let sum: i32 = need.iter().sum();
        if sum <= all {
            // Room over: the first column, the words', takes it.
            let mut out = need;
            out[0] += all - sum;
            return Some(out);
        }
        // Each its share, at least one; a column that cannot hold its longest word stacks the table.
        let mut share: Vec<i32> = need.iter().map(|n| (n * all / sum).max(1)).collect();
        while share.iter().sum::<i32>() > all {
            let most = share.iter().copied().max().unwrap_or(0);
            if let Some(widest) = share.iter_mut().find(|n| **n == most) {
                *widest -= 1;
            }
        }
        share[0] += all - share.iter().sum::<i32>();
        share.iter().zip(natural).all(|(s, nw)| self.between(1, *s) >= nw * 0.55).then_some(share)
    }

    /// A table: its header as labels, its columns on the grid's, numbers right-aligned.
    pub(super) fn table(&self, t: &Table) -> Vec<Piece> {
        let cols = columns(t);
        if cols == 0 {
            return Vec::new();
        }
        let art = self.phone_card_rows(t, cols);
        if (self.hierarchy && self.body() == 1 && cols >= 3) || art.is_some() {
            return self.records(t, cols, &art.unwrap_or_default());
        }
        match self.spans(&self.natural(t)) {
            Some(spans) => self.grid_rows(t, &spans),
            None => self.stacked(t, cols),
        }
    }

    /// `phoneCardRows`: the prints beside a labelled record in the phone reader.
    fn phone_card_rows(&self, t: &Table, cols: usize) -> Option<Vec<Vec<(String, Area)>>> {
        let phone = self.reading().is_some() && self.grid.name == book_grid::PHONE.name;
        if cols < 3 || !phone || t.mobile_cards.0.is_empty() {
            return None;
        }
        let right = self.width();
        let row = |row: &Vec<String>| {
            let names = t.cards_for(row);
            let across = int(names.len()).min(2);
            let w = min(48.0, self.between(1, 2) / float(across));
            let h = w * CARD;
            let at = |(i, name): (i32, String)| {
                (name, Area::new(right - float(across - i % across) * w, float(i / across) * h, w, h))
            };
            (0..).zip(names).map(at).collect::<Vec<_>>()
        };
        Some(t.rows.iter().map(row).collect::<Vec<_>>()).filter(|rows| rows.iter().any(|r| !r.is_empty()))
    }

    /// A narrow screen's labelled records, two short numeric keys on one line when they fit.
    fn records(&self, t: &Table, cols: usize, art: &[Vec<(String, Area)>]) -> Vec<Piece> {
        let (l, half, gutter) = (self.line_height(), self.between(1, 3), self.grid.gutter);
        let (label, body) = (self.label_type(), self.body_type());
        let medium = &self.faces.medium;
        let short = |row: &Vec<String>, i: usize| {
            let (value, name) = (cell(row, i), cell(&t.header, i));
            !kotlin::is_blank(name)
                && NUMBER.matches(value)
                && medium.width(name, label.size, 0.0) + gutter + medium.width(value, body.size, 0.0) <= half
        };
        let joined = !t.rows.is_empty() && t.rows.iter().all(|row| short(row, 0) && short(row, 1));
        let each = |(r, row): (usize, &Vec<String>)| {
            self.piece(|p| {
                let mut y = if r == 0 { 0.0 } else { 2.0 * l };
                if joined {
                    for (i, x) in [self.c(1), self.c(4)].into_iter().enumerate() {
                        p.label(&t.header[i], x, y, half);
                        p.right(&row[i], x + half, y, self.strong());
                    }
                    y += l;
                }
                // Joined odds keep the full line above the prints; the words take the full width once past the last print.
                let cards = art.get(r).map_or(&[][..], Vec::as_slice);
                let bottom = y + cards.last().map_or(0.0, |(_, a)| a.top + a.h);
                for (name, a) in cards {
                    p.printed(name, a.x, y + a.top, a.w, false);
                }
                let room = |y: f32| match cards.first() {
                    Some((_, a)) if y < bottom => a.x - gutter,
                    _ => self.width(),
                };
                for i in (if joined { 2 } else { 0 })..cols {
                    let (value, name) = (cell(row, i), cell(&t.header, i));
                    if kotlin::is_blank(value) {
                        continue;
                    }
                    if !kotlin::is_blank(name) {
                        y += p.label(name, 0.0, y, room(y));
                    }
                    y += p.set(value, 0.0, y, room(y), body);
                }
                max(y, bottom)
            })
        };
        t.rows.iter().enumerate().map(each).collect()
    }

    /// Stacked: a row's first cell, then "Header: value" for the rest, a line between rows.
    fn stacked(&self, t: &Table, cols: usize) -> Vec<Piece> {
        let each = |(r, row): (usize, &Vec<String>)| {
            self.piece(|p| {
                let mut y = if r > 0 { self.line_height() } else { 0.0 };
                y += self.read(p, cell(row, 0), y, self.strong());
                let said = |k: usize| {
                    let (value, head) = (cell(row, k), cell(&t.header, k));
                    let named = || if kotlin::is_blank(head) { value.to_string() } else { format!("{head}: {value}") };
                    (!kotlin::is_blank(value)).then(named)
                };
                let rest: Vec<String> = (1..cols).filter_map(said).collect();
                if !rest.is_empty() {
                    y += self.read(p, &rest.join(" \u{b7} "), y, self.body_type());
                }
                y
            })
        };
        t.rows.iter().enumerate().map(each).collect()
    }

    /// On the grid: a piece a row, the header with the first.
    fn grid_rows(&self, t: &Table, spans: &[i32]) -> Vec<Piece> {
        struct Column {
            left: f32,
            width: f32,
            number: bool,
        }
        let mut from = 1;
        let columns: Vec<Column> = spans
            .iter()
            .enumerate()
            .map(|(k, n)| {
                let of = |r: &Vec<String>| {
                    let v = cell(r, k);
                    NUMBER.matches(kotlin::trim(v)) || kotlin::is_blank(v)
                };
                let number = !t.rows.is_empty() && t.rows.iter().all(of);
                let column = Column { left: self.c(from), width: self.between(from, from + n - 1), number };
                from += n;
                column
            })
            .collect();
        let l = self.line_height();
        let line = |p: &mut Pen, row: &[String], y: f32, kind: &dyn Fn(usize) -> Setting| {
            let one = |(k, c): (usize, &Column)| {
                if c.number {
                    p.right(cell(row, k), c.left + c.width, y, Setting::from(kind(k).kind));
                    l
                } else {
                    p.set(cell(row, k), c.left, y, c.width, kind(k))
                }
            };
            columns.iter().enumerate().map(one).reduce(max).unwrap_or(0.0)
        };
        let words = |k: usize| if k == 0 { self.strong() } else { self.body_type().into() };
        let each = |(r, row): (usize, &Vec<String>)| {
            self.piece(|p| {
                let y = if r == 0 { line(p, &t.header, 0.0, &|_| self.label_type().into()) } else { 0.0 };
                y + max(line(p, row, y, &words), l)
            })
        };
        t.rows.iter().enumerate().map(each).collect()
    }

    /// A matrix: its title and its columns' label, then the table.
    pub(super) fn matrix(&self, whole: &'a Block, b: &Matrix) -> Vec<Item<'a>> {
        if b.cols.heads.is_empty() || b.cells.is_empty() {
            return Vec::new();
        }
        let heads: Vec<&String> = [&b.title, &b.cols.label].into_iter().filter(|h| !kotlin::is_blank(h)).collect();
        let mut pieces = Vec::new();
        if !heads.is_empty() {
            pieces.push(self.piece(|p| heads.iter().fold(0.0, |y, h| y + self.over(p, h, y))));
        }
        pieces.extend(self.table(&table_of(b)));
        vec![Item::new(pieces).of(whole)]
    }
}
