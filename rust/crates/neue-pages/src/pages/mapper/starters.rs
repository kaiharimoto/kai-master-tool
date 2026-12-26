//! The starter table (`MapperPage.kt`, `MapperCompare.kt`'s `StarterOddsLine`): every engine card and pair, what each reaches,
//! how often it is opened, and what it is worth, with the exact chance of opening one over them.

use std::rc::Rc;

use neue_core::duel::effects::goldfish::words::{count, pct};
use neue_core::duel::mapper::board_query::{self, BoardPreset, Ranked};
use neue_core::duel::mapper::compare::paired;
use neue_core::duel::mapper::mapper_words;
use neue_core::duel::mapper::starter_odds;
use neue_core::duel::mapper::starter_table::Row;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::board::Zoned;
use super::{BEST, BOARDS, BODY, MEASURE, RUN_STARTERS, SIDE_BODY, STARTER, Sheet, ask_of};
use crate::cursor;
use crate::effects::Effects;
use crate::mapper::{Starters, StartersOf};
use crate::pages::rows::{List, hash, in_view};
use crate::pages::sheet::{GOES, PLAIN, PRIMARY};
use crate::parts;
use crate::shell::Room;

/// A starter's name in a press: its cards.
pub(super) fn key(cards: &[i32]) -> String {
    cards.iter().map(i32::to_string).collect::<Vec<_>>().join(",")
}

/// The boards a starter reaches by the weights on show, nothing narrowing them.
fn best(sheet: &Sheet<'_>, row: &Row) -> Vec<Ranked> {
    let library = &sheet.m.side().library;
    let boards: Vec<_> = row.ends.iter().filter_map(|key| library.by_key(key)).cloned().collect();
    let q = sheet.m.query();
    let plain = BoardPreset { filters: Vec::new(), uses: Vec::new(), avoids: Vec::new(), stale: true, ..q.clone() };
    board_query::rank(&boards, &plain)
}

/// `count(n)`: a long count with its thousands marked.
fn marked(n: i64) -> String {
    let digits: Vec<char> = n.to_string().chars().rev().collect();
    let groups: Vec<String> = digits.chunks(3).map(|c| c.iter().collect()).collect();
    groups.join(",").chars().rev().collect()
}

impl Sheet<'_> {
    /// `StartersTab`.
    pub fn starters_tab(&self, room: Room) -> Node {
        let m = self.m;
        let side = if m.first { "going first" } else { "going second" };
        let Some(table) = &m.side().starters else {
            let line = "Map the starters: every engine card alone, then every pair, each beside cards that do nothing, \
                        with the boards it reaches and how often it is opened.";
            let why = m.busy().then_some("A run is going");
            let act = self.flush(self.unless("Map the starters", PRIMARY, RUN_STARTERS, why));
            return parts::empty(self.kit, &format!("No starter table yet {side}."), line, Some(act));
        };
        let rows = m.starter_rows();
        let read = self.starters_read(&rows);
        let library = &m.side().library;
        let mut said = format!("{} starters, {} engine moves", rows.len(), marked(table.moves));
        if table.stopped {
            said.push_str(" · stopped before the end");
        }
        if table.stale(&library.deck, &library.library) {
            said.push_str(" · the deck changed since: map again");
        }
        let margin = if self.phone { 16.0 } else { 24.0 };
        let mut column = vec![
            self.padded(self.lines(&said, false, 2), margin, 10.0),
            self.gap(12.0),
            self.odds_line(&read, margin),
            self.gap(12.0),
        ];
        let chosen = m.starter.as_ref().and_then(|cards| rows.iter().find(|row| row.cards == *cards));
        let gutter = self.px(tokens().grid.gutter as f32);
        let beside = chosen.filter(|_| !self.phone);
        let width = room.width - beside.map_or(0, |_| self.px(380.0) + gutter);
        if !self.phone {
            let wide = |words: &str, dp: f32| self.faint(words).outside(vec![Modifier::Width(self.px(dp))]);
            let mark = cursor::focus_mark(self.kit, false);
            let head = vec![
                mark.outside(vec![Modifier::Padding(0, 0, self.px(8.0), 0)]),
                self.faint("Starter").weighted(1.0, true),
                wide("Opened", 72.0),
                wide("Boards", 64.0),
                wide("Only together", 110.0),
                wide("Without it", 88.0),
            ];
            let across = self.px(24.0);
            column.push(
                Node::row(0, Bias::START, head).outside(vec![
                    Modifier::FillMaxWidth,
                    Modifier::Padding(across, self.px(8.0), across, self.px(12.0)),
                ]),
            );
        }
        let print = self.app.held::<Effects>().map(|e| e.today(self.app).deck.fingerprint.clone()).unwrap_or_default();
        // Only the rows its box can show, which is no taller than the page.
        let one = |i: usize| self.starter_row(&rows[i], read.best[i].as_deref(), &print);
        let id = |i: usize| {
            let (row, read) = (&rows[i], &read.best[i]);
            let on = m.starter.as_ref() == Some(&row.cards);
            let said = (self.names(&row.cards), self.in_starters(row), read, self.without_words(row, &print));
            Some(hash((
                said,
                on,
                row.complete,
                row.cards.len(),
                row.ends.len(),
                row.together.len(),
                row.odds.to_bits(),
            )))
        };
        let of = hash((self.kit.density.to_bits(), self.kit.text_scale.to_bits(), self.phone));
        let heights = m.rows.tall(&List { name: "starters:rows", of, width, gap: 0 }, rows.len(), id, one);
        let from = self.app.scrolled(BODY).min(heights.iter().sum::<i32>() - room.height).max(0);
        // Where the box stops is not known here, so what it could show at either is laid out.
        let view = (from, self.app.scrolled(BODY).max(0) + room.height);
        let list = Node::column(0, Bias::START, in_view(&heights, 0, view, one)).with(Modifier::FillMaxWidth);
        let reach = Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(BODY));
        if self.lying() {
            // The page scrolls, and the starters are as high as it.
            let high = Modifier::Height(room.height);
            column.push(list.outside(vec![Modifier::FillMaxWidth, high, reach]).named(BODY));
            return Node::column(0, Bias::START, column).with(Modifier::FillMaxWidth);
        }
        column.push(list.outside(vec![Modifier::FillMaxWidth, reach]).named(BODY).weighted(1.0, true));
        let column = Node::column(0, Bias::START, column).with(Modifier::FillMaxHeight);
        let mut panes = vec![column.with(Modifier::Width(width))];
        panes.extend(beside.map(|row| {
            let pad = self.px(24.0);
            let inside = self.starter_inspector(row).outside(vec![Modifier::Padding(pad, pad, pad, pad)]);
            self.scrolled(inside, SIDE_BODY).outside(vec![Modifier::Width(self.px(380.0))])
        }));
        Node::row(gutter, Bias::START, panes).with(Modifier::FillMaxSize)
    }

    /// What the tab says of its rows, read once for the files, the query, the written effects, the deck and its groups.
    fn starters_read(&self, rows: &[Row]) -> Rc<Starters> {
        let (m, b) = (self.m, &self.app.builder);
        let effects = self.app.held::<Effects>();
        let of: StartersOf = (
            m.revision,
            m.first,
            m.query().clone(),
            effects.map_or(0, |e| e.revision),
            b.cards.cards().as_ptr().addr(),
            b.deck.main.clone(),
            b.groups.clone(),
        );
        if let Some((was, read)) = &*m.starters.borrow()
            && *was == of
        {
            return read.clone();
        }
        let library = &m.side().library;
        let read = ask_of(1, m.query()).read();
        let odds = effects.and_then(|effects| {
            let kit = effects.kit(self.app);
            let main: Vec<i32> = b.deck.main.iter().map(|id| kit.canonical(id.0)).collect();
            let odds = starter_odds::of(rows, library, &main, &*read.passes)?;
            Some(format!(
                "Opening a mapped starter that reaches {}: {} going first, {} going second — counted exactly over \
                 every hand. Singles and pairs only, so at least this.",
                read.name,
                pct(odds.first),
                pct(odds.second)
            ))
        });
        let group = |code: i32| self.group_name(code);
        let audit = starter_odds::audit(rows, library, &*read.passes, &group, &|code| self.name(code));
        let best = |row: &Row| {
            let best = best(self, row);
            best.first().map(|r| format!("Best: {}", mapper_words::traits(&r.entry.traits, None)))
        };
        let read = Rc::new(Starters { best: rows.iter().map(best).collect(), odds, audit });
        *m.starters.borrow_mut() = Some((of, read.clone()));
        read
    }

    /// `StarterOddsLine`: the exact chance of opening a starter that reaches the ask, what the groups say otherwise, and
    /// each card's worth without it.
    fn odds_line(&self, starters: &Starters, margin: f32) -> Node {
        let m = self.m;
        let ask = ask_of(1, m.query());
        let read = ask.read();
        let mut said: Vec<Node> = starters.odds.iter().map(|words| self.words(words)).collect();
        said.extend(starters.audit.iter().take(4).map(|words| self.words(words)));
        let words = match m.without() {
            None => format!(
                "Without it: each engine card's copies cut one at a time for a blank, the same hands dealt, and the \
                 hands that lose {} counted.",
                read.name
            ),
            Some(w) => {
                let other = if w.first == m.first { "" } else { " (the other side)" };
                format!("Without it: on {} hands each, {}{other}.", count(w.hands), w.ask)
            }
        };
        let act = if m.without().is_none() { "Measure each card" } else { "Measure again" };
        let act = self.unless(act, PLAIN, MEASURE, m.busy().then_some("A run is going"));
        said.push(self.line(10.0, vec![self.quiet(&words).weighted(1.0, true), act]));
        self.padded(self.column(6.0, said).with(Modifier::FillMaxWidth), margin, 10.0)
    }

    /// The name of the group a card is in.
    fn group_name(&self, code: i32) -> Option<String> {
        let groups = &self.app.builder.groups.groups;
        let id = groups.group_of(CardId(code))?;
        groups.groups.iter().find(|group| group.id == id).map(|group| group.name.clone())
    }

    /// `withoutWords`: a starter's worth without a copy of it; nothing when that was not measured on this deck and side.
    fn without_words(&self, row: &Row, print: &str) -> String {
        let measured = self.m.without().filter(|w| w.first == self.m.first && w.print == print);
        let [card] = row.cards[..] else { return String::new() };
        let of = measured.and_then(|w| w.rows.iter().find(|r| r.card == card));
        of.map(|r| paired::points(-r.worth())).unwrap_or_default()
    }

    /// Whether a starter of one card is in a group the person calls their starters.
    fn in_starters(&self, row: &Row) -> bool {
        let [card] = row.cards[..] else { return false };
        self.group_name(card).is_some_and(|name| kotlin::contains_ignore_case(&name, "starter"))
    }

    /// `StarterRowView`.
    fn starter_row(&self, row: &Row, best: Option<&str>, print: &str) -> Node {
        let chosen = self.m.starter.as_ref() == Some(&row.cards);
        let without = self.without_words(row, print);
        let named = self.in_starters(row);
        let mut line = Vec::new();
        if !self.phone {
            line.push(cursor::focus_mark(self.kit, chosen));
        }
        let art = if self.phone { 30.0 } else { 34.0 };
        line.extend(row.cards.iter().map(|id| self.board_card(&Zoned::up(*id), art, false)));
        let words = format!("{}{}", self.names(&row.cards), if named { "  · in Starters" } else { "" });
        let mut said = vec![if chosen { self.medium(&words, Some(2)) } else { self.lines(&words, false, 2) }];
        said.extend(best.map(|best| self.lines(best, true, 1)));
        if self.phone {
            let mut words = format!("Opened {} · {} boards", pct(row.odds), row.ends.len());
            if !row.together.is_empty() {
                words.push_str(&format!(" · {} only together", row.together.len()));
            }
            if !without.is_empty() {
                words.push_str(&format!(" · without it {without}"));
            }
            said.push(self.words(&words));
        }
        if !row.complete {
            said.push(self.quiet("Not searched to the end: there may be more"));
        }
        line.push(Node::column(0, Bias::START, said).weighted(1.0, true));
        if !self.phone {
            let wide = |words: &str, dp: f32| self.lines(words, false, 1).outside(vec![Modifier::Width(self.px(dp))]);
            let together = if row.cards.len() > 1 { row.together.len().to_string() } else { String::new() };
            line.extend([
                wide(&pct(row.odds), 72.0),
                wide(&row.ends.len().to_string(), 64.0),
                wide(&together, 110.0),
                wide(&without, 88.0),
            ]);
        }
        let (across, down) = (self.px(if self.phone { 16.0 } else { 24.0 }), self.px(8.0));
        self.row(8.0, line).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Press(Press::new(format!("{STARTER}{}", key(&row.cards))).caption("Read")),
            Modifier::Padding(across, down, across, down),
        ])
    }

    /// `StarterInspector`: a starter in full, and its best boards.
    pub fn starter_inspector(&self, row: &Row) -> Node {
        let m = self.m;
        let art = row.cards.iter().map(|id| self.board_card(&Zoned::up(*id), 72.0, false)).collect();
        let side = if m.first { "going first" } else { "going second" };
        let fodder = if row.fodder.is_empty() {
            "nothing else".to_string()
        } else {
            let names: Vec<String> = row.fodder.iter().map(|id| self.name(*id)).collect();
            format!("{}, which do nothing", names.join(", "))
        };
        let end = if row.complete { "." } else { ", not searched to the end." };
        let about = format!(
            "Opened in {} of hands {side}. Mapped beside {fodder}: {} boards{end}",
            pct(row.odds),
            row.ends.len()
        );
        let mut page =
            vec![self.title(&self.names(&row.cards), 3), Node::row(self.px(8.0), Bias::START, art), self.words(&about)];
        let best = best(self, row);
        if best.is_empty() {
            let why = "None of its boards is in the library: it was kept only as the best of each field.";
            page.push(self.quiet(why));
        } else {
            page.push(self.label("Its best boards, by your weights"));
            for r in best.iter().take(4) {
                let pad = self.px(8.0);
                let inside = vec![
                    self.field_strip(&r.entry.cards, 32.0, 7, true),
                    self.words(&mapper_words::traits(&r.entry.traits, None)),
                ];
                page.push(self.column(4.0, inside).outside(vec![
                    Modifier::FillMaxWidth,
                    Modifier::Press(Press::new(format!("{BEST}{}", r.entry.key)).caption("Read")),
                    Modifier::Padding(pad, pad, pad, pad),
                ]));
            }
        }
        if row.cards.len() > 1 {
            page.push(self.words(&if row.together.is_empty() {
                "Neither card adds a board the other does not make alone.".to_string()
            } else {
                format!(
                    "{} of its boards neither card makes alone: what each extends in the other.",
                    row.together.len()
                )
            }));
        }
        page.push(self.flush(self.act("Its boards in the library", GOES, BOARDS)));
        self.column(16.0, page).with(Modifier::FillMaxWidth)
    }
}
