//! The ladder in Test scores as a person has it: read, played a game at a time on a thread of its own, stopped, and its
//! candidates judged once their deals are played.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::ai::window;
use common::window::Window;
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::ladder::ladder::{
    self as ladder_of, BLANK_FAST, FAST, GREEDY, LadderBook, LadderGame, LadderMatch, LadderRoster, PAIRING, fast,
};
use neue_core::duel::search::search_version::{self, SearchVersion};
use neue_pages::ai::hands;
use neue_pages::ai::ladder::Ladders;
use neue_pages::builder::Form;

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 6000), 1.0);
const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (945, 16_000), 2.625);
const BOOK: &str = "duel/ladder.json";

fn put(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(path, text.as_bytes()).expect("written");
}

fn kept(w: &Window, path: &str) -> Option<String> {
    let root = w.hands.app.folder.clone().expect("a folder");
    root.read(path).ok().map(|bytes| String::from_utf8(bytes).expect("words"))
}

fn version(w: &Window, n: i32) -> SearchVersion {
    search_version::decode(&kept(w, &format!("duel/search/value-{n}.json")).expect("a version")).expect("it reads")
}

/// Waited for, the window hearing what came meanwhile.
fn until(w: &mut Window, what: &str, is: impl Fn(&Window) -> bool) {
    let since = Instant::now();
    while since.elapsed() < Duration::from_mins(2) {
        w.settled();
        if is(w) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("never {what}: {:?}", w.said());
}

/// All of it read: what comes meanwhile moves the page, and a press with it.
fn read(w: &mut Window) {
    until(w, "read", |w| w.has("ai:trust:open:0") && !w.mentions("Reading the"));
}

fn open(at: (Form, (i32, i32), f32), book: Option<&LadderBook>, versions: &[SearchVersion]) -> Window {
    let (mut w, _) = window(at);
    if let Some(book) = book {
        put(&w, BOOK, &ladder_of::encode(book));
    }
    for v in versions {
        put(&w, &format!("duel/search/value-{}.json", v.n), &search_version::encode(v).expect("written"));
    }
    hands::open_scores(&mut w.hands.app);
    read(&mut w);
    w
}

fn press(w: &mut Window, name: &str) {
    w.click(name);
    w.settled();
}

fn is_running(w: &Window) -> bool {
    w.hands.app.held::<Ladders>().is_some_and(Ladders::running)
}

/// The search in use with its ties told apart by a key, as the first run makes it.
fn candidate() -> SearchVersion {
    search_version::canonical_ties(&search_version::v0(), 2, 1)
}

/// Every game the ladder owes for `versions`, the candidate `ahead` in as many of its deals, less those `not` is true of.
fn full(versions: &[SearchVersion], ahead: i32, not: impl Fn(&LadderMatch) -> bool) -> LadderBook {
    let roster = LadderRoster::new(search_version::all(versions));
    let print = bench::print(&bench::kit());
    let game = |m: LadderMatch| {
        let own = m.players.iter().position(|p| *p == fast(2)).filter(|_| m.seed.n <= ahead);
        let winner = own.map_or(0, |seat| i32::try_from(seat).expect("a seat"));
        LadderGame {
            seed: m.seed.n,
            players: m.players,
            winner: Some(winner),
            how: "lp".into(),
            turns: 4,
            bench: print.clone(),
            at: 1,
            pairing: PAIRING,
        }
    };
    let owed = ladder_of::owed(&LadderBook::default(), &roster, &print);
    LadderBook { games: owed.into_iter().filter(|m| !not(m)).map(game).collect(), ..LadderBook::default() }
}

fn last_blank(m: &LadderMatch) -> bool {
    m.seed.n == 24 && m.players == [BLANK_FAST, GREEDY]
}

/// The candidate's last deal, from the one seat.
fn its_last(m: &LadderMatch) -> bool {
    m.seed.n == 24 && m.players == [fast(2), FAST.to_string()]
}

#[test]
fn nothing_is_played_until_it_is_asked_and_stop_leaves_what_was_kept() {
    let mut w = open(DESK, None, &[]);
    assert!(w.says("The app's own search, on its ladder") && w.mentions("The search in use is v0"), "{:?}", w.said());
    assert!(w.says("Play 264 games") && w.mentions("Nothing played yet."), "{:?}", w.said());
    assert!(kept(&w, BOOK).is_none() && !is_running(&w));
    press(&mut w, "ai:ladder:play");
    until(&mut w, "begun", |w| w.mentions("Seed 1: Search v0 \u{b7} Fast against Greedy"));
    // The candidate with its ties told apart is made as the ladder is first run, and its deals are owed too.
    assert!(w.says("Playing") && w.mentions("1 of 312"), "{:?}", w.said());
    let made = version(&w, 2);
    assert_eq!((made.ties.as_str(), made.parent, made.verdict), (search_version::CANONICAL, Some(0), None));
    press(&mut w, "ai:ladder:stop");
    assert!(!is_running(&w) && w.has("ai:ladder:play") && !w.says("Playing"), "{:?}", w.said());
}

#[test]
fn a_game_played_is_kept_and_a_candidate_whose_deals_are_all_played_is_judged() {
    let versions = [candidate()];
    let mut w = open(DESK, Some(&full(&versions, 24, its_last)), &versions);
    assert!(w.says("Play 1 more") && w.mentions("The search in use is v0") && w.mentions("311 games counted"));
    press(&mut w, "ai:ladder:play");
    until(&mut w, "over", |w| !is_running(w));
    let book = ladder_of::read(&kept(&w, BOOK).expect("kept")).expect("it reads");
    let last = book.games.last().expect("a game");
    assert_eq!((book.games.len(), last.seed, last.players[0].clone()), (312, 24, fast(2)));
    assert!(last.at > 1 && last.turns > 1);
    let verdict = version(&w, 2).verdict.expect("judged");
    assert!(verdict.pass && verdict.wins >= 23, "{verdict:?}");
    // It plays at the table from now on, and nothing is owed until the next step is made.
    assert!(w.says("Tune") && w.mentions("The search in use is v2") && w.says("Clearly ahead"), "{:?}", w.said());
    assert!(w.mentions("It replaces Search v0."), "{:?}", w.said());
}

#[test]
fn tuning_makes_the_next_step_and_plays_it() {
    let versions = [candidate()];
    let mut w = open(DESK, Some(&full(&versions, 0, |_| false)), &versions);
    assert!(w.mentions("Search v0 stays the search in use."), "{:?}", w.said());
    press(&mut w, "ai:ladder:tune");
    until(&mut w, "begun", |w| w.mentions("Seed 1: Search v3"));
    assert!(w.says("Tuning \u{b7} Playing"), "{:?}", w.said());
    let step = version(&w, 3);
    assert_eq!((step.step.as_deref(), step.parent), (Some("interruptions up"), Some(0)));
    press(&mut w, "ai:ladder:stop");
    assert!(!is_running(&w));
}

#[test]
fn a_ladder_that_cannot_be_read_is_never_played_over() {
    let (mut w, _) = window(DESK);
    put(&w, BOOK, "a newer ladder");
    put(&w, "duel/search/value-2.json", "a newer version");
    hands::open_scores(&mut w.hands.app);
    read(&mut w);
    press(&mut w, "ai:ladder:play");
    until(&mut w, "said", |w| w.mentions("could not be read just now, so nothing was played"));
    until(&mut w, "over", |w| !is_running(w));
    assert_eq!(kept(&w, BOOK).as_deref(), Some("a newer ladder"));
    // Once it can be, it goes on, and no version takes the number of one it cannot read.
    put(&w, BOOK, &ladder_of::encode(&LadderBook::default()));
    press(&mut w, "ai:ladder:play");
    until(&mut w, "begun", |w| w.mentions("Seed 1: "));
    press(&mut w, "ai:ladder:stop");
    assert_eq!(kept(&w, "duel/search/value-2.json").as_deref(), Some("a newer version"));
    assert_eq!(version(&w, 3).ties, search_version::CANONICAL);
}

#[test]
fn of_many_versions_the_newest_are_shown_and_the_rest_counted() {
    let v0 = search_version::v0();
    let steps = search_version::steps();
    let versions: Vec<SearchVersion> =
        (2..=7).zip(&steps).map(|(n, step)| search_version::apply(&v0, step, n, 1)).collect();
    let w = open(DESK, Some(&full(&versions, 24, |_| false)), &versions);
    assert!(w.mentions("2 more versions tried; the best of them, Search v"), "{:?}", w.said());
    assert!(w.says("2 more candidates judged: 0 passed."), "{:?}", w.said());
    for (n, is) in [(2, true), (3, false), (4, false), (5, true), (6, true), (7, true)] {
        assert_eq!(w.says(&format!("Search v{n} \u{b7} Fast")), is, "v{n}");
    }
    assert!(w.mentions("the anchor \u{b7} ") && w.mentions(" owed \u{b7} cards written 100 %"), "{:?}", w.said());
}

#[test]
fn on_a_phone_it_reads_the_same() {
    let versions = [candidate()];
    let w = open(PHONE, Some(&full(&versions, 24, last_blank)), &versions);
    assert!(w.has("ai:ladder:play") && w.says("Search v2 \u{b7} Fast"), "{:?}", w.said());
}

/// A version that won its place before the referee and the players were mended keeps it, and its row says so.
#[test]
fn a_version_that_won_under_earlier_rules_says_so() {
    let verdict = search_version::GateRecord {
        wins: 9,
        losses: 1,
        ties: 14,
        p: 0.01,
        bar: 0.05,
        pass: true,
        bench: String::new(),
        at: 1,
        pairing: 2,
    };
    let versions = [SearchVersion { verdict: Some(verdict), ..candidate() }];
    let w = open(DESK, Some(&full(&versions, 0, |m| m.players.contains(&fast(2)))), &versions);
    assert!(w.mentions("The search in use is v2"), "{:?}", w.said());
    assert!(w.mentions("It won under earlier rules, and is asked again"), "{:?}", w.said());
}

/// Games from before the rules were changed are there and not counted: that is said, and not that nothing was played.
#[test]
fn a_ladder_of_earlier_games_says_they_are_kept_and_not_counted() {
    let mut book = full(&[], 0, |_| false);
    book.games.iter_mut().for_each(|game| game.pairing = PAIRING - 1);
    let w = open(DESK, Some(&book), &[]);
    assert!(w.mentions("264 games are kept from before the rules or the bench were changed"), "{:?}", w.said());
    assert!(!w.mentions("Nothing played yet") && w.says("Play 264 games"), "{:?}", w.said());
}

/// The app ended between the last game and its verdict: the next look at the ladder judges it, with nothing left to play.
#[test]
fn a_candidate_whose_last_game_was_kept_without_a_verdict_is_judged_when_the_ladder_is_read() {
    let versions = [candidate()];
    let mut w = open(DESK, Some(&full(&versions, 24, |_| false)), &versions);
    until(&mut w, "judged", |w| w.mentions("The search in use is v2"));
    assert!(version(&w, 2).verdict.is_some_and(|verdict| verdict.pass));
    assert!(w.says("Tune") && !is_running(&w), "{:?}", w.said());
}

/// B1755: what beat a version that has lost its place since is not in use by it, says so, and its games are among those owed.
#[test]
fn a_version_that_beat_one_that_fell_is_asked_anew() {
    let record = |pass| search_version::GateRecord {
        wins: 24,
        losses: 0,
        ties: 0,
        p: 0.0,
        bar: 0.05,
        pass,
        bench: String::new(),
        at: 1,
        pairing: PAIRING,
    };
    let fell = SearchVersion { verdict: Some(record(false)), ..candidate() };
    let beat = SearchVersion { verdict: Some(record(true)), ..search_version::apply(&fell, "hold up", 3, 1) };
    let versions = [fell, beat];
    let mut book = full(&versions, 0, |_| false);
    for game in &mut book.games {
        if let Some(seat) = game.players.iter().position(|p| *p == fast(3)) {
            game.winner = Some(i32::try_from(seat).expect("a seat"));
        }
    }
    let mut w = open(DESK, Some(&book), &versions);
    assert!(w.mentions("The search in use is v0"), "{:?}", w.said());
    assert!(w.mentions("What it beat has lost its place since, so it is asked anew"), "{:?}", w.said());
    assert!(w.says("Play 48 more"), "{:?}", w.said());
    press(&mut w, "ai:ladder:play");
    until(&mut w, "asked anew", |w| w.mentions("Seed 1: Search v4"));
    press(&mut w, "ai:ladder:stop");
    let (anew, was) = (version(&w, 4), version(&w, 3));
    assert_eq!((anew.parent, anew.hold, anew.verdict), (Some(0), was.hold, None));
    assert!(was.verdict.is_some_and(|verdict| verdict.pass));
}
