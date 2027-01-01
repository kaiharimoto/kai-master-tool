//! What a file chosen in the system's dialog, a photo or a pasted picture is for (B1317): whoever asked, and nobody else who happens to
//! be there when it comes. A dialog of the system's stands beside the window and does not hold it, so by then another slide may be on
//! show, another card's dialog open, or Ai's panel. What was asked for something that is gone is said, and put nowhere.

use crate::ai::pictures;
use crate::menus::Ask;
use crate::own_art;
use crate::pages::present;
use crate::shell::App;

/// Who asks, and what for: kept with the system's dialog, since another may be asked for while it stands and be refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum For {
    /// Ai's next message.
    Ai,
    /// The newest dialog.
    Dialog,
    /// The same, for whoever is thanked there: which of them, and how many had been taken out by then.
    Thanked(usize, usize),
    /// Present's page, for what is there.
    Slide(present::Picks, Option<present::Spot>),
}

/// The dialog there as something was asked for: how many were open, and how many had been opened by then.
type Stood = (usize, u64);

/// Who waits for what.
#[derive(Debug, Default)]
pub struct Waits {
    /// Asked for, and no dialog of the system's stands for it yet.
    asked: Option<For>,
    /// What the system's dialog or the camera brings.
    chosen: Option<(For, Stood)>,
    /// What the clipboard brings.
    pasted: Option<(For, Stood)>,
}

/// `what` asked of the system for `whom`.
pub fn ask(app: &mut App, whom: For, what: Ask) {
    app.waits.asked = Some(whom);
    app.asked.push(what);
}

/// The system was asked for it now: a dialog's, or the clipboard's where `pasted`. One it was not asked for, since another dialog
/// stands, is nobody's to wait for.
pub fn opened(app: &mut App, pasted: bool) {
    let stood = app.stood();
    let waits = app.waits.asked.take().map(|whom| (whom, stood));
    *(if pasted { &mut app.waits.pasted } else { &mut app.waits.chosen }) = waits;
}

/// What was asked for last is not opened: whoever waits for the one before it waits on.
pub fn refused(app: &mut App) {
    app.waits.asked = None;
}

/// A picture chosen or taken, or `pasted`, handed to whoever asked for it.
pub fn picture(app: &mut App, pasted: bool, name: &str, bytes: &[u8]) {
    let waits = if pasted { app.waits.pasted.take() } else { app.waits.chosen.take() };
    if !own_art::is_picture(bytes) {
        app.note("That is not a picture Neue can read.");
        return;
    }
    let taken = match waits {
        Some((For::Ai, _)) => {
            let there = app.settings().ai.enabled;
            if there {
                pictures::attach(app, name, bytes);
            }
            there
        }
        Some((For::Dialog, stood)) => stood == app.stood() && app.dialog_given(bytes),
        Some((For::Thanked(at, gone), stood)) => stood == app.stood() && present::thanked(app, (at, gone), bytes),
        Some((For::Slide(what, spot), _)) => present::chosen(app, what, spot.as_ref(), bytes),
        // Android may have ended the app under its camera, and this is the one made after: Ai's box is there again.
        None if app.dialog_open() => app.dialog_given(bytes),
        None if pictures::takes(app) => {
            pictures::attach(app, name, bytes);
            true
        }
        None => false,
    };
    if !taken {
        app.failed("The picture was not used: what it was chosen for has changed. Choose it there again.");
    }
}

/// A picture another app let go of over the window, on a phone or a tablet: whoever a desk's drop is for has it ([`App::given`]). No
/// other kind of file is taken this way, whatever it is called.
pub fn dropped(app: &mut App, name: &str, bytes: &[u8]) {
    if own_art::is_picture(bytes) {
        app.given(name, bytes);
    } else {
        app.note("That is not a picture Neue can read.");
    }
}

/// Whether the dialog that asked for a file is there still to take it; said where it is not.
pub fn stands(app: &mut App) -> bool {
    let there = app.waits.chosen.take().is_none_or(|(_, stood)| stood == app.stood());
    if !there {
        app.failed("The file was not used: what it was chosen for is closed. Choose it there again.");
    }
    there
}

/// A talk chosen on Present's page.
pub fn talk(app: &mut App, name: &str, bytes: &[u8]) {
    app.waits.chosen = None;
    if app.taking.is_some() {
        present::talk(app, bytes);
    } else {
        app.failed(format!("{name} was not opened. Turn to Present and choose it there again."));
    }
}
