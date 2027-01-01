//! Which of two apps this program is: the Rust preview, which stands beside the Kotlin app, or the app itself, which takes its
//! place (`docs/rust/R8.md`). One build is one of them for good: the `switched` feature says which, and nothing at run time can.
//!
//! What follows from it is the name, the releases it looks for and what it calls itself to servers. **Which data it opens does
//! not**: that is the wall's (`neue-profile`), and `DataRoot::taken` is asked wherever the data is what matters.

use crate::operator::unattended;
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
    /// What a desk starts it by itself under. The app itself uses the Kotlin app's names, so that what the person had switched on
    /// there is replaced, not started twice, and can be switched off.
    pub starts: Starts,
}

/// The names of the entries a desk starts an app by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Starts {
    /// `Unattended.TASK`: Keep Neue running's task on Windows, and its file at sign-in.
    pub task: &'static str,
    /// `Unattended.AGENT`: Keep Neue running's agent on a Mac.
    pub agent: &'static str,
    /// `LoginStart.NAME`: Start at login's value in Windows' Run key.
    pub run: &'static str,
    /// Start at login's agent on a Mac.
    pub login: &'static str,
    /// Start at login's file on Linux.
    pub autostart: &'static str,
}

/// The preview.
pub const PREVIEW: Edition = Edition {
    name: "Neue (Rust preview)",
    desk: Track::PREVIEW,
    phone: Track::PREVIEW,
    agent: "neue-preview",
    back: "neue-rust-preview://signed-in",
    starts: Starts {
        task: "Neue (Rust preview) keep running",
        agent: "io.github.kaiharimoto.neue-rs-preview.keeprunning",
        run: "NeueRustPreview",
        login: "io.github.kaiharimoto.neue-rs-preview.login",
        autostart: "neue-rs-preview.desktop",
    },
};

/// The app itself, by the Kotlin app's own names.
pub const NEUE: Edition = Edition {
    name: "Neue Master Tool",
    desk: Track::NEUE,
    phone: Track::PHONE,
    agent: "NeueMasterTool",
    back: "neuemastertool://signed-in",
    starts: Starts {
        task: unattended::TASK,
        agent: unattended::AGENT,
        run: "NeueMasterTool",
        login: "com.kaiharimoto.neue.login",
        autostart: "neue-master-tool.desktop",
    },
};

/// Whether this program is the app itself.
pub const SWITCHED: bool = cfg!(feature = "switched");

/// This program's.
pub const THIS: Edition = if SWITCHED { NEUE } else { PREVIEW };

/// What this program is called.
pub const NAME: &str = THIS.name;

impl Edition {
    /// `first`, and in the preview `more` after it: what holds only while the Kotlin app stands beside this one.
    #[must_use]
    pub fn says(self, first: &str, more: &str) -> String {
        if self == NEUE { first.to_string() } else { format!("{first} {more}") }
    }

    /// Its releases for the kind of device it was built for.
    #[must_use]
    pub const fn track(self) -> Track {
        if cfg!(target_os = "android") { self.phone } else { self.desk }
    }
}
