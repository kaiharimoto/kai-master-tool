//! An installer on the disk (`docs/release/UPDATES.md`): fetched into `updates/` beside its name, gone on with when it was cut
//! off, looked at against what GitHub published, and only then given its name. Whatever stops it, the app that runs and
//! everything it holds are as they were.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

use neue_core::edition::SWITCHED;
use neue_core::operator::unattended;
use neue_core::update::app_version::AppVersion;
use neue_core::update::download::{self, Fault, Next, Seen, Wanted};
use neue_profile::DataRoot;

/// The folder they are kept in (`Unattended.UPDATES`).
pub const FOLDER: &str = "updates";

/// What an unfinished one ends in.
const PART: &str = ".part";

/// Where the installer `name` is kept.
pub fn file(name: &str) -> String {
    format!("{FOLDER}/{name}")
}

/// Takes each piece of an installer as it comes, with the byte it begins at.
pub type OnPiece<'a> = &'a mut dyn FnMut(u64, &[u8]) -> Result<(), String>;

/// How an installer is asked for: its address, the byte to begin at, and what takes each piece.
pub type Fetch = dyn Fn(&str, u64, OnPiece<'_>) -> Result<(), String> + Send + Sync;

/// Why the disk refused, in words that say what to do.
fn said(why: &io::Error, wanted: &Wanted) -> String {
    match why.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded | io::ErrorKind::FileTooLarge => {
            format!("there is no room on the disk. The installer takes {} MB", wanted.size.div_ceil(1_000_000))
        }
        _ => neue_profile::system_words(&why.to_string()).to_string(),
    }
}

/// The file at `path` looked at; none when it is not there.
fn seen(path: &Path) -> io::Result<Option<Seen>> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(why) => return Err(why),
    };
    let mut seen = Seen::default();
    let mut piece = vec![0; 64 * 1024];
    loop {
        match file.read(&mut piece)? {
            0 => return Ok(Some(seen)),
            n => seen.take(&piece[..n]),
        }
    }
}

/// Where a version's installer is kept for a way back (`Unattended.keptName`): by Kotlin's name in the app itself, and by the
/// preview's own in the preview, whose folder takes no file named as the shipping app's are.
#[must_use]
pub fn kept_name(version: &str, extension: &str) -> String {
    name_in(SWITCHED, version, extension)
}

fn name_in(switched: bool, version: &str, extension: &str) -> String {
    if switched { unattended::kept_name(version, extension) } else { format!("neue-rs-{version}.{extension}") }
}

/// Every name the installer of `version` may be kept by. The app itself kept its first ones by the preview's name, and one of them
/// is the way back from the first update after.
#[must_use]
pub fn kept_names(version: &str, extension: &str) -> [String; 2] {
    [SWITCHED, false].map(|switched| name_in(switched, version, extension))
}

/// The installer of `version` among the files `there`.
#[must_use]
pub fn kept_among(there: &[String], version: &str, extension: &str) -> Option<String> {
    kept_names(version, extension).into_iter().find(|name| there.contains(name))
}

/// Where the installer called `name` is, once it is here: on this computer, also where `root` is on a share.
///
/// # Errors
///
/// There is no such place.
pub fn place(root: &DataRoot, name: &str) -> Result<std::path::PathBuf, neue_profile::Refusal> {
    root.of_this_computer()?.file_path(&file(name))
}

/// The installer `wanted` fetched with `fetch` into `root`'s [`FOLDER`], unless it is there already, `on_bytes` told how much of
/// it is here as it comes. The other installers there but those of `keep` are taken away first: one is about as large as the app.
///
/// # Errors
///
/// Why it is not here, in words. What came of one that was cut off stays, to be gone on with.
pub fn take(
    root: &DataRoot,
    wanted: &Wanted,
    keep: &[&str],
    fetch: &Fetch,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<(), String> {
    let root = &root.of_this_computer().map_err(|why| why.to_string())?;
    root.create_dir(FOLDER).map_err(|why| why.to_string())?;
    let whole = root.file_path(&file(&wanted.name)).map_err(|why| why.to_string())?;
    let part = root.file_path(&file(&format!("{}{PART}", wanted.name))).map_err(|why| why.to_string())?;
    let disk = |why: io::Error| said(&why, wanted);
    if let Some(there) = seen(&whole).map_err(disk)? {
        if there.is(wanted).is_ok() {
            on_bytes(wanted.size);
            return Ok(());
        }
        fs::remove_file(&whole).map_err(disk)?;
    }
    clear(root, &wanted.name, keep);

    let mut have = seen(&part).map_err(disk)?.unwrap_or_default();
    if let Next::Fetch(from) = download::next(wanted, have.length()) {
        if from == 0 {
            have = Seen::default();
        }
        // Not opened to append: Windows lets such a file grow, and refuses to have its end set.
        let mut file = File::options().create(true).write(true).truncate(false).open(&part).map_err(disk)?;
        file.set_len(from).map_err(disk)?;
        file.seek(SeekFrom::End(0)).map_err(disk)?;
        on_bytes(from);
        // Whether it was ended here, whose words those are, and whether anything came: a line lost after that is no server that did
        // not answer.
        let (mut ended, mut came) = (false, false);
        let mut keep = |at: u64, piece: &[u8]| {
            came = true;
            if at == 0 && have.length() > 0 {
                // The server sends the whole of it again.
                file.set_len(0).map_err(disk)?;
                file.rewind().map_err(disk)?;
                have = Seen::default();
            }
            if have.length() + piece.len() as u64 > wanted.size {
                return Err(Fault::Other.to_string());
            }
            file.write_all(piece).map_err(disk)?;
            have.take(piece);
            on_bytes(have.length());
            Ok(())
        };
        let fetched = fetch(&wanted.url, from, &mut |at, piece| keep(at, piece).inspect_err(|_| ended = true));
        let synced = neue_profile::settled(&file).map_err(disk);
        fetched
            .map_err(|why| if came && !ended { Fault::Short(have.length(), wanted.size).to_string() } else { why })?;
        synced?;
    }
    if let Err(fault) = have.is(wanted) {
        if fault == Fault::Other {
            let _ = fs::remove_file(&part);
        }
        return Err(fault.to_string());
    }
    // A virus scanner looks at an installer as it is finished, and longer the larger it is.
    neue_profile::once_let_go(|| fs::rename(&part, &whole)).map_err(disk)
}

/// The old app's own installer among `names`, the newest if there are more: it was kept as the person went over to this app, for the way
/// back (`docs/rust/R8.md`, "The last Kotlin release"), and is theirs for as long as they like.
fn old_apps(names: &[String]) -> Option<&String> {
    /// The first version of this app in the old one's place.
    const OURS: [i32; 2] = [1, 90];
    let version = |name: &String| unattended::kept_version(name).map(|version| AppVersion::parse(&version));
    let old = names.iter().filter_map(|name| Some((version(name)?, name))).filter(|(of, _)| of.numbers < OURS.to_vec());
    old.max_by(|(one, _), (other, _)| one.compare(other)).map(|(_, name)| name)
}

/// The installers in the folder but `name`, `keep` and the old app's own, and their unfinished parts, taken away. One that will not go is
/// left.
fn clear(root: &DataRoot, name: &str, keep: &[&str]) {
    let all = root.list(FOLDER).unwrap_or_default();
    let old = old_apps(&all);
    for other in &all {
        let of = other.strip_suffix(PART).unwrap_or(other);
        let ends = of.rsplit_once('.').map_or("", |(_, end)| end);
        let an_installer = matches!(ends, "msi" | "dmg" | "deb" | "apk");
        if an_installer && of != name && !keep.contains(&of) && Some(other) != old {
            let _ = root.remove_file(&file(other));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use sha2::{Digest, Sha256};

    use super::*;

    const LENGTH: usize = 200_000;

    fn bytes() -> Vec<u8> {
        (0..LENGTH).map(|i| u8::try_from(i * 7 % 251).expect("a byte")).collect()
    }

    fn wanted(name: &str) -> Wanted {
        let mut sha256 = String::new();
        for byte in Sha256::digest(bytes()) {
            sha256.push_str(&format!("{byte:02x}"));
        }
        Wanted { name: name.into(), url: "https://example.invalid/a".into(), size: LENGTH as u64, sha256 }
    }

    /// A server that keeps `bytes`, sends at most `most` of them a time, and from where it is asked if it `resumes`.
    fn server(bytes: Vec<u8>, most: usize, resumes: bool) -> Box<Fetch> {
        Box::new(move |_, from, on_piece| {
            let from = if resumes { usize::try_from(from).expect("small") } else { 0 };
            for (n, piece) in bytes[from..bytes.len().min(from + most)].chunks(4096).enumerate() {
                on_piece((from + n * 4096) as u64, piece)?;
            }
            if from + most < bytes.len() { Err("the connection was lost".into()) } else { Ok(()) }
        })
    }

    struct Kept {
        _dir: tempfile::TempDir,
        root: DataRoot,
    }

    fn kept() -> Kept {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_at(&dir.path().join("preview")).expect("a folder");
        Kept { _dir: dir, root }
    }

    impl Kept {
        fn names(&self) -> Vec<String> {
            let mut names = self.root.list(FOLDER).expect("listed");
            names.sort();
            names
        }
        fn take(&self, name: &str, fetch: &Fetch) -> Result<(), String> {
            take(&self.root, &wanted(name), &["now.msi"], fetch, &mut |_| {})
        }
    }

    /// B1601: on a share it is fetched for this computer, and the folder there gets none of it.
    #[test]
    fn a_folder_on_a_share_gets_no_installer() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let data = dir.path().join("data");
        fs::create_dir(&data).expect("made");
        let root = DataRoot::open_shared_at(&data).expect("a share");
        let fetch = server(bytes(), LENGTH, true);
        assert_eq!(take(&root, &wanted("a.msi"), None, &*fetch, &mut |_| {}), Ok(()));
        assert_eq!(fs::read(place(&root, "a.msi").expect("its place")).expect("there"), bytes());
        assert_eq!(fs::read_dir(&data).expect("listed").count(), 0);
    }

    #[test]
    fn one_that_is_cut_off_again_and_again_comes_whole_in_the_end() {
        for resumes in [true, false] {
            let kept = kept();
            let told = RefCell::new(Vec::new());
            let run = |most| {
                let fetch = server(bytes(), most, resumes);
                take(&kept.root, &wanted("a.msi"), &[], &*fetch, &mut |n| told.borrow_mut().push(n))
            };
            assert_eq!(run(90_000), Err(Fault::Short(90_000, LENGTH as u64).to_string()), "what became of it");
            assert_eq!(kept.names(), ["a.msi.part"], "never its name before it is whole");
            assert_eq!(run(90_000), Err(Fault::Short(90_000, LENGTH as u64).to_string()), "what became of it");
            assert_eq!(run(if resumes { 90_000 } else { LENGTH }), Ok(()), "resumes: {resumes}");
            assert_eq!(kept.names(), ["a.msi"]);
            assert_eq!(kept.root.read("updates/a.msi").expect("read"), bytes());
            assert_eq!(told.borrow().last(), Some(&(LENGTH as u64)));
            // Asked for again, it is here: nothing is fetched, and all of it is said to be here.
            told.borrow_mut().clear();
            let again: &Fetch = &|_, _, _| panic!("asked again");
            assert_eq!(take(&kept.root, &wanted("a.msi"), &[], again, &mut |n| told.borrow_mut().push(n)), Ok(()));
            assert_eq!(*told.borrow(), [LENGTH as u64]);
        }
    }

    #[test]
    fn a_connection_that_ends_early_without_a_word_is_gone_on_with() {
        let kept = kept();
        let short: Box<Fetch> = Box::new(|_, _, on_piece| on_piece(0, &bytes()[..5]));
        assert_eq!(kept.take("a.msi", &*short), Err(Fault::Short(5, LENGTH as u64).to_string()));
        assert_eq!(kept.root.read("updates/a.msi.part").expect("kept").len(), 5);
        assert_eq!(kept.take("a.msi", &*server(bytes(), LENGTH, true)), Ok(()));
    }

    #[test]
    fn what_is_not_the_published_installer_is_never_given_its_name() {
        let kept = kept();
        let mut other = bytes();
        other[LENGTH / 2] ^= 1;
        assert_eq!(kept.take("a.msi", &*server(other.clone(), LENGTH, true)), Err(Fault::Other.to_string()));
        assert_eq!(kept.names(), Vec::<String>::new(), "thrown away");
        // Longer than it should be: stopped there, not filled to the end of the disk.
        let endless: Box<Fetch> =
            Box::new(|_, _, on_piece| (0..).try_for_each(|n: u64| on_piece(n * 4096, &[7; 4096])));
        assert_eq!(kept.take("a.msi", &*endless), Err(Fault::Other.to_string()));
        // The half that was here was of another file: the whole is wrong, and is fetched anew the next time.
        kept.root.write("updates/a.msi.part", &other[..LENGTH / 2 + 10]).expect("written");
        assert_eq!(kept.take("a.msi", &*server(bytes(), LENGTH, true)), Err(Fault::Other.to_string()));
        assert_eq!(kept.take("a.msi", &*server(bytes(), LENGTH, true)), Ok(()));
        // One changed on the disk since it was fetched is not opened: it is fetched again.
        for changed in [b"changed".to_vec(), other.clone()] {
            kept.root.write("updates/a.msi", &changed).expect("written");
            assert_eq!(kept.take("a.msi", &*server(bytes(), LENGTH, true)), Ok(()));
            assert_eq!(kept.root.read("updates/a.msi").expect("read"), bytes());
        }
    }

    /// More under its name than there is of it: begun anew, and nothing of the other file stays behind its end.
    #[test]
    fn what_is_longer_than_the_installer_is_written_over_to_its_end() {
        for resumes in [true, false] {
            let kept = kept();
            kept.root.create_dir(FOLDER).expect("made");
            kept.root.write("updates/a.msi.part", &vec![9; LENGTH + 10]).expect("written");
            let told = RefCell::new(Vec::new());
            let fetch = server(bytes(), LENGTH, resumes);
            let taken = take(&kept.root, &wanted("a.msi"), &[], &*fetch, &mut |n| told.borrow_mut().push(n));
            assert_eq!(taken, Ok(()), "resumes: {resumes}");
            assert_eq!(kept.root.read("updates/a.msi").expect("read"), bytes());
            assert_eq!(told.borrow().first(), Some(&0), "nothing of it was here");
        }
    }

    #[test]
    fn the_folder_holds_the_new_one_and_the_one_to_go_back_with() {
        let kept = kept();
        kept.root.create_dir(FOLDER).expect("made");
        for name in ["old.msi", "older.dmg.part", "old.deb", "old.apk", "now.msi", "notes.json", "update.cmd", "noname"]
        {
            kept.root.write(&file(name), b"x").expect("written");
        }
        assert_eq!(kept.take("a.msi", &*server(bytes(), LENGTH, true)), Ok(()));
        assert_eq!(kept.names(), ["a.msi", "noname", "notes.json", "now.msi", "update.cmd"]);
    }

    /// The old app kept its own installer as it went over to this one (`NeueUpdates.keepOwn`), for the person to go back with. No later
    /// download takes it away; what is older than it, and this app's own before, go.
    #[test]
    fn the_old_apps_installer_stays_for_the_way_back() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_taken_at(dir.path()).expect("a folder");
        root.create_dir(FOLDER).expect("made");
        let old = ["1.2.27", "1.3.10", "1.3.9", "1.90.3", "2.0.0", "2.0.1"];
        for version in old {
            root.write(&file(&format!("neue-master-tool-{version}.msi")), b"x").expect("written");
        }
        root.write(&file("neue-master-tool-1.3.11.msi.part"), b"x").expect("written");
        let next = "neue-master-tool-2.0.2.msi";
        let fetch = server(bytes(), LENGTH, true);
        take(&root, &wanted(next), &["neue-master-tool-2.0.1.msi"], &*fetch, &mut |_| {}).expect("here");
        let mut names = root.list(FOLDER).expect("listed");
        names.sort();
        assert_eq!(names, ["neue-master-tool-1.3.10.msi", "neue-master-tool-2.0.1.msi", next]);
    }

    #[test]
    fn no_network_leaves_nothing_behind() {
        let kept = kept();
        assert_eq!(kept.take("a.msi", &|_, _, _| Err("there is no network".into())), Err("there is no network".into()));
        assert_eq!(kept.root.read("updates/a.msi.part").expect("empty").len(), 0);
        assert!(kept.root.read("updates/a.msi").is_err());
    }

    #[test]
    fn a_full_disk_is_said_with_how_much_is_needed() {
        let full = io::Error::from(io::ErrorKind::StorageFull);
        assert_eq!(
            said(&full, &Wanted { size: 41_500_000, ..wanted("a.msi") }),
            "there is no room on the disk. The installer takes 42 MB"
        );
    }

    #[test]
    fn the_app_itself_keeps_an_installer_by_kotlins_name() {
        assert_eq!(name_in(true, "2.0.1", "msi"), "neue-master-tool-2.0.1.msi");
        assert_eq!(name_in(false, "1.90.3", "msi"), "neue-rs-1.90.3.msi");
        let there = ["neue-rs-2.0.0.msi".to_string(), kept_name("2.0.1", "msi")];
        assert_eq!(kept_among(&there, "2.0.0", "msi").as_deref(), Some("neue-rs-2.0.0.msi"), "one kept before");
        assert_eq!(kept_among(&there, "2.0.1", "msi"), Some(kept_name("2.0.1", "msi")));
        assert_eq!(kept_among(&there, "1.9.9", "msi"), None);
    }
}
