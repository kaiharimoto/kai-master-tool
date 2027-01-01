//! Where a card's picture is kept in the preview's own folder: under [`FOLDER`], by the last folder and file of the
//! address it was fetched from (`pictures/cards_small/<passcode>.jpg`), so a picture is asked for once (Coil keeps
//! Kotlin's in its disk cache, `ImageLoading.kt:35-42`, and YGOPRODeck asks that its pictures be kept rather than fetched
//! again, `ArtLibrary.kt:50-52`).

use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use neue_profile::{DataRoot, Refusal};

pub use neue_pages::art_library::{PICTURES as FOLDER, kept_as};
use neue_pages::own_art::is_picture;

/// The most the pictures may hold together, in bytes: what Kotlin gives its loader's disk cache (`maxSizeBytes`,
/// `ImageLoading.kt`). Every card's small render is under half of it.
pub const MOST: u64 = 512 * 1024 * 1024;

/// How much is kept between two looks at what they hold together.
const BETWEEN: u64 = 32 * 1024 * 1024;

/// The folder of the small renders, which every page draws: the last to go.
const SMALL: &str = "pictures/cards_small/";

/// How much was kept since the pictures were last looked over; none before the first look of a run.
static SINCE: Mutex<Option<u64>> = Mutex::new(None);

/// `bytes` kept as `file` in `folder`, both as [`kept_as`] names them, and the pictures held to [`MOST`]: looked over at a
/// run's first and at every [`BETWEEN`] after. It reads the disk, so never on the window's thread.
///
/// # Errors
///
/// It was not kept: why.
pub fn keep(root: &DataRoot, (folder, file): &(String, String), bytes: &[u8]) -> Result<(), Refusal> {
    root.create_dir(folder).and_then(|()| root.write(file, bytes))?;
    let due = {
        let mut since = SINCE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = since.map_or(BETWEEN, |since| since.saturating_add(bytes.len() as u64));
        let due = now >= BETWEEN;
        *since = Some(if due { 0 } else { now });
        due
    };
    if due {
        hold(root, MOST);
    }
    Ok(())
}

/// The pictures under [`FOLDER`], and nothing else of the folder's, brought to seven eighths of `most` bytes where they hold
/// more: those kept longest ago first, and the small renders after every other. One let go of is fetched again when it is
/// wanted. How many went.
pub fn hold(root: &DataRoot, most: u64) -> usize {
    let mut all: Vec<(bool, SystemTime, String, u64)> = Vec::new();
    for file in root.files(FOLDER).unwrap_or_default() {
        if let Ok((size, at)) = root.stamp(&file) {
            all.push((file.starts_with(SMALL), at, file, size));
        }
    }
    let mut held: u64 = all.iter().map(|(.., size)| size).sum();
    if held <= most {
        return 0;
    }
    all.sort();
    let mut went = 0;
    for (.., file, size) in all {
        if held <= most / 8 * 7 {
            break;
        }
        if root.remove_file(&file).is_ok() {
            held -= size;
            went += 1;
        }
    }
    went
}

/// How long after one picture is fetched the next may be (`ArtLibrary.MIN_INTERVAL_MS`).
const PACE: Duration = Duration::from_millis(90);

/// The picture at `url` for a guide's page: the one kept in `root`, else `fetch`ed and kept there. For a thread that has
/// time: one after another, no faster than the service asks for.
pub fn picture(root: &DataRoot, url: &str, fetch: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    let kept = kept_as(url);
    if let Some(bytes) = kept.as_ref().and_then(|(_, file)| root.read(file).ok()).filter(|bytes| is_picture(bytes)) {
        return Some(bytes);
    }
    let bytes = fetch(url);
    std::thread::sleep(PACE);
    // A page that came in its place is none, and would stand for the card from then on.
    let bytes = bytes.filter(|bytes| is_picture(bytes))?;
    if let Some(kept) = kept {
        // One that cannot be kept is fetched again another time.
        let _ = keep(root, &kept, &bytes);
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use neue_profile::DataRoot;

    use super::{hold, keep, kept_as};

    #[test]
    fn the_pictures_are_held_to_their_most_and_nothing_else_is_touched() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = Arc::new(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
        // A person's own, the art library's, and what a careless walk might take for a picture kept.
        for own in ["art/own/1.png", "art/2.jpg", "pictures.json"] {
            if let Some((folder, _)) = own.rsplit_once('/') {
                root.create_dir(folder).expect("made");
            }
            root.write(own, &[1; 5_000]).expect("written");
        }
        // The oldest is a small render, and it stays while there is a large one to let go of.
        for (n, folder) in ["cards_small", "cards", "cards", "cards_small", "cards"].into_iter().enumerate() {
            let kept = kept_as(&format!("https://example.invalid/{folder}/{n}.jpg")).expect("a name");
            keep(&root, &kept, &[2; 1_000]).expect("kept");
            std::thread::sleep(Duration::from_millis(20));
        }
        let left = || root.files("pictures").expect("read");
        assert_eq!((hold(&root, 5_000), left().len()), (0, 5), "as much as there may be");
        assert_eq!(hold(&root, 4_600), 1, "brought to seven eighths");
        let one = "pictures/cards/1.jpg".to_string();
        assert!(left().len() == 4 && !left().contains(&one), "{:?}", left());
        assert_eq!(hold(&root, 2_400), 2);
        assert_eq!(left(), ["pictures/cards_small/0.jpg", "pictures/cards_small/3.jpg"]);
        assert_eq!(hold(&root, 1_200), 1);
        assert_eq!(left(), ["pictures/cards_small/3.jpg"], "then the oldest of those");
        for own in ["art/own/1.png", "art/2.jpg", "pictures.json"] {
            assert_eq!(root.size(own).expect("there"), 5_000, "{own}");
        }
    }

    #[test]
    fn a_picture_is_kept_under_its_address_s_last_folder_and_file() {
        assert_eq!(
            kept_as("https://images.ygoprodeck.com/images/cards_small/900000001.jpg"),
            Some(("pictures/cards_small".into(), "pictures/cards_small/900000001.jpg".into()))
        );
        assert_eq!(
            kept_as("https://images.ygoprodeck.com/images/cards/900000001.jpg?x=1"),
            Some(("pictures/cards".into(), "pictures/cards/900000001.jpg".into()))
        );
        for odd in ["https://images.ygoprodeck.com/", "https://images.ygoprodeck.com/images/../x.jpg", "x", ""] {
            assert_eq!(kept_as(odd), None, "{odd}");
        }
    }

    /// A network's sign-in page with a 200 on it was kept for the card, and every guide's page made after it had no picture there.
    #[test]
    fn a_page_in_a_pictures_place_is_not_kept_and_is_asked_for_again() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let url = "https://example.invalid/cards_small/900000001.jpg";
        let (folder, file) = kept_as(url).expect("a name");
        let page = b"<!DOCTYPE html><html>Sign in</html>".to_vec();
        assert_eq!(super::picture(&root, url, &|_| Some(page.clone())), None);
        assert!(root.is_none(&file));
        // One that an older version kept goes as soon as there is a picture.
        root.create_dir(&folder).expect("made");
        root.write(&file, &page).expect("written");
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0].to_vec();
        assert_eq!(super::picture(&root, url, &|_| Some(jpeg.clone())), Some(jpeg.clone()));
        assert_eq!(super::picture(&root, url, &|_| None), Some(jpeg));
    }
}
