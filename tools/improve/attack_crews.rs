//! Critic A: a crew's safety records on a disk that fails.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::collections::BTreeMap;
use std::sync::Mutex;
use neue_ai::crews::reviews::{Follows, Reviews, Writer};
use neue_ai::remote::Files;
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::playbook::playbook::Playbook;

#[derive(Default)]
struct Disk { files: Mutex<BTreeMap<String, String>>, full: AtomicBool, locked: AtomicBool }
impl Files for Disk {
    fn read(&self, p: &str) -> Option<String> {
        if self.locked.load(Ordering::SeqCst) && p.starts_with("guides/") { return None }
        self.files.lock().unwrap().get(p).cloned()
    }
    fn write(&self, p: &str, t: Option<&str>) -> Result<(), String> {
        if self.full.load(Ordering::SeqCst) { return Err("disk full".into()) }
        let mut all = self.files.lock().unwrap();
        match t { Some(t) => { all.insert(p.into(), t.into()); } None => { all.remove(p); } }
        Ok(())
    }
    fn size(&self, p: &str) -> Option<u64> { self.files.lock().unwrap().get(p).map(|t| t.len() as u64) }
    fn list(&self, _: &str) -> Vec<String> { Vec::new() }
}
struct No;
impl Follows for No {
    fn playbook(&self, _: &Playbook) -> Result<(), String> { Ok(()) }
    fn with_book(&self, _: &str, step: &mut dyn FnMut()) { step() }
    fn undone(&self, _: &CrewWrite) {}
}
const W: Writer<'static> = Writer { crew: "s", task: "t1", role: "worker" };

#[test]
fn a_taint_that_could_not_be_written_down_is_not_forgotten() {
    let disk = Arc::new(Disk::default());
    let reviews = Reviews::new(disk.clone());
    disk.full.store(true, Ordering::SeqCst);
    reviews.outside().taint("s", "t1", &["a made-up page".into()]);
    disk.full.store(false, Ordering::SeqCst);
    let r = vec!["guide:d-1".to_string()];
    let before = reviews.snapshot("memory", &r);
    disk.write("guides/d-1.md", Some("- From the page.\n")).unwrap();
    reviews.wrote(W, ("memory", "x"), &before, None, 1).unwrap();
    reviews.settle("s");
    let all = reviews.of("s");
    assert!(all[0].pending(), "kept by itself: {:?}", all[0].state);
}

#[test]
fn an_undo_never_takes_away_what_could_not_be_read_before_the_write() {
    let disk = Arc::new(Disk::default());
    let reviews = Reviews::new(disk.clone());
    disk.write("guides/d-1.md", Some("- The person's own line.\n")).unwrap();
    disk.locked.store(true, Ordering::SeqCst);
    let before = reviews.snapshot("memory", &["guide:d-1".to_string()]);
    disk.locked.store(false, Ordering::SeqCst);
    disk.write("guides/d-1.md", Some("- The person's own line.\n- The agent's.\n")).unwrap();
    reviews.wrote(W, ("memory", "x"), &before, None, 1).unwrap();
    let undone = reviews.undo("s", 1, &No, 2);
    let left = disk.read("guides/d-1.md").unwrap_or_default();
    assert!(left.contains("The person's own line"), "{undone:?}, left: {left:?}");
}

#[test]
fn a_schedule_that_cannot_be_kept_as_run_does_not_run_again_every_minute() {
    use neue_ai::crews::schedules::Schedules;
    use neue_core::ai::crew::run_profile::RunProfile;
    use neue_core::ai::crew::schedules::Schedule;
    let disk = Arc::new(Disk::default());
    let schedules = Schedules::new(disk.clone());
    let desk = schedules.desk().unwrap();
    let s = Schedule { version: 1, id: "a".into(), brief: "Look.".into(), profile: RunProfile::default(), every_minutes: 1440, desk,
        desk_name: "Mine".into(), created_at: 1, last_run: 0, last_conversation: String::new(), paused: false };
    schedules.add(&s).unwrap();
    disk.full.store(true, Ordering::SeqCst);
    let mut ran = 0;
    for minute in 0..5 {
        let _ = schedules.tick(200_000_000 + minute * 60_000, &|_| false, &mut |_, _| ran += 1);
    }
    assert!(ran <= 1, "a daily schedule ran {ran} times in five minutes");
}
