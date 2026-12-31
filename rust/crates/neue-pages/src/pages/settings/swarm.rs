//! Heavy Swarm's settings (`SettingsPage.kt`'s `SwarmRows`): its switch, a unit started by hand, the campaigns and the
//! advisor's journal.

use neue_core::kotlin;
use neue_core::stored::generated::AiPrefs;
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Bias, Node};
use neue_kit::press::Press;

use super::rows::{Sheet, Switch};
use crate::ai::crews;
use crate::ai::swarm::campaigns::{self, Campaigns};
use crate::ai::swarm::{amount, journal, start};
use crate::desk::Outcome;
use crate::shell::App;

/// What a campaign that runs does while the app has no cards to check anything by (LATER 70).
const NO_CARDS: &str = "It waits until the app has its cards. If they do not come, connect to the internet and press Update now by Card pool, in Data & offline.";

const LINE: &str = "settings:swarm:line";
const START: &str = "settings:swarm:start";
const JOURNAL: &str = "settings:swarm:journal";
/// What each action of a campaign begins with, then its id.
const PAUSE: &str = "settings:swarm:pause:";
const GO_ON: &str = "settings:swarm:go:";
const STOP: &str = "settings:swarm:stop:";
const DAY: &str = "settings:swarm:day:";

/// What an action of a campaign asks of whatever runs it, given its id.
type Does = fn(&dyn crews::Campaigns, &str) -> Result<(), String>;

/// Whether it is on: this device's alone, and the person's alone.
pub(super) const HEAVY: Switch = Switch {
    name: "settings:swarm:heavy:",
    read: |app| app.settings().ai.heavy_swarm,
    write: |app, on| {
        app.update_settings(|s| s.ai.heavy_swarm = on);
        campaigns::reread(app);
        crews::swarms(app, move |swarm| {
            swarm.switched(on);
            None
        });
    },
};

/// Whether this computer is held awake while a campaign runs: this device's alone.
pub(super) const AWAKE: Switch = Switch {
    name: "settings:swarm:awake:",
    read: |app| app.settings().ai.swarm_keep_awake,
    write: |app, on| {
        app.update_settings(|s| s.ai.swarm_keep_awake = on);
        crews::swarms(app, move |swarm| {
            swarm.keep_awake(on);
            None
        });
    },
};

/// Whether the app opens when the person logs in: this device's alone. It is set once the system has taken it, by whoever asked
/// the system, so the switch never says what is not so.
pub(super) const LOGIN: Switch = Switch {
    name: "settings:swarm:login:",
    read: |app| app.settings().ai.swarm_login_start,
    write: |app, on| crews::swarms(app, move |swarm| swarm.login_start(on)),
};

fn said_name(ai: &AiPrefs) -> &str {
    if kotlin::is_blank(&ai.name) { "Ai" } else { &ai.name }
}

impl Sheet<'_> {
    /// The setting the index calls `label`, if it is one of these. Whether it is.
    pub(super) fn swarm(&mut self, label: &str) -> bool {
        match label {
            "Heavy Swarm" => {
                let help = format!(
                    "A standing study of a deck: units draft what {} learns, the app's gates check it, and the advisor keeps or \
                     undoes it without asking you. Every decision is saved for you to review and reverse. Off, nothing of it runs.",
                    said_name(&self.app.settings().ai)
                );
                let toggle = self.toggle(&HEAVY);
                self.row("Heavy Swarm", &help, Some(&HEAVY), toggle);
            }
            "Study a line" => {
                let help = "One unit studies a line of the open deck: it drafts, runs each line on the engine, and the advisor \
                            keeps or undoes the draft after the app's gates. Nothing reaches the playbook before the advisor's \
                            Keep.";
                let off = self.app.builder.deck_id.is_none().then_some("Open a saved deck first");
                let start = self.action(LINE, "Start", ActionStyle::default(), off);
                let last = crews::swarm(self.app).map(|swarm| swarm.last_unit()).filter(|said| !kotlin::is_blank(said));
                let mut parts = vec![start];
                parts.extend(last.map(|said| self.kit.words(&said, false, false)));
                self.row("Study a line", help, None, Node::column(self.px(4.0), Bias::START, parts));
            }
            "Campaigns" => self.campaigns(),
            "Keep the computer awake" => {
                let help = "While a campaign runs, the computer is asked not to sleep; the display may. A closed laptop lid still \
                            sleeps on most computers.";
                let mut parts = vec![self.toggle(&AWAKE)];
                let why = crews::swarm(self.app).and_then(|swarm| swarm.awake_why());
                parts.extend(why.map(|why| self.kit.words(&why, false, false)));
                self.row("Keep the computer awake", help, None, Node::column(self.px(4.0), Bias::START, parts));
            }
            "Start when you log in" => {
                let help = "The app opens when you log in to this computer, so a running campaign is taken up.";
                let toggle = self.toggle(&LOGIN);
                self.row("Start when you log in", help, Some(&LOGIN), toggle);
            }
            "The advisor's journal" => {
                let help =
                    "Every decision the advisor and the gates made, with why: undo a Keep, or keep what it undid.";
                let open = self.action(JOURNAL, "Open", ActionStyle { goes: true, ..ActionStyle::default() }, None);
                self.row("The advisor's journal", help, None, open);
            }
            _ => return false,
        }
        true
    }

    fn campaigns(&mut self) {
        let help = "A campaign studies a deck until you stop it, through restarts and a provider running out, keeping its lanes \
                    full of units. Its spending only warns past your line, unless you give it an amount a day to stop at.";
        let (kit, deck) = (self.kit, self.app.builder.deck_id.as_deref());
        let standing = self.app.held::<Campaigns>().map_or(&[][..], |campaigns| &campaigns.standing);
        let mut parts = Vec::new();
        let plain = ActionStyle::default();
        if standing.iter().any(|one| one.running) && self.app.builder.cards.size() == 0 {
            parts.push(kit.words(NO_CARDS, false, false));
        }
        for one in standing {
            let (says, does) = if one.running { ("Pause", PAUSE) } else { ("Go on", GO_ON) };
            let ways = [(says, does), ("Stop", STOP), ("A day\u{2019}s amount", DAY)]
                .map(|(says, does)| kit.action(says, plain).pressing(Press::new(format!("{does}{}", one.id))));
            parts.push(kit.words(&one.line, false, false));
            if !one.review.is_empty() {
                parts.push(kit.words(&one.review, false, false));
            }
            parts.push(Node::row(self.px(8.0), Bias::START, ways.into()));
        }
        if deck.is_some_and(|deck| standing.iter().all(|one| one.deck != deck)) {
            parts.push(self.action(START, "Start one on this deck", ActionStyle { goes: true, ..plain }, None));
        }
        self.row("Campaigns", help, None, Node::column(self.px(4.0), Bias::START, parts));
    }
}

/// What pressing `name` does, if it is one of these.
pub(super) fn chose(app: &mut App, name: &str) -> Option<Outcome> {
    match name {
        LINE => {
            let deck = app.builder.deck_id.clone()?;
            crews::swarms(app, move |swarm| {
                swarm.study_line(&deck);
                None
            });
        }
        START => start::open(app),
        JOURNAL => journal::open(app),
        name if name.starts_with(DAY) => {
            let id = &name[DAY.len()..];
            let standing = app.held::<Campaigns>()?.standing.iter().find(|one| one.id == id)?;
            let (of, stop) = (standing.name.clone(), standing.stop);
            amount::open(app, id, &of, stop);
        }
        name => {
            let ways: [(&str, Does); 3] = [
                (PAUSE, |swarm, id| swarm.pause(id)),
                (GO_ON, |swarm, id| swarm.go_on(id)),
                (STOP, |swarm, id| swarm.stop(id)),
            ];
            let (id, does) =
                ways.into_iter().find_map(|(of, does)| Some((name.strip_prefix(of)?.to_string(), does)))?;
            crews::swarms(app, move |swarm| does(swarm, &id).err());
        }
    }
    Some(Outcome::done())
}
