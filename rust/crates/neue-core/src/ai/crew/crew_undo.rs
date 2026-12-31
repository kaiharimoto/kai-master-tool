//! A playbook's write undone among the others of its review (B1448): the checks an entry got after it was written go with it. Rust's own.

use super::crew_review::{self, CrewWrite, EntryChange, PLAYBOOK, UNDONE, play, proves};
use super::proven_alone;
use crate::ai::playbook::playbook::Playbook;

/// `w` as an undo takes it back while the playbook stands as `now`: without the checks that went already, with an earlier write that they had
/// checked and that was undone (B1448).
fn what_is_left(all: &[CrewWrite], w: &CrewWrite, now: &Playbook) -> CrewWrite {
    let undone = |id: &str| {
        let earlier = |o: &&CrewWrite| o.n < w.n && o.state == UNDONE && o.kind == PLAYBOOK && o.path == w.path;
        all.iter().filter(earlier).any(|o| o.entries.iter().any(|c| c.id == id))
    };
    let stands =
        |c: &EntryChange| play(c.after.as_deref()).zip(now.entry(&c.id)).is_some_and(|(is, n)| is.check == n.check);
    let entries = w.entries.iter().filter(|c| !(proves(c) && !stands(c) && undone(&c.id)));
    CrewWrite { entries: entries.cloned().collect(), ..w.clone() }
}

/// The later writes that only proved what `w` wrote, and are taken back with it (B1448): those of which nothing stands in `left`, the playbook
/// once `w` is undone.
fn taken_along(all: &[CrewWrite], w: &CrewWrite, left: &Playbook) -> Vec<i32> {
    let of_it = |c: &EntryChange| w.entries.iter().any(|own| own.id == c.id);
    let gone = |c: &EntryChange| {
        proves(c) && !play(c.after.as_deref()).zip(left.entry(&c.id)).is_some_and(|(is, now)| is.check == now.check)
    };
    let later = |o: &&CrewWrite| {
        o.n > w.n && (o.pending() || proven_alone::proved(o)) && o.kind == PLAYBOOK && o.path == w.path
    };
    let along = all.iter().filter(later).filter(|o| o.entries.iter().any(of_it) && o.entries.iter().all(gone));
    along.map(|o| o.n).collect()
}

/// `w`, one of `all`, taken back while the playbook stands as `now`: the playbook then, and the numbers of the checks that went with it.
///
/// # Errors
///
/// Why not, in words ([`crew_review::undo_playbook`]).
pub fn playbook(all: &[CrewWrite], w: &CrewWrite, now: &Playbook) -> Result<(Playbook, Vec<i32>), String> {
    let left = crew_review::undo_playbook(&what_is_left(all, w, now), now)?;
    let along = taken_along(all, w, &left);
    Ok((left, along))
}
