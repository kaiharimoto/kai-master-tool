//! Every card on one shared axis (`ShootoutAxis.kt`): each card's worth in each situation against the same scale, a row a card,
//! with the rule at zero running unbroken down each column, so two numbers are read against each other at a glance.

use neue_core::shootout::bench::shootout_results::{Behind, CardCell, CardResult, ShootoutResults};
use neue_core::shootout::bench::shootout_words as words;
use neue_core::shootout::model::ratings::Estimate;
use neue_core::shootout::model::trial::Stratum;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::results::behind;
use super::{Sheet, charts, of};

/// The scale the plots share: `half` points either side of zero, a tick every `step`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Axis {
    half: f64,
    step: f64,
}

/// The least it reaches, and what it is rounded up to.
const LEAST: f64 = 10.0;
const ROUND: f64 = 5.0;

impl Axis {
    fn new(half: f64) -> Self {
        let step = if half <= 15.0 {
            5.0
        } else if half <= 30.0 {
            10.0
        } else {
            20.0
        };
        Axis { half, step }
    }

    /// The axis for `estimates` alike: the widest value or 80 % range end any of them reaches, rounded up. The thin 95 %
    /// lines run off the edge sooner than every card shrinks to fit the noisiest one.
    pub fn from(estimates: impl IntoIterator<Item = Estimate>) -> Self {
        let reach = estimates.into_iter().fold(LEAST, |most, e| {
            let (from, to) = e.range80();
            most.max(e.value.abs()).max(from.abs()).max(to.abs())
        });
        Axis::new((reach / ROUND).ceil() * ROUND)
    }

    /// The results': every card, draw and pair a hand has shown.
    pub fn of(r: &ShootoutResults) -> Self {
        let cells = r.cards.iter().flat_map(|row| row.cells.iter().chain(&row.drawn));
        let shown = cells.filter(|(_, cell)| cell.trials > 0).map(|(_, cell)| cell.estimate);
        Axis::from(shown.chain(r.pairs.iter().map(|pair| pair.estimate)))
    }

    fn ticks(self) -> Vec<f64> {
        let first = -(self.half / self.step).floor() * self.step;
        std::iter::successors(Some(first), |at| Some(at + self.step)).take_while(|at| *at <= self.half + 1e-9).collect()
    }

    /// Where `v` stands across, 0 to 1, held at the ends.
    pub fn x(self, v: f64) -> f32 {
        ((v / self.half).clamp(-1.0, 1.0) * 0.5 + 0.5) as f32
    }
}

/// Between two ticks' numbers, in dp.
const TICKS_APART: f32 = 6.0;

/// Which ticks' numbers are written and where, `wide` each: zero always, then outward from it, and none that would touch one
/// written already.
fn written(axis: Axis, wide: &[i32], room: i32, gap: i32) -> Vec<(usize, i32)> {
    let ticks = axis.ticks();
    let place = |i: usize| {
        let at = (axis.x(ticks[i]) * room as f32 - wide[i] as f32 / 2.0) as i32;
        at.clamp(0, (room - wide[i]).max(0))
    };
    let zero = ticks.iter().position(|t| *t == 0.0).unwrap_or(0);
    let mut order: Vec<usize> = (0..ticks.len()).collect();
    order.sort_by_key(|i| i.abs_diff(zero));
    let mut shown: Vec<(usize, i32)> = Vec::new();
    for i in order {
        let x = place(i);
        let clear = |(j, at): &(usize, i32)| x >= at + wide[*j] + gap || *at >= x + wide[i] + gap;
        if shown.iter().all(clear) {
            shown.push((i, x));
        }
    }
    // Read from left to right, whichever was written first.
    shown.sort_unstable();
    shown
}

/// `AxisTicks`: the axis's numbers under a column's head, each at its place.
fn ticks(kit: &Kit, axis: Axis) -> Node {
    let kit = kit.clone();
    let height = kit.px(16.0);
    Node::build((Bias::START, Bias::START), move |given| {
        let said: Vec<String> = axis.ticks().iter().map(|t| words::points(*t)).collect();
        let said: Vec<&str> = said.iter().map(|t| t.strip_suffix(".0").unwrap_or(t)).collect();
        let wide: Vec<i32> = said.iter().map(|t| kit.width_of(t, Role::Label)).collect();
        let shown = written(axis, &wide, given.max_width, kit.px(TICKS_APART));
        let labels = shown.iter().map(|(i, _)| kit.label(said[*i], true)).collect();
        Node::place(shown.iter().map(|(_, x)| (*x, 0)).collect(), labels)
    })
    .outside(vec![Modifier::FillMaxWidth, Modifier::Height(height)])
}

/// The plot's columns, in dp: the card's name, none where it stands over its row; each number's; and one more copy's.
#[derive(Debug, Clone, Copy)]
pub(super) struct Columns {
    pub name: Option<f32>,
    pub value: f32,
    pub next: f32,
}

/// Between two situations, between a number and its plot, and a row's height, in dp.
const APART: f32 = 16.0;
const BESIDE: f32 = 8.0;
pub(super) const ROW: f32 = 26.0;

/// What a press on a cell of a plot opens, and what the cursor says of it.
pub(super) type Opens = (Behind, String);

impl Sheet<'_> {
    /// `PlotCell`: a press on the upper half opens the opening hand's hands, on the lower the draw's.
    pub fn plot(
        &self,
        axis: Axis,
        (open, opens): (Option<Estimate>, Option<Opens>),
        (draw, draws): (Option<Estimate>, Option<Opens>),
    ) -> Node {
        let half = |opens: Option<Opens>| {
            let press = opens.map(|(of, caption)| {
                let called = self.whose(&of).map(|whose| format!("{caption}, {whose}"));
                Modifier::Press(Press { called, ..Press::new(behind(&of)).caption(caption) })
            });
            Node::space().outside(std::iter::once(Modifier::FillMaxWidth).chain(press).collect()).weighted(1.0, true)
        };
        let mut halves = vec![half(opens)];
        halves.extend(draw.is_some().then(|| half(draws)));
        Node::column(0, Bias::START, halves).with(charts::plot_cell(self.kit, axis, open, draw))
    }

    /// `CardsPlot`: a head for each situation with its ticks, then the cards by group, each group by its worth in the first
    /// situation.
    pub fn cards_plot(
        &self,
        r: &ShootoutResults,
        strata: &[Stratum],
        axis: Axis,
        columns: Columns,
        called: &[(i32, Stratum)],
    ) -> Node {
        let kit = self.kit;
        let room = |dp: f32| Node::space().with(Modifier::Width(self.px(dp)));
        let mut head = Vec::new();
        if let Some(name) = columns.name {
            let label = vec![kit.label("Card", true)];
            head.push(Node::stack((Bias::START, Bias::CENTER), label).with(Modifier::Width(self.px(name))));
        }
        for (i, stratum) in strata.iter().enumerate() {
            if i > 0 {
                head.push(room(APART));
            }
            head.push(room(columns.value + BESIDE));
            let under = ticks(kit, axis).outside(vec![Modifier::Padding(0, self.px(2.0), 0, 0)]);
            let words = vec![kit.label(words::stratum(*stratum), false), under];
            head.push(Node::column(0, Bias::START, words).weighted(1.0, true));
            let more = Node::stack((Bias::END, Bias::END), vec![kit.label("1 more", true)]);
            head.push(more.with(Modifier::Width(self.px(columns.next + BESIDE))));
        }
        let head = Node::row(0, Bias::END, head)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, 0, 0, self.px(4.0))]);
        let mut page = vec![head, Node::space().with(Modifier::Height(self.px(tokens().grid.unit as f32)))];
        let mut group: Option<&str> = None;
        for row in sorted(&r.cards, strata.first().copied()) {
            if group != Some(&row.role) {
                page.push(self.group_row(&row.role, strata.len(), axis, columns));
                group = Some(&row.role);
            }
            page.push(self.card_row(row, strata, axis, columns, called));
        }
        Node::column(0, Bias::START, page)
    }

    /// `RoleRow`: a group's name over its cards, the rule at zero carried on through it.
    fn group_row(&self, role: &str, situations: usize, axis: Axis, columns: Columns) -> Node {
        let label = self.kit.label(role, false);
        let Some(name) = columns.name else {
            return label.outside(vec![Modifier::Padding(0, self.px(12.0), 0, self.px(4.0))]);
        };
        let room = |dp: f32| Node::space().with(Modifier::Width(self.px(dp)));
        let label = Node::stack((Bias::START, Bias::START), vec![label]);
        let mut row =
            vec![label.outside(vec![Modifier::Width(self.px(name)), Modifier::Padding(0, 0, 0, self.px(6.0))])];
        for i in 0..situations {
            if i > 0 {
                row.push(room(APART));
            }
            row.push(room(columns.value + BESIDE));
            let plot = self.plot(axis, (None, None), (None, None));
            row.push(plot.outside(vec![Modifier::FillMaxHeight]).weighted(1.0, true));
            row.push(room(columns.next + BESIDE));
        }
        Node::row(0, Bias::END, row).outside(vec![Modifier::FillMaxWidth, Modifier::Height(self.px(30.0))])
    }

    /// `CardPlotRow`: a card, called or not, its number in each situation, its ranges and what one more copy is worth.
    fn card_row(
        &self,
        row: &CardResult,
        strata: &[Stratum],
        axis: Axis,
        columns: Columns,
        called: &[(i32, Stratum)],
    ) -> Node {
        let kit = self.kit;
        let is_called = |stratum: Stratum| called.contains(&(row.card, stratum));
        let name = self.numbered(row.card);
        let name = if strata.iter().any(|s| is_called(*s)) {
            self.medium(&name, Some(1))
        } else {
            self.lines(&name, false, 1)
        };
        let name = self.row(6.0, vec![name.weighted(1.0, true), kit.label(&format!("×{}", row.copies), true)]);
        let mut line = Vec::new();
        let mut page = Vec::new();
        if let Some(wide) = columns.name {
            line.push(name.outside(vec![Modifier::Width(self.px(wide)), Modifier::Padding(0, 0, self.px(10.0), 0)]));
        } else {
            page.push(name.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, self.px(6.0), 0, 0)]));
        }
        let room = |dp: f32| Node::space().with(Modifier::Width(self.px(dp)));
        let held = |node: Option<Node>, dp: f32| {
            Node::stack((Bias::END, Bias::CENTER), node.into_iter().collect()).with(Modifier::Width(self.px(dp)))
        };
        for (i, stratum) in strata.iter().enumerate() {
            if i > 0 {
                line.push(room(APART));
            }
            let cell = of(&row.cells, *stratum);
            let rated = cell.filter(|cell| cell.trials > 0);
            let drawn = of(&row.drawn, *stratum).filter(|cell| cell.trials > 0 && rated.is_some());
            let card = Behind::Card(row.card, *stratum);
            let hands = |cell: &CardCell| words::hands(cell.trials);
            let number = rated.map_or_else(
                || cell.map(|_| kit.label("unrated", true)),
                |c| Some(self.number(&words::points(c.estimate.value), &hands(c), is_called(*stratum), &card)),
            );
            line.push(held(number, columns.value));
            line.push(room(BESIDE));
            let open = rated.map(|c| {
                let half = words::points(c.estimate.half_width95());
                let half = half.strip_prefix('+').unwrap_or(&half);
                (card, format!("{} ±{half} · {}", words::points(c.estimate.value), hands(c)))
            });
            let draw = drawn.map(|c| {
                let said = format!("As your draw {} · {}", words::points(c.estimate.value), hands(c));
                (Behind::Drawn(row.card, *stratum), said)
            });
            let plot = self.plot(axis, (rated.map(|c| c.estimate), open), (drawn.map(|c| c.estimate), draw));
            line.push(plot.outside(vec![Modifier::FillMaxHeight]).weighted(1.0, true));
            line.push(room(BESIDE));
            let more = of(&row.next, *stratum).filter(|_| rated.is_some()).map(|e| {
                kit.nu_text(&words::points(e.value), Role::Label, kit.colors.quiet, Some(1), TextAlign::Right)
            });
            line.push(held(more, columns.next));
        }
        page.push(
            Node::row(0, Bias::CENTER, line).outside(vec![Modifier::FillMaxWidth, Modifier::Height(self.px(ROW))]),
        );
        Node::column(0, Bias::START, page)
    }
}

/// The cards by group in the order the groups come, and in a group by worth in the `first` situation, the unrated last.
fn sorted(cards: &[CardResult], first: Option<Stratum>) -> Vec<&CardResult> {
    let mut roles: Vec<&str> = Vec::new();
    for card in cards {
        if !roles.contains(&card.role.as_str()) {
            roles.push(&card.role);
        }
    }
    let worth = |row: &CardResult| {
        let cell = first.and_then(|first| of(&row.cells, first));
        (cell.is_none_or(|c| c.trials == 0), cell.map_or(f64::NEG_INFINITY, |c| c.estimate.value))
    };
    let mut out = Vec::new();
    for role in roles {
        let mut here: Vec<&CardResult> = cards.iter().filter(|c| c.role == role).collect();
        here.sort_by(|a, b| {
            let (a, b) = (worth(a), worth(b));
            a.0.cmp(&b.0).then(b.1.total_cmp(&a.1))
        });
        out.extend(here);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn estimate(value: f64, sd: f64) -> Estimate {
        Estimate { value, sd }
    }

    #[test]
    fn the_axis_reaches_the_widest_eighty_percent_range_rounded_up() {
        assert_eq!(Axis::from([]), Axis { half: 10.0, step: 5.0 }, "never less than ten");
        assert_eq!(Axis::from([estimate(3.0, 1.0)]), Axis::new(10.0));
        assert_eq!(Axis::from([estimate(-14.0, 0.1)]), Axis::new(15.0));
        let wide = Axis::from([estimate(10.0, 10.0)]);
        assert_eq!((wide.half, wide.step), (25.0, 10.0), "1.28 deviations past its value");
        assert_eq!(Axis::from([estimate(-31.0, 0.1)]), Axis { half: 35.0, step: 20.0 });
        assert_eq!(wide.ticks(), [-20.0, -10.0, 0.0, 10.0, 20.0]);
        assert_eq!(Axis::from([]).ticks(), [-10.0, -5.0, 0.0, 5.0, 10.0]);
        let places = [-99.0, -25.0, 0.0, 12.5, 99.0].map(|v| (wide.x(v) * 100.0) as i32);
        assert_eq!(places, [0, 0, 50, 75, 100]);
    }

    #[test]
    fn a_tick_that_would_touch_one_nearer_zero_is_not_written() {
        let axis = Axis::new(10.0);
        let written = |room| {
            let mut at: Vec<usize> = written(axis, &[20, 16, 8, 16, 20], room, 6).iter().map(|(i, _)| *i).collect();
            at.sort_unstable();
            at
        };
        assert_eq!(written(200), [0, 1, 2, 3, 4]);
        // Fives stand at 25 and 75 of 100: their neighbours at the ends touch them.
        assert_eq!(written(100), [0, 1, 2, 3, 4][1..4]);
        assert_eq!(written(40), [2], "zero always is");
    }

    #[test]
    fn a_group_s_cards_stand_by_worth_the_unrated_last() {
        let cell = |value, trials| CardCell { estimate: estimate(value, 1.0), draw_share: 0.0, trials };
        let row = |card, role: &str, value, trials| CardResult {
            card,
            role: role.to_string(),
            copies: 1,
            cells: vec![(Stratum::AloneFirst, cell(value, trials))],
            drawn: Vec::new(),
            next: Vec::new(),
        };
        let cards = [
            row(1, "Starters", 1.0, 2),
            row(2, "Traps", 9.0, 2),
            row(3, "Starters", 5.0, 0),
            row(4, "Starters", 2.0, 1),
        ];
        let order = |first| sorted(&cards, first).iter().map(|c| c.card).collect::<Vec<_>>();
        assert_eq!(order(Some(Stratum::AloneFirst)), [4, 1, 3, 2]);
        assert_eq!(order(Some(Stratum::AloneSecond)), [1, 3, 4, 2], "as they come where none was dealt");
    }
}
