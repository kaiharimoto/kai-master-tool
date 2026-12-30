//! Whether a night made Ai play better (`duel/matches/series/nights.rs`): what is played against what, the same hands for both,
//! judged once, and no gain said that was not shown.
#![allow(clippy::expect_used)] // A test says what is missing by failing.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

use neue_core::backup::paths;
use neue_core::duel::matches::series::match_series::{Rig, SeriesDeck, SeriesGame, Stopped};
use neue_core::duel::matches::series::nights::{
    self, Answer, Asks, Knowledge, NightDeal, NightLine, NightOpponent, Nights, Seats, Switch, UnderWay,
};
use neue_core::duel::matches::series::player_series::Opponent;
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::ladder::greedy_player::GreedyPlayer;
use neue_core::duel::search::seat_door::{DoorPlayer, SeatDoor};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;

fn line(id: &str, card: i32) -> NightLine {
    NightLine { id: id.into(), title: format!("Line {id}"), needs: vec![card], cards: vec![card] }
}

fn known(at: i64, print: &str, lines: &[(&str, i32)]) -> Knowledge {
    Knowledge { print: print.into(), at, lines: lines.iter().map(|(id, card)| line(id, *card)).collect() }
}

fn opponent(id: &str, share: f64) -> Opponent {
    let deck = SeriesDeck { id: id.into(), name: format!("The {id}"), ..SeriesDeck::default() };
    Opponent { deck, share }
}

fn field() -> (Vec<Opponent>, Vec<String>) {
    (vec![opponent("lamps", 3.0), opponent("tides", 1.0)], vec!["l1".into(), "t1".into()])
}

/// A best of three as its winner's seat, or a draw.
fn games(winner: Option<i32>) -> Vec<SeriesGame> {
    let game = |first| SeriesGame { first, winner, how: "lp".into(), turns: 5 };
    if winner.is_some() { vec![game(0), game(1)] } else { vec![game(0), game(1), game(0)] }
}

const WON: Option<i32> = Some(0);
const LOST: Option<i32> = Some(1);

/// A run of `ahead` deals won by what is known now alone, `behind` by what was known before alone, and `even` by both.
fn run(ahead: usize, behind: usize, even: usize) -> UnderWay {
    let deal = |i: usize, before, after| NightDeal {
        opponent: i32::from(i % 2 == 1),
        seed: i64::try_from(i).expect("small"),
        opener: 0,
        before: games(before),
        after: games(after),
    };
    let ends = std::iter::repeat_n((LOST, WON), ahead)
        .chain(std::iter::repeat_n((WON, LOST), behind))
        .chain(std::iter::repeat_n((WON, WON), even));
    let theirs = |deck: &str| NightOpponent { deck: deck.into(), name: format!("The {deck}"), print: "p".into() };
    UnderWay {
        at: 7,
        before: known(1, "d", &[("a", 1)]),
        after: known(7, "d", &[("a", 1), ("b", 2)]),
        search: "search-v0".into(),
        field: vec![theirs("lamps"), theirs("tides")],
        deals: ends.enumerate().map(|(i, (before, after))| deal(i, before, after)).collect(),
    }
}

/// The lines are what the search reads: a new title, another order or a principle is nothing to play. A deck edited since is
/// begun with anew, or the night would weigh the edit.
#[test]
fn a_night_is_played_only_where_the_search_reads_something_else() {
    let was = known(1, "d", &[("a", 1), ("b", 2)]);
    assert_eq!(nights::asks(None, &was), Asks::First);
    let mut same = known(2, "d", &[("b", 2), ("a", 1)]);
    same.lines[0].title = "Another name".into();
    // Told twice it is one line.
    same.lines.push(line("b2", 2));
    assert_eq!(nights::asks(Some(&was), &same), Asks::Same);
    assert_eq!(nights::asks(Some(&was), &known(2, "d", &[("a", 1)])), Asks::Night, "a line lost is a change too");
    assert_eq!(nights::asks(Some(&was), &known(2, "edited", &[("a", 1)])), Asks::Changed);

    let (field, prints) = field();
    let mut n = Nights::default();
    assert_eq!((n.takes(&was), n.base.as_ref()), (Asks::First, Some(&was)));
    let more = known(3, "d", &[("a", 1), ("b", 2), ("c", 3)]);
    assert_eq!((n.takes(&more), n.base.as_ref()), (Asks::Night, Some(&was)), "held against until it is judged");
    assert!(n.declares(&more, "s", &field, &prints).is_some());
    let edited = known(4, "edited", &[("a", 1)]);
    assert_eq!((n.takes(&edited), n.base.as_ref(), &n.running), (Asks::Changed, Some(&edited), &None));
    assert!(n.declares(&edited, "s", &[], &[]).is_none(), "nobody to play against");
}

/// A run put aside goes on with the deals it declared, and is another's as soon as anything it is made of changed. No two runs
/// play the same hands: what one lost is what Ai may study for the next.
#[test]
fn a_run_goes_on_where_it_was_and_no_two_play_the_same_hands() {
    let (field, prints) = field();
    let now = known(3, "d", &[("a", 1), ("b", 2)]);
    let mut n = Nights { base: Some(known(1, "d", &[("a", 1)])), ..Nights::default() };
    let deals = n.declares(&now, "s", &field, &prints).expect("a run").deals.clone();
    let of = |o| deals.iter().filter(|d| d.opponent == o).count();
    assert_eq!((of(0), of(1)), (36, 12), "the field's shares, each seed from both openers");
    n.running.as_mut().expect("running").deals[0] =
        NightDeal { before: games(WON), after: games(LOST), ..deals[0].clone() };
    let later = Knowledge { at: 99, ..now.clone() };
    assert_eq!(n.declares(&later, "s", &field, &prints).expect("the same run").done(), (1, 48));
    assert_eq!(n.declared, 1);

    let mut seeds: Vec<BTreeSet<i64>> = vec![deals.iter().map(|d| d.seed).collect()];
    let more = known(4, "d", &[("a", 1), ("b", 2), ("c", 3)]);
    let sided = vec!["l1".to_string(), "t2".to_string()];
    let asked: [(&Knowledge, &str, &[String]); 3] =
        [(&more, "s", &prints), (&more, "s2", &prints), (&more, "s2", &sided)];
    for (i, (known, search, prints)) in (2..).zip(asked) {
        let run = n.declares(known, search, &field, prints).expect("another run");
        assert_eq!(run.done(), (0, 48));
        seeds.push(run.deals.iter().map(|d| d.seed).collect());
        assert_eq!(n.declared, i);
    }
    for (i, a) in seeds.iter().enumerate() {
        assert!(seeds[i + 1..].iter().all(|b| a.is_disjoint(b)), "run {i} shares a hand with a later one");
    }
}

/// The range is exact: six of six is the least that is shown, five of five is not, and nothing at all says nothing.
#[test]
fn better_and_worse_are_said_only_where_the_whole_range_is() {
    let answer = |ahead, behind| nights::judged(&run(ahead, behind, 4), 9).expect("judged").says();
    assert_eq!([answer(6, 0), answer(0, 6)], [Answer::Better, Answer::Worse]);
    for (ahead, behind) in [(0, 0), (5, 0), (0, 5), (8, 2), (12, 8)] {
        assert_eq!(answer(ahead, behind), Answer::NotShown, "{ahead} to {behind}");
    }
    // The tables' own figures.
    for (k, n, low, high) in [(6, 6, 0.5407, 1.0), (5, 5, 0.4782, 1.0), (8, 10, 0.4439, 0.9748), (0, 10, 0.0, 0.3085)] {
        let (a, b) = nights::range(k, n);
        assert!((a - low).abs() < 0.0001 && (b - high).abs() < 0.0001, "{k} of {n}: {a} to {b}");
    }
    assert_eq!(nights::range(0, 0), (0.0, 1.0));
}

/// Judged once, when every deal is played: then what it was held for is what the next one is held against.
#[test]
fn a_run_with_a_deal_left_has_no_answer() {
    let mut half = run(8, 0, 0);
    half.deals[7].after.clear();
    let mut n = Nights { base: Some(half.before.clone()), running: Some(half), ..Nights::default() };
    assert_eq!((n.judges(9), n.last(), n.running.is_some()), (None, None, true));
    assert_eq!(nights::judged(&UnderWay { deals: Vec::new(), ..run(0, 0, 0) }, 9), None);

    n.running = Some(run(8, 1, 3));
    let night = n.judges(9).expect("judged");
    assert_eq!((night.ahead, night.behind, night.even, night.won_before, night.won_after), (8, 1, 3, 4, 11));
    assert_eq!((night.came.as_slice(), night.went.is_empty()), (["Line b".to_string()].as_slice(), true));
    assert_eq!((n.base.as_ref().map(|b| b.lines.len()), &n.weighed), (Some(2), &None));
    assert_eq!((n.last(), &n.running), (Some(&night), &None));
    for at in 100..200 {
        n.running = Some(UnderWay { at, ..run(1, 1, 1) });
        n.judges(at + 1);
    }
    assert_eq!((n.nights.0.len(), n.last().map(|n| n.at)), (nights::KEPT, Some(199)), "the newest are kept");
}

/// What is said has its count and its range, and a "not shown" says that it is no gain.
#[test]
fn an_answer_is_said_with_its_count_and_range() {
    let words = |ahead, behind, even| {
        nights::judged(&run(ahead, behind, even), 9).expect("judged").words(&|at| format!("day {at}"))
    };
    assert_eq!(
        words(9, 1, 38),
        "Better: over the same 48 deals, with what Ai knows now the deck did better on 9, worse on 1 and alike on 38 than with what it \
         knew on day 1. Where they \
         differed it was ahead in 90 % (95 % range 55 to 100 %)."
    );
    let not = words(3, 2, 43);
    assert!(
        not.starts_with("Not shown: ")
            && not.contains("(95 % range 15 to 95 %). That is no gain and no loss: ")
            && not.ends_with("held against the same day."),
        "{not}"
    );
    let none = words(0, 0, 48);
    assert!(none.contains("No deal ended otherwise than before. That is no gain and no loss: "), "{none}");
}

/// What it lost, by opponent and turn, the most first, with the games themselves: somebody chooses what to study by it.
#[test]
fn lost_games_are_told_by_opponent_and_turn() {
    let night = nights::judged(&run(0, 5, 2), 9).expect("judged");
    // Three lost deals against the lamps and two against the tides, each of a game first and a game second.
    let told: Vec<_> = night.losses.iter().map(|l| (l.deck.as_str(), l.first, l.lost, l.of, l.turned)).collect();
    assert_eq!(
        told,
        [("lamps", true, 3, 4, 3), ("lamps", false, 3, 4, 0), ("tides", true, 2, 3, 2), ("tides", false, 2, 3, 0)]
    );
    let of: Vec<_> = night.losses[1].games.iter().map(|g| (g.seed, g.opener, g.game, g.turns)).collect();
    assert_eq!(of, [(0, 0, 2, 5), (2, 0, 2, 5), (4, 0, 2, 5)]);
    assert!(nights::judged(&run(3, 0, 3), 9).expect("judged").losses.is_empty());
    // One that was lost before too turned nothing.
    let mut lost = run(0, 1, 0);
    lost.deals[0].before = games(LOST);
    let night = nights::judged(&lost, 9).expect("judged");
    let told: Vec<_> = night.losses.iter().map(|l| (l.lost, l.turned)).collect();
    assert_eq!((night.even, told), (1, vec![(1, 0), (1, 0)]));
}

/// A draw is worse than a match won and better than one lost.
#[test]
fn a_draw_is_neither_won_nor_lost() {
    let mut drawn = run(0, 0, 4);
    let ends = [(WON, None), (None, LOST), (LOST, None), (None, WON)];
    for (deal, (before, after)) in drawn.deals.iter_mut().zip(ends) {
        (deal.before, deal.after) = (games(before), games(after));
    }
    let night = nights::judged(&drawn, 9).expect("judged");
    assert_eq!((night.ahead, night.behind, night.even, night.won_before, night.won_after), (2, 2, 0, 1, 1));
}

/// A change too small to show in one night is weighed again with what comes next, and never by itself: ten of them would else be ten
/// times nothing.
#[test]
fn what_did_not_show_is_weighed_with_the_next() {
    let (field, prints) = field();
    let first = known(1, "d", &[("a", 1)]);
    let mut n = Nights { base: Some(first.clone()), ..Nights::default() };
    let plays = |n: &mut Nights, now: &Knowledge, ends: UnderWay| {
        let run = n.declares(now, "s", &field, &prints).expect("a run");
        run.deals = ends.deals;
        n.judges(now.at + 1).expect("judged")
    };
    let second = known(2, "d", &[("a", 1), ("b", 2)]);
    assert_eq!(n.takes(&second), Asks::Night);
    assert_eq!(plays(&mut n, &second, run(3, 1, 4)).says(), Answer::NotShown);
    assert_eq!((n.base.as_ref(), n.weighed.as_ref()), (Some(&first), Some(&second)));
    assert_eq!(n.takes(&Knowledge { at: 3, ..second.clone() }), Asks::Same, "not again by itself");
    let third = known(4, "d", &[("a", 1), ("b", 2), ("c", 3)]);
    assert_eq!(n.takes(&third), Asks::Night);
    let night = plays(&mut n, &third, run(9, 0, 4));
    assert_eq!((night.says(), night.since, night.came.len()), (Answer::Better, 1, 2), "both, since the first");
    assert_eq!((n.base.as_ref(), n.weighed.as_ref()), (Some(&third), None));
}

/// An edit takes every line's proof with it. Proved again, one by one, they are what was known all along; one that was never there is news.
#[test]
fn lines_proved_again_after_an_edit_are_no_news() {
    let (field, prints) = field();
    let mut n = Nights { base: Some(known(1, "d", &[("a", 1), ("b", 2)])), ..Nights::default() };
    let at = |at, lines: &[(&str, i32)]| known(at, "edited", lines);
    assert_eq!(n.takes(&at(2, &[])), Asks::Changed);
    assert_eq!(n.takes(&at(3, &[("a", 1)])), Asks::Same);
    let news = at(4, &[("a", 1), ("c", 3)]);
    assert_eq!(n.takes(&news), Asks::Night);
    assert_eq!(n.declares(&news, "s", &field, &prints).map(|r| r.before.lines.len()), Some(1));
    // Another comes back in the middle of a run: the run was held against too little.
    let more = at(5, &[("a", 1), ("c", 3), ("b", 2)]);
    assert_eq!(n.takes(&more), Asks::Night);
    let run = n.declares(&more, "s", &field, &prints).expect("another");
    assert_eq!((run.before.lines.len(), run.after.lines.len()), (2, 3));
    assert_eq!(n.declared, 2);

    // A night that was better without one settles it: should it come back, it is weighed.
    let mut n = Nights { base: Some(known(1, "d", &[("a", 1), ("b", 2), ("z", 9)])), ..Nights::default() };
    n.takes(&at(2, &[("a", 1), ("b", 2)]));
    let without = at(3, &[("a", 1)]);
    assert_eq!(n.takes(&without), Asks::Night);
    n.declares(&without, "s", &field, &prints).expect("a run").deals = self::run(8, 0, 0).deals;
    assert_eq!(n.judges(4).map(|night| night.says()), Some(Answer::Better));
    assert_eq!(n.takes(&at(5, &[("a", 1), ("b", 2)])), Asks::Night);
    assert_eq!(n.takes(&at(6, &[("a", 1), ("z", 9)])), Asks::Same, "one no night has weighed is still no news");
}

/// Kept and read again as it was; what a later build adds is passed by, and what does not read is nothing to write over.
#[test]
fn a_decks_nights_are_read_as_they_were_kept() {
    let mut n = Nights { deck: "d".into(), base: Some(known(1, "d", &[("a", 1)])), ..Nights::default() };
    n.running = Some(run(3, 1, 2));
    n.judges(9);
    n.running = Some(run(1, 0, 0));
    let text = nights::write(&n);
    assert_eq!(nights::read(&text).as_ref(), Some(&n));
    assert_eq!(nights::read(&text.replacen('{', r#"{"later":[1],"#, 1)).as_ref(), Some(&n));
    assert_eq!(nights::read(&text[..text.len() - 9]), None);
    assert_eq!(Answer::of("a word of later"), Answer::NotShown);
    let path = nights::path("d/../e");
    assert!(path.starts_with("brain/") && path.ends_with("/nights.json") && !path.contains(".."), "{path}");
}

/// On until the person says no; a file that does not read may be that no.
#[test]
fn the_switch_is_on_until_the_person_says_no() {
    let on = |text| Switch::read(text).map(|s| s.on);
    assert_eq!([on(None), on(Some("{}")), on(Some(r#"{"on":fal"#))], [Some(true), Some(true), None]);
    let written = [true, false].map(|on| Switch { on }.write());
    assert_eq!(written.each_ref().map(|text| Switch::read(Some(text)).map(|s| s.on)), [Some(true), Some(false)]);
}

/// Both files stay on this device: no backup and no sync takes them.
#[test]
fn a_decks_nights_and_the_switch_stay_on_this_device() {
    for path in [nights::path("d"), nights::SWITCH.to_string()] {
        assert!(paths::ai_private(&path), "{path}");
    }
}

/// The greedy player, which says what its seat was handed.
struct Spy(Rc<RefCell<Vec<BTreeSet<i32>>>>);

impl DoorPlayer for Spy {
    fn engine(&self) -> String {
        "spy".into()
    }

    fn cue(&mut self, door: &mut dyn SeatDoor) {
        let lines = door.seen().lines;
        self.0.borrow_mut().push(lines.into_iter().flat_map(|l| l.cards).collect());
        GreedyPlayer.cue(door);
    }
}

/// Both play the same hands, each with its own lines, and the field's seat is handed none. A deal cut short is no deal.
#[test]
fn both_play_the_same_hands_each_with_its_own_lines() {
    let kit = bench::kit();
    let decks = bench::decks();
    let ids = |all: &[i32]| all.iter().map(|c| CardId(*c)).collect::<Vec<_>>();
    let deck = |i: usize| {
        let deck = Deck { main: ids(&decks[i].main), extra: ids(&decks[i].extra), side: Vec::new() };
        SeriesDeck { id: decks[i].id.clone(), name: decks[i].id.clone(), deck, ..SeriesDeck::default() }
    };
    let (mine, them) = (deck(0), vec![Opponent { deck: deck(1), share: 1.0 }]);
    // Two cards both decks hold: some hand of either could start each line, and only the deck's own may be told so.
    let held = |i: usize| decks[i].main.iter().copied().collect::<BTreeSet<i32>>();
    let cards: Vec<i32> = held(0).intersection(&held(1)).copied().take(2).collect();
    let mut n = Nights { base: Some(known(1, "d", &[("a", cards[0])])), ..Nights::default() };
    let now = known(2, "d", &[("b", cards[1])]);
    let run = n.declares(&now, "spy", &them, &["t".to_string()]).expect("a run");
    run.deals.truncate(3);

    let (own, theirs) = (Rc::new(RefCell::new(Vec::new())), Rc::new(RefCell::new(Vec::new())));
    let spy = |heard: &Rc<RefCell<Vec<BTreeSet<i32>>>>| {
        let heard = Rc::clone(heard);
        move |_: &Deck| -> Box<dyn DoorPlayer> { Box::new(Spy(Rc::clone(&heard))) }
    };
    let (mine_sits, theirs_sits) = (spy(&own), spy(&theirs));
    let seats = Seats { own: &mine_sits, field: &theirs_sits };
    let is_extra = |_: CardId| false;
    let rig = Rig { kit: &kit, is_extra: &is_extra, turns: 6 };
    let after = |at: i32| -> (Rc<Cell<i32>>, Stopped) {
        let asked = Rc::new(Cell::new(0));
        let counts = Rc::clone(&asked);
        (asked, Rc::new(move || counts.replace(counts.get() + 1) >= at))
    };
    let (looks, whole) = after(i32::MAX);
    assert_eq!(nights::plays(&mut run.clone(), &mine, &them, &rig, &seats, &whole).ok(), Some(true));
    // Cut in the first of its two matches, in the second, and at its very last look.
    for at in [9, looks.get() * 3 / 4, looks.get() - 1] {
        assert_eq!(nights::plays(run, &mine, &them, &rig, &seats, &after(at).1).ok(), Some(false), "{at}");
        assert_eq!(run.done(), (0, 3), "nothing of a deal cut short is kept: {at} of {}", looks.get());
    }
    own.borrow_mut().clear();

    let never: Stopped = Rc::new(|| false);
    for done in 1..=3 {
        assert_eq!(nights::plays(run, &mine, &them, &rig, &seats, &never).ok(), Some(true));
        assert_eq!(run.done(), (done, 3));
    }
    assert_eq!(nights::plays(run, &mine, &them, &rig, &seats, &never).ok(), Some(false), "none is left");
    // This player heeds no line, so the same hands are the same games.
    assert!(run.deals.iter().all(|d| d.before == d.after), "{:?}", run.deals);
    let handed: BTreeSet<Vec<i32>> = own.borrow().iter().map(|l| l.iter().copied().collect()).collect();
    assert!(handed.contains(&vec![cards[0]]) && handed.contains(&vec![cards[1]]), "{handed:?}");
    assert!(!handed.contains(&cards), "never both versions at once: {handed:?}");
    assert!(theirs.borrow().iter().all(BTreeSet::is_empty), "the field's seat reads none of it");
    let night = n.judges(9).expect("judged");
    assert_eq!((night.says(), night.even), (Answer::NotShown, 3));
}
