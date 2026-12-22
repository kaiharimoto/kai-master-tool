//! The desk's own file dialogs (rfd) and clipboard (arboard), as `neue_host::system` asks for them.
//!
//! A dialog is asked for on the window's thread, which macOS wants, and waited for on one of its own: what was chosen is
//! read, or written, there too, and how it ended goes back to the window as an event.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use neue_host::system::{Answer, Opens, Pasted, Saves, System, named_png};
use rfd::{AsyncFileDialog, FileHandle};

/// The most a file that is opened may hold: no deck and no picture is as large.
const MOST: u64 = 64 * 1024 * 1024;

type Tell = Arc<dyn Fn(Answer) + Send + Sync>;

/// The desk's.
pub struct Desk {
    tell: Tell,
    /// Kept while the window lives: on X11 what was copied is given out by whoever copied it.
    #[cfg(not(windows))]
    clipboard: Option<arboard::Clipboard>,
}

impl Desk {
    /// Its dialogs' ends told to `tell`.
    pub fn new(tell: impl Fn(Answer) + Send + Sync + 'static) -> Self {
        Desk {
            tell: Arc::new(tell),
            #[cfg(not(windows))]
            clipboard: None,
        }
    }

    /// `dialog` waited for on a thread of its own, and what was `chosen` with it told.
    fn wait(
        &self,
        dialog: impl Future<Output = Option<FileHandle>> + Send + 'static,
        chosen: impl FnOnce(PathBuf) -> Answer + Send + 'static,
    ) {
        let tell = Arc::clone(&self.tell);
        let spawned = thread::Builder::new().name(String::from("dialog")).spawn(move || {
            let answer = match pollster::block_on(dialog) {
                Some(file) => chosen(file.path().to_path_buf()),
                None => Answer::Closed,
            };
            tell(answer);
        });
        if let Err(why) = spawned {
            eprintln!("the dialog's thread did not start: {why}");
            (self.tell)(Answer::Closed);
        }
    }

    #[cfg(not(windows))]
    fn clipboard(&mut self) -> Result<&mut arboard::Clipboard, String> {
        if self.clipboard.is_none() {
            self.clipboard = Some(arboard::Clipboard::new().map_err(|why| why.to_string())?);
        }
        self.clipboard.as_mut().ok_or_else(|| "there is none".to_string())
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// What the file at `path` holds, or why it is not read.
pub fn read(path: &Path) -> Result<Vec<u8>, String> {
    let file = std::fs::metadata(path).map_err(|why| why.to_string())?;
    if !file.is_file() {
        return Err("it is not a file".into());
    }
    if file.len() > MOST {
        return Err("it is too large".into());
    }
    std::fs::read(path).map_err(|why| why.to_string())
}

impl System for Desk {
    fn open(&mut self, what: Opens) {
        let words = match &what {
            Opens::Deck | Opens::Web(_) => "Decks",
            Opens::Picture => "Pictures",
        };
        let dialog = AsyncFileDialog::new().set_title(what.title()).add_filter(words, what.kinds()).pick_file();
        self.wait(dialog, move |path| Answer::Opened(what, name_of(&path), read(&path)));
    }

    fn save(&mut self, what: Saves, name: &str, bytes: Vec<u8>) {
        let dialog = AsyncFileDialog::new().set_title(what.title()).set_file_name(name).save_file();
        self.wait(dialog, move |path| {
            let name = if matches!(what, Saves::Picture(_)) { named_png(&name_of(&path)) } else { name_of(&path) };
            let wrote = std::fs::write(path.with_file_name(&name), bytes);
            Answer::Saved(what, name, wrote.map_err(|why| why.to_string()))
        });
    }

    #[cfg(not(windows))]
    fn copy(&mut self, words: &str) -> Result<(), String> {
        self.clipboard()?.set_text(words).map_err(|why| why.to_string())
    }

    #[cfg(windows)]
    fn copy(&mut self, _: &str) -> Result<(), String> {
        Err(NOT_ON_WINDOWS.into())
    }

    #[cfg(not(windows))]
    fn paste(&mut self) -> Result<Option<Pasted>, String> {
        use arboard::Error::ContentNotAvailable;
        let clipboard = self.clipboard()?;
        // A picture's file copied in a folder, before a picture itself.
        let files = clipboard.get().file_list().unwrap_or_default();
        let picture = |path: &&PathBuf| {
            let kind = path.extension().map(|kind| kind.to_string_lossy().to_lowercase());
            kind.is_some_and(|kind| Opens::Picture.kinds().contains(&&*kind))
        };
        if let Some(file) = files.iter().find(picture) {
            return read(file).map(|bytes| Some(Pasted::File(bytes)));
        }
        match clipboard.get_image() {
            Ok(image) => Ok(Some(Pasted::Pixels(image.width, image.height, image.bytes.into_owned()))),
            Err(ContentNotAvailable) => Ok(None),
            Err(why) => Err(why.to_string()),
        }
    }

    #[cfg(windows)]
    fn paste(&mut self) -> Result<Option<Pasted>, String> {
        Err(NOT_ON_WINDOWS.into())
    }
}

/// Why nothing is copied or pasted there.
#[cfg(windows)]
const NOT_ON_WINDOWS: &str = "the preview has no clipboard on Windows yet";

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn a_folder_and_what_is_not_there_are_not_read_and_a_file_is() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(read(here), Err("it is not a file".into()));
        assert!(read(&here.join("nothing")).is_err());
        assert!(read(&here.join("Cargo.toml")).is_ok_and(|bytes| bytes.starts_with(b"[package]")));
    }

    /// `xvfb-run -a cargo test -p neue-app -- --ignored`: another holder of the clipboard is given what was copied, and what
    /// it copies is pasted.
    #[test]
    #[ignore = "needs a display of its own"]
    fn the_clipboard_goes_both_ways() {
        let mut desk = Desk::new(|_| {});
        let mut other = arboard::Clipboard::new().expect("a clipboard");
        desk.copy("ydke://made-up").expect("copied");
        assert_eq!(other.get_text().expect("words"), "ydke://made-up");
        assert_eq!(desk.paste(), Ok(None), "words are no picture");
        let bytes = [255, 0, 0, 255].repeat(6);
        let image = arboard::ImageData { width: 3, height: 2, bytes: bytes.clone().into() };
        other.set_image(image).expect("a picture copied");
        assert_eq!(desk.paste(), Ok(Some(Pasted::Pixels(3, 2, bytes))));
    }
}
