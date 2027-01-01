//! What no kept answer held of the ban lists by date: how a wiki's page of one is read, and whose card a name on it is. Each was a small
//! mistake planted in the code that every lane let through (`tools/mistakes`, 1 January 2027). Every card is made up.

use neue_core::cards::banlist_store::{self, members, pages_answer};
use neue_core::cards::banlists::{self, BanlistHistory, LimitationList, Lookup, Reached, date, from_title};
use neue_core::cards::region_check::{RegionDoc, RegionNames};
use neue_core::cards::{banlist_words, region_check};
use neue_core::model::card::BanStatus::{self, Forbidden, Limited, SemiLimited, Unlimited};
use neue_core::model::card::{Card, CardId, Format};

const TITLE: &str = "April 2025 Lists (TCG)";

fn list(title: &str, start: &str, names: &[(&str, BanStatus)]) -> LimitationList {
    let names = names.iter().map(|(name, status)| ((*name).to_string(), *status)).collect();
    LimitationList::new(Format::Tcg, title, start, None, names)
}

/// The list a page with these lines is read as.
fn read(lines: &str) -> LimitationList {
    banlists::parse(TITLE, &format!("{{{{Limitation list\n{lines}\n}}}}"), None).expect("a list")
}

fn names(list: &LimitationList) -> Vec<(&str, BanStatus)> {
    list.statuses().iter().map(|(name, status)| (name.as_str(), *status)).collect()
}

/// A name's first place on the page is its status; a list made of pairs takes the last, and keeps the place.
#[test]
fn a_card_named_twice_stands_once() {
    let page = read("| forbidden =\nMade-up Dragon\n| limited =\nMade-up Dragon\nMade-up Lamp");
    assert_eq!(names(&page), [("Made-up Dragon", Forbidden), ("Made-up Lamp", Limited)]);
    let made = list(
        "A",
        "2025-01-01",
        &[("Made-up Dragon", Forbidden), ("Made-up Lamp", Limited), ("Made-up Dragon", Limited)],
    );
    assert_eq!(names(&made), [("Made-up Dragon", Limited), ("Made-up Lamp", Limited)]);
}

/// A line is a field when its name could be one, and it stands on one line; else it is a card's.
#[test]
fn what_is_no_field_does_not_end_the_section() {
    for line in ["| a.b = c", "| x\u{2028}y = z", "| made up = Dragon\u{85}x", "| made up = Dragon\u{2029}x"] {
        let page = read(&format!("| limited =\n{line}\nMade-up Lamp"));
        assert_eq!(page.status_of("Made-up Lamp"), Limited, "{line:?}");
    }
    assert!(!read("| limited =\nMade-up Ox\n| note = x\nMade-up Lamp").names("Made-up Lamp"));
}

/// What a wiki writes round a name is left off, and nothing of the name.
#[test]
fn a_name_is_read_off_its_line() {
    let of =
        |line: &str| names(&read(&format!("| limited =\n{line}"))).first().map_or("", |(name, _)| name).to_string();
    for line in [
        "* Made-up Dragon",
        "<b></b> * Made-up Dragon",
        "[[Made-up Dragon|]]",
        "{{}}Made-up Dragon",
        "[[]]Made-up Dragon",
    ] {
        assert_eq!(of(line), "Made-up Dragon", "{line}");
    }
    for line in ["{{a}Made-up Dragon", "[Made-up]] Dragon", "}Made-up Dragon"] {
        assert_eq!(of(line), line);
    }
}

/// The list's own words open it, with any space between, and no longer word does.
#[test]
fn the_list_is_found_by_its_whole_name() {
    let opens =
        |with: &str| banlists::parse(TITLE, &format!("{with}\n| limited =\nMade-up Lamp\n}}}}"), None).is_some();
    for space in ["", " ", "\t", "\n", "\r", "\u{b}", "\u{c}"] {
        assert!(opens(&format!("{{{{{space}Limitation list")), "{space:?}");
    }
    assert!(!opens("{{Limitation list_old") && !opens("{{Limitation lists") && !opens("{{Limitation list2"));
}

/// A page that does not say whose it is goes by its title's whole brackets.
#[test]
fn a_list_goes_by_its_titles_region() {
    let of = |title| {
        banlists::parse(title, "{{Limitation list\n| start = 2025-04-07\n| limited =\nMade-up Lamp", Some(Format::Tcg))
    };
    assert_eq!(of("Lists (TCG and more) (OCG)").map(|l| l.region), Some(Format::Ocg));
    assert_eq!(of("Lists (OCG and more)").map(|l| l.region), Some(Format::Tcg), "the category's");
}

/// A date is one there could be.
#[test]
fn a_date_is_a_day_of_a_year() {
    let same = |v: &str, day: &str| assert_eq!(date(v).as_deref(), Some(day), "{v}");
    same("2025-1-7", "2025-01-07");
    same("May 1990", "1990-05-01");
    same("May 31, 2000", "2000-05-31");
    // No day of a month: read as the month alone.
    same("May 32, 2000", "2000-05-01");
    for wrong in
        ["2025-00-10", "2025-10-00", "2025-13-01", "2025-04-07-08", "925-4-5", "2025-004-07", "2025-04-007", "May 1989"]
    {
        assert_eq!(date(wrong), None, "{wrong}");
    }
}

/// A title says its month when it is written as a list's is, wherever in it that stands.
#[test]
fn a_title_says_its_month() {
    for (title, day) in [
        ("April 2025 Lists (TCG)", Some("2025-04-01")),
        ("25 2025 Lists, May 2026 Lists", Some("2026-05-01")),
        ("April 20x5 Lists, May 2026 Lists", Some("2026-05-01")),
        ("April2025 Lists", None),
        ("April 2025 List", None),
        ("April 2025Lists", None),
    ] {
        assert_eq!(from_title(title).as_deref(), day, "{title}");
    }
}

/// A list whose gap is filled is the same list: what came before and after it, and what was inferred of it already.
#[test]
fn a_filled_list_is_still_itself() {
    let gone = [("Made-up Dragon", Limited)];
    let mut middle = list("B", "2025-02-01", &[("Made-up Lamp", Forbidden)]);
    middle.prev = Some("A".into());
    middle.next = Some("C".into());
    middle.inferred = vec!["Made-up Ox".into(), "Made-up Dragon".into()];
    let all = [list("A", "2025-01-01", &gone), middle, list("C", "2025-03-01", &gone)];
    let history = BanlistHistory::new(Format::Tcg, &all);
    let filled = &history.lists()[1];
    assert_eq!(filled.status_of("Made-up Dragon"), Limited);
    assert_eq!((filled.prev.as_deref(), filled.next.as_deref()), (Some("A"), Some("C")));
    assert_eq!(filled.inferred, ["Made-up Ox", "Made-up Dragon"]);
}

/// Of two titles that differ in their capitals alone the older is named.
#[test]
fn a_title_is_found_in_any_case() {
    let history =
        BanlistHistory::new(Format::Tcg, &[list("LISTS", "2025-02-01", &[]), list("Lists", "2025-01-01", &[])]);
    assert_eq!(history.named(" lists ").map(|l| l.start.as_str()), Some("2025-01-01"));
}

/// A card a list writes another way than the pool does is found through the pool, under each of its numbers, and the first of its names
/// on the list is its status. Without the pool nobody knows it.
#[test]
fn a_card_is_found_by_another_of_its_names() {
    let card = Card { id: CardId(900_000_001), name: "Made-up Dragon".into(), ..Card::default() };
    let other = Card { id: CardId(900_000_002), name: "Made-up Ox".into(), ..Card::default() };
    let reached = |name: &str| match name {
        "Old Dragon" | "Older Dragon" => Some(&card),
        _ => None,
    };
    let lookup: &Lookup<'_> = &reached;
    let first = [("Nobody's", Forbidden), ("Old Dragon", Limited), ("Older Dragon", SemiLimited)];
    let history = BanlistHistory::new(
        Format::Tcg,
        &[list("A", "2025-01-01", &first), list("B", "2025-02-01", &[("Made-up Dragon", Forbidden)])],
    );
    let on = |card: &Card, day: &str, lookup| history.status_of_card(card, day, lookup);
    assert_eq!(on(&card, "2025-01-15", Some(lookup)), Some(Limited));
    assert_eq!(on(&card, "2025-01-15", None), Some(Unlimited));
    assert_eq!(on(&card, "2025-02-15", Some(lookup)), Some(Forbidden), "by its own name");
    assert_eq!(on(&other, "2025-01-15", Some(lookup)), Some(Unlimited));
    let kept = Reached::default();
    for _ in 0..2 {
        let spells = history.history_of_card(&card, Some((lookup, &kept)));
        assert_eq!(spells.iter().map(|s| s.status).collect::<Vec<_>>(), [Limited, Forbidden]);
    }
    assert!(history.history_of_card(&other, Some((lookup, &kept))).is_empty());
    // Another printing of the card is the card.
    let printed = Card { alternate_ids: vec![CardId(900_000_009)], ..card.clone() };
    let reached = |name: &str| (name == "Old Dragon").then_some(&printed);
    let printing = Card { id: CardId(900_000_009), name: "Made-up Drake".into(), ..Card::default() };
    assert_eq!(history.status_of_card(&printing, "2025-01-15", Some(&reached)), Some(Limited));
}

/// Thirty names nobody knows are named, and of the thirty-first it is said that there is one more.
#[test]
fn thirty_names_are_all_named() {
    let said = |n: usize| banlist_words::body(&list("A", "2025-01-01", &[]), &vec!["Nobody's".to_string(); n]);
    assert!(said(30).ends_with("Nobody's"), "{}", said(30));
    assert!(said(31).ends_with(", and 1 more"), "{}", said(31));
}

/// An error is no answer, whatever stands beside it; a list's page says so; and a page is its first revision.
#[test]
fn an_answer_is_read_for_what_it_says() {
    let of = |rest: &str| {
        format!(
            "{{{rest}\"query\":{{\"categorymembers\":[{{\"ns\":0,\"title\":\"Listless\"}},{{\"ns\":0,\"title\":\"{TITLE}\"}}]}}}}"
        )
    };
    assert_eq!(members(&of("")).map(|m| m.titles), Some(vec![TITLE.to_string()]));
    assert!(members(&of("\"error\":{},")).is_none());
    let two = "{\"query\":{\"pages\":[{\"title\":\"A\",\"revisions\":[{\"*\":\"new\"},{\"*\":\"old\"}]}]}}";
    assert_eq!(pages_answer(two), Some(vec![("A".to_string(), Some("new".to_string()))]));
}

/// The two categories are read again while either is empty; and a card is absent only where both sources say so.
#[test]
fn a_region_is_known_by_both_sources() {
    let some = || vec!["Made-up Dragon".to_string()];
    let doc = |tcg: Vec<String>, ocg: Vec<String>| RegionDoc { checked: 1, tcg, ocg, ..RegionDoc::default() };
    assert!(!doc(some(), some()).stale(2));
    assert!(doc(vec![], some()).stale(2) && doc(some(), vec![]).stale(2));
    assert_eq!(
        region_check::encode(&RegionDoc::default()).expect("written"),
        "{\"version\":1,\"checked\":0,\"tcg\":[],\"ocg\":[]}"
    );
    let names = RegionNames::new(&some(), &["Made-up Ox".to_string()]);
    let card = |formats: &[&str], absent: &[&str]| Card {
        name: "Made-up Dragon".into(),
        formats: formats.iter().map(ToString::to_string).collect(),
        absent_from: absent.iter().map(ToString::to_string).collect(),
        ..Card::default()
    };
    let absent = |card: &Card| names.confirm(card).map(|c| c.absent_from.into_iter().collect::<Vec<_>>());
    assert_eq!(absent(&card(&["TCG"], &[])), Some(vec!["OCG".to_string()]));
    assert_eq!(absent(&card(&["TCG", "GOAT"], &[])), Some(vec!["OCG".to_string()]));
    assert_eq!(absent(&card(&["TCG", "OCG"], &[])), None, "the pool says it was printed there");
    assert_eq!(absent(&card(&["OCG", "GOAT"], &[])), None, "and here the wiki names it");
    assert_eq!(absent(&card(&["TCG"], &["OCG"])), None, "known already");
    assert_eq!(absent(&card(&["TCG"], &["Rush"])), Some(vec!["OCG".to_string(), "Rush".to_string()]));
}

/// A list kept twice under a title is the later one's, as it was written last.
#[test]
fn a_list_kept_is_read_again_when_its_time_is_come() {
    let mut ended = list(TITLE, "2025-04-07", &[("Made-up Lamp", Limited)]);
    ended.end = Some("2025-09-14".into());
    let doc = banlist_store::BanlistDoc { lists: vec![list(TITLE, "2025-04-07", &[]), ended], ..Default::default() };
    assert!(banlist_store::pages(Some(&doc), &[TITLE.to_string()], "2026-01-01", 2_000_000_000_000).is_empty());
}
