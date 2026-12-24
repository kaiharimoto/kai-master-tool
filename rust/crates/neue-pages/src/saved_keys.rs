//! Keys and passwords that are here and cannot be read (`neue_store::secrets`), said as the app opens. Whatever needs one goes without
//! it, and nothing is written over them: where they can never be opened again, the person may begin them anew, by their own press.

use neue_store::secrets::Secrets;

use crate::shell::{App, Note};

/// Until it was read: nothing else says why sync has stopped or Ai asks for a key it had.
const LASTS_MS: i64 = 10 * 60 * 1000;

/// Said where they cannot be read, beside what the first start says. Whether that was so, with nothing of what is in them.
pub fn looked_at(app: &mut App, secrets: &Secrets) -> bool {
    if !secrets.unread() {
        return false;
    }
    // One note takes another's place, and the first start's may stand.
    let before = app.notes.said().map(|note| format!("{} ", note.words())).unwrap_or_default();
    let note = if secrets.lost() {
        let own = secrets.clone();
        Note::new(format!(
            "{before}The keys saved on this device can no longer be opened, so Ai's connections, sync and the rest go without \
             theirs. Begin the keys anew and each asks for its own again; the old ones are kept aside."
        ))
        .with("Begin anew", move |app| {
            let said = match own.begin_anew() {
                Ok(()) => "The keys are begun anew, and the old ones are kept aside. Settings asks for each again: Ai's connections, and Sync.".to_string(),
                Err(why) => why,
            };
            app.notes.say(Note::new(said).lasting(LASTS_MS));
        })
    } else {
        Note::new(format!(
            "{before}The keys saved on this device could not be opened just now, so Ai's connections, sync and the rest go without \
             theirs. Nothing was written over them. Close Neue and open it again."
        ))
    };
    app.notes.say(note.lasting(LASTS_MS).staying());
    true
}
