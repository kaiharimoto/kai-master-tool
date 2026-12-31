//! `desk_ai_say` (`OperatorOperate.aiSay`): Claude's turn in the conversation of the panel, or in a new one.
//!
//! It is Claude's and says so, it never takes what the person is writing, and Ai answers it under the person's own settings,
//! as it answers them. The panel is never switched under the person and nothing is queued: while Ai answers, nobody else speaks.
//! Between the turn and its answer its hold is written, so that what Ai says of it cannot be acted on before it was read.

use neue_core::ai::tool_spec;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::operator::operator_codes;
use neue_core::stored::generated::AiPrefs;
use neue_pages::ai::claude;

use super::crew::SWARM;
use super::{Operated, late, shell_refusal, trimmed};
use crate::center::Center;
use crate::window::Late;

/// `SAY_CAP`.
pub(super) const SAY_CAP: usize = 4_000;

const BUSY: &str = "Ai is answering in the panel now: one speaker at a time. desk_wait for its answer, then speak.";

/// Whether Claude may talk with Ai as its settings stand.
fn talks(ai: &AiPrefs) -> Result<(), String> {
    if !ai.enabled {
        return Err("Ai is off in this app.".to_string());
    }
    shell_refusal(ai, "Talking with Ai", &[]).map_or(Ok(()), Err)
}

impl Center {
    pub(super) fn say(&self, input: &Object) -> Operated {
        let words = trimmed(input, "words").ok_or("words is required.")?.to_string();
        if kotlin::length(&words) > SAY_CAP {
            return Err(format!("At most {SAY_CAP} characters a turn."));
        }
        let fresh = tool_spec::bool(input, "new") == Some(true);
        let asked = trimmed(input, "conversation").map(str::to_string);
        // Its hold is written before Ai answers: with nowhere to write it, no turn is taken.
        let unread = self.letters().unread();
        let may = self.window().does(move |host| {
            talks(&host.app.settings().ai)?;
            if let Some(why) = unread {
                return Err(format!("Not said: {why}"));
            }
            let open = claude::open(&host.app);
            if open.running {
                return Err(operator_codes::say(operator_codes::BUSY, BUSY));
            }
            Ok(open)
        });
        let open = may.map_err(late)??;
        let there = if fresh {
            // A campaign's units are in no view, and go on.
            let mut working = self.runs().map(|runs| runs.working()).unwrap_or_default();
            working.retain(|conversation| !conversation.starts_with(SWARM));
            if !working.is_empty() {
                let working = working.join(", ");
                return Err(format!("Not said: a crew is working ({working}), and a new conversation would stop it."));
            }
            None
        } else {
            let (id, word) = open.conversation.ok_or("No conversation is open in the panel: send new: true.")?;
            if let Some(asked) = asked.filter(|asked| *asked != id) {
                return Err(format!(
                    "Conversation {asked} is not the one open in the panel ({id}): the owner's panel is never switched under \
                     them. Send new: true, or speak in {id}."
                ));
            }
            // Only when Ai's answer could still reach Claude: judged as that answer will be.
            if let Some(why) = self.may_turn(word) {
                return Err(why);
            }
            Some(id)
        };
        let turn = self.window().does(move |host| {
            let open = claude::open(&host.app);
            if open.running {
                return Err(operator_codes::say(operator_codes::BUSY, BUSY));
            }
            // What was looked at a moment ago: the person may have opened another since.
            if there.is_some() && there != open.conversation.map(|(id, _)| id) {
                return Err("Not said: another conversation was opened in the panel just now.".to_string());
            }
            let turn = claude::says(&mut host.app, &words, fresh);
            host.invalidate();
            turn.ok_or_else(|| "Not said: Ai has no connection in the panel, or it began to answer.".to_string())
        });
        let turn = turn.map_err(late)??;
        let (id, at) = (turn.conversation, turn.at);
        if turn.begun
            && let Some(runs) = self.runs()
        {
            runs.begun_here(&id);
        }
        // Written before Ai's answer can be read anywhere.
        if !self.hold_turn(&id, at) {
            return Err(format!(
                "Said in conversation {id}, but Ai does not answer it: your inbox could not keep its hold."
            ));
        }
        let answers = id.clone();
        let begun = self.window().does(move |host| {
            // Asked again: the person may have turned Ai off since, or chosen a connection with a shell of its own.
            let begun = talks(&host.app.settings().ai).and_then(|()| claude::answers(&mut host.app, &answers));
            host.invalidate();
            begun
        });
        let begun = match begun {
            // Whether it began is not known. One that did ends its hold as it ends; else the next launch does.
            Err(why @ Late::Unended) => return Err(format!("Said in conversation {id}. {}", late(why))),
            Err(Late::Unbegun) => Err("the app's window did not answer.".to_string()),
            Ok(begun) => begun,
        };
        if let Err(why) = begun {
            self.turn_ended(&id, at, &why);
            return Err(format!(
                "Said in conversation {id}, but Ai did not begin: {why} Its hold ends with the notice in your inbox."
            ));
        }
        self.says(&format!("Claude at your desk said a turn in conversation {id}"));
        Ok(format!(
            "Said in conversation {id} as turn {at}. Ai answers under the person's own tiers; its answer comes to your \
             inbox as ai_reply with replyTo {at} (desk_wait). Until you read it, Keep, a crew's Start and the owner's own moves \
             wait."
        ))
    }
}
