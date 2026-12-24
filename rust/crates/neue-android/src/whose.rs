//! Whose the file being chosen is: the builder's deck, a web's own file, a deck for a web, or the remote's. Android may end the app while
//! its picker stands over it, and hands the file to the app it makes after; so who asked is kept in the preview's folder
//! until the answer comes. Without it a deck chosen for a web was put on the builder.

use neue_profile::DataRoot;

/// Where who asked is kept, while it is not the builder.
const FILE: &str = "asked-for.txt";

const WEB_FILE: &str = "a web's file";
const WEB: &str = "web ";
const REMOTE: &str = "the remote";

/// Who asked for what is being read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Whose {
    /// The builder's deck.
    #[default]
    Builder,
    /// A web's own file.
    WebFile,
    /// A deck for the web of this id.
    Web(String),
    /// The remote's: a desk's code, to pair this phone by.
    Remote,
}

impl Whose {
    /// Who asked before this process began: the builder where nothing says so.
    pub fn kept(root: Option<&DataRoot>) -> Self {
        let kept = root.and_then(|root| root.read(FILE).ok()).and_then(|bytes| String::from_utf8(bytes).ok());
        match kept.as_deref() {
            Some(WEB_FILE) => Whose::WebFile,
            Some(REMOTE) => Whose::Remote,
            Some(other) => other.strip_prefix(WEB).map_or(Whose::Builder, |id| Whose::Web(id.to_string())),
            None => Whose::Builder,
        }
    }

    /// Kept for a process after this one. A folder that will not be written leaves it to this process alone.
    pub fn keep(&self, root: Option<&DataRoot>) {
        let Some(root) = root else { return };
        let _ = match self {
            // Only what was kept is taken away: the builder asks far more often than a web does.
            Whose::Builder if root.read(FILE).is_err() => Ok(()),
            Whose::Builder => root.remove_file(FILE),
            Whose::WebFile => root.write(FILE, WEB_FILE.as_bytes()),
            Whose::Remote => root.write(FILE, REMOTE.as_bytes()),
            Whose::Web(id) => root.write(FILE, format!("{WEB}{id}").as_bytes()),
        };
    }

    /// Who asked, the answer having come: nobody waits after it.
    #[allow(clippy::must_use_candidate, clippy::return_self_not_must_use)] // An ask put away is taken for nobody.
    pub fn taken(&mut self, root: Option<&DataRoot>) -> Self {
        let whose = std::mem::take(self);
        Whose::Builder.keep(root);
        whose
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_asked_outlives_the_app_until_the_answer_comes() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let root = Some(&root);
        assert_eq!(Whose::kept(root), Whose::Builder, "nobody asked");
        for asked in [Whose::WebFile, Whose::Remote, Whose::Web("w-1 a".into())] {
            asked.keep(root);
            // The app made again while the picker stood over it.
            let mut after = Whose::kept(root);
            assert_eq!(after, asked);
            assert_eq!(after.taken(root), asked);
            assert_eq!((after, Whose::kept(root)), (Whose::Builder, Whose::Builder), "told once");
        }
        // The builder's own ask after a web's that never came back.
        Whose::Web("w-1".into()).keep(root);
        Whose::Builder.keep(root);
        assert_eq!(Whose::kept(root), Whose::Builder);
        Whose::WebFile.keep(None);
        assert_eq!(Whose::kept(None), Whose::Builder);
    }
}
