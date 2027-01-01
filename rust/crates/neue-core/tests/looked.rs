//! What a deck is legal by where nobody has looked at the lists for a while (B1873).

use neue_core::deck::deck_rules::DeckRules;
use neue_core::deck::looked::Looked;

const JUNE: Option<&str> = Some("June 2026 Lists (TCG)");

fn rules(list: Option<&str>, on: &str, today: &str) -> DeckRules {
    DeckRules { looked: Looked::of(list, on, today), ..DeckRules::default() }
}

#[test]
fn a_list_looked_at_lately_is_the_list() {
    for today in ["2026-10-01", "2026-10-15", "2026-09-01"] {
        assert_eq!(rules(JUNE, "2026-10-01", today).legal(), "in TCG", "{today}");
    }
    assert_eq!(rules(JUNE, "", "2026-10-15").legal_short(None, false), "in TCG");
}

#[test]
fn one_not_looked_at_for_a_while_says_which_and_when() {
    let said = |list, today| rules(list, "2026-10-01", today).legal();
    assert_eq!(said(JUNE, "2026-10-16"), "by the list of June, last looked at on 1 October");
    assert_eq!(said(JUNE, "2027-01-01"), "by the list of June, last looked at on 1 October");
    assert_eq!(said(JUNE, "2028-01-01"), "by the list of June 2026, last looked at on 1 October 2026");
    let old = rules(Some("June 2025 Lists (TCG)"), "2026-10-01", "2026-12-01").legal();
    assert_eq!(old, "by the list of June 2025, last looked at on 1 October");
    let list = Looked::of(JUNE, "2026-10-01", "2027-01-01").expect("old");
    assert_eq!(list.words(), "the list of June, last looked at on 1 October");
    assert_eq!(said(None, "2027-01-01"), "by the list last looked at on 1 October");
    assert_eq!(rules(JUNE, "2026-10-01", "2027-01-01").legal_short(None, false), said(JUNE, "2027-01-01"));
    assert_eq!(rules(JUNE, "2026-10-01", "2027-01-01").legal_short(None, true), "as of 1 October");
}

#[test]
fn a_day_of_ones_own_and_genesys_say_what_they_said() {
    let old = || rules(JUNE, "2026-10-01", "2027-01-01");
    let day = DeckRules { as_of: Some("2026-10-17".into()), ..old() };
    assert_eq!(
        (day.legal(), day.legal_short(None, false)),
        ("in TCG on 17 Oct 2026".into(), "in TCG \u{b7} 17 Oct 2026".into())
    );
    let points = DeckRules { genesys_cap: Some(100), ..old() };
    assert_eq!(
        (points.legal(), points.legal_short(Some(80), false)),
        ("in Genesys, 100 points".into(), "in Genesys 80/100".into())
    );
}
