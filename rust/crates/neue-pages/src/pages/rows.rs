//! A long list inside a page that scrolls whole: every row is measured once and kept, and a frame makes only the rows it can
//! show, with the room of the rest. A page with such a list in it is laid out twice, first with room in the list's place, for
//! where the list stands.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use neue_kit::layout::{Constraints, Modifier, Node, measure};

use super::sheet::tall;

/// Up to this many rows a list is laid out whole.
const WHOLE: usize = 40;

/// What `of` is told apart by.
pub(crate) fn hash(of: impl Hash) -> u64 {
    let mut hash = DefaultHasher::new();
    of.hash(&mut hash);
    hash.finish()
}

/// One list: its name, what its heights stand on, how wide its rows are, and what lies between two, in pixels.
pub(crate) struct List {
    pub name: &'static str,
    pub of: u64,
    pub width: i32,
    pub gap: i32,
}

/// What a list's heights stand on, and each row's by what it is kept under.
type Heights = (u64, HashMap<u64, i32>);

/// The heights of every long list of a page, and where each stands while the page is laid out.
#[derive(Default)]
pub(crate) struct Rows {
    heights: RefCell<HashMap<&'static str, Heights>>,
    /// How high the page's view is, once it is known where its lists stand.
    view: Cell<Option<i32>>,
    asked: RefCell<Vec<&'static str>>,
    at: RefCell<HashMap<&'static str, i32>>,
}

impl Rows {
    /// The page `make` makes, `size` pixels, its long lists laid out where they are in view.
    pub fn page(&self, size: (i32, i32), make: impl Fn() -> Node) -> Node {
        self.view.set(None);
        self.asked.take();
        let first = make();
        if self.asked.borrow().is_empty() {
            return first;
        }
        let placed = measure(&first, Constraints::fixed(size.0, size.1));
        let stands = |name: &&'static str| Some((*name, placed.whole(name)?[1] as i32));
        *self.at.borrow_mut() = self.asked.borrow().iter().filter_map(stands).collect();
        self.view.set(Some(size.1));
        let page = make();
        self.view.set(None);
        page
    }

    /// The rows of `list`, to stand in a column `list.gap` apart. `id` says what a row's height is kept under, or nothing for
    /// one that is measured each time.
    pub fn list(
        &self,
        list: &List,
        many: usize,
        id: impl Fn(usize) -> Option<u64>,
        row: impl Fn(usize) -> Node,
    ) -> Vec<Node> {
        if many <= WHOLE {
            return (0..many).map(row).collect();
        }
        let heights = self.tall(list, many, id, &row);
        let Some(view) = self.view.get() else {
            self.asked.borrow_mut().push(list.name);
            let whole = heights.iter().map(|tall| tall + list.gap).sum::<i32>() - list.gap;
            return vec![Node::space().outside(vec![Modifier::FillMaxWidth, Modifier::Height(whole)]).named(list.name)];
        };
        let top = self.at.borrow().get(list.name).copied().unwrap_or(0);
        in_view(&heights, list.gap, (-top, view - top), row)
    }

    /// How tall each row is.
    pub fn tall(
        &self,
        list: &List,
        many: usize,
        id: impl Fn(usize) -> Option<u64>,
        row: impl Fn(usize) -> Node,
    ) -> Vec<i32> {
        let of = hash((list.of, list.width));
        let mut all = self.heights.borrow_mut();
        let (was, kept) = all.entry(list.name).or_default();
        if *was != of {
            *was = of;
            *kept = HashMap::new();
        }
        let mut look = |i: usize| {
            let measured = || tall(&row(i), list.width);
            id(i).map_or_else(measured, |id| *kept.entry(id).or_insert_with(measured))
        };
        (0..many).map(&mut look).collect()
    }
}

/// Of rows this tall, `gap` apart: the ones that stand between `from` and `to` down them, and the room of the rest.
pub(crate) fn in_view(heights: &[i32], gap: i32, (from, to): (i32, i32), row: impl Fn(usize) -> Node) -> Vec<Node> {
    let mut nodes = Vec::new();
    // The room of rows one after another: their heights and the gaps between them.
    let mut room = 0;
    let mut hidden = 0;
    let close = |nodes: &mut Vec<Node>, room: &mut i32, hidden: &mut usize| {
        if *hidden > 0 {
            nodes.push(Node::space().with(Modifier::Height(*room - gap)));
        }
        (*room, *hidden) = (0, 0);
    };
    let mut top = 0;
    for (i, tall) in heights.iter().enumerate() {
        if top + tall <= from || top >= to {
            room += tall + gap;
            hidden += 1;
        } else {
            close(&mut nodes, &mut room, &mut hidden);
            nodes.push(row(i));
        }
        top += tall + gap;
    }
    close(&mut nodes, &mut room, &mut hidden);
    nodes
}

#[cfg(test)]
mod tests {
    use neue_kit::layout::Bias;

    use super::*;

    fn row(i: usize) -> Node {
        let tall = 10 + (i as i32 * 7) % 13;
        Node::space().outside(vec![Modifier::Height(tall), Modifier::Width(50)]).named(format!("row:{i}"))
    }

    fn page(rows: &Rows, by: i32, many: usize, made: &Cell<usize>) -> Node {
        let list = List { name: "rows", of: 1, width: 100, gap: 3 };
        rows.page((100, 200), || {
            let one = |i: usize| {
                made.set(made.get() + 1);
                row(i)
            };
            let mut parts = vec![Node::space().with(Modifier::Height(45)).named("head")];
            parts.extend(rows.list(&list, many, |i| Some(i as u64), one));
            parts.push(Node::space().with(Modifier::Height(30)).named("foot"));
            Node::column(3, Bias::START, parts).outside(vec![
                Modifier::Width(100),
                Modifier::Height(200),
                Modifier::VerticalScrolled(0, by),
            ])
        })
    }

    /// What of a page is in view, and where.
    fn seen(page: &Node) -> Vec<(String, [f32; 4])> {
        let mut all = measure(page, Constraints::fixed(100, 200)).targets("");
        all.retain(|(_, at)| at[1] < at[3]);
        all
    }

    /// Wherever it is scrolled, what is in view stands as it does with every row laid out.
    #[test]
    fn what_is_in_view_stands_as_it_does_in_the_whole_list() {
        let (rows, made) = (Rows::default(), Cell::new(0));
        let whole = |by: i32| {
            let mut parts = vec![Node::space().with(Modifier::Height(45)).named("head")];
            parts.extend((0..300).map(row));
            parts.push(Node::space().with(Modifier::Height(30)).named("foot"));
            let page = Node::column(3, Bias::START, parts).outside(vec![
                Modifier::Width(100),
                Modifier::Height(200),
                Modifier::VerticalScrolled(0, by),
            ]);
            seen(&page)
        };
        for by in [0, 1, 44, 45, 46, 300, 2_111, 5_400, 9_999] {
            assert_eq!(seen(&page(&rows, by, 300, &made)), whole(by), "scrolled by {by}");
        }
    }

    #[test]
    fn a_row_is_made_again_only_where_it_is_in_view() {
        let (rows, made) = (Rows::default(), Cell::new(0));
        page(&rows, 0, 1_000, &made);
        assert!(made.get() < 1_030, "{} made: each once, and those in view", made.get());
        made.set(0);
        page(&rows, 5_000, 1_000, &made);
        assert!((5..30).contains(&made.get()), "{} made", made.get());
        // A short one is whole, and laid out once.
        made.set(0);
        page(&rows, 0, WHOLE, &made);
        assert_eq!(made.get(), WHOLE);
    }
}
