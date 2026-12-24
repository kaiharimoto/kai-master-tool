//! Learn from a seminar (`startTuning(MODE_SEMINAR)`, `seminarBrief`): a conversation of its own in which Ai reads what the person
//! said and did, a part at a time, and writes it into the deck's guide and playbook. What it wrote is put before the person at
//! its end, as any lesson's is.

use neue_core::ai::chat::MODE_SEMINAR;
use neue_core::ai::seminar::seminar::Seminar;
use neue_core::ai::tune_intensity::TuneIntensity;

use crate::ai::lessons;
use crate::seminars::{clock, day};
use crate::shell::App;

/// The first message: which seminar, how long, and that it is read a part at a time.
fn brief(zone: fn(i64) -> i64, s: Option<&Seminar>, intensity: TuneIntensity, (deck, room): (&str, &str)) -> String {
    let which = s.map_or_else(
        || "the newest seminar of it (find it with seminar_search)".to_string(),
        |s| {
            let (day, long) = (day(s.started_at, zone), clock(s.duration_ms));
            format!("seminar {} ({day}, {long}, {} lines said, {} things done)", s.id, s.speech.len(), s.events.len())
        },
    );
    format!(
        "Learn \u{201c}{deck}\u{201d} from my {which}: what I said while I explained my card choices and what I did in the builder \
         and at the table. Read it a part at a time with seminar_read and write what you learn as you go, every entry citing its \
         moment as seminar:<id>@mm:ss. Intensity: {} \u{2014} about {} rounds. {room}",
        intensity.label(),
        intensity.steps() * 2
    )
}

/// Ai begins to learn the deck in the builder from `s`, else from the newest seminar of it, by the person's press.
pub(in crate::ai) fn start(app: &mut App, s: Option<&Seminar>, intensity: TuneIntensity) {
    let zone = app.zone;
    lessons::begins(app, MODE_SEMINAR, intensity, None, |deck, room| brief(zone, s, intensity, (deck, room)));
}
