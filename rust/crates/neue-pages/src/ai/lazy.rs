//! A list of which only what is on show is made and measured (`LazyColumn`), however long it is.

use std::cell::Cell;
use std::collections::HashMap;

use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, INFINITY, Modifier, Node, measure};

/// Where a list is scrolled to.
#[derive(Default)]
pub(super) struct Lazy {
    /// The row at its top, and how many pixels of it are above.
    place: Cell<(usize, i32)>,
    /// Whether its end was on show when it was last drawn.
    ended: Cell<bool>,
}

impl Lazy {
    /// The row `at` at the top (`scrollToItem`), as near to it as the list's end lets it be.
    pub fn to(&self, at: usize) {
        self.place.set((at, 0));
        self.ended.set(false);
    }

    /// Moved `pixels` down. Whether it was.
    pub fn scrolled(&self, pixels: f32) -> bool {
        let (at, into) = self.place.get();
        let by = pixels.round() as i32;
        if by == 0 || (by > 0 && self.ended.get()) || (by < 0 && (at, into) == (0, 0)) {
            return false;
        }
        self.place.set((at, into.saturating_add(by)));
        true
    }

    /// The same in a box no taller than its rows have need of (`weight(1f, fill = false)`).
    pub fn fitted(
        &self,
        named: (&Kit, &str),
        size: (i32, i32),
        rows: (usize, i32),
        row: impl Fn(usize) -> Node,
    ) -> Node {
        self.laid(named, size, rows, row, true)
    }

    /// `count` rows, `between` pixels apart, in a box called `name` of `width` × `height` pixels.
    pub fn draw(
        &self,
        (kit, name): (&Kit, &str),
        (width, height): (i32, i32),
        rows: (usize, i32),
        row: impl Fn(usize) -> Node,
    ) -> Node {
        self.laid((kit, name), (width, height), rows, row, false)
    }

    fn laid(
        &self,
        (kit, name): (&Kit, &str),
        (width, height): (i32, i32),
        (count, between): (usize, i32),
        row: impl Fn(usize) -> Node,
        fits: bool,
    ) -> Node {
        let mut made: HashMap<usize, (Node, i32)> = HashMap::new();
        let within = Constraints { max_height: INFINITY, min_height: 0, ..Constraints::up_to(width, 0) };
        let mut size = |i: usize| {
            let row_of = || {
                let row = row(i);
                let tall = measure(&row, within).bounds.height;
                (row, tall)
            };
            made.entry(i).or_insert_with(row_of).1
        };
        let last = count.saturating_sub(1);
        let (mut at, mut into) = self.place.get();
        at = at.min(last);
        // Back over the rows there is room for above, and never past the first.
        let back = |size: &mut dyn FnMut(usize) -> i32, (mut at, mut into): (usize, i32)| {
            while into < 0 && at > 0 {
                at -= 1;
                into += size(at) + between;
            }
            (at, into.max(0))
        };
        let mut ended = true;
        if count > 0 {
            (at, into) = back(&mut size, (at, into));
            while at < last && into >= size(at) + between {
                into -= size(at) + between;
                at += 1;
            }
            let mut foot = -into;
            for i in at..=last {
                foot += size(i) + if i == last { 0 } else { between };
                if foot > height {
                    ended = false;
                    break;
                }
            }
            if ended {
                (at, into) = back(&mut size, (at, into - (height - foot)));
            }
        }
        self.place.set((at, into));
        self.ended.set(ended);
        let (mut y, mut places, mut rows) = (-into, Vec::new(), Vec::new());
        for i in at..count {
            if y >= height {
                break;
            }
            let tall = size(i);
            places.push((0, y));
            rows.push(i);
            y += tall + between;
        }
        let shown = rows.into_iter().filter_map(|i| Some(made.remove(&i)?.0));
        let shown = shown.map(|row| row.outside(vec![Modifier::WidthIn(0, width)])).collect();
        // At its top and its end at once, all of them have room.
        let tall = if fits && ended && (at, into) == (0, 0) { (y - between).min(height) } else { height };
        Node::place(places, shown).outside(vec![
            Modifier::Named(name.into()),
            Modifier::Width(width),
            Modifier::Height(tall.max(0)),
            Modifier::ScrollClip(kit.px(crate::builder::SCROLL_REACH)),
        ])
    }
}
