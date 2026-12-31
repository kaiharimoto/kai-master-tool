//! Which cards' pictures are asked for again (B1580). A picture that is here is kept and not fetched again, as `YGOPRODeck` asks; but
//! a card is in its list before it is printed in English, with a Japanese picture, and the English one is put in that one's place
//! under the same address. So a picture kept before a card's English release, or soon after, is asked about once a week until the
//! English one has had its time to come.
//!
//! The rule is here, with what is remembered of each asking; [`crate::art_library`] asks, in its own time and at its own pace.
//!
//! **The numbers.** The English picture is put up as a set's cards are shown, in the weeks before it is out: [`BEFORE`] is four of them.
//! Their server may go on answering with one that was replaced for 31 days ([`STALE`], what its `Cache-Control` says), and whoever puts
//! the pictures up takes days or weeks: [`SETTLES`] is sixty days after the release. The first look after that is the last one, whatever
//! it finds, so a picture that never changes is asked about some thirteen times and then never again; one kept later than that,
//! never at all. A look at what has not changed sends no picture.

use std::collections::BTreeMap;

use neue_core::kotlin;
use neue_core::model::card::Card;
use neue_core::prep::prep_plan::epoch_day;
use serde_json::{Value, json};

use crate::library::civil;

const DAY: i64 = 24 * 60 * 60 * 1000;
/// Between two looks at one picture.
pub const WEEK: i64 = 7 * DAY;
/// How long before its English release a card's picture is first looked at.
pub const BEFORE: i64 = 28 * DAY;
/// How long after it the picture has had its time: the first look from then on is the last.
pub const SETTLES: i64 = 60 * DAY;
/// How long their server may answer with a picture that was replaced (`max-age=2678400`).
pub const STALE: i64 = 31 * DAY;

/// Whether a picture is to be asked about again `now`, its card first out in English on `released` (`yyyy-MM-dd`): it was kept at
/// `saved`, and last asked about at `looked`.
#[must_use]
pub fn due(released: Option<&str>, saved: i64, looked: Option<i64>, now: i64) -> bool {
    // Nobody knows of an English one that is to come.
    let Some(out) = epoch_day(released).map(|day| day.saturating_mul(DAY)) else { return false };
    let last = looked.map_or(saved, |looked| looked.max(saved));
    // A clock that was ahead is no reason to wait for it to come round.
    let lately = (now - last).abs() < WEEK;
    now >= out.saturating_sub(BEFORE) && last < out.saturating_add(SETTLES) && !lately
}

/// The word a server is asked with for what it changed since `at`, in milliseconds (`If-Modified-Since`).
#[must_use]
pub fn http_date(at: i64) -> String {
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let seconds = at.max(0).div_euclid(1000);
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let (year, month, day) = civil(days);
    let named = |all: &[&'static str], at: i64| usize::try_from(at).ok().and_then(|at| all.get(at).copied());
    let (weekday, month) = (named(&DAYS, days % 7), named(&MONTHS, month - 1));
    let (hour, minute, second) = (rest / 3600, rest / 60 % 60, rest % 60);
    format!(
        "{}, {day:02} {} {year:04} {hour:02}:{minute:02}:{second:02} GMT",
        weekday.unwrap_or_default(),
        month.unwrap_or_default()
    )
}

/// What is remembered of the pictures that were asked about, by the file each is: a file of its own beside the originals, this
/// device's alone. One that does not read is begun again: that costs a round of looks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Looked {
    /// By the picture's file, below the app's folder.
    pub pictures: BTreeMap<String, Look>,
}

/// When a picture was last asked about, and when the server says that it changed the one that is here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Look {
    /// When, in milliseconds.
    pub at: i64,
    /// Its own word for when; empty where it gave none.
    pub changed: String,
}

impl Looked {
    /// What `text` holds.
    #[must_use]
    pub fn read(text: &str) -> Self {
        let all: Value = serde_json::from_str(text).unwrap_or_default();
        let look = |of: &Value| {
            let changed = of["changed"].as_str().unwrap_or_default().to_string();
            Some(Look { at: of["at"].as_i64()?, changed })
        };
        let each = all["pictures"].as_object().into_iter().flatten();
        Looked { pictures: each.filter_map(|(file, of)| Some((file.clone(), look(of)?))).collect() }
    }

    /// Its text.
    #[must_use]
    pub fn write(&self) -> String {
        let look = |(file, look): (&String, &Look)| (file.clone(), json!({ "at": look.at, "changed": look.changed }));
        json!({ "pictures": self.pictures.iter().map(look).collect::<serde_json::Map<_, _>>() }).to_string()
    }

    /// When `file`, kept at `saved`, was last asked about.
    #[must_use]
    pub fn at(&self, file: &str) -> Option<i64> {
        self.pictures.get(file).map(|look| look.at)
    }

    /// The word to ask with for what is newer than `file`, kept at `saved`: the server's own, where it is still of that picture.
    /// Of one nobody asked about, a while before it was kept: it may have been an old one already when it came.
    #[must_use]
    pub fn since(&self, file: &str, saved: i64) -> String {
        let own = self.pictures.get(file).filter(|look| saved <= look.at && !kotlin::is_blank(&look.changed));
        own.map_or_else(|| http_date(saved.saturating_sub(STALE)), |look| look.changed.clone())
    }

    /// `file` was asked about at `at`; `changed`, where the server said when it changed what is here now.
    pub fn looks(&mut self, file: &str, at: i64, changed: Option<String>) {
        let look = self.pictures.entry(file.to_string()).or_default();
        look.at = at;
        if let Some(changed) = changed.filter(|word| word.len() <= 64 && word.is_ascii()) {
            look.changed = changed;
        }
    }
}

/// The artworks of `card` an English release may change, each with its two addresses: its own, and those beside it.
pub(crate) fn pictures(card: &Card) -> Vec<Card> {
    use neue_core::model::card_art;
    card_art::arts(card).into_iter().map(|id| card_art::show(card, Some(id))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUT: &str = "2026-06-05";

    fn day(iso: &str) -> i64 {
        epoch_day(Some(iso)).expect("a day") * DAY
    }

    #[test]
    fn a_picture_kept_before_the_english_release_is_asked_about_weekly_until_it_has_had_its_time() {
        let out = day(OUT);
        let due = |saved: i64, looked: Option<i64>, now: i64| due(Some(OUT), saved, looked, now);
        let saved = day("2026-01-10");
        // Not while the day is far off, then from four weeks before it.
        assert!(!due(saved, None, out - BEFORE - 1) && due(saved, None, out - BEFORE));
        // Once a week, from the last look or from when it was kept.
        let looked = out - 10 * DAY;
        assert!(!due(saved, Some(looked), looked + WEEK - 1) && due(saved, Some(looked), looked + WEEK));
        assert!(!due(looked, None, looked + WEEK - 1) && due(looked, None, looked + WEEK));
        // One replaced since it was asked about is as new as that.
        assert!(!due(looked + DAY, Some(looked), looked + WEEK));
        // The first look after its time is the last, however late it comes.
        let settled = out + SETTLES;
        assert!(due(saved, Some(settled - 1), settled + WEEK) && !due(saved, Some(settled), settled + 9 * WEEK));
        assert!(due(saved, None, out + 700 * DAY), "kept before and never asked about: once");
        assert!(!due(settled, None, settled + 9 * WEEK), "kept well after: never");
    }

    /// Not the whole pool: of ten thousand cards, eighteen out each week up to eight weeks from now, whose pictures were all kept on one day.
    #[test]
    fn of_a_whole_library_a_few_in_a_hundred_are_asked_about() {
        let now = day("2026-12-31");
        let out: Vec<String> = (0..10_000).map(|n| neue_core::prep::dates::iso(now / DAY + 56 - n / 18 * 7)).collect();
        let count = |saved: i64, looked: Option<i64>, now: i64| {
            out.iter().filter(|out| due(Some(out), saved, looked, now)).count()
        };
        let first = [30, 100, 365].map(|days| count(now - days * DAY, None, now));
        assert_eq!(first, [306, 486, 1_170], "kept a month, a hundred days and a year ago");
        // From then on, only those near their release.
        assert_eq!([365, 30].map(|days| count(now - days * DAY, Some(now - WEEK), now)), [252, 252]);
    }

    #[test]
    fn a_card_with_no_english_day_is_left_alone_and_a_wrong_clock_waits_for_nobody() {
        for none in [None, Some(""), Some("soon"), Some("2026-13-40")] {
            assert!(!due(none, 0, None, day(OUT)), "{none:?}");
        }
        let now = day(OUT);
        assert!(due(Some(OUT), 0, Some(now + 30 * DAY), now), "looked at in a month that has not come");
        assert!(!due(Some(OUT), 0, Some(now + DAY), now));
    }

    #[test]
    fn a_day_is_said_as_servers_say_it() {
        assert_eq!(http_date(0), "Thu, 01 Jan 1970 00:00:00 GMT");
        assert_eq!(http_date(784_111_777_000), "Sun, 06 Nov 1994 08:49:37 GMT");
        assert_eq!(http_date(-5), "Thu, 01 Jan 1970 00:00:00 GMT");
    }

    #[test]
    fn a_picture_is_asked_for_since_the_servers_own_word_of_it() {
        let (mut looked, file, word) =
            (Looked::default(), "pictures/cards_small/1.jpg", "Fri, 02 Jan 2026 00:00:00 GMT");
        let saved = day("2026-03-01");
        assert_eq!((looked.at(file), looked.since(file, saved)), (None, http_date(saved - STALE)));
        looked.looks(file, saved + DAY, Some(word.into()));
        assert_eq!((looked.at(file), looked.since(file, saved)), (Some(saved + DAY), word.to_string()));
        // Not changed: when it was looked at moves, and the word stays.
        looked.looks(file, saved + 2 * DAY, None);
        assert_eq!((looked.at(file), looked.since(file, saved)), (Some(saved + 2 * DAY), word.to_string()));
        // Fetched anew by the way since: the word is of another picture.
        assert_eq!(looked.since(file, saved + 3 * DAY), http_date(saved + 3 * DAY - STALE));
        assert_eq!(Looked::read(&looked.write()), looked);
        assert_eq!(Looked::read("[not it"), Looked::default());
        looked.looks(file, saved + 4 * DAY, Some("x".repeat(65)));
        assert_eq!(looked.pictures[file].changed, word, "no word of a server's is kept that is no date");
    }
}
