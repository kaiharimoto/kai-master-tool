//! `:neue`'s `CompanionSessionTest` and `CompanionCardsTest` transcribed (`docs/rust/R5.md`, R5.3), with the cases they
//! leave to Kotlin's own library: what a stored match may hold and what is refused. The Kotlin lines are pinned in
//! `neue-lanes/tests/companion_pins.rs`.
//!
//! The Compose tests (the card reader on a page, `MatchBoardTest`) are held by the page's own, in `neue-pages`.

use neue_core::companion::cards::{self, Gallery};
use neue_core::companion::session::{self, CompanionSession, LifeChange, LifeTotals, Player, RoundInstant, RoundTimer};
use neue_core::companion::tilt::{self, CompanionTilt};
use neue_core::model::card::{Attribute, BanStatus, Card, CardId};
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::motion::device_tilt::Tilt;
use neue_core::motion::lean_pose::MAX_DEGREES;
use neue_core::search::card_index::CardIndex;

fn at(millis: i64) -> RoundInstant {
    RoundInstant { elapsed: 60_000 + millis, wall: 1_000_000 + millis }
}

fn round(minutes: i32) -> RoundTimer {
    RoundTimer::new(minutes).expect("a round")
}

#[test]
fn the_timer_starts_on_a_tap_and_counts_past_zero_without_ticks() {
    let idle = RoundTimer::default();
    assert!(idle.fresh());
    assert_eq!(session::round_time(idle.seconds_at(at(30_000))), "50:00");
    let timer = idle.toggle(at(30_000));
    assert!(timer.running() && !timer.fresh());
    assert_eq!(session::round_time(timer.seconds_at(at(31_000))), "49:59");
    assert_eq!(session::round_time(timer.seconds_at(at(3_029_999))), "00:01");
    assert_eq!(session::round_time(timer.seconds_at(at(3_030_000))), "00:00");
    assert_eq!(session::round_time(timer.seconds_at(at(3_031_000))), "\u{2212}00:01");
    assert_eq!(session::round_time(timer.seconds_at(at(3_233_000))), "\u{2212}03:23");
    let longer = RoundTimer { extension: 4, ..timer };
    assert_eq!(session::round_time(longer.seconds_at(at(3_233_000))), "00:37");
    assert_eq!(longer.reset(), idle);
    assert_eq!((longer.longer().extension, longer.shorter().extension, idle.shorter().extension), (5, 3, 0));
}

#[test]
fn a_pause_keeps_fractions_and_a_reboot_is_read_off_the_wall_clock() {
    let paused = round(60).toggle(at(0)).toggle(at(2_990));
    assert!(!paused.running() && !paused.fresh());
    assert_eq!(paused.elapsed_at(at(90_000)), 2_990);
    let running = paused.toggle(at(90_000));
    assert_eq!(session::round_time(running.seconds_at(at(90_010))), "59:57");
    assert_eq!(running.elapsed_at(RoundInstant { wall: 0, ..at(90_020) }), 3_010);
    assert_eq!(running.elapsed_at(RoundInstant { elapsed: 100, ..at(97_000) }), 9_990);
    assert_eq!(running.elapsed_at(RoundInstant { elapsed: 10, wall: 0 }), 2_990);
    assert_eq!((RoundTimer::new(0), RoundTimer::new(1000)), (None, None));
    assert_eq!((session::MOST_MINUTES, session::ROUNDS, session::START_LIFE), (999, [40, 45, 50, 60], 8000));
    const { assert!(session::FILE.encode_defaults && !session::FILE.ignore_unknown_keys) };
    assert!(RoundTimer::new(1).is_some() && RoundTimer::new(999).is_some());
    // The next second is what is left of this one, a paused clock's banked fraction counted.
    assert_eq!(running.next_second(at(90_000)), 10);
    assert_eq!(running.next_second(at(90_010)), 1000);
    assert_eq!(running.next_second(at(90_011)), 999);
}

#[test]
fn a_life_history_and_undo_across_games_leave_the_clock_and_the_notes_alone() {
    assert_eq!(Player::ENTRIES.map(Player::label), ["You", "Opponent"]);
    let words = [LifeChange::Subtract, LifeChange::Add, LifeChange::Set, LifeChange::Half].map(LifeChange::label);
    assert_eq!(words, ["Subtract", "Add", "Set", "Half"]);
    let start = CompanionSession {
        timer: round(40).toggle(at(0)),
        notes: "Round 3".into(),
        saved_deck_id: Some("a".into()),
        look: Some("dark".into()),
        ..CompanionSession::default()
    };
    let first = start.change(Player::Me, LifeChange::Subtract, 1250, at(30_000));
    assert_eq!(first.totals(), LifeTotals { you: 6750, opponent: 8000, game: 1 });
    assert_eq!((first.history.len(), first.history[0].seconds), (1, 2370));
    assert_eq!(first.history[0].describe(&LifeTotals::default()), first.description(0));
    assert_eq!((first.totals().of(Player::Me), first.totals().of(Player::Other)), (6750, 8000));
    assert_eq!(first.description(0), "You  8000  \u{2212}1250  \u{2192}  6750");
    let next = first.change(Player::Other, LifeChange::Add, 750, at(50_000));
    assert_eq!(next.totals(), LifeTotals { you: 6750, opponent: 8750, game: 1 });
    assert_eq!(next.description(1), "Opponent  8000  +750  \u{2192}  8750");
    let set = next.change(Player::Other, LifeChange::Set, 7777, at(60_000));
    let half = set.change(Player::Other, LifeChange::Half, 0, at(65_000));
    assert_eq!(half.totals(), LifeTotals { you: 6750, opponent: 3888, game: 1 });
    let end = half.change(Player::Me, LifeChange::Subtract, 9999, at(70_000));
    assert_eq!(end.totals(), LifeTotals { you: 0, opponent: 3888, game: 1 });
    assert_eq!(end.change(Player::Me, LifeChange::Subtract, 200, at(90_000)), end, "nothing off nothing is no change");
    let game = end.next_game(at(120_000));
    assert_eq!(game.totals(), LifeTotals { game: 2, ..LifeTotals::default() });
    assert_eq!(game.description(5), "Game 2 \u{b7} Both at 8000");
    assert_eq!((game.timer, &game.notes), (start.timer, &start.notes));
    assert_eq!(game.undo(), end);
    assert_eq!(game.undo().undo(), half);
    assert_eq!(game.new_match(), CompanionSession { timer: round(40), ..start.clone() });
    assert_eq!(CompanionSession::default().undo(), CompanionSession::default(), "nothing to take back");
}

#[test]
fn a_total_stops_at_what_an_int_holds() {
    assert_eq!(LifeChange::Add.result(i32::MAX - 5, 10), i32::MAX);
    assert_eq!(LifeChange::Subtract.result(500, i32::MAX), 0);
    assert_eq!(LifeChange::Half.result(8001, 0), 4000);
    assert_eq!(LifeChange::Set.result(0, 123), 123);
    // The Time dialog's field and the life pad's: digits alone, no more than fit, and an amount an Int holds.
    assert_eq!(
        (
            session::digits("050", 3),
            session::digits("0500", 3),
            session::digits("5a", 3),
            session::digits("\u{665}", 9)
        ),
        (Some("050"), None, None, None)
    );
    assert_eq!(
        (session::amount(""), session::amount("007"), session::amount("2147483647"), session::amount("2147483648")),
        (None, Some(7), Some(i32::MAX), None)
    );
}

#[test]
fn a_saved_deck_is_chosen_by_its_id_and_the_builder_keeps_unsaved_changes_and_every_section() {
    let built = Deck { main: vec![CardId(1)], extra: vec![CardId(2)], side: vec![CardId(3), CardId(3)] };
    let saved = Deck { side: vec![CardId(4)], ..built.clone() };
    let entry = |id: &str, deck: &Deck, updated_at| DeckEntry {
        id: id.into(),
        name: "Lab".into(),
        deck: deck.clone(),
        created_at: 0,
        updated_at,
        notes: String::new(),
    };
    let entries = [entry("a", &Deck::default(), 1), entry("b", &saved, 2)];
    assert_eq!(cards::deck(&built, &entries, Some("b")), Some(&saved));
    assert_eq!(cards::deck(&built, &entries, None), Some(&built));
    assert_eq!(cards::deck(&built, &entries, Some("deleted")), None);
}

#[test]
fn the_chooser_says_when_a_deck_was_saved_and_tells_two_of_one_name_apart() {
    assert_eq!(cards::saved_at(0, 0), "1 Jan 1970 \u{b7} 00:00");
    assert_eq!(cards::saved_at(1_797_893_759_000, 0), "21 Dec 2026 \u{b7} 22:55");
    assert_eq!(cards::saved_at(1_797_893_759_000, 7_200_000), "22 Dec 2026 \u{b7} 00:55");
    assert_eq!(cards::saved_at(951_782_400_000, -60_000), "28 Feb 2000 \u{b7} 23:59");
    assert_eq!(cards::saved_at(951_782_400_000, 0), "29 Feb 2000 \u{b7} 00:00");
    assert_eq!(cards::saved_at(-1, 0), "31 Dec 1969 \u{b7} 23:59");
    let entry = |id: &str, name: &str| DeckEntry {
        id: id.into(),
        name: name.into(),
        deck: Deck { main: vec![CardId(1); 40], ..Deck::default() },
        created_at: 0,
        updated_at: 0,
        notes: String::new(),
    };
    let entries = [entry("one-abcdef", "Lab"), entry("xyz", "Lab"), entry("three", "Other")];
    let said: Vec<String> = entries.iter().map(|e| cards::detail(e, &entries, 0)).collect();
    let when = "Main 40 \u{b7} 1 Jan 1970 \u{b7} 00:00";
    assert_eq!(said, [format!("{when} \u{b7} abcdef"), format!("{when} \u{b7} xyz"), when.to_string()]);
    let named = |find: &str| cards::matching(&entries, find).iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    assert_eq!(
        (named(" LAB "), named("oth"), named("zz").len(), named("").len()),
        (vec!["one-abcdef".into(), "xyz".into()], vec!["three".to_string()], 0, 3)
    );
}

#[test]
fn a_stored_match_reads_back_as_it_was_written() {
    let session = CompanionSession {
        timer: RoundTimer { extension: 2, ..round(45) }.toggle(at(0)),
        notes: "Round 2\nTable 19".into(),
        saved_deck_id: Some("exact".into()),
        look: Some("material".into()),
        ..CompanionSession::default()
    }
    .change(Player::Other, LifeChange::Subtract, 2450, at(300));
    let written = session.write().expect("it writes");
    // Kotlin's own bytes (`Json { encodeDefaults = true }`): every property in its order, a default and a null among them.
    assert_eq!(
        written,
        "{\"version\":1,\"timer\":{\"minutes\":45,\"extension\":2,\"bankedMs\":0,\"started\":{\"elapsed\":60000,\"wall\":1000000}},\
         \"history\":[{\"totals\":{\"you\":8000,\"opponent\":5550,\"game\":1},\"seconds\":2820}],\"notes\":\"Round 2\\nTable 19\",\
         \"savedDeckId\":\"exact\",\"look\":\"material\"}"
    );
    let loaded = CompanionSession::read(&written).expect("it reads");
    assert_eq!(loaded, session);
    assert_eq!(session::round_time(loaded.timer.seconds_at(at(49 * 60_000))), "\u{2212}02:00");
    assert_eq!(
        CompanionSession::default().write().expect("it writes"),
        "{\"version\":1,\"timer\":{\"minutes\":50,\"extension\":0,\"bankedMs\":0,\"started\":null},\"history\":[],\"notes\":\"\",\
         \"savedDeckId\":null,\"look\":null}"
    );
}

/// Every shape a build of the Kotlin app wrote, and the ones its reader refuses. The companion came on 12 December 2026 with the one
/// shape it has, `encodeDefaults` from its first day, so no older one leaves a property out; a shorter document still reads
/// by its defaults, as Kotlin's does.
#[test]
fn a_stored_match_is_read_as_kotlin_reads_it_and_refused_as_kotlin_refuses_it() {
    let read = |text: &str| CompanionSession::read(text).ok();
    assert_eq!(read("{}"), Some(CompanionSession::default()));
    let first = "{\"version\":1,\"timer\":{\"minutes\":50,\"extension\":0,\"bankedMs\":2990,\"started\":null},\
                 \"history\":[{\"totals\":{\"you\":7000,\"opponent\":8000,\"game\":1},\"seconds\":2997}],\"notes\":\"Deck check\",\
                 \"savedDeckId\":null,\"look\":null}";
    let session = read(first).expect("the first build's shape");
    assert_eq!((session.timer.banked_ms, session.totals().you, session.notes.as_str()), (2990, 7000, "Deck check"));
    assert_eq!(session.write().expect("it writes"), first);
    // Totals written before a default changed would still say themselves; one left out reads as the game's start.
    let short =
        read("{\"history\":[{\"totals\":{\"you\":100},\"seconds\":5}],\"timer\":{\"minutes\":40}}").expect("short");
    assert_eq!(short.totals(), LifeTotals { you: 100, ..LifeTotals::default() });
    assert_eq!(short.timer, round(40));
    // A look this build does not know is kept as its word: the page reads it as Light.
    assert_eq!(read("{\"look\":\"sepia\"}").expect("a look").look.as_deref(), Some("sepia"));

    for refused in [
        // A newer app's file, left as it is.
        "{\"version\":2}",
        // `ignoreUnknownKeys` is off, at any depth.
        "{\"version\":1,\"coin\":true}",
        "{\"timer\":{\"minutes\":50,\"paused\":true}}",
        // What the classes' own `init` blocks require.
        "{\"timer\":{\"minutes\":0}}",
        "{\"timer\":{\"minutes\":1000}}",
        "{\"timer\":{\"extension\":-1}}",
        "{\"timer\":{\"bankedMs\":-1}}",
        "{\"history\":[{\"totals\":{\"you\":-1},\"seconds\":0}]}",
        "{\"history\":[{\"totals\":{\"opponent\":-1},\"seconds\":0}]}",
        "{\"history\":[{\"totals\":{\"game\":0},\"seconds\":0}]}",
        // Properties with no default.
        "{\"history\":[{\"totals\":{}}]}",
        "{\"history\":[{\"seconds\":0}]}",
        "{\"timer\":{\"started\":{\"elapsed\":1}}}",
        // Not a value of its type.
        "{\"notes\":null}",
        "{\"notes\":7}",
        "{\"version\":1.5}",
        "{\"timer\":{\"minutes\":4294967346}}",
        "[]",
        "",
        "{",
        "{} {}",
    ] {
        assert_eq!(read(refused), None, "{refused}");
    }
}

/// A made-up card, with nothing Kotlin's defaults would not give it.
fn card(id: i32, name: &str, type_name: &str, frame_type: &str) -> Card {
    Card {
        id: CardId(id),
        name: name.into(),
        type_name: type_name.into(),
        frame_type: frame_type.into(),
        description: String::new(),
        race: None,
        attribute: Attribute::Unknown,
        atk: None,
        def: None,
        level: None,
        link_value: None,
        link_markers: Vec::new(),
        pendulum_scale: None,
        archetype: None,
        image_url: None,
        image_url_small: None,
        tcg_ban_status: BanStatus::Unlimited,
        ocg_ban_status: BanStatus::Unlimited,
        alternate_ids: Vec::new(),
        konami_id: None,
        tcg_date: None,
        ocg_date: None,
        formats: Vec::new(),
        genesys_points: None,
        absent_from: std::collections::BTreeSet::default(),
    }
}

/// `CompanionCardsTest`'s three cards, under made-up names.
fn stars() -> (Card, Card, Card) {
    let main = Card { alternate_ids: vec![CardId(99)], ..card(10, "Made-up Morning", "Effect Monster", "effect") };
    let extra =
        Card { level: Some(4), atk: Some(2400), def: Some(-1), ..card(11, "Made-up Evening", "Xyz Monster", "xyz") };
    (main, extra, card(12, "Made-up Falling", "Trap Card", "trap"))
}

#[test]
fn a_gallery_holds_each_card_once_across_the_whole_deck_an_alternate_artwork_among_them() {
    let (main, extra, side) = stars();
    let index = CardIndex::build(vec![side.clone(), extra.clone(), main.clone()]);
    let deck = Deck {
        main: vec![CardId(99), main.id, main.id],
        extra: vec![extra.id, extra.id],
        side: vec![main.id, side.id, extra.id, CardId(77), CardId(77)],
    };
    assert_eq!(cards::gallery(&index, Some(&deck)), Gallery { cards: vec![&main, &extra, &side], missing: 1 });
    let all: Vec<&Card> = index.cards().iter().collect();
    assert_eq!(cards::gallery(&index, None), Gallery { cards: all, missing: 0 });
    assert_eq!(cards::gallery(&index, Some(&Deck::default())), Gallery { cards: vec![], missing: 0 });
    assert_eq!(cards::search(&index, "00000099", || false), [&main]);
}

#[test]
fn a_search_finds_every_match_past_the_builders_first_page() {
    let (main, extra, _) = stars();
    let mut pool: Vec<Card> = (0..160)
        .map(|i| Card {
            alternate_ids: vec![],
            name: format!("Made-up Morning {i}"),
            id: CardId(i + 100),
            ..main.clone()
        })
        .collect();
    pool.push(extra.clone());
    let index = CardIndex::build(pool);
    assert_eq!(cards::search(&index, "morning", || false).len(), 160);
    assert_eq!(cards::search(&index, "made-up evening", || false).first(), Some(&&extra));
    assert!(cards::search(&index, "morning", || true).is_empty());
    // A passcode's own card stands first, and only once.
    let numbered = Card { name: "Made-up 100".into(), ..card(200, "", "Trap Card", "trap") };
    let index = CardIndex::build(vec![numbered.clone(), Card { id: CardId(100), alternate_ids: vec![], ..main }]);
    let found: Vec<i32> = cards::search(&index, "100", || false).iter().map(|c| c.id.0).collect();
    assert_eq!(found, [100, 200]);
}

#[test]
fn a_cards_words_keep_ranks_unknown_points_and_a_link_monster_without_def() {
    let (main, extra, side) = stars();
    assert_eq!(cards::stats(&extra), "Rank 4 \u{b7} ATK 2400 \u{b7} DEF ?");
    assert_eq!(cards::stats(&Card { pendulum_scale: Some(8), ..main.clone() }), "Scale 8 \u{b7} ATK ? \u{b7} DEF ?");
    let link = Card { link_value: Some(3), atk: Some(0), ..main.clone() };
    assert_eq!(cards::stats(&link), "Link 3 \u{b7} ATK 0");
    assert_eq!(cards::stats(&Card { level: Some(7), ..main.clone() }), "Level 7 \u{b7} ATK ? \u{b7} DEF ?");
    assert_eq!(cards::stats(&side), "");
    let named = Card { race: Some("Warrior".into()), attribute: Attribute::Wind, ..main.clone() };
    assert_eq!(
        (cards::kind(&named), cards::kind(&main)),
        ("Effect Monster \u{b7} Warrior \u{b7} WIND".into(), "Effect Monster".into())
    );
    assert_eq!(
        (cards::passcode(&main), cards::passcode(&card(900_000_001, "", "", ""))),
        ("00000010".into(), "900000001".into())
    );
}

#[test]
fn the_gyroscope_answers_a_turn_of_a_phone_held_upright_and_begins_again_when_the_display_turns() {
    let upright = |yaw: f32| {
        let (sin, cos) = yaw.sin_cos();
        [cos, 0.0, sin, sin, 0.0, -cos, 0.0, 1.0, 0.0]
    };
    let mut sensor = CompanionTilt::default();
    assert_eq!(sensor.sample(&upright(0.0), 0, 0.0), Tilt::LEVEL);
    let mut turn = Tilt::LEVEL;
    for _ in 0..12 {
        turn = sensor.sample(&upright(0.2), 0, 0.02);
    }
    assert!((0.3..=1.0).contains(&turn.x), "{turn:?}");
    assert!(turn.y.abs() < 0.01, "{turn:?}");
    let light = tilt::pose(turn).light(MAX_DEGREES);
    assert!(light.0 < -0.25 && light.1.abs() < 0.01, "{light:?}");
    assert!(sensor.sample(&upright(0.2), 1, 0.02).x.abs() < 0.01, "the display turned: a new rest");
    for _ in 0..12 {
        turn = sensor.sample(&upright(0.0), 1, 0.02);
    }
    assert!((0.3..=1.0).contains(&turn.y), "{turn:?}");
    assert!(tilt::pose(turn).light(MAX_DEGREES).1 < -0.25);
    assert!(sensor.sample(&upright(0.0), 1, 0.0).y.abs() < 0.01, "resumed: a new rest");
    // A gap in the samples, and a phone turned most of the way over, each begin again too.
    for (matrix, seconds) in [(upright(0.0), 0.6), (upright(1.2), 0.02)] {
        let mut sensor = CompanionTilt::default();
        sensor.sample(&upright(0.0), 0, 0.0);
        for _ in 0..6 {
            sensor.sample(&upright(0.3), 0, 0.02);
        }
        assert_eq!(sensor.sample(&matrix, 0, seconds), Tilt::LEVEL);
    }
}

#[test]
fn a_steady_hand_moves_nothing() {
    let level = Tilt::LEVEL;
    assert!(tilt::moved(None, level), "the first is always shown");
    assert!(!tilt::moved(Some(level), Tilt { x: tilt::STEADY, y: -tilt::STEADY }));
    assert!(tilt::moved(Some(level), Tilt { x: 0.013, y: 0.0 }));
    assert!(tilt::moved(Some(level), Tilt { x: 0.0, y: -0.013 }));
    let pose = tilt::pose(Tilt { x: 1.0, y: -0.5 });
    assert_eq!((pose.rotation_x, pose.rotation_y, tilt::FACE_DEGREES), (-4.0, -8.0, 8.0));
}
