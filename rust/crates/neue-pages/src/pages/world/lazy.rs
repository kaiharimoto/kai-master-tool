//! A list as long as it likes, of which only what is near the view is laid out (`LazyColumn`): a guide of a million words
//! opens as fast as a note. The rest is room as tall as those rows are thought to be, till they are seen.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};

/// Up to this many rows are measured at once, so a list of an ordinary length is as tall as it is from the first.
#[allow(dead_code)] // The Library's (R7.6c).
pub(super) const AT_ONCE: usize = 300;

/// How tall the rows of one list are.
#[derive(Default)]
struct Rows {
    /// What they are the rows of, and how wide they were laid out.
    of: u64,
    tall: Vec<i32>,
    seen: Vec<bool>,
    /// How many were taken from its front before these.
    gone: u64,
    /// How far what is in view was moved by rows over it that were not as tall as was thought.
    moved: i32,
}

/// Every list's rows, by the list's name.
#[derive(Default)]
pub(super) struct Lazy(RefCell<HashMap<String, Rows>>);

/// One list to be laid out.
pub(super) struct List<'a> {
    /// What the box it scrolls in is called.
    pub name: &'a str,
    /// Its size in the page.
    pub size: (i32, i32),
    /// Room before its first row, after its last and at each side.
    pub pad: (i32, i32, i32),
    /// How many rows it has.
    pub many: usize,
    /// How far down it is scrolled.
    pub at: i32,
    /// Up to how many rows it is measured whole.
    pub at_once: usize,
    /// How many rows were ever taken from its front: those left keep their height.
    pub gone: u64,
    /// The last row is another each time.
    pub loose: bool,
}

impl Lazy {
    /// The list as a node: `of` is another when its rows are, `thought` how tall a row not yet seen is thought to be, and `row`
    /// draws one, asked for each no more than once.
    pub fn column(
        &self,
        list: &List<'_>,
        of: impl Hash,
        thought: impl Fn(usize) -> i32,
        mut row: impl FnMut(usize) -> Node,
    ) -> Node {
        let (width, view) = (list.size.0 - 2 * list.pad.2, list.size.1);
        let mut hash = DefaultHasher::new();
        (of, width).hash(&mut hash);
        let mut all = self.0.borrow_mut();
        let rows = all.entry(list.name.to_string()).or_default();
        let gone = usize::try_from(list.gone.saturating_sub(rows.gone)).unwrap_or(usize::MAX);
        if rows.of != hash.finish() || gone > rows.tall.len() || rows.tall.len() - gone > list.many {
            *rows = Rows { of: hash.finish(), gone: list.gone, ..Rows::default() };
        } else {
            rows.tall.drain(..gone);
            rows.seen.drain(..gone);
            rows.gone = list.gone;
        }
        rows.tall.extend((rows.tall.len()..list.many).map(&thought));
        rows.seen.resize(list.many, false);
        let mut look = |rows: &mut Rows, i: usize| {
            let node = row(i);
            if !rows.seen[i] {
                rows.seen[i] = true;
                rows.tall[i] = measure(&node, Constraints::up_to(width.max(0), INFINITY)).bounds.height;
            }
            node
        };
        // Those made to be measured are the ones drawn.
        let mut made: HashMap<usize, Node> = HashMap::new();
        if list.many <= list.at_once {
            for i in 0..list.many {
                if !rows.seen[i] {
                    made.insert(i, look(rows, i));
                }
            }
        }
        let whole = list.pad.0 + rows.tall.iter().sum::<i32>() + list.pad.1;
        let top = list.at.min(whole - view).max(0);
        // Where each was thought to stand, which is what it is scrolled by; half a view more over what is in sight and as much
        // under it, and under it as many as fill the view however short they turn out.
        let mut y = list.pad.0;
        let (mut before, mut drawn, mut first, mut under) = (0, Vec::new(), None, 0);
        for i in 0..list.many {
            let was = rows.tall[i];
            if y + was <= top - view / 2 {
                before += was;
                y += was;
                continue;
            }
            if y >= top + view + view / 2 && under >= view + view / 2 {
                break;
            }
            first.get_or_insert(i);
            drawn.push(made.remove(&i).unwrap_or_else(|| look(rows, i)));
            if y + was <= top {
                rows.moved += rows.tall[i] - was;
            } else {
                under += rows.tall[i];
            }
            y += was;
        }
        let shown = first.map_or(0, |first| (first..first + drawn.len()).map(|i| rows.tall[i]).sum());
        let after = rows.tall.iter().sum::<i32>() - before - shown;
        if let Some(last) = rows.seen.last_mut().filter(|_| list.loose) {
            *last = false;
        }
        let room = |tall: i32| Node::space().with(Modifier::Height(tall.max(0)));
        let mut lines = vec![room(before)];
        lines.extend(drawn);
        lines.push(room(after));
        let (above, below, side) = list.pad;
        Node::column(0, Bias::START, lines).outside(vec![
            Modifier::Width(list.size.0),
            Modifier::Height(view),
            Modifier::Named(list.name.to_string()),
            Modifier::VerticalScrolled(0, list.at),
            Modifier::Padding(side, above, side, below),
        ])
    }

    /// Where row `i` of a list begins, as far down as it is scrolled for that.
    #[allow(dead_code)] // The Library's (R7.6c).
    pub fn top_of(&self, name: &str, i: usize) -> Option<i32> {
        let all = self.0.borrow();
        let rows = all.get(name)?;
        (i <= rows.tall.len()).then(|| rows.tall[..i].iter().sum())
    }

    /// How far a list is to be scrolled for what is in view to stay where it was, since it was last asked.
    #[allow(dead_code)] // The Library's (R7.6c).
    pub fn moved(&self, name: &str) -> i32 {
        self.0.borrow_mut().get_mut(name).map_or(0, |rows| std::mem::take(&mut rows.moved))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(at: i32, many: usize) -> List<'static> {
        List { name: "l", size: (100, 200), pad: (10, 10, 0), many, at, at_once: AT_ONCE, gone: 0, loose: false }
    }

    /// The rows drawn, by the numbers they are called.
    fn drawn(node: &Node) -> Vec<String> {
        let placed = measure(node, Constraints::fixed(100, 200));
        placed.targets("row:").into_iter().map(|(name, _)| name[4..].to_string()).collect()
    }

    fn of(lazy: &Lazy, list: &List<'_>, thought: i32, tall: i32) -> Node {
        let row = |i: usize| Node::space().outside(vec![Modifier::Named(format!("row:{i}")), Modifier::Height(tall)]);
        lazy.column(list, "rows", |_| thought, row)
    }

    #[test]
    fn a_short_list_is_all_measured_and_a_long_one_only_where_it_is_looked_at() {
        let lazy = Lazy::default();
        of(&lazy, &list(0, 300), 5, 20);
        assert_eq!(lazy.top_of("l", 300), Some(6_000));
        let lazy = Lazy::default();
        let node = of(&lazy, &list(0, 10_000), 20, 20);
        // Those the view clips whole are no targets: ten of twenty in two hundred, less what the room before takes.
        assert_eq!(drawn(&node).first().map(String::as_str), Some("0"));
        assert!(node.children.len() < 25, "{} rows made", node.children.len());
        let node = of(&lazy, &list(100_010, 10_000), 20, 20);
        assert_eq!(drawn(&node).first().map(String::as_str), Some("4995"), "half a view more over it");
        assert_eq!(lazy.moved("l"), 0);
        // Shorter than was thought, they fill the view all the same.
        let lazy = Lazy::default();
        assert!(of(&lazy, &list(0, 10_000), 100, 10).children.len() > 30);
    }

    #[test]
    fn what_is_in_view_stays_as_the_rows_over_it_are_seen() {
        let lazy = Lazy::default();
        of(&lazy, &list(50_010, 10_000), 10, 30);
        // Ten rows of half a view over it, each twenty taller than was thought.
        assert_eq!(lazy.moved("l"), 200);
        assert_eq!(lazy.moved("l"), 0, "said once");
        assert_eq!(lazy.top_of("l", 5_000), Some(50_200));
    }

    #[test]
    fn rows_taken_from_the_front_and_put_at_the_end_leave_the_rest_their_height() {
        let lazy = Lazy::default();
        of(&lazy, &list(0, 4), 10, 30);
        // Two more at the end, one gone from the front: only the new ones are measured.
        let made = std::cell::Cell::new(0);
        let row = |_: usize| {
            made.set(made.get() + 1);
            Node::space().with(Modifier::Height(50))
        };
        lazy.column(&List { gone: 1, ..list(10_000, 1_000) }, "rows", |_| 7, row);
        assert_eq!(lazy.top_of("l", 3), Some(90));
        assert_eq!(lazy.top_of("l", 4), Some(97));
        // Fewer than there were, and none said to be gone: they are others.
        of(&lazy, &List { gone: 1, ..list(0, 2) }, 10, 20);
        assert_eq!(lazy.top_of("l", 2), Some(40));
        // The last of a list that is loose is measured each time.
        of(&lazy, &List { gone: 1, loose: true, ..list(0, 2) }, 10, 20);
        of(&lazy, &List { gone: 1, loose: true, ..list(0, 2) }, 10, 60);
        assert_eq!(lazy.top_of("l", 2), Some(80));
    }

    #[test]
    fn a_list_of_other_rows_or_another_width_is_measured_again() {
        let lazy = Lazy::default();
        of(&lazy, &list(0, 3), 10, 30);
        assert_eq!(lazy.top_of("l", 3), Some(90));
        let row = |_: usize| Node::space().with(Modifier::Height(7));
        lazy.column(&list(0, 3), "others", |_| 10, row);
        assert_eq!(lazy.top_of("l", 3), Some(21));
        assert_eq!(lazy.top_of("l", 4), None);
        assert_eq!(lazy.top_of("none", 0), None);
    }
}
