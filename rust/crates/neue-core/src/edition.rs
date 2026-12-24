//! Which of two apps this program is: the Rust preview, which stands beside the Kotlin app, or the app itself, which takes its
//! place (`docs/rust/R8.md`). One build is one of them for good: the `switched` feature says which, and nothing at run time can.
//!
//! What follows from it is the name, the releases it looks for and what it calls itself to servers. **Which data it opens does
//! not**: that is the wall's (`neue-profile`), and `DataRoot::taken` is asked wherever the data is what matters.

use crate::update::release_track::Track;

/// One of the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edition {
    /// What it is called: its window, its log's first line, a report.
    pub name: &'static str,
    /// Its releases for a desk.
    pub desk: Track,
    /// Its releases for a phone or a tablet.
    pub phone: Track,
    /// What it calls itself to a server: a name and nothing of the person's.
    pub agent: &'static str,
    /// Where a phone's browser hands back to it once somebody signed in, which its APK's manifest answers.
    pub back: &'static str,
}

/// The preview.
pub const PREVIEW: Edition = Edition {
    name: "Neue (Rust preview)",
    desk: Track::PREVIEW,
    phone: Track::PREVIEW,
    agent: "neue-preview",
    back: "neue-rust-preview://signed-in",
};

/// The app itself, by the Kotlin app's own names.
pub const NEUE: Edition = Edition {
    name: "Neue Master Tool",
    desk: Track::NEUE,
    phone: Track::PHONE,
    agent: "NeueMasterTool",
    back: "neuemastertool://signed-in",
};

/// Whether this program is the app itself.
pub const SWITCHED: bool = cfg!(feature = "switched");

/// This program's.
pub const THIS: Edition = if SWITCHED { NEUE } else { PREVIEW };

/// What this program is called.
pub const NAME: &str = THIS.name;

impl Edition {
    /// Its releases for the kind of device it was built for.
    #[must_use]
    pub const fn track(self) -> Track {
        if cfg!(target_os = "android") { self.phone } else { self.desk }
    }
}
