//! `desk_crew`: a crew's write kept or undone through the person's own review, and what a crew's run and Heavy Swarm's drafts
//! will be asked. The app's crews and campaigns run, but not by Claude's hand yet: what would start, stop, take up or answer one
//! is judged as far as it can be and then says so.

use neue_core::ai::crew::run_profile;
use neue_core::ai::evidence::ledger;
use neue_core::ai::swarm::campaign;
use neue_core::ai::swarm::keep::draft::{HELD, KEPT, UNDONE};
use neue_core::ai::swarm::keep::keep_journal;
use neue_core::ai::tool_spec;
use neue_core::json::Object;
use neue_core::operator::{decision_log, operator_codes, operator_keep};

use super::{Operated, shell_refusal, trimmed};
use crate::center::{Center, unknown};
use crate::desk::CrewWrites;

const NO_CREWS: &str =
    "Claude cannot do that to a crew from here yet: nothing was done. The person can, in Ai's panel.";
const NO_SWARM: &str =
    "Claude cannot decide a draft of Heavy Swarm from here yet: nothing was decided. The person can, in its journal.";
/// How a write kept unverified says so in its journal (`OperatorKeep`).
const UNVERIFIED: &str = "read, not verified";

fn needs<'a>(input: &'a Object, key: &str, words: &str) -> Result<&'a str, String> {
    tool_spec::string(input, key).ok_or_else(|| words.to_string())
}

impl Center {
    pub(super) fn crew(&self, input: &Object) -> Operated {
        let op = needs(input, "op", "op is required.")?;
        let conversation = |words: &str| needs(input, "conversation", words);
        match op {
            "start" => {
                needs(input, "brief", "start needs a brief.")?;
                self.no_shell("A crew")?;
                let preset = tool_spec::string(input, "preset").unwrap_or(run_profile::LOOK_ONLY);
                if !run_profile::PRESETS.contains(&preset) {
                    return Err(format!("No preset {preset}: {}.", run_profile::PRESETS.join(", ")));
                }
                Err(NO_CREWS.to_string())
            }
            "stop" => {
                conversation("stop needs a conversation.")?;
                Err(NO_CREWS.to_string())
            }
            "open" => {
                conversation("open needs a conversation.")?;
                self.no_shell("Taking a crew up again")?;
                Err(NO_CREWS.to_string())
            }
            "resume" => {
                conversation("resume needs a conversation.")?;
                needs(input, "task", "resume needs a task.")?;
                self.no_shell("Resuming a task")?;
                Err(NO_CREWS.to_string())
            }
            "answer" => {
                needs(input, "row", "answer needs a row.")?;
                tool_spec::bool(input, "yes").ok_or("answer needs yes (true or false).")?;
                Err(NO_CREWS.to_string())
            }
            "keep" | "undo" | "hold" => self.decide(op, input),
            _ => Err(format!("No op {op}.")),
        }
    }

    /// No run on a connection whose app has a shell of its own.
    fn no_shell(&self, what: &'static str) -> Result<(), String> {
        self.in_window(move |host| shell_refusal(&host.app.settings().ai, what).map_or(Ok(String::new()), Err))
            .map(drop)
    }

    fn decide(&self, op: &str, input: &Object) -> Operated {
        let n = tool_spec::int(input, "n").ok_or_else(|| format!("{op} needs n."))?;
        if let Some(campaign) = tool_spec::string(input, "campaign") {
            return self.draft(op, campaign, n);
        }
        if op == "hold" {
            return Err("hold is for a Heavy Swarm draft: it needs a campaign.".to_string());
        }
        let conversation = tool_spec::string(input, "conversation")
            .ok_or_else(|| format!("{op} needs a campaign (Heavy Swarm) or a conversation (a crew's write)."))?;
        let writes = self.crews().ok_or(NO_CREWS)?;
        if op == "undo" {
            writes.undo(conversation, n)?;
            return Ok(format!("Undid write {n} of {conversation}."));
        }
        let why = self.kept_for(&*writes, conversation, n)?;
        writes.keep(conversation, n, &why)?;
        let read =
            if why.contains(UNVERIFIED) { ": read, not verified \u{2014} no check stands behind it." } else { "." };
        Ok(format!("Kept write {n} of {conversation}{read}"))
    }

    /// What a Keep of a crew's write rests on, as its journal says it. One that read from outside the app, or in a conversation
    /// this desk does not know, is judged by its proofs, and only once Claude read it.
    fn kept_for(&self, writes: &dyn CrewWrites, conversation: &str, n: i32) -> Result<String, String> {
        let plain = "Claude, for you at the desk".to_string();
        // Kotlin takes one it does not find for a plain one, and one that did not read just then would be kept unjudged.
        let Some(write) = writes.of(conversation).into_iter().find(|w| w.n == n) else {
            return Err(format!("This crew has no write {n}, or its record does not read just now."));
        };
        let unknown = writes.unknown(conversation);
        if !write.tainted() && unknown.is_empty() {
            return Ok(plain);
        }
        let deck = write.resource.split_once(':').map_or(write.resource.as_str(), |(_, deck)| deck);
        let files = self.files()?;
        let proofs = ledger::read(files.text(&format!("ai/{}", ledger::path(deck))).as_deref());
        let verdict = operator_keep::crew_write(&write, &proofs, &self.prints(deck)?, &unknown);
        if !verdict.ok {
            return Err(verdict.said());
        }
        if let Some(why) = operator_keep::read_first(&[format!("crew:{conversation}")], write.at, &self.calls_kept()) {
            return Err(operator_codes::say(operator_codes::LAW, why));
        }
        Ok(verdict.journal())
    }

    /// A Heavy Swarm draft: the 30-day law over its journal, and then that no campaign is here to decide it.
    fn draft(&self, op: &str, campaign: &str, n: i32) -> Operated {
        let to = match op {
            "keep" => KEPT,
            "hold" => HELD,
            _ => UNDONE,
        };
        let at = format!("ai/swarm/{campaign}/journal.jsonl");
        let all = keep_journal::read(self.files()?.deciding(&at).map_err(|why| unknown(&why))?.as_deref());
        if let Some(entry) = all.iter().find(|e| e.n == n)
            && let Some(why) = decision_log::swarm_refusal(&entry.draft, to, &decision_log::swarm(&all, &at), self.at())
        {
            return Err(why.said());
        }
        Err(NO_SWARM.to_string())
    }

    /// `targetsOf(op, input)`: what a crew's or a campaign's call touches: its crew, its campaign and the campaign's deck.
    pub(super) fn targets(&self, input: &Object) -> Vec<String> {
        let mut out: Vec<String> = trimmed(input, "conversation").map(|c| format!("crew:{c}")).into_iter().collect();
        if let Some(c) = trimmed(input, "campaign") {
            out.push(format!("campaign:{c}"));
            let text = self.files().ok().and_then(|files| files.text(&format!("ai/swarm/{c}/campaign.json")));
            let deck = campaign::read(text.as_deref()).map(|c| c.deck).filter(|deck| !deck.is_empty());
            out.extend(deck.map(|deck| format!("deck:{deck}")));
        }
        out
    }

    /// `printsOf(deck)`: a saved deck's prints as it stands, the one of today and the one before it; none when it cannot be
    /// read.
    fn prints(&self, deck: &str) -> Result<Vec<String>, String> {
        let deck = deck.to_string();
        let prints = self.window().does(move |host| {
            let app = &host.app;
            let stored =
                app.library.as_ref().and_then(|library| neue_store::decks::by_id(library, &deck).ok()).flatten();
            let deck = stored.map(|stored| stored.entry.deck).filter(|deck| !deck.main.is_empty());
            let find = |id| app.builder.cards.by_id(id);
            deck.map_or_else(Vec::new, |d| vec![ledger::fingerprint(&d, Some(&find)), ledger::fingerprint_v1(&d)])
        });
        prints.map_err(super::late)
    }
}
