//! `core/remote/YgoProDeckDecks.kt`'s asking: the last weeks' tournament lists, a page at a time a tier, by a fetch handed in.
//! The event view reads the field through it. Reading a page is `neue_core`'s `tournament_decks::parse`, which has a lane;
//! no lane may ask the network, so what is here is held by its own tests, and its Kotlin lines are pinned
//! (`neue-lanes/tests/webs_pins.rs`).

use neue_core::prep::prep_plan;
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
}

/// `YgoProDeckDecks.recent` for the last `days` as of now: results at tier `min_tier` and above in `format`, up to
/// `max_pages` pages a tier, by `page`, a tier's page or why it could not be read. One window for all tiers: a tier that
/// stopped at the cap still inside it cuts every tier to the same date.
pub fn recent(
    (min_tier, days, format, max_pages): (i32, i32, Option<DeckFormat>, i32),
    now: i64,
    mut page: impl FnMut(i32, i32) -> Result<Vec<TournamentDeck>, String>,
) -> RecentDecks {
    let today = now.div_euclid(DAY_MS);
    let age = |d: &TournamentDeck| age_of(d, today);
    let mut out: Vec<TournamentDeck> = Vec::new();
    let mut read = RecentDecks::default();
    let mut reached: Vec<i32> = Vec::new();
    for tier in min_tier.clamp(1, 4)..=4 {
        for p in 0..max_pages {
            let got = match page(tier, p) {
                Ok(got) => got,
                Err(why) => {
                    read.problems.push(format!("Tier {tier}, page {}: {why}", p + 1));
                    break;
                }
            };
            let inside: Vec<&TournamentDeck> = got.iter().filter(|d| (0..=days).contains(&age(d))).collect();
            let oldest = inside.iter().map(|d| age(d)).max();
            out.extend(inside.into_iter().filter(|d| format.is_none_or(|f| d.format == f)).cloned());
            // Newest first: past the window is the page's last list, by its event and its posting both, or most of the page.
            let past = got.iter().filter(|d| age(d) > days).count();
            let Some(last) = got.last() else { break };
            if past * 2 > got.len() || (age(last) > days && last.days_ago > days) {
                break;
            }
            if let Some(oldest) = oldest.filter(|_| p == max_pages - 1 && age(last) <= days) {
                read.unread.push(tier);
                reached.push(oldest);
            }
        }
    }
    read.window = reached.into_iter().min().map(|oldest| (oldest - 1).max(0));
    let mut seen: Vec<i32> = Vec::new();
    out.retain(|d| {
        let first = !seen.contains(&d.number);
        seen.push(d.number);
        first && read.window.is_none_or(|window| age(d) <= window)
    });
    read.decks = out;
    read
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
            deck: Deck { main: vec![CardId(1)], ..Deck::default() },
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
}
