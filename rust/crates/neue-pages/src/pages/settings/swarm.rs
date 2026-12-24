//! Heavy Swarm's settings (`SettingsPage.kt`'s `SwarmRows`): its switch, a unit started by hand, the campaigns and the
//! advisor's journal. What a campaign does is not here yet: what would start, stop or go on with one says so.

use neue_core::stored::generated::AiPrefs;
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Bias, Node};
use neue_kit::press::Press;

use super::rows::{Sheet, Switch};
use crate::ai::swarm::campaigns::{self, Campaigns};
use crate::ai::swarm::{journal, start};
use crate::desk::Outcome;
use crate::shell::App;

const LINE: &str = "settings:swarm:line";
const START: &str = "settings:swarm:start";
const JOURNAL: &str = "settings:swarm:journal";
/// What each action of a campaign begins with, then its place.
const PAUSE: &str = "settings:swarm:pause:";
const GO_ON: &str = "settings:swarm:go:";
const STOP: &str = "settings:swarm:stop:";

/// Whether it is on: this device's alone, and the person's alone.
pub(super) const HEAVY: Switch = Switch {
    name: "settings:swarm:heavy:",
    read: |app| app.settings().ai.heavy_swarm,
    write: |app, on| {
        app.update_settings(|s| s.ai.heavy_swarm = on);
        campaigns::reread(app);
    },
};

fn said_name(ai: &AiPrefs) -> &str {
    if neue_core::kotlin::is_blank(&ai.name) { "Ai" } else { &ai.name }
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
                self.row("Study a line", help, None, start);
            }
            "Campaigns" => self.campaigns(),
            "Keep the computer awake" => self.not_here(
                "Keep the computer awake",
                "While a campaign runs, the computer is asked not to sleep; the display may. A closed laptop lid still sleeps on \
                 most computers.",
            ),
            "Start when you log in" => self.not_here(
                "Start when you log in",
                "The app opens when you log in to this computer, so a running campaign is taken up.",
            ),
            "The advisor's journal" => {
                let help = "Every decision the advisor and the gates made, with why: undo a Keep, or keep what it undid.";
                let open = self.action(JOURNAL, "Open", ActionStyle { goes: true, ..ActionStyle::default() }, None);
                self.row("The advisor's journal", help, None, open);
            }
            _ => return false,
        }
        true
    }

    fn campaigns(&mut self) {
        let help = "A campaign studies a deck until you stop it, through restarts and a provider running out, keeping its lanes \
                    full of units. Its spending only warns past your line.";
        let (kit, deck) = (self.kit, self.app.builder.deck_id.as_deref());
        let standing = self.app.held::<Campaigns>().map_or(&[][..], |campaigns| &campaigns.standing);
        let mut parts = Vec::new();
        let plain = ActionStyle::default();
        for (i, one) in standing.iter().enumerate() {
            let (says, does) = if one.running { ("Pause", PAUSE) } else { ("Go on", GO_ON) };
            let ways = [(says, does), ("Stop", STOP)]
                .map(|(says, does)| kit.action(says, plain).pressing(Press::new(format!("{does}{i}"))));
            parts.push(kit.words(&one.line, false, false));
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
        LINE => app.missing("A unit of Heavy Swarm"),
        START => start::open(app),
        JOURNAL => journal::open(app),
        name if [PAUSE, GO_ON, STOP].iter().any(|of| name.starts_with(of)) => app.missing("A campaign of Heavy Swarm"),
        _ => return None,
    }
    Some(Outcome::done())
}
