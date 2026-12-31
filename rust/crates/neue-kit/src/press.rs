//! What on a page can be pressed, and what the pointer is told of it (`cursorPointer` with `muClickable`, and the `Tip`
//! round them): one declaration, so what a press does, what the cursor's caption says and what a screen reader hears
//! never part. A node says it with [`crate::layout::Modifier::Press`]; [`crate::layout::Placed::pressed`] finds the one
//! under a pointer.

/// Something to press, or something that only keeps a press from what is under it ([`Press::hold`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // `CursorTarget`'s own flags, each read alone.
pub struct Press {
    /// What whoever answers the press knows it by; empty for what is only in the way.
    pub name: String,
    /// What a press does (`caption`): `Open it large · Hold`.
    pub caption: Option<String>,
    /// Its name (`label`): the caption of what shows no words of its own, and what a screen reader hears of that.
    pub label: Option<String>,
    /// Its name to a screen reader alone, where what stands in it or on it is not what it is called: a card's in the middle of a
    /// sentence, one of several that say the same word.
    pub called: Option<String>,
    /// Whether it shows its own words, so its name is not said over them again (`showsWords`).
    pub shows_words: bool,
    /// The tip round it (`Tip`), its words and then its keys, said when it has no caption of its own.
    pub tip: Option<String>,
    /// Where the tip's words end and its keys begin, in bytes: whoever has no keyboard is told the words alone.
    pub tip_words: Option<usize>,
    /// Whether it cannot be pressed now.
    pub off: bool,
    /// Why it cannot (`reason`).
    pub reason: Option<String>,
    /// Whether it is a field, which a press puts the caret in (`cursor(CursorMode.TEXT)`).
    pub text: bool,
    /// Whether a right-click, or a finger held on it, opens a menu of its own (`onContextMenu`).
    pub menu: bool,
    /// Whether its page has the press itself, as it goes down and until it comes up, and not its name alone as it comes up:
    /// what is dragged, or pressed twice. It is in the way of what is under it, and its captions are said, as for any other.
    pub handed: bool,
    /// Whether it is a card, or stands on one: its caption is by the pointer, paper edged in ink (`emphasis`).
    pub emphasis: bool,
    /// Whether what is on it is the page's own hands' to answer, and nothing under it is pressed through it.
    pub hands: bool,
    /// Whether a pointer alone has any use for it, to drag it by: a window's edge, the window itself. No key comes to it, and what
    /// stands on it is told and not it.
    pub dragged: bool,
}

impl Press {
    /// Something to press, called `name`, which shows its own words.
    pub fn new(name: impl Into<String>) -> Self {
        Press { name: name.into(), shows_words: true, ..Press::default() }
    }

    /// Something to press that shows no words, called `name`, and `label` to a pointer and a screen reader.
    pub fn labelled(name: impl Into<String>, label: impl Into<String>) -> Self {
        Press { name: name.into(), label: Some(label.into()), ..Press::default() }
    }

    /// Nothing to press, but in the way of what is under it (`keepsPresses`): a dialog's ground, a menu's, the rail's.
    pub fn hold() -> Self {
        Press { shows_words: true, ..Press::default() }
    }

    /// Nothing to press itself: the page's own hands answer whatever is done on it (a card, a wheel, a press past a layer),
    /// and what stands under it hears none of it.
    pub fn to_hands() -> Self {
        Press { hands: true, ..Press::hold() }
    }

    /// A field called `name`: a press puts the keys in it.
    pub fn field(name: impl Into<String>) -> Self {
        Press { name: name.into(), shows_words: true, text: true, ..Press::default() }
    }

    /// With what a press does.
    #[must_use]
    pub fn caption(mut self, words: impl Into<String>) -> Self {
        self.caption = Some(words.into());
        self
    }

    /// The same, called `name` by a screen reader ([`Press::called`]).
    #[must_use]
    pub fn told(mut self, name: impl Into<String>) -> Self {
        self.called = Some(name.into());
        self
    }

    /// With a menu of its own, for a right-click or a finger held on it.
    #[must_use]
    pub fn with_menu(mut self) -> Self {
        self.menu = true;
        self
    }

    /// Handed to its page, which follows the hand on it.
    #[must_use]
    pub fn handed(mut self) -> Self {
        self.handed = true;
        self
    }

    /// Handed to its page to be dragged by, and nothing else ([`Press::dragged`]).
    #[must_use]
    pub fn dragged(self) -> Self {
        Press { dragged: true, ..self.handed() }
    }

    /// With a tip, and the keys that do the same (`Tip(text, keys)`).
    #[must_use]
    pub fn tip(mut self, words: &str, keys: Option<&str>) -> Self {
        self.tip_words = keys.map(|_| words.len());
        self.tip = Some(keys.map_or_else(|| words.to_string(), |keys| format!("{words} \u{b7} {keys}")));
        self
    }

    /// Not to be pressed now while `off`, for `reason` when there is one to say.
    #[must_use]
    pub fn unless(mut self, off: bool, reason: Option<&str>) -> Self {
        self.off = off;
        self.reason = reason.filter(|_| off).map(str::to_string);
        self
    }

    /// Whether it is only in the way.
    pub fn holds(&self) -> bool {
        self.name.is_empty()
    }
}
