//! What a deck is judged by, chosen as a person chooses it (`LegalityRules.kt`, `PlayChoice`, `CardMarks`): TCG, OCG or
//! Genesys from the bar, the palette and the Legality drawer, Genesys's cap, a chosen day's list, and the marks cards wear.

use neue_pages_common as common;

use common::window::Window;
use neue_core::cards::banlist_store::BanlistDoc;
use neue_core::cards::banlists::LimitationList;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlinx;
use neue_core::model::card::{BanStatus, Card, CardId, Format};
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{NeueTheme, PrepDoc, PrepEvent};
use neue_pages::banlists::{self, Banlists};
use neue_pages::builder::{Form, Selection};
use neue_pages::menus::Ask;
use neue_pages::phone::{self, PoolStop};
use neue_pages::shell::PageId;

/// The builder on a deck of its own over the scene's pool, some of whose cards cost Genesys points and one of which is
/// Limited today.
fn judged(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut window = Window::bare(form, size, density);
    let mut cards: Vec<Card> = window.hands.app.builder.cards.cards().to_vec();
    let main = |c: &Card| !c.is_extra_deck();
    let picked: Vec<usize> = (0..cards.len()).filter(|i| main(&cards[*i])).take(15).collect();
    for (n, i) in picked.iter().enumerate() {
        cards[*i].genesys_points = Some([20, 7, 0, 1, 33, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0][n]);
    }
    cards[picked[2]].tcg_ban_status = BanStatus::Limited;
    let ids: Vec<CardId> = picked.iter().map(|i| cards[*i].id).collect();
    let state = &mut window.hands.app.builder;
    state.renew_pool(CardIndex::build(cards));
    // Three of the first two, one of the third, and so on to forty.
    let main = ids.iter().enumerate().flat_map(|(n, id)| std::iter::repeat_n(*id, if n == 2 { 1 } else { 3 }));
    state.deck = Deck { main: main.take(40).collect(), ..Deck::default() };
    window.go(PageId::Builder);
    window
}

fn desk() -> Window {
    judged(Form::Desk, (1920, 1080), 1.0)
}

fn drawer(window: &mut Window) {
    window.click("action:legality");
    window.settled();
    says(window, "What the deck is checked against, and what fails it.");
}

fn says(window: &Window, words: &str) {
    assert!(window.mentions(words), "{words:?} is not in {:?}", window.said());
}

fn choose(window: &mut Window, menu: &str, key: &str) {
    window.click(&format!("menu:{menu}:{key}"));
    window.settled();
}

/// The card at `place` of the Main Deck.
fn card(window: &Window, place: usize) -> Card {
    let state = &window.hands.app.builder;
    state.cards.by_id(state.deck.main[place]).expect("a card").clone()
}

fn list(title: &str, start: &str, statuses: Vec<(String, BanStatus)>) -> LimitationList {
    LimitationList::new(Format::Tcg, title, start, None, statuses)
}

/// Two lists: one of January 2025 with nothing on it, one of June with the deck's first card Forbidden.
fn lists(window: &mut Window) {
    let first = card(window, 0).name;
    let doc = BanlistDoc {
        lists: vec![
            list("January 2025 Lists (TCG)", "2025-01-01", Vec::new()),
            list("June 2025 Lists (TCG)", "2025-06-01", vec![(first, BanStatus::Forbidden)]),
        ],
        ..BanlistDoc::default()
    };
    window.hands.app.with(|lists: &mut Banlists, _| lists.hold(Format::Tcg, doc));
}

#[test]
fn what_is_played_is_chosen_in_the_bar_and_genesys_is_tcg_cards_by_points() {
    let mut window = desk();
    says(&window, "Legal in TCG");
    window.click("action:play");
    assert_eq!(
        (window.menu(), window.chosen()),
        (vec!["TCG".into(), "OCG".into(), "Genesys".into()], vec!["TCG".into()])
    );
    choose(&mut window, "play", "ocg");
    assert_eq!(window.hands.app.builder.format, Format::Ocg);
    says(&window, "OCG\u{2026}");
    window.click("action:play");
    choose(&mut window, "play", "genesys");
    let app = &window.hands.app;
    assert_eq!((app.builder.format, app.settings().genesys), (Format::Tcg, true), "never the OCG beside it");
    assert_eq!(app.builder.rules().genesys_cap, Some(100));
    says(&window, "Genesys\u{2026}");
    says(&window, "1 issue");
    let tip = window.does("action:legality").concat();
    assert!(tip.contains("An issue stops this deck being played in"), "{tip}");
    window.click("action:play");
    assert_eq!(window.chosen(), ["Genesys"]);
    choose(&mut window, "play", "tcg");
    assert!(!window.hands.app.settings().genesys && window.hands.app.builder.rules().is_default());
}

#[test]
fn genesys_set_elsewhere_settles_the_region_to_the_tcg() {
    let mut window = desk();
    window.hands.app.builder.format = Format::Ocg;
    window.hands.app.update_settings(|s| s.genesys = true);
    assert_eq!(window.hands.app.builder.format, Format::Tcg);
}

#[test]
fn the_palette_offers_the_two_not_played() {
    let mut window = desk();
    let offered = |window: &mut Window, words: &str| {
        let placed = &window.hands.page;
        let drawn = neue_pages::shell::Drawn { placed, size: window.hands.size, density: 1.0 };
        window.hands.shell.run(&mut window.hands.app, &drawn, DeskAction::Palette);
        window.settled();
        window.typed(words);
        window.settled();
        let said = window.said();
        window.key("escape");
        said
    };
    let said = offered(&mut window, "play");
    assert!(said.iter().any(|w| w == "Play OCG") && said.iter().any(|w| w == "Play Genesys"), "{said:?}");
    assert!(!said.iter().any(|w| w == "Play TCG"));
    let placed = &window.hands.page;
    let drawn = neue_pages::shell::Drawn { placed, size: window.hands.size, density: 1.0 };
    window.hands.shell.run(&mut window.hands.app, &drawn, DeskAction::Palette);
    window.settled();
    window.typed("play genesys");
    window.key("enter");
    window.settled();
    assert!(window.hands.app.settings().genesys);
}

#[test]
fn the_drawer_checks_against_genesys_and_says_the_points_and_the_dearest() {
    let mut window = desk();
    drawer(&mut window);
    says(&window, "Legal.");
    says(&window, "The current Forbidden & Limited List, and the cards released so far.");
    assert!(!window.has("rules:cap"));
    window.click("rules:genesys");
    // 3 × 20 + 3 × 7 + 0 + 3 × 1 + 3 × 33 + 3 × 5.
    says(&window, "198 / 100 \u{b7} 98 over");
    says(&window, "3 \u{d7} 33 = 99");
    says(&window, "3 \u{d7} 20 = 60");
    says(&window, "The deck costs 198 Genesys points; the cap is 100.");
    assert!(window.says("Not legal") && window.says("Failed") && !window.mentions("Worth a look"));
    says(&window, "No Forbidden & Limited list; TCG cards released by then; no Link or Pendulum monsters.");
    let costs: Vec<String> = window.said().into_iter().filter(|w| w.contains(" = ")).collect();
    assert_eq!(
        costs,
        ["99", "60", "21", "15", "3"].map(|end| costs
            .iter()
            .find(|c| c.ends_with(&format!("= {end}")))
            .expect("a cost")
            .clone())
    );
    // Show closes the drawer on the card.
    let dearest = card(&window, 10).id.0;
    window.click(&format!("show:main:{dearest}"));
    window.settled();
    assert!(!window.has("rules:genesys"));
    let at = Some(Selection::InDeck(CardId(dearest), DeckSection::Main, 10));
    assert_eq!(window.hands.app.builder.selection, at, "its first copy");
    drawer(&mut window);
    window.click("rules:list");
    says(&window, "Legal.");
}

#[test]
fn the_cap_is_kept_once_it_is_a_number_in_range() {
    let mut window = desk();
    drawer(&mut window);
    window.click("rules:genesys");
    window.click("rules:cap");
    // Its digits taken away one by one, a cap in range is kept on the way, as Kotlin's field keeps it: 100, 10.
    let clear = |window: &mut Window| (0..4).for_each(|_| window.key("backspace"));
    clear(&mut window);
    window.typed("2x");
    assert_eq!(window.hands.app.settings().genesys_cap, 10, "2 is no cap");
    window.typed("00");
    assert_eq!(window.hands.app.settings().genesys_cap, 200);
    says(&window, "198 / 200 \u{b7} 2 left");
    window.typed("55");
    says(&window, "2005");
    assert_eq!(
        window.hands.app.settings().genesys_cap,
        200,
        "past a thousand is no cap, and four digits are all there are"
    );
    clear(&mut window);
    window.typed("9");
    window.key("enter");
    assert_eq!(window.hands.app.settings().genesys_cap, 20);
}

/// Android's own calendar asks for the day, and what it answers is kept; put away, nothing is.
#[test]
fn a_day_on_android_is_chosen_in_its_own_calendar() {
    let mut window = desk();
    window.hands.app.android = true;
    lists(&mut window);
    drawer(&mut window);
    window.click("rules:on:day");
    let opened = |opens_on: &str, ink| vec![Ask::PickDay { opens_on: opens_on.into(), ink }];
    assert_eq!(std::mem::take(&mut window.hands.app.asked), opened("", false));
    assert!(!window.has("rules:day"), "no field of dashes");
    says(&window, "No day chosen yet.");
    says(&window, "Choose a day");
    neue_pages::legality::day_picked(&mut window.hands.app, "not a day");
    assert_eq!(window.hands.app.settings().legal_as_of, "");
    neue_pages::legality::day_picked(&mut window.hands.app, "2025-03-15");
    window.settled();
    says(&window, "15 Mar 2025");
    says(&window, "The January 2025 Lists (TCG), from Yugipedia (CC BY-SA), and the cards released by then.");
    window.hands.app.update_settings(|s| s.theme = NeueTheme::Ink);
    window.settled();
    says(&window, "Change");
    window.click("rules:pick");
    assert_eq!(std::mem::take(&mut window.hands.app.asked), opened("2025-03-15", true));
}

#[test]
fn a_day_is_typed_and_its_list_is_the_one_checked() {
    let mut window = desk();
    lists(&mut window);
    drawer(&mut window);
    assert!(!window.has("rules:day"));
    window.click("rules:on:day");
    says(&window, "Type a day: 2025-05-01, or 20250501.");
    window.click("rules:day");
    window.typed("2025031");
    says(&window, "Not a day yet: 2025-05-01, or 20250501.");
    assert_eq!(window.hands.app.settings().legal_as_of, "");
    window.typed("5");
    assert_eq!(window.hands.app.settings().legal_as_of, "2025-03-15");
    says(&window, "15 Mar 2025");
    says(&window, "The January 2025 Lists (TCG), from Yugipedia (CC BY-SA), and the cards released by then.");
    // The Limited card is not on that day's list, so three of it may be played.
    let third = card(&window, 6);
    assert_eq!(window.hands.app.builder.rules().copy_limit(&third), 3);
    assert!(window.hands.app.builder.add_card(&third, DeckSection::Main));
    (0..8).for_each(|_| window.key("backspace"));
    window.typed("2025-07-04");
    says(&window, "is Forbidden");
    let first = card(&window, 0);
    assert!(!window.hands.app.builder.add_card(&first, DeckSection::Side));
    let toast = window.hands.app.builder.toast.clone().expect("said").words;
    assert_eq!(toast, format!("{} is Forbidden in TCG \u{b7} 4 Jul 2025.", first.name));
    window.click("rules:on:today");
    assert_eq!(window.hands.app.settings().legal_as_of, "");
    assert!(window.hands.app.builder.rules().is_default());
    assert_eq!(window.hands.app.builder.rules().copy_limit(&third), 1);
}

#[test]
fn a_day_before_every_list_and_lists_that_cannot_be_read_are_said_and_never_todays_in_silence() {
    let mut window = desk();
    lists(&mut window);
    window.hands.app.update_settings(|s| s.legal_as_of = "2024-01-01".into());
    let note = window.hands.app.builder.rules().note.expect("a note");
    let held = "so copies are held to the pool's current list.";
    assert_eq!(note, format!("No TCG list was in force on 1 Jan 2024, {held}"));
    drawer(&mut window);
    says(&window, &note);
    says(&window, "The cards released by then.");
    assert!(window.says("Worth a look") && window.says("Note") && !window.mentions("Not legal"));
    window.click("rules:day");
    window.key("escape");
    window.settled();
    assert!(!window.has("rules:day"), "Escape is the drawer's, not a field's");
    // The OCG's were never read, and nothing can fetch them here.
    window.hands.app.builder.format = Format::Ocg;
    window.settled();
    let note = window.hands.app.builder.rules().note.expect("a note");
    assert!(
        note.starts_with(&format!("The OCG lists could not be read, {held} Could not read Yugipedia's list")),
        "{note}"
    );
}

#[test]
fn the_day_of_the_event_prepared_for_is_a_press_away() {
    let mut window = desk();
    lists(&mut window);
    let event = |id: &str, date: &str| -> PrepEvent {
        kotlinx::constant(&format!(r#"{{"id":"{id}","name":"An event","date":"{date}"}}"#))
    };
    let mut doc: PrepDoc = kotlinx::constant("{}");
    doc.events = vec![event("late", "2027-03-06"), event("past", "2025-06-14"), event("next", "2027-01-09")];
    let keep = |window: &mut Window, doc: &PrepDoc| window.prepare(doc.clone());
    keep(&mut window, &doc);
    drawer(&mut window);
    says(&window, "Event \u{b7} 9 Jan 2027");
    window.click("rules:on:event");
    assert_eq!(window.hands.app.settings().legal_as_of, "2027-01-09");
    assert!(!window.has("rules:day"), "the day is not said twice");
    says(&window, "The June 2025 Lists (TCG), from Yugipedia");
    // A day of the person's own begins at it.
    window.click("rules:on:day");
    assert!(window.has("rules:day") && window.says("9 Jan 2027"));
    window.key("escape");
    // The one being prepared for is before the next.
    doc.active = Some("past".into());
    keep(&mut window, &doc);
    drawer(&mut window);
    says(&window, "Event \u{b7} 14 Jun 2025");
}

#[test]
fn a_card_wears_its_points_its_limit_or_the_cross_of_one_that_fails() {
    let mut window = desk();
    let worn = |window: &Window, words: &str| window.said().iter().filter(|w| *w == words).count();
    assert_eq!((worn(&window, "\u{2715}"), worn(&window, "1")), (0, 0), "a Limited card says so only when asked");
    window.hands.app.update_settings(|s| s.limit_marks = true);
    window.hands.lay_out();
    assert!(worn(&window, "1") >= 1);
    window.hands.app.update_settings(|s| s.genesys = true);
    window.hands.lay_out();
    assert!(worn(&window, "33") >= 3 && worn(&window, "20") >= 3);
    window.hands.app.update_settings(|s| s.genesys = false);
    // One copy too many of it, and every copy in the deck is crossed; the pool's is not.
    let third = window.hands.app.builder.deck.main[6];
    window.hands.app.builder.deck.main.push(third);
    window.hands.lay_out();
    assert_eq!(worn(&window, "\u{2715}"), 2);
}

#[test]
fn the_deck_s_picture_says_the_limits_of_the_rules_in_force() {
    use neue_pages::shot::Model;
    let mut window = desk();
    lists(&mut window);
    let (first, third) = (card(&window, 0), card(&window, 6));
    let status = |window: &Window, card: &Card| Model::of(&window.hands.app, 0).rules.status_of(card);
    assert_eq!((status(&window, &first), status(&window, &third)), (BanStatus::Unlimited, BanStatus::Limited));
    window.hands.app.update_settings(|s| s.legal_as_of = "2025-07-04".into());
    assert_eq!((status(&window, &first), status(&window, &third)), (BanStatus::Forbidden, BanStatus::Unlimited));
}

#[test]
fn a_card_s_history_on_the_lists_kept_here_is_beside_it() {
    let mut window = desk();
    lists(&mut window);
    window.settled();
    let first = card(&window, 0);
    window.hands.app.builder.selection = Some(Selection::InDeck(first.id, DeckSection::Main, 0));
    window.hands.app.follow_rules();
    window.hands.lay_out();
    window.is_set(&[("t", "On the lists: Forbidden 2025\u{2013}now")]);
    window.hands.app.builder.selection = Some(Selection::InDeck(card(&window, 3).id, DeckSection::Main, 3));
    window.hands.lay_out();
    assert!(!window.mentions("On the lists"));
}

#[test]
fn the_lists_a_window_fetches_wake_it_and_are_checked_as_they_come() {
    let mut window = desk();
    window.hands.app.update_settings(|s| s.legal_as_of = "2025-07-04".into());
    let name = card(&window, 0).name;
    let page =
        format!(r"{{{{Limitation list\n| medium = TCG\n| start_date = June 1, 2025\n| forbidden =\n{name}\n}}}}");
    let (woken, wakes) = std::sync::mpsc::channel();
    window.hands.app.waker.bind(move || {
        let _ = woken.send(());
    });
    banlists::fetched_by(
        &mut window.hands.app,
        std::sync::Arc::new(move |url: &str| {
            Ok(if url.contains("categorymembers") {
                r#"{"query":{"categorymembers":[{"ns":0,"title":"June 2025 Lists (TCG)"}]}}"#.to_string()
            } else {
                format!(
                    r#"{{"query":{{"pages":[{{"title":"June 2025 Lists (TCG)","revisions":[{{"*":"{page}"}}]}}]}}}}"#
                )
            })
        }),
    );
    window.hands.app.waker.take();
    window.hands.app.follow_rules();
    assert!(window.hands.app.builder.rules().list_name.is_none(), "as it was, until they are here");
    let mut changed = false;
    while window.hands.app.builder.rules().list_name.is_none() {
        assert!(!changed, "nothing is drawn again for what has not come");
        wakes.recv_timeout(std::time::Duration::from_secs(20)).expect("the window is woken");
        window.hands.app.waker.take();
        changed = window.hands.app.follow_rules();
    }
    assert!(changed && !window.hands.app.follow_rules(), "drawn again once, and no more");
    let rules = window.hands.app.builder.rules();
    assert_eq!(rules.list_name.as_deref(), Some("June 2025 Lists (TCG)"));
    assert_eq!(rules.copy_limit(&card(&window, 0)), 0);
    let folder = window.hands.app.folder.as_ref().expect("a folder");
    assert!(folder.read("banlists/tcg.json").is_ok(), "kept on this device");
}

#[test]
fn a_phone_s_drawer_is_reached_from_its_menu_and_stands_inside_it() {
    let mut window = judged(Form::Phone { tall: true }, (720, 1560), 2.0);
    window.hands.app.update_settings(|s| s.genesys = true);
    window.settled();
    window.tap("action:legality");
    window.settled();
    says(&window, "Points cap");
    for r in window.hands.page.readings() {
        assert!(r.exact[2] <= 720.5, "{:?} at {:?}", r.value, r.exact);
    }
    window.hands.wait(20_000);
    assert_eq!(window.hands.shell.wakes(&window.hands.app, window.hands.clock), None);
}

/// As `webs.rs` has it, for what stands over bare paper at the drawer's end.
#[test]
fn the_drawer_s_figures_are_set_as_kotlin_sets_them() {
    let mut window = desk();
    drawer(&mut window);
    window.click("rules:genesys");
    window.is_set(&[
        ("lq", "100 unless the event sets another"),
        ("tm", "198 / 100 \u{b7} 98 over"),
        ("t", "3 \u{d7} 33 = 99"),
        ("t", "Show"),
        ("lq", "1"),
    ]);
    window.click("rules:cap");
    for _ in 0..3 {
        window.key("backspace");
    }
    window.typed("300");
    window.is_set(&[("t", "198 / 300 \u{b7} 102 left")]);
}

#[test]
fn what_fails_is_said_before_what_is_worth_a_look() {
    let mut window = desk();
    lists(&mut window);
    let third = card(&window, 6).id;
    let deck = &mut window.hands.app.builder.deck;
    deck.main.push(third);
    deck.main.push(third);
    deck.main.push(third);
    window.hands.app.update_settings(|s| s.legal_as_of = "2024-01-01".into());
    window.settled();
    drawer(&mut window);
    let said = window.said();
    let at = |words: &str| said.iter().position(|s| s == words).unwrap_or_else(|| panic!("{words:?} in {said:?}"));
    let (fails, looks) = (at("Not legal"), at("Worth a look"));
    assert!(fails < at("Failed") && at("Failed") < looks && looks < at("Note"), "{said:?}");
}

#[test]
fn a_card_s_archetype_is_among_its_tags() {
    let mut window = desk();
    let first = card(&window, 0).id;
    let mut cards = window.hands.app.builder.cards.cards().to_vec();
    cards.iter_mut().find(|c| c.id == first).expect("a card").archetype = Some("Made-up Lamplight".into());
    window.hands.app.builder.renew_pool(CardIndex::build(cards));
    window.hands.app.builder.selection = Some(Selection::InDeck(first, DeckSection::Main, 0));
    window.hands.lay_out();
    says(&window, "Made-up Lamplight");
}

#[test]
fn the_pool_s_banlist_facet_reads_the_list_the_deck_is_checked_against() {
    use neue_core::search::card_filter::CardFilter;
    let mut window = desk();
    lists(&mut window);
    let forbidden = CardFilter { ban_statuses: vec![BanStatus::Forbidden], ..CardFilter::NONE };
    window.hands.app.builder.set_filter(forbidden);
    window.settled();
    let found = |window: &Window| window.hands.app.builder.results().0.iter().map(|c| c.id).collect::<Vec<_>>();
    assert!(found(&window).is_empty(), "none is, on the pool's own");
    window.hands.app.update_settings(|s| s.legal_as_of = "2025-07-04".into());
    window.settled();
    assert_eq!(found(&window), [card(&window, 0).id]);
}

/// Before the card pool is there, a good deck said "40 issues" to somebody new who had just brought it in (B1014).
#[test]
fn a_deck_whose_cards_have_not_come_yet_is_neither_legal_nor_failed() {
    for form in [Form::Desk, Form::Phone { tall: true }] {
        let mut window =
            if form == Form::Desk { desk() } else { judged(Form::Phone { tall: true }, (1080, 2400), 2.625) };
        let pool = window.hands.app.builder.cards.cards().to_vec();
        window.hands.app.builder.renew_pool(CardIndex::build(Vec::new()));
        window.settled();
        assert_eq!(window.hands.app.builder.standing(), ("No cards yet".to_string(), None));
        if form == Form::Desk {
            let tip = window.does("action:legality").concat();
            assert!(tip.contains("The deck is checked once the card pool is here."), "{tip}");
        } else {
            window.tap("action:more");
            assert!(window.menu().contains(&"Legality | No cards yet".to_string()), "{:?}", window.menu());
            window.hands.app.menu = None;
        }
        window.hands.shell.run(
            &mut window.hands.app,
            &neue_pages::shell::Drawn { placed: &window.hands.page, size: window.hands.size, density: 1.0 },
            DeskAction::Issues,
        );
        window.settled();
        says(&window, "No cards yet.");
        assert!(!window.mentions("issue") && !window.mentions("Passcode") && !window.says("Not legal"));
        // One the pool lacks is told once the pool is there.
        window.hands.app.builder.deck.main[0] = CardId(900_009_999);
        window.hands.app.builder.renew_pool(CardIndex::build(pool));
        window.settled();
        assert!(window.mentions("Passcode 900009999 is not in the card database."), "{:?}", window.said());
        assert_eq!(window.hands.app.builder.standing().0, "1 issue");
    }
}

/// The bar stands clear of the drawer, so the name can be pressed while it is open; what was typed then went nowhere (B1107).
#[test]
fn the_deck_s_name_is_typed_with_the_drawer_open() {
    for form in [Form::Desk, Form::Tablet] {
        let mut window = judged(form, (1280, 800), 1.0);
        drawer(&mut window);
        let was = window.hands.app.builder.name.clone();
        if form == Form::Tablet {
            window.tap("action:deck-name");
        } else {
            window.click("action:deck-name");
        }
        window.typed("xy");
        let now = &window.hands.app.builder.name;
        assert!(now.contains("xy") && now.replace("xy", "") == was, "{form:?}: {now:?} of {was:?}");
        assert!(!window.hands.app.dialog_open(), "the drawer has let go of the keys");
    }
}

/// On a tablet lying down the keyboard lay over the day the lists are asked for (B1108).
#[test]
fn a_day_is_typed_over_the_keyboard_in_the_drawer() {
    let (tablet, upright, lying) = (Form::Tablet, Form::Phone { tall: true }, Form::Phone { tall: false });
    let tablets = [(tablet, (1280, 800), 400), (tablet, (800, 1280), 480), (tablet, (600, 960), 380)];
    for (form, size, ime) in tablets.into_iter().chain([(upright, (360, 740), 280), (lying, (800, 360), 187)]) {
        let mut window = judged(form, size, 1.0);
        window.hands.app.run(DeskAction::Issues);
        window.settled();
        window.tap("rules:on:day");
        window.settled();
        if window.has("rules:pick") {
            window.tap("rules:pick");
            window.settled();
        }
        window.tap("rules:day");
        window.hands.app.ime = ime;
        window.settled();
        let day = window.hands.page.press_at("rules:day").expect("the day");
        let least = if form == tablet { 40.0 } else { 32.0 };
        assert!(day[3] - day[1] >= least && day[3] <= (size.1 - ime) as f32, "{size:?}: {day:?}");
        let caret = window.hands.page.caret_place().expect("a caret");
        assert!(caret[1] >= day[1] && caret[1] + caret[3] <= day[3], "{size:?}: {caret:?} in {day:?}");
    }
}

/// B1246: with the dock at Pool the deck lies under it, so the card a Show picks was not seen: the dock goes to Split.
#[test]
fn a_card_shown_is_seen_on_a_phone_whose_pool_covers_the_deck() {
    for (at, then) in
        [(PoolStop::Full, PoolStop::Half), (PoolStop::Half, PoolStop::Half), (PoolStop::Peek, PoolStop::Peek)]
    {
        let mut window = judged(Form::Phone { tall: true }, (720, 1560), 2.0);
        window.hands.app.update_settings(|s| s.genesys = true);
        window.hands.app.builder.prefs.dock = at;
        window.settled();
        window.tap("action:legality");
        window.settled();
        let dearest = card(&window, 0);
        window.tap(&format!("show:main:{}", dearest.id.0));
        window.settled();
        let state = &window.hands.app.builder;
        assert_eq!(state.selection, Some(Selection::InDeck(dearest.id, DeckSection::Main, 0)), "{at:?}");
        assert_eq!(state.prefs.dock, then, "{at:?}");
        assert_eq!(phone::stop_of(&window.hands.app.settings().phone_dock_stop), then, "{at:?}, kept");
    }
}

/// A card that is not legal at all is known as one before it is in the deck: three rounds of a stranger's went on finding out.
#[test]
fn a_card_that_is_not_legal_says_so_in_the_search_and_as_it_goes_in() {
    let mut w = desk();
    let mut cards: Vec<Card> = w.hands.app.builder.cards.cards().to_vec();
    let deck = w.hands.app.builder.deck.clone();
    let shown = |w: &Window, at: usize| w.hands.app.builder.results().0[at].id;
    let (far, near) = (shown(&w, 0), shown(&w, 1));
    assert!(!deck.main.contains(&far) || !deck.main.contains(&near), "{deck:?}");
    let place = cards.iter().position(|c| c.id == far).expect("in the pool");
    (cards[place].formats, cards[place].tcg_date) = (vec!["OCG".into()], None);
    cards[place].ocg_date = Some("2020-01-01".into());
    cards[place].absent_from = ["TCG".to_string()].into();
    w.hands.app.builder.renew_pool(CardIndex::build(cards));
    w.hands.app.builder.deck = Deck::default();
    w.settled();
    let card = w.hands.app.builder.cards.by_id(far).expect("a card").clone();
    let legal = w.hands.app.builder.cards.by_id(near).expect("a card").clone();
    let called = |w: &Window, name: &str| w.hands.page.said().all().iter().any(|said| said.name == name);
    assert!(called(&w, &format!("{}, not legal", card.name)) && called(&w, &legal.name), "{:?}", w.said());
    let told = "Added. Not released in the TCG: it is not legal there.";
    let state = &mut w.hands.app.builder;
    assert!(state.add_card(&card, card.required_section()));
    assert_eq!(state.said(), Some(told));
    // Once is enough: whoever adds the second knows.
    state.say("Something else");
    assert!(state.add_card(&card, card.required_section()));
    assert_eq!(state.said(), Some("Something else"));
    assert!(state.add_card(&legal, legal.required_section()));
    assert_eq!(state.said(), Some("Something else"));
    // Where it is out, it is a card like any other.
    state.format = Format::Ocg;
    state.deck = Deck::default();
    assert!(state.add_card(&card, card.required_section()));
    assert_eq!(state.said(), Some("Something else"));
    w.settled();
    assert!(!called(&w, &format!("{}, 1 in the deck, not legal", card.name)));
    assert!(called(&w, &format!("{}, 1 in the deck", card.name)));
}

/// Ai's own `tool`, as the panel runs it.
fn asked(w: &mut Window, tool: &str, input: &str) -> String {
    use neue_core::ai::chat::{AiSession, ToolUse};
    use neue_core::json::{Element, parse};
    use neue_pages::tools::{Caller, Host};
    let calls = w.hands.app.with(|host: &mut Host, _| {
        host.talk.session = Some(AiSession::new("talk"));
        host.calls()
    });
    let Ok(Element::Object(input)) = parse(input) else { panic!("{input}") };
    let call = ToolUse { id: "call".into(), name: tool.into(), input, extra: None, extra_from: String::new() };
    let waiting = calls.ask(call, Caller::default);
    loop {
        w.settled();
        if let Some(result) = waiting.now() {
            return result.content;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// How often one of a group is opened, asked of every place that says it, for a deck of 41 that holds a card of the group in two
/// artworks, one of them in no group of its own.
#[test]
fn one_question_of_one_deck_has_one_answer() {
    use neue_core::json::{Element, parse_strict};
    use neue_store::decks::{self, StoredDeck};
    let mut w = desk();
    let mut cards: Vec<Card> = w.hands.app.builder.cards.cards().to_vec();
    let main: Vec<usize> = (0..cards.len()).filter(|i| !cards[*i].is_extra_deck()).take(20).collect();
    let other = CardId(900_500_001);
    cards[main[0]].alternate_ids = vec![cards[main[0]].id, other];
    let id = cards[main[0]].id;
    let mut ids = vec![id, other, other];
    ids.extend(main[1..].iter().flat_map(|i| [cards[*i].id, cards[*i].id]));
    assert_eq!(ids.len(), 41);
    let second = cards[main[1]].id.0;
    w.hands.app.builder.renew_pool(CardIndex::build(cards));
    let text = format!(
        r#"{{"groups":{{"cards":{{"{}":"g","{second}":"g"}},"defs":[{{"color":0,"id":"g","name":"Starters","order":0}}]}}}}"#,
        id.0
    );
    let Ok(Element::Object(extended)) = parse_strict(&text) else { panic!("{text}") };
    let entry = neue_core::model::deck::DeckEntry {
        id: "d41".into(),
        name: "Forty-one".into(),
        deck: Deck { main: ids, ..Deck::default() },
        created_at: 1,
        updated_at: 1,
        notes: String::new(),
    };
    decks::put(w.hands.app.library.as_deref().expect("a library"), &StoredDeck { entry, extended: Some(extended) })
        .expect("kept");
    neue_pages::webs::reread(&mut w.hands.app);
    w.settled();
    for open in [false, true] {
        if open {
            assert!(neue_pages::library::load(&mut w.hands.app, "d41"));
            w.settled();
        }
        // Five of 41 are Starters, whatever print each is of: 49.7 % in five cards.
        for input in [r#"{"deck_id":"d41","group":"Starters"}"#, r#"{"deck_id":"d41","condition":"Starters>=1"}"#] {
            let said = asked(&mut w, "hand_odds", input);
            assert!(said.contains("going first (5 cards): 49.694%"), "on the builder {open}: {input}: {said}");
        }
        assert!(asked(&mut w, "analyze_deck", r#"{"deck_id":"d41"}"#).contains("Starters (5): 50% / 57%"));
    }
}

/// The last copies of a card cut in a question: its chance is nought by its name and by a condition.
#[test]
fn a_condition_on_a_card_whose_last_copy_is_cut_is_nought() {
    let mut w = desk();
    let (name, copies) = (card(&w, 0).name, 3);
    let without = vec![format!("\"{name}\""); copies].join(",");
    for of in [format!(r#""cards":["{name}"]"#), format!(r#""condition":"{name}>=1""#)] {
        let said = asked(&mut w, "hand_odds", &format!(r#"{{{of},"without":[{without}]}}"#));
        assert!(said.contains("going first (5 cards): 0%"), "{of}: {said}");
        assert_eq!(said.contains(&format!("No copy in the deck: {name}.")), of.starts_with("\"condition"), "{said}");
    }
}

/// Ai's own `tool`, as the panel runs it.
fn asked(w: &mut Window, tool: &str, input: &str) -> String {
    use neue_core::ai::chat::{AiSession, ToolUse};
    use neue_core::json::{Element, parse};
    use neue_pages::tools::{Caller, Host};
    let calls = w.hands.app.with(|host: &mut Host, _| {
        host.talk.session = Some(AiSession::new("talk"));
        host.calls()
    });
    let Ok(Element::Object(input)) = parse(input) else { panic!("{input}") };
    let call = ToolUse { id: "call".into(), name: tool.into(), input, extra: None, extra_from: String::new() };
    let waiting = calls.ask(call, Caller::default);
    loop {
        w.settled();
        if let Some(result) = waiting.now() {
            return result.content;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// Two of Ai's tools on one deck of the library: what one calls illegal the other does not call legal.
#[test]
fn a_kept_deck_is_judged_alike_however_ai_asks() {
    let mut w = desk();
    w.keep("d1", "Reed Boats", &[0, 1], None);
    let mut cards: Vec<Card> = w.hands.app.builder.cards.cards().to_vec();
    (cards[0].formats, cards[0].tcg_date) = (vec!["TCG".into()], Some("2999-01-01".into()));
    let late = cards[0].name.clone();
    w.hands.app.builder.renew_pool(CardIndex::build(cards));
    let not_out = format!("{late} is not out in the TCG until");
    let said = ["get_deck", "analyze_deck", "validate_deck"].map(|tool| asked(&mut w, tool, r#"{"deck_id":"d1"}"#));
    w.hands.app.update_settings(|s| s.genesys = true);
    w.hands.app.follow_rules();
    let by = ["get_deck", "analyze_deck", "validate_deck"].map(|tool| asked(&mut w, tool, r#"{"deck_id":"d1"}"#));
    assert_eq!(said.map(|said| said.contains(&not_out)), [true; 3], "a card that is not out yet");
    assert_eq!(by.map(|said| said.contains("Genesys")), [true; 3], "what is played");
}

/// What it goes by is in its first line, and asked with a format it stays that region's list of today.
#[test]
fn a_kept_deck_is_judged_by_a_chosen_day_s_list_and_by_a_format_where_one_is_asked() {
    let mut w = desk();
    lists(&mut w);
    let first = w.hands.app.builder.cards.by_id(card(&w, 0).id).expect("a card").clone();
    let at = w.hands.app.builder.cards.cards().iter().position(|c| c.id == first.id).expect("its place");
    w.keep("d1", "Reed Boats", &[at], None);
    let plain = |w: &mut Window| asked(w, "validate_deck", r#"{"deck_id":"d1"}"#);
    assert!(!plain(&mut w).contains("Forbidden"), "today's list has nothing on it");
    w.hands.app.update_settings(|s| s.legal_as_of = "2025-07-01".into());
    w.hands.app.follow_rules();
    let said = plain(&mut w);
    let head = said.lines().next().expect("a line");
    assert!(head.contains("TCG on 1 Jul 2025, by the June 2025 Lists (TCG)"), "{head}");
    assert!(said.contains(&first.name) && said.contains("Forbidden"), "{said}");
    let named = asked(&mut w, "validate_deck", r#"{"deck_id":"d1","format":"TCG"}"#);
    assert!(named.lines().next().is_some_and(|head| head.contains("in TCG:")), "{named}");
    assert!(!named.contains("Forbidden"), "{named}");
}

/// The list that filters a search is the list its lines tell of.
#[test]
fn a_search_says_where_a_card_stands_by_the_rules_it_was_made_under() {
    let mut w = desk();
    lists(&mut w);
    let (first, third) = (card(&w, 0), card(&w, 6));
    assert_eq!(third.tcg_ban_status, BanStatus::Limited, "today's own");
    let line = |w: &mut Window, tool: &str, card: &Card| {
        let key = if tool == "card_info" {
            format!(r#"{{"cards":["{}"]}}"#, card.name)
        } else {
            format!(r#"{{"query":"{}"}}"#, card.name)
        };
        let said = asked(w, tool, &key);
        let line = said.lines().find(|l| l.starts_with(&format!("{} (", card.name))).expect("its line").to_string();
        (said.lines().next().expect("a line").to_string(), line)
    };
    let (head, said) = line(&mut w, "search_cards", &third);
    assert!(said.contains("; TCG limited, OCG unlimited") && !head.contains("under"), "{head} {said}");
    w.hands.app.update_settings(|s| s.legal_as_of = "2025-07-01".into());
    w.hands.app.follow_rules();
    let (head, said) = line(&mut w, "search_cards", &first);
    assert!(head.ends_with("under TCG on 1 Jul 2025, by the June 2025 Lists (TCG):"), "{head}");
    assert!(said.contains("; Forbidden \u{b7} June 2025 list"), "{said}");
    let (_, said) = line(&mut w, "search_cards", &third);
    assert!(!said.to_lowercase().contains("limited"), "free that day: {said}");
    let (_, said) = line(&mut w, "card_info", &third);
    assert!(said.contains("; today TCG limited, OCG unlimited"), "{said}");
    w.hands.app.update_settings(|s| (s.legal_as_of, s.genesys) = (String::new(), true));
    w.hands.app.follow_rules();
    let (head, said) = line(&mut w, "search_cards", &first);
    assert!(head.contains("under Genesys, 100 points") && said.contains("; Genesys \u{b7} 20 points"), "{head} {said}");
    let (_, said) = line(&mut w, "search_cards", &third);
    assert!(!said.contains("Genesys") && !said.contains("limited"), "it costs nothing: {said}");
}
