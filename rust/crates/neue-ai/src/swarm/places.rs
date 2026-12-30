//! The desk's places for units, which every campaign on it shares (B1408): how many are taken, and whose turn the next is.
//!
//! - **Counted by one look at a time** ([`Places::looks`]): two campaigns that looked in the same moment each took the last one.
//! - **By turn**: a campaign that found no place says so, and the next goes to whoever has fewest units at work, and of two alike to
//!   the one whose last began longer ago. One that has nothing to begin holds up nobody.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use neue_core::ai::swarm::campaign::Campaign;
use neue_core::ai::swarm::campaign_log::kinds;

use super::campaigns::TICK_MS;
use super::scheduler::CHECK;
use super::{Swarms, held};

/// How long a campaign's word that it found no place stands: some looks of its loop.
const WANTS_MS: i64 = 4 * TICK_MS;
/// How long one that had nothing to begin is taken for such: with every place taken it never looks far enough to know.
const IDLE_MS: i64 = 20 * TICK_MS;

#[derive(Default)]
pub(crate) struct Places {
    /// Held by whichever campaign fills them.
    pub looks: Mutex<()>,
    /// The units begun whose crews are not at work yet.
    begun: Mutex<BTreeSet<String>>,
    /// The campaigns that found no place, and when they last did.
    wants: Mutex<BTreeMap<String, i64>>,
    /// Those that had nothing to begin, and when.
    idle: Mutex<BTreeMap<String, i64>>,
}

/// A unit begun, until its crew is at work or it came to nothing.
pub(super) struct Begun(Swarms, String);

impl Drop for Begun {
    fn drop(&mut self) {
        self.0.works(&self.1);
    }
}

/// How many units a campaign has at work, and when its last began: the fewer and the longer ago, the sooner its turn.
type Turn = (usize, i64);

/// What a campaign may take of the desk's places, as it looks.
pub(super) struct Room {
    /// How many it counts, and how many are taken.
    pub lanes: usize,
    pub running: usize,
    mine: Turn,
    now: i64,
    others: Vec<Turn>,
    began: bool,
    /// It would have begun more.
    pub short: bool,
}

impl Room {
    /// Whether there is a place for it now, beside those whose turn is before its own.
    pub fn is(&mut self) -> bool {
        let before = self.others.iter().filter(|other| **other < self.mine).count();
        let is = self.lanes.saturating_sub(self.running) > before;
        self.short |= !is;
        is
    }

    /// A unit of its own was `begun`, or was not.
    pub fn takes(&mut self, begun: bool) {
        if begun {
            (self.running, self.mine, self.began) = (self.running + 1, (self.mine.0 + 1, self.now), true);
        }
    }

    /// How many it may choose for.
    pub fn free(&self) -> usize {
        self.lanes.saturating_sub(self.running)
    }
}

impl Swarms {
    /// The places as `c` finds them, of the `lanes` it counts.
    pub(super) fn room(&self, c: &Campaign, lanes: usize) -> Room {
        let (now, places) = (self.now(), &self.0.campaigns.places);
        let wants = held(&places.wants).clone();
        let mut running = held(&self.0.units).len() + held(&places.begun).len();
        let (mut mine, mut others) = ((0, 0), Vec::new());
        for o in self.all_campaigns() {
            let view = self.view(&o.id);
            running += view.running().filter(|u| u.kind == CHECK).count();
            let last = || self.log(&o.id).iter().rev().find(|e| e.kind == kinds::UNIT_BEGAN).map_or(0, |e| e.at);
            if o.id == c.id {
                mine = (view.running().count(), last());
            } else if wants.get(&o.id).is_some_and(|at| (0..=WANTS_MS).contains(&now.wrapping_sub(*at)))
                && self.may_step(&o)
            {
                others.push((view.running().count(), last()));
            }
        }
        Room { lanes, running, mine, now, others, began: false, short: false }
    }

    /// `c` has looked: whether it still wants a place, for the others' next look.
    pub(super) fn looked(&self, c: &Campaign, room: &Room) {
        let places = &self.0.campaigns.places;
        let (mut wants, mut idle) = (held(&places.wants), held(&places.idle));
        if !room.short {
            wants.remove(&c.id);
            if room.began {
                idle.remove(&c.id);
            } else {
                idle.insert(c.id.clone(), room.now);
            }
        } else if room.began || idle.get(&c.id).is_none_or(|at| !(0..=IDLE_MS).contains(&room.now.wrapping_sub(*at))) {
            idle.remove(&c.id);
            wants.insert(c.id.clone(), room.now);
        }
    }

    /// The unit called `unit` is begun, and counted from now on.
    pub(super) fn begins(&self, unit: &str) -> Begun {
        held(&self.0.campaigns.places.begun).insert(unit.to_string());
        Begun(self.clone(), unit.to_string())
    }

    /// Its crew is at work, and counted as that.
    pub(super) fn works(&self, unit: &str) {
        held(&self.0.campaigns.places.begun).remove(unit);
    }
}
