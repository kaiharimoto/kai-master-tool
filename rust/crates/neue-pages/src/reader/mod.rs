//! The guide's reader (`neue/ai/reader/`): a deck's book over the whole window, laid out once for the room it has and drawn a
//! row at a time.

pub mod aloud;
pub mod card;
pub mod chrome;
pub mod contents;
pub mod drawing;
pub mod earlier;
pub mod editing;
pub mod editors;
pub mod exports;
pub mod fitted;
pub mod home;
pub mod home_page;
pub mod item;
pub mod layout;
pub mod list;
pub mod page;
pub mod pass;
pub mod passages;
pub mod recovered;
pub mod reviewing;
pub mod reviews;
pub mod rows;
pub mod shelf;
pub mod suggesting;
pub mod suggestions;
pub mod tools;
pub mod trail;

pub mod adding;

use std::rc::Rc;

use neue_core::ai::report::book::pen::{BookType, Faces};
use neue_core::pdf::true_type::TrueType;
use neue_kit::fonts::{FILES, FOR_BOOKS};

/// The guide's type (`AiDocs.bookType`): Instrument Sans, and Inter for a letter it lacks.
pub fn books_type() -> BookType {
    let read = |bytes: &[u8]| Rc::new(TrueType::new(bytes.to_vec()).expect("the app's own font"));
    let [regular, medium] = FILES.map(|(_, bytes)| read(bytes));
    let [fallback_regular, fallback_medium] = FOR_BOOKS.map(|bytes| Some(read(bytes)));
    BookType { regular, bold: Rc::clone(&medium), medium, fallback_regular, fallback_medium }
}

/// The same as it is measured.
pub fn type_of_books() -> Faces {
    Faces::of(&books_type())
}

/// `text.take(most)`, in UTF-16's units: a field's words, no more of them than are kept.
fn cut(text: &str, most: usize) -> String {
    String::from_utf16_lossy(&text.encode_utf16().take(most).collect::<Vec<_>>())
}
