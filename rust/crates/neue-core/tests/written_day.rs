//! A day as people write it.

use neue_core::prep::written_day::{self, Written};

#[test]
fn a_day_is_read_as_people_write_it() {
    let day = |day: &str| Written::Day(day.into());
    for said in [
        "23 January 2027",
        "23 jan 2027",
        "January 23, 2027",
        "Jan 23rd 2027",
        "23rd of January 2027",
        "23/01/2027",
        "23.1.2027",
        "1/23/2027",
        " 23  January 2027 ",
    ] {
        assert_eq!(written_day::written(said), day("2027-01-23"), "{said}");
    }
    assert_eq!(written_day::written("4/4/2027"), day("2027-04-04"));
    assert_eq!(written_day::written("3/4/2027"), Written::Either);
    // Not one yet, as it is typed, and none at all.
    for said in [
        "",
        "23",
        "23 January",
        "23 January 202",
        "30 February 2027",
        "2027-01-23",
        "23 Ja 2027",
        "0/1/2027",
        "23 24 2027",
    ] {
        assert_eq!(written_day::written(said), Written::Nothing, "{said}");
    }
}
