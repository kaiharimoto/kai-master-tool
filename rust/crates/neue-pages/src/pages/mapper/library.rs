//! The library of boards (`MapperPage.kt`): what to ask of a board in one press and how to see the answer, the boards in
//! sections a reader can name, at three densities or as a map of two traits, the weights and filters, and beside them the
//! board chosen.
//!
//! A library may hold thousands of boards. Every line's height is measured once for a width and a density, and only those in
//! sight are drawn.

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::duel::effects::goldfish::words::count;
use neue_core::duel::mapper::board_library::BoardEntry;
use neue_core::duel::mapper::board_query::{AI, BoardPreset, Ranked};
use neue_core::duel::mapper::board_read::{HEADS, MORE_IS_BETTER};
use neue_core::duel::mapper::mapper_view::{self, Moment, Order};
use neue_core::duel::mapper::mapper_words;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_kit::kit::Role;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;

use super::charts::{Mark, board_points};
use super::{
    ASK, AT_LEAST, BOARD, BODY, BOUND, CHECK, DELETE, NAME, NAME_CANCEL, NAME_FIELD, NAME_SAVE, OFF, ONLY, ORDER, OWN,
    PLOT, PLOT_X, PLOT_Y, PRESET, QUERY_BODY, RUN, SHOW, SIDE_BODY, STALE, Sheet, TUNE, WEIGH,
};
use crate::cursor;
use crate::mapper::Show;
use crate::pages::sheet::{CHOSEN, OPENS, PLAIN, PRIMARY, tall, whole};
use crate::parts;
use crate::shell::Room;

/// The numbers a row shows (`TABLE_HEADS`).
const TABLE_HEADS: [&str; 7] = ["interruptions", "negates", "removal", "handInterruptions", "bodies", "set", "hand"];

/// The bounds a query may have, in order.
pub(super) fn bounds() -> Vec<&'static str> {
    MORE_IS_BETTER.iter().copied().chain(["bodies"]).collect()
}

/// A trait's weight in the query.
pub(super) fn weight(q: &BoardPreset, head: &str) -> f64 {
    q.weights.0.iter().find(|(h, _)| h == head).map_or(0.0, |(_, w)| *w)
}

/// A bound's least, 0 when there is none.
pub(super) fn least(q: &BoardPreset, head: &str) -> i32 {
    q.filters.iter().find(|f| f.head == head).and_then(|f| f.min).map_or(0, whole)
}

/// `trim(x)`: a number without the nothing after its point.
fn trim(x: f64) -> String {
    if x.fract() == 0.0 { whole(x).to_string() } else { kotlin::double_to_string(x) }
}

/// `weightWords(w)`.
fn weight_words(w: f64) -> String {
    if w == 0.0 {
        "—".to_string()
    } else if w > 0.0 {
        format!("more ×{}", trim(w))
    } else {
        format!("less ×{}", trim(-w))
    }
}

/// What narrows the library, each in words, in the order [`narrowed`] takes them off.
pub(super) fn narrowings(q: &BoardPreset, name: &dyn Fn(i32) -> String) -> Vec<String> {
    let filters = q.filters.iter().map(|f| {
        let mut words = String::new();
        if let Some(min) = f.min {
            words.push_str(&format!("At least {}", mapper_view::unit(&f.head, whole(min), None)));
        }
        if let Some(max) = f.max.map(whole) {
            words.push_str(&match f.min {
                Some(_) => format!(", at most {max}"),
                None => format!("At most {}", mapper_view::unit(&f.head, max, None)),
            });
        }
        words
    });
    let uses = q.uses.iter().map(|id| format!("With {}", name(*id)));
    let avoids = q.avoids.iter().map(|id| format!("Without {}", name(*id)));
    let stale = q.stale.then(|| "Stale shown".to_string());
    filters.chain(uses).chain(avoids).chain(stale).collect()
}

/// The query without the narrowing at `at`.
pub(super) fn narrowed(q: &BoardPreset, at: usize) -> BoardPreset {
    let mut q = BoardPreset { id: String::new(), name: String::new(), ..q.clone() };
    let (filters, uses, avoids) = (q.filters.len(), q.uses.len(), q.avoids.len());
    if at < filters {
        q.filters.remove(at);
    } else if at < filters + uses {
        q.uses.remove(at - filters);
    } else if at < filters + uses + avoids {
        q.avoids.remove(at - filters - uses);
    } else {
        q.stale = false;
    }
    q
}

/// One thing in the library's list (`Item`).
#[derive(Debug, Clone)]
enum Item {
    /// What a section's boards share, and how many there are.
    Heading(String, usize),
    /// A board and its place in the order.
    Board(Box<Ranked>, usize),
}

/// The list and the heights of its lines, kept while nothing they stand on moves.
#[derive(Default)]
pub(super) struct Kept {
    list: RefCell<Option<(ListOf, Rc<Vec<Item>>)>>,
    lines: RefCell<Option<(LinesOf, Rc<Lines>)>>,
}

/// What a list was cut from: the ordered boards, the order, whether it is coarse, and the weights.
type ListOf = (Rc<Vec<Ranked>>, Order, bool, Vec<(String, f64)>, bool);
/// What the lines were measured for: the list, their width, how they are drawn, and the text's size.
type LinesOf = (Rc<Vec<Item>>, i32, Show, bool, u32);

/// The lines of a grid or a table: what stands on each, and where.
struct Lines {
    /// The items of each line, by their places in the list.
    of: Vec<(usize, usize)>,
    /// Where each begins, and the end after the last.
    tops: Vec<i32>,
    /// How wide a line's cells are.
    cells: Vec<i32>,
}

impl Kept {
    /// Where the board called `key` stands in what was last drawn: its line's top and foot, in the list's own pixels.
    pub fn stands(&self, key: &str) -> Option<(i32, i32)> {
        let lines = self.lines.borrow();
        let ((list, ..), lines) = lines.as_ref()?;
        let at = list.iter().position(|item| matches!(item, Item::Board(r, _) if r.entry.key == key))?;
        let line = lines.of.iter().position(|(from, to)| (*from..*to).contains(&at))?;
        Some((lines.tops[line], lines.tops[line + 1]))
    }
}

impl Sheet<'_> {
    /// `LibraryTab`: what is asked, the boards, and the one chosen beside them.
    pub(super) fn library_tab(&self, kept: &Kept, room: Room, moment: Moment) -> Node {
        let m = self.m;
        let boards = m.ordered();
        let gutter = self.px(tokens().grid.gutter as f32);
        let mut panes = Vec::new();
        let mut width = room.width;
        if !self.phone && m.tuning {
            let wide = self.px(280.0);
            panes.push(self.scrolled(self.query_panel(), QUERY_BODY).outside(vec![Modifier::Width(wide)]));
            width -= wide + gutter;
        }
        let chosen = m.selected.as_deref().filter(|_| !self.phone).and_then(|key| m.side().library.by_key(key));
        let beside = chosen.map(|e| {
            let pad = self.px(24.0);
            let inside = self.board_inspector(e).outside(vec![Modifier::Padding(pad, pad, pad, pad)]);
            self.scrolled(inside, SIDE_BODY).outside(vec![Modifier::Width(self.px(380.0))])
        });
        if beside.is_some() {
            width -= self.px(380.0) + gutter;
        }
        let above = vec![
            self.ask_bar(boards.len(), width),
            if moment == Moment::Uncounted { self.uncounted_note() } else { self.depth_strip() },
        ];
        let taken: i32 = above.iter().map(|node| tall(node, width)).sum();
        let mut column = above;
        if self.lying() {
            // The page scrolls, and the boards are as high as it.
            let list = self.boards(kept, &boards, (width, room.height));
            column.push(list.outside(vec![Modifier::FillMaxWidth, Modifier::Height(room.height)]));
            return Node::column(0, Bias::START, column).with(Modifier::FillMaxWidth);
        }
        let list = self.boards(kept, &boards, (width, (room.height - taken).max(0)));
        column.push(list.outside(vec![Modifier::FillMaxWidth]).weighted(1.0, true));
        let column = Node::column(0, Bias::START, column).with(Modifier::FillMaxHeight);
        panes.push(column.with(Modifier::Width(width)));
        panes.extend(beside);
        Node::row(gutter, Bias::START, panes).with(Modifier::FillMaxSize)
    }

    /// `UncountedNote`: said once over the library while no dealt hands were counted on it.
    fn uncounted_note(&self) -> Node {
        let words = "How often each board is made waits on dealt hands: the starter table found them, a run of hands \
                     counts them.";
        let mut row = vec![self.words(words).weighted(1.0, true)];
        if !self.phone {
            row.push(self.act("Map hands", PRIMARY, RUN));
        }
        self.padded(self.row(12.0, row), self.margin(), 10.0)
    }

    /// Whether it is a phone lying down, whose page scrolls (`lyingDown`).
    pub(super) fn lying(&self) -> bool {
        parts::lying(self.app)
    }

    fn margin(&self) -> f32 {
        if self.phone { 16.0 } else { 24.0 }
    }

    /// `AskBar`: what to ask of a board in one press, what narrows the library, the order and how it is shown, `width` pixels wide.
    fn ask_bar(&self, boards: usize, width: i32) -> Node {
        let (m, q) = (self.m, self.m.query());
        let asked = mapper_view::ask_of(&q.weights.0);
        let mut asks = vec![self.label("Lead with")];
        for (i, ask) in mapper_view::asks().iter().enumerate() {
            let on = asked.as_ref().is_some_and(|asked| asked.id == ask.id);
            let style = neue_kit::kit::ActionStyle { toggled: Some(on), ..PLAIN };
            asks.push(self.said(&ask.name, style, format!("{ASK}{i}"), &ask_words(ask)));
        }
        let own = if asked.is_none() { format!("Your own: {}", your_own(q)) } else { "Your own".to_string() };
        let style = neue_kit::kit::ActionStyle { toggled: Some(asked.is_none()), ..PLAIN };
        asks.push(self.said(&own, style, OWN, "Set the weights yourself"));
        let first = if self.phone {
            let name = "scroll:across:mapper:asks";
            self.row(6.0, asks)
                .outside(vec![Modifier::FillMaxWidth, Modifier::HorizontalScrolled(self.app.scrolled(name))])
                .named(name)
        } else {
            asks.push(Node::space().with(Modifier::Width(self.px(6.0))));
            let style = neue_kit::kit::ActionStyle { toggled: Some(m.tuning), ..PLAIN };
            asks.push(self.act("Weights and filters", style, TUNE));
            asks.extend(self.cap(&[DeskAction::MapperTune]));
            self.flow((6.0, 6.0), asks)
        };
        let mut narrow = vec![self.lines(&self.count_words(boards), false, 1)];
        if let Some(only) = &m.only {
            narrow.push(self.said(&only.words, CHOSEN, ONLY, "Show every board"));
        }
        for (i, words) in narrowings(q, &|id| self.name(id)).iter().enumerate() {
            narrow.push(self.said(words, CHOSEN, format!("{OFF}{i}"), "Take off"));
        }
        if self.phone {
            narrow.push(self.act("Weights and filters", OPENS, TUNE));
        }
        let shown = m.show(boards, self.phone);
        let orders = Order::ENTRIES.map(Order::words);
        let last = if self.phone {
            let options = [Show::Overview, Show::Cards];
            let words = options.map(Show::words);
            let at = options.iter().position(|show| *show == shown);
            let order = self.choice_menu(m.order.words(), ORDER, "order", Modifier::FillMaxWidth);
            // The two are said by their places among all four.
            let row = |(i, words): (usize, &str)| {
                let on = at == Some(i);
                let place = Show::ALL.iter().position(|show| *show == options[i]).unwrap_or(0);
                self.kit.chosen_word(words, on, on).pressing(Press::new(format!("{SHOW}{place}")))
            };
            let ways = self.kit.across(0, words.into_iter().enumerate().map(row).collect());
            self.line(8.0, vec![order.weighted(1.0, true), ways])
        } else {
            let at = Order::ENTRIES.iter().position(|order| *order == m.order);
            let mut order = vec![self.label("Order"), self.choice_row(at, &orders, ORDER)];
            order.extend(self.cap(&[DeskAction::MapperOrder]));
            let at = Show::ALL.iter().position(|show| *show == shown);
            let mut show = vec![self.label("Show"), self.choice_row(at, &Show::ALL.map(Show::words), SHOW)];
            show.extend(self.cap(&[DeskAction::MapperDenser, DeskAction::MapperLooser]));
            // Beside a board's own pane there is no room for both: the ways to show them had no width.
            parts::ends(self.kit, width - 2 * self.px(self.margin()), self.px(8.0), order, Node::space(), show)
        };
        let parts = vec![first, self.flow((10.0, 8.0), narrow), last];
        let bar = self.padded(self.column(10.0, parts), self.margin(), 10.0);
        Node::column(0, Bias::START, vec![bar, self.gap(12.0)]).with(Modifier::FillMaxWidth)
    }

    /// `countWords`: "27 boards · 2 unbeaten", with those left out said.
    fn count_words(&self, boards: usize) -> String {
        let n = |n: usize| count(i32::try_from(n).unwrap_or(i32::MAX));
        let mut said = format!("{} {}", n(boards), if boards == 1 { "board" } else { "boards" });
        let front = self.m.ranked().iter().filter(|r| r.front).count();
        if front > 0 {
            said.push_str(&format!(" · {front} unbeaten"));
        }
        let hidden = self.m.side().library.boards.len().saturating_sub(boards);
        if hidden > 0 {
            said.push_str(&format!(" · {} left out", n(hidden)));
        }
        said
    }

    // ---- the weights and filters ------------------------------------------------------------------------------------

    /// `QueryPanel`: what the library is chosen by.
    pub fn query_panel(&self) -> Node {
        let (m, q) = (self.m, self.m.query());
        let mut head = vec![self.label("Weights and filters").weighted(1.0, true)];
        if !self.phone {
            head.push(self.act("Fold away", PLAIN, TUNE));
        }
        let mut page = vec![self.line(0.0, head), self.presets()];
        if q.by == AI && !kotlin::is_blank(&q.why) {
            page.push(self.words(&format!("{}: {}", self.app.assistant(), q.why)));
        }
        let mut weights = vec![
            self.label("Weights"),
            self.quiet("Right: more is better. Left: less is. Nothing ranks a board until you say what you want."),
        ];
        // What is asked stands above what is not.
        let (some, none): (Vec<&str>, Vec<&str>) = HEADS.iter().copied().partition(|h| weight(q, h) != 0.0);
        weights.extend(some.into_iter().chain(none).map(|head| {
            let (w, words) = (weight(q, head), mapper_words::head(head, None));
            let ends = (w <= -2.0, w >= 2.0);
            let amount = self.amount(&weight_words(w), &format!("{WEIGH}{head}:"), &words, ends, false);
            self.line(0.0, vec![self.lines(&words, w == 0.0, 1).weighted(1.0, true), amount])
        }));
        page.push(self.column(6.0, weights).with(Modifier::FillMaxWidth));
        let mut least_of = vec![self.label("At least")];
        least_of.extend(bounds().into_iter().map(|head| {
            let (n, words) = (least(q, head), mapper_words::head(head, None));
            let amount = self.amount(&n.to_string(), &format!("{BOUND}{head}:"), &words, (n <= 0, n >= 9), true);
            self.line(0.0, vec![self.lines(&words, n == 0, 1).weighted(1.0, true), amount])
        }));
        page.push(self.column(6.0, least_of).with(Modifier::FillMaxWidth));
        page.push(self.card_rules());
        let toggle = self.kit.toggle(q.stale, "", false);
        let toggle = toggle.pressing(Press::labelled(STALE, "Show stale boards"));
        page.push(self.line(10.0, vec![self.words("Show stale boards").weighted(1.0, true), toggle]));
        let library = &m.side().library;
        if library.boards.len() > library.live().len() && !m.busy() {
            page.push(self.flush(self.act("Play every line again on the deck as it is", PLAIN, CHECK)));
        }
        let (across, down) = if self.phone { (0, 0) } else { (self.px(20.0), self.px(16.0)) };
        self.column(16.0, page)
            .with(Modifier::FillMaxWidth)
            .outside(vec![Modifier::Padding(across, down, across, down)])
    }

    /// `PresetPicker`: chosen from a menu, saved under a name, deleted.
    fn presets(&self) -> Node {
        let (m, q) = (self.m, self.m.query());
        let all = m.presets().all();
        let chosen = all.iter().find(|p| p.id == q.id && !q.id.is_empty());
        let value = chosen.map_or("Your own".to_string(), |p| self.preset_words(p));
        let mut said = vec![self.label("Preset"), self.choice_menu(&value, PRESET, "preset", Modifier::FillMaxWidth)];
        if let Some(name) = &m.naming {
            let field = self.field(NAME_FIELD, name, None, "Name it", Modifier::FillMaxWidth);
            let why = kotlin::is_blank(name).then_some("Name it first");
            let row = vec![self.act("Cancel", PLAIN, NAME_CANCEL), self.unless("Save", PRIMARY, NAME_SAVE, why)];
            said.extend([field, self.flush(self.row(6.0, row))]);
        } else {
            let mut row = vec![self.act("Save as a preset", OPENS, NAME)];
            if chosen.is_some_and(|p| p.id != BoardPreset::default_preset().id) {
                row.push(self.act("Delete it", PLAIN, DELETE));
            }
            said.push(self.flush(self.row(12.0, row)));
        }
        self.column(6.0, said).with(Modifier::FillMaxWidth)
    }

    /// A preset's name, Ai's said as Ai's.
    pub fn preset_words(&self, p: &BoardPreset) -> String {
        preset_words(p, self.app.assistant())
    }

    /// `CardRules`: the cards boards must use, or must not.
    fn card_rules(&self) -> Node {
        let q = self.m.query();
        let mut said = vec![self.label("Cards")];
        if q.uses.is_empty() && q.avoids.is_empty() {
            said.push(self.quiet(
                "Right-click a card on a board (hold it, with a finger) for only the boards with it, or without it.",
            ));
        }
        let from = q.filters.len();
        let words = narrowings(q, &|id| self.name(id));
        let rules = words.iter().enumerate().skip(from).take(q.uses.len() + q.avoids.len());
        let rules = rules.map(|(i, words)| self.said(words, CHOSEN, format!("{OFF}{i}"), "Take off"));
        said.push(self.flush(self.flow_top((6.0, 6.0), rules.collect())));
        self.column(6.0, said).with(Modifier::FillMaxWidth)
    }

    // ---- the boards -------------------------------------------------------------------------------------------------

    /// `Boards`: the library as it is shown, in `room` pixels.
    fn boards(&self, kept: &Kept, boards: &Rc<Vec<Ranked>>, room: (i32, i32)) -> Node {
        if boards.is_empty() {
            let line = "Take a filter or a card off (their chips are over the library), or show the stale boards.";
            return parts::empty(self.kit, "No board passes.", line, None);
        }
        match self.m.show(boards.len(), self.phone) {
            Show::Map => self.plot(boards),
            show => {
                let list = self.list(kept, boards, show == Show::Overview);
                if show == Show::Rows { self.rows(kept, &list, room) } else { self.grid(kept, &list, show, room) }
            }
        }
    }

    /// `flatten`: the boards cut into sections a reader can name, a heading over each.
    fn list(&self, kept: &Kept, boards: &Rc<Vec<Ranked>>, coarse: bool) -> Rc<Vec<Item>> {
        let m = self.m;
        let weights = &m.query().weights.0;
        let counted = m.counted().is_some();
        if let Some(((of, order, was, by, with), list)) = &*kept.list.borrow()
            && Rc::ptr_eq(of, boards)
            && (*order, *was, *with) == (m.order, coarse, counted)
            && by == weights
        {
            return list.clone();
        }
        let mut at = 0;
        let mut out = Vec::new();
        for section in mapper_view::sections(boards, m.order, weights, coarse, &|e| m.share_of(e)) {
            if !section.title.is_empty() {
                out.push(Item::Heading(section.title, section.boards.len()));
            }
            for board in section.boards {
                out.push(Item::Board(Box::new(board), at));
                at += 1;
            }
        }
        let list = Rc::new(out);
        *kept.list.borrow_mut() = Some(((boards.clone(), m.order, coarse, weights.clone(), counted), list.clone()));
        list
    }

    /// The lines of a list `width` pixels wide, `across` cells to a line and a heading alone on its own, `between` pixels
    /// between two.
    fn lines_for(
        &self,
        kept: &Kept,
        list: &Rc<Vec<Item>>,
        show: Show,
        (width, cells, between): (i32, Vec<i32>, i32),
        node: &dyn Fn(&Item) -> Node,
    ) -> Rc<Lines> {
        let shares = self.m.counted().is_some();
        if let Some(((of, w, was, with, sp), lines)) = &*kept.lines.borrow()
            && Rc::ptr_eq(of, list)
            && (*w, *was, *with, *sp) == (width, show, shares, self.kit.sp(Role::Label).to_bits())
        {
            return lines.clone();
        }
        let mut of = Vec::new();
        let mut from = 0;
        while from < list.len() {
            let mut to = from + 1;
            if matches!(list[from], Item::Board(..)) {
                while to < list.len() && to - from < cells.len() && matches!(list[to], Item::Board(..)) {
                    to += 1;
                }
            }
            of.push((from, to));
            from = to;
        }
        let mut tops = vec![0];
        for (from, to) in &of {
            let alone = matches!(list[*from], Item::Heading(..));
            let tall = list[*from..*to]
                .iter()
                .enumerate()
                .map(|(i, item)| tall(&node(item), if alone { width } else { cells[i] }))
                .max()
                .unwrap_or(0);
            let top = tops[tops.len() - 1] + tall;
            tops.push(top + if tops.len() < of.len() { between } else { 0 });
        }
        let lines = Rc::new(Lines { of, tops, cells });
        let key = (list.clone(), width, show, shares, self.kit.sp(Role::Label).to_bits());
        *kept.lines.borrow_mut() = Some((key, lines.clone()));
        lines
    }

    /// Only the lines in sight of a list, in `room` pixels, scrolled as the page's own box is.
    fn in_sight(
        &self,
        list: &[Item],
        lines: &Lines,
        ((width, viewport), (left, top, foot), across): ((i32, i32), (i32, i32, i32), i32),
        node: &dyn Fn(&Item) -> Node,
    ) -> Node {
        let whole = lines.tops[lines.tops.len() - 1] + top + foot;
        let scroll = self.app.scrolled(BODY).clamp(0, (whole - viewport).max(0));
        let (mut at, mut nodes) = (Vec::new(), Vec::new());
        for (line, (from, to)) in lines.of.iter().enumerate() {
            let (above, below) = (lines.tops[line] + top, lines.tops[line + 1] + top);
            if below < scroll || above > scroll + viewport {
                continue;
            }
            let mut x = left;
            for (i, item) in list[*from..*to].iter().enumerate() {
                let wide = if matches!(item, Item::Heading(..)) { width - 2 * left } else { lines.cells[i] };
                nodes.push(node(item).outside(vec![Modifier::Width(wide)]));
                at.push((x, above));
                x += wide + across;
            }
        }
        let inside = Node::place(at, nodes).with(Modifier::FillMaxWidth).with(Modifier::Height(whole));
        inside
            .outside(vec![Modifier::FillMaxSize, Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(BODY))])
            .named(BODY)
    }

    /// `Heading`: what a section's boards share, and how many.
    fn heading(&self, title: &str, n: usize) -> Node {
        let many = if n == 1 { "1 board".to_string() } else { format!("{n} boards") };
        let start = if self.phone { self.px(4.0) } else { 0 };
        self.row(10.0, vec![self.label(title), self.faint(&many)])
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(start, self.px(12.0), 0, self.px(2.0))])
    }

    /// `BoardGrid`: tiles, a heading across the whole line over each section.
    fn grid(&self, kept: &Kept, list: &Rc<Vec<Item>>, show: Show, room: (i32, i32)) -> Node {
        let overview = show == Show::Overview;
        let least = match (overview, self.phone) {
            (true, true) => 104.0,
            (true, false) => 196.0,
            (false, _) => 300.0,
        };
        let (left, gap) = (self.px(if self.phone { 12.0 } else { 24.0 }), self.px(if overview { 8.0 } else { 12.0 }));
        let cells = parts::columns(room.0 - 2 * left, self.px(least), gap);
        let many = boards_of(list);
        let node = |item: &Item| match item {
            Item::Heading(title, n) => self.heading(title, *n),
            Item::Board(r, at) if overview => self.overview_tile(r, (*at, many)),
            Item::Board(r, at) => self.board_tile(r, (*at, many)),
        };
        let lines = self.lines_for(kept, list, show, (room.0 - 2 * left, cells, gap), &node);
        self.in_sight(list, &lines, (room, (left, self.px(4.0), self.px(24.0)), gap), &node)
    }

    /// A board read by a press, its shortest line played by a second (`boardTaps`).
    /// Which of how many it is is heard with it: many a board is another only by where its cards stand.
    fn board_press(node: Node, e: &BoardEntry, padding: Modifier, (at, of): (usize, usize)) -> Node {
        let press = Press::new(format!("{BOARD}{}", e.key)).caption("Read");
        node.outside(vec![Modifier::Press(press), padding]).is(Is::a(What::Button).place(at, of))
    }

    fn pad(&self, dp: f32) -> Modifier {
        let pad = self.px(dp);
        Modifier::Padding(pad, pad, pad, pad)
    }

    /// `BoardTile`: a board top to bottom in the order a player asks.
    fn board_tile(&self, r: &Ranked, (at, of): (usize, usize)) -> Node {
        let e = &r.entry;
        let leads = mapper_view::leads(&e.traits, &self.m.query().weights.0, LEADS);
        let head = vec![self.leads(&leads, true).weighted(1.0, true), self.place(at, self.is_chosen(e))];
        let mut tile = vec![
            Node::row(0, Bias::START, head).with(Modifier::FillMaxWidth),
            self.field_strip(&e.cards, 46.0, 6, true),
        ];
        tile.extend(self.share_bar(e, at));
        let rest = mapper_view::rest(&e.traits, &leads, None);
        if !rest.is_empty() {
            tile.push(self.lines(&format!("Also {rest}"), false, 2));
        }
        tile.push(self.footer(r));
        Self::board_press(self.column(10.0, tile).with(Modifier::FillMaxWidth), e, self.pad(14.0), (at, of))
    }

    fn is_chosen(&self, e: &BoardEntry) -> bool {
        self.m.selected.as_ref() == Some(&e.key)
    }

    /// `Place`: a tile's place in the order, the focus triangle before the one chosen.
    fn place(&self, at: usize, chosen: bool) -> Node {
        let number = self.kit.label(&format!("{:02}", at + 1), !chosen);
        self.row(4.0, vec![cursor::focus_mark(self.kit, chosen), number])
    }

    /// `OverviewTile`: the field, the numbers its section does not say, and its share.
    fn overview_tile(&self, r: &Ranked, place: (usize, usize)) -> Node {
        let e = &r.entry;
        let mut leads = mapper_view::leads(&e.traits, &self.m.query().weights.0, LEADS);
        if self.m.order == Order::Asked && !leads.is_empty() {
            leads.remove(0);
        }
        let mut row = vec![cursor::focus_mark(self.kit, self.is_chosen(e))];
        row.push(if self.phone {
            Node::space().weighted(1.0, true)
        } else {
            let short = |l: &mapper_view::Lead| {
                format!("{} {}", l.value, kotlin::lowercase(&mapper_words::short(&l.head, None)))
            };
            let words: Vec<String> = leads.iter().take(2).map(short).collect();
            self.label(&words.join("  ")).weighted(1.0, true)
        });
        if r.front && !self.phone {
            row.push(self.unbeaten());
        }
        row.extend(self.m.share_of(e).map(|share| self.lines(&mapper_view::pct(share), false, 1)));
        let (width, most) = if self.phone { (24.0, 3) } else { (32.0, 5) };
        let mut tile = vec![self.field_strip(&e.cards, width, most, false), self.line(6.0, row)];
        if r.front && self.phone {
            tile.push(self.unbeaten());
        }
        Self::board_press(self.column(6.0, tile).with(Modifier::FillMaxWidth), e, self.pad(8.0), place)
    }

    /// `ShareBar`: the share of hands; a press asks for the boards with at least this much.
    fn share_bar(&self, e: &BoardEntry, at: usize) -> Option<Node> {
        let share = self.m.share_of(e)?;
        let hands = format!("{} of hands", mapper_view::pct(share));
        let press = Press::new(format!("{AT_LEAST}{}", e.key)).caption("Boards with at least this much");
        let press = press.told(format!("{hands}, board {}", at + 1));
        let words = self.lines(&hands, false, 1);
        Some(self.row(10.0, vec![words]).outside(vec![Modifier::FillMaxWidth, Modifier::Press(press)]))
    }

    /// `Footer`: whether nothing beats it, whether it is stale, and its shortest line.
    fn footer(&self, r: &Ranked) -> Node {
        let mut row = Vec::new();
        if r.front {
            row.push(self.unbeaten());
        }
        if r.entry.stale {
            row.push(self.label("Stale"));
        }
        row.push(Node::space().weighted(1.0, true));
        if let Some(n) = mapper_view::shortest(&r.entry) {
            row.push(self.faint(&if n == 1 { "1 move".to_string() } else { format!("{n} moves") }));
        }
        self.line(8.0, row)
    }

    /// `BoardRows`: a line a board, the numbers asked for first and in ink.
    fn rows(&self, kept: &Kept, list: &Rc<Vec<Item>>, room: (i32, i32)) -> Node {
        let q = self.m.query();
        let (asked, other): (Vec<&str>, Vec<&str>) = TABLE_HEADS.iter().copied().partition(|h| weight(q, h) != 0.0);
        let heads: Vec<&str> = asked.into_iter().chain(other).collect();
        let wide = |node: Node, dp: f32| node.outside(vec![Modifier::Width(self.px(dp))]);
        let (margin, after) = (self.px(24.0), vec![Modifier::Padding(0, 0, self.px(8.0), 0)]);
        let mut head = vec![
            cursor::focus_mark(self.kit, false).outside(after.clone()),
            wide(self.faint("#"), 40.0),
            self.faint("Field").weighted(1.0, true),
        ];
        head.extend(heads.iter().map(|h| {
            let says = Press::hold().caption(mapper_words::head(h, None));
            let words = self.kit.label(&mapper_words::short(h, None), weight(q, h) == 0.0);
            wide(Node::stack((Bias::START, Bias::START), vec![words]).pressing(says), 56.0)
        }));
        head.extend([wide(self.faint("Hands"), 120.0), wide(self.faint("Moves"), 52.0)]);
        let head = self
            .row(0.0, head)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(margin, self.px(8.0), margin, self.px(12.0))]);
        let many = boards_of(list);
        let node = |item: &Item| match item {
            Item::Heading(title, n) => self.heading(title, *n).outside(vec![Modifier::Padding(margin, 0, margin, 0)]),
            Item::Board(r, at) => {
                let e = &r.entry;
                let chosen = self.is_chosen(e);
                let mut field = vec![self.field_strip(&e.cards, 28.0, 9, true)];
                if r.front {
                    field.push(self.unbeaten());
                }
                let mut row = vec![
                    cursor::focus_mark(self.kit, chosen).outside(after.clone()),
                    wide(self.kit.label(&format!("{:02}", at + 1), !chosen), 40.0),
                    self.row(8.0, field).weighted(1.0, true),
                ];
                row.extend(heads.iter().map(|h| {
                    let asked = weight(q, h) != 0.0;
                    let words = match e.traits.get(h).map(whole) {
                        None => "—".to_string(),
                        Some(0) if !asked => "·".to_string(),
                        Some(v) => v.to_string(),
                    };
                    wide(if asked { self.medium(&words, Some(1)) } else { self.lines(&words, true, 1) }, 56.0)
                }));
                let share = self.m.share_of(e);
                let hands = share.map_or("—".to_string(), mapper_view::pct);
                let moves = mapper_view::shortest(e).map_or("—".to_string(), |n| n.to_string());
                row.extend([
                    wide(self.lines(&hands, share.is_none(), 1), 120.0),
                    wide(self.lines(&moves, false, 1), 52.0),
                ]);
                let down = self.px(6.0);
                Self::board_press(
                    self.row(0.0, row).with(Modifier::FillMaxWidth),
                    e,
                    Modifier::Padding(margin, down, margin, down),
                    (*at, many),
                )
            }
        };
        let taken = tall(&head, room.0);
        let lines = self.lines_for(kept, list, Show::Rows, (room.0, vec![room.0], 0), &node);
        let view = (room.0, (room.1 - taken).max(0));
        let list = self.in_sight(list, &lines, (view, (0, 0, self.px(24.0)), 0), &node);
        Node::column(0, Bias::START, vec![head, list.weighted(1.0, true)]).with(Modifier::FillMaxSize)
    }

    // ---- the map ----------------------------------------------------------------------------------------------------

    /// `BoardPlot`: two traits across and up, every board a square at its point, and those at the chosen point under it.
    fn plot(&self, boards: &[Ranked]) -> Node {
        let m = self.m;
        let points = points(boards, &m.plot);
        let of = |r: &Ranked| place_of(r, &m.plot);
        let at = m.selected.as_ref().and_then(|key| boards.iter().find(|r| r.entry.key == *key)).map(of);
        let (max_x, max_y) = most_of(&points);
        let most = points.iter().map(|p| p.boards.len()).max().unwrap_or(1);
        let head = |h: &str| mapper_words::head(h, None);
        let menu = |value: &str, name: &str, what: &str| {
            self.choice_menu(&head(value), name, what, Modifier::Width(self.px(180.0)))
        };
        let axes = vec![
            self.label("Up"),
            menu(&m.plot.1, PLOT_Y, "trait up"),
            self.label("Across"),
            menu(&m.plot.0, PLOT_X, "trait across"),
        ];
        let figures = vec![self.faint(&max_y.to_string()), self.faint("0")];
        let figures = Node::column_along(0, neue_kit::layout::Along::Between, Bias::START, figures);
        let marks: Vec<Mark> = points
            .iter()
            .map(|p| Mark { at: p.at, count: p.boards.len(), unbeaten: p.boards.iter().any(|r| r.front) })
            .collect();
        let draws = board_points(self.kit, marks, ((max_x, max_y), most, at));
        // A press anywhere is the nearest point's: a cell for each whole number, each of them pressed for itself.
        let line = |y: i32| {
            let cell = |x: i32| {
                let here = points.iter().find(|p| p.at == (x, y)).map_or(0, |p| p.boards.len());
                let told = format!("Read, {} {x}, {} {y}, {here} here", head(&m.plot.0), head(&m.plot.1));
                Node::space()
                    .with(Modifier::FillMaxHeight)
                    .pressing(Press::new(format!("{PLOT}{x}:{y}")).caption("Read").told(told))
                    .weighted(1.0, true)
            };
            Node::row(0, Bias::START, (0..=max_x).map(cell).collect()).with(Modifier::FillMaxWidth).weighted(1.0, true)
        };
        let cells = Node::column(0, Bias::START, (0..=max_y).rev().map(line).collect());
        let chart = cells.outside(vec![Modifier::FillMaxHeight, Modifier::Draw(draws)]);
        let chart = Node::row(
            0,
            Bias::START,
            vec![
                figures.outside(vec![Modifier::FillMaxHeight, Modifier::Width(self.px(24.0))]),
                chart.weighted(1.0, true),
            ],
        );
        let across = vec![self.faint("0"), self.faint(&max_x.to_string())];
        let across = Node::row_along(0, neue_kit::layout::Along::Between, Bias::CENTER, across)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(self.px(24.0), 0, 0, 0)]);
        let about = "A square is every board at that point, larger where there are more; filled where one is unbeaten.";
        let mut page = vec![
            self.row(8.0, axes),
            chart.with(Modifier::FillMaxWidth).weighted(1.0, true),
            across,
            self.quiet(about),
        ];
        if let Some(here) = at.and_then(|at| points.iter().find(|p| p.at == at)) {
            let (x, y) = here.at;
            let lower = |h: &str| kotlin::lowercase(&head(h));
            let words = format!("{} at {} {x}, {} {y}", here.boards.len(), lower(&m.plot.0), lower(&m.plot.1));
            page.push(self.label(&words));
            let mut row: Vec<Node> = here
                .boards
                .iter()
                .take(4)
                .enumerate()
                .map(|(i, r)| {
                    let mark = cursor::focus_mark(self.kit, self.is_chosen(&r.entry));
                    let strip = self.field_strip(&r.entry.cards, 30.0, 6, true);
                    Self::board_press(self.row(4.0, vec![mark, strip]), &r.entry, self.pad(8.0), (i, here.boards.len()))
                })
                .collect();
            if here.boards.len() > 4 {
                row.push(self.faint(&format!("+{}", here.boards.len() - 4)));
            }
            page.push(self.row(12.0, row));
        }
        self.column(12.0, page).with(Modifier::FillMaxSize).outside(vec![self.pad(20.0)])
    }
}

/// How many numbers a board leads with (`MapperView.leads`' own number).
const LEADS: usize = 3;

/// How many boards stand in `list`, its headings left out.
fn boards_of(list: &[Item]) -> usize {
    list.iter().filter(|item| matches!(item, Item::Board(..))).count()
}

/// The boards at one point of the map.
pub(super) struct Point<'a> {
    /// Across, and up.
    pub at: (i32, i32),
    pub boards: Vec<&'a Ranked>,
}

fn place_of(r: &Ranked, plot: &(String, String)) -> (i32, i32) {
    let of = |h: &str| whole(r.entry.traits.get(h).unwrap_or(0.0));
    (of(&plot.0), of(&plot.1))
}

/// The points of the map, in the order first met.
pub(super) fn points<'a>(boards: &'a [Ranked], plot: &(String, String)) -> Vec<Point<'a>> {
    let mut out: Vec<Point<'a>> = Vec::new();
    for r in boards {
        let at = place_of(r, plot);
        match out.iter_mut().find(|p| p.at == at) {
            Some(p) => p.boards.push(r),
            None => out.push(Point { at, boards: vec![r] }),
        }
    }
    out
}

/// How far the map goes, at least 1 each way.
fn most_of(points: &[Point<'_>]) -> (i32, i32) {
    let most = |of: fn(&Point<'_>) -> i32| points.iter().map(of).max().unwrap_or(1).max(1);
    (most(|p| p.at.0), most(|p| p.at.1))
}

/// The board a press at `x`, `y` of the map reads: the first of the nearest point.
pub(super) fn nearest(boards: &[Ranked], plot: &(String, String), (x, y): (i32, i32)) -> Option<String> {
    let points = points(boards, plot);
    let far = |p: &Point<'_>| (p.at.0 - x).pow(2) + (p.at.1 - y).pow(2);
    points.iter().min_by_key(|p| far(p)).map(|p| p.boards[0].entry.key.clone())
}

/// `yourOwn(q)`: the two heaviest weights in a few words.
fn your_own(q: &BoardPreset) -> String {
    let mut weights: Vec<&(String, f64)> = q.weights.0.iter().filter(|(_, w)| *w != 0.0).collect();
    weights.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    let one = |(h, w): &&(String, f64)| {
        let less = if *w < 0.0 { " less" } else { "" };
        format!("{} ×{}{less}", mapper_view::label(h, 2, None), trim(w.abs()))
    };
    let said: Vec<String> = weights.iter().take(2).map(one).collect();
    if said.is_empty() { "nothing asked".to_string() } else { said.join(", ") }
}

/// `askWords(a)`: what an ask weighs.
fn ask_words(ask: &BoardPreset) -> String {
    let mut weights: Vec<&(String, f64)> = ask.weights.0.iter().collect();
    weights.sort_by(|a, b| b.1.total_cmp(&a.1));
    let one = |(h, w): &&(String, f64)| format!("{} ×{}", mapper_view::label(h, 2, None), trim(*w));
    weights.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// See [`Sheet::preset_words`].
pub(super) fn preset_words(p: &BoardPreset, ai: &str) -> String {
    if p.by == AI { format!("{} · {ai}'s", p.name) } else { p.name.clone() }
}
