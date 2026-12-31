//! A campaign of Heavy Swarm whose app is ended by force before or after a file it puts in its place, or in a line of a log: what a restart finds
//! there, by a number that is met again.

use super::*;

/// The library that counts the files, in a folder of its own; none where there is no C compiler.
fn counter(at: &Path) -> Option<PathBuf> {
    let warp = at.join("clock.so");
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools/rewrite/walk_clock.c");
    let made = Command::new("cc").args(["-shared", "-fPIC", "-O1", "-o"]).arg(&warp).arg(from).arg("-ldl").status();
    made.is_ok_and(|s| s.success()).then_some(warp)
}

/// `NEUE_CAMPAIGN_ENDS` names other places, as `NEUE_ENDS` does for a night.
#[test]
fn a_campaign_ended_in_any_state_goes_on_to_a_keep() {
    let asked = std::env::var("NEUE_CAMPAIGN_ENDS").unwrap_or_else(|_| "76a 85a w6t".into());
    let folder = tempfile::tempdir().expect("a folder");
    let Some(warp) = counter(folder.path()) else { return };
    let models = Models::serve(campaign());
    for end in asked.split_whitespace() {
        let home = Home::new();
        let names = folder.path().join("names");
        std::fs::write(&names, "").expect("made");
        let mut app = home.apart(&models, "campaign");
        app.env("LD_PRELOAD", &warp).env("WALK_NAMES", &names).env("WALK_UNDER", &home.at).env("WALK_ENDS", end);
        let mut app = app.stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("begun");
        let late = Instant::now() + Duration::from_secs(20);
        let mut itself = true;
        while app.try_wait().expect("looked at").is_none() {
            if Instant::now() > late {
                itself = false;
                app.kill().expect("ended");
            }
            thread::sleep(Duration::from_millis(2));
        }
        let put = std::fs::read_to_string(&names).expect("read");
        let last = put.lines().last().unwrap_or_default();
        let went_on = goes_on_to_a_keep(&models, &home, &format!("{end}, {last}"));
        println!("{end}: ended {} at {last}, there was one: {went_on}", if itself { "there" } else { "late" });
        if std::env::var_os("NEUE_NIGHT_TELLS").is_some() {
            println!("{put}");
        }
    }
}
