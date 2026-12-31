//! `core/remote/YgoProDeckDecks.kt`'s asking: the last weeks' tournament lists, a page at a time a tier, by a fetch handed in.
//! The event view reads the field through it. Reading a page is `neue_core`'s `tournament_decks::parse`, which has a lane;
//! no lane may ask the network, so what is here is held by its own tests, and its Kotlin lines are pinned
//! (`neue-lanes/tests/webs_pins.rs`).

use std::collections::{BTreeMap, HashMap};

use neue_core::deck::legality;
use neue_core::prep::{dates, prep_plan};
use neue_core::remote::real_lists::{self, Sorted, Unreal};
use neue_core::remote::tournament_decks::{DAY_MS, DeckFormat, TournamentDeck};

/// The answers' address (`YgoProDeckDecks.base`).
const BASE: &str = "https://ygoprodeck.com/api/decks/getDecks.php";

/// `YgoProDeckDecks.PAGE`: lists a page holds.
const PAGE: i32 = 20;

/// `YgoProDeckDecks.page`'s address.
#[must_use]
pub fn page_url(tier: i32, page: i32) -> String {
    format!("{BASE}?tournament=tier-{tier}&offset={}", page * PAGE)
}

/// What [`recent`] read (`RecentDecks`): the lists, and each page that failed in words.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RecentDecks {
    /// `decks`.
    pub decks: Vec<TournamentDeck>,
    /// `problems`.
    pub problems: Vec<String>,
    /// `unread`: tiers whose last page read was still inside the window.
    pub unread: Vec<i32>,
    /// `window`: the days every tier was cut to because one of them stopped short; none when the whole window was read.
    pub window: Option<i32>,
    /// `reached`: how far back, in days before today, each tier of `unread` was read.
    pub reached: Vec<(i32, i32)>,
    /// `end`: how many days before today the window ends.
    pub end: i32,
    /// `asOf`: the day the window ends on, when it is a past one.
    pub as_of: Option<String>,
    /// `today`: the day the ages are counted from, since 1970; none for pages read by their numbers.
    pub today: Option<i64>,
    /// `ends`: tiers whose lists all came after the window, with how old the oldest is.
    pub ends: Vec<(i32, i32)>,
    /// How many of what was posted are no decks of an event, by why.
    pub left: BTreeMap<Unreal, usize>,
}

impl RecentDecks {
    /// With those of `lists` that are decks of an event, and how many are none.
    #[must_use]
    pub fn sorted(self, lists: Vec<TournamentDeck>) -> Self {
        let Sorted { kept: decks, left } = real_lists::sort(lists);
        Self { decks, left, ..self }
    }

    /// `covers(asked)`: the days the lists really cover.
    #[must_use]
    pub fn covers(&self, asked: i32) -> i32 {
        self.window.map_or(asked, |window| window - self.end)
    }

    /// `windowWords(asked)`: "last 12 days", or "45 days to 12 Mar 2025".
    #[must_use]
    pub fn window_words(&self, asked: i32) -> String {
        match (&self.as_of, self.covers(asked)) {
            (Some(day), 0) => format!("day of {}", legality::readable(day)),
            (Some(day), 1) => format!("1 day to {}", legality::readable(day)),
            (Some(day), n) => format!("{n} days to {}", legality::readable(day)),
            (None, 0) => "today".into(),
            (None, 1) => "last 1 day".into(),
            (None, n) => format!("last {n} days"),
        }
    }

    /// `dayAt(age)`.
    fn day_at(&self, age: i32) -> Option<String> {
        self.today.map(|today| dates::iso(today - i64::from(age)))
    }

    /// `earlier()`: the day that reads the part of a window that was cut.
    #[must_use]
    pub fn earlier(&self) -> Option<String> {
        self.day_at(self.window? + 1)
    }

    fn ago(&self, age: i32) -> String {
        self.day_at(age).map_or_else(|| format!("{age} days ago"), |day| legality::readable(&day))
    }

    /// `cutWords(asked, next)`: why the window is shorter than `asked`, and what reads further; nothing when all was read.
    #[must_use]
    pub fn cut_words(&self, asked: i32, next: &str) -> String {
        if self.unread.is_empty() {
            return String::new();
        }
        let tier = |(tier, age): &(i32, i32)| match (&self.as_of, age) {
            (Some(_), age) => format!("tier {tier} reached back only to {}", self.ago(*age)),
            (None, 0) => format!("tier {tier} reached back only to today"),
            (None, age) => format!("tier {tier} reached back only {age} days"),
        };
        let tiers = self.reached.iter().map(tier).collect::<Vec<_>>().join(", ");
        let wanted = match &self.as_of {
            Some(day) => format!("the {asked} days to {}", legality::readable(day)),
            None => format!("the last {asked}"),
        };
        format!(
            " Not every list in the window was read ({tiers} before the pages ran out), so every tier is cut to the same window \u{2014} the {}, not {wanted} asked for \u{2014} to compare like with like; {next}.",
            self.window_words(asked)
        )
    }

    /// `endsWords()`: the tiers whose lists do not reach back to the window; nothing when every one does.
    #[must_use]
    pub fn ends_words(&self) -> String {
        if self.ends.is_empty() {
            return String::new();
        }
        let tier = |(tier, age): &(i32, i32)| format!("tier {tier}'s to {}", self.ago(*age));
        let tiers = self.ends.iter().map(tier).collect::<Vec<_>>().join(", ");
        let those = if self.ends.len() == 1 { "that tier has" } else { "those tiers have" };
        format!(" YGOPRODeck's lists go back only so far ({tiers}), so {those} nothing in the window.")
    }
}

/// What is asked of [`recent`]: the lowest tier, the days, the format, and the pages a tier.
pub type Asking = (i32, i32, Option<DeckFormat>, i32);

/// `YgoProDeckDecks.recent` for the last `days` as of now: results at tier `min_tier` and above in `format`, up to
/// `max_pages` pages a tier, by `page`, a tier's page or why it could not be read. One window for all tiers: a tier that
/// stopped at the cap still inside it cuts every tier to the same date.
pub fn recent(
    asking: Asking,
    now: i64,
    page: impl FnMut(i32, i32) -> Result<Vec<TournamentDeck>, String>,
) -> RecentDecks {
    recent_as_of(asking, None, now, page)
}

/// `YgoProDeckDecks.recent` with `asOf`: the `days` up to and including that day, found by searching back for the page where
/// they end. `page` is asked for one twice, and is to keep what it got.
pub fn recent_as_of(
    (min_tier, days, format, max_pages): Asking,
    as_of: Option<&str>,
    now: i64,
    mut page: impl FnMut(i32, i32) -> Result<Vec<TournamentDeck>, String>,
) -> RecentDecks {
    let today = now.div_euclid(DAY_MS);
    let age = |d: &TournamentDeck| age_of(d, today);
    // `toInt()` cuts a `Long`; no day is that far off.
    let back = prep_plan::epoch_day(as_of).map(|day| i32::try_from((today - day).max(0)).unwrap_or(i32::MAX));
    let end = back.unwrap_or(0);
    let start = end + days;
    let mut out: Vec<TournamentDeck> = Vec::new();
    let mut read = RecentDecks {
        end,
        as_of: as_of.filter(|_| end > 0).map(String::from),
        today: Some(today),
        ..RecentDecks::default()
    };
    for tier in min_tier.clamp(1, 4)..=4 {
        let first = match if end == 0 { Start::At(0) } else { start_page(tier, end, &age, &mut page) } {
            Start::At(first) => first,
            Start::Ends(oldest) => {
                read.ends.extend(oldest.map(|oldest| (tier, oldest)));
                continue;
            }
            Start::Failed(why) => {
                read.problems.push(why);
                continue;
            }
        };
        // From the page before the one found, which may end with the window's first lists.
        for p in (first - 1).max(0)..first + max_pages {
            let got = match page(tier, p) {
                Ok(got) => got,
                Err(why) => {
                    read.problems.push(format!("Tier {tier}, page {}: {why}", p + 1));
                    break;
                }
            };
            let inside: Vec<&TournamentDeck> = got.iter().filter(|d| (end..=start).contains(&age(d))).collect();
            let oldest = inside.iter().map(|d| age(d)).max();
            out.extend(inside.into_iter().filter(|d| format.is_none_or(|f| d.format == f)).cloned());
            // Newest first: past the window is the page's last list, by its event and its posting both, or most of the page.
            let past = got.iter().filter(|d| age(d) > start).count();
            let Some(last) = got.last() else { break };
            if past * 2 > got.len() || (age(last) > start && last.days_ago > start) {
                break;
            }
            if let Some(oldest) = oldest.filter(|_| p == first + max_pages - 1 && age(last) <= start) {
                read.unread.push(tier);
                read.reached.push((tier, oldest));
            }
        }
    }
    read.window = read.reached.iter().map(|(_, oldest)| *oldest).min().map(|oldest| (oldest - 1).max(end));
    let mut seen: Vec<i32> = Vec::new();
    out.retain(|d| {
        let first = !seen.contains(&d.number);
        seen.push(d.number);
        first && read.window.is_none_or(|window| age(d) <= window)
    });
    read.sorted(out)
}

/// `YgoProDeckDecks.MAX_PROBES`: requests a tier may spend finding where a past window ends.
const MAX_PROBES: usize = 32;
/// `YgoProDeckDecks.MAX_PAGE`: the furthest page searched.
const MAX_PAGE: i32 = 2_500;

/// Where a tier's reading begins: the page, or how old its oldest list is when they end before the window does.
enum Start {
    At(i32),
    Ends(Option<i32>),
    Failed(String),
}

/// `startPage(tier, end, age)`: the first page of `tier` holding a list `end` days old or older. A gallop from a guess, how many
/// days the first page spans, then halving.
fn start_page(
    tier: i32,
    end: i32,
    age: &dyn Fn(&TournamentDeck) -> i32,
    page: &mut dyn FnMut(i32, i32) -> Result<Vec<TournamentDeck>, String>,
) -> Start {
    let mut seen: HashMap<i32, Vec<TournamentDeck>> = HashMap::new();
    let (mut probes, mut failure) = (0, None);
    let mut at = |p: i32| -> Result<Vec<TournamentDeck>, Start> {
        if let Some(got) = seen.get(&p) {
            return Ok(got.clone());
        }
        if probes < MAX_PROBES {
            probes += 1;
            match page(tier, p) {
                Ok(got) => {
                    seen.insert(p, got.clone());
                    return Ok(got);
                }
                Err(why) => failure = Some(why),
            }
        }
        let why = failure.as_ref().map_or_else(
            || format!("(still searching after {MAX_PROBES} requests)"),
            |why| format!("(page {}: {why})", p + 1),
        );
        Err(Start::Failed(format!(
            "Tier {tier}: could not find where {end} days ago begins in YGOPRODeck's lists {why}"
        )))
    };
    // Reached as the reading's end is: most of the page that old, or its last list by its event and its posting both.
    let reaches = |got: &[TournamentDeck]| {
        let Some(last) = got.last() else { return true };
        got.iter().filter(|d| age(d) >= end).count() * 2 > got.len() || (age(last) >= end && last.days_ago >= end)
    };
    let oldest = |got: &[TournamentDeck]| got.iter().map(age).max().unwrap_or(0);
    let mut searched = || -> Result<Start, Start> {
        let zero = at(0)?;
        if zero.is_empty() {
            return Ok(Start::Ends(None));
        }
        if reaches(&zero) {
            return Ok(Start::At(0));
        }
        let (mut low, mut low_age) = (0, oldest(&zero));
        let span = (low_age - zero.iter().map(age).min().unwrap_or(0)).max(1);
        let mut step = ((end - low_age) / span).clamp(1, MAX_PAGE);
        let mut high;
        loop {
            high = (low + step).min(MAX_PAGE);
            let got = at(high)?;
            if reaches(&got) {
                break;
            }
            (low, low_age) = (high, oldest(&got));
            if high == MAX_PAGE {
                return Ok(Start::Ends(Some(low_age)));
            }
            step *= 2;
        }
        while high - low > 1 {
            let middle = i32::midpoint(low, high);
            let got = at(middle)?;
            if reaches(&got) {
                high = middle;
            } else {
                (low, low_age) = (middle, oldest(&got));
            }
        }
        // A page past the last is empty: the tier's lists end before the window does.
        Ok(if at(high)?.is_empty() { Start::Ends(Some(low_age)) } else { Start::At(high) })
    };
    searched().unwrap_or_else(|failed| failed)
}

/// `RecentDecks.ageOf`: how many days before `today`, a day since 1970, the list's event was: its day when read, else the
/// site's age.
#[must_use]
pub fn age_of(deck: &TournamentDeck, today: i64) -> i32 {
    match prep_plan::epoch_day(deck.day.as_deref()) {
        // `toInt()` cuts a `Long`; no day is that far off.
        Some(day) => i32::try_from((today - day).max(0)).unwrap_or(i32::MAX),
        None => deck.days_ago,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::model::card::CardId;
    use neue_core::model::deck::Deck;

    const NOW: i64 = 20_000 * DAY_MS + 5;

    fn list(number: i32, days_ago: i32, format: DeckFormat) -> TournamentDeck {
        TournamentDeck {
            number,
            name: "A list".into(),
            event: "An event".into(),
            placement: "Top 8".into(),
            players: None,
            pilot: None,
            format,
            days_ago,
            tier: 2,
            deck: Deck { main: (1..=40).map(CardId).collect(), ..Deck::default() },
            url: String::new(),
            date: None,
            day: None,
        }
    }

    fn numbers(read: &RecentDecks) -> Vec<i32> {
        read.decks.iter().map(|d| d.number).collect()
    }

    #[test]
    fn a_tier_is_read_page_by_page_until_the_window_ends() {
        let mut asked = Vec::new();
        let read = recent((3, 10, Some(DeckFormat::Tcg), 4), NOW, |tier, page| {
            asked.push((tier, page));
            Ok(match (tier, page) {
                (3, 0) => vec![list(1, 1, DeckFormat::Tcg), list(2, 2, DeckFormat::Ocg), list(3, 9, DeckFormat::Tcg)],
                (3, 1) => vec![list(3, 9, DeckFormat::Tcg), list(4, 10, DeckFormat::Tcg), list(5, 11, DeckFormat::Tcg)],
                (4, 0) => vec![list(6, 30, DeckFormat::Tcg)],
                _ => Vec::new(),
            })
        });
        assert_eq!(asked, [(3, 0), (3, 1), (4, 0)]);
        assert_eq!((numbers(&read), read.window, read.problems.len()), (vec![1, 3, 4], None, 0), "each once");
    }

    #[test]
    fn a_tier_cut_short_cuts_every_tier_to_the_same_day() {
        let read = recent((3, 45, None, 1), NOW, |tier, _| {
            Ok(if tier == 3 {
                vec![list(1, 0, DeckFormat::Tcg), list(2, 5, DeckFormat::Tcg), list(3, 6, DeckFormat::Tcg)]
            } else {
                vec![list(4, 5, DeckFormat::Tcg), list(5, 6, DeckFormat::Tcg), list(6, 90, DeckFormat::Tcg)]
            })
        });
        assert_eq!((read.unread.as_slice(), read.window), ([3].as_slice(), Some(5)));
        assert_eq!(numbers(&read), [1, 2, 4], "the days before the capped tier's oldest");
    }

    #[test]
    fn a_page_that_fails_is_said_and_the_other_tiers_are_read() {
        let read = recent((0, 45, None, 2), NOW, |tier, page| match (tier, page) {
            (1, 1) => Err("it did not answer".into()),
            (_, 0) => Ok(vec![list(tier, 3, DeckFormat::Genesys)]),
            _ => Ok(Vec::new()),
        });
        assert_eq!(read.problems, ["Tier 1, page 2: it did not answer"]);
        assert_eq!(numbers(&read), [1, 2, 3, 4]);
        // A list's age is its event's day when that was read.
        let mut dated = list(1, 40, DeckFormat::Tcg);
        dated.day = Some("2024-10-01".into());
        assert_eq!(age_of(&dated, 20_000), 3);
        dated.day = Some("2025-10-01".into());
        assert_eq!(age_of(&dated, 20_000), 0, "never before today");
    }

    /// 4 October 2026, a day since 1970.
    const HERE: i64 = 20_730;

    /// `MetaTest.History`: a tier of three hundred pages of twenty, newest first, two event days a page; the other tiers have
    /// none. `late` is an old event posted late.
    fn history(late: Option<(i32, i32)>, tier: i32, page: i32) -> Vec<TournamentDeck> {
        if tier != 2 || page >= 300 {
            return Vec::new();
        }
        let posted = |age: i32| match age {
            ..7 => age,
            7..30 => age / 7 * 7,
            30..365 => age / 30 * 30,
            _ => age / 365 * 365,
        };
        let one = |i: i32| {
            let (n, age) = (page * PAGE + i, 2 * page + i / 10);
            let event = late.filter(|(number, _)| *number == n).map_or(age, |(_, age)| age);
            let day = Some(dates::iso(HERE - i64::from(event)));
            TournamentDeck { day, ..list(n, posted(age), DeckFormat::Tcg) }
        };
        (0..PAGE).map(one).collect()
    }

    /// What was read, and how many different pages of the second tier were asked for.
    fn read_back(
        asking: Asking,
        as_of: &str,
        late: Option<(i32, i32)>,
    ) -> (RecentDecks, std::collections::HashSet<i32>) {
        let mut asked = std::collections::HashSet::new();
        let read = recent_as_of(asking, Some(as_of), HERE * DAY_MS + DAY_MS / 2, |tier, page| {
            if tier == 2 {
                asked.insert(page);
            }
            Ok(history(late, tier, page))
        });
        (read, asked)
    }

    fn ages(read: &RecentDecks) -> Vec<i32> {
        let mut ages: Vec<i32> = read.decks.iter().map(|d| age_of(d, HERE)).collect();
        ages.sort_unstable();
        ages.dedup();
        ages
    }

    /// `aPastWindowIsFoundBySearchingNotByReadingEveryPage`.
    #[test]
    fn a_past_window_is_found_by_searching_not_by_reading_every_page() {
        assert_eq!(dates::iso(HERE), "2026-10-04");
        let (read, asked) = read_back((2, 30, None, 4), "2025-10-04", None);
        assert_eq!((read.end, read.as_of.as_deref()), (365, Some("2025-10-04")));
        assert!(asked.len() < 30, "{} requests", asked.len());
        assert_eq!(ages(&read), (365..=370).collect::<Vec<_>>());
        assert_eq!((read.decks.len(), read.unread.as_slice(), read.window), (60, [2].as_slice(), Some(370)));
        assert_eq!((read.covers(30), read.window_words(30).as_str()), (5, "5 days to 4 Oct 2025"));
        assert_eq!(read.earlier().as_deref(), Some("2025-09-28"), "the day before the part read begins");
        let said = read.cut_words(30, "x");
        assert!(said.contains("tier 2 reached back only to 28 Sep 2025"), "{said}");
        assert!(said.contains("the 5 days to 4 Oct 2025, not the 30 days to 4 Oct 2025 asked for"), "{said}");
        // Enough pages: the whole window, and an old event posted late inside it neither ends the reading nor counts.
        let stray = 190 * PAGE + 19;
        let (whole, _) = read_back((2, 30, None, 20), "2025-10-04", Some((stray, 900)));
        assert_eq!((whole.window, whole.unread.len(), whole.decks.len()), (None, 0, 31 * 10 - 1));
        assert_eq!(whole.window_words(30), "30 days to 4 Oct 2025");
        assert!(!numbers(&whole).contains(&stray));
        assert_eq!((whole.cut_words(30, "x"), whole.ends_words()), (String::new(), String::new()));
    }

    /// `aDayBeforeTheSiteListsAnythingIsSaidAsSuch`.
    #[test]
    fn a_day_before_the_site_lists_anything_is_said_as_such() {
        let (read, asked) = read_back((2, 30, None, 4), "2020-01-01", None);
        assert!(read.decks.is_empty() && read.problems.is_empty(), "{:?}", read.problems);
        assert_eq!(read.ends, [(2, 599)]);
        assert!(asked.len() <= MAX_PROBES, "{} requests", asked.len());
        let oldest = legality::readable(&dates::iso(HERE - 599));
        assert!(read.ends_words().contains(&format!("tier 2's to {oldest}")), "{}", read.ends_words());
        assert!(read.ends_words().contains("that tier has nothing in the window"));
        let (now, _) = read_back((2, 3, None, 4), "2026-10-04", None);
        assert_eq!((now.as_of.as_deref(), now.window_words(3).as_str()), (None, "last 3 days"));
        assert_eq!(ages(&now), [0, 1, 2, 3]);
    }

    #[test]
    fn a_page_that_fails_while_the_day_is_looked_for_is_said() {
        let read = recent_as_of((4, 30, None, 4), Some("2025-10-04"), HERE * DAY_MS, |_, page| {
            if page == 0 {
                Ok(vec![list(1, 1, DeckFormat::Tcg), list(2, 5, DeckFormat::Tcg)])
            } else {
                Err("no".into())
            }
        });
        assert_eq!(
            read.problems,
            ["Tier 4: could not find where 365 days ago begins in YGOPRODeck's lists (page 91: no)"]
        );
        // One page's lists are all there are, and all newer than the window.
        let ended = recent_as_of((4, 30, None, 4), Some("2025-10-04"), HERE * DAY_MS, |_, page| {
            Ok(if page == 0 { vec![list(1, 1, DeckFormat::Tcg), list(2, 5, DeckFormat::Tcg)] } else { Vec::new() })
        });
        assert_eq!((ended.ends, ended.problems.len()), (vec![(4, 5)], 0));
    }
}
