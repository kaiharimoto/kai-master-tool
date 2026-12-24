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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_looks_for_its_own_releases_and_never_for_the_others() {
        let tags = ["neue-v2.0.0", "v2.0.0", "neue-rs-v0.4.0", "3ds-v1.0.0"];
        let own = |track: Track| tags.map(|tag| track.version_of(tag).expect("read"));
        let version = |version: &str| Some(version.to_string());
        assert_eq!(own(NEUE.desk), [version("2.0.0"), None, None, None]);
        assert_eq!(own(NEUE.phone), [None, version("2.0.0"), None, None]);
        for track in [PREVIEW.desk, PREVIEW.phone] {
            assert_eq!(own(track), [None, None, version("0.4.0"), None]);
        }
    }

    #[test]
    fn a_build_is_the_preview_unless_it_was_asked_to_be_the_app() {
        assert_eq!(THIS, if cfg!(feature = "switched") { NEUE } else { PREVIEW });
        assert_eq!(NAME == "Neue Master Tool", SWITCHED);
    }
}
