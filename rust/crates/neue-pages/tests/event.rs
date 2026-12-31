//! Format's web as the event, and the field last read (`EventView.kt`, `FieldCache.kt`): what the page says of each deck, the
//! lists asked for by a press, kept on this device and read again, and where else they are read: the inspector and a matchup
//! with no decklist.

use neue_pages_common as common;

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::demo;
use common::window::Window;
use neue_core::ai::meta::field_store;
use neue_core::ai::wire::unreachable::Fault;
use neue_core::siding::deck_siding::{DeckSiding, Matchup};
use neue_core::stored::generated::PrepDoc;
use neue_pages::builder::{Form, Selection};
use neue_pages::desk::Input;
use neue_pages::field::{self, Field};
use neue_pages::prep::Prep;
use neue_pages::shell::PageId;
use neue_pages::webs::Webs;

fn over(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut window = Window::over(form, size, density, PageId::Builder);
    demo::prep(&mut window.hands.app);
    window.go(PageId::Format);
    window
}

/// The event of the demo's web, on the desk.
fn event() -> Window {
    let mut window = over(Form::Desk, (1920, 1400), 1.0);
    window.click("format:view:1");
    window.settled();
    window
}

fn says(window: &Window, words: &str) {
    assert!(window.mentions(words), "{words:?} is not in {:#?}", window.said());
}

fn never(window: &Window, words: &str) {
    assert!(!window.mentions(words), "{words:?} is in {:#?}", window.said());
}

fn doc(window: &Window) -> PrepDoc {
    window.hands.app.held::<Prep>().expect("Prep").doc().clone()
}

#[test]
fn the_event_says_where_it_is_won_and_what_each_deck_costs() {
    let mut window = event();
    window.is_set(&[
        ("l", "The room"),
        ("tm", "\u{2605} Lantern Parade 20%"),
        ("t", "Marsh Choir 30%"),
        ("t", "The rest of the room 10%"),
        ("lq", "Your match win"),
        ("T", "54%"),
        ("t", "33%\u{2013}71% \u{b7} 11 games"),
        ("lq", "Costs you"),
        ("tq", "30% (5%\u{2013}66%) \u{b7} 3 games"),
        ("t", "\u{2212}14"),
        ("t", "\u{2212}12"),
        ("t", "--"),
        ("t", "1 of 2"),
        ("t", "too close to call (3 games)"),
        ("l", "What the field interrupts with"),
        ("t", "Top 8: 9% at this rate. 6-1 or better makes Top 8; some 5-2s make it on tie-breakers."),
    ]);
    says(&window, "Top 8: 9% at this rate. 6-1 or better makes Top 8; some 5-2s make it on tie-breakers.");
    says(
        &window,
        "Practise to know your chances. These tell you the most: 5 Game 1s going first against Lantern Parade.",
    );
    let line = "Your match win against each deck is best of three from your logged games (Prep), with its 95% range. What it \
                costs you is its share times the matches you lose to it, in points of your event's match win: the deck to \
                work on first. Shares are of the room as you set them; a share taken from top cuts over-counts strong decks.";
    window.is_set(&[("tq", line)]);
    // The columns by their shares of what the fixed ones leave of the page, 1,608 wide.
    let left = |words: &str| {
        let found = window.hands.page.readings().into_iter().find(|r| r.value == words);
        found.unwrap_or_else(|| panic!("no {words}")).exact[0]
    };
    let columns =
        [("Deck", 280.0), ("Share", 788.0), ("Siding", 1326.0), ("Costs you", 1434.0), ("Win the roll", 1534.0)];
    for (words, at) in columns {
        assert!((left(words) - at).abs() <= 1.0, "{words} starts at {}", left(words));
    }
    let win = left("30% (5%\u{2013}66%) \u{b7} 3 games");
    assert!((win - 889.0).abs() <= 1.0, "{win}");
    let read = window.hands.page.press_at("format:read").expect("there")[2];
    assert!((read - 1876.0).abs() <= 1.0, "{read}");
    // The dearest first.
    let said = window.said();
    let place = |words: &str| said.iter().position(|s| s == words).unwrap_or_else(|| panic!("no {words}"));
    assert!(place("Glass Heron") < place("Marsh Choir") && place("Marsh Choir") < place("Quiet Harbour"));
    let ids = window.ids();
    window.click(&format!("format:costs:{}", ids[1]));
    window.settled();
    assert_eq!(window.hands.shell.page(), PageId::Siding);
    let asked = window.hands.app.held::<Webs>().expect("the webs").asked.clone();
    assert_eq!((asked.deck, asked.against), (Some(ids[0].clone()), Some(ids[1].clone())));
}

#[test]
fn one_game_is_not_said_as_many() {
    let mut window = event();
    let mut doc = window.hands.app.held::<neue_pages::prep::Prep>().expect("Prep").doc().clone();
    doc.games.truncate(1);
    window.prepare(doc);
    window.settled();
    says(&window, "\u{b7} 1 game");
    never(&window, "\u{b7} 1 games");
}

#[test]
fn it_is_read_as_each_of_one_s_own_decks() {
    let mut window = event();
    let ids = window.ids();
    window.click(&format!("format:as:{}", ids[3]));
    never(&window, "11 games");
    says(&window, "\u{b7} 0 games");
    window.is_set(&[("tq", "\u{2605} Lantern Parade"), ("t", "0 of 2")]);
    window.click(&format!("format:costs:{}", ids[0]));
    window.settled();
    let asked = window.hands.app.held::<Webs>().expect("the webs").asked.clone();
    assert_eq!((asked.deck, asked.against), (Some(ids[3].clone()), Some(ids[0].clone())));
    // One deck of one's own has nothing to choose between.
    window.go(PageId::Format);
    window.click("format:view:0");
    window.click(&format!("format:mine:{}", ids[3]));
    window.click("format:view:1");
    assert!(!window.has(&format!("format:as:{}", ids[0])));
    window.is_set(&[("T", "54%")]);
}

#[test]
fn a_share_says_where_it_came_from() {
    let mut window = event();
    let web = window.web();
    window.hands.app.with(|webs: &mut Webs, app| {
        webs.share(app, &web.id, &web.entries[1].deck_id, Some(30));
        webs.share(app, &web.id, &web.entries[2].deck_id, Some(5));
    });
    window.settled();
    window.is_set(&[("tq", "yours"), ("t", "5%")]);
}

#[test]
fn an_event_nobody_prepares_for_is_read_with_nothing_of_the_rest_of_the_room() {
    let mut window = event();
    let mut doc = doc(&window);
    doc.events[0].web_id = Some("another".to_string());
    window.prepare(doc.clone());
    window.settled();
    never(&window, "The rest of the room");
    never(&window, "Top 8:");
    // One prepared with another deck of the web is still its event.
    let ids = window.ids();
    doc.events[0].web_id = Some(window.web().id);
    doc.events[0].deck_id = Some(ids[3].clone());
    window.prepare(doc.clone());
    window.settled();
    says(&window, "The rest of the room 10%");
    // And one with this deck comes before it.
    let mut own = doc.events[0].clone();
    (own.id, own.deck_id, own.other_share) = ("own".into(), Some(ids[0].clone()), 25);
    doc.events.push(own);
    window.prepare(doc);
    window.settled();
    says(&window, "The rest of the room 25%");
}

#[test]
fn with_no_shares_there_is_no_match_win_and_every_deck_costs_nothing() {
    let mut window = event();
    let web = window.web();
    let ids = window.ids();
    window.hands.app.with(|webs: &mut Webs, app| {
        for id in &ids {
            webs.share(app, &web.id, id, None);
        }
    });
    let mut doc = doc(&window);
    doc.events[0].other_share = 0;
    window.prepare(doc);
    window.settled();
    let words =
        "Give the decks their shares (a tile's menu) and your match win against the field stands here with its range.";
    window.is_set(&[("tq", words)]);
    never(&window, "The room");
    window.is_set(&[("t", "0%"), ("t", "--")]);
}

#[test]
fn a_narrow_page_stands_each_deck_as_a_few_lines() {
    let mut window = over(Form::Phone { tall: true }, (1080, 7000), 2.625);
    window.tap("format:view:1");
    window.settled();
    never(&window, "Costs you");
    window.is_set(&[("t", "15% of the room \u{b7} costs you 14 points \u{b7} 1 of 2 plans")]);
    says(&window, "Win the roll: too close to call (3 games)");
    says(&window, "Write the plans");
    says(&window, "Siding");
    // By its width, not by its being a phone's.
    let mut window = over(Form::Desk, (930, 1400), 1.0);
    window.click("format:view:1");
    never(&window, "Costs you");
    let mut window = over(Form::Desk, (960, 1400), 1.0);
    window.click("format:view:1");
    window.is_set(&[("lq", "Costs you")]);
}

// ---- the field ---------------------------------------------------------------------------------------------------------

/// A page of the site's answer: the web's own first two decks, a few days ago.
fn answer(window: &Window) -> String {
    let ids = window.ids();
    let row = |number: i32, name: &str, id: &str, place: &str| {
        let deck = window.deck(id).entry.deck;
        let codes = |ids: &[neue_core::model::card::CardId]| {
            let all: Vec<String> = ids.iter().map(|id| format!("\"{}\"", id.0)).collect();
            format!("[{}]", all.join(",")).replace('"', "\\\"")
        };
        format!(
            r#"{{"deck_name":"{name}","deckNum":{number},"pretty_url":"made-up-{number}","submit_date":"2 days ago","format":"Tournament Meta Decks","tournamentName":"Made-up Regional","tournamentPlayerCount":"120","tournamentPlacement":"{place}","main_deck":"{}","extra_deck":"{}","side_deck":"{}"}}"#,
            codes(&deck.main),
            codes(&deck.extra),
            codes(&deck.side)
        )
    };
    format!("[{},{}]", row(1, "Marsh Choir", &ids[1], "Winner"), row(2, "Glass Heron", &ids[2], "Top 8"))
}

fn settle_threads(window: &mut Window, done: impl Fn(&Window) -> bool) {
    for _ in 0..6_000 {
        // As the window does: the wake is taken before what a thread sent is read.
        window.hands.app.waker.take();
        let stands = |w: &Window| w.hands.app.held::<Field>().map(|f| (f.reading, f.revision));
        let was = stands(window);
        let redraws = window.hands.app.follow_rules();
        assert!(redraws || stands(window) == was, "what came is drawn");
        window.hands.lay_out();
        if done(window) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("nothing came: {:#?}", window.said());
}

/// The field on the page, once it is read.
fn read(window: &Window) -> bool {
    window.hands.app.held::<Field>().is_some_and(|f| f.read().is_some())
}

#[test]
fn the_field_is_read_by_a_press_kept_and_read_again_when_the_app_opens() {
    let mut window = event();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (seen, page) = (Arc::clone(&asked), answer(&window));
    let fetch = move |url: &str| {
        seen.lock().expect("one at a time").push(url.to_string());
        Ok(if url.contains("offset=0") { page.clone() } else { "[]".to_string() })
    };
    field::paced_by(&mut window.hands.app, Arc::new(fetch), Duration::ZERO);
    window.settled();
    assert!(asked.lock().expect("one").is_empty(), "nothing is asked for but by a press");
    says(&window, "Read the field to see the hand traps and negates of every list that topped lately");
    window.click("format:read");
    if window.has("format:read") && window.hands.app.held::<Field>().is_some_and(|f| f.reading) {
        assert_eq!(window.why_not("format:read").as_deref(), Some("Reading YGOPRODeck"));
        says(&window, "Reading\u{2026}");
    }
    settle_threads(&mut window, read);
    says(&window, "It opens a hand trap or a negate ");
    says(&window, "TCG lists that topped (tier 2+, 45 days, YGOPRODeck), read today. Counts only");
    window.is_set(&[("t", "Read again")]);
    let urls = asked.lock().expect("one").clone();
    assert!(
        urls.iter().all(|url| url.starts_with("https://ygoprodeck.com/api/decks/getDecks.php?tournament=tier-")),
        "{urls:?}"
    );
    // Kept on this device, and under its day.
    let root = window.hands.app.folder.clone().expect("a folder");
    let kept = String::from_utf8(root.read("field/latest.json").expect("kept")).expect("words");
    let snapshot = field_store::decode(&kept).expect("a field");
    assert_eq!((snapshot.tier, snapshot.days, snapshot.format.as_str()), (2, 45, "TCG"));
    assert_eq!(root.files("field/archive").expect("a folder").len(), 1);
    // Asked again within the hour, the pages got are not got again.
    window.click("format:read");
    settle_threads(&mut window, |w| w.hands.app.held::<Field>().is_some_and(|f| !f.reading && f.revision > 1));
    assert_eq!(asked.lock().expect("one").len(), urls.len());
    // Another app over the same folder reads it with nothing asked for.
    let mut again = event();
    again.hands.app.folder = Some(root);
    again.hands.app.with(|f: &mut Field, app| *f = neue_pages::shell::Held::make(app));
    again.click("format:view:0");
    again.click("format:view:1");
    again.settled();
    says(&again, "Read again");
    let two_days = |f: &mut Field| f.clock = || neue_pages::library::now() + 2 * 86_400_000;
    again.hands.app.with(|f: &mut Field, _| two_days(f));
    again.hands.lay_out();
    says(&again, "read 2 days ago.");
    again.hands.app.with(|f: &mut Field, _| f.clock = || neue_pages::library::now() + 86_400_000);
    again.hands.lay_out();
    says(&again, "read yesterday.");
}

#[test]
fn the_site_is_asked_at_its_own_pace_and_the_window_is_woken() {
    let mut window = event();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (seen, page) = (Arc::clone(&asked), answer(&window));
    let fetch = move |url: &str| {
        seen.lock().expect("one at a time").push(Instant::now());
        Ok(if url.contains("tier-2") && url.contains("offset=0") { page.clone() } else { "[]".to_string() })
    };
    let pause = Duration::from_millis(150);
    field::paced_by(&mut window.hands.app, Arc::new(fetch), pause);
    let (woke, wakes) = channel();
    window.hands.app.waker.bind(move || {
        let _ = woke.send(());
    });
    window.click("format:read");
    // Looked at only when it is woken, as a window that sleeps: all of it comes, so nothing was told without a wake.
    while !read(&window) {
        wakes.recv_timeout(Duration::from_mins(1)).expect("woken for what came");
        window.hands.app.waker.take();
        window.hands.app.follow_rules();
        window.hands.lay_out();
    }
    let times = asked.lock().expect("one").clone();
    assert!(times.len() >= 3, "{times:?}");
    assert!(times.windows(2).all(|w| w[1] - w[0] >= pause), "{times:?}");
    // The first waits for nothing: it comes where the pause is an hour.
    let mut long = event();
    let (first, firsts) = channel();
    let fetch = move |_: &str| {
        let _ = first.send(());
        Ok("[]".to_string())
    };
    field::paced_by(&mut long.hands.app, Arc::new(fetch), Duration::from_hours(1));
    long.click("format:read");
    firsts.recv_timeout(Duration::from_mins(1)).expect("the first waits for nothing");
    // What is read is not read again by looking at it, and a frame is asked for only when something came.
    let revision = |w: &Window| w.hands.app.held::<Field>().expect("the field").revision;
    let was = revision(&window);
    for _ in 0..2 {
        field::load(&mut window.hands.app);
        std::thread::sleep(Duration::from_millis(50));
        window.hands.app.follow_rules();
    }
    assert_eq!(revision(&window), was);
    assert!(!window.hands.app.follow_rules());
    // An hour later the pages are asked for again.
    window.hands.app.with(|f: &mut Field, _| f.clock = || neue_pages::library::now() + 60 * 60 * 1_000 + 60_000);
    window.click("format:read");
    settle_threads(&mut window, |w| w.hands.app.held::<Field>().is_some_and(|f| !f.reading && f.revision > was));
    assert_eq!(asked.lock().expect("one").len(), 2 * times.len());
}

#[test]
fn lists_the_day_s_banlist_forbids_are_no_field() {
    let mut window = event();
    let page = answer(&window);
    let ids = window.ids();
    let banned = [1, 2].map(|at| window.deck(&ids[at]).entry.deck.main[0]);
    let mut cards = window.hands.app.builder.cards.cards().to_vec();
    for card in cards.iter_mut().filter(|c| banned.contains(&c.id)) {
        card.tcg_ban_status = neue_core::model::card::BanStatus::Forbidden;
    }
    window.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(cards));
    field::paced_by(
        &mut window.hands.app,
        Arc::new(move |url: &str| Ok(if url.contains("offset=0") { page.clone() } else { "[]".to_string() })),
        Duration::ZERO,
    );
    window.click("format:read");
    settle_threads(&mut window, |w| w.hands.app.held::<Field>().is_some_and(|f| !f.reading));
    says(&window, "Every list read is illegal under today's TCG list.");
    assert!(!read(&window));
    let root = window.hands.app.folder.clone().expect("a folder");
    assert_eq!(root.files("field/archive").expect("a folder").len(), 1, "and kept by its day all the same");
}

#[test]
fn why_the_field_could_not_be_read_is_said() {
    let mut window = event();
    window.click("format:read");
    says(&window, "The field cannot be read here.");
    let refused = |_: &str| {
        let message = Some("ygoprodeck.com answered 503 Service Unavailable".to_string());
        Err(Fault { kind: Some("IllegalStateException".into()), message, illegal_state: true, cause: None })
    };
    field::paced_by(&mut window.hands.app, Arc::new(refused), Duration::ZERO);
    window.click("format:read");
    let idle = |w: &Window| w.hands.app.held::<Field>().is_some_and(|f| !f.reading);
    settle_threads(&mut window, idle);
    says(&window, "YGOPRODeck could not be read: ");
    says(&window, "503");
    window.is_set(&[("t", "Read the field")]);
    // An answer with nothing in it is no field.
    field::paced_by(&mut window.hands.app, Arc::new(|_: &str| Ok("[]".to_string())), Duration::ZERO);
    window.hands.app.update_settings(|s| s.genesys = true);
    window.click("format:read");
    settle_threads(&mut window, idle);
    says(&window, "No GENESYS results at tier 2+ in the last 45 days.");
}

#[test]
fn the_field_kept_is_read_where_the_event_is_and_nowhere_before() {
    let mut window = over(Form::Desk, (1920, 1400), 1.0);
    demo::lists(&mut window.hands.app);
    window.hands.app.with(|f: &mut Field, app| *f = neue_pages::shell::Held::make(app));
    window.go(PageId::Builder);
    window.go(PageId::Format);
    assert!(!read(&window));
    window.click("format:view:1");
    window.settled();
    assert!(read(&window));
    says(&window, "From 20 TCG lists that topped");
    // Made-up cards interrupt nothing, so none is named.
    never(&window, "Most played: ");
    // And as the page is turned to, when the event is what it shows.
    window.go(PageId::Builder);
    window.hands.app.with(|f: &mut Field, app| *f = neue_pages::shell::Held::make(app));
    window.go(PageId::Format);
    assert!(read(&window));
    says(&window, "Read again");
}

#[test]
fn the_inspector_says_how_lists_like_the_deck_play_a_card() {
    let mut window = over(Form::Desk, (1920, 2400), 1.0);
    demo::lists(&mut window.hands.app);
    // Kept on the device and not read yet: the card asks for it.
    window.hands.app.with(|f: &mut Field, app| *f = neue_pages::shell::Held::make(app));
    window.go(PageId::Builder);
    let ids = window.ids();
    neue_pages::library::load(&mut window.hands.app, &ids[0]);
    let deck = window.hands.app.builder.deck.clone();
    let read = |w: &mut Window, id| {
        let selected = Selection::InPool(id, 0);
        w.hands.app.builder.selection = Some(selected);
        w.hands.app.follow_rules();
        assert!(!w.hands.app.follow_rules(), "once for a deck");
        w.hands.dispatch(Input::Tick);
        w.hands.lay_out();
        w.said().into_iter().find(|s| s.starts_with("Field: ")).unwrap_or_default()
    };
    assert_eq!(read(&mut window, deck.main[0]), "Field: 3 in 100% of 4 lists like yours (Lantern Parade)");
    let only_side = deck.side.iter().find(|id| !deck.main.contains(id) && !deck.extra.contains(id)).expect("one");
    let said = read(&mut window, *only_side);
    assert!(
        said.starts_with("Field: 2 in 100% of 4 lists like yours (Lantern Parade)") || said.ends_with(", sided"),
        "{said}"
    );
    let pool = window.hands.app.builder.cards.cards().to_vec();
    let none =
        pool.iter().find(|c| !deck.main.contains(&c.id) && !deck.extra.contains(&c.id) && !deck.side.contains(&c.id));
    if let Some(none) = none {
        assert_eq!(read(&mut window, none.id), "Field: in none of 4 lists like yours (Lantern Parade)");
    }
    // A deck like none of them says nothing.
    window.hands.app.builder.deck.main.truncate(1);
    window.hands.app.builder.deck.extra.clear();
    assert!(window.hands.app.follow_rules(), "another deck is held against them");
    assert_eq!(read(&mut window, deck.main[0]), "");
}

#[test]
fn a_matchup_with_no_decklist_is_drafted_from_the_field_s_lists_of_its_name() {
    let mut window = over(Form::Desk, (1920, 2000), 1.0);
    let id = window.ids()[0].clone();
    let named = |id: &str, name: &str| Matchup { id: id.into(), name: name.into(), ..Matchup::default() };
    let matchups = vec![
        named("a", "the glass heron of old"),
        named("b", " heron "),
        named("c", "He"),
        named("d", "River Clock"),
        named("e", "old lantern parade"),
    ];
    window.hands.app.with(|webs: &mut Webs, app| {
        webs.save_siding(app, &id, &DeckSiding { matchups }).expect("kept");
        webs.reread(app);
        webs.side(app, &id, Some("m:d"));
    });
    window.settled();
    window.hands.app.update_settings(|s| s.siding_theirs = true);
    window.settled();
    says(&window, "How they side against you");
    never(&window, "They may bring in");
    demo::lists(&mut window.hands.app);
    window.settled();
    never(&window, "They may bring in");
    for at in ["a", "b"] {
        window.click(&format!("siding:to:m:{at}"));
        window.settled();
        says(&window, "They may bring in");
        says(&window, "drafted from 4 Glass Heron lists' Side Decks");
        says(&window, "100%. A draft: what those lists side, not how they side against you.");
    }
    window.is_set(&[
        ("l", "How they side against you"),
        ("l", "They may bring in"),
        ("tq", "drafted from 4 Glass Heron lists' Side Decks"),
        ("tq", "Only a deck of this web, or a matchup linked to a decklist, can show its own plan against you."),
    ]);
    let set = window.set();
    assert!(set.iter().any(|s| s.starts_with("tq ") && s.ends_with("not how they side against you.")), "{set:#?}");
    // Six cards in the list's words stand three across, their column to its edges.
    window.hands.app.update_settings(|s| s.siding_view = "list".to_string());
    window.click("siding:to:m:e");
    window.settled();
    let title = window.hands.page.readings().into_iter().find(|r| r.value == "They may bring in").expect("there").exact;
    let under = |r: &neue_kit::layout::Reading| {
        r.value.starts_with('\u{d7}') && r.exact[0] >= title[0] - 1.0 && r.exact[1] > title[1]
    };
    let words: Vec<[f32; 4]> = window.hands.page.readings().into_iter().filter(under).map(|r| r.exact).collect();
    let row = words.iter().filter(|r| (r[1] - words[0][1]).abs() < 4.0).count();
    assert_eq!((words.len(), row), (6, 3), "{words:?}");
    assert!((words[3][0] - title[0]).abs() <= 1.0 && words[2][2] <= 1_920.0 - 16.0, "{words:?}");
    // Their faces fill it: a gap of eight between two, and the third ends where the column does.
    let picture = |r: &neue_kit::layout::Reading| {
        r.property == neue_kit::layout::Property::ContentDescription
            && r.exact[0] >= title[0] - 1.0
            && r.exact[1] > title[1]
    };
    let faces: Vec<[f32; 4]> = window.hands.page.readings().into_iter().filter(picture).map(|r| r.exact).collect();
    let edges = [faces[0][0], faces[1][0] - faces[0][2], faces[2][0] - faces[1][2], faces[2][2]];
    assert_eq!(edges.map(f32::round).map(|v| v as i32), [1616, 8, 8, 1920 - 16], "{faces:?}");
    let wide = [0, 1, 2].map(|at: usize| faces[at][2] - faces[at][0]);
    assert!((wide[0] - wide[2]).abs() <= 1.0 && (wide[0] - wide[1]).abs() <= 1.0, "alike: {wide:?}");
    window.click("siding:to:m:c");
    window.settled();
    never(&window, "They may bring in");
}

#[test]
fn the_cards_the_field_interrupts_with_are_named_the_most_played_first() {
    let mut window = over(Form::Desk, (1920, 1400), 1.0);
    let trap = window.deck(&window.ids()[1]).entry.deck.main[0];
    let mut cards = window.hands.app.builder.cards.cards().to_vec();
    let card = cards.iter_mut().find(|c| c.id == trap).expect("a card");
    card.description =
        "When your opponent activates a card or effect (Quick Effect): You can discard this card; negate that \
                        effect."
            .to_string();
    let name = card.name.clone();
    window.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(cards));
    demo::lists(&mut window.hands.app);
    window.click("format:view:1");
    window.settled();
    says(&window, &format!("Most played: {name} "));
    let set = window.set();
    assert!(set.iter().any(|s| s.starts_with("t It opens a hand trap or a negate ")), "{set:#?}");
    assert!(set.iter().any(|s| s.starts_with("t Most played: ")) && set.iter().any(|s| s.starts_with("tq From 20 ")));
}
