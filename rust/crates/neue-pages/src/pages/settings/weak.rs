//! What is weak's settings (improvement 133): whether this device counts it, off until the person says so, and its list.

use neue_kit::kit::ActionStyle;

use super::rows::{Sheet, Switch};
use crate::ai::weak;
use crate::desk::Outcome;
use crate::shell::App;

const LIST: &str = "settings:weak";

/// The person's yes, for this device.
pub(super) const ON: Switch = Switch { name: "settings:weak:on:", read: weak::on, write: weak::turn };

impl Sheet<'_> {
    /// The setting the index calls `label`, if it is one of these. Whether it is.
    pub(super) fn weak(&mut self, label: &str) -> bool {
        match label {
            "What is weak" => {
                let help = format!(
                    "Lists how {}'s work fell short, counted by the app from what it has recorded on this device. No model is asked, \
                     and nothing is changed. Kept for this device alone.",
                    self.app.assistant()
                );
                let toggle = self.toggle(&ON);
                self.row("What is weak", &help, Some(&ON), toggle);
            }
            "Its list" => {
                let opens = ActionStyle { opens: true, ..ActionStyle::default() };
                let list = self.action(LIST, "See the list", opens, None);
                self.row("Its list", "The largest loss first, each with the files it was read from.", None, list);
            }
            _ => return false,
        }
        true
    }
}

/// What pressing `name` does, if it is one of these.
pub(super) fn chose(app: &mut App, name: &str) -> Option<Outcome> {
    (name == LIST).then(|| {
        weak::open(app);
        Outcome::done()
    })
}
