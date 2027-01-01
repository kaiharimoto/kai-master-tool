//! The results (`ShootoutResultsView.kt`): what the hands have called and what to do about it, each situation's win rate, every
//! card on one axis, the pairs, the opening patterns, the siding plans and the person's own reasons. A press on a number
//! lists the hands it stands on.

use neue_core::shootout::bench::shootout_results::{Behind, CALL_ALPHA, Call, CardCell, ShootoutResults};
use neue_core::shootout::bench::shootout_words as words;
use neue_core::shootout::model::trial::Stratum;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::axis::{Axis, Columns, ROW};
use super::reading::WriteUp;
use super::trials::Trials;
use super::{GOES, OPENS, Sheet, charts, nought, of, patterns};
use crate::parts;
use crate::shell::{App, Drawn, Menu, Room, Row};
use crate::shootout::Shootouts;

/// A number that opens its hands, by what it stands on.
const BEHIND: &str = "shootout:behind:";
/// "Try +1", "Try −1" and "Side it out", by the card.
const TRY: &str = "shootout:try:";
const SIDE: &str = "shootout:side:";
const WRITE_UP: &str = "shootout:write-up";
/// A phone's one situation.
const ONE: &str = "shootout:one";

/// How wide prose is read on the results, and what is called stands, in dp.
pub(super) const PROSE: f32 = 900.0;
const CALLED: f32 = 1100.0;
/// From here on the pairs stand beside the cards.
const WIDE: f32 = 1560.0;
/// What a call is held to.
pub(super) const ALPHA: f64 = CALL_ALPHA;

/// What a number that stands on `behind` is called.
pub(super) fn behind(behind: &Behind) -> String {
    let said = match behind {
        Behind::Card(card, s) => format!("card:{}:{card}", s.ordinal()),
        Behind::Drawn(card, s) => format!("drawn:{}:{card}", s.ordinal()),
        Behind::Pair(a, b, s) => format!("pair:{}:{a}:{b}", s.ordinal()),
        Behind::WinRate(s) => format!("rate:{}", s.ordinal()),
        Behind::Tagged(tag, s, None) => format!("tag:{}:{tag}", s.ordinal()),
        Behind::Tagged(tag, s, Some((card, holding))) => format!("tag:{}:{tag}:{card}:{holding}", s.ordinal()),
        Behind::Deciding(card, s) => format!("deciding:{}:{card}", s.ordinal()),
        Behind::Pattern(key, s) => format!("pattern:{}:{key}", s.ordinal()),
        Behind::Plan(s, cards, theirs) => {
            let cards: Vec<String> = cards.iter().map(ToString::to_string).collect();
            format!("plan:{}:{theirs}:{}", s.ordinal(), cards.join(","))
        }
        Behind::All => "all".to_string(),
        Behind::Ai => "ai".to_string(),
        Behind::Kind(key, audits) => format!("kind:{audits}:{key}"),
    };
    format!("{BEHIND}{said}")
}

/// What the number called `name` stands on.
pub(super) fn stands_on(name: &str) -> Option<Behind> {
    let said = name.strip_prefix(BEHIND)?;
    let (what, rest) = said.split_once(':').unwrap_or((said, ""));
    match what {
        "all" => return Some(Behind::All),
        "ai" => return Some(Behind::Ai),
        "kind" => {
            let (audits, key) = rest.split_once(':')?;
            return Some(Behind::Kind(key.to_string(), audits == "true"));
        }
        _ => {}
    }
    let (at, rest) = rest.split_once(':').unwrap_or((rest, ""));
    let s = *Stratum::ENTRIES.get(at.parse::<usize>().ok()?)?;
    let card = |said: &str| said.parse::<i32>().ok();
    Some(match what {
        "card" => Behind::Card(card(rest)?, s),
        "drawn" => Behind::Drawn(card(rest)?, s),
        "pair" => {
            let (a, b) = rest.split_once(':')?;
            Behind::Pair(card(a)?, card(b)?, s)
        }
        "rate" => Behind::WinRate(s),
        "tag" => {
            let mut parts = rest.split(':');
            let tag = parts.next()?.to_string();
            let of = parts.next().and_then(card).map(|id| (id, parts.next() == Some("true")));
            Behind::Tagged(tag, s, of)
        }
        "deciding" => Behind::Deciding(card(rest)?, s),
        "pattern" => Behind::Pattern(rest.to_string(), s),
        "plan" => {
            let (theirs, cards) = rest.split_once(':')?;
            Behind::Plan(s, cards.split(',').filter_map(card).collect(), theirs == "true")
        }
        _ => return None,
    })
}

/// The hands behind a number listed, over whatever is open.
pub(super) fn list(app: &mut App, behind: Behind) {
    app.with(|s: &mut Shootouts, app| {
        s.list(behind);
        app.open_dialog(Trials::default());
    });
}

pub(super) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    if let Some(behind) = stands_on(name) {
        list(app, behind);
    } else if let Some(card) = name.strip_prefix(TRY).and_then(|card| card.parse().ok()) {
        app.with(|s: &mut Shootouts, app| s.try_in_builder(app, card));
    } else if let Some((first, card)) = name.strip_prefix(SIDE).and_then(|of| of.split_once(':')) {
        if let Ok(card) = card.parse() {
            app.with(|s: &mut Shootouts, app| s.side_out(app, card, first == "true"));
        }
    } else if name == ONE {
        app.menu = one_menu(app, drawn.under_choice(ONE));
    } else if name == patterns::BY_CODE {
        app.menu = patterns::code_menu(app, drawn.under_choice(name));
    } else if name == WRITE_UP {
        app.with(|s: &mut Shootouts, app| WriteUp::offer(s, app));
    } else {
        return false;
    }
    true
}

/// The situations a phone's results may show.
fn one_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    let s = app.held::<Shootouts>()?;
    let r = s.results.as_ref()?;
    let one = s.one.or(r.strata.first().copied());
    let row = |of: &Stratum| {
        let of = *of;
        let does = move |app: &mut App| app.with(|s: &mut Shootouts, _| s.one = Some(of));
        Row::new(of.name(), words::situation(of), does).chosen(one == Some(of))
    };
    Some(Menu::new("shootoutone", at, r.strata.iter().map(row).collect()))
}

/// What the numbers say while no card is called, in a sentence that says what that is worth: the card with the highest of
/// them all, where it stands over zero with every card and situation counted, as a call does but at a softer level
/// ([`SOFT`]); else that none stands out. By its own range alone the highest of a dozen is over zero by luck, and oftener
/// with more hands. None before ten hands. Two whose numbers read the same are both said: neither is the best of them.
fn best_so_far(r: &ShootoutResults, name: &dyn Fn(i32) -> String) -> Option<String> {
    if r.kept < FEWEST {
        return None;
    }
    let hands = words::hands(r.kept);
    let none = || Some(format!("No card stands out yet after {hands}."));
    let rated = r.cards.iter().flat_map(|c| c.cells.iter().map(move |(s, cell)| (c.card, *s, cell)));
    let rated: Vec<(i32, Stratum, &CardCell)> = rated.filter(|(.., cell)| cell.trials > 0).collect();
    let highest = |a: &&(i32, Stratum, &CardCell), b: &&(i32, Stratum, &CardCell)| {
        a.2.estimate.value.total_cmp(&b.2.estimate.value)
    };
    let Some(&(_, stratum, top)) = rated.iter().max_by(highest) else { return none() };
    let clear = r.calls(SOFT);
    let stands = |card: i32, s: Stratum| clear.iter().any(|c| c.gains() && c.card == card && c.stratum == s);
    let worth = words::points(top.estimate.value);
    let level: Vec<_> = rated.iter().filter(|(.., cell)| words::points(cell.estimate.value) == worth).collect();
    if level.iter().any(|(card, s, _)| *s != stratum || !stands(*card, *s)) {
        return none();
    }
    let who = match level[..] {
        [(one, ..)] => format!("{} looks best", name(*one)),
        [(one, ..), (two, ..)] => format!("{} and {} look best", name(*one), name(*two)),
        _ => return none(),
    };
    let place = if r.strata.len() > 1 { format!(", {}", words::place(stratum)) } else { String::new() };
    Some(format!("{who} so far{place}. After {hands} that is still a guess."))
}

/// How many hands it takes before anything is said of the cards.
const FEWEST: usize = 10;
/// How often a page of cards all alike may have one that seems to stand over zero or under it: one page in five.
const SOFT: f64 = 0.2;

impl Sheet<'_> {
    pub fn results(&self, room: Room) -> Node {
        let s = self.s;
        let Some(r) = &s.results else {
            // The deck is being read again, and its results after it.
            if s.thinking || s.stand.is_none() && s.problem.is_none() {
                return self.working("Reading every trial");
            }
            let pad = self.px(32.0);
            let words = s.problem.as_deref().unwrap_or("No results yet.");
            return self.words(words).outside(vec![Modifier::Padding(pad, pad, pad, pad)]);
        };
        if r.kept == 0 {
            let line = "Begin a session: a few minutes of hands, and the first ratings stand here with their ranges.";
            return parts::empty(self.kit, "No hands judged yet.", line, None);
        }
        let axis = Axis::of(r);
        let calls = r.calls(ALPHA);
        let called: Vec<(i32, Stratum)> = calls.iter().map(|call| (call.card, call.stratum)).collect();
        // Four side by side leave a phone no room for a plot: it shows one at a time.
        let one = s.one.or(r.strata.first().copied());
        let shown: Vec<Stratum> = if self.phone { one.into_iter().collect() } else { r.strata.clone() };
        let wide = !self.phone && room.width as f32 / self.kit.density >= WIDE && !r.pairs.is_empty();

        let second = if r.strata.iter().any(|of| !of.going_first()) {
            "Going second, the hollow square is the card as the turn's draw, rated apart from the five. "
        } else {
            ""
        };
        let about = format!(
            "Each card's worth in points of win chance: what one more copy in the opening hand adds, against the card the \
             deck would have dealt instead. Every card is drawn on the same axis: the square is the number, the thick line \
             its 80% range and the thin one its 95%. {second}“1 more” is a further copy in the place of any other card \
             alike. A press on a number lists the hands behind it."
        );
        let about = self
            .quiet(&about)
            .outside(vec![Modifier::Padding(0, self.px(8.0), 0, self.px(12.0)), Modifier::WidthIn(0, self.px(PROSE))]);
        let mut cards = vec![self.title("Cards, per copy", 1), about];
        if let Some(one) = one.filter(|_| self.phone && r.strata.len() > 1) {
            let menu = self.choice_menu(words::situation(one), ONE, "situation", Modifier::FillMaxWidth);
            cards.push(menu.outside(vec![Modifier::Padding(0, 0, 0, self.px(8.0))]));
        }
        let columns = if self.phone {
            Columns { name: None, value: 48.0, next: 40.0 }
        } else {
            Columns { name: Some(240.0), value: 52.0, next: 48.0 }
        };
        cards.push(self.cards_plot(r, &shown, axis, columns, &called));
        if !wide {
            cards.push(self.pairs(r, axis).outside(vec![Modifier::Padding(0, self.px(24.0), 0, 0)]));
        }
        let mut beside = vec![Node::column(0, Bias::START, cards).weighted(1.0, true)];
        if wide {
            beside.push(self.pairs(r, axis).outside(vec![Modifier::Width(self.px(360.0))]));
        }
        let mut page = vec![self.so_far(r, &calls), self.strip(r), Node::row(self.px(32.0), Bias::START, beside)];
        page.push(self.patterns(r, &shown));
        page.extend(self.siding_plans(r, &shown));
        page.push(self.reasons(&shown));
        self.scrolls(24.0, page)
    }

    /// `Number`: words that open the hands they stand on.
    pub fn number(&self, said: &str, caption: &str, medium: bool, of: &Behind) -> Node {
        self.number_of(said, (caption, self.whose(of).as_deref()), medium, of)
    }

    /// Whose the number of `of` is, in a table that has the same number many times.
    pub fn whose(&self, of: &Behind) -> Option<String> {
        match of {
            Behind::Card(id, at) => Some(format!("{}, {}", self.card(*id), words::stratum(*at))),
            Behind::Drawn(id, at) => Some(format!("{}, drawn, {}", self.card(*id), words::stratum(*at))),
            Behind::Pair(a, b, at) => {
                Some(format!("{} with {}, {}", self.card(*a), self.card(*b), words::stratum(*at)))
            }
            _ => None,
        }
    }

    /// The same, told with `whose` it is, where a table has the same number many times.
    pub fn number_of(&self, said: &str, (caption, whose): (&str, Option<&str>), medium: bool, of: &Behind) -> Node {
        let words = if medium { self.medium(said, Some(1)) } else { self.lines(said, false, 1) };
        let called = whose.map(|whose| format!("{said}, {whose}"));
        words.pressing(Press { called, ..Press::new(behind(of)).caption(caption) })
    }

    /// `SoFar`: up to three cards the hands have called, each with what to do next, and the way into the guide.
    fn so_far(&self, r: &ShootoutResults, calls: &[Call]) -> Node {
        let s = self.s;
        let why = s.write_up_problem();
        let write = self.act_unless("Write into the guide", OPENS, WRITE_UP, why.is_some(), why);
        let mut page = vec![self.row(12.0, vec![self.kit.section("So far"), write])];
        if calls.is_empty() {
            let early = words::too_early(&r.settled, r.hands_to_settle());
            // What the numbers say already, before how far they are to be trusted (IMPROVEMENTS 118).
            if let Some(best) = best_so_far(r, &|card| self.numbered(card)) {
                page.push(self.words(&best));
                page.push(self.quiet(&early));
            } else {
                page.push(self.words(&early));
            }
        } else {
            let best = calls.iter().filter(|c| c.gains()).fold(None, |best: Option<&Call>, call| match best {
                Some(best) if best.estimate.value >= call.estimate.value => Some(best),
                _ => Some(call),
            });
            // A line a card, its clearest situation: three cards, not one card three times.
            let mut lines: Vec<&Call> = Vec::new();
            for call in calls {
                if lines.len() < 3 && lines.iter().all(|line| line.card != call.card) {
                    lines.push(call);
                }
            }
            for call in &lines {
                let said = words::call(&self.numbered(call.card), call, best == Some(call));
                let mut row = vec![self.words(&said).weighted(1.0, false)];
                let copies = r.cards.iter().find(|c| c.card == call.card).map_or(0, |c| c.copies);
                let tries = |words: &str| self.act(words, GOES, format!("{TRY}{}", call.card));
                if !call.gains() {
                    row.push(tries("Try −1"));
                    if s.can_side() {
                        let name = format!("{SIDE}{}:{}", call.stratum.going_first(), call.card);
                        row.push(self.act("Side it out", GOES, name));
                    }
                } else if (1..=2).contains(&copies) {
                    row.push(tries("Try +1"));
                }
                page.push(self.row(12.0, row));
            }
            // Another situation of a card above is a call too, not another card.
            let rest: Vec<&Call> = calls.iter().filter(|call| !lines.contains(call)).collect();
            if !rest.is_empty() {
                let one = |c: &&Call| {
                    let worth = words::points(c.estimate.value);
                    format!("{} {} ({worth})", self.numbered(c.card), words::place(c.stratum))
                };
                let named: Vec<String> = rest.iter().take(4).map(one).collect();
                let more = if rest.len() > 4 { format!("; and {} more", rest.len() - 4) } else { String::new() };
                let said =
                    format!("Also called: {}{more}. A called card's name is set heavier below.", named.join("; "));
                page.push(self.quiet(&said));
            }
        }
        self.held(CALLED, 6.0, page)
    }

    /// `StrataStrip`: each situation's win rate with its range, or why it waits; the roll's call; and how much is settled.
    fn strip(&self, r: &ShootoutResults) -> Node {
        let grid = tokens().grid;
        let tiles: Vec<Stratum> = r.strata.iter().copied().chain(r.waiting.iter().map(|(of, _)| *of)).collect();
        // A phone gives each the whole width.
        let across = if self.phone { 1 } else { tiles.len().max(1) };
        let rows = tiles.chunks(across).map(|row| {
            let cells = row.iter().map(|of| self.situation_cell(r, *of).weighted(1.0, true));
            Node::row(self.px(grid.gutter as f32), Bias::START, cells.collect()).with(Modifier::FillMaxWidth)
        });
        let title = if self.alone() {
            "How often a real hand does what the deck wants"
        } else {
            "Win rate over real hands, by their real odds"
        };
        let mut page = vec![self.kit.label(title, false), self.column(grid.line as f32 / 2.0, rows.collect())];
        page.extend(r.roll().map(|roll| self.words(&words::roll(&roll))));
        page.push(self.settled(r));
        let read = format!("{} of {} read", r.fitted, words::hands(r.kept));
        let mut said: Vec<String> = r.steadiness.map(words::steadiness).into_iter().collect();
        said.push(read);
        let mut said = said.join(" · ");
        if r.older_plans > 0 {
            said += &format!(
                ". {} after siding were dealt under an older plan: kept, labelled, and read as that plan's for the cards \
                 it changed. The numbers after siding are your plan's as it stands.",
                words::hands(r.older_plans)
            );
        }
        page.push(self.quiet(&said));
        self.column(8.0, page)
    }

    fn settled(&self, r: &ShootoutResults) -> Node {
        let k = &r.settled;
        let one = match r.in_play.as_slice() {
            [one] if r.strata.len() > 1 => format!(" ({})", words::situation(*one)),
            _ => String::new(),
        };
        let left = r.hands_to_settle().filter(|left| *left > 0);
        let left = if k.enough {
            ", enough to stop".to_string()
        } else {
            left.map(|left| format!(" · about {} more hands", words::round_hands(left))).unwrap_or_default()
        };
        let half = k.half_width as i64;
        self.kit.words(
            &format!("{} of {} cards known within ±{half} points{one}{left}", k.known, k.of),
            k.enough,
            false,
        )
    }

    fn situation_cell(&self, r: &ShootoutResults, stratum: Stratum) -> Node {
        let mut cell = vec![self.kit.label(words::stratum(stratum), false)];
        let why = of(&r.waiting, stratum);
        let n = of(&r.counts, stratum).copied().unwrap_or(0);
        // Before a hand is dealt here the model has only its own first guess, which is no reading.
        match of(&r.win_rates, stratum).filter(|_| why.is_none() && n > 0) {
            None => {
                cell.push(self.quiet("Waiting"));
                cell.push(self.lines(why.map_or("No hands dealt here yet.", |why| why), false, 3));
            }
            Some(e) => {
                let rate = self.title(&format!("{}%", nought(e.value)), 1);
                let rate = rate.pressing(Press::new(behind(&Behind::WinRate(stratum))).caption("Its hands"));
                let half = format!("±{} · {}", nought(e.half_width95()), words::hands(n));
                cell.push(Node::row(self.px(8.0), Bias::END, vec![rate, self.kit.label(&half, true)]));
                cell.push(Node::space().outside(vec![
                    Modifier::FillMaxWidth,
                    Modifier::Height(self.px(10.0)),
                    charts::range_bar(self.kit, *e, 50.0),
                ]));
                let check = r.checks.iter().find(|k| k.stratum == stratum && k.plain_trials >= 2);
                cell.extend(check.map(|k| self.lines(&words::random_check(k), true, 2)));
            }
        }
        let down = self.px(10.0);
        self.column(4.0, cell).outside(vec![Modifier::Padding(0, down, 0, down)])
    }

    /// `Pairs`: those whose 95 % range leaves zero behind, on the cards' own axis.
    fn pairs(&self, r: &ShootoutResults, axis: Axis) -> Node {
        let mut page = vec![self.title("Pairs", 1)];
        if r.pairs.is_empty() {
            page.push(self.quiet(
                "No pair yet whose 95% range excludes zero. A pair must earn its place: it is shown once the hands make it \
                 plain.",
            ));
            return self.column(8.0, page);
        }
        page.push(self.quiet(
            "The extra win chance from holding both, beyond the two cards' own, in points, on the cards' axis.",
        ));
        let down = self.px(6.0);
        let one = |p: &neue_core::shootout::bench::shootout_results::PairResult| {
            let (of, hands) = (Behind::Pair(p.a, p.b, p.stratum), words::hands(p.trials));
            let worth = self.number(&words::points(p.estimate.value), &hands, false, &of);
            let plot = self.plot(axis, (Some(p.estimate), Some((of, hands))), (None, None));
            let row = vec![
                self.kit.label(words::stratum(p.stratum), true).outside(vec![Modifier::Width(self.px(112.0))]),
                Node::stack((Bias::END, Bias::CENTER), vec![worth]).with(Modifier::Width(self.px(52.0))),
                plot.outside(vec![Modifier::FillMaxHeight]).weighted(1.0, true),
            ];
            let row = self.row(8.0, row).outside(vec![Modifier::FillMaxWidth, Modifier::Height(self.px(ROW))]);
            let both = format!("{} + {}", self.card(p.a), self.card(p.b));
            self.column(2.0, vec![self.lines(&both, false, 2), row])
                .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
        };
        page.push(self.column(0.0, r.pairs.iter().map(one).collect()));
        self.column(8.0, page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_s_name_says_what_it_stands_on() {
        let s = Stratum::G1Second;
        for on in [
            Behind::Card(900_000_001, s),
            Behind::Drawn(900_000_002, Stratum::SidedFirst),
            Behind::Pair(1, 2, s),
            Behind::WinRate(Stratum::AloneFirst),
            Behind::Tagged("bricked".into(), s, None),
            Behind::Tagged("bricked".into(), s, Some((7, true))),
            Behind::Tagged("bricked".into(), s, Some((7, false))),
            Behind::Deciding(3, s),
            Behind::Pattern("role:Starters:2".into(), s),
            Behind::Plan(s, vec![4, 5], true),
            Behind::Plan(s, vec![], false),
            Behind::All,
            Behind::Ai,
            Behind::Kind("first:starter".into(), true),
        ] {
            assert_eq!(stands_on(&behind(&on)), Some(on));
        }
        assert_eq!(stands_on("shootout:behind:card:9:1"), None);
        assert_eq!(stands_on("shootout:answer:1"), None);
    }
}
