//! `OperatorDesk`: what the operator's server reads of the app. [`crate::center::Center`] is the app's; a test gives its own.

use std::sync::Arc;

use neue_core::ai::crew::crew_fold::CrewSnapshot;
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::crew::unwatched::Unwatched;
use neue_core::ai::swarm::campaign::Campaign;
use neue_core::ai::swarm::keep::keep_journal::JournalOutcome;
use neue_core::edition::SWITCHED;
use neue_core::json::Object;
use neue_core::operator::desk_sight::{ShotBox, SightNode};
use neue_core::operator::operator_inbox::InboxMessage;
use neue_core::operator::operator_log::{OperatorCall, OperatorRefusal};
use neue_core::operator::paired_measures::MeasuredDeck;
use neue_core::operator::unattended;
use neue_core::stored::generated::OperatorPrefs;
use neue_core::update::release_track::{ReleaseAsset, Update};
use neue_profile::DataRoot;

use neue_host::log::Zone;

use crate::inbox::Inbox;
use crate::sight::Shot;

/// The writes a crew made and the person decides (`CrewReviews`), by whoever keeps them for the whole app: the person's own
/// Keep and Undo, and a phone's, go through the same.
pub trait CrewWrites: Send + Sync {
    /// `of(conversation)`.
    fn of(&self, conversation: &str) -> Vec<CrewWrite>;
    /// `unknownOf(conversation)`: what this desk does not know of how it began.
    fn unknown(&self, conversation: &str) -> Vec<Unwatched>;
    /// `keep(conversation, n, why)`.
    ///
    /// # Errors
    ///
    /// It is decided already, or was not written down.
    fn keep(&self, conversation: &str, n: i32, why: &str) -> Result<(), String>;
    /// `undo(conversation, n)`.
    ///
    /// # Errors
    ///
    /// Why it stays as it is.
    fn undo(&self, conversation: &str, n: i32) -> Result<(), String>;
}

/// How this computer starts the app by itself (`DeskLaunch`). None of it is asked on the window's thread: it runs programs of the
/// system's.
pub trait Launch: Send + Sync {
    /// `canKeepRunning`: this is an installed build, on a system that can.
    fn can_keep_running(&self) -> bool;
    /// `keepRunning(on)`: Keep Neue running registered, or taken away.
    ///
    /// # Errors
    ///
    /// Why it was not, in words to say.
    fn keep_running(&self, on: bool) -> Result<(), String>;
    /// `keepRunningLeft()`: something of it is still here, whatever the switch says.
    fn keep_running_left(&self) -> bool;
    /// `extension`: what this system's installers end in.
    fn extension(&self) -> &'static str;
    /// `canInstall`: whether this build can put another in its own place.
    ///
    /// # Errors
    ///
    /// Why it cannot, a sentence.
    fn can_install(&self) -> Result<(), String>;
    /// `install(…)`: a script begun that waits for this program to go, puts the new version in its place and starts it, and puts the
    /// kept one back when it does not say that it is alive. The app is to close once this answers.
    ///
    /// # Errors
    ///
    /// Nothing was begun, and why.
    fn install(&self, what: &Install<'_>) -> Result<(), String>;
    /// This program ended at once, whatever it is doing.
    fn end(&self);
}

/// Where a version's installer is kept (`Unattended.keptName`): by Kotlin's name in the app itself, and by the preview's own in the
/// preview, whose folder takes no file named as the shipping app's are.
#[must_use]
pub fn kept_name(version: &str, extension: &str) -> String {
    name_in(SWITCHED, version, extension)
}

fn name_in(switched: bool, version: &str, extension: &str) -> String {
    if switched { unattended::kept_name(version, extension) } else { format!("neue-rs-{version}.{extension}") }
}

/// The installer of `version` among the files `there`. The app itself kept its first ones by the preview's name, and one of them is
/// the way back from the first update after.
#[must_use]
pub fn kept_among(there: &[String], version: &str, extension: &str) -> Option<String> {
    [SWITCHED, false]
        .map(|switched| name_in(switched, version, extension))
        .into_iter()
        .find(|name| there.contains(name))
}

/// A version put in place of the one that runs. An installer is named as it is kept in `updates/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Install<'a> {
    /// The new version's.
    pub installer: &'a str,
    /// The one that runs, to go back to.
    pub kept: &'a str,
    /// The new version.
    pub version: &'a str,
    /// The one that runs.
    pub from: &'a str,
    /// Whether the new one must open the operator's server too.
    pub server: bool,
}

/// A newer version, and the notes of every release after the one that runs, by its version.
pub type Newer = (Update, Vec<(String, String)>);

/// The app's own releases, asked for on whatever thread asks.
pub trait Releases: Send + Sync {
    /// The newest version after the one that runs; none when that is the newest.
    ///
    /// # Errors
    ///
    /// GitHub was not reached, or the notes of one of them could not be read.
    fn newer(&self) -> Result<Option<Newer>, String>;
    /// `installerOf(version)`: this computer's installer of a version; none where its release has none.
    ///
    /// # Errors
    ///
    /// As [`Releases::newer`].
    fn installer_of(&self, version: &str) -> Result<Option<ReleaseAsset>, String>;
    /// `fetch(asset, file)`: fetched into `updates/` as `name`, checked against what GitHub says of it; one that is there and is
    /// that already is left. Every other installer there but `keep`'s goes.
    ///
    /// # Errors
    ///
    /// Why it is not there.
    fn keep(&self, asset: &ReleaseAsset, name: &str, keep: Option<&str>) -> Result<(), String>;
}

/// A question of a crew's that waits for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asks {
    /// Who asks, to the person.
    pub who: String,
    /// What.
    pub title: String,
}

/// What a word of Ai's to Claude is judged by that the app's files alone know.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Measured {
    /// `forClaude(conversation)`: what it read from outside the app, and what this desk does not know of it.
    pub taint: Vec<String>,
    /// `keptWork(session)`: how many of its crew's writes were kept.
    pub changes: i64,
    /// The tokens Ai's runs used in the last day and in the six before it; none where that cannot be read, which is never
    /// taken for nothing.
    pub spent: Option<(i64, i64)>,
}

/// The crews and Heavy Swarm's decisions as the person's own hand has them, for Claude at their desk alone: what it begins is
/// begun in its name, and what it decides is written down as its word. Every one is asked on a thread of the server's; some wait
/// for the window, so never inside [`crate::window::Window::does`].
pub trait CrewRuns: Send + Sync {
    /// The conversations whose crews have a task at work now.
    fn working(&self) -> Vec<String>;
    /// The crews that work or whose budget asks the person something, by their conversations.
    fn running(&self) -> Vec<(String, CrewSnapshot)>;
    /// `swarmStarted`: whether Heavy Swarm runs in the app.
    fn swarms(&self) -> bool;
    /// `has(conversation)`: whether its crew is open in the app.
    fn has(&self, conversation: &str) -> bool;
    /// `providersBegunOn(conversation, task)`: the providers its tasks began on, where they go on when they are taken up again.
    ///
    /// # Errors
    ///
    /// Its log is there and does not read.
    fn begun_on(&self, conversation: &str, task: Option<&str>) -> Result<Vec<String>, String>;
    /// `startCrew(brief, profile, by)`: the conversation it runs in.
    ///
    /// # Errors
    ///
    /// Why nothing began, in words.
    fn start(&self, brief: &str, profile: &RunProfile, by: &str) -> Result<String, String>;
    /// Every agent of its crew stopped.
    fn stop(&self, conversation: &str);
    /// Its crew as the app left it, read again.
    fn restore(&self, conversation: &str);
    /// A task taken up again.
    ///
    /// # Errors
    ///
    /// Why it was not.
    fn resume(&self, conversation: &str, task: &str) -> Result<(), String>;
    /// Claude's words to a crew at work: to a task of its, or to its root ([`neue_core::ai::crew::crew_log::ROOT`]).
    ///
    /// # Errors
    ///
    /// Nobody would read them, and why.
    fn say(&self, conversation: &str, task: &str, words: &str) -> Result<(), String>;
    /// When Claude spoke to it, and when something moved in it.
    fn moves(&self, conversation: &str) -> (Vec<i64>, Vec<i64>);
    /// The question `row` answered, once; none where none waits by that name.
    fn answer(&self, row: &str, yes: bool) -> Option<Asks>;
    /// `reverse(campaign, n, to, OPERATOR, why, law)`: a draft kept, held or undone; its gates run as they do for the person.
    /// `law` is asked once it is its turn, which may be minutes: what it says is the answer, and nothing is decided. What came
    /// of it, in words.
    fn reverse(&self, row: (&str, i32), to: JournalOutcome, why: &str, law: &dyn Fn() -> Option<String>) -> String;
    /// The morning report as the person reads it, `back` pages before the first (IMPROVEMENTS 129); an error says why there is none.
    ///
    /// # Errors
    ///
    /// There is none, or it could not be read.
    fn report(&self, back: usize) -> Result<String, String> {
        let _ = back;
        Err("This desk makes no reports.".to_string())
    }
    /// What of `conversation` a word of Ai's in it is judged by.
    fn measured(&self, conversation: &str) -> Measured;
    /// `conversation` was begun on this desk (`begunHere`), marked before anything in it can spawn.
    fn begun_here(&self, conversation: &str);
    /// Heavy Swarm's campaigns, where they run in the app: from when the person turns it on.
    fn campaigns(&self) -> Option<Arc<dyn CampaignRuns>> {
        None
    }
}

/// A part of a campaign's study, by the id its marks name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignPart {
    /// Its id.
    pub id: String,
    /// What it is.
    pub words: String,
}

/// Heavy Swarm's campaigns as the person's own hand has them, for Claude at their desk alone. What the person decided of one is
/// judged by who asks ([`neue_core::operator::campaign_seat`]): these do what they are told, and write `why` beside it, which is
/// led as Claude's.
pub trait CampaignRuns: Send + Sync {
    /// This desk's own id.
    fn desk(&self) -> String;
    /// `campaign`'s parts, by the ids a mark names.
    fn parts(&self, campaign: &Campaign) -> Vec<CampaignPart>;
    /// The providers `campaign`'s units and advisors may be asked on; with none, those one started now would ask.
    fn providers(&self, campaign: Option<&Campaign>) -> Vec<String>;
    /// One started on `deck` as the start card would, on the panel's own orders; the one that is there already is given back.
    ///
    /// # Errors
    ///
    /// Why there is none.
    fn start(&self, deck: &str, name: &str, why: &str) -> Result<Campaign, String>;
    /// One paused.
    ///
    /// # Errors
    ///
    /// It could not be written down: it goes on.
    fn pause(&self, campaign: &str, why: &str) -> Result<(), String>;
    /// One gone on with.
    ///
    /// # Errors
    ///
    /// It could not be written down: it is as it was.
    fn go_on(&self, campaign: &str, why: &str) -> Result<(), String>;
    /// One ended for good.
    ///
    /// # Errors
    ///
    /// It could not be written down.
    fn end(&self, campaign: &str, why: &str) -> Result<(), String>;
    /// A mark on one of its parts: what came of it, in words.
    fn mark(&self, campaign: &Campaign, part: &str, mark: &str, why: &str) -> String;
}

/// What the server and its tools ask of the app. Every one is asked on a thread of the server's, never the window's.
pub trait Desk: Send + Sync + 'static {
    /// The data folder.
    fn data(&self) -> &DataRoot;
    /// The app's version.
    fn version(&self) -> &str;
    /// Now, in epoch milliseconds.
    fn now(&self) -> i64;
    /// How far this computer's clock is ahead of UTC then, in milliseconds.
    fn zone(&self) -> Zone;
    /// The token every knock is held against; none while there is none, and then nobody comes in.
    fn token(&self) -> Option<String>;
    /// Its switches.
    fn prefs(&self) -> OperatorPrefs;
    /// `probeNonce()`: the number Settings' Test is knocking with now; none while it is not.
    fn probe_nonce(&self) -> Option<String>;
    /// `live()`: `desk_status`'s own part.
    ///
    /// # Errors
    ///
    /// The window did not answer.
    fn live(&self) -> Result<String, String>;
    /// See [`CrewRuns::report`].
    ///
    /// # Errors
    ///
    /// There is none, or it could not be read.
    fn report(&self, back: usize) -> Result<String, String> {
        let _ = back;
        Err("This desk makes no reports.".to_string())
    }
    /// `liveCrews()`: the conversations whose crews run in the app now.
    fn live_crews(&self) -> Vec<String> {
        Vec::new()
    }
    /// `prefsJson()`: the settings, with no address that holds a login.
    ///
    /// # Errors
    ///
    /// The window did not answer.
    fn prefs_json(&self) -> Result<String, String>;
    /// `shot(crop)`, of the window or of the `phone`'s preview.
    ///
    /// # Errors
    ///
    /// Why there is no picture.
    fn shot(&self, phone: bool, crop: Option<ShotBox>) -> Result<Shot, String>;
    /// `tree()`.
    ///
    /// # Errors
    ///
    /// Why it cannot be read.
    fn tree(&self, _phone: bool) -> Result<SightNode, String> {
        Err("This desk has no window to read".to_string())
    }
    /// `secrets()`: every value kept with the app's keys, withheld from every answer.
    fn secrets(&self) -> Vec<String>;
    /// `called(call)`: a call made, written down.
    fn called(&self, call: OperatorCall);
    /// `refused(rows)`: knocks refused, a line an address a minute.
    fn refused(&self, rows: &[OperatorRefusal]);
    /// `inbox`: what the app has to say to Claude; none where there is none.
    fn inbox(&self) -> Option<&Inbox> {
        None
    }
    /// `delivered(messages)`: these were just given to a reader.
    fn delivered(&self, _messages: &[InboxMessage]) {}
    /// `operate(name, input, who)`: a tool that acts, as the person; none on a desk that has nothing to act on.
    fn operate(&self, _name: &str, _input: &Object) -> Option<Result<String, String>> {
        None
    }
    /// The server is closing: whoever waits for the app is let go.
    fn closing(&self) {}
    /// `measureDecks()`.
    fn measure_decks(&self) -> Vec<MeasuredDeck> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_itself_keeps_an_installer_by_kotlins_name() {
        assert_eq!(name_in(true, "2.0.1", "msi"), "neue-master-tool-2.0.1.msi");
        assert_eq!(name_in(false, "1.90.3", "msi"), "neue-rs-1.90.3.msi");
        let there = ["neue-rs-2.0.0.msi".to_string(), kept_name("2.0.1", "msi")];
        assert_eq!(kept_among(&there, "2.0.0", "msi").as_deref(), Some("neue-rs-2.0.0.msi"), "one kept before");
        assert_eq!(kept_among(&there, "2.0.1", "msi"), Some(kept_name("2.0.1", "msi")));
        assert_eq!(kept_among(&there, "1.9.9", "msi"), None);
    }
}
