//! The made-up scene's deck (`fixtures/ui/builder/deck.ydkx`) as the QR codes Neue's Export writes (`DeckQr`), one
//! code's text a line, for the Android walk to draw with an encoder that is not `ZXing` and scan from one picture
//! (`walk.sh`, R5.2). A deck that fits one code is split anyway, at `--part <chars>` characters a part, so the picture
//! holds several: parts written so are what Neue writes for a larger deck, `NMT1P:<i>/<n>/<tag>:`, and are read back
//! by the same `DeckQrParts`.
//!
//!     cargo run -p neue-android --example codes -- [--part <chars>]
//!
//! On standard error: the deck's counts, so the walk knows what the scan must open.

use std::fs;
use std::path::PathBuf;

use neue_core::ydk::deck_qr::{self, Miniz};
use neue_pages::scene;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut part = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--part" => {
                let chars = args.next().ok_or("--part takes a number")?;
                part = Some(chars.parse::<usize>().map_err(|e| format!("--part {chars}: {e}"))?);
            }
            other => return Err(format!("no argument {other:?}: codes [--part <chars>]")),
        }
    }
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder/deck.ydkx");
    let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let document = scene::deck_of(&text);
    let name = scene::name_of("deck.ydkx");
    // Neue's own limits, the single code's room lowered when a part's size is asked for.
    let limits = part.map(|chars| (deck_qr::MAX_PARTS, chars, chars));
    let code = deck_qr::write(&name, &document, &[], &Miniz, limits)
        .map_err(|e| format!("the deck does not write: {e:?}"))?
        .ok_or("the deck does not fit the codes")?;
    for line in &code.parts {
        println!("{line}");
    }
    let deck = &document.deck;
    eprintln!(
        "deck {name:?}: main {} extra {} side {}; {} codes, carrying {}",
        deck.main.len(),
        deck.extra.len(),
        deck.side.len(),
        code.parts.len(),
        code.carries.join(", ")
    );
    Ok(())
}
