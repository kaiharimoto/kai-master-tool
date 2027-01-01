//! A campaign that stops for the day at an amount the person set ([`day_stop`], IMPROVEMENTS 122). At it nobody is asked: no unit, not the
//! advisor, not the planner; what is at work is cut and queued again with its draft. The next day it goes on by itself.
//!
//! What the units at work have spent so far counts, not only what ended: six of them work for an hour. They are looked at once a step, while
//! it is paused too, since a pause leaves them to finish, and between the calls a step waits for. The calls under way as it is reached are
//! paid for, so it goes past the amount by those, and by what the units spend while a step waits for the planner or the advisor.

use neue_core::ai::chat::Usage;
use neue_core::ai::providers::prices;
use neue_core::ai::swarm::campaign::{Campaign, PAUSED};
use neue_core::ai::swarm::campaign_log::CampaignEntry;
use neue_core::ai::swarm::day_stop::{self, DayStop};
use neue_core::ai::usage::spend;
use neue_core::stored::generated::AiConnection;

use super::{Swarms, held};
use crate::remote::kept;

/// What `used` on `connection` cost, at list prices: none for a plan's answer, where not `by_key`, and none where it is not known.
pub(super) fn dollars_of((connection, by_key): (&AiConnection, bool), used: &Usage, unpriced: bool) -> Option<f64> {
    if spend::is_plan(&connection.provider) && !by_key {
        return None;
    }
    let price = prices::of_connection(&connection.provider, connection.base_url.as_deref(), &connection.model);
    used.cost_usd.or_else(|| price.filter(|_| !unpriced).map(|p| prices::cost(p, used)))
}

impl Swarms {
    /// The amount a day at which `campaign` stops; none where the person set none.
    ///
    /// # Errors
    ///
    /// Its file is there and does not read: nothing is asked for the campaign until it is set again.
    pub fn day_stop(&self, campaign: &str) -> Result<Option<DayStop>, String> {
        let text = kept(&*self.0.files, &day_stop::path(campaign))?;
        day_stop::read(text.as_deref()).map_err(str::to_string)
    }

    /// **The person's own**: the amount set, or taken off with none. It holds from the next step on.
    ///
    /// # Errors
    ///
    /// It was not written down: it is as it was.
    pub fn stops_at(&self, campaign: &str, stop: Option<DayStop>) -> Result<(), String> {
        {
            let _writing = held(&self.0.writing);
            let text = stop.map(|stop| day_stop::write(&stop)).transpose().map_err(|why| why.what)?;
            self.0.files.write(&day_stop::path(campaign), text.as_deref())?;
        }
        self.0.home.changed();
        Ok(())
    }

    fn is_paused(&self, c: &Campaign) -> bool {
        self.view(&c.id).state == PAUSED
    }

    /// Whether a unit of `c` is at work.
    pub(super) fn has_units(&self, c: &Campaign) -> bool {
        held(&self.0.units).values().any(|u| u.campaign == c.id)
    }

    /// What is known to be spent today: what its log has, and what its units at work have come to so far.
    fn spent_today(&self, c: &Campaign) -> f64 {
        let day = self.0.home.local(self.now()).day;
        let logged = self.view(&c.id).spent.get(&day).copied().unwrap_or(0.0);
        let units: Vec<_> = held(&self.0.units).values().filter(|u| u.campaign == c.id).cloned().collect();
        let known = self.connections();
        let so_far = units.iter().filter_map(|u| {
            let writer = u.draft().writer;
            let on = known.iter().find(|k| k.id == writer.connection)?;
            let on = AiConnection { model: writer.model.clone(), ..on.clone() };
            let crew = self.0.crews.of(&u.conversation).snapshot();
            dollars_of((&on, self.0.crews.traces().by_key(&on)), &crew.spent, crew.unpriced)
        });
        logged + so_far.sum::<f64>()
    }

    /// Whether nobody is asked for `c` any more today, its units at work counted. One whose amount does not read asks nobody either.
    pub(super) fn day_is_over(&self, c: &Campaign) -> bool {
        match self.day_stop(&c.id) {
            Ok(None) => false,
            Ok(Some(stop)) => stop.is_reached(self.spent_today(c)),
            Err(_) => true,
        }
    }

    /// Whether `c` has come to its amount, its units at work counted, or the amount does not read: they are cut then, and the person is told
    /// once a day.
    ///
    /// # Errors
    ///
    /// That it stopped is in no log. Its units are cut all the same.
    pub(super) fn day_ends(&self, c: &Campaign) -> Result<bool, String> {
        let words = match self.day_stop(&c.id) {
            Ok(Some(stop)) if stop.is_reached(self.spent_today(c)) => {
                format!("{}.", stop.words(true, self.is_paused(c)))
            }
            Ok(_) => return Ok(false),
            Err(why) => why,
        };
        self.cuts_units(c);
        let day = self.0.home.local(self.now()).day;
        if !day_stop::is_said(&self.log_known(&c.id)?, &words, &|at| self.0.home.local(at).day == day) {
            self.append(&c.id, CampaignEntry { why: words.clone(), ..self.entry(day_stop::SAID) })?;
            self.0.home.tells(&format!("{}. {words}", c.name));
        }
        Ok(true)
    }

    fn cuts_units(&self, c: &Campaign) {
        let units: Vec<_> = held(&self.0.units).values().filter(|u| u.campaign == c.id).cloned().collect();
        for unit in units {
            self.0.crews.cut(&unit.conversation);
        }
    }

    /// The day's spending against its line, with what is said of the amount at which it stops, where there is one.
    pub(super) fn day_words(&self, c: &Campaign, spent: String) -> String {
        match self.day_stop(&c.id) {
            Ok(None) => spent,
            Ok(Some(stop)) => format!("{spent}. {}", stop.words(self.day_is_over(c), self.is_paused(c))),
            Err(why) => format!("{spent}. {why}"),
        }
    }
}
