//! Where a card's picture is kept in the preview's own folder: under [`FOLDER`], by the last folder and file of the
//! address it was fetched from (`pictures/cards_small/<passcode>.jpg`), so a picture is asked for once (Coil keeps
//! Kotlin's in its disk cache, `ImageLoading.kt:35-42`, and YGOPRODeck asks that its pictures be kept rather than fetched
//! again, `ArtLibrary.kt:50-52`).

use std::time::Duration;

use neue_profile::DataRoot;

/// Where the pictures are kept in the preview's folder: under the folder and file name of their address
/// (`pictures/cards_small/<passcode>.jpg`).
pub const FOLDER: &str = "pictures";

/// Where the picture at `url` is kept in the preview's folder, and the folder it is in: [`FOLDER`], then its address's
/// last folder and file (`pictures/cards_small/<passcode>.jpg`), each a plain name; none for an address that has no such
/// names, which is fetched and not kept.
pub fn kept_as(url: &str) -> Option<(String, String)> {
    let path = url.split(['?', '#']).next()?;
    let mut parts = path.rsplit('/');
    let (file, folder) = (parts.next()?, parts.next()?);
    let plain = |name: &str| {
        !name.is_empty()
            && !name.starts_with('.')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    };
    if !plain(file) || !plain(folder) {
        return None;
    }
    Some((format!("{FOLDER}/{folder}"), format!("{FOLDER}/{folder}/{file}")))
}

/// How long after one picture is fetched the next may be (`ArtLibrary.MIN_INTERVAL_MS`).
const PACE: Duration = Duration::from_millis(90);

/// The picture at `url` for a guide's page: the one kept in `root`, else `fetch`ed and kept there. For a thread that has
/// time: one after another, no faster than the service asks for.
pub fn picture(root: &DataRoot, url: &str, fetch: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    let kept = kept_as(url);
    if let Some(bytes) = kept.as_ref().and_then(|(_, file)| root.read(file).ok()) {
        return Some(bytes);
    }
    let bytes = fetch(url);
    std::thread::sleep(PACE);
    let bytes = bytes?;
    if let Some((folder, file)) = kept {
        // One that cannot be kept is fetched again another time.
        let _ = root.create_dir(&folder).and_then(|()| root.write(&file, &bytes));
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::kept_as;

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
}
