//! A lesson of Fine Tuning (`AiTuning.kt`'s `startTuning` and `finishTuning`): a conversation of its own about the deck open in
//! the builder, by the person's press. It may add so much to the deck's guide and no more; at its end it is asked for its
//! report, and what it learned is put before the person, to keep or to undo.

use neue_core::ai::chat::{DECK_MODES, MODE_PRINCIPLES, MODE_REFACTOR, MODE_STUDY, MODE_TUNE, MODE_WRITE};
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::memory::{guide_work, memory_budget};
use neue_core::ai::report::book::{guide_book, write_brief};
use neue_core::ai::report::session_report;
use neue_core::ai::tune_intensity::TuneIntensity;

use super::memory::on_disk;
use super::review;
use super::state::AiState;
use crate::shell::App;
use crate::tools::Host;

/// What Finish asks for before the lesson is over.
const REPORT: &str = "We're finishing here. File your session report now with session_report \u{2014} your honest scores and \
                      why \u{2014} then say goodbye in one line.";

/// Another deck, by its id and its name: the matchup learned with the deck.
pub(super) type Against = (String, String);

/// `startTuning(mode, intensity, against)`.
pub(super) fn start(app: &mut App, mode: &str, intensity: TuneIntensity, against: Option<Against>) {
    let Some(id) = app.builder.deck_id.clone() else { return begins(app, mode, intensity, None, |_, _| String::new()) };
    let read = |path: &str| app.folder.as_ref().and_then(|root| on_disk(root, path).ok().flatten());
    let deck = app.builder.name.clone();
    let brief = match mode {
        MODE_REFACTOR => refactor(&deck, read(&ai_memory::path(MemoryKind::Guide, Some(&id))).as_deref(), intensity),
        MODE_WRITE => {
            let book = guide_book::read(read(&guide_book::path(&id)).as_deref());
            write_brief::of(&deck, intensity, book.as_ref())
        }
        _ => String::new(),
    };
    begins(app, mode, intensity, against, |deck, room| {
        let label = intensity.label();
        match mode {
            MODE_STUDY => format!(
                "Study \u{201c}{deck}\u{201d} yourself, and think out loud so I can learn with you. Intensity: {label} \u{2014} {} \
                 {room}",
                intensity.studies()
            ),
            MODE_PRINCIPLES => format!(
                "Learn \u{201c}{deck}\u{201d} from first principles: its card text and the rules, no guides or lists. Work out \
                 its goals and how its cards pair, interact and connect, and think out loud so I can learn with you. \
                 Intensity: {label} \u{2014} about {} rounds. {room}",
                intensity.steps()
            ),
            MODE_REFACTOR | MODE_WRITE => brief,
            _ => format!(
                "Let's do Fine Tuning on \u{201c}{deck}\u{201d}: I'll teach you how I play it. Intensity: {label}, about {} \
                 questions. {room}",
                intensity.questions()
            ),
        }
    });
}

/// A lesson of `mode` begun about the deck on the builder, its first message by `words` from the deck's name and what is said of
/// the room it has in the guide. Without a connection the setup opens; without a saved deck a note says so.
pub(super) fn begins(
    app: &mut App,
    mode: &str,
    intensity: TuneIntensity,
    against: Option<Against>,
    words: impl FnOnce(&str, &str) -> String,
) {
    if app.settings().ai.connection().is_none() {
        super::setup::open(app, false);
        return;
    }
    let deck = app.builder.name.clone();
    let Some(id) = app.builder.deck_id.clone() else {
        app.note("Save the deck first: Fine Tuning writes a guide to a saved deck");
        return;
    };
    // The teaching notes can be opened over the reader, which is left only once a lesson really starts.
    crate::reader::page::leave(app, &id);
    app.with(|ai: &mut AiState, _| ai.stop());
    // What a lesson still open taught is put before the person first; this one is compared from here.
    review::over(app);
    app.update_settings(|s| {
        s.ai.panel_open = true;
        s.ai.tune_intensity = intensity.id().to_string();
    });
    let learns = DECK_MODES.contains(&mode);
    let read = |path: &str| app.folder.as_ref().and_then(|root| on_disk(root, path).ok().flatten());
    // The guide's size now: the lesson may add its intensity's room to it.
    let used = ai_memory::parse(&read(&ai_memory::path(MemoryKind::Guide, Some(&id))).unwrap_or_default()).used();
    let against = against.filter(|(other, _)| learns && *other != id);
    // One that filled its room left what it had left for this one, which begins there.
    let carried = [MODE_TUNE, MODE_STUDY, MODE_PRINCIPLES].contains(&mode).then(|| {
        let reports = session_report::read(read(&session_report::path(&id)).as_deref());
        guide_work::carry_over(reports.last().map(|last| last.open_questions.as_slice()))
    });
    let mut room = guide_work::brief(intensity);
    if let Some(left) = carried.flatten() {
        room = format!("{room} {left}");
    }
    if let Some((other, name)) = &against {
        room = format!("{room} {}", matchup(mode, name, other));
    }
    let words = words(&deck, &room);
    app.with(|host: &mut Host, _| {
        host.talk.report = None;
        host.talk.guide_start = learns.then(|| (used, intensity.guide_budget(), intensity.label().to_string()));
    });
    review::lesson(app, |ai, app| ai.opens_against(app, mode, Some((id, deck)), against, &words));
}

/// `matchupBrief`: the other deck by its name and id, and that the skill's section on a matchup is the lesson's second half.
fn matchup(mode: &str, name: &str, id: &str) -> String {
    let then = if mode == MODE_TUNE {
        "I'll teach you how I play it after the deck."
    } else {
        "After the deck, learn it to the tee."
    };
    format!(
        "The matchup too: \u{201c}{name}\u{201d} (deck_id {id}) \u{2014} follow the skill's section on a matchup, with against: \
         \u{201c}{name}\u{201d} on what is about it. {then}"
    )
}

/// `refactorBrief`: what the guide holds now, so that Ai knows the size of the work.
fn refactor(deck: &str, guide: Option<&str>, intensity: TuneIntensity) -> String {
    let doc = session_report::parse(guide);
    let sections: Vec<String> = doc.sections.iter().map(|s| format!("{} {}", s.name, s.entries.len())).collect();
    let used = ai_memory::parse(guide.unwrap_or_default()).used();
    let depth = match intensity {
        TuneIntensity::Quick => "a quick pass: drop and merge, check only what looks wrong",
        TuneIntensity::Standard => "check the claims that matter against the cards",
        TuneIntensity::Deep => "check every line and claim against the card text, step by step",
    };
    format!(
        "Refactor the guide for \u{201c}{deck}\u{201d}: drop what is not helpful, sharpen what is, and put it in order. It has {} \
         entries, {} characters ({}). Intensity: {} \u{2014} {depth}.",
        doc.entry_count(),
        memory_budget::grouped(used),
        sections.join(", "),
        intensity.label()
    )
}

/// `finishTuning()`: a deck's lesson that taught something and has filed no report is asked for it first; any other is over.
pub(super) fn finish(app: &mut App) {
    let asks = app.settings().ai.connection().is_some()
        && app.held::<AiState>().is_some_and(|ai| {
            let teaches = |s: &neue_core::ai::chat::AiSession| {
                DECK_MODES.contains(&s.mode.as_str()) && s.turns.len() > 2 && !session_report::reported(&s.turns)
            };
            !ai.running() && ai.wrapping.is_none() && ai.session().is_some_and(teaches)
        });
    if asks {
        let asked = app.with(|ai: &mut AiState, app| {
            if ai.goes_on_with(app, REPORT) {
                ai.wrapping = ai.session().map(|s| s.id.clone());
            }
            ai.wrapping.is_some()
        });
        if asked {
            return;
        }
    }
    complete(app);
}

/// `completeTuning()`: the lesson over, its report and what it learned put before the person, and an ordinary conversation next.
fn complete(app: &mut App) {
    app.with(|ai: &mut AiState, _| ai.stop());
    let since = app
        .held::<AiState>()
        .and_then(AiState::session)
        .filter(|s| DECK_MODES.contains(&s.mode.as_str()))
        .map(|s| s.created_at);
    let report = app.with(|host: &mut Host, _| host.talk.report.take());
    review::ends(app, report.filter(|r| since.is_some_and(|since| r.at >= since)));
    app.with(|ai: &mut AiState, app| ai.new_chat(app));
}

/// The answer that Finish asked for has come, or was stopped: the lesson ends. Whether it did.
pub(super) fn wrapped(app: &mut App) -> bool {
    let done = app.held::<AiState>().is_some_and(|ai| {
        let on = ai.session().map(|s| s.id.as_str());
        ai.wrapping.is_some() && ai.wrapping.as_deref() == on && !ai.running()
    });
    if done {
        complete(app);
    }
    done
}

/// What a lesson had of the app's let go of, however it is left: its room in the guide, and Finish waiting on it. What is still
/// to be said of a room it used up.
pub(super) fn let_go(app: &mut App) -> Option<String> {
    app.with(|ai: &mut AiState, _| ai.wrapping = None);
    app.with(|host: &mut Host, _| {
        host.talk.guide_start = None;
        host.talk.guide_filled.take()
    })
}
