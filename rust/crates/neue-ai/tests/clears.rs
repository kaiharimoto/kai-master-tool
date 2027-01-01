//! The day's look at old crews (B814), on a made-up folder another program holds: `tools/rewrite/old_crews.py` has one device after
//! another look at the time it gives, between its syncs. Without `NEUE_CLEARS`, the folder, there is nothing to do.

mod crew_room;

use std::path::PathBuf;
use std::sync::Arc;

use crew_room::{Room, held};
use neue_ai::crews::running::Crews;
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::traces::Traces;
use neue_net::live::Stop;

/// The number `name` stands for; none where it is not given.
fn number(name: &str) -> Option<i64> {
    std::env::var(name).ok().map(|said| said.parse().expect("a number"))
}

#[test]
fn a_day_s_look_as_it_is_told() {
    let Some(folder) = std::env::var_os("NEUE_CLEARS").filter(|at| !at.is_empty()).map(PathBuf::from) else {
        return;
    };
    let data = neue_profile::DataRoot::open_taken_at(&folder).expect("a made-up folder");
    let room = Room::new();
    *held(&room.time.0) = Some(number("NEUE_CLEARS_NOW").expect("the time"));
    let traces = Traces::new(data.clone(), room.time.clone());
    let crews = Crews::new(room.desk.clone(), Arc::new(AiFiles::new(data)), traces, "1.0.0");
    let done = crews.clear_old(number("NEUE_CLEARS_BEGAN"), &Stop::new());
    // None: it was not time for one.
    let done = done.map_or_else(|| "no look".to_string(), |done| format!("{} {:?}", done.crews, done.broke));
    println!("@@{done}");
}
