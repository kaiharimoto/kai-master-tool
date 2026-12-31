//! The phone's camera, microphone and encoder, which a take is made with (`Capture.android.kt`): [`neue_takes::phone`], over
//! `Takes.java`. What is asked waits for the app's thread, as [`crate::voice`]'s does.

use std::sync::{Arc, OnceLock};

use neue_takes::phone::{Handheld, Phone};

/// Once a process: Java answers it whichever activity is on show.
fn own() -> &'static Arc<Phone> {
    static PHONE: OnceLock<Arc<Phone>> = OnceLock::new();
    PHONE.get_or_init(Arc::default)
}

/// Where what is asked waits, and Java's answers go.
pub fn phone() -> &'static Phone {
    own()
}

/// What takes are recorded with here.
pub fn device() -> Handheld {
    Handheld(Arc::clone(own()))
}

#[cfg(test)]
mod tests {
    use neue_takes::phone::{Piece, Told, told};

    type Is = fn(&Told) -> bool;

    /// The numbers and names Java has are these ones: nothing else would say when one of them moved.
    #[test]
    fn java_has_the_same_numbers() {
        let read = |name: &str| {
            let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/apk/src/main/java/rs/neue/preview/");
            std::fs::read_to_string(format!("{folder}{name}")).expect("the Java layer")
        };
        let (takes, video) = (read("Takes.java"), read("TakeVideo.java"));
        let kinds: [(&str, Is); 9] = [
            ("NAMES", |told| matches!(told, Told::Names(_))),
            ("OPEN", |told| matches!(told, Told::Open(..))),
            ("FAILED", |told| matches!(told, Told::Failed(_))),
            ("STALLS", |told| matches!(told, Told::Stalls(_))),
            ("GONE", |told| matches!(told, Told::Gone(_))),
            ("SIZE", |told| matches!(told, Told::Size(..))),
            ("DONE", |told| matches!(told, Told::Done)),
            ("RELEASED", |told| matches!(told, Told::Released)),
            ("SILENCED", |told| matches!(told, Told::Silenced(_))),
        ];
        for (kind, (name, is)) in (0..).zip(kinds) {
            assert!(takes.contains(&format!("    static final int {name} = {kind};")), "{name}");
            assert!(told(kind, 0, "2 2".into()).as_ref().is_some_and(is), "{name}");
        }
        for (name, piece) in [("NOTHING", Piece::Nothing), ("PICTURE", Piece::Picture), ("END", Piece::End)] {
            assert!(video.contains(&format!("private static final int {name} = {};", piece.number())), "{name}");
        }
        for what in ["cameras", "microphones", "camera", "microphone", "close", "size", "video"] {
            assert!(takes.contains(&format!("case \"{what}\":")), "{what}");
        }
        let (activity, asks) = (read("NeueActivity.java"), include_str!("asks.rs"));
        for (name, number) in [("TAKES", 25), ("SHARE_VIDEO", 26), ("PLAY", 41), ("DROPPED", 42)] {
            assert!(activity.contains(&format!("static final int {name} = {number};")), "{name}");
            assert!(asks.contains(&format!("pub const {name}: i32 = {number};")), "{name}");
        }
        // What another app lets go of here is read by the grant of that one drop, which goes back after it (B1555).
        for line in
            ["setOnDragListener(", "requestDragAndDropPermissions(event)", "brought(clip, DROPPED)", "grant.release()"]
        {
            assert_eq!(activity.matches(line).count(), 1, "{line}");
        }
    }
}
