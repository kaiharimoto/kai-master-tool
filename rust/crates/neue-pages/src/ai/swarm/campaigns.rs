//! The campaigns kept on this desk, as Settings says them (`SwarmRows`): each read and folded from its log away from the
//! window, since a long log is never folded while a page draws. A campaign stopped is not among them.

use neue_core::ai::swarm::campaign::{self, PAUSED, STOPPED};
use neue_core::ai::swarm::day_stop::{self, DayStop};
use neue_core::ai::swarm::failover::{for_review, warn_read, warn_words};
use neue_core::ai::swarm::keep::draft::{self, Draft};
use neue_core::ai::swarm::rests;
use neue_core::ai::swarm::{campaign_log, swarm_paths};
use neue_core::prep::prep_plan;
use neue_profile::DataRoot;

use crate::shell::{App, Held};
use crate::work::{Came, Work};

/// One campaign that goes on or waits.
pub struct Standing {
    /// Its folder's name.
    pub id: String,
    /// The deck it studies.
    pub deck: String,
    /// Whether its log says it runs.
    pub running: bool,
    /// What it is called.
    pub name: String,
    /// The amount a day at which it stops, where the person set one; or why it does not read.
    pub stop: Result<Option<DayStop>, &'static str>,
    /// What it is and has come to.
    pub line: String,
    /// "Waiting for you: 20 drafts to review", or empty.
    pub review: String,
}

/// The campaigns, as they were last read.
#[derive(Default)]
pub struct Campaigns {
    /// Those that go on or wait.
    pub standing: Vec<Standing>,
    /// As of which of the engine's changes.
    at: u64,
    reading: Option<Work<Vec<Standing>>>,
}

impl Held for Campaigns {
    fn make(_: &App) -> Self {
        Campaigns::default()
    }
}

fn words(root: &DataRoot, path: &str) -> Option<String> {
    String::from_utf8(root.read(&format!("ai/{path}")).ok()?).ok()
}

/// The drafts of campaign `id` that read.
fn drafts(root: &DataRoot, id: &str) -> Vec<Draft> {
    let folder = swarm_paths::drafts(id);
    let names = root.list(&format!("ai/{folder}")).unwrap_or_default();
    let names = names.iter().filter(|name| name.strip_suffix(".json").is_some());
    names.filter_map(|name| draft::read(words(root, &format!("{folder}/{name}")).as_deref())).collect()
}

/// Every campaign not stopped, by its folder's name, with what was spent `today`.
fn standing(root: &DataRoot, zone: fn(i64) -> i64, now: i64) -> Vec<Standing> {
    let day = |at: i64| prep_plan::iso_of((at + zone(at)).div_euclid(86_400_000));
    let mut ids = root.list(&format!("ai/{}", swarm_paths::ROOT)).unwrap_or_default();
    ids.sort_unstable();
    let one = |id: &String| {
        let campaign = campaign::read(words(root, &swarm_paths::campaign(id)).as_deref())?;
        let log = campaign_log::read(words(root, &swarm_paths::log(id)).as_deref());
        let view = campaign_log::fold(&log, &day);
        let spent = warn_read(&view, &day(now), campaign.warn_at);
        let stop = day_stop::read(words(root, &day_stop::path(id)).as_deref());
        let stops = match &stop {
            Ok(Some(stop)) => format!(". {}", stop.words(stop.is_reached(spent.dollars), view.state == PAUSED)),
            Ok(None) => String::new(),
            Err(why) => format!(". {why}"),
        };
        let spent = warn_words(&spent) + &stops;
        let (running, ended) = (view.running().count(), view.ended().count());
        (view.state != STOPPED).then(|| Standing {
            id: id.clone(),
            review: rests::page(view.state, for_review::held(&drafts(root, id)), &log),
            line: format!(
                "{}: {} \u{b7} {running} running \u{b7} {ended} ended \u{b7} {spent}",
                campaign.name, view.state
            ),
            running: view.state == campaign::RUNNING,
            name: campaign.name,
            stop,
            deck: campaign.deck,
        })
    };
    ids.iter().filter_map(one).collect()
}

/// They are read again, if this desk has the switch on.
pub fn reread(app: &mut App) {
    if app.android || !app.settings().ai.heavy_swarm {
        return;
    }
    let Some(root) = app.folder.clone() else { return };
    app.with(|campaigns: &mut Campaigns, app| {
        let (zone, now) = (app.zone, crate::library::now());
        campaigns.at = crate::ai::crews::told(app);
        let read = move |_: &crate::work::Asked, tell: &crate::work::Tell<_>| tell.say(standing(&root, zone, now));
        campaigns.reading = Work::begin("ai-campaigns", app.waker.clone(), read).ok();
    });
}

/// While they are on show: read again once whatever runs them says that something is another.
pub fn settle(app: &mut App) {
    let now = crate::ai::crews::told(app);
    if app.held::<Campaigns>().is_some_and(|campaigns| campaigns.reading.is_none() && campaigns.at != now) {
        reread(app);
    }
}

/// What was read since the last tick. Whether there is any.
pub fn hear(app: &mut App) -> bool {
    if app.held::<Campaigns>().is_none_or(|campaigns| campaigns.reading.is_none()) {
        return false;
    }
    app.with(|campaigns: &mut Campaigns, _| match campaigns.reading.as_ref().and_then(Work::next) {
        Some(Came::Found(standing)) => {
            campaigns.standing = standing;
            true
        }
        Some(_) => {
            campaigns.reading = None;
            false
        }
        None => false,
    })
}
