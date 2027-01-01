//! The card pool before it has come (B1748): what the page says, when it is asked for again, and how often in a day. Every card is made up.

use neue_pages_common as common;

use std::sync::{Arc, Mutex};

use common::window::Window;
use neue_core::search::card_index::CardIndex;
use neue_pages::desk::Input;
use neue_pages::offline::{self, Job, Missed};
use neue_pages::shell::PageId;

fn desk() -> Window {
    Window::desk(PageId::Builder)
}

/// A window with no cards at all, and how often its pool was asked for.
fn with_no_cards(mut window: Window) -> (Window, Arc<Mutex<Vec<Job>>>) {
    window.hands.app.builder.renew_pool(CardIndex::build(Vec::new()));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let heard = Arc::clone(&asked);
    offline::worked_by(&mut window.hands.app, Arc::new(move |job| heard.lock().expect("heard").push(job)));
    offline::opens(&mut window.hands.app);
    window.settled();
    (window, asked)
}

/// The try under way ends with no cards.
fn in_vain(window: &mut Window, missed: &Missed) {
    let now = window.hands.clock;
    window.hands.app.syncing = false;
    offline::ended(&mut window.hands.app, now, Some(missed));
    window.settled();
}

/// B1748: on a first start without the internet the page says that there are no cards yet, why, and that it tries again; and it does, once a
/// minute, until they are here. On a phone as on a desk.
#[test]
fn a_first_start_without_the_internet_says_so_and_tries_again() {
    for form in [desk, || Window::phone(PageId::Builder)] {
        let (mut w, asked) = with_no_cards(form());
        let tries = || asked.lock().expect("heard").len();
        if w.has("dock:Full") {
            w.click("dock:Full");
        }
        assert!(w.says("Fetching the cards"), "from the first: {:?}", w.said());
        in_vain(&mut w, &Missed::Nobody);
        assert!(w.says(offline::NOBODY) && w.says("Try again") && !w.says("Fetching the cards"), "{:?}", w.said());
        w.hands.clock += 59_000;
        w.settled();
        assert_eq!(tries(), 0);
        w.hands.clock += 1_001;
        w.settled();
        assert_eq!(tries(), 1);
        assert!(w.says(offline::NOBODY) && w.says("Fetching the cards") && !w.says("Try again"), "{:?}", w.said());
        w.hands.clock += 600_000;
        w.settled();
        assert_eq!(tries(), 1, "one at a time, however long it takes");
        in_vain(&mut w, &Missed::Nobody);
        // By hand, and as somebody looks at the window again.
        w.click("pool:fetch-again");
        assert_eq!(tries(), 2);
        in_vain(&mut w, &Missed::Nobody);
        w.hands.clock += 20_000;
        let now = w.hands.clock;
        offline::looked_at(&mut w.hands.app, now);
        w.settled();
        assert_eq!(tries(), 3);
        // On a phone nobody can see the app: nothing is asked.
        in_vain(&mut w, &Missed::Nobody);
        w.hands.app.notes.seen(false);
        w.hands.clock += 3_600_000;
        w.settled();
        assert_eq!(tries(), 3);
        w.hands.app.notes.seen(true);
        w.settled();
        assert_eq!(tries(), 4);
        // They are here: nothing of it is said, and nobody is asked any more.
        let cards = desk().hands.app.builder.cards.cards().to_vec();
        w.hands.app.builder.renew_pool(CardIndex::build(cards));
        w.hands.app.syncing = false;
        offline::ended(&mut w.hands.app, 0, None);
        w.hands.clock += 86_400_000;
        w.settled();
        assert!(tries() == 4 && !w.says(offline::NOBODY) && !w.says("Try again"), "{:?}", w.said());
    }
}

/// In the first window there is, the list of cards is folded away, and the page said "Right-click a card in the pool" (B1853).
#[test]
fn with_the_list_folded_away_the_page_itself_says_that_there_are_no_cards() {
    for form in [desk, || Window::phone(PageId::Builder)] {
        let (mut w, asked) = with_no_cards(form());
        w.hands.app.builder.deck = neue_core::model::deck::Deck::default();
        w.hands.app.builder.prefs.pool_visible = false;
        w.settled();
        assert!(w.says("Fetching the cards"), "{:?}", w.said());
        in_vain(&mut w, &Missed::NotWhole);
        assert!(w.mentions("the cards did not come whole. It tries again by itself."), "{:?}", w.said());
        assert!(!w.says("Right-click a card in the pool, or drag it here"), "{:?}", w.said());
        w.click("pool:fetch-again");
        assert_eq!(asked.lock().expect("heard").len(), 1);
    }
}

/// What the server is asked does not grow: over a day with no network nobody is asked, and a slow one whose cards never come whole is asked
/// some thirty times, each later than the last.
#[test]
fn a_day_without_cards_asks_the_server_little() {
    let day = |takes: i64, missed: &Missed| {
        let (mut w, asked) = with_no_cards(desk());
        let end = w.hands.clock + 86_400_000;
        in_vain(&mut w, missed);
        while w.hands.clock < end {
            w.hands.clock += 60_000;
            w.hands.dispatch(Input::Tick);
            if w.hands.app.syncing {
                w.hands.clock += takes;
                in_vain(&mut w, missed);
            }
        }
        drop(w);
        Arc::into_inner(asked).map_or(0, |asked| asked.into_inner().expect("heard").len())
    };
    let (none, slow) = (day(1_000, &Missed::Nobody), day(300_000, &Missed::NotWhole));
    assert!((1_300..=1_440).contains(&none), "none of them reaches anybody: {none}");
    assert!((20..=30).contains(&slow), "{slow}");
}
