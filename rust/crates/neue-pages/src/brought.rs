//! What a file chosen in the system's dialog, a photo or a pasted picture is for (B1317): whoever asked, and nobody else who happens to
//! be there when it comes. A dialog of the system's stands beside the window and does not hold it, so by then another slide may be on
//! show, another card's dialog open, or Ai's panel. What was asked for something that is gone is said, and put nowhere.

use neue_core::kotlin;
use neue_core::model::card::CardId;

use crate::ai::pictures;
use crate::menus::Ask;
use crate::own_art;
use crate::pages::present;
use crate::shell::{App, PageId};
use crate::study::pictures::unbase64;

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
    /// What was there as the picture being fetched was let go of ([`fetching`]).
    dropped: Option<Over>,
}

/// What a picture was let go of over, by whatever [`App::given`] goes by: the dialogs, Ai's box, the page and the card read there.
type Over = (Stood, bool, PageId, Option<CardId>);

fn over(app: &App) -> Over {
    (app.stood(), pictures::takes(app), app.page(), app.builder.inspected().map(|card| card.id))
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
        app.note("The picture was not used: what it was chosen for has changed. Choose it there again.");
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

/// A browser lets go of a picture's address alone, and it is being fetched: it is for what is there now.
pub fn fetching(app: &mut App) {
    app.waits.dropped = Some(over(app));
}

/// It came, for what was there as it was let go of and for nothing that took its place since.
pub fn fetched(app: &mut App, name: &str, bytes: &[u8]) {
    if app.waits.dropped.is_some_and(|then| then == over(app)) {
        dropped(app, name, bytes);
    } else {
        app.note("The picture was not used: what it was dropped on has changed. Drop it there again.");
    }
}

/// Kotlin's words for one that did not come (`Inspector.kt`).
pub const UNFETCHED: &str = "That picture could not be fetched. Save it, then drop the file.";

/// `droppedLink`: the address of the picture that `html` or `text` names, as a browser hands one over; none where neither does. A
/// picture that stands in the address itself is one as well.
#[must_use]
pub fn link(html: &str, text: &str) -> Option<String> {
    let address = |said: &str| {
        let said = kotlin::trim(said);
        let begins = |with: &str| said.get(..with.len()).is_some_and(|start| start.eq_ignore_ascii_case(with));
        let is = ["https://", "http://", "data:image/"].into_iter().any(begins);
        (is && !said.contains(kotlin::is_whitespace_char)).then(|| said.to_string())
    };
    image_source(html).and_then(|source| address(&source)).or_else(|| address(text))
}

/// `imageSource`: the `src` of the first `<img>` in `html`. Of two in one, the last, which `data-src` stands before.
fn image_source(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let word = |at: usize| lower[at..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    let source = |at: usize| {
        let end = lower[at..].find('>').map_or(lower.len(), |end| at + end);
        lower[at..end].rmatch_indices("src").find_map(|(src, _)| {
            let src = at + src;
            let value = kotlin::trim_start(&html[src + 3..]).strip_prefix('=')?;
            let value = kotlin::trim_start(value).strip_prefix(['"', '\''])?;
            let apart = !lower[..src].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
            let (value, _) = value.split_once(['"', '\''])?;
            (apart && !value.is_empty()).then(|| value.replace("&amp;", "&"))
        })
    };
    lower.match_indices("<img").map(|(at, tag)| at + tag.len()).filter(|at| !word(*at)).find_map(source)
}

/// The picture that stands in `address` itself (`data:image/…;base64,`), where one does: none of an address on the web, and no
/// bytes of one that does not read.
#[must_use]
pub fn within(address: &str) -> Option<Vec<u8>> {
    let start = address.get(..11).filter(|start| start.eq_ignore_ascii_case("data:image/"))?;
    let held = address[start.len()..].split_once(";base64,").and_then(|(_, held)| unbase64(held));
    Some(held.unwrap_or_default())
}

/// Whether the dialog that asked for a file is there still to take it; said where it is not.
pub fn stands(app: &mut App) -> bool {
    let there = app.waits.chosen.take().is_none_or(|(_, stood)| stood == app.stood());
    if !there {
        app.note("The file was not used: what it was chosen for is closed. Choose it there again.");
    }
    there
}

/// A talk chosen on Present's page.
pub fn talk(app: &mut App, name: &str, bytes: &[u8]) {
    app.waits.chosen = None;
    if app.taking.is_some() {
        present::talk(app, bytes);
    } else {
        app.note(format!("{name} was not opened. Turn to Present and choose it there again."));
    }
}

#[cfg(test)]
mod tests {
    use super::{link, within};

    #[test]
    fn a_browsers_picture_is_found_by_its_address() {
        let of = |html: &str| link(html, "").unwrap_or_default();
        assert_eq!(
            of(
                r#"<meta x><a href="https://example.com/"><IMG alt='b' SRC = "https://example.com/a.png?x=1&amp;y=2"></a>"#
            ),
            "https://example.com/a.png?x=1&y=2"
        );
        assert_eq!(
            of(r#"<img data-src="https://example.com/late.png" src='https://example.com/a.png'>"#),
            "https://example.com/a.png"
        );
        assert_eq!(of(r#"<img alt="b"><img src="https://example.com/a.png">"#), "https://example.com/a.png");
        assert_eq!(of("<img src=\"data:image/png;base64,AAA=\">"), "data:image/png;base64,AAA=");
        for html in [
            "",
            "<img",
            "<img src",
            "<img src=",
            "<img src=\"\">",
            "<img src=\"https://example.com/a.png",
            "<imgs src=\"https://example.com/a.png\">",
            "<img hissrc=\"https://example.com/a.png\">",
            "<script src=\"https://example.com/a.js\"></script>",
            "<img src=\"/a.png\">",
            "<img src=\"file:///a.png\">",
            "<img src=\"javascript:a\">",
            "\u{130}<img \u{e9} src=\u{e9}\">",
        ] {
            assert_eq!(of(html), "", "{html}");
        }
        // Its words are asked where its markup names no picture.
        assert_eq!(link("<img src='/a.png'>", " HTTPS://example.com/a \n").as_deref(), Some("HTTPS://example.com/a"));
        for text in
            ["", "made-up words", "https://example.com/ and more", "httpson", "data:text/html,a", "\u{e9}\u{e9}\u{e9}"]
        {
            assert_eq!(link("", text), None, "{text}");
        }
    }

    #[test]
    fn a_picture_that_stands_in_its_address_is_read_from_it() {
        assert_eq!(within("DATA:image/png;base64,AQID"), Some(vec![1, 2, 3]));
        assert_eq!(within("data:image/svg+xml,%3Csvg%3E"), Some(Vec::new()));
        assert_eq!(within("data:image/png;base64,A"), Some(Vec::new()));
        for other in ["https://example.com/a.png", "", "data:image", "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}"] {
            assert_eq!(within(other), None, "{other}");
        }
    }
}
