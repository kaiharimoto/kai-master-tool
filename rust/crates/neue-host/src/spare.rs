//! Room kept aside on the disk, for the moment there is none left (B1747): a file that holds nothing, made as the app opens. What is the
//! person's and is nowhere but in memory is written in its place as the app closes, or crashes, on a full disk: a deck's copy and the word of
//! it for the next start are a few kilobytes. Given away, or never made for want of room, it is made again once there is some: as the app comes
//! into sight, and as something is saved (B1902).

use neue_profile::DataRoot;

use crate::lost;

/// Where it lies: on this device alone, as all of that folder does.
pub const PATH: &str = "operator/spare";
/// How large it is: many decks, a long duel, the words typed to Ai.
const SIZE: usize = 256 * 1024;

/// It is there from now on, unless there is no room for it.
pub fn is_kept(root: &DataRoot) {
    lost::is_ready(root);
    is_there(root);
}

/// The same while the app goes on: what was left for the next start stands.
pub(crate) fn is_kept_again(root: &DataRoot) {
    if lost::heard(root).is_empty() {
        lost::is_ready(root);
    }
    is_there(root);
}

fn is_there(root: &DataRoot) {
    if root.size(PATH).is_ok_and(|size| size == SIZE as u64) {
        return;
    }
    // Of no pattern: a disk that makes files smaller keeps no room for one that says one thing over and over.
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let bytes = std::iter::repeat_with(|| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state.to_le_bytes()
    });
    let bytes: Vec<u8> = bytes.take(SIZE / 8).flatten().collect();
    let _ = root.create_dir("operator").and_then(|()| root.write(PATH, &bytes));
}

/// Its room given to whatever is to be written now. Whether there was any.
pub(crate) fn gives(root: &DataRoot) -> bool {
    !root.is_none(PATH) && root.remove_file(PATH).is_ok()
}

/// `write` tried, and once more in the spare room where it was not written.
pub(crate) fn in_need<T>(root: &DataRoot, write: impl Fn() -> Option<T>) -> Option<T> {
    write().or_else(|| gives(root).then(&write).flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is refused is tried once more once the room was given, and only where there was any.
    #[test]
    fn what_finds_no_room_is_written_in_the_spare_one() {
        let folder = DataRoot::scratch().expect("a folder");
        let root = folder.root();
        let fits = || root.is_none(PATH).then_some("written");
        assert_eq!(in_need(root, || None::<()>), None);
        is_kept(root);
        assert_eq!(in_need(root, fits), Some("written"));
        assert!(root.is_none(PATH) && !gives(root), "it is given once");
        is_kept(root);
        assert_eq!(in_need(root, || Some(1)), Some(1));
        assert!(!root.is_none(PATH), "nobody was in need of it");
    }
}
