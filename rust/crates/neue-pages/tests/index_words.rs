//! The index and a phone's tabs, as someone who does not know the pages' names reads them (`docs/usability/first-deck.md`).

use neue_pages_common as common;

use common::window::Window;
use neue_pages::builder::Form;
use neue_pages::shell::PageId;

fn desk() -> Window {
    Window::over(Form::Desk, (1440, 900), 1.0, PageId::Builder)
}

/// The index out over the page says what each page is for, a practice hand among it, and none of it is cut; pinned beside
/// the page it says the names alone. A phone's More says the same words.
#[test]
fn the_index_says_what_each_page_is_for() {
    let mut window = desk();
    window.click("shell:place");
    for page in PageId::ALL.into_iter().filter(|page| page.numeral().is_some()) {
        window.is_set(&[("lq", page.does())]);
    }
    assert!(window.mentions("draw a practice hand"));
    window.key("escape");
    window.hands.app.update_settings(|s| s.rail_pinned = true);
    window.settled();
    assert!(window.says("Shootout") && !window.mentions("draw a practice hand"));
    let mut phone = Window::over(Form::Phone { tall: true }, (390, 780), 1.0, PageId::Builder);
    phone.tap("action:more");
    assert!(phone.mentions("draw a practice hand"), "{:?}", phone.said());
}

/// Lying down, a phone's pages are listed by their names.
#[test]
fn a_phone_lying_down_names_its_pages() {
    for size in [(780, 390), (800, 360)] {
        let window = Window::over(Form::Phone { tall: false }, size, 1.0, PageId::Builder);
        for page in ["builder", "decks", "siding", "format", "prep", "duel", "settings"] {
            let at = window.hands.page.press_at(&format!("shell:go:{page}")).unwrap_or_else(|| panic!("no {page}"));
            assert!(at[3] <= size.1 as f32 + 0.5 && at[3] - at[1] >= 41.5, "{page} at {size:?}: {at:?}");
        }
        assert!(window.says("Duel") && window.says("Settings"));
    }
    // On a smaller one they scroll, and one is cut at the foot.
    let window = Window::over(Form::Phone { tall: false }, (640, 320), 1.0, PageId::Builder);
    let shown = |page: &str| window.hands.page.press_at(&format!("shell:go:{page}"));
    let cut =
        ["prep", "duel", "settings"].into_iter().filter_map(shown).any(|r| r[3] - r[1] < 40.0 && r[3] - r[1] > 15.0);
    assert!(cut, "a name cut at the foot says that there are more");
}

/// Duel stands among a phone's tabs where Shootout stood (kai, 23 December 2026), and Shootout is in More with what it is
/// for. A page only More has lights no tab.
#[test]
fn duel_is_a_phone_s_tab_and_shootout_is_in_more() {
    let lit = |window: &Window| -> Vec<String> {
        let tabs = window.hands.page.presses().into_iter().filter(|(press, _)| press.name.starts_with("shell:go:"));
        tabs.filter(|(press, _)| press.caption.is_none()).map(|(press, _)| press.name.clone()).collect()
    };
    for (tall, size) in [(true, (390, 780)), (false, (780, 390))] {
        let mut phone = Window::over(Form::Phone { tall }, size, 1.0, PageId::Builder);
        assert_eq!(lit(&phone), ["shell:go:builder"]);
        assert!(!phone.has("shell:go:shootout"));
        let presses = phone.hands.page.presses();
        let (duel, _) = presses.iter().find(|(press, _)| press.name == "shell:go:duel").expect("its tab");
        assert_eq!(duel.label.as_deref(), Some("Duel"), "what a screen reader says");
        phone.tap("shell:go:duel");
        assert_eq!(phone.hands.shell.page(), PageId::Duel);
        assert_eq!(lit(&phone), ["shell:go:duel"]);
        assert!(phone.has("duel:test"), "the practice hand, one touch from the deck");
        phone.tap("action:more");
        let more = phone.menu();
        for page in [PageId::Shootout, PageId::Duel] {
            let row = format!("{} | {}", page.title(), page.does());
            assert!(more.contains(&row), "{row:?} is not in {more:#?}");
        }
        phone.go(PageId::Shootout);
        assert_eq!(phone.hands.shell.page(), PageId::Shootout);
        assert!(lit(&phone).is_empty(), "{:?}", lit(&phone));
    }
}

/// What a deck begins and ends with stands before the pages and the tools of a phone's More.
#[test]
fn a_phone_s_more_begins_with_the_deck() {
    let mut phone = Window::over(Form::Phone { tall: true }, (390, 780), 1.0, PageId::Builder);
    phone.tap("action:more");
    let more = phone.menu();
    let at = |words: &str| {
        more.iter().position(|row| row.starts_with(words)).unwrap_or_else(|| panic!("{words}: {more:#?}"))
    };
    assert!(at("New deck") < at("Import") && at("Import") < at("Export") && at("Export") < at("Search cards"));
    assert!(at("Search cards") < at("Present"));
}
