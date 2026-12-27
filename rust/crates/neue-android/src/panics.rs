//! What a debug build's walk can provoke. A panic is written as the crash journal reads one by [`neue_host::panics`].

/// What the walk can provoke, by the number the Java layer hands over (`Rust.provoke`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provoked {
    /// A Rust panic on the app's thread.
    Panic,
    /// The process ended in native code (`abort`), for `ApplicationExitInfo`.
    Abort,
    /// The deck written to a document the platform makes (`CreateDocument`).
    Export,
    /// The deck's `ydke://` code to the share sheet.
    ShareText,
    /// The deck's `.ydkx` to the share sheet.
    ShareFile,
    /// One request to the pool's host, its status said.
    NetCheck,
    /// A deck changed with Auto save off, and then a panic on the app's thread.
    PanicUnsaved,
}

impl Provoked {
    /// The provocation numbered `n`, as `NeueActivity.java` numbers them.
    pub fn of(n: i32) -> Option<Self> {
        Some(match n {
            1 => Provoked::Panic,
            2 => Provoked::Abort,
            3 => Provoked::Export,
            4 => Provoked::ShareText,
            5 => Provoked::ShareFile,
            6 => Provoked::NetCheck,
            7 => Provoked::PanicUnsaved,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_walk_provokes_is_numbered_as_the_java_layer_numbers_it() {
        assert_eq!(Provoked::of(1), Some(Provoked::Panic));
        assert_eq!(Provoked::of(6), Some(Provoked::NetCheck));
        assert_eq!(Provoked::of(7), Some(Provoked::PanicUnsaved));
        assert_eq!(Provoked::of(8), None);
    }
}
