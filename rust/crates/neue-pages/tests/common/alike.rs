//! No two controls of one screen are called the same with nothing to say whose they are (B1700): whoever goes from control to control by the keys
//! hears a control's name and nothing round it. Asked of every screen that any test lays out, for a list of it would miss the next one.

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Mutex, PoisonError};

use neue_kit::layout::Placed;

/// What may be called like another, by what the names of its presses begin with: each is one thing in two places, or a copy of one card, and a press on
/// either does the same.
const MAY: &[&str] = &[
    // A card named twice in an answer: each opens it.
    "ai:card:",
    "ai:chip:",
    "effects:card:",
    // Copies of one card, of which any is taken.
    "siding:card:",
    "siding:in:",
    "siding:out:",
    "lounge:pile:",
    "decks:card:",
    "shootout:card:",
    // A line of the log is what was done, and the same can be done twice.
    "duel:line:",
    // An app of the World's by its icon, its window and its place in the bar.
    "world:icon:",
    "world:title:",
    "world:cell:",
    "world:walked:",
    // A card where an app of the person's shows it, and where one is chosen for it.
    "world:card:",
    "world:made:",
    // Two tabs of one page.
    "world:browser:tab:",
    // Ai's face in the bar and in its panel.
    "ai:badge",
    "ai:face",
    // A guide is pictures, whose words stand there for whoever listens alone: `reader.rs` asks the same of it while somebody does.
    "reader:",
    "suggest:",
    // Two connections, two events, two presentations, and two decks of a web or of the library, that the person called the same: nothing there says more to the eye either.
    "menu:ai-connection:",
    "format:",
    "menu:weblibrary:",
    "prep:event:",
    "present:more:",
    "present:obs:",
    "present:open:",
    "present:show:",
    "present:tile:",
    "siding:to:",
    "compare:other:",
    // Each place in a guide that names a card, by its own words.
    "opened:passage:",
    // What was not received yet is not told of.
    "chessy:gift:",
];

/// The screens that were asked already, by what is on them: a frame that changed none of it is asked once.
#[derive(Default)]
pub struct Asked(Mutex<Option<HashSet<u64>>>);

impl Asked {
    /// None asked yet.
    pub const fn none() -> Self {
        Asked(Mutex::new(None))
    }

    /// Whether nothing of `names` has been asked before.
    pub fn is_new(&self, names: &[String]) -> bool {
        let mut hasher = DefaultHasher::new();
        names.hash(&mut hasher);
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_default().insert(hasher.finish())
    }
}

static ASKED: Asked = Asked::none();

/// # Panics
///
/// Where two controls of `page` are called alike, and neither may be.
pub fn asks(page: &Placed) {
    let names: Vec<String> = page.presses().iter().map(|(press, _)| press.name.clone()).collect();
    if !ASKED.is_new(&names) {
        return;
    }
    let may = |(_, of): &(String, Vec<String>)| of.iter().all(|name| MAY.iter().any(|begins| name.starts_with(begins)));
    let left: Vec<_> = page.unsaid().into_iter().filter(|of| !may(of)).collect();
    assert!(
        left.is_empty(),
        "called alike with nothing to say whose each is (words in its own row, or `Press::told`): {left:?}"
    );
}
