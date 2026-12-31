//! A deck shown as a QR code to scan (`qr/QrDialog.kt`): the whole deck in one code, or in several all shown at once, in
//! the grid that makes each as large as the window allows; what they carry; and the `ydke://` line to copy.

use std::cell::Cell;
use std::rc::Rc;

use neue_core::json::EncodingError;
use neue_core::kotlin;
use neue_core::model::deck::Deck;
use neue_core::ydk::deck_exports;
use neue_core::ydk::deck_qr::{self, DeckQrCode, Miniz};
use neue_core::ydk::ydk_codec::YdkDocument;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node, Painter};
use neue_kit::press::Press;

use crate::faces;
use crate::menus::Ask;
use crate::qr::QrMatrix;
use crate::shell::{After, App, Dialog};

/// The two actions.
const COPY: &str = "qr:copy";
const DONE: &str = "qr:done";

/// What stands between two codes, and the room each one's number takes under it, in dp.
const GAP: f32 = 16.0;
const LABEL: f32 = 24.0;
/// The least a code is across, in dp, for a camera to read it.
const LEAST: f32 = 200.0;

/// The dialog, on one deck.
pub struct QrDialog {
    name: String,
    deck: Deck,
    /// What the codes carry; none for a deck no number of codes could hold.
    code: Option<DeckQrCode>,
    /// The codes, made once; none when one of them could not be.
    codes: Vec<Rc<QrMatrix>>,
    /// The grid as the window last fitted it: its columns, and a code's side in dp.
    grid: Cell<(i32, f32)>,
}

impl QrDialog {
    /// `document` called `name`, with its `covers`.
    pub fn of(name: &str, document: &YdkDocument, covers: &[i32]) -> Result<Self, EncodingError> {
        let name = if kotlin::is_blank(name) { "Untitled Deck" } else { name };
        let code = deck_qr::write(name, document, covers, &Miniz, None)?;
        let parts = code.as_ref().map_or(&[][..], |code| code.parts.as_slice());
        let codes: Option<Vec<_>> = parts.iter().map(|part| QrMatrix::of(part).map(Rc::new)).collect();
        let (name, deck) = (name.to_string(), document.deck.clone());
        Ok(QrDialog { name, deck, code, codes: codes.unwrap_or_default(), grid: Cell::new((1, 0.0)) })
    }

    fn one(&self, kit: &Kit, at: usize, side: f32) -> Node {
        let code = Rc::clone(&self.codes[at]);
        let square = vec![
            Modifier::Width(kit.px(side)),
            Modifier::Height(kit.px(side)),
            Modifier::Draw(Painter::still(Rc::new(move |canvas, r| code.draw(canvas, faces::skia_rect(r))))),
        ];
        let mut said = vec![Node::space().outside(square)];
        if self.codes.len() > 1 {
            let number = kit.label(&format!("{} of {}", at + 1, self.codes.len()), true);
            said.push(number.with(Modifier::Padding(0, kit.px(6.0), 0, 0)));
        }
        Node::column(0, Bias::START, said).outside(vec![Modifier::Width(kit.px(side))])
    }
}

/// "a, b and c".
fn in_words(items: &[String]) -> String {
    match items {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        items => items.join(", "),
    }
}

impl Dialog for QrDialog {
    fn title(&self, _: &App) -> String {
        self.name.clone()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let (deck, count) = (&self.deck, self.codes.len());
        let how = if count > 1 {
            format!(
                "The deck is in {count} codes. Scan them with Neue Master Tool on a phone or tablet (Import, then Scan a \
                 QR code) by moving the camera across them, in any order. A screenshot of all of them imports too."
            )
        } else {
            "Scan it with Neue Master Tool on a phone or tablet: Import, then Scan a QR code.".into()
        };
        let (main, extra, side) = (deck.main.len(), deck.extra.len(), deck.side.len());
        Some(format!("Main {main} \u{b7} Extra {extra} \u{b7} Side {side}. {how}"))
    }

    /// The room for the codes is the window's, less the dialog's margins and its title, words and buttons.
    fn width_in(&self, (wide, tall): (f32, f32)) -> f32 {
        let across = (wide.min(1600.0) - 32.0 - 48.0).max(240.0);
        let down = (tall - 290.0).max(240.0);
        let count = i32::try_from(self.codes.len()).unwrap_or(i32::MAX);
        let label = if count > 1 { LABEL } else { 0.0 };
        let cols = deck_qr::grid_columns(count, (across, down), GAP, label, LEAST);
        let side = deck_qr::grid_side(count, cols, (across, down), GAP, label).clamp(LEAST, 880.0);
        self.grid.set((cols, side));
        (side * cols as f32 + GAP * (cols - 1) as f32).max(320.0) + 48.0
    }

    fn body(&self, kit: &Kit, _: &App, _: i32) -> Option<Node> {
        let code = self.code.as_ref().filter(|_| !self.codes.is_empty());
        let Some(code) = code else {
            let words = "This deck is too large to show as QR codes. Share its .ydkx file instead.";
            return Some(kit.words(words, false, true));
        };
        let (cols, side) = self.grid.get();
        let gap = kit.px(GAP);
        let all: Vec<usize> = (0..self.codes.len()).collect();
        let row =
            |line: &[usize]| Node::row(gap, Bias::START, line.iter().map(|at| self.one(kit, *at, side)).collect());
        let rows = all.chunks(cols.unsigned_abs() as usize).map(row).collect();
        let said =
            |words: String, above: f32| kit.words(&words, false, true).with(Modifier::Padding(0, kit.px(above), 0, 0));
        let mut body = vec![Node::column(gap, Bias::START, rows)];
        body.push(said(format!("Carries {}.", in_words(&code.carries)), 12.0));
        if !code.left_out.is_empty() {
            let left = format!(
                "Too much even for {} codes: {} stayed behind. The .ydkx file carries everything.",
                deck_qr::MAX_PARTS,
                in_words(&code.left_out)
            );
            body.push(said(left, 4.0));
        }
        Some(Node::column(0, Bias::START, body))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let done = ActionStyle { primary: true, ..ActionStyle::default() };
        vec![
            kit.action("Copy the YDKe code", ActionStyle::default()).pressing(Press::new(COPY)),
            kit.action("Done", done).pressing(Press::new(DONE)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            COPY => {
                let text = deck_exports::ydke_encode(&self.deck);
                app.asked.push(Ask::Copy { text, said: "YDKe code copied".into() });
                After::Stays
            }
            DONE => After::Closes,
            _ => After::Stays,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::in_words;

    #[test]
    fn a_list_reads_as_words() {
        let words = |items: &[&str]| in_words(&items.iter().map(ToString::to_string).collect::<Vec<_>>());
        assert_eq!(words(&["a", "b", "c"]), "a, b and c");
        assert_eq!(words(&["a", "b"]), "a and b");
        assert_eq!(words(&["a"]), "a");
        assert_eq!(words(&[]), "");
    }
}
