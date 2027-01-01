//! Drills (`DrillsTab`): a matchup and a turn, its plan hidden, sided from memory against the three minutes the policy gives;
//! and the positions of one's own duels where a review found a better way (`MistakeDrill`), once it has found one.

use neue_core::duel::coach::misplay_drills::{self, Choice, pts};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::prep::drill::{self, Score, TOP_BOX};
use neue_core::prep::policy::SIDING_MINUTES;
use neue_core::siding::deck_siding::{SidePlan, Turn, counted};
use neue_core::stored::generated::DrillStat;
use neue_kit::kit::Role;
use neue_kit::layout::{Along, Bias, Modifier, Node, kotlin_round};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_store::decks::StoredDeck;
use skia_safe::textlayout::TextAlign;

use super::{GOES, PLAIN, PRIMARY, Sheet, side, stands};
use crate::builder::CARD_RATIO;
use crate::desk::Outcome;
use crate::faces::{self, Shown, Slot};
use crate::inspector::percent;
use crate::pages::{board, duel};
use crate::prep::{Mistakes, Prep as Kept};
use crate::shell::{App, PageId};
use crate::webs::{self, Webs};

const WHICH: &str = "prep:drills:";
const SIDING: &str = "prep:siding";
const AGAIN: &str = "prep:start-over";
const CHECK: &str = "prep:check";
const NEXT: &str = "prep:next";
const SHOW: &str = "prep:show";
/// A way of a mistake's drill, by its place.
const WAY: &str = "prep:way:";

/// The board's height on the desk, so the clock over it and Check under it stay in sight; and a plan's copy, in dp.
const BOARD: f32 = 520.0;
const COPY: f32 = 56.0;
/// A second, in milliseconds.
const SECOND: i64 = 1_000;

/// The drill on the tab, as far as it has got.
#[derive(Default)]
pub(super) struct Drills {
    /// Which drill, by its key.
    current: Option<String>,
    /// The drill on show: the first where that one's plan is gone.
    shown: Option<String>,
    /// The copies sided so far, and how they compared once checked.
    picked: SidePlan,
    score: Option<Score>,
    /// Seconds left of the three minutes, and when the next has gone.
    left: i32,
    at: Option<i64>,
    /// Whether the clock runs.
    running: bool,
    hovered: Option<String>,
    /// The way chosen of a mistake's, and the drills it was chosen among.
    chosen: Option<Choice>,
    among: Vec<String>,
}

/// One plan to drill: a matchup and a turn the deck is sided for.
struct Drilled {
    key: String,
    name: String,
    turn: Turn,
    plan: SidePlan,
}

fn plans(app: &App, mine: &StoredDeck) -> Vec<Drilled> {
    let one = |m: &neue_core::siding::deck_siding::Matchup, turn: Turn| {
        let named = if turn == Turn::First { "FIRST" } else { "SECOND" };
        Drilled { key: drill::key(&m.id, named), name: m.name.clone(), turn, plan: m.plan(turn).clone() }
    };
    let siding = webs::in_use_at_event(app, mine);
    let all = siding.matchups.iter().flat_map(|m| Turn::ENTRIES.map(|turn| one(m, turn)));
    all.filter(|p| p.plan.sided()).collect()
}

/// The drills from mistakes, while they are what the tab shows.
fn mistakes(prep: &Kept, app: &App) -> Option<std::rc::Rc<Mistakes>> {
    Some(prep.mistakes(app)).filter(|m| prep.drill_mistakes && !m.items.is_empty())
}

/// The plan being drilled, and the deck it is of.
fn drilling<'a>(app: &'a App, current: Option<&str>) -> Option<(Drilled, &'a StoredDeck)> {
    let (prep, webs) = (app.held::<Kept>()?, app.held::<Webs>()?);
    let mine = stands(prep, webs)?.2?;
    let mut plans = plans(app, mine);
    let at = plans.iter().position(|p| Some(p.key.as_str()) == current).unwrap_or(0);
    (at < plans.len()).then(|| (plans.swap_remove(at), mine))
}

fn codes(cards: &[CardId]) -> Vec<i32> {
    cards.iter().map(|id| id.0).collect()
}

impl Drills {
    /// Another deck's drills when it changed; and the next drill due where none is on. Whether what is drawn changed.
    pub fn follow(&mut self, app: &App, deck: bool) -> bool {
        if deck {
            *self = Drills::default();
        }
        let Some(prep) = app.held::<Kept>() else { return false };
        let keys: Vec<String> = if let Some(found) = mistakes(prep, app) {
            let keys: Vec<String> = found.items.iter().map(|i| i.key.clone()).collect();
            if self.among != keys {
                *self = Drills { among: keys.clone(), ..Drills::default() };
            }
            keys
        } else {
            if !self.among.is_empty() {
                *self = Drills::default();
            }
            let mine = app.held::<Webs>().and_then(|webs| stands(prep, webs)?.2);
            mine.map(|d| plans(app, d)).unwrap_or_default().into_iter().map(|p| p.key).collect()
        };
        let siding = self.among.is_empty();
        let started = self.current.is_none() && !keys.is_empty();
        if started {
            self.next(prep, &keys);
        }
        // A plan gone, or come back, is another drill on show: nothing is sided of it yet, and its time is whole.
        let shown = keys.iter().find(|key| siding && Some(*key) == self.current.as_ref()).or(keys.first()).cloned();
        let another = siding && !started && self.shown != shown;
        if another && shown.is_none() {
            *self = Drills::default();
        } else if another {
            (self.picked, self.score, self.left, self.at) = (SidePlan::default(), None, SIDING_MINUTES * 60, None);
        }
        self.shown = shown;
        self.running = siding && !keys.is_empty() && self.score.is_none() && self.left > 0;
        started || another
    }

    /// The next drill due, with nothing answered yet and the whole of the time.
    fn next(&mut self, prep: &Kept, keys: &[String]) {
        let due: Vec<&str> = keys.iter().map(String::as_str).collect();
        let next = drill::next(&due, &prep.doc().drills.0, (prep.clock)()).map(String::from);
        let among = std::mem::take(&mut self.among);
        *self = Drills { current: next, among, left: SIDING_MINUTES * 60, ..Drills::default() };
    }

    /// When the next second has gone.
    pub fn wakes(&self) -> Option<i64> {
        self.running.then(|| self.at.unwrap_or(i64::MIN))
    }

    /// Time passed. Whether a second went by.
    pub fn tick(&mut self, time: i64) -> bool {
        if !self.running {
            return false;
        }
        let Some(at) = self.at else {
            self.at = Some(time + SECOND);
            return false;
        };
        if time < at {
            return false;
        }
        self.left -= 1;
        // One that comes late counts once, as a delay does.
        self.at = Some(if time - at < SECOND { at + SECOND } else { time + SECOND });
        self.running = self.left > 0;
        true
    }

    pub fn hover(&mut self, on: Option<String>) -> Outcome {
        let redraw = self.hovered != on;
        self.hovered = on;
        Outcome { redraw, ..Outcome::default() }
    }

    /// What `does` makes of the plan so far, for the board's copy called `name`. Whether it was one it could be done to.
    fn moved(
        &mut self,
        app: &App,
        name: &str,
        does: fn(&neue_core::model::deck::Deck, &SidePlan, &str) -> Option<SidePlan>,
    ) -> bool {
        if self.score.is_some() {
            return false;
        }
        let Some((_, mine)) = drilling(app, self.current.as_deref()) else { return false };
        let Some(plan) = does(webs::deck_of(app, mine), &self.picked, name) else { return false };
        self.picked = plan;
        true
    }

    /// A right-click on a card of the board takes a copy of it back.
    pub fn take_back(&mut self, app: &App, name: &str) -> bool {
        name.starts_with(board::CARD) && self.moved(app, name, board::taken_back)
    }

    pub fn chose(&mut self, app: &mut App, name: &str) -> bool {
        if let Some(at) = name.strip_prefix(WHICH) {
            app.with(|prep: &mut Kept, _| prep.drill_mistakes = at == "1");
            *self = Drills::default();
        } else if let Some(at) = name.strip_prefix(WAY).and_then(|at| at.parse::<usize>().ok()) {
            self.answer(app, at);
        } else if name.starts_with(board::CARD) {
            self.moved(app, name, board::pressed);
        } else {
            match name {
                SIDING => side(app, None),
                AGAIN => self.picked = SidePlan::default(),
                CHECK => self.check(app),
                NEXT => {
                    let among = std::mem::take(&mut self.among);
                    *self = Drills { among, ..Drills::default() };
                }
                SHOW => self.show(app),
                _ => return board::chose(app, name),
            }
        }
        true
    }

    /// What was sided held against the plan, and the drill's box moved.
    fn check(&mut self, app: &mut App) {
        let Some((drill, _)) = drilling(app, self.current.as_deref()) else { return };
        let (plan, picked) = (&drill.plan, &self.picked);
        let score = drill::score(&codes(&plan.out), &codes(&plan.into), &codes(&picked.out), &codes(&picked.into));
        self.score = Some(score);
        app.with(|prep: &mut Kept, app| prep.drilled(app, &drill.key, score));
    }

    fn answer(&mut self, app: &mut App, at: usize) {
        if self.chosen.is_some() {
            return;
        }
        let found = app.held::<Kept>().and_then(|prep| mistakes(prep, app));
        let Some(found) = found else { return };
        let Some(item) = self.mistake(&found) else { return };
        let Some(way) = item.choices.get(at) else { return };
        let (key, right) = (item.key.clone(), way.right());
        self.chosen = Some(way.clone());
        app.with(|prep: &mut Kept, app| prep.answered(app, &key, right));
    }

    /// The position it was, on the Duel page: its replay opened at the step. One that cannot be read is said, and Prep stays.
    fn show(&self, app: &mut App) {
        let found = app.held::<Kept>().and_then(|prep| mistakes(prep, app));
        let item = found.as_ref().and_then(|found| self.mistake(found));
        let Some((replay, at)) = item.map(|item| (item.replay.clone(), usize::try_from(item.at).ok())) else { return };
        if duel::shows(app, &replay, at) {
            app.go(PageId::Duel, None);
        }
    }

    fn mistake<'m>(&self, found: &'m Mistakes) -> Option<&'m misplay_drills::Item> {
        found.items.iter().find(|i| Some(&i.key) == self.current.as_ref()).or(found.items.first())
    }
}

// ---- how it is drawn -------------------------------------------------------------------------------------------------

pub(super) fn tab(sheet: &Sheet<'_>, width: i32) -> Node {
    let found = sheet.prep.mistakes(sheet.app);
    let n = found.items.len();
    let shown = n > 0 && sheet.prep.drill_mistakes;
    let mut lines = Vec::new();
    if n > 0 {
        let mine = format!("Your mistakes \u{b7} {n}");
        let which = sheet.choice(Some(usize::from(shown)), &["Siding plans", &mine], WHICH);
        lines.push(which.outside(vec![sheet.kit.flush_start()]));
    }
    lines.push(if shown { mistake(sheet, &found) } else { siding(sheet, width) });
    sheet.column(14.0, lines)
}

fn siding(sheet: &Sheet<'_>, width: i32) -> Node {
    let (kit, app, on) = (sheet.kit, sheet.app, &sheet.page.drill);
    let Some(mine) = sheet.mine else {
        return sheet.quiet("Choose your deck on Plan, and its siding plans are drilled here.");
    };
    let all = plans(app, mine);
    let Some(drill) = all.iter().find(|p| Some(&p.key) == on.current.as_ref()).or(all.first()) else {
        let words = "No siding plans to drill yet. Plan each matchup on the Siding page, going first and going second.";
        let open = sheet.act("Open Siding", GOES, SIDING).outside(vec![kit.flush_start()]);
        return sheet.column(10.0, vec![sheet.words(words), open]);
    };
    let known = "No notes may be read at the table, not even between duels, so the plan has to be known. Side from \
                 memory, as you would across from them, then check.";
    let counts = format!("{} \u{b7} {} out, {} in", drill.turn.title(), drill.plan.out.len(), drill.plan.into.len());
    let clock = format!("{}:{:02}", on.left / 60, on.left % 60);
    let what =
        Node::column(0, Bias::START, vec![kit.title(&format!("vs {}", drill.name), false), sheet.words(&counts)]);
    let head = vec![what.weighted(1.0, true), kit.title(&clock, on.left == 0)];
    let mut lines =
        vec![sheet.quiet(known), Node::row(sheet.px(16.0), Bias::CENTER, head).with(Modifier::FillMaxWidth)];
    match on.score {
        None => {
            let sided = board::Siding {
                kit,
                app,
                deck: webs::deck_of(app, mine),
                plan: on.picked.clone(),
                turn: drill.turn,
                groups: neue_core::deck::deck_groups::DeckGroups::default(),
                hovered: on.hovered.as_deref(),
                known: std::collections::HashMap::new(),
                to_builder: false,
            };
            lines.push(if sheet.phone {
                board::stacked(&sided, width)
            } else {
                let height = sheet.px(BOARD);
                board::fitted(&sided, (width, height)).outside(vec![Modifier::FillMaxWidth, Modifier::Height(height)])
            });
            let does = vec![sheet.act("Start over", PLAIN, AGAIN), sheet.act("Check", PRIMARY, CHECK)];
            lines.push(Node::row(sheet.px(8.0), Bias::START, does).outside(vec![kit.flush_start()]));
        }
        Some(score) => lines.extend(checked(sheet, drill, score, rest(sheet, &all))),
    }
    lines.push(Node::space().with(Modifier::Height(sheet.px(tokens().grid.line as f32 / 2.0))));
    lines.push(kit.section("How each plan is going"));
    lines.extend(all.iter().map(|p| going(sheet, p)));
    sheet.column(14.0, lines)
}

/// When the next plan is due, where none is now: "in 1 hour". None while one is.
fn rest(sheet: &Sheet<'_>, all: &[Drilled]) -> Option<String> {
    let now = (sheet.prep.clock)();
    let soonest = all.iter().map(|p| sheet.prep.stat(&p.key)).min_by_key(|stat| drill::due_at(*stat))?;
    (drill::due_at(soonest) > now).then(|| drill::due_words(soonest, now).trim_start_matches("due ").to_string())
}

/// How the plan sided compared, and the plan itself; and where there is nothing more to do for now, that.
fn checked(sheet: &Sheet<'_>, drill: &Drilled, s: Score, rest: Option<String>) -> Vec<Node> {
    let perfect = s.perfect();
    let said = if perfect { "Exactly the plan.".to_string() } else { format!("{} right", percent(s.fraction())) };
    let mut lines = vec![sheet.kit.title(&said, false)];
    if !perfect {
        let off = [
            (s.out_missed, "to side out you kept"),
            (s.out_wrong, "sided out that the plan keeps"),
            (s.in_missed, "to bring in you left"),
            (s.in_wrong, "brought in that the plan leaves"),
        ];
        let off: Vec<String> = off.iter().filter(|(n, _)| *n > 0).map(|(n, words)| format!("{n} {words}")).collect();
        lines.push(sheet.words(&off.join(" \u{b7} ")));
    }
    let gap = sheet.px(24.0);
    let copies = vec![
        copies(sheet, "The plan: out", &drill.plan.out, false).weighted(1.0, true),
        copies(sheet, "The plan: in", &drill.plan.into, true).weighted(1.0, true),
    ];
    lines.push(Node::row(gap, Bias::START, copies).with(Modifier::FillMaxWidth));
    if !kotlin::is_blank(&drill.plan.note) {
        lines.push(sheet.words(&format!("Why: {}", drill.plan.note)));
    }
    let (next, does) = match rest {
        Some(when) => {
            let words =
                format!("Every plan is done for now. The next one comes round {when}: a rest between makes it stick.");
            lines.push(sheet.words(&words));
            ("Drill again anyway", PLAIN)
        }
        None => ("Next drill", PRIMARY),
    };
    lines.push(sheet.act(next, does, NEXT).outside(vec![sheet.kit.flush_start()]));
    lines
}

/// A plan's copies as small pictures, a picture a copy: what comes in at full strength, what goes out dimmed.
fn copies(sheet: &Sheet<'_>, title: &str, cards: &[CardId], strong: bool) -> Node {
    let (kit, app) = (sheet.kit, sheet.app);
    let mut lines = vec![kit.label(title, false)];
    if cards.is_empty() {
        lines.push(sheet.quiet("Nothing"));
    }
    let width = sheet.px(COPY);
    let height = kotlin_round(width as f32 / CARD_RATIO);
    let cards = counted(cards);
    // By name where a picture is not to be had: at this size a card cannot say its own.
    let known = cards.iter().filter_map(|(id, n)| Some((app.builder.cards.by_id(*id)?, *n)));
    let lacks = |(card, _): &(&Card, usize)| app.faces.nameless(Slot::Side(card.id.0), card, COPY);
    if known.clone().filter(lacks).count() > 0 {
        lines.extend(known.map(|(card, n)| sheet.words(&format!("{} \u{d7}{n}", card.name))));
        return Node::column(sheet.px(6.0), Bias::START, lines);
    }
    let mut shown = Vec::new();
    for (id, n) in cards {
        let Some(card) = app.builder.cards.by_id(id) else { continue };
        for _ in 0..n {
            let how = Shown { dimmed: !strong, corner: app.builder.plainly(card), ..Shown::default() };
            shown.push(faces::face(kit, &app.faces, Slot::Side(card.id.0), card, width, height, how));
        }
    }
    let gap = sheet.px(4.0);
    lines.push(Node::flow(gap, Along::Start, gap, shown));
    Node::column(sheet.px(6.0), Bias::START, lines)
}

/// How a plan is going: its box, how often it was right, and when it comes round again.
fn going(sheet: &Sheet<'_>, p: &Drilled) -> Node {
    let kit = sheet.kit;
    let (stat, now) = (sheet.prep.stat(&p.key), (sheet.prep.clock)());
    let name = format!("{}, {}", p.name, p.turn.words());
    let (box_, tried) =
        stat.map_or((0, "new".to_string()), |s: &DrillStat| (s.box_, format!("{}/{}", s.correct, s.seen)));
    let label = |words: &str, dp: f32| kit.label(words, true).with(Modifier::Width(sheet.px(dp)));
    let due = kit.words_line(&drill::due_words(stat, now), !drill::is_due(stat, now), TextAlign::Left);
    let standing = vec![
        label(&format!("learnt {box_} of {TOP_BOX}"), 80.0),
        label(&tried, 48.0),
        due.with(Modifier::Width(sheet.px(110.0))),
    ];
    let gap = sheet.px(12.0);
    if sheet.phone {
        let small = sheet.px(4.0);
        return sheet.column(4.0, vec![sheet.words(&name), Node::flow(gap, Along::Start, small, standing)]);
    }
    let mut row = vec![sheet.words(&name).weighted(1.0, true)];
    row.extend(standing);
    Node::row(gap, Bias::CENTER, row).with(Modifier::FillMaxWidth)
}

/// A mistake's drill: where it was, the ways to choose from, and once one is chosen what each gives up.
fn mistake(sheet: &Sheet<'_>, found: &Mistakes) -> Node {
    let (kit, prep, on) = (sheet.kit, sheet.prep, &sheet.page.drill);
    let Some(item) = on.mistake(found) else { return Node::space() };
    let now = (prep.clock)();
    let question = |item: &misplay_drills::Item| misplay_drills::question(item, found.name(&item.replay));
    let intro = "Every mistake and blunder a review found in your duels, as a position to find the better way in. Right \
                 is within an inaccuracy \u{2014} 5 points of win chance \u{2014} of the best way the app's own search \
                 found.";
    let due = drill::due_words(prep.stat(&item.key), now);
    let marked = format!("{} {} in your review \u{b7} {due}", item.mark.sign(), item.mark.words());
    let head = vec![
        kit.nu_text(&question(item), Role::Title, kit.colors.ink, Some(3), TextAlign::Left),
        sheet.words(&marked),
        sheet.act("Show the position", GOES, SHOW).outside(vec![kit.flush_start()]),
    ];
    let mut lines = vec![sheet.quiet(intro), sheet.column(6.0, head)];
    let gap = sheet.px(12.0);
    if let Some(picked) = &on.chosen {
        lines.push(kit.title(if picked.right() { "Right." } else { "Not this one." }, false));
        lines.push(sheet.words(&misplay_drills::verdict(item, picked)));
        lines.extend(item.choices.iter().map(|way| {
            let own = way == picked;
            let cost = if way.drop == 0.0 { "best".to_string() } else { format!("\u{2212}{}", pts(way.drop)) };
            let cost = format!("{}{cost}", if own { "yours \u{b7} " } else { "" });
            let words = kit.words(&way.words, own, !way.right()).weighted(1.0, true);
            Node::row(gap, Bias::CENTER, vec![words, kit.label(&cost, !way.right())]).with(Modifier::FillMaxWidth)
        }));
        lines.push(sheet.act("Next drill", PRIMARY, NEXT).outside(vec![kit.flush_start()]));
    } else {
        let down = sheet.px(10.0);
        lines.extend(item.choices.iter().enumerate().map(|(i, way)| {
            let row = vec![kit.label(&(i + 1).to_string(), true), sheet.words(&way.words).weighted(1.0, true)];
            Node::row(gap, Bias::CENTER, row).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Press(Press::new(format!("{WAY}{i}")).caption("Choose")),
                Modifier::Padding(0, down, 0, down),
            ])
        }));
    }
    lines.push(Node::space().with(Modifier::Height(sheet.px(tokens().grid.line as f32 / 2.0))));
    lines.push(kit.section("How your mistakes are going"));
    lines.extend(found.items.iter().map(|item| {
        let stat = prep.stat(&item.key).filter(|s| s.seen != 0);
        let standing = stat.map_or_else(
            || "new".to_string(),
            |s| {
                let due = drill::due_words(Some(s), now);
                format!("learnt {} of {TOP_BOX} \u{b7} {}/{} \u{b7} {due}", s.box_, s.correct, s.seen)
            },
        );
        let asked = question(item);
        let asked = asked.split(':').next().unwrap_or_default();
        let words = kit.words_line(&format!("{} {asked}", item.mark.sign()), false, TextAlign::Left);
        let row = vec![words.weighted(1.0, true), kit.label(&standing, true)];
        Node::row(gap, Bias::CENTER, row).with(Modifier::FillMaxWidth)
    }));
    sheet.column(14.0, lines)
}
