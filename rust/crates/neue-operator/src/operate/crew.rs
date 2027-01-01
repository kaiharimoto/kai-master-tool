//! `desk_crew`: a crew started, stopped, taken up again or answered in the person's name, a crew's write kept or undone, and
//! Heavy Swarm's drafts decided, through the person's own functions ([`CrewRuns`], [`CrewWrites`]) and past every gate they pass.

use std::cell::Cell;
use std::sync::Arc;

use neue_core::ai::crew::crew_form::{self, Fields};
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::proven_alone;
use neue_core::ai::crew::run_profile::{self, RunProfile};
use neue_core::ai::evidence::ledger;
use neue_core::ai::swarm::keep::draft::{self, Draft};
use neue_core::ai::swarm::keep::keep_journal::{self, JournalEntry, JournalOutcome};
use neue_core::ai::swarm::{campaign, swarm_paths};
use neue_core::ai::web::one_line;
use neue_core::ai::{operator_words, tool_spec, tool_tiers};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::operator::{claude_channel, decision_log, operator_codes, operator_keep};
use neue_pages::ai::{AiState, claude};
use neue_pages::webs::Webs;

use super::say::SAY_CAP;
use super::{Operated, shell_refusal, trimmed};
use crate::center::Center;
use crate::desk::{CrewRuns, CrewWrites};
use crate::tools::crew_ended;

/// `RUNS`: the calls that begin a run of Ai's.
const RUNS: [&str; 3] = ["start", "open", "resume"];
const NO_CREWS: &str = "No crew runs in this app: nothing was done.";
const NO_SWARM: &str = "Heavy Swarm does not run in this app: nothing was decided.";
/// Whose a keep or an undo is, as the crew's record says it; `decision_log::crew` goes by its first word.
const BY_CLAUDE: &str = "Claude, for you at the desk";
/// How much of Claude's own why is kept with a crew's write.
const WHY: usize = 300;
/// How a write kept unverified says so in its journal (`OperatorKeep`).
const UNVERIFIED: &str = "read, not verified";

/// Whose a decision is and on what it rests (`by`, the app's own words), then why Claude made it: in quotation marks, so that its words are
/// never taken for what the app proved.
fn in_its_words(by: &str, input: &Object) -> String {
    let Some(why) = trimmed(input, "why") else { return by.to_string() };
    // With its commas and apostrophes, and no mark of its own that could end the quotation.
    let why = one_line::flat(why, WHY).replace(['"', '\u{201c}', '\u{201d}'], "");
    format!("{by} \u{2014} \u{201c}{why}\u{201d}")
}

fn needs<'a>(input: &'a Object, key: &str, words: &str) -> Result<&'a str, String> {
    tool_spec::string(input, key).ok_or_else(|| words.to_string())
}

/// A call names what it decides, and one thing alone (B1517).
pub(super) fn names_one(input: &Object) -> Result<(), String> {
    let decides = trimmed(input, "op").is_some_and(|op| ["keep", "undo", "hold"].contains(&op));
    let both = ["campaign", "conversation"].iter().all(|key| tool_spec::string(input, key).is_some());
    if decides && both { Err("name one: a campaign or a conversation".to_string()) } else { Ok(()) }
}

/// Where a crew's question, its answer or a run is the app's and none is here.
fn runs(center: &Center) -> Result<Arc<dyn CrewRuns>, String> {
    center.runs().ok_or_else(|| NO_CREWS.to_string())
}

/// `Swarms.PREFIX`: a Heavy Swarm unit's conversation.
pub(crate) const SWARM: &str = "swarm-";

impl Center {
    pub(super) fn crew(&self, input: &Object) -> Operated {
        let op = needs(input, "op", "op is required.")?;
        let conversation = |words: &str| needs(input, "conversation", words);
        // What begins a run waits for the person to turn Ai on; a stop, an answer and a review never do.
        if RUNS.contains(&op) {
            self.in_window(|host| {
                if host.app.settings().ai.enabled {
                    Ok(String::new())
                } else {
                    Err("Ai is off in this app.".to_string())
                }
            })?;
        }
        match op {
            "start" => self.start_crew(input),
            "stop" => {
                let c = conversation("stop needs a conversation.")?;
                let crews = runs(self)?;
                if !crews.has(c) {
                    return Err(format!("No crew {c} is open in the app: nothing to stop."));
                }
                let ended = crew_ended(&self.files()?, c);
                crews.stop(c);
                // Said of one that had ended, "Stopping" would be read as though it had worked until now (B1770).
                Ok(if ended {
                    format!("Crew {c} had ended already: there was nothing to stop. desk_runs {c} says how it ended.")
                } else {
                    format!("Stopping crew {c}.")
                })
            }
            "open" => {
                let c = conversation("open needs a conversation.")?;
                let crews = runs(self)?;
                self.no_shell("Taking a crew up again", crews.begun_on(c, None)?)?;
                if crews.has(c) {
                    return Ok(format!("Crew {c} is already open in the app."));
                }
                // Its log read back as the app left it, without changing the panel's conversation.
                crews.restore(c);
                if !crews.has(c) {
                    let waiting = self.crews().map_or(0, |writes| writes.of(c).iter().filter(|w| w.pending()).count());
                    let waits = match waiting {
                        0 => String::new(),
                        1 => " One write of its waits for its Keep or Undo.".to_string(),
                        n => format!(" {n} writes of its wait for their Keep or Undo."),
                    };
                    return Ok(format!(
                        "Crew {c} is over: nothing of it goes on.{waits} desk_runs {c} brief:true shows it."
                    ));
                }
                Ok(format!(
                    "Crew {c} taken up again: tasks the app closed under go on when its profile says so, else wait for resume. \
                     desk_runs {c} brief:true shows them."
                ))
            }
            "resume" => {
                let c = conversation("resume needs a conversation.")?;
                let task = needs(input, "task", "resume needs a task.")?;
                let crews = runs(self)?;
                self.no_shell("Resuming a task", crews.begun_on(c, Some(task))?)?;
                crews.resume(c, task)?;
                Ok(format!("Resumed {task} in {c}."))
            }
            "say" => self.speaks(input),
            "answer" => {
                let id = needs(input, "row", "answer needs a row.")?;
                let yes = tool_spec::bool(input, "yes").ok_or("answer needs yes (true or false).")?;
                let asked = runs(self)?.answer(id, yes).ok_or_else(|| format!("No question {id} in the tray."))?;
                Ok(format!("Answered {} to {}: {}", if yes { "yes" } else { "no" }, asked.who, asked.title))
            }
            "keep" | "undo" | "hold" => self.decide(op, input),
            _ => Err(format!("No op {op}.")),
        }
    }

    /// Claude's words to a crew while it works: a note, read at its next step, which gives nobody leave to do more than they were
    /// started with. A root that does not answer now is spoken to with `desk_ai_say`, whose answer comes back.
    fn speaks(&self, input: &Object) -> Operated {
        let c = needs(input, "conversation", "say needs a conversation.")?.to_string();
        let words = trimmed(input, "words").ok_or("say needs words.")?;
        if kotlin::length(words) > SAY_CAP {
            return Err(format!("At most {SAY_CAP} characters a note."));
        }
        let task = trimmed(input, "task").unwrap_or(crew_log::ROOT);
        let crews = runs(self)?;
        if !crews.has(&c) {
            return Err(format!("No crew {c} is open in the app: nobody would read it."));
        }
        if task == crew_log::ROOT {
            let of = c.clone();
            let answers = self.window().does(move |host| {
                let open = claude::open(&host.app);
                open.running && open.conversation.is_some_and(|(id, _)| id == of)
            });
            if !answers.map_err(super::late)? {
                return Err(format!(
                    "The root of {c} does not answer now, so it would not read a note: speak with desk_ai_say, or name a task."
                ));
            }
        }
        let (said, moved) = crews.moves(&c);
        if let Some(why) = claude_channel::may_note(&said, &moved) {
            return Err(why);
        }
        crews.say(&c, task, words)?;
        Ok(format!(
            "Said to {task} in {c}. It is told of it with its next tool's answer, and reads it as a note: what it may do stays as \
             it was started. desk_runs {c} shows what follows."
        ))
    }

    /// A crew begun in the person's name, its profile read as their own Start reads its dialog: Study's scope is the deck open in
    /// the builder and its web's notes, and Study with none open is refused.
    fn start_crew(&self, input: &Object) -> Operated {
        let brief = needs(input, "brief", "start needs a brief.")?.to_string();
        self.no_shell("A crew", Vec::new())?;
        let preset = tool_spec::string(input, "preset").unwrap_or(run_profile::LOOK_ONLY).to_string();
        if !run_profile::PRESETS.contains(&preset.as_str()) {
            return Err(format!("No preset {preset}: {}.", run_profile::PRESETS.join(", ")));
        }
        let crews = runs(self)?;
        let usual = run_profile::preset(&preset, tool_tiers::ASK, None, None).budget.minutes;
        let form = Fields {
            brief: brief.clone(),
            preset: preset.clone(),
            kind: run_profile::CLOCK.to_string(),
            minutes: tool_spec::int(input, "minutes").unwrap_or(usual).to_string(),
            dollars: String::new(),
            deck: None,
            deck_web: None,
            write_effects: tool_tiers::ASK.to_string(),
            effects_cards: String::new(),
            inside_only: tool_spec::bool(input, "inside_only") == Some(true),
        };
        let parts = tool_spec::strings(input, "parts");
        let read = self.window().does(move |host| {
            let app = &mut host.app;
            let deck = app.builder.deck_id.clone();
            let web =
                app.held::<Webs>().and_then(|webs| webs.library().web_of(deck.as_deref())).map(|web| web.id.clone());
            let study = form.preset == run_profile::STUDY;
            let form = Fields { deck_web: web.filter(|_| deck.is_some()), deck, ..form };
            let profile = crew_form::read(&form, false, false).map_err(|why| {
                format!("Not started: {why}{}", if study { " Open the deck in the builder first." } else { "" })
            })?;
            let profile = RunProfile { parts, ..profile }.sanitised();
            if app.with(|ai: &mut AiState, _| ai.running()) {
                return Err("Ai is answering in the panel now: start the crew when it has finished.".to_string());
            }
            let named = |id: &str| {
                let open = app.builder.deck_id.as_deref() == Some(id);
                open.then(|| app.builder.name.clone())
            };
            let may = profile.may_change(&named);
            // The deck its root finds open: what was open before, or what Claude itself brought in a moment ago (B1768).
            let on = app.builder.deck_id.as_deref().map(|id| {
                format!("the deck open in the builder is {} ({id})", one_line::quoted(&app.builder.name, 80))
            });
            Ok((profile, may, on.unwrap_or_else(|| "no saved deck is open in the builder".to_string())))
        });
        let (profile, may, on) = read.map_err(super::late)??;
        // A new crew's start opens a new conversation, which stops the one in view: never while a crew works. A campaign's units
        // are in no view, and go on; were they counted, no crew could be started for as long as a campaign runs.
        let mut working = crews.working();
        working.retain(|conversation| !conversation.starts_with(SWARM));
        if !working.is_empty() {
            return Err(format!(
                "Not started: a crew is working ({}), and starting another would stop it. Wait for its end (desk_wait), or \
                 stop it first.",
                working.join(", ")
            ));
        }
        // On this thread: it waits for the window.
        let id = crews.start(&brief, &profile, operator_words::BY).map_err(|why| format!("Not started: {why}"))?;
        let budget = profile.budget.words();
        self.says(&format!("Claude at your desk started a crew ({preset}, {budget})"));
        let reads = if profile.inside_only { " It reads nothing from outside the app." } else { "" };
        Ok(format!(
            "Started a crew under '{preset}' with a budget of {budget}, in conversation {id}; {on}; it may change {may}.{reads} \
             It ends with its work, at that time, at a provider's limit or by a stop; no sum in dollars is set for it. desk_wait \
             tells you when it ends."
        ))
    }

    /// No run on a connection whose app has a shell of its own: neither one a run begun now would use, nor one that what is taken up
    /// again `began` on.
    fn no_shell(&self, what: &'static str, began: Vec<String>) -> Result<(), String> {
        self.in_window(move |host| shell_refusal(&host.app.settings().ai, what, &began).map_or(Ok(String::new()), Err))
            .map(drop)
    }

    fn decide(&self, op: &str, input: &Object) -> Operated {
        let n = tool_spec::int(input, "n").ok_or_else(|| format!("{op} needs n."))?;
        if let Some(campaign) = tool_spec::string(input, "campaign") {
            return self.draft(op, campaign, n, tool_spec::string(input, "why").unwrap_or_default());
        }
        if op == "hold" {
            return Err("hold is for a Heavy Swarm draft: it needs a campaign.".to_string());
        }
        let conversation = tool_spec::string(input, "conversation")
            .ok_or_else(|| format!("{op} needs a campaign (Heavy Swarm) or a conversation (a crew's write)."))?;
        let writes = self.crews().ok_or(NO_CREWS)?;
        let write = writes.of(conversation).into_iter().find(|w| w.n == n);
        // What it was, and for one that is decided which way: a number alone says neither (B1770).
        if let Some(write) = write.as_ref().filter(|w| !(w.pending() || op == "undo" && proven_alone::undoable(w))) {
            return Err(format!(
                "Write {n} of {conversation} is decided already: {}{}. Nothing here decides it again.",
                write.state,
                if kotlin::is_blank(&write.why) {
                    String::new()
                } else {
                    format!(", {}", one_line::flat(&write.why, 120))
                }
            ));
        }
        let what = write
            .map(|w| format!(", of which {} said {}", w.tool, one_line::quoted(&w.words, 160)))
            .unwrap_or_default();
        if op == "undo" {
            // Without a word of whose it is, the record reads as the person's own no (B1800).
            writes.undo(conversation, n, &in_its_words(BY_CLAUDE, input))?;
            return Ok(format!("Undid write {n} of {conversation}{what}."));
        }
        let why = self.kept_for(&*writes, conversation, n)?;
        writes.keep(conversation, n, &in_its_words(&why, input))?;
        let read =
            if why.contains(UNVERIFIED) { ": read, not verified \u{2014} no check stands behind it." } else { "." };
        Ok(format!("Kept write {n} of {conversation}{what}{read} A write is decided once."))
    }

    /// What a Keep of a crew's write rests on, as its journal says it. One that read from outside the app, or in a conversation
    /// this desk does not know, is judged by its proofs, and only once Claude read it.
    fn kept_for(&self, writes: &dyn CrewWrites, conversation: &str, n: i32) -> Result<String, String> {
        let plain = BY_CLAUDE.to_string();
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

    /// A Heavy Swarm draft decided by the person's hand, said as Claude's: its gates run as they do for the person. One that read
    /// from outside the app is kept only when the app has verified it and Claude has read it.
    fn draft(&self, op: &str, campaign: &str, n: i32, why: &str) -> Operated {
        let to = match op {
            "keep" => JournalOutcome::Kept,
            "hold" => JournalOutcome::Held,
            _ => JournalOutcome::Undone,
        };
        let files = self.files()?;
        let at = format!("ai/{}", swarm_paths::journal(campaign));
        let known =
            |text: &str| Some(keep_journal::read(Some(text))).filter(|all| !all.is_empty() || kotlin::is_blank(text));
        let all = files.deciding(&at, "deciding this draft", known)?.unwrap_or_default();
        let entry = all.iter().find(|e| e.n == n).ok_or_else(|| format!("No entry {n}."))?;
        let draft = files.text(&format!("ai/{}", swarm_paths::draft(campaign, &entry.draft)));
        let draft = draft::read(draft.as_deref());
        let mut why = why.to_string();
        if let Some(d) = draft.as_ref().filter(|d| op == "keep" && d.outside_sourced()) {
            let verdict = operator_keep::swarm_draft(d, &self.prints(&d.deck)?);
            if !verdict.ok {
                return Err(verdict.said());
            }
            let targets = [format!("campaign:{campaign}")];
            if let Some(why) = operator_keep::read_first(&targets, entry.at, &self.calls_kept()) {
                return Err(operator_codes::say(operator_codes::LAW, why));
            }
            let journal = verdict.journal();
            let both = [why.as_str(), &journal].into_iter().filter(|w| !kotlin::is_blank(w));
            why = both.collect::<Vec<_>>().join(" \u{2014} ");
        }
        if let Some(law) = self.draft_law(&all, entry, draft.as_ref(), to) {
            return Err(law);
        }
        // Where it read from is not known: never kept as one that read nothing from outside.
        if op == "keep" && draft.is_none() {
            return Err(format!("Not kept: the draft of entry {n} is gone, or could not be read just now."));
        }
        // Judged again once it is its turn: another decision may take minutes, and the person may decide meanwhile.
        let refused = Cell::new(false);
        let law = || {
            let why = match files.deciding(&at, "deciding this draft", known) {
                Ok(all) => {
                    let draft = files.text(&format!("ai/{}", swarm_paths::draft(campaign, &entry.draft)));
                    self.draft_law(&all.unwrap_or_default(), entry, draft::read(draft.as_deref()).as_ref(), to)
                }
                Err(why) => Some(why),
            };
            refused.set(why.is_some());
            why
        };
        let said = self.runs().ok_or(NO_SWARM)?.reverse((campaign, n), to, &why, &law);
        if refused.get() { Err(said) } else { Ok(said) }
    }

    /// `swarmLaw(all, e, d, to)`: the 30-day law on deciding the draft of `e`, by the campaign's journal and by a Keep of the
    /// person's that still waits to land, which is on the draft and in no journal yet. Why not, in words.
    fn draft_law(
        &self,
        all: &[JournalEntry],
        e: &JournalEntry,
        draft: Option<&Draft>,
        to: JournalOutcome,
    ) -> Option<String> {
        let waits = draft.and_then(|d| d.decided.as_ref()).filter(|decided| decided.reverses.is_some());
        let mut all = all.to_vec();
        all.extend(waits.map(|decided| JournalEntry { n: e.n, ..decided.clone() }));
        let decided = decision_log::swarm(&all, &format!("ai/{}", swarm_paths::journal(&e.campaign)));
        decision_log::swarm_refusal(&e.draft, to.word(), &decided, self.at()).map(|law| law.said())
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
                app.library.as_deref().and_then(|library| neue_store::decks::by_id(library, &deck).ok()).flatten();
            let deck = stored.map(|stored| stored.entry.deck).filter(|deck| !deck.main.is_empty());
            let find = |id| app.builder.cards.by_id(id);
            deck.map_or_else(Vec::new, |d| vec![ledger::fingerprint(&d, Some(&find)), ledger::fingerprint_v1(&d)])
        });
        prints.map_err(super::late)
    }
}
