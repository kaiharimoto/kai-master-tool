//! The desk's own file dialogs (rfd) and clipboard (arboard), as `neue_host::system` asks for them.
//!
//! A dialog is asked for on the window's thread, which macOS wants, and waited for on one of its own: what was chosen is
//! read, or written, there too, and how it ended goes back to the window as an event. A page and a folder are opened by the
//! system's own opener, a program of its own handed the address as one argument: no shell reads it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use neue_host::system::{Answer, Installs, Opens, Pasted, Saves, System};
use neue_profile::DataRoot;
use rfd::{AsyncFileDialog, FileHandle, MessageDialog};

use crate::crashes;
use crate::launch::{self, Launches};

type Tell = Arc<dyn Fn(Answer) + Send + Sync>;

/// `words` in the system's own box, before the app has a window: Windows and the Mac draw it themselves, and on Linux it needs
/// zenity, without which only the terminal says it.
pub fn say(title: &str, words: &str) {
    let _ = MessageDialog::new().set_title(title).set_description(words).show();
}

/// The desk's.
pub struct Desk {
    tell: Tell,
    /// Kept while the window lives: on X11 what was copied is given out by whoever copied it.
    clipboard: Option<arboard::Clipboard>,
    /// What puts a newer version over this one; none where the system or the person does.
    launch: Option<Launches>,
}

impl Desk {
    /// Its dialogs' ends told to `tell`.
    pub fn new(tell: impl Fn(Answer) + Send + Sync + 'static) -> Self {
        Desk { tell: Arc::new(tell), clipboard: None, launch: None }
    }

    /// A newer version put over this one by `launch`.
    pub fn updated_by(self, launch: Option<Launches>) -> Self {
        Desk { launch, ..self }
    }

    /// `dialog` waited for on a thread of its own, and what was `chosen` with it told.
    fn wait(
        &self,
        dialog: impl Future<Output = Option<FileHandle>> + Send + 'static,
        chosen: impl FnOnce(PathBuf) -> Answer + Send + 'static,
    ) {
        let tell = Arc::clone(&self.tell);
        #[cfg(target_os = "linux")]
        nowhere::listen();
        let spawned = thread::Builder::new().name(String::from("dialog")).spawn(move || {
            let answer = match pollster::block_on(dialog) {
                Some(file) => chosen(file.path().to_path_buf()),
                #[cfg(target_os = "linux")]
                None if nowhere::told() => Answer::Nowhere,
                None => Answer::Closed,
            };
            tell(answer);
        });
        if let Err(why) = spawned {
            eprintln!("the dialog's thread did not start: {why}");
            (self.tell)(Answer::Closed);
        }
    }

    fn clipboard(&mut self) -> Result<&mut arboard::Clipboard, String> {
        if self.clipboard.is_none() {
            self.clipboard = Some(arboard::Clipboard::new().map_err(|why| why.to_string())?);
        }
        self.clipboard.as_mut().ok_or_else(|| "there is none".to_string())
    }
}

/// Whether a dialog could stand at all. rfd asks the desktop's portal, and zenity where there is none; with neither it hands
/// back what a dialog put away does, and tells only its log.
#[cfg(target_os = "linux")]
mod nowhere {
    use std::sync::atomic::{AtomicBool, Ordering};

    use log::{Level, LevelFilter, Log, Metadata, Record};

    pub(super) struct Listener(AtomicBool);

    pub(super) static LISTENER: Listener = Listener(AtomicBool::new(false));

    impl Log for Listener {
        fn enabled(&self, of: &Metadata<'_>) -> bool {
            of.level() == Level::Error && of.target().starts_with("rfd")
        }

        fn log(&self, record: &Record<'_>) {
            // The last of the two ways, and it failed too.
            if self.enabled(record.metadata()) && record.args().to_string().contains("with zenity") {
                self.0.store(true, Ordering::Relaxed);
            }
        }

        fn flush(&self) {}
    }

    /// rfd's log heard from now on, from before a dialog is asked for.
    pub(super) fn listen() {
        if log::set_logger(&LISTENER).is_ok() {
            log::set_max_level(LevelFilter::Error);
        }
        LISTENER.0.store(false, Ordering::Relaxed);
    }

    /// Whether the dialog that has just ended never stood.
    pub(super) fn told() -> bool {
        LISTENER.0.swap(false, Ordering::Relaxed)
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// `program` as it is started with `arguments`. Windows' Explorer reads its own command line, and ends a path at a comma that stands in no
/// quotation marks, which are only put about one with a blank in it: a folder called `main,side` is some other one to it. So the
/// path it is handed always stands in them (B1587); no name on Windows has one in it.
fn handed(program: &str, arguments: &[&str]) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    if program == EXPLORER {
        for path in arguments {
            std::os::windows::process::CommandExt::raw_arg(&mut command, format!("\"{}\"", path.replace('"', "")));
        }
        return command;
    }
    command.args(arguments);
    command
}

/// Why `program` did not start, in words that name none of ours: who has not got it has nothing that opens such a thing (B1750).
fn unstarted(program: &str, why: &std::io::Error) -> String {
    match why.kind() {
        std::io::ErrorKind::NotFound => "this system has nothing to open it with".to_string(),
        _ => format!("{program}: {why}"),
    }
}

/// `program` started with `arguments`, and waited for on a thread of its own so nothing of it is left behind.
fn start(program: &str, arguments: &[&str]) -> Result<(), String> {
    let mut started = handed(program, arguments).spawn().map_err(|why| unstarted(program, &why))?;
    let wait = move || {
        let _ = started.wait();
    };
    thread::Builder::new().name("opener".into()).spawn(wait).map(|_| ()).map_err(|why| why.to_string())
}

/// How long what opens a folder is judged by how it ends: one still at it by then has something open.
const JUDGED: Duration = Duration::from_secs(10);

/// [`start`], for the file or the folder at `path`: `failed` is told where what was started ends within [`JUDGED`] and says that it
/// failed, as `xdg-open` does with no file manager (B1191). Windows' own ends so whether it opened one or not.
fn opens(program: &str, arguments: &[&str], failed: impl FnOnce() + Send + 'static) -> Result<(), String> {
    let mut started = handed(program, arguments).spawn().map_err(|why| unstarted(program, &why))?;
    let began = Instant::now();
    let wait = move || {
        let ended = started.wait();
        if !cfg!(windows) && ended.is_ok_and(|how| !how.success()) && began.elapsed() < JUDGED {
            failed();
        }
    };
    thread::Builder::new().name("opener".into()).spawn(wait).map(|_| ()).map_err(|why| why.to_string())
}

/// Windows' file manager.
const EXPLORER: &str = "explorer";

/// What this system opens a page and a folder with.
fn opener(what: &str) -> (&'static str, Vec<&str>) {
    if cfg!(target_os = "windows") {
        // The registered browser, or the file manager: `explorer` opens either and is handed no command line of its own.
        if what.starts_with("https://") {
            ("rundll32", vec!["url.dll,FileProtocolHandler", what])
        } else {
            (EXPLORER, vec![what])
        }
    } else if cfg!(target_os = "macos") {
        ("open", vec![what])
    } else {
        ("xdg-open", vec![what])
    }
}

/// What this computer is called (`SyncPlatform.deviceName`).
pub fn device_name() -> String {
    let named = gethostname::gethostname().to_string_lossy().into_owned();
    let named = named.strip_suffix(".local").unwrap_or(&named);
    if neue_core::kotlin::is_blank(named) { "This computer".to_string() } else { named.to_string() }
}

/// What the file at `path` holds, or why it is not read: one of more than `most` bytes is not.
pub fn read(path: &Path, most: u64) -> Result<Vec<u8>, String> {
    let file = std::fs::metadata(path).map_err(|why| why.to_string())?;
    if !file.is_file() {
        return Err("it is not a file".into());
    }
    if file.len() > most {
        return Err("it is too large".into());
    }
    std::fs::read(path).map_err(|why| why.to_string())
}

/// JPEGs by other endings than `.jpg`: a browser on Windows saves one as `.jfif`.
const JPEGS: [&str; 2] = ["jfif", "jpe"];

/// The endings a dialog shows for `kinds` (B1600): a JPEG's others with `.jpg`, and on Linux, whose dialogs tell capitals apart, each
/// in capitals as well.
fn shown(kinds: &[&str]) -> Vec<String> {
    let others = JPEGS.iter().filter(|_| kinds.contains(&"jpg"));
    let small: Vec<String> = kinds.iter().chain(others).map(ToString::to_string).collect();
    let capitals: Vec<String> =
        if cfg!(target_os = "linux") { small.iter().map(|kind| kind.to_uppercase()).collect() } else { Vec::new() };
    small.into_iter().chain(capitals).collect()
}

/// What the file at `path` is handed on as: a JPEG by one of its other endings as a `.jpg`, for artwork is told apart by its name.
fn handed_on(path: &Path) -> String {
    let name = name_of(path);
    match name.rsplit_once('.') {
        Some((bare, kind)) if JPEGS.iter().any(|other| kind.eq_ignore_ascii_case(other)) => format!("{bare}.jpg"),
        _ => name,
    }
}

/// Whether the file at `path` is a picture by its name, copied in a folder to be pasted.
fn a_picture(path: &Path) -> bool {
    let kind = path.extension().map(|kind| kind.to_string_lossy().to_lowercase());
    kind.is_some_and(|kind| shown(Opens::Picture.kinds()).contains(&kind))
}

/// What is said of a file written beside `chosen` under `name`: where it lies, or why it was not.
fn saved(what: Saves, name: String, chosen: &Path, wrote: Result<(), String>) -> Answer {
    match (wrote, chosen.parent()) {
        (Ok(()), Some(folder)) => Answer::SavedIn(what, name, folder.to_path_buf()),
        (wrote, _) => Answer::Saved(what, name, wrote),
    }
}

/// The file `from` copied to `to`: over what was there only once it is whole, and never over itself.
fn copied(from: &Path, to: &Path) -> Result<(), String> {
    let same = |one: &Path| one.canonicalize().ok();
    if same(to).is_some_and(|to| Some(to) == same(from)) {
        return Ok(());
    }
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let whole = |_| std::fs::OpenOptions::new().write(true).open(&part).and_then(|file| neue_profile::settled(&file));
    let done = std::fs::copy(from, &part).and_then(whole).and_then(|()| neue_profile::in_its_place(part.as_ref(), to));
    done.map_err(|why| {
        let _ = std::fs::remove_file(&part);
        why.to_string()
    })
}

impl System for Desk {
    fn open(&mut self, what: Opens) {
        let words = match &what {
            Opens::Deck | Opens::Web(_) => "Decks",
            Opens::Picture => "Pictures",
            Opens::Talk => "Presentations",
            Opens::Backup => "Backups",
            Opens::Art => "Artwork",
            Opens::Findings => "Findings",
        };
        let most = what.most();
        let dialog = AsyncFileDialog::new().set_title(what.title()).add_filter(words, &shown(what.kinds())).pick_file();
        self.wait(dialog, move |path| Answer::Opened(what, handed_on(&path), read(&path, most)));
    }

    fn folder(&mut self, title: &str) {
        self.wait(AsyncFileDialog::new().set_title(title).pick_folder(), Answer::Folder);
    }

    fn save(&mut self, what: Saves, name: &str, bytes: Vec<u8>) {
        let dialog = AsyncFileDialog::new().set_title(what.title(name)).set_file_name(name).save_file();
        let offered = name.to_string();
        self.wait(dialog, move |path| {
            let name = what.named(&offered, &name_of(&path), |name| path.with_file_name(name).exists());
            let wrote = std::fs::write(path.with_file_name(&name), bytes);
            saved(what, name, &path, wrote.map_err(|why| why.to_string()))
        });
    }

    fn keep(&mut self, name: &str, from: PathBuf) {
        let what = Saves::Document(0);
        let dialog = AsyncFileDialog::new().set_title(what.title(name)).set_file_name(name).save_file();
        let offered = name.to_string();
        self.wait(dialog, move |path| {
            let name = what.named(&offered, &name_of(&path), |name| path.with_file_name(name).exists());
            let wrote = copied(&from, &path.with_file_name(&name));
            saved(what, name, &path, wrote)
        });
    }

    fn open_own(&mut self, path: &Path) -> Result<(), String> {
        let (tell, at) = (Arc::clone(&self.tell), path.to_path_buf());
        let path = path.to_str().ok_or("its name cannot be read")?;
        let (program, arguments) = opener(path);
        opens(program, &arguments, move || tell(Answer::Unopened(at)))
    }

    fn copy(&mut self, words: &str) -> Result<(), String> {
        self.clipboard()?.set_text(words).map_err(|why| why.to_string())
    }

    fn paste(&mut self) -> Result<Option<Pasted>, String> {
        use arboard::Error::ContentNotAvailable;
        let clipboard = self.clipboard()?;
        // A picture's file copied in a folder, before a picture itself.
        let files = clipboard.get().file_list().unwrap_or_default();
        if let Some(file) = files.iter().find(|file| a_picture(file)) {
            return read(file, Opens::Picture.most()).map(|bytes| Some(Pasted::File(bytes)));
        }
        match clipboard.get_image() {
            Ok(image) => Ok(Some(Pasted::Pixels(image.width, image.height, image.bytes.into_owned()))),
            Err(ContentNotAvailable) => Ok(None),
            Err(why) => Err(why.to_string()),
        }
    }

    fn words(&mut self) -> Result<Option<String>, String> {
        match self.clipboard()?.get_text() {
            Ok(words) => Ok(Some(words)),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(why) => Err(why.to_string()),
        }
    }

    fn browse(&mut self, url: &str) -> Result<(), String> {
        let (program, arguments) = opener(url);
        start(program, &arguments)
    }

    fn show(&mut self, folder: &DataRoot, file: &str) -> Result<(), String> {
        let file = folder.file_path(file).map_err(|why| why.to_string())?.display().to_string();
        let (program, arguments) = opener(&file);
        start(program, &arguments)
    }

    fn reveal(&mut self, folder: &DataRoot) -> Result<(), String> {
        self.open_own(Path::new(&folder.describe()))
    }

    fn install(&mut self, file: &Path) -> Result<Installs, String> {
        if launch::a_script_waits() {
            return Err(launch::UNDER_WAY.to_string());
        }
        match self.launch.as_ref().map(|launch| launch.update(file)) {
            Some(Ok(())) => {
                let installer = file.file_name().unwrap_or_default().to_string_lossy();
                crashes::event(&format!("closing for the person's own update: {installer}"));
                return Ok(Installs::ByItself);
            }
            // One begun since the look above.
            Some(Err(why)) if why == launch::UNDER_WAY => return Err(why),
            // By hand it may go all the same: the folder it is in may be another user's to write to.
            Some(Err(why)) => crashes::event(&format!("the update could not be put over this app by itself: {why}")),
            None => {}
        }
        let file = file.to_str().ok_or("its place is not text")?;
        // Windows' own installer takes the file by name; the rest open it as they open anything.
        let (program, arguments) = if cfg!(windows) { ("msiexec", vec!["/i", file]) } else { opener(file) };
        start(program, &arguments).map(|()| Installs::ByHand)
    }
}

#[cfg(all(test, any(target_os = "linux", windows)))]
mod tests {
    use super::*;

    #[test]
    fn a_folder_and_what_is_not_there_are_not_read_and_a_file_is() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let most = Opens::Deck.most();
        assert_eq!(read(here, most), Err("it is not a file".into()));
        assert!(read(&here.join("nothing"), most).is_err());
        assert!(read(&here.join("Cargo.toml"), most).is_ok_and(|bytes| bytes.starts_with(b"[package]")));
        assert_eq!(read(&here.join("Cargo.toml"), 3), Err("it is too large".into()));
        assert!(Opens::Backup.most() > most, "a backup holds every picture there is");
    }

    /// B1600: a JPEG is offered by every ending it is saved under, and on Linux whatever its capitals are.
    #[test]
    fn a_dialog_shows_a_jpeg_by_any_ending_and_a_file_in_capitals() {
        let has = |what: &Opens, kind: &str| shown(what.kinds()).iter().any(|one| one == kind);
        for what in [Opens::Picture, Opens::Art] {
            assert!(has(&what, "jpg") && has(&what, "jfif") && has(&what, "jpe"), "{what:?}");
        }
        assert!(!has(&Opens::Deck, "jfif") && !has(&Opens::Findings, "jpe"));
        for what in [Opens::Deck, Opens::Picture, Opens::Talk, Opens::Backup, Opens::Art, Opens::Findings] {
            let all = shown(what.kinds());
            assert_eq!(
                all[..what.kinds().len()],
                *what.kinds(),
                "its own first: Windows writes the first one to a bare name"
            );
            let capitals = all.iter().filter(|kind| **kind == kind.to_uppercase()).count();
            assert_eq!(capitals, if cfg!(target_os = "linux") { all.len() / 2 } else { 0 }, "{what:?}");
        }
        assert!(["a.jfif", "a.JPG", "a.JPE", "a.png"].iter().all(|name| a_picture(Path::new(name))));
        assert!(!a_picture(Path::new("jfif")) && !a_picture(Path::new("a.ydk")));
    }

    /// Artwork goes by its name, and `.jfif` is none that it knows.
    #[test]
    fn a_jpeg_by_another_ending_is_handed_on_as_a_jpg() {
        let named = |name: &str| handed_on(&Path::new("/made-up").join(name));
        assert_eq!(["reed.boat.JFIF", "a.jpe"].map(named), ["reed.boat.jpg", "a.jpg"]);
        assert_eq!(["a.JPG", "b.ydk", "jfif", "none."].map(named), ["a.JPG", "b.ydk", "jfif", "none."]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_dialog_that_never_stood_is_told_from_one_put_away() {
        use log::{Level, Log, Record};
        let says = |level, target: &str, words: &str| {
            nowhere::LISTENER.log(&Record::builder().level(level).target(target).args(format_args!("{words}")).build());
            nowhere::told()
        };
        let portal = "rfd::backend::xdg_desktop_portal";
        assert!(says(Level::Error, portal, "Failed to pick file with zenity: No such file or directory"));
        assert!(!nowhere::told(), "it is told once");
        // The portal alone gone is zenity's to answer, and another program's words are not the dialog's.
        assert!(!says(Level::Warn, portal, "Using zenity fallback"));
        assert!(!says(Level::Error, "rfd::portal", "OpenFile failed: no such name"));
        assert!(!says(Level::Error, "another", "Failed with zenity"));
    }

    #[test]
    fn what_is_saved_is_said_with_its_folder_and_what_is_not_with_why() {
        let (what, at) = (Saves::Document(0), Path::new("/made-up/Reed Boat/mine"));
        let folder = PathBuf::from("/made-up/Reed Boat");
        assert_eq!(saved(what, "mine.pdf".into(), at, Ok(())), Answer::SavedIn(what, "mine.pdf".into(), folder));
        let refused = Err("no room".to_string());
        assert_eq!(
            saved(what, "mine.pdf".into(), at, refused.clone()),
            Answer::Saved(what, "mine.pdf".into(), refused)
        );
    }

    #[test]
    fn a_copy_is_whole_or_is_not_there() {
        let folder = std::env::temp_dir().join(format!("neue-copied-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let (from, to) = (folder.join("from.mp4"), folder.join("to.mp4"));
        std::fs::write(&from, vec![7; 100_000]).expect("written");
        std::fs::write(&to, "older").expect("written");
        assert_eq!(copied(&from, &to), Ok(()));
        assert_eq!(std::fs::read(&to).expect("read"), vec![7; 100_000]);
        assert_eq!(copied(&from, &from), Ok(()));
        assert_eq!(std::fs::read(&from).expect("read").len(), 100_000, "one saved over itself is not emptied");
        assert!(copied(&folder.join("none.mp4"), &to).is_err());
        assert_eq!(std::fs::read(&to).expect("read").len(), 100_000, "what was there stays");
        assert_eq!(std::fs::read_dir(&folder).expect("read").count(), 2);
        // On a drive with no full wait, as a Mac's over the network, it is copied all the same (B1599).
        #[cfg(unix)]
        {
            std::fs::write(&to, "older").expect("written");
            // ENOTTY, which has one number on every system.
            assert_eq!(neue_profile::refusing(25, || copied(&from, &to)), Ok(()));
            assert_eq!(std::fs::read(&to).expect("read").len(), 100_000);
        }
        std::fs::remove_dir_all(&folder).expect("cleared");
    }

    /// B1191: what opens a folder may start and then fail, and says so by how it ends.
    #[cfg(target_os = "linux")]
    #[test]
    fn what_starts_and_fails_is_told_and_what_opens_is_not() {
        let told = |script: &str| {
            let (tell, told) = std::sync::mpsc::channel();
            opens("sh", &["-c", script], move || tell.send(()).expect("heard")).expect("started");
            // The sender goes with the thread, told or not.
            told.recv().is_ok()
        };
        assert!(told("exit 3"));
        assert!(!told("exit 0"));
        assert!(opens("neue-no-such-program", &[], || ()).is_err());
    }

    #[test]
    fn this_computer_has_a_name() {
        let name = device_name();
        assert!(!name.is_empty() && name.strip_suffix(".local").is_none());
    }

    #[test]
    fn what_opens_a_page_is_handed_it_whole_as_one_argument() {
        let page = "https://example.com/issues/new?title=a%20b&body=c";
        let (program, arguments) = opener(page);
        assert!(!program.contains("cmd") && !program.contains("sh"), "no shell reads it: {program}");
        assert_eq!(arguments.last(), Some(&page));
        assert_eq!(opener("/a folder").1, ["/a folder"]);
        assert!(start("no-such-program-anywhere", &[]).is_err());
    }

    /// What is handed over as it is written, which is all that Explorer reads.
    #[cfg(windows)]
    #[test]
    fn explorer_is_handed_a_path_in_quotation_marks_whatever_is_in_it() {
        for path in [r"C:\Decks\main,side", r"C:\My Decks", r"C:\Decks"] {
            let (program, arguments) = opener(path);
            let written = format!("{:?}", handed(program, &arguments));
            assert_eq!(written, format!("\"explorer\" \"{path}\""));
        }
        // Any other program is handed its words as they are read back.
        assert_eq!(format!("{:?}", handed("msiexec", &["/i", "a b"])), r#""msiexec" "/i" "a b""#);
    }

    /// Another holder of the clipboard is given what was copied, and what it copies is pasted. Windows has a clipboard
    /// wherever tests run; on Linux: `xvfb-run -a cargo test -p neue-app -- --ignored`.
    #[test]
    #[cfg_attr(target_os = "linux", ignore = "needs a display of its own")]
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
