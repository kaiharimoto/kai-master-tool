//! The studio's made-up practice, one for one (`NeueStudio.kt`'s `--prep-demo`, `--ledger-demo` and `--field-demo`), over the
//! web a shot opens.

use neue_core::ai::meta::field_store::{self, FieldSnapshot, StoredList};
use neue_core::deck::deck_versions::Saved;
use neue_core::hand::hand_goal::{Ask, HandGoal};
use neue_core::kotlinx;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::prep::prep_plan;
use neue_core::stored::generated::{DrillStat, PrepDoc, PrepEvent, PrepProfile, TestGame};
use neue_pages::field;
use neue_pages::library;
use neue_pages::prep::{self, Prep, Tab};
use neue_pages::shell::App;
use neue_pages::webs::Webs;

const DAY: i64 = 86_400_000;
/// The moment the studio's pictures of Prep count from: 22 December 2026.
pub const PICTURED: i64 = 1_797_975_000_000;
/// The person a shot's decklist is of.
const PLAYER: &str = "Robin Example";
/// Who the last of a week's games are against, a deck of no web.
const LOOSE: &str = "Paper Comet";

/// A game with nothing said of it.
pub fn bare() -> TestGame {
    kotlinx::constant(r#"{"id":"","at":0,"deckId":null,"opponent":"","opponentName":"","turn":"","result":""}"#)
}

/// Two questions of the deck's groups (`--questions=demo`).
pub fn questions(app: &mut App) {
    let groups: Vec<(String, String)> =
        app.builder.groups.groups.ordered().iter().map(|g| (g.id.clone(), g.name.clone())).collect();
    let opens = HandGoal { name: "Opens".into(), ..HandGoal::blank("q-1") }.with(&groups[0].0, Ask::AtLeast1);
    let condition = format!("\"{}\">=1 | \"{}\">=1 & Ungrouped<=2", groups[0].1, groups[1].1);
    let brick = HandGoal { name: "No brick".into(), condition, ..HandGoal::blank("q-2") };
    for goal in [opens, brick] {
        app.builder.ask(&goal);
    }
}

/// The web's decks by id and name, the person's first deck apart.
fn field_of(app: &App) -> (String, Option<String>, Vec<(String, String)>) {
    let webs = app.held::<Webs>().expect("the webs");
    let web = webs.selected().expect("a web");
    let mine = web.entries.iter().find(|e| e.mine).map(|e| e.deck_id.clone());
    let named = |id: &str| (id.to_string(), webs.deck(id).expect("kept").entry.name.clone());
    let foes = web.entries.iter().filter(|e| Some(&e.deck_id) != mine.as_ref()).map(|e| named(&e.deck_id)).collect();
    (web.id.clone(), mine, foes)
}

fn commit(app: &mut App, doc: PrepDoc) {
    app.with(|prep: &mut Prep, app| prep.commit(app, doc, false));
}

fn doc(app: &App) -> PrepDoc {
    app.held::<Prep>().expect("Prep").doc().clone()
}

/// `--prep-demo=true`: an event twelve days off on the web's field, a week of practice, three rounds and a drill.
pub fn prep(app: &mut App) {
    let (web, mine, foes) = field_of(app);
    let today = app.with(|prep: &mut Prep, _| {
        prep.clock = || PICTURED;
        prep_plan::epoch_day(Some(&prep.today())).expect("a day")
    });
    let event = PrepEvent {
        tier: 2,
        attendance: 96,
        web_id: Some(web),
        deck_id: mine.clone(),
        deadline: Some(prep_plan::iso_of(today + 10)),
        check_in: Some("Saturday 9:00, closes 9:45".to_string()),
        checked: vec!["id".to_string(), "dice".to_string()],
        other_share: 10,
        other_win: 45,
        name: "Regional Qualifier".to_string(),
        date: prep_plan::iso_of(today + 12),
        ..kotlinx::constant(r#"{"id":"ev-demo","name":"","date":""}"#)
    };
    let mut doc = doc(app).put(event);
    doc.active = Some("ev-demo".to_string());
    doc.profile = PrepProfile { name: PLAYER.into(), card_game_id: "0412345678".into(), country: "USA".into() };
    let mut names = foes;
    names.push((LOOSE.to_string(), LOOSE.to_string()));
    let last = names.len() - 1;
    for (n, result) in ["W", "L", "W", "W", "L", "W", "L", "L", "W", "D", "W", "L"].into_iter().enumerate() {
        let at = n % names.len();
        doc = doc.record(TestGame {
            id: format!("g{n}"),
            at: 1_000 * n as i64,
            deck_id: mine.clone(),
            opponent: names[at].0.clone(),
            opponent_name: names[at].1.clone(),
            turn: if n % 2 == 0 { "FIRST" } else { "SECOND" }.to_string(),
            game: 1 + (n % 3) as i32,
            result: result.to_string(),
            minutes: Some(if at == last { 19 } else { 12 }),
            reason: (result == "L").then(|| "INTERRUPTED".to_string()),
            ..bare()
        });
    }
    let rounds = [
        ("r1", 99_000, 0, "W", "2\u{2013}1"),
        ("r2", 99_500, 1, "L", "1\u{2013}2"),
        ("r3", 99_800, last, "W", "2\u{2013}0"),
    ];
    for (i, (id, at, foe, result, note)) in rounds.into_iter().enumerate() {
        doc = doc.record(TestGame {
            id: id.to_string(),
            at,
            deck_id: mine.clone(),
            opponent: names[foe].0.clone(),
            opponent_name: names[foe].1.clone(),
            result: result.to_string(),
            note: note.to_string(),
            event_id: Some("ev-demo".to_string()),
            round: Some(i as i32 + 1),
            ..bare()
        });
    }
    let stat: DrillStat = kotlinx::constant(r#"{"seen":3,"correct":2,"lastAt":1,"box":2}"#);
    doc.drills.0 = vec![("m1:FIRST".to_string(), stat)];
    commit(app, doc);
}

/// `--prep-tab=`.
pub fn tab(name: &str) -> Tab {
    match name {
        "PLAN" => Tab::Plan,
        "PRACTICE" => Tab::Practice,
        "DRILLS" => Tab::Drills,
        "DECKLIST" => Tab::Decklist,
        "DAY" => Tab::Day,
        _ => panic!("no tab {name}"),
    }
}

/// `--ledger-demo=true`: three versions of the deck, the games spread over them with opening hands and bricks, some against
/// Ai, and two against an earlier list of a deck of the web.
pub fn ledger(app: &mut App) {
    let (_, mine, foes) = field_of(app);
    let mine = mine.expect("a deck of one's own");
    let deck = |app: &App, id: &str| app.held::<Webs>().and_then(|w| w.deck(id)).expect("kept").entry.clone();
    let (me, foe) = (deck(app, &mine), deck(app, &foes[0].0));
    let main = me.deck.main.clone();
    let mut other: Vec<CardId> = Vec::new();
    for id in &foe.deck.main {
        if !main.contains(id) && !other.contains(id) {
            other.push(*id);
        }
    }
    let variant = |k: usize| {
        let kept = main[..main.len() - k].iter().chain(other.iter().take(k)).copied().collect();
        Deck { main: kept, ..me.deck.clone() }
    };
    let lists = [variant(3), variant(1), me.deck.clone()];
    for (i, deck) in lists.iter().enumerate() {
        let at = PICTURED - (20 - i as i64 * 9) * DAY;
        let saved = Saved { deck_id: &mine, deck, name: &me.name, at, parent_deck: None, parent_print: None };
        let root = app.folder.as_ref().expect("a folder");
        let cards = &app.builder.cards;
        library::record(root, &saved, Some(&|id| cards.by_id(id)));
    }
    let prints: Vec<Option<String>> = lists.iter().map(|deck| prep::print_of(app, deck)).collect();
    let mut doc = doc(app);
    for (i, g) in doc.games.iter_mut().filter(|g| g.round.is_none()).enumerate() {
        g.deck_print.clone_from(&prints[(i / 4).min(2)]);
        g.opening = Some(main.iter().skip((i * 7) % (main.len() - 5)).take(5).map(|id| id.0).collect());
        if g.result == "L" && i % 3 == 0 {
            g.reason = Some("BRICK".to_string());
        }
    }
    let against = |id: String, at: i64, result: &str| TestGame {
        id,
        at,
        deck_id: Some(mine.clone()),
        opponent: foe.id.clone(),
        opponent_name: foe.name.clone(),
        turn: "FIRST".to_string(),
        result: result.to_string(),
        ..bare()
    };
    for (k, result) in ["W", "W", "L", "W", "L", "W"].into_iter().enumerate() {
        doc = doc.record(TestGame {
            turn: if k % 2 == 0 { "FIRST" } else { "SECOND" }.to_string(),
            deck_print: prints[2].clone(),
            source: Some("ai".to_string()),
            ..against(format!("ai{k}"), 200_000 + k as i64, result)
        });
    }
    let mut cards: Vec<i32> = Vec::new();
    for id in foe.deck.main.iter().chain(&foe.deck.extra) {
        if !cards.contains(&id.0) {
            cards.push(id.0);
        }
    }
    for (k, result) in ["L", "W"].into_iter().enumerate() {
        doc = doc.record(TestGame {
            opponent: format!("web-old-{k}"),
            opponent_name: format!("{} (old list)", foe.name),
            deck_print: prints[1].clone(),
            source: Some("person".to_string()),
            opponent_cards: Some(cards[1..].to_vec()),
            ..against(format!("old{k}"), 150_000 + k as i64, result)
        });
    }
    commit(app, doc);
}

/// `--field-demo=true`: the web's own decks kept as the field last read, four lists each.
pub fn lists(app: &mut App) {
    let webs = app.held::<Webs>().expect("the webs");
    let decks: Vec<_> = webs.decks_of(webs.selected().expect("a web")).into_iter().map(|d| d.entry.clone()).collect();
    let codes = |ids: &[CardId]| -> Vec<i32> { ids.iter().map(|id| id.0).collect() };
    let mut lists: Vec<StoredList> = Vec::new();
    for (d, entry) in decks.iter().enumerate() {
        for (p, place) in ["Winner", "Top 4", "Top 8", "Top 16"].into_iter().enumerate() {
            let mut main = codes(&entry.deck.main);
            if p == 3 && main.len() > 40 {
                main.pop();
            }
            lists.push(StoredList {
                players: Some(96),
                days_ago: 3 + p as i32 * 6,
                main,
                extra: codes(&entry.deck.extra),
                side: codes(&entry.deck.side),
                number: 1_000 + (d * 10 + p) as i32,
                name: entry.name.clone(),
                event: format!("Demo Regional {}", p + 1),
                placement: place.to_string(),
                ..kotlinx::constant(r#"{"number":0,"name":"","event":"","placement":""}"#)
            });
        }
    }
    let read_at = neue_pages::library::now();
    let snapshot = FieldSnapshot { read_at, format: "TCG".into(), tier: 2, days: 45, as_of: None, lists };
    let root = app.folder.as_ref().expect("a folder");
    root.create_dir("field").expect("made");
    root.write("field/latest.json", field_store::encode(&snapshot).expect("written").as_bytes()).expect("kept");
    field::load(app);
}
