//! `core/ai/swarm/SwarmPaths.kt`: where Heavy Swarm keeps its files inside Ai's folder, `swarm/<campaign>/…`: this desk's own,
//! never synced, since no synced file is an authority for a decision. A backup carries a campaign's record by name.
//!
//! Parity lane: `swarm-campaign`.

use crate::ai::memory::ai_memory::safe_id;
use crate::ai::swarm::day_stop;

/// `SwarmPaths.ROOT`.
pub const ROOT: &str = "swarm";
/// `SwarmPaths.BACKED_UP`: a campaign's record, never its drafts; and which chapters of a deck's guide the study wrote.
pub const BACKED_UP: &[&str] = &["campaign.json", "log.jsonl", "journal.jsonl", "gates.jsonl", TAUGHT];
/// The chapters the study wrote into a deck's guide ([`taught`]).
const TAUGHT: &str = "taught.json";

/// `SwarmPaths.dir(campaign)`.
#[must_use]
pub fn dir(campaign: &str) -> String {
    format!("{ROOT}/{}", safe_id(campaign))
}

/// `SwarmPaths.campaign(campaign)`.
#[must_use]
pub fn campaign(campaign: &str) -> String {
    dir(campaign) + "/campaign.json"
}

/// `SwarmPaths.log(campaign)`.
#[must_use]
pub fn log(campaign: &str) -> String {
    dir(campaign) + "/log.jsonl"
}

/// `SwarmPaths.journal(campaign)`.
#[must_use]
pub fn journal(campaign: &str) -> String {
    dir(campaign) + "/journal.jsonl"
}

/// `SwarmPaths.gates(campaign)`.
#[must_use]
pub fn gates(campaign: &str) -> String {
    dir(campaign) + "/gates.jsonl"
}

/// `SwarmPaths.deckGates(deck)`: a deck's gate ledger, one whatever campaign asks.
#[must_use]
pub fn deck_gates(deck: &str) -> String {
    format!("{ROOT}/gates-{}/gates.jsonl", safe_id(deck))
}

/// The chapters the study wrote into a deck's guide, one list whatever campaign wrote them: this desk's own, and gone with the deck.
#[must_use]
pub fn taught(deck: &str) -> String {
    format!("{ROOT}/gates-{}/{TAUGHT}", safe_id(deck))
}

/// `SwarmPaths.drafts(campaign)`.
#[must_use]
pub fn drafts(campaign: &str) -> String {
    dir(campaign) + "/drafts"
}

/// `SwarmPaths.draft(campaign, id)`.
#[must_use]
pub fn draft(campaign: &str, id: &str) -> String {
    format!("{}/{}.json", drafts(campaign), safe_id(id))
}

/// A file of a campaign's folder: the campaign, and the file's name.
fn in_campaign(rel: &str) -> Option<(&str, &str)> {
    let parts: Vec<&str> = rel.split('/').collect();
    match parts[..] {
        [ROOT, campaign, file] if !campaign.is_empty() => Some((campaign, file)),
        _ => None,
    }
}

/// `SwarmPaths.campaignOfLog(rel)`: the campaign whose log `rel` is.
#[must_use]
pub fn campaign_of_log(rel: &str) -> Option<&str> {
    in_campaign(rel).filter(|(_, file)| *file == "log.jsonl").map(|(campaign, _)| campaign)
}

/// `SwarmPaths.backedUp(rel)`: whether a backup carries it.
#[must_use]
pub fn backed_up(rel: &str) -> bool {
    // The amount a day at which it stops is Rust's own: without it a campaign that was brought back would spend past it.
    in_campaign(rel).is_some_and(|(_, file)| BACKED_UP.contains(&file) || file == day_stop::FILE)
}
