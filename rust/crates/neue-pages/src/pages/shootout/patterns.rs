//! What the hands say (`ShootoutPatternsView.kt`): which kinds of opening hand win, what each siding plan does on the hands it
//! leaves, and what the person said of the hands they explained; every number opens its hands.

use neue_core::shootout::bench::shootout_patterns::{
    self as patterns, PatternCell, PatternFamily, PatternRow, PlanResult,
};
use neue_core::shootout::bench::shootout_reasons as reasons;
use neue_core::shootout::bench::shootout_results::{Behind, ShootoutResults};
use neue_core::shootout::bench::shootout_words as words;
use neue_core::shootout::model::ratings::Estimate;
use neue_core::shootout::model::trial::Stratum;
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};

use super::results::{ALPHA, PROSE};
use super::{Sheet, charts, nought, of};
use crate::shell::{App, Menu, Row};
use crate::shootout::Shootouts;

/// The patterns' name column and what parts two situations, in dp.
const NAME: f32 = 260.0;
const APART: f32 = 16.0;

/// Which classifier the patterns are also read by.
pub(super) const BY_CODE: &str = "shootout:by-code";
const NONE: &str = "None";

/// The deck's classifiers, and none.
pub(super) fn code_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    let s = app.held::<Shootouts>()?;
    let row = |of: Option<&String>| {
        let own = of.cloned();
        let does = move |app: &mut App| app.with(|s: &mut Shootouts, app| s.group_by_code(app, own.clone()));
        Row::new(of.map_or("", |name| name), of.map_or(NONE, |name| name), does).chosen(s.by_code.as_ref() == of)
    };
    let rows = std::iter::once(None).chain(s.classifiers.iter().map(Some)).map(row).collect();
    Some(Menu::new("shootoutcode", at, rows))
}

/// A family's words over its rows.
fn family_words(family: PatternFamily, alone: bool) -> &'static str {
    match family {
        PatternFamily::Kind if alone => "With a starter or without",
        PatternFamily::Kind => "Your starters and their interaction",
        PatternFamily::Role => "How many of each group the hand opens",
        PatternFamily::Mix => "The groups a hand opens together, the commonest",
        PatternFamily::Class => "Ai's code's classes — a reading of its own, never your ratings",
    }
}

/// A plan's own part of its result: whose, its worth, its cards and the hands behind it.
struct Side<'a> {
    who: String,
    worth: Option<Estimate>,
    cards: &'a [i32],
    trials: usize,
    theirs: bool,
}

impl Sheet<'_> {
    /// `OpeningPatterns`.
    pub fn patterns(&self, r: &ShootoutResults, shown: &[Stratum]) -> Node {
        let alone = self.alone();
        let (win, rate) = if alone { ("do what the deck wants", "rate") } else { ("win", "win rate") };
        let about = format!(
            "Which kinds of opening hand {win}, read off the same answers as the cards: each one's {rate} over real hands \
             with its 80% and 95% ranges, the tick where the whole situation stands, and how often a real hand is one. A \
             pattern is set heavier where it stands clear of its situation, by three points or more, with every pattern \
             counted. A press on a number lists the hands behind it."
        );
        let mut page = vec![
            self.title("Opening patterns", 1),
            self.quiet(&about).outside(vec![Modifier::WidthIn(0, self.px(PROSE))]),
        ];
        if self.ai && !self.s.classifiers.is_empty() {
            let chosen = self.s.by_code.as_deref().unwrap_or(NONE);
            let menu = self.choice_menu(chosen, BY_CODE, "classifier", Modifier::WidthIn(0, INFINITY));
            page.push(self.row(8.0, vec![self.words("Also by Ai's code"), menu]));
            page.push(self.words(&format!(
                "A classifier {} wrote, admitted on this computer, sorts each hand; its classes are read off the same fit as \
                 the rest. A reading of its own: it never moves a card's rating.",
                crate::pages::duel::ai_name(self.app)
            )));
        }
        if r.patterns.is_empty() && r.class_patterns.is_empty() {
            page.push(self.quiet("No pattern is common enough to read yet."));
        } else {
            page.push(self.pattern_table(r, shown, alone));
        }
        self.column(10.0, page)
    }

    fn pattern_table(&self, r: &ShootoutResults, shown: &[Stratum], alone: bool) -> Node {
        let called = patterns::called(&r.patterns, ALPHA);
        // A classifier's classes are called apart, by a Holm family of their own.
        let classes_called = patterns::called(&r.class_patterns, ALPHA);
        let said = shown.iter().filter_map(|of| patterns::headline(&r.patterns, *of, &called, alone));
        let mut page: Vec<Node> = said.map(|said| self.words(&said)).collect();
        if !self.phone && shown.len() > 1 {
            let mut head = vec![Node::space().with(Modifier::Width(self.px(NAME)))];
            for (i, of) in shown.iter().enumerate() {
                if i > 0 {
                    head.push(Node::space().with(Modifier::Width(self.px(APART))));
                }
                head.push(self.kit.label(words::stratum(*of), false).weighted(1.0, true));
            }
            let down = Modifier::Padding(0, self.px(4.0), 0, 0);
            page.push(Node::row(0, Bias::END, head).outside(vec![Modifier::FillMaxWidth, down]));
        }
        for family in [PatternFamily::Kind, PatternFamily::Role, PatternFamily::Mix, PatternFamily::Class] {
            let of_code = family == PatternFamily::Class;
            let (all, called) = if of_code { (&r.class_patterns, &classes_called) } else { (&r.patterns, &called) };
            let rows: Vec<&PatternRow> = all.iter().filter(|row| row.pattern.family == family).collect();
            if rows.is_empty() {
                continue;
            }
            let label = self.kit.label(family_words(family, alone), false);
            let mut lines = vec![label.outside(vec![Modifier::Padding(0, self.px(8.0), 0, self.px(4.0))])];
            lines.extend(rows.into_iter().map(|row| self.pattern_line(row, shown, called, alone)));
            page.push(self.column(0.0, lines));
        }
        self.column(10.0, page)
    }

    /// `PatternLine`: a pattern clear of its situation is set heavier.
    fn pattern_line(&self, row: &PatternRow, shown: &[Stratum], called: &[(String, Stratum)], alone: bool) -> Node {
        let is_called = |of: Stratum| called.iter().any(|(key, s)| *key == row.pattern.key && *s == of);
        let heavy = shown.iter().any(|of| is_called(*of));
        let title =
            if heavy { self.medium(&row.pattern.words, Some(2)) } else { self.lines(&row.pattern.words, false, 2) };
        let (mut page, mut line) = (Vec::new(), Vec::new());
        if self.phone {
            page.push(title.outside(vec![Modifier::FillMaxWidth]));
        } else {
            line.push(title.outside(vec![Modifier::Width(self.px(NAME)), Modifier::Padding(0, 0, self.px(12.0), 0)]));
        }
        for (i, stratum) in shown.iter().enumerate() {
            if i > 0 {
                line.push(Node::space().with(Modifier::Width(self.px(APART))));
            }
            let cell = row.cell(*stratum).map_or_else(
                || {
                    let most = of(&row.shares, *stratum).is_some_and(|share| *share > 0.5);
                    self.kit.label(if most { "nearly all" } else { "rare" }, true)
                },
                |cell| self.pattern_cell(row, *stratum, cell, is_called(*stratum), alone),
            );
            line.push(Node::stack((Bias::START, Bias::START), vec![cell]).weighted(1.0, true));
        }
        page.push(Node::row(0, Bias::CENTER, line).with(Modifier::FillMaxWidth));
        let down = self.px(6.0);
        self.column(4.0, page).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
    }

    fn pattern_cell(&self, row: &PatternRow, of: Stratum, cell: &PatternCell, called: bool, alone: bool) -> Node {
        let held =
            |node: Node, dp: f32| Node::stack((Bias::END, Bias::CENTER), vec![node]).with(Modifier::Width(self.px(dp)));
        let caption = format!("{} · {}", patterns::lift_words(cell, alone), words::hands(cell.trials));
        let behind = Behind::Pattern(row.pattern.key.clone(), of);
        let rate = format!("{}%", nought(cell.rate.value));
        let whose = format!("{}, {}", row.pattern.words, words::stratum(of));
        let bar = Node::space().outside(vec![
            Modifier::Height(self.px(10.0)),
            charts::range_bar(self.kit, cell.rate, cell.rate.value - cell.lift.value),
        ]);
        let line = vec![
            held(self.number_of(&rate, (&caption, Some(&whose)), called, &behind), 40.0),
            bar.weighted(1.0, true),
            held(self.kit.label(&words::percent(cell.share), true), 34.0),
        ];
        self.row(8.0, line).with(Modifier::FillMaxWidth)
    }

    /// `SidingPlans`: none for a deck on its own, or while no sided situation stands beside those shown.
    pub fn siding_plans(&self, r: &ShootoutResults, shown: &[Stratum]) -> Option<Node> {
        let opponent = self.s.opponent_name()?;
        let mut sided: Vec<Stratum> = Vec::new();
        for of in r.strata.iter().chain(r.waiting.iter().map(|(of, _)| of)) {
            let beside = shown.iter().any(|x| x.going_first() == of.going_first());
            if of.sided() && beside && !sided.contains(of) {
                sided.push(*of);
            }
        }
        if sided.is_empty() {
            return None;
        }
        let about = format!(
            "Each plan read on the hands it leaves: the win rate after siding, less the same game with game one's deck — \
             yours, and {opponent}'s against you — with the same answers as every number above. A press on a number lists \
             the hands holding a card the plan moves."
        );
        let down = self.px(8.0);
        let one = |stratum: &Stratum| {
            let mut part = vec![self.kit.label(words::stratum(*stratum), false)];
            let plan = r.plans.iter().find(|plan| plan.stratum == *stratum);
            match (of(&r.waiting, *stratum), plan) {
                (Some(why), _) => part.push(self.quiet(why)),
                (None, None) => part.push(self.quiet("Not read yet.")),
                (None, Some(plan)) => part.extend(self.plan_lines(plan, opponent)),
            }
            self.column(6.0, part).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
        };
        let plans = self.column(0.0, sided.iter().map(one).collect());
        let about = self.quiet(&about).outside(vec![Modifier::WidthIn(0, self.px(PROSE))]);
        Some(self.column(10.0, vec![self.title("Siding plans", 1), about, plans]))
    }

    fn plan_lines(&self, plan: &PlanResult, opponent: &str) -> [Node; 2] {
        let sides = [
            Side {
                who: "Your plan".into(),
                worth: plan.yours,
                cards: &plan.your_cards,
                trials: plan.your_trials,
                theirs: false,
            },
            Side {
                who: format!("{opponent}'s plan"),
                worth: plan.theirs,
                cards: &plan.their_cards,
                trials: plan.their_trials,
                theirs: true,
            },
        ];
        sides.map(|side| self.plan_line(plan.stratum, &side))
    }

    fn plan_line(&self, stratum: Stratum, side: &Side<'_>) -> Node {
        let mut line = vec![self.words(&format!("{}:", side.who))];
        if let Some(e) = side.worth {
            let behind = Behind::Plan(stratum, side.cards.to_vec(), side.theirs);
            let worth = format!("{} points", words::points(e.value));
            line.push(self.number(&worth, &words::hands(side.trials), e.excludes_zero(), &behind));
            let (from, to) = e.range95();
            line.push(self.quiet(&format!("95 %: {} to {}", words::points(from), words::points(to))));
            line.push(self.quiet(if side.theirs {
                "on your win rate, against their game one's deck"
            } else {
                "on the hands it leaves you, against keeping game one's deck"
            }));
        } else {
            line.push(self.quiet(&format!("{} changes no Main Deck card.", side.who)));
        }
        self.flow((8.0, 4.0), line)
    }

    /// `YourReasons`: what the person said of the hands they explained. Counts, never a rating's input.
    pub fn reasons(&self, shown: &[Stratum]) -> Node {
        let prose = |words: &str| self.quiet(words).outside(vec![Modifier::WidthIn(0, self.px(PROSE))]);
        let title = self.title("Your reasons", 1);
        let counts = &self.s.reasons;
        if counts.strata.iter().all(|s| s.hands == 0) {
            let about = "Mark why a hand went as it did — Bricked, Interrupted and the rest under the answers, or a click on \
                         the card that decided it — and what you said is counted here. It never moves a rating.";
            return self.column(10.0, vec![title, prose(about)]);
        }
        let mut page: Vec<Node> = Vec::new();
        let explained = |of: &Stratum| counts.strata.iter().find(|s| s.stratum == *of && s.hands > 0);
        for here in shown.iter().filter_map(explained) {
            let stratum = here.stratum;
            let words = format!("{} · {} explained", words::stratum(stratum), words::hands(here.hands));
            let mut part = vec![self.kit.label(&words, false)];
            let counted = |words: Node, count: &str, behind: &Behind| {
                self.row(6.0, vec![words, self.number(count, "Its hands", false, behind)])
            };
            let tags = here.tags.iter().map(|(tag, n)| {
                let behind = Behind::Tagged((*tag).to_string(), stratum, None);
                counted(self.words(reasons::words(tag)), &n.to_string(), &behind)
            });
            part.push(self.flow((16.0, 6.0), tags.collect()));
            if !here.deciding.is_empty() {
                let mut line = vec![self.words("Decided it:")];
                line.extend(here.deciding.iter().take(4).map(|(card, n)| {
                    let name = self.lines(&self.card(*card), false, 1);
                    counted(name, &format!("×{n}"), &Behind::Deciding(*card, stratum))
                }));
                part.push(self.flow((16.0, 6.0), line));
            }
            for (_, card, b) in counts.bricks.iter().filter(|(of, ..)| *of == stratum) {
                let count = |n: usize, of: usize, share: f64, holding: bool| {
                    let behind = Behind::Tagged(reasons::BRICKED.to_string(), stratum, Some((*card, holding)));
                    self.number(&format!("{n} of {of} ({})", words::percent(share)), "Its hands", false, &behind)
                };
                part.push(self.flow(
                    (6.0, 4.0),
                    vec![
                        self.lines(&format!("Bricked with {}:", self.card(*card)), false, 1),
                        count(b.with, b.with_of, b.with_share(), true),
                        self.words("· without it:"),
                        count(b.without, b.without_of, b.without_share(), false),
                    ],
                ));
            }
            page.push(self.column(6.0, part));
        }
        page.push(prose(
            "Of the hands you gave a reason for, in your words. A card's line is a count, not its rating: the ratings above \
             read only your answers.",
        ));
        self.column(10.0, vec![title, self.column(10.0, page)])
    }
}
