//! `core/cards/RegionCheck.kt`: a second opinion on where a card is printed.
//!
//! YGOPRODeck's `formats` are behind for some cards, so a card is not released in a region only when both sources
//! agree: the pool's `formats` lack the region, and Yugipedia knows the card and it is not in that region's category.
//! Where they disagree, or Yugipedia does not know the card, the region stays unconfirmed. The device's copy of the
//! two categories (`regions.json`) is R2's, with every stored shape.

use std::collections::HashSet;

use crate::ai::rules::yugipedia::{API, title};
use crate::kotlin;
use crate::model::card::Card;
use crate::search::text_matching::normalize;

/// `RegionNames.TCG_CATEGORY`.
pub const TCG_CATEGORY: &str = "TCG cards";

/// `RegionNames.OCG_CATEGORY`.
pub const OCG_CATEGORY: &str = "OCG cards";

/// `RegionDoc.FILE`: the categories' file under `<data>/banlists/`.
pub const FILE: &str = "regions.json";

/// `RegionDoc.WEEK_MS`: how long the categories are good for.
pub const WEEK_MS: i64 = 7 * 24 * 60 * 60 * 1000;

/// `RegionDoc.MAX_PAGES`: a category this long is cut short, never read for ever.
pub const MAX_PAGES: usize = 80;

/// `RegionNames.key`: a name as both sources are matched, Yugipedia's " (card)" dropped, then normalised.
#[must_use]
pub fn key(name: &str) -> String {
    let trimmed = kotlin::trim(name);
    normalize(trimmed.strip_suffix(" (card)").unwrap_or(trimmed))
}

/// `RegionNames.categoryUrl`: one page of a category's members (500), from `continue_from` when given.
#[must_use]
pub fn category_url(category: &str, continue_from: Option<&str>) -> String {
    let more = continue_from.map_or_else(String::new, |from| format!("&cmcontinue={}", title(from)));
    format!(
        "{API}?action=query&list=categorymembers&cmtitle=Category:{}&cmnamespace=0&cmlimit=500&cmprop=title&format=json{more}",
        title(category)
    )
}

/// `RegionNames`: the two categories, by key.
#[derive(Debug, Clone, Default)]
pub struct RegionNames {
    tcg: HashSet<String>,
    ocg: HashSet<String>,
}

impl RegionNames {
    /// The names in Yugipedia's "TCG cards" and "OCG cards".
    #[must_use]
    pub fn new(tcg: &[String], ocg: &[String]) -> Self {
        Self { tcg: tcg.iter().map(|n| key(n)).collect(), ocg: ocg.iter().map(|n| key(n)).collect() }
    }

    /// `isEmpty`: either category unread.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tcg.is_empty() || self.ocg.is_empty()
    }

    /// `confirm`: `card` with the regions both sources agree it was never printed in; none when that is no change.
    #[must_use]
    pub fn confirm(&self, card: &Card) -> Option<Card> {
        if card.formats.is_empty() || self.is_empty() {
            return None;
        }
        let k = key(&card.name);
        if !self.tcg.contains(&k) && !self.ocg.contains(&k) {
            return None;
        }
        let absent: Vec<&str> = [("TCG", &self.tcg), ("OCG", &self.ocg)]
            .into_iter()
            .filter(|(word, names)| !card.formats.iter().any(|f| f == word) && !names.contains(&k))
            .map(|(word, _)| word)
            .collect();
        let same = absent.len() == card.absent_from.len() && absent.iter().all(|a| card.absent_from.contains(*a));
        if absent.is_empty() || same {
            return None;
        }
        let mut out = card.clone();
        out.absent_from.extend(absent.into_iter().map(str::to_string));
        Some(out)
    }
}

/// `RegionDoc`: the two categories as kept on the device, and when they were read.
#[derive(Debug, Clone)]
pub struct RegionDoc {
    /// The shape's version, 1; a newer one is still read.
    pub version: i32,
    /// When it was read, epoch milliseconds.
    pub checked: i64,
    /// "TCG cards".
    pub tcg: Vec<String>,
    /// "OCG cards".
    pub ocg: Vec<String>,
}

impl Default for RegionDoc {
    fn default() -> Self {
        Self { version: 1, checked: 0, tcg: Vec::new(), ocg: Vec::new() }
    }
}

/// `RegionDoc.json`: unknown keys ignored, every default written.
const CODEC: crate::kotlinx::Config =
    crate::kotlinx::Config { ignore_unknown_keys: true, encode_defaults: true, ..crate::kotlinx::Config::DEFAULT };

/// `RegionDoc.decode`: the document in `regions.json`, or none for anything that is not one.
#[must_use]
pub fn decode(text: &str) -> Option<RegionDoc> {
    let stored: crate::stored::generated::RegionDoc = crate::kotlinx::decode(text, &CODEC).ok()?;
    Some(RegionDoc { version: stored.version, checked: stored.checked, tcg: stored.tcg, ocg: stored.ocg })
}

/// `RegionDoc.encode`.
///
/// # Errors
///
/// None in practice: the document holds no float.
pub fn encode(doc: &RegionDoc) -> Result<String, crate::kotlinx::Failure> {
    let stored = crate::stored::generated::RegionDoc {
        version: doc.version,
        checked: doc.checked,
        tcg: doc.tcg.clone(),
        ocg: doc.ocg.clone(),
    };
    crate::kotlinx::encode(&stored, &CODEC)
}

impl RegionDoc {
    /// `names`.
    #[must_use]
    pub fn names(&self) -> RegionNames {
        RegionNames::new(&self.tcg, &self.ocg)
    }

    /// `stale`: old enough to read again, a week, never read whole, or read in a time still to come, by a clock that was wrong
    /// (B577). The difference wraps as a `Long` does.
    #[must_use]
    pub fn stale(&self, now: i64) -> bool {
        let old = self.checked > now || now.wrapping_sub(self.checked) > WEEK_MS;
        self.tcg.is_empty() || self.ocg.is_empty() || old
    }
}
