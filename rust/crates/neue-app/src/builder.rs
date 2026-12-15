//! What the window's builder is drawn from: a made-up scene the studio also draws (`--scene <folder>`, the folder
//! `fixtures/ui/builder/` holds), or else the preview's own card pool and the deck it saved last, from its own folder
//! (`docs/rust/R3.md`, "The card pool"). The preview fetches no card pictures yet, so its own pool's faces are their
//! faint ground alone.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use neue_core::deck::deck_groups_codec::{self, StoredGroups};
use neue_core::model::deck::Deck;
use neue_pages::builder::{BuilderState, Preferences};
use neue_pages::faces::Faces;
use neue_pages::scene;
use neue_profile::DataRoot;

/// Where the builder's cards come from.
pub enum Source {
    /// A scene's folder: its pool, its deck and its pictures.
    Scene(String),
    /// The preview's own folder.
    Own,
}

/// The builder from `source`, or why a scene could not be read. The preview's own folder that cannot be used leaves an
/// empty builder, and says why.
pub fn load(source: &Source) -> Result<(BuilderState, Faces), String> {
    match source {
        Source::Scene(folder) => from_scene(Path::new(folder)),
        Source::Own => Ok(from_own().unwrap_or_else(|why| {
            eprintln!("Neue (Rust preview): the builder starts empty: {why}");
            (BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default(), &today()), Faces::new())
        })),
    }
}

/// The scene in `folder`, read as the studio's `--scene` reads it.
fn from_scene(folder: &Path) -> Result<(BuilderState, Faces), String> {
    let read = |name: &str| fs::read_to_string(folder.join(name)).map_err(|e| format!("{name}: {e}"));
    scene::builder(&read("pool.json")?, &read("deck.ydkx")?, "deck.ydkx", &today(), |passcode| {
        fs::read(folder.join(format!("art/{passcode}.png"))).ok()
    })
}

/// The preview's own pool, its settings and the deck it saved last (`StartingDeck`'s fallback), or an empty deck.
fn from_own() -> Result<(BuilderState, Faces), String> {
    let root = DataRoot::open().map_err(|why| format!("the preview's folder cannot be used: {why}"))?;
    let connection = neue_store::open(&root).map_err(|why| format!("the preview's database cannot be used: {why}"))?;
    let cards = neue_store::cards::all(&connection).map_err(|why| why.to_string())?;
    let decks = neue_store::decks::all(&connection).map_err(|why| why.to_string())?;
    let stored = neue_store::prefs::neue_ui(&connection).map_err(|why| why.to_string())?.value;
    let classic = neue_store::prefs::classic_ui(&connection).map_err(|why| why.to_string())?.value;
    let (deck, name, groups) = match decks.into_iter().next() {
        Some(stored) => {
            let groups = deck_groups_codec::read(stored.extended.as_ref());
            (stored.entry.deck, stored.entry.name, groups)
        }
        None => (Deck::default(), String::new(), StoredGroups::default()),
    };
    let mut state = BuilderState::new(cards, deck, &name, groups, &today());
    state.prefs = Preferences::of(&stored, classic.search_effects);
    // The format played is the classic row's (`UiPreferences`), as the Kotlin app still reads it.
    state.format = classic.format;
    Ok((state, Faces::new()))
}

/// Today by the system's clock, `yyyy-MM-dd`, in UTC: what the deck's legality is read on.
fn today() -> String {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let (year, month, day) = civil(i64::try_from(seconds / 86_400).unwrap_or(0));
    format!("{year:04}-{month:02}-{day:02}")
}

/// The calendar day `days` after 1 January 1970, in the proleptic Gregorian calendar.
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The preview's own pool again, after the pool's thread has brought it up to date.
pub fn reload_pool(state: &mut BuilderState) -> Result<(), String> {
    let (fresh, _) = from_own()?;
    state.cards = fresh.cards;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::civil;

    #[test]
    fn a_day_count_is_its_calendar_day() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(civil(20_802), (2026, 12, 15));
        assert_eq!(civil(-1), (1969, 12, 31));
    }
}
