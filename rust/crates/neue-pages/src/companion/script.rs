//! The studio's scripts (`fixtures/ui/companion/*.txt`, `CompanionStudio.kt`) played through the companion's own hands: each
//! step presses what says its words, types into the page's field or takes a shot, so the Rust companion is worked as
//! Kotlin's was and compared shot by shot. For the crate's tests and its example; a window never uses it.

use neue_core::companion::session::{CompanionSession, RoundInstant};
use neue_core::model::deck::DeckEntry;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Placed, measure};
use neue_kit::tokens::{Look, tokens};

use super::{Ask, Companion, Decks, Field, Page, Panel, page};
use crate::builder::{BuilderState, Form};
use crate::faces::Faces;
use crate::fingers::{Finger, FingerPhase};

/// The studio's saved copy of the scene's deck: saved the moment the shots were taken (`deck.semantics.jsonl` says when).
pub const SAVED: i64 = 1_797_893_759_000;

/// A page `width` × `height` pixels at `density`, with the companion open over the builder.
pub struct Stage {
    /// The companion.
    pub companion: Companion,
    /// The builder under it.
    pub builder: BuilderState,
    /// The cards' pictures.
    pub faces: Faces,
    fonts: Fonts,
    size: (i32, i32),
    density: f32,
    time: i64,
}

impl Stage {
    /// The companion as the studio opens it: a match just begun, with no foil on a face, as the made-up scene is shot.
    pub fn new(mut builder: BuilderState, faces: Faces, size: (i32, i32), density: f32) -> Result<Self, String> {
        builder.form = Form::of(size.0 as f32 / density, size.1 as f32 / density, true);
        let now = RoundInstant { elapsed: 1_000_000, wall: SAVED };
        let companion = Companion::new(Some(CompanionSession::default()), now, false);
        Ok(Stage { companion, builder, faces, fonts: Fonts::new()?, size, density, time: 0 })
    }

    /// The page as it stands, laid out, and the kit it is drawn with.
    pub fn laid(&mut self) -> (Placed, Kit) {
        let look = self.companion.look(Look::Light);
        let kit = Kit::new(self.fonts.clone(), *tokens().colors(look, false), self.density).for_touch(true);
        self.faces.frame();
        let node = page(&kit, &self.companion, &self.builder, &self.faces, self.size.0, self.size.1);
        (measure(&node, Constraints::fixed(self.size.0, self.size.1)), kit)
    }

    /// The script's steps, each shot handed to `shot` by its name.
    pub fn play(&mut self, script: &str, mut shot: impl FnMut(&str, &mut Placed, &Kit)) -> Result<(), String> {
        for line in script.lines().map(|l| l.trim_matches(' ')).filter(|l| !l.is_empty() && !l.starts_with("//")) {
            let (kind, words) = line.split_once(' ').unwrap_or((line, ""));
            match kind {
                "press" => self.press(words)?,
                "type" => self.write(words)?,
                "shot" => {
                    let (mut placed, kit) = self.laid();
                    shot(words, &mut placed, &kit);
                }
                other => return Err(format!("no step {other}")),
            }
            self.settle();
        }
        Ok(())
    }

    /// What the window answers after a step: the decks read, and the search made.
    fn settle(&mut self) {
        for ask in std::mem::take(&mut self.companion.asked) {
            if ask == Ask::Decks {
                self.companion.decks = Decks::Open(vec![DeckEntry {
                    id: "the-scene".to_string(),
                    name: self.builder.name.clone(),
                    deck: self.builder.deck.clone(),
                    created_at: SAVED,
                    updated_at: SAVED,
                    notes: String::new(),
                }]);
            }
        }
        self.time += 1_000;
        self.companion.search(&self.builder.cards, self.time);
    }

    /// Where what says `words` stands, `words #2` the second of them on the page: a control and not the word inside it.
    fn find(&mut self, words: &str) -> Result<(f32, f32), String> {
        let (words, nth) = match words.rsplit_once(" #").and_then(|(w, n)| Some((w, n.parse::<usize>().ok()?))) {
            Some((words, nth)) => (words, nth),
            None => (words, 1),
        };
        let mut places: Vec<[f32; 4]> = Vec::new();
        for reading in self.laid().0.readings().into_iter().filter(|r| r.value == words) {
            let r = reading.exact;
            let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
            if r[2] > r[0] && !places.iter().any(|p| x >= p[0] && x < p[2] && y >= p[1] && y < p[3]) {
                places.push(r);
            }
        }
        let r = places.get(nth - 1).ok_or_else(|| format!("{words:?} #{nth} is not on the page"))?;
        Ok((f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3])))
    }

    /// A finger pressed on `words` and let go.
    pub fn press(&mut self, words: &str) -> Result<(), String> {
        let (x, y) = self.find(words)?;
        for (phase, after) in [(FingerPhase::Down, 0), (FingerPhase::Up, 50)] {
            let placed = self.laid().0;
            let finger = Finger { id: 0, phase, x, y, time: self.time + after };
            let did = self.companion.finger(finger, &placed, &self.builder, self.density, self.time);
            if phase == FingerPhase::Up && !did.redraw {
                return Err(format!("{words:?} at {x},{y} did nothing ({:?})", did.tapped));
            }
        }
        Ok(())
    }

    /// The page's text field set to `words`, and let go of, as the studio's field never had the keys.
    fn write(&mut self, words: &str) -> Result<(), String> {
        let field = match (self.companion.panel, self.companion.page) {
            (Some(Panel::Timer), _) => Field::Minutes,
            (Some(Panel::Life(_)), _) => Field::Amount,
            (None, Page::Notes) => Field::Notes,
            (None, Page::Cards) if self.companion.choosing => Field::FindDeck,
            (None, Page::Cards) => Field::Search,
            _ => return Err("no field to type in".to_string()),
        };
        if self.companion.set_text(field, words, self.time) { Ok(()) } else { Err(format!("{words:?} was refused")) }
    }
}
