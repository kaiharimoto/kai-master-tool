//! The diagnostics file (`platform/Diagnostics.kt`): one zip to send when something goes wrong, gathered away from the window
//! and handed to the person to keep. What goes in it, and what is taken out of it, is [`neue_store::diagnostics`]'s; here is
//! the page of what it is (the version, the system, the memory, which kind of Ai connection), and when it is made.

use neue_core::ai::trace::run_trace::{self, RunTrace};
use neue_core::kotlin;
use neue_core::stored::generated::AiPrefs;
use neue_store::diagnostics as store;
use neue_store::secrets::Secrets;

use crate::ai::AiState;
use crate::library;
use crate::menus::Ask;
use crate::shell::{App, Held};
use crate::updates;
use crate::work::{Came, Work};

/// What it is doing, while it does it.
const GATHERING: &str = "Gathering";

/// The file's name, and what it holds or why it could not be made.
type Gathered = (String, Result<Vec<u8>, String>);

/// `Diagnostics`.
#[derive(Default)]
pub struct Diagnostics {
    work: Option<Work<Gathered>>,
}

impl Held for Diagnostics {
    fn make(_app: &App) -> Self {
        Self::default()
    }
}

/// What it is doing now (`working`).
pub fn working(app: &App) -> Option<&'static str> {
    app.held::<Diagnostics>().and_then(|diagnostics| diagnostics.work.as_ref()).map(|_| GATHERING)
}

/// `save()`: the file gathered, one at a time, to be handed over once it is ([`follow`]).
pub fn save(app: &mut App) {
    if working(app).is_some() {
        return;
    }
    let Some(folder) = app.folder.clone() else {
        app.note("This window keeps nothing, so there is nothing to send");
        return;
    };
    let now = library::now();
    let here = now + (app.zone)(now);
    let page = Page {
        version: updates::system(&app.version),
        memory: app.memory.as_ref().map_or_else(|| "not known".to_string(), |said| said()),
        written: minute(here),
        ai: app.settings().ai.clone(),
    };
    let name = format!("neue-diagnostics-{}.zip", minute(here).replace(' ', "-").replace(':', ""));
    // Every key the app keeps is withheld from the file: with none of them at hand there is no store of them.
    let kept = app.with(|ai: &mut AiState, _| ai.secrets.clone());
    let begun = Work::begin("the diagnostics file", app.waker.clone(), move |_, tell| {
        let secrets = kept.as_ref().map(Secrets::values).unwrap_or_default();
        let about = page.about(&store::runs(&folder));
        tell.say((name, store::zip(&folder, &about, &store::scrub(&folder), &secrets)));
    });
    match begun {
        Ok(work) => app.with(|diagnostics: &mut Diagnostics, _| diagnostics.work = Some(work)),
        Err(why) => app.failed(format!("The diagnostics file could not be made: {why}")),
    }
}

/// What came of it since this was last asked: the file, for the window to ask where it goes. Whether there was anything.
pub fn follow(app: &mut App) -> bool {
    if working(app).is_none() {
        return false;
    }
    let mut any = false;
    while let Some(came) = app.with(|diagnostics: &mut Diagnostics, _| diagnostics.work.as_ref().and_then(Work::next)) {
        any = true;
        match came {
            Came::Found((name, Ok(bytes))) => app.asked.push(Ask::KeepDocument { name, bytes, missing: 0 }),
            Came::Found((_, Err(why))) | Came::Died(why) => {
                app.failed(format!("The diagnostics file could not be made: {why}"));
            }
            Came::Over => app.with(|diagnostics: &mut Diagnostics, _| diagnostics.work = None),
        }
    }
    any
}

/// `yyyy-MM-dd HH:mm` of a moment here.
fn minute(here: i64) -> String {
    let (year, month, day) = library::civil(here.div_euclid(86_400_000));
    let minutes = here.rem_euclid(86_400_000) / 60_000;
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}", minutes / 60, minutes % 60)
}

/// What the page of what this is says.
struct Page {
    /// The app, its version and the system, in a line.
    version: String,
    memory: String,
    written: String,
    ai: AiPrefs,
}

impl Page {
    /// `about()`: no names, no places, no keys. A connection is said by its provider and its model, never by its label, which is
    /// the person's own words.
    fn about(&self, runs: &[RunTrace]) -> String {
        let model =
            |model: &str| if kotlin::is_blank(model) { "its default model".to_string() } else { model.to_string() };
        let used = self.ai.connection();
        let mut lines =
            vec![self.version.clone(), format!("Memory: {}", self.memory), format!("Written: {}", self.written)];
        lines.push(match used {
            _ if !self.ai.enabled => "Ai: off".to_string(),
            Some(used) => format!("Ai: {} \u{b7} {}", used.provider, model(&used.model)),
            None => "Ai: no connection".to_string(),
        });
        for (at, one) in self.ai.connections.iter().enumerate() {
            let in_use = if used.is_some_and(|used| used.id == one.id) { " (in use)" } else { "" };
            lines.push(format!("Connection {}: {} \u{b7} {}{in_use}", at + 1, one.provider, model(&one.model)));
        }
        let mut answered: Vec<&str> = Vec::new();
        for run in runs {
            if !kotlin::is_blank(&run.served) && !answered.contains(&run.served.as_str()) {
                answered.push(&run.served);
            }
        }
        if !answered.is_empty() {
            lines.push(format!("Models that answered, two weeks: {}", answered.join(", ")));
        }
        lines.push(format!("Ai's runs, two weeks: {}", run_trace::total(runs)));
        let slowest = run_trace::slowest(runs, SLOWEST);
        if !slowest.is_empty() {
            lines.push(format!("Slowest tools: {}", slowest.join(" \u{b7} ")));
        }
        lines.push(format!("Ai's runs that failed: {}", runs.iter().filter(|run| !run.failure.is_empty()).count()));
        lines.push(String::new());
        lines.extend(FILES.map(str::to_string));
        lines.join("\n") + "\n"
    }
}

/// How many of the slowest tools are named (`TraceWords.slowest`).
const SLOWEST: usize = 3;

/// What the files are.
const FILES: [&str; 3] = [
    "Files: logs/ is the app's own log (a line a minute, every launch and close); crash.txt a crash it caught;",
    "traces/ one line per run of Ai \u{2014} rounds, tools, time, tokens and cost, never a word of the conversation.",
    "This computer's folders read <data>, <home>, <temp> and <work>; a web address keeps only its site.",
];

#[cfg(test)]
mod tests {
    use neue_core::stored::documents::default_preferences;

    use super::*;

    #[test]
    fn a_page_with_no_ai_says_so_and_a_moment_is_written_as_the_desk_writes_one() {
        let page = |ai: AiPrefs| Page { version: "v".into(), memory: "m".into(), written: "w".into(), ai }.about(&[]);
        let said = page(default_preferences().ai);
        assert!(said.starts_with("v\nMemory: m\nWritten: w\nAi: no connection\nAi's runs, two weeks: "), "{said}");
        assert!(!said.contains("Slowest") && !said.contains("Models that answered"), "{said}");
        assert!(said.ends_with("Ai's runs that failed: 0\n\nFiles: logs/ is the app's own log (a line a minute, every launch and \
             close); crash.txt a crash it caught;\ntraces/ one line per run of Ai \u{2014} rounds, tools, time, tokens and cost, \
             never a word of the conversation.\nThis computer's folders read <data>, <home>, <temp> and <work>; a web address keeps \
             only its site.\n"), "{said}");
        assert!(page(AiPrefs { enabled: false, ..default_preferences().ai }).contains("\nAi: off\n"));
        assert_eq!(minute(1_797_893_759_000), "2026-12-21 22:55");
        assert_eq!(minute(1_797_811_260_000), "2026-12-21 00:01");
    }
}
