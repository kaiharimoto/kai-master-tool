//! `desk_set_prefs`: the settings changed by a merge-patch, whole or not at all. What may never be patched is
//! `operator_reach`'s to refuse; of the operator's own switches two are copied here by name and no other, whatever the patch
//! was read as. Of a connection the model alone may be chosen, by its id (`connection_model::models`).

use neue_core::ai::web::one_line;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Typed};
use neue_core::operator::connection_model;
use neue_core::operator::decision_log::{self, SettingChange};
use neue_core::operator::operator_reach::{self, JSON};
use neue_core::stored::generated::{AiConnection, NeuePreferences};
use neue_pages::shell::Note;

use super::{Operated, SHOWN_MS};
use crate::center::Center;

fn tree(prefs: &NeuePreferences) -> Result<Object, String> {
    match prefs.write(&JSON) {
        Ok(Element::Object(tree)) => Ok(tree),
        _ => Err("Not applied: the settings could not be read".to_string()),
    }
}

/// Each of `models` put in its connection, and what that changed, for the record and in words. All of them, or none.
fn choose(
    all: &mut [AiConnection],
    models: &[(String, String)],
    at: i64,
) -> Result<(Vec<SettingChange>, Vec<String>), String> {
    let (mut changes, mut words) = (Vec::new(), Vec::new());
    for (id, model) in models {
        let was = connection_model::model_of(all, id).map(str::to_string);
        let was = was.ok_or_else(|| format!("Not applied: no connection has the id {}.", one_line::quoted(id, 60)))?;
        let Some(of) = all.iter_mut().find(|c| c.id == *id).filter(|_| was != *model) else { continue };
        let called = if kotlin::is_blank(&of.label) { &of.provider } else { &of.label };
        connection_model::may_ask(called, &was, model).map_err(|why| format!("Not applied: {why}"))?;
        of.model.clone_from(model);
        let from = if kotlin::is_blank(&was) { "its provider's own".to_string() } else { one_line::quoted(&was, 120) };
        words.push(format!("{} asks {model} now, and asked {from} before", one_line::quoted(called, 60)));
        let json = |text: &str| json::to_text(&Element::string(text));
        let (path, before) = (connection_model::model_path(id), Some(json(&was)));
        changes.push(SettingChange { at, path, before, after: json(model) });
    }
    Ok((changes, words))
}

impl Center {
    pub(super) fn set_prefs(&self, input: &Object) -> Operated {
        let patch = input.get("patch").and_then(Element::as_object).cloned();
        let patch = patch.ok_or("patch must be an object: a JSON merge-patch.")?;
        let (patch, models) = connection_model::models(&patch).map_err(|why| format!("Not applied: {why}"))?;
        let own = patch.get("operator").and_then(Element::as_object);
        let off = own.is_some_and(|own| own.get("on").is_some());
        let keep = own.and_then(|own| own.get("keepRunning")).and_then(Element::content).map(|on| on == "true");
        // Turned off and nothing else, it waits on no file: that is what must always be possible.
        let alone =
            off && models.is_empty() && patch.keys().count() == 1 && own.is_some_and(|own| own.keys().count() == 1);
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
            let asked: Vec<String> = models.iter().map(|(id, _)| connection_model::model_path(id)).collect();
            let all = &host.app.settings().ai.connections;
            let model = |path: &str| {
                let (id, _) = models.iter().find(|(id, _)| connection_model::model_path(id) == path)?;
                connection_model::model_of(all, id).map(|model| json::to_text(&Element::string(model)))
            };
            if let Some(why) = decision_log::settings_refusal(&asked, model, &mine, at) {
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
            let (chosen, words) = choose(&mut next.ai.connections, &models, at)?;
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
            if !words.is_empty() {
                let words = format!("Claude, for you at the desk: {}.", words.join("; "));
                host.app.notes.say(Note::new(words).lasting(SHOWN_MS));
            }
            host.app.update_settings(|settings| *settings = next);
            // Kept before it is said to be: the app may be ended by force at any moment, and what comes back goes by the disk (B567).
            host.keep_settings();
            host.invalidate();
            let mut changed = decision_log::changes(&current, &back, at);
            changed.extend(chosen);
            Ok(changed)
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
