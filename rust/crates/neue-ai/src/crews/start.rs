//! A swarm the person starts (`CrewStart.kt`): what each kind of agent runs on as it resolves now, and the start itself, which
//! answers in words when nothing began, so that the brief is never lost. The routes are read again as it is pressed: what the
//! dialog showed may have moved, or not have come yet.
//!
//! Only the person's own press reaches [`Crews::start_swarm`], and Claude's at the desk for them: no tool, no action and no
//! prompt (`tests/person_law.rs`).

use neue_core::ai::crew::crew_form::{self, Fields};
use neue_core::ai::crew::routes::{self, Resolved};
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::kotlinx::Map;

use super::running::Crews;
use crate::remote::on_desk::Begins;

/// `routes`, `priced` and `plan`: what every kind of agent runs on now, and what that lets a budget count.
#[derive(Debug, Clone, PartialEq)]
pub struct Routed {
    /// Each role and what its route comes to, or why it comes to nothing.
    pub roles: Vec<(&'static str, Resolved)>,
    /// Every model has a price the app knows.
    pub priced: bool,
    /// One of them is a plan's command-line app.
    pub plan: bool,
}

impl Routed {
    /// `unrouted`: why no swarm can start on it: the first role whose route comes to nothing.
    #[must_use]
    pub fn unrouted(&self) -> Option<String> {
        self.roles.iter().find_map(|(role, to)| match to {
            Resolved::Not(why) => Some(format!("The {role}s' model: {why}")),
            Resolved::To(_) => None,
        })
    }

    /// `models`: each role that comes to a model, and which.
    #[must_use]
    pub fn models(&self) -> Vec<(String, String)> {
        let model = |(role, to): &(&'static str, Resolved)| match to {
            Resolved::To(to) => Some(((*role).to_string(), to.model.clone())),
            Resolved::Not(_) => None,
        };
        self.roles.iter().filter_map(model).collect()
    }
}

impl Crews {
    /// What each kind of agent runs on now; none with no connection set up. A provider's list of models may be read for it, so
    /// never on the frame's thread.
    #[must_use]
    pub fn routed(&self) -> Option<Routed> {
        let panel = self.0.app.panel()?;
        let on = |role: &&'static str| (*role, self.route(routes::role_of(role).as_ref(), &panel, None));
        let roles: Vec<(&'static str, Resolved)> = routes::ROLES.iter().map(on).collect();
        let (priced, plan) = {
            let all = roles.iter().map(|(_, to)| to.clone()).collect::<Vec<_>>();
            routes::budgetable_where(&panel, &all, &|on| self.0.traces.by_key(on))
        };
        Some(Routed { roles, priced, plan })
    }

    /// `changed`: the roles that run on another model than when the person last started `profile`: role, then, now.
    #[must_use]
    pub fn routes_moved(&self, profile: &str, now: &Routed) -> Vec<(String, String, String)> {
        routes::changed(&routes::read_seen(self.0.files.read(routes::SEEN_PATH).as_deref()), profile, &now.models())
    }

    /// Start, as the person pressed it: the routes resolved again, the form read by them, the conversation begun by the window.
    /// What the routes came to is kept only once it began.
    ///
    /// # Errors
    ///
    /// Why nothing was started, in words for the dialog, which stays open with its brief.
    pub fn start_swarm(&self, form: &Fields, begins: &dyn Begins) -> Result<RunProfile, String> {
        let routed = self.routed().ok_or("Set up a connection first.")?;
        if let Some(why) = routed.unrouted() {
            return Err(why);
        }
        let profile = crew_form::read(form, routed.priced, routed.plan)?;
        begins.begin(&form.brief, &profile)?;
        let mut seen = routes::read_seen(self.0.files.read(routes::SEEN_PATH).as_deref());
        let models = Map(routed.models());
        match seen.0.iter_mut().find(|(name, _)| *name == profile.name) {
            Some((_, was)) => *was = models,
            None => seen.0.push((profile.name.clone(), models)),
        }
        // Not kept, the next start only says less of what moved.
        if let Ok(text) = routes::write_seen(&seen) {
            let _ = self.0.files.write(routes::SEEN_PATH, Some(&text));
        }
        Ok(profile)
    }
}
