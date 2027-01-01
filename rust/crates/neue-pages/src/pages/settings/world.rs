//! Ai World's settings (`SettingsPage.kt`'s `WorldSettings`): whether its page follows Ai, how fast its code types in, and on a
//! computer whether Python may run there and which.
//!
//! Python runs as the person, so it is theirs alone: nothing but a press on its row or on the setup's writes it, no tool of Ai's,
//! no patch and not the operator (`AiSettings.INTERNAL`, `OperatorReach`).

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_kit::layout::Modifier;
use neue_script::python;

use super::forms::{Forms, LINE, Line};
use super::rows::{self, Sheet, Switch, at, set};
use crate::desk::Outcome;
use crate::shell::{App, Held};
use crate::work::{Came, Work};

pub(super) const FOLLOW: Switch = Switch {
    name: "settings:world:follow:",
    read: |app| app.settings().world.follow,
    write: |app, on| app.update_settings(|s| s.world.follow = on),
};
pub(super) const PYTHON: Switch = Switch {
    name: "settings:world:python:",
    read: |app| app.settings().world.python,
    write: |app, on| app.update_settings(|s| s.world.python = on),
};
const TYPING: &str = "settings:world:typing:";
/// The letters a second her code types in at, and what each is called.
const SPEEDS: [(i32, &str); 4] = [(0, "Instant"), (1_500, "Fast"), (600, "Steady"), (200, "Slow")];

static PATH: Line =
    Line { name: "settings:world:path", most: 400, kept: |app| &app.settings().world.python_path, done: keep, ..LINE };

/// The path as it was typed, kept without the blanks round it.
fn keep(app: &mut App, forms: &mut Forms) {
    let path = kotlin::trim(forms.says(app, &PATH)).to_string();
    set(app, |s| s.world.python_path = path);
    forms.forget(app, &PATH);
}

/// The fields of the page: the path, while Python is allowed.
pub(super) fn lines(app: &App) -> Vec<&'static Line> {
    if rows::shows(app, SettingsTopic::Runs, "Python to run") { vec![&PATH] } else { Vec::new() }
}

/// The Python of this computer, as it was last looked for.
#[derive(Default)]
struct Looked {
    /// The path it was looked for at, and whether it was allowed then; none until it has been.
    of: Option<(String, bool)>,
    /// Its version, or that there is none; nothing until the first look is over.
    said: String,
    work: Option<Work<String>>,
}

impl Held for Looked {
    fn make(_: &App) -> Self {
        Looked::default()
    }
}

/// The page or the topic opened: a Python that was not there may be there now.
pub(super) fn opened(app: &mut App) {
    app.with(|looked: &mut Looked, _| looked.of = None);
}

/// The rows are on show: a Python is looked for, away from the window, when none was at this path. Whether there is more to say.
pub(super) fn settle(app: &mut App) -> bool {
    if !rows::shows(app, SettingsTopic::Runs, "Python in Ai World") {
        return false;
    }
    app.with(|looked: &mut Looked, app| {
        let world = &app.settings().world;
        if looked.of.as_ref().is_none_or(|(path, on)| (path, *on) != (&world.python_path, world.python)) {
            looked.of = Some((world.python_path.clone(), world.python));
            let path = world.python_path.clone();
            let work = Work::begin("a look for Python", app.waker.clone(), move |_, tell| {
                tell.say(python::find(&path).map_or_else(|| "No Python 3 found".to_string(), |found| found.version));
            });
            looked.work = work.map_err(|why| looked.said = why).ok();
        }
        let mut heard = false;
        while let Some(came) = looked.work.as_ref().and_then(Work::next) {
            match came {
                Came::Found(said) => looked.said = said,
                Came::Died(why) => looked.said = why,
                Came::Over => looked.work = None,
            }
            heard = true;
        }
        heard
    })
}

/// What pressing `name` does, where it is one of these.
pub(super) fn chose(app: &mut App, name: &str) -> Option<Outcome> {
    let (speed, _) = SPEEDS.get(at(name, TYPING)?)?;
    set(app, |s| s.world.typing = *speed);
    Some(Outcome::done())
}

impl Sheet<'_> {
    /// The setting the index calls `label`, if it is one of these. Whether it is.
    pub(super) fn world(&mut self, label: &str) -> bool {
        let (name, world) = (self.app.assistant(), &self.app.settings().world);
        match label {
            "Ai World follows" => {
                let keys = rows::chord(DeskAction::GoWorld);
                let keys = if keys.is_empty() { "page 08" } else { &keys };
                let help = format!(
                    "When {name} starts working in Ai World ({keys}), the page comes forward so nothing it does is out of sight."
                );
                self.row(label, &help, Some(&FOLLOW), self.toggle(&FOLLOW));
            }
            "Typing" => {
                let help = format!("How fast {name}'s code types into the World's editor as you watch.");
                let chosen = SPEEDS.iter().position(|(speed, _)| *speed == world.typing);
                self.row(label, &help, None, self.choice(TYPING, &SPEEDS.map(|(_, word)| word), chosen));
            }
            "Python in Ai World" => {
                let found = self.app.held::<Looked>().map_or("", |looked| looked.said.as_str());
                let help = format!(
                    "JavaScript always runs there, shut away from your files and the network. Python runs as you, with your \
                     permissions: allow it only if you are happy for {name}'s code to run on this computer. {found}"
                );
                self.row(label, &help, Some(&PYTHON), self.toggle(&PYTHON));
            }
            "Python to run" => {
                let help = "Blank finds one on the PATH (python3, python, py -3); or the full path to a Python 3.";
                let field = self.forms.draw(self.kit, self.app, &PATH, "On the PATH", false);
                self.row(label, help, None, field.outside(vec![Modifier::Width(self.px(280.0))]));
            }
            _ => return false,
        }
        true
    }
}
