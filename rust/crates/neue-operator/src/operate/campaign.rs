//! `desk_campaign`: a Heavy Swarm campaign started, paused, gone on with, ended or marked for the person ([`CampaignRuns`]).
//!
//! What the person decided of it is read off its own log and stands for thirty days ([`campaign_seat`]). Turning Heavy Swarm on is
//! theirs alone: nothing here does anything but pause and end while it is off.

use std::sync::Arc;

use neue_core::ai::swarm::campaign::{self, Campaign, RUNNING, STOPPED};
use neue_core::ai::swarm::campaign_log::{self, CampaignEntry};
use neue_core::ai::swarm::steer;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::operator::campaign_seat::{self, Stands};
use neue_core::operator::operator_lock::Refusal;
use neue_core::operator::{decision_log, operator_reach};
use neue_pages::shell::Note;

use super::{Operated, late, trimmed};
use crate::center::Center;
use crate::desk::CampaignRuns;
use crate::files::Files;

/// The most of Claude's own words beside what it does.
const WHY_CAP: usize = 400;
const DECIDING: &str = "deciding on this campaign";
const OFF: &str = "Heavy Swarm is off in this app: turning it on is kai's (Settings \u{203a} Ai).";
const NOT_HERE: &str = "Heavy Swarm does not run in this app: nothing was done.";

/// A campaign as its files say it now.
struct Kept {
    campaign: Campaign,
    log: Vec<CampaignEntry>,
    source: String,
}

impl Kept {
    fn stands(&self) -> Stands<'_> {
        Stands { campaign: &self.campaign, log: &self.log, source: &self.source }
    }

    fn state(&self) -> &'static str {
        campaign_log::fold(&self.log, &|_| String::new()).state
    }
}

/// `id`'s, or none where there is none. One whose log does not read is refused: what the person decided of it is not known.
fn kept(files: &Files, id: &str) -> Result<Option<Kept>, String> {
    let of = |name: &str| format!("ai/swarm/{id}/{name}");
    let Some(campaign) = campaign::read(files.text(&of("campaign.json")).as_deref()).filter(|c| c.id == id) else {
        return Ok(None);
    };
    let source = of("log.jsonl");
    let known = |text: &str| Some(campaign_log::read(Some(text))).filter(|log| !log.is_empty());
    // One that is gone tells as little of what was decided as one that does not read.
    let unread = || decision_log::unread(&source, DECIDING).said();
    let log = files.deciding(&source, DECIDING, known)?.ok_or_else(unread)?;
    Ok(Some(Kept { campaign, log, source }))
}

fn allowed(why: Option<Refusal>) -> Result<(), String> {
    why.map_or(Ok(()), |why| Err(why.said()))
}

impl Center {
    pub(super) fn campaign(&self, input: &Object) -> Operated {
        let op = trimmed(input, "op").ok_or("op is required.")?;
        let runs = self.runs().and_then(|runs| runs.campaigns());
        if !["pause", "end", "parts"].contains(&op) {
            let on = self.window().does(|host| {
                let ai = &host.app.settings().ai;
                ai.enabled && ai.heavy_swarm
            });
            if !on.map_err(late)? {
                return Err(OFF.to_string());
            }
        }
        let runs = runs.ok_or(NOT_HERE)?;
        let why = trimmed(input, "why").unwrap_or_default();
        if kotlin::length(why) > WHY_CAP {
            return Err(format!("At most {WHY_CAP} characters of why."));
        }
        if op == "start" {
            return self.starts_campaign(&*runs, input, why);
        }
        let id = trimmed(input, "campaign").ok_or_else(|| format!("{op} needs a campaign (desk_runs lists them)."))?;
        let id = Some(id).filter(|id| crate::tools::safe_id(id)).ok_or("That is no campaign's id.")?;
        let it = kept(&self.files()?, id)?.ok_or_else(|| format!("No campaign {id} on this desk."))?;
        let (c, state, now) = (&it.campaign, it.state(), self.at());
        let led = campaign_seat::led(why);
        match op {
            "parts" => Ok(parts(&runs, &it)),
            _ if state == STOPPED => Err(format!("Campaign {id} has ended for good.")),
            "pause" => {
                if state != RUNNING {
                    return Err(format!("Campaign {id} is paused already."));
                }
                runs.pause(id, &led)?;
                self.shows(format!("Claude paused {}.", c.name));
                Ok(format!(
                    "Paused {id} ({}): what is under way ends, and nothing new begins. op go_on takes it up.",
                    c.name
                ))
            }
            "go_on" => {
                allowed(campaign_seat::going_on(&it.stands(), &runs.desk(), now))?;
                asks_no_shell(&*runs, Some(c), "Going on with a campaign")?;
                runs.go_on(id, &led)?;
                self.shows(format!("Claude went on with {}.", c.name));
                Ok(format!("Going on with {id} ({}). Your inbox hears of its pauses, its rests and its end.", c.name))
            }
            "end" => {
                allowed(campaign_seat::ending(&it.stands(), now))?;
                runs.end(id, &led)?;
                self.shows(format!("Claude ended {}.", c.name));
                Ok(format!("Ended {id} ({}) for good. What it drafted stays for review.", c.name))
            }
            "mark" => {
                let part = trimmed(input, "part").ok_or("mark needs a part (op parts lists them).")?;
                let mark = trimmed(input, "mark").ok_or("mark needs a mark.")?;
                allowed(campaign_seat::marking(&it.stands(), part, mark, now))?;
                let said = runs.mark(c, part, mark, &led);
                Ok(format!(
                    "{said} A part at rest is not woken by it: that is kai's mark, their Keep or another version of the deck."
                ))
            }
            _ => Err(format!("No op {op}.")),
        }
    }

    /// One begun in Claude's name on the deck named, or the one open in the builder: a deck that is saved, as the start card asks.
    fn starts_campaign(&self, runs: &dyn CampaignRuns, input: &Object, why: &str) -> Operated {
        let asked = trimmed(input, "deck").map(str::to_string);
        let deck = self.window().does(move |host| {
            let id =
                asked.or_else(|| host.app.builder.deck_id.clone()).ok_or("Open a saved deck first, or name one.")?;
            let library = host.app.library.as_deref().ok_or("The library is not open.")?;
            let stored =
                neue_store::decks::by_id(library, &id).map_err(|_| "The library could not be read just now.")?;
            stored.map(|stored| (id.clone(), stored.entry.name)).ok_or("There is no such deck in the library.")
        });
        let (deck, deck_name) = deck.map_err(late)?.map_err(str::to_string)?;
        let files = self.files()?;
        let mut all = Vec::new();
        for found in files.inside("ai/swarm").iter().filter(|f| f.folder) {
            all.extend(kept(&files, found.name())?.filter(|it| it.campaign.deck == deck));
        }
        if let Some(there) = all.iter().find(|it| it.state() != STOPPED) {
            let (id, state) = (&there.campaign.id, there.state());
            return Err(format!("{deck_name} has a campaign already: {id}, which is {state}. A deck has one."));
        }
        let stands: Vec<Stands<'_>> = all.iter().map(Kept::stands).collect();
        allowed(campaign_seat::starting(&deck, &stands, self.at()))?;
        asks_no_shell(runs, None, "A campaign")?;
        let name = trimmed(input, "name").unwrap_or(&deck_name);
        let c = runs.start(&deck, name, &campaign_seat::led(why)).map_err(|why| format!("Not started: {why}"))?;
        self.shows(format!("Claude started a Heavy Swarm campaign on {deck_name}."));
        Ok(format!(
            "Started campaign {} on {deck_name}, on the panel's own orders. It goes on until it is paused, day and night; its advisor \
             keeps or undoes what it writes, and kai can reverse each. Your inbox hears of its pauses, its rests and its end.",
            c.id
        ))
    }

    /// The person sees what was done for them, and still does in the morning: the note stays until it is dismissed.
    fn shows(&self, words: String) {
        self.says(&format!("Claude at your desk: a campaign: {}", words.split_whitespace().nth(1).unwrap_or_default()));
        // A window that does not answer shows no note: it is in the campaign's log and in this server's all the same.
        let _ = self.window().does(move |host| {
            host.app.notes.beside(Note::new(words).staying());
            host.invalidate();
        });
    }
}

/// No unit or advisor asked on a connection whose app has a shell of its own.
fn asks_no_shell(runs: &dyn CampaignRuns, c: Option<&Campaign>, what: &str) -> Result<(), String> {
    let all = runs.providers(c);
    if all.is_empty() {
        return Err("Ai has no connection in this app that such work could be asked on.".to_string());
    }
    let all: Vec<Option<&str>> = all.iter().map(|p| Some(p.as_str())).collect();
    operator_reach::shell_refusal(&all, what).map_or(Ok(()), Err)
}

/// Its parts by the ids a mark names, each with the mark on it.
fn parts(runs: &Arc<dyn CampaignRuns>, it: &Kept) -> String {
    let marks = steer::marks(&it.log);
    let line = |part: crate::desk::CampaignPart| {
        let mark = marks.iter().rfind(|m| m.target == part.id);
        let mark = mark.map(|m| format!(" \u{b7} marked {}", kotlin::lowercase(&m.mark))).unwrap_or_default();
        format!("- {}: {}{mark}\n", part.id, part.words)
    };
    let all: String = runs.parts(&it.campaign).into_iter().map(line).collect();
    format!(
        "{} ({}), {}. Its parts:\n{}",
        it.campaign.name,
        it.campaign.id,
        it.state(),
        if all.is_empty() { "none yet" } else { &all }
    )
}
