//! `desk_set_prefs`: the settings changed by a merge-patch, whole or not at all. What may never be patched is
//! `operator_reach`'s to refuse; of the operator's own switches two are copied here by name and no other, whatever the patch
//! was read as.

use neue_core::json::{Element, Object};
use neue_core::kotlinx::{self, Typed};
use neue_core::operator::decision_log;
use neue_core::operator::operator_reach::{self, JSON};
use neue_core::stored::generated::NeuePreferences;
use neue_pages::shell::Note;

use super::{Operated, SHOWN_MS};
use crate::center::Center;

fn tree(prefs: &NeuePreferences) -> Result<Object, String> {
    match prefs.write(&JSON) {
        Ok(Element::Object(tree)) => Ok(tree),
        _ => Err("Not applied: the settings could not be read".to_string()),
    }
}

impl Center {
    pub(super) fn set_prefs(&self, input: &Object) -> Operated {
        let patch = input.get("patch").and_then(Element::as_object).cloned();
        let patch = patch.ok_or("patch must be an object: a JSON merge-patch.")?;
        let own = patch.get("operator").and_then(Element::as_object);
        let off = own.is_some_and(|own| own.get("on").is_some());
        let keep = own.and_then(|own| own.get("keepRunning")).and_then(Element::content).map(|on| on == "true");
        // Turned off and nothing else, it waits on no file: that is what must always be possible.
        let alone = off && patch.keys().count() == 1 && own.is_some_and(|own| own.keys().count() == 1);
        // Read before the window is asked: they lie in files.
        let mine = if alone { Vec::new() } else { self.setting_decisions()? };
        let at = self.at();
        if off {
            // This answer gets out before the server closes.
            self.close_soon();
        }
        let changed = self.window().does(move |host| {
            let current = tree(host.app.settings())?;
            if let Some(why) = decision_log::patch_refusal(&patch, &current, &mine, at) {
                return Err(why.said());
            }
            let merged = operator_reach::apply(&current, &patch)?;
            // Read whole before anything is applied: a value of the wrong kind fails here, and nothing is written.
            let mut next: NeuePreferences =
                kotlinx::from_tree(&Element::Object(merged), &JSON).map_err(|why| format!("Not applied: {why}"))?;
            let back = tree(&next)?;
            if let Some(why) = operator_reach::unkept(&patch, &back, "") {
                return Err(format!("Not applied: {why}."));
            }
            if let Some(why) = operator_reach::widening(&host.app.settings().ai, &next.ai) {
                return Err(format!("Not applied: {why}"));
            }
            next.operator = host.app.settings().operator.clone();
            if off {
                next.operator.on = false;
            }
            if let Some(keep) = keep {
                next.operator.keep_running = keep;
                let word = if keep { "on" } else { "off" };
                let words = format!("Claude, for you at the desk: Keep Neue running is now {word}.");
                host.app.notes.say(Note::new(words).lasting(SHOWN_MS));
            }
            host.app.update_settings(|settings| *settings = next);
            // Kept before it is said to be: the app may be ended by force at any moment, and what comes back goes by the disk (B567).
            host.keep_settings();
            host.invalidate();
            Ok(decision_log::changes(&current, &back, at))
        });
        let changed = match changed {
            Ok(changed) => changed,
            Err(late) => Err(super::late(late)),
        };
        let changed = changed.inspect_err(|_| self.close_when_told())?;
        self.keep_settings(&changed);
        if let Some(keep) = keep {
            self.says(&format!("Claude at your desk set Keep Neue running {}", if keep { "on" } else { "off" }));
        }
        // Registered or not, it is the center's to make so, as when the person presses the switch.
        let saved = " Keep Neue running is saved, but this is not an installed build, so nothing is registered.";
        let closes = " Claude at your desk is off: this server closes now.";
        Ok(format!(
            "Applied.{}{}",
            if keep.is_some() && !self.can_keep_running() { saved } else { "" },
            if off { closes } else { "" }
        ))
    }
}
