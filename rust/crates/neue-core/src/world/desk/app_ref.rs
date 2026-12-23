//! `core/world/desk/AppRef.kt`: the eight apps every world has, and which app a window, an icon or a cell is.
//!
//! Parity lane: `world-desk`.

/// `BuiltInApp`, in the order their `Alt` keys number them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltInApp {
    /// The world's files.
    Files,
    /// Where Ai's code is typed.
    Editor,
    /// Where a run prints.
    Terminal,
    /// The world's pages.
    Browser,
    /// Ai's conversation.
    Thoughts,
    /// The studies engineered into the app.
    Instruments,
    /// The decks and what Ai knows of them.
    Library,
    /// The library of written effects.
    Effects,
}

impl BuiltInApp {
    /// `BuiltInApp.entries`.
    pub const ENTRIES: [Self; 8] = [
        Self::Files,
        Self::Editor,
        Self::Terminal,
        Self::Browser,
        Self::Thoughts,
        Self::Instruments,
        Self::Library,
        Self::Effects,
    ];

    /// `id`: the word `desk.json` keeps.
    #[must_use]
    pub fn id(self) -> &'static str {
        self.row().0
    }

    /// `title`.
    #[must_use]
    pub fn title(self) -> &'static str {
        self.row().1
    }

    /// `alt`: the number its `Alt` key has.
    #[must_use]
    pub fn alt(self) -> i32 {
        self.row().2
    }

    /// `pinned`: whether a fresh device pins it to the taskbar.
    #[must_use]
    pub fn pinned(self) -> bool {
        self.row().3
    }

    /// `comfortW` and `comfortH`: the size it opens at, as fractions of the work area.
    #[must_use]
    pub fn comfort(self) -> (f64, f64) {
        self.row().4
    }

    fn row(self) -> (&'static str, &'static str, i32, bool, (f64, f64)) {
        match self {
            Self::Files => ("files", "Files", 1, true, (0.26, 0.62)),
            Self::Editor => ("editor", "Editor", 2, true, (0.52, 0.72)),
            Self::Terminal => ("terminal", "Terminal", 3, true, (0.48, 0.38)),
            Self::Browser => ("browser", "Browser", 4, true, (0.64, 0.86)),
            Self::Thoughts => ("thoughts", "Thoughts", 5, true, (0.32, 0.86)),
            Self::Instruments => ("instruments", "Instruments", 6, false, (0.44, 0.66)),
            Self::Library => ("library", "Library", 7, false, (0.64, 0.86)),
            Self::Effects => ("effects", "Effects", 8, false, (0.56, 0.82)),
        }
    }

    /// `BuiltInApp.of(id)`.
    #[must_use]
    pub fn of(id: &str) -> Option<Self> {
        Self::ENTRIES.into_iter().find(|a| a.id() == id)
    }

    /// `ref`.
    #[must_use]
    pub fn app(self) -> AppRef {
        AppRef::BuiltIn(self)
    }
}

/// `AppRef`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppRef {
    /// `AppRef.BuiltIn`.
    BuiltIn(BuiltInApp),
    /// `AppRef.Made`: an app Ai made, by its slug.
    Made(String),
}

/// `AppRef.MADE`.
pub const MADE: &str = "app:";

impl AppRef {
    /// `key`: `files`, `editor` … for a built-in, `app:<slug>` for an app Ai made. A window's id too.
    #[must_use]
    pub fn key(&self) -> String {
        match self {
            Self::BuiltIn(kind) => kind.id().to_string(),
            Self::Made(slug) => format!("{MADE}{slug}"),
        }
    }

    /// `AppRef.parse(key)`: none for a word this build does not know.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        match key.strip_prefix(MADE) {
            Some(slug) => is_slug(slug).then(|| Self::Made(slug.to_string())),
            None => BuiltInApp::of(key).map(BuiltInApp::app),
        }
    }
}

/// `AppRef.SLUG.matches(s)`: what a made app's folder may be called.
#[must_use]
pub fn is_slug(s: &str) -> bool {
    (1..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
