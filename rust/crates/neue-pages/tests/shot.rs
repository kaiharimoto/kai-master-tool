//! The deck's picture (`neue_pages::shot`) as it is laid out and drawn: every thing on it where `ShotDesigns.kt`'s arithmetic
//! puts it, in both shapes, with groups and without, and the marks a card wears.

use neue_pages_common as common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::quick::quick;
use neue_core::model::card::{BanStatus, CardId, Format};
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::remote::card_set_release::CardSetRelease;
use neue_core::search::card_index::CardIndex;
use neue_kit::fonts::Fonts;
use neue_pages::builder::Arrangement;
use neue_pages::menus::Ask;
use neue_pages::shell::App;
use neue_pages::shot::{self, At, Face, Item, Model, Plan, Style};
use skia_safe::{Color, Data, Image};

/// 13 December 2026.
const DAY: i64 = 1_797_120_000_000;

/// The scene with a deck of its own: twelve cards, one of them three times, two in the Extra Deck, and no Side Deck.
fn app() -> App {
    let mut app = common::studio_scene();
    let id = |n: i32| CardId(900_000_000 + n);
    let main = vec![id(1), id(1), id(1), id(2), id(3), id(4), id(5), id(6), id(7), id(8), id(9), id(23)];
    app.builder.deck = Deck { main, extra: vec![id(41), id(42)], side: Vec::new() };
    app.update_settings(|s| s.foil = "off".into());
    app
}

fn model(app: &App, style: Style) -> Model {
    Model { style, ..Model::of(app, DAY) }
}

/// The words of a plan, with their places, to a tenth.
fn words(plan: &Plan) -> Vec<(String, [i32; 3], i32)> {
    let tenths = |v: f32| (v * 10.0).round() as i32;
    let said = plan.items.iter().filter_map(|(at, item)| match item {
        Item::Words(said) => Some((said.words.clone(), [tenths(at.0), tenths(at.1), tenths(at.2)], tenths(said.size))),
        _ => None,
    });
    said.collect()
}

fn cards(plan: &Plan) -> Vec<(At, Option<i32>)> {
    let face = |(at, item): &(At, Item)| match item {
        Item::Card(card) => Some((*at, card.as_ref().map(|c| c.id.0))),
        _ => None,
    };
    plan.items.iter().filter_map(face).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

#[test]
fn the_picture_is_ten_across_then_the_extra_deck_fifteen_and_no_side_deck_that_is_empty() {
    let app = app();
    let plan = shot::plan(&model(&app, Style::Picture));
    // `u` is 1600 / 1080, the margin 40 of them.
    let u = 1600.0 / 1080.0;
    let (pad, inner) = (40.0 * u, 1600.0 - 80.0 * u);
    let faces = cards(&plan);
    assert_eq!(faces.len(), 14);
    let main = inner / 10.0;
    // The name 84, the counts 38, 18 of air, the rule 2 and 26 under it; then the heading's 44.
    let first = (40.0 + 84.0 + 38.0 + 18.0 + 2.0 + 26.0 + 44.0) * u;
    let at = faces[0].0;
    assert!(near(at.0, pad) && near(at.1, first) && near(at.2, main) && near(at.3, main * 86.0 / 59.0), "{at:?}");
    let eleventh = faces[10].0;
    assert!(near(eleventh.0, pad) && near(eleventh.1, first + at.3), "{eleventh:?}");
    let extra = faces[12].0;
    assert!(near(extra.2, inner / 15.0) && near(extra.1, first + at.3 * 2.0 + 80.0 * u), "{extra:?}");
    assert!(near(plan.height, extra.1 + extra.3 + (36.0 + 9.0 + 72.0) * u), "{}", plan.height);
    let said: Vec<String> = words(&plan).into_iter().map(|w| w.0).collect();
    let counts = "12 Main   2 Extra   0 Side   \u{b7}   TCG   \u{b7}   2026-12-13";
    let foot = ["NEUE MASTER TOOL", "Card images from YGOPRODeck"];
    assert_eq!(said, ["deck", counts, "Main deck", "12", "Extra deck", "2", foot[0], foot[1]]);
    assert_eq!(plan.items.iter().filter(|(_, item)| matches!(item, Item::Mark)).count(), 1);
}

#[test]
fn a_deck_of_nothing_says_so_and_one_with_no_name_is_untitled() {
    let mut app = app();
    (app.builder.deck, app.builder.name) = (Deck::default(), " ".into());
    let plan = shot::plan(&model(&app, Style::Picture));
    let said: Vec<String> = words(&plan).into_iter().map(|w| w.0).collect();
    assert_eq!((said[0].as_str(), said[2].as_str(), said[4].as_str()), ("Untitled deck", "Main deck", "Empty"));
    assert!(cards(&plan).is_empty() && !said.contains(&"Extra deck".to_string()));
}

#[test]
fn a_list_has_each_card_once_under_its_kind_in_two_columns_and_the_extra_deck_under_them() {
    let app = app();
    let plan = shot::plan(&model(&app, Style::List));
    let said = words(&plan);
    let find = |words: &str| said.iter().find(|w| w.0 == words).unwrap_or_else(|| panic!("no {words}: {said:?}"));
    // 1080 wide: the margin 40, two columns of 482 and 36 between; the heading at 208, its groups 42 under it.
    let (left, right) = (400, 400 + 4820 + 360);
    assert_eq!(find("Monsters").1, [left + 120, 2500, 4020]);
    assert_eq!(find("Made-up Lantern").1, [left + 1180, 2900, 4820 - 620 - 560]);
    assert_eq!(find("Made-up Heron").1[1], 2900 + 620);
    let copies = said.iter().find(|w| w.1 == [left + 740, 2900, 440]).expect("how many copies");
    assert_eq!((copies.0.as_str(), copies.2), ("3", 260));
    // The one Spell stands in the other column.
    assert_eq!(find("Spells").1, [right + 120, 2500, 4020]);
    let counts: Vec<&str> = said.iter().filter(|w| w.1[2] == 560).map(|w| w.0.as_str()).collect();
    assert_eq!(counts, ["11", "1", "2"], "each group's cards, copies and all");
    // Nine monsters and what is under a group, then 12 more, then the Extra Deck's heading and its groups.
    let under = 2500 + 400 + 9 * 620 + 140 + 120;
    assert_eq!(find("Extra deck").1[1], under);
    assert_eq!(find("Made-up Ivory").1[..2], [left + 1180, under + 420 + 400]);
    assert!(near(plan.height * 10.0, (under + 420 + 400 + 2 * 620 + 140 + 120 + 90 + 720) as f32), "{}", plan.height);
    let art = plan.items.iter().filter(|(_, item)| matches!(item, Item::Art(Some(_)))).count();
    assert_eq!(art, 12);
}

#[test]
fn a_side_deck_stands_beside_the_extra_deck_and_the_longer_of_them_makes_the_room() {
    let mut app = app();
    app.builder.deck.side = (21..=25).map(|n| CardId(900_000_000 + n)).collect();
    let plan = shot::plan(&model(&app, Style::List));
    let said = words(&plan);
    let at = |words: &str| said.iter().find(|w| w.0 == words).expect("the heading").1;
    let (extra, side) = (at("Extra deck"), at("Side deck"));
    assert_eq!((side[0] - extra[0], side[1]), (5180, extra[1]));
    let last =
        plan.items.iter().filter(|(_, i)| matches!(i, Item::Art(_))).map(|(at, _)| at.1 + at.3).fold(0.0, f32::max);
    assert!(near(plan.height, last + 14.0 + 12.0 + 9.0 + 72.0), "{} under {last}", plan.height);
}

#[test]
fn the_groups_on_screen_are_the_pictures_and_none_when_they_are_not() {
    let mut app = common::studio_scene();
    app.update_settings(|s| s.foil = "off".into());
    let pieces = |app: &App, style| {
        let plan = shot::plan(&model(app, style));
        (plan.items.iter().filter(|(_, item)| matches!(item, Item::Pieces(_))).count(), words(&plan))
    };
    assert_eq!(pieces(&app, Style::Picture).0, 0);
    assert!(pieces(&app, Style::List).1.iter().any(|w| w.0 == "Monsters"));
    app.builder.groups_on = true;
    for how in [Arrangement::AsIs, Arrangement::Fitted, Arrangement::Separate] {
        app.builder.prefs.arrangement = how;
        let model = model(&app, Style::Picture);
        let main = model.sections.iter().find(|s| s.section == DeckSection::Main).expect("the Main Deck");
        assert_eq!(main.bands.is_some(), how != Arrangement::AsIs, "{how:?}");
        assert_eq!(pieces(&app, Style::Picture).0, 3, "{how:?}: one behind each section");
    }
    let (_, said) = pieces(&app, Style::List);
    assert!(said.iter().any(|w| w.0 == "Made-up openers") && !said.iter().any(|w| w.0 == "Monsters"));
    assert!(said.iter().any(|w| w.0 == "Other"), "the cards in no group");
}

/// The picture drawn, and the colour at a place on it, in dp.
fn drawn(app: &App, style: Style) -> impl Fn(f32, f32) -> Color {
    let model = model(app, style);
    let (png, _) = shot::draw(&Fonts::new().expect("the fonts"), &model, &app.faces).expect("drawn");
    let image = Image::from_encoded(Data::new_copy(&png)).expect("a picture").make_raster_image(None, None);
    let image = image.expect("its pixels");
    let k = shot::density(style);
    move |x, y| image.peek_pixels().expect("its pixels").get_color(((x * k) as i32, (y * k) as i32))
}

#[test]
fn it_is_drawn_in_the_looks_own_paper_and_ink_its_cards_where_they_are_laid() {
    let mut app = app();
    for dark in [false, true] {
        app.update_settings(|s| {
            s.theme = if dark {
                neue_core::stored::generated::NeueTheme::Ink
            } else {
                neue_core::stored::generated::NeueTheme::Paper
            };
        });
        let plan = shot::plan(&model(&app, Style::Picture));
        let at = drawn(&app, Style::Picture);
        let (paper, rule) =
            (at(5.0, 5.0), plan.items.iter().find(|(_, i)| matches!(i, Item::Fill(_))).expect("the rule"));
        let ink = at(rule.0.0 + 100.0, rule.0.1 + 1.0);
        let light = |c: Color| c.r() > 128;
        assert_eq!((light(paper), light(ink)), (!dark, dark));
        for (place, _) in cards(&plan) {
            // A made-up card's frame is a colour of its own, never the paper.
            assert_ne!(at(place.0 + 4.0, place.1 + place.3 - 4.0), paper, "a card at {place:?}");
        }
        assert_eq!(at(1595.0, plan.height - 5.0), paper);
    }
}

#[test]
fn a_card_the_rules_limit_wears_how_many_it_may_have_and_a_list_gives_the_name_less_room() {
    let mut app = app();
    let mut pool = app.builder.cards.cards().to_vec();
    pool[1].tcg_ban_status = BanStatus::Limited;
    pool[2].ocg_ban_status = BanStatus::Limited;
    app.builder.renew_pool(CardIndex::build(pool));
    app.builder.format = Format::Tcg;
    let place = |app: &App, id: i32| {
        cards(&shot::plan(&model(app, Style::Picture))).into_iter().find(|c| c.1 == Some(id)).expect("the card").0
    };
    let (limited, not) = (place(&app, 900_000_002), place(&app, 900_000_003));
    let at = drawn(&app, Style::Picture);
    // The mark is ink, 16 dp square, 4 in from the card's corner.
    let mark = |r: At| [at(r.0 + 5.0, r.1 + 5.0), at(r.0 + 18.0, r.1 + 18.5)];
    assert_eq!(mark(limited), [Color::BLACK; 2]);
    assert!(mark(not).iter().all(|c| *c != Color::BLACK), "limited where it is not played");
    let said = words(&shot::plan(&model(&app, Style::List)));
    let room = |name: &str| said.iter().find(|w| w.0 == name).expect("the name").1[2];
    assert_eq!(room("Made-up Kettle") - room("Made-up Heron"), 400);
    assert!(said.iter().any(|w| w.0 == "1" && w.1[2] == 300 && w.2 == 180), "and the number at its end");
}

#[test]
fn a_card_with_no_picture_has_its_name_and_the_type_is_the_kits() {
    let mut app = app();
    let mut pool = app.builder.cards.cards().to_vec();
    pool[0].id = CardId(900_000_777);
    app.builder.renew_pool(CardIndex::build(pool));
    app.builder.deck = Deck { main: vec![CardId(900_000_777), CardId(900_000_778)], ..Deck::default() };
    let plan = shot::plan(&model(&app, Style::Picture));
    let faces = cards(&plan);
    assert_eq!((faces[0].1, faces[1].1), (Some(900_000_777), None), "one the pool does not know has nothing to say");
    let at = drawn(&app, Style::Picture);
    let r = faces[0].0;
    assert_eq!(
        (at(r.0 + 0.5, r.1 + 50.0), at(r.0 + 6.0, r.1 + 6.0)),
        (Color::BLACK, Color::WHITE),
        "paper edged in ink"
    );
    let faces = |style| -> Vec<Face> {
        let items = shot::plan(&model(&app, style)).items;
        items.iter().filter_map(|(_, i)| if let Item::Words(s) = i { Some(s.face) } else { None }).collect()
    };
    assert_eq!(faces(Style::Picture), [Face::Title, Face::Text, Face::Title, Face::Text, Face::Medium, Face::Text]);
    assert!(faces(Style::List).contains(&Face::Label), "a group's bar");
}

#[test]
fn the_name_the_files_name_and_the_groups_colours_are_the_builders() {
    let mut app = app();
    app.builder.name = "a/b:c".into();
    let model = Model::of(&app, DAY);
    assert_eq!((model.name.as_str(), model.file_name().as_str()), ("a/b:c", "a b c 2026-12-13.png"));
    assert_eq!(model.cards().len(), 12, "each card once");
    app.update_settings(|s| s.shot_style = "list".into());
    assert_eq!(Model::of(&app, DAY).style, Style::List);
}

#[test]
fn the_groups_pieces_stand_a_gap_apart_and_fill_the_room_kept_for_them() {
    let mut app = common::studio_scene();
    app.builder.groups_on = true;
    app.builder.prefs.arrangement = Arrangement::AsIs;
    let u = 1600.0 / 1080.0;
    let plan = shot::plan(&model(&app, Style::Picture));
    let faces = cards(&plan);
    let heading = |name: &str| words(&plan).into_iter().find(|w| w.0 == name).expect("the heading").1[1] as f32 / 10.0;
    let gap = (1600.0 - 80.0 * u) / 10.0 * 0.24;
    for (cards, from, to) in [
        (0..40, "Main deck", Some("Extra deck")),
        (40..55, "Extra deck", Some("Side deck")),
        (55..70, "Side deck", None),
    ] {
        let cards: Vec<At> = faces[cards].iter().map(|c| c.0).collect();
        let (top, foot) = cards.iter().fold((f32::MAX, 0.0_f32), |(t, f), at| (t.min(at.1), f.max(at.1 + at.3)));
        // The heading's 44, and the room over the first row for a name tab.
        assert!(near(top, heading(from) + 44.0 * u + gap * 0.8), "{from}: {top}");
        let end = to.map_or(plan.height - (72.0 + 9.0) * u, heading);
        assert!(near(foot, end - 36.0 * u), "{from}: {foot}");
        let right = cards.iter().map(|at| at.0 + at.2).fold(0.0, f32::max);
        assert!(near(right, 1600.0 - 40.0 * u), "{from}: {right}");
        let steps = cards.windows(2).filter(|two| near(two[0].1, two[1].1)).map(|two| two[1].0 - two[0].0 - two[0].2);
        assert!(steps.into_iter().all(|step| near(step, 0.0) || near(step, gap)), "{from}");
    }
}

#[test]
fn a_lists_art_is_the_window_of_the_card_alone() {
    let app = app();
    let plan = shot::plan(&model(&app, Style::List));
    let at = drawn(&app, Style::List);
    for (place, item) in &plan.items {
        let Item::Art(Some(card)) = item else { continue };
        let image = app.faces.best(card.id.0).expect("its picture");
        // The card's own frame, at its foot.
        let frame = image.peek_pixels().expect("its pixels").get_color((1, image.height() - 2));
        for (x, y) in [(3.0, 3.0), (59.0, 3.0), (3.0, 59.0), (59.0, 59.0)] {
            assert_ne!(at(place.0 + x, place.1 + y), frame, "{} at {x}, {y}", card.name);
        }
    }
}

#[test]
fn the_newest_set_stands_under_the_counts_and_moves_the_rest_down_by_its_line() {
    let app = app();
    let without = shot::plan(&model(&app, Style::Picture));
    let set = |code: &str| {
        Some(CardSetRelease { name: "Made-up Lanterns".into(), code: code.into(), cards: 100, tcg_date: None })
    };
    let with = shot::plan(&Model { latest: set("MULA"), ..model(&app, Style::Picture) });
    let u = 1600.0 / 1080.0;
    let line = |plan: &Plan| words(plan).into_iter().find(|(said, ..)| said.starts_with("Latest set"));
    assert_eq!(line(&without), None);
    let tenths = |v: f32| (v * 10.0).round() as i32;
    let at = [tenths(40.0 * u), tenths((40.0 + 84.0 + 38.0) * u), tenths(1600.0 - 80.0 * u)];
    assert_eq!(line(&with), Some(("Latest set: Made-up Lanterns (MULA)".into(), at, tenths(21.0 * u))));
    assert!(near(with.height, without.height + 32.0 * u));
    let bare = shot::plan(&Model { latest: set(" "), ..model(&app, Style::List) });
    assert_eq!(line(&bare).map(|(said, ..)| said), Some("Latest set: Made-up Lanterns".into()));
}

/// The app with a network of its own: `answers` in order, the last again and again, each after `slow`.
fn asking(answers: &'static [Result<&'static str, ()>], slow: Duration) -> (App, Arc<AtomicUsize>) {
    let mut app = app();
    let asked = Arc::new(AtomicUsize::new(0));
    let (count, one) = (Arc::clone(&asked), Mutex::new(()));
    let fetch = move |url: &str| {
        let _one = one.lock().expect("one at a time");
        assert_eq!(url, "https://db.ygoprodeck.com/api/v7/cardsets.php");
        std::thread::sleep(slow);
        let at = count.fetch_add(1, Ordering::SeqCst);
        let answer = answers[at.min(answers.len() - 1)];
        answer.map(str::to_string).map_err(|()| neue_core::ai::wire::unreachable::Fault {
            kind: None,
            message: None,
            illegal_state: false,
            cause: None,
        })
    };
    shot::fetched_by(&mut app, Arc::new(fetch));
    (app, asked)
}

/// The pictures ready to be kept, waited for until there is one.
fn pictures(app: &mut App) -> usize {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        app.follow_rules();
        let ready = std::mem::take(&mut app.asked);
        if !ready.is_empty() || Instant::now() > until {
            return ready.iter().filter(|ask| matches!(ask, Ask::KeepPicture { png, .. } if !png.is_empty())).count();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

const OUT: &str = r#"[{"set_name":"Made-up Lanterns","set_code":"MULA","num_of_cards":5,"tcg_date":"2020-01-01"}]"#;

#[test]
fn a_picture_waits_for_the_sets_once_and_only_one_is_taken_at_a_time() {
    let (mut app, asked) = asking(&[Ok(OUT)], Duration::from_millis(60));
    shot::take(&mut app);
    shot::take(&mut app);
    assert!(app.asked.is_empty(), "the window goes on meanwhile");
    assert_eq!(pictures(&mut app), 1);
    app.follow_rules();
    assert!(app.asked.is_empty());
    // Known from there on: the next is drawn at once.
    shot::take(&mut app);
    assert!(matches!(app.asked.as_slice(), [Ask::KeepPicture { .. }]));
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[test]
fn a_picture_is_taken_without_the_sets_when_they_do_not_come_and_they_are_asked_for_again() {
    let (mut app, asked) = asking(&[Err(()), Ok("<html>"), Ok(OUT)], Duration::ZERO);
    for times in 1..=3 {
        shot::take(&mut app);
        assert_eq!(pictures(&mut app), 1);
        assert_eq!(asked.load(Ordering::SeqCst), times);
    }
    shot::take(&mut app);
    assert_eq!((app.asked.len(), asked.load(Ordering::SeqCst)), (1, 3));
    // One that is slow is not waited for longer than that.
    quick(Duration::from_secs(3), || {
        let (mut app, _) = asking(&[Ok(OUT)], Duration::from_secs(4));
        app.with(|sets: &mut shot::Sets, _| sets.waits = Duration::from_millis(30));
        let begun = Instant::now();
        shot::take(&mut app);
        assert_eq!(pictures(&mut app), 1);
        begun.elapsed()
    });
}

#[test]
fn groups_apart_are_apart_in_the_picture_and_both_shapes_are_some_three_thousand_pixels_wide() {
    let mut app = app();
    app.builder.groups_on = true;
    let laid = |app: &mut App, how: Arrangement| {
        app.builder.prefs.arrangement = how;
        cards(&shot::plan(&model(app, Style::Picture)))
    };
    let (fitted, apart) = (laid(&mut app, Arrangement::Fitted), laid(&mut app, Arrangement::Separate));
    assert_ne!(fitted, apart);
    // Each group on rows of its own: no card stands beside one of another group.
    let keying = app.builder.keying(DeckSection::Main);
    let main = app.builder.deck.main.len();
    let row = |at: &At| (at.1 * 10.0).round() as i32;
    for (i, (a, _)) in apart[..main].iter().enumerate() {
        for (j, (b, _)) in apart[..main].iter().enumerate() {
            assert!(row(a) != row(b) || keying.of_cell[i] == keying.of_cell[j], "{i} beside {j}");
        }
    }
    for (style, wide) in [(Style::Picture, 3_200), (Style::List, 3_240)] {
        let fonts = Fonts::new().expect("the fonts");
        let (png, _) = shot::draw(&fonts, &model(&app, style), &app.faces).expect("a picture");
        assert_eq!(Image::from_encoded(Data::new_copy(&png)).expect("a PNG").width(), wide);
    }
}
