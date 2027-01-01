//! What a data folder on a share would have to hold (B1601, `docs/rust/handoff/r68a/on-a-share.md`): the lock, the rename, many small
//! saves, and the drive gone in the middle of one. The doors are the app's own; the folder is whatever is given.
//!
//! `tools/rewrite/on-a-share.py` makes a share on a machine made to be thrown away, and runs [`a_part`] there in as many programs as it
//! needs. With nothing asked, the same is done here in a plain folder.
//!
//! What a part says, it says on lines that begin with `share:`, one word and then its figures.

use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use neue_profile::{in_its_place, lock, together};
use rusqlite::Connection;

const PART: &str = "NEUE_SHARE_PART";
const AT: &str = "NEUE_SHARE_AT";
/// A fault put in on purpose: `lock` holds another file, `torn` writes over the file that is there, `gap` takes it away before
/// the next has its name, `never` refuses every save over one, `early` says done before it is.
const PLANTED: &str = "NEUE_SHARE_PLANTED";

fn planted(fault: &str) -> bool {
    std::env::var(PLANTED).is_ok_and(|asked| asked == fault)
}

fn say(words: &str) {
    println!("share: {words}");
    let _ = io::stdout().flush();
}

/// A save as the app makes it: whole beside its place, on the disk, then in its place.
fn save(place: &Path, bytes: &[u8]) -> io::Result<()> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    if planted("torn") {
        let mut file = fs::File::create(place)?;
        return bytes.chunks(512).try_for_each(|some| file.write_all(some));
    }
    if planted("never") && place.exists() {
        return Err(io::Error::from(io::ErrorKind::PermissionDenied));
    }
    let name = place.file_name().expect("a name").to_string_lossy();
    let beside = place.with_file_name(format!(
        "{name}.writing-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    together::written(&beside, bytes)?;
    if planted("gap") && place.exists() {
        fs::remove_file(place)?;
    }
    in_its_place(&beside, place).inspect_err(|_| drop(fs::remove_file(&beside)))
}

/// A library opened as `neue_store::open` does, which goes by the wall and so not to a share.
fn library(at: &Path) -> rusqlite::Result<Connection> {
    let library = Connection::open(at.join("library.db"))?;
    library.pragma_update(None, "fullfsync", true)?;
    library.pragma_update(None, "synchronous", "EXTRA")?;
    library.execute_batch("CREATE TABLE IF NOT EXISTS saved (n INTEGER PRIMARY KEY, words TEXT NOT NULL)")?;
    Ok(library)
}

/// The words of the `n`th save, by which one that is whole is known.
fn words(n: u32) -> String {
    let line = format!("{n} a made-up deck\n");
    format!("{}{n} end", line.repeat(4_000 / line.len()))
}

/// Which save `text` is, where it is a whole one.
fn whole(text: &str) -> Option<u32> {
    let n = text.split(' ').next()?.parse().ok()?;
    (text == words(n)).then_some(n)
}

/// Another program on the folder `at`, doing `part`.
fn other(part: &str, at: &Path) -> Child {
    Command::new(std::env::current_exe().expect("this program"))
        .args(["a_part", "--exact", "--ignored", "--nocapture"])
        .env(PART, part)
        .env(AT, at)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("started")
}

/// The next thing `from` says; none once it has ended.
fn hear(from: &mut impl BufRead) -> Option<String> {
    let mut line = String::new();
    while from.read_line(&mut line).expect("heard") > 0 {
        // The harness may have words of its own before it on the line.
        if let Some((_, said)) = line.split_once("share: ") {
            return Some(said.trim_end_matches(['\r', '\n']).to_string());
        }
        line.clear();
    }
    None
}

/// The folder held until whoever asked closes the way in.
fn holds(at: &Path) {
    let file = if planted("lock") { "another.lock" } else { lock::KOTLINS };
    let hold = lock::take(&at.join(file), Duration::ZERO).expect("it can be locked");
    say(if hold.is_some() { "held" } else { "refused" });
    let _ = io::stdin().read_line(&mut String::new());
}

/// The folder held, and for each line that comes in whether this program's own line to it still stands: a file it has had open since is
/// written to, which goes by the same line as the lock does. Asked `anew` it lets go and holds the folder by the same path once more.
fn lives(at: &Path) {
    let mut hold = lock::take(&at.join(lock::KOTLINS), Duration::ZERO).expect("it can be locked");
    let mut open = fs::File::create(at.join("open-since")).expect("opened");
    say(if hold.is_some() { "held" } else { "refused" });
    for asked in io::stdin().lines() {
        if asked.expect("a line") == "anew" {
            drop(hold.take());
            let since = Instant::now();
            // As long as a start waits for the app before it.
            match lock::take(&at.join(lock::KOTLINS), lock::WAIT) {
                Ok(Some(anew)) => {
                    hold = Some(anew);
                    say(&format!("held anew after {} ms", since.elapsed().as_millis()));
                }
                Ok(None) => say("shut out: the folder is still said to be held"),
                Err(why) => say(&format!("shut out: {why}")),
            }
            continue;
        }
        match open.write_all(b"here\n").and_then(|()| open.sync_all()) {
            Ok(()) => say("line stands"),
            Err(why) => say(&format!("line cut: {why}")),
        }
    }
}

/// Whether the folder is another's.
fn tries(at: &Path) {
    match lock::take(&at.join(lock::KOTLINS), Duration::ZERO) {
        Ok(hold) => say(if hold.is_some() { "free" } else { "taken" }),
        Err(why) => say(&format!("cannot {why}")),
    }
}

fn found(at: &Path) -> String {
    let mut other = other("tries", at);
    let mut says = BufReader::new(other.stdout.take().expect("its words"));
    let said = hear(&mut says).expect("a word");
    // To its end: it has words to say yet.
    while hear(&mut says).is_some() {}
    other.wait().expect("ended");
    said
}

/// The lock keeps another program out for as long as the one that has it lives, and no longer.
fn locks(at: &Path) {
    let mut holder = other("holds", at);
    let mut says = BufReader::new(holder.stdout.take().expect("its words"));
    assert_eq!(hear(&mut says).as_deref(), Some("held"));
    assert_eq!(found(at), "taken", "two programs hold one folder");
    holder.kill().expect("ended by force");
    holder.wait().expect("ended");
    let since = Instant::now();
    while found(at) != "free" {
        assert!(since.elapsed() < lock::WAIT, "a program that ended holds the folder still");
    }
    say(&format!("lock kept another out, and was free {} ms after its program was ended", since.elapsed().as_millis()));
}

/// How long a save that is refused is tried again, as the app does with what it owes.
const OWED: Duration = Duration::from_secs(10);

/// A save, tried again where it is refused: how often it was.
fn insists(place: &Path, bytes: &[u8]) -> u32 {
    let (since, mut refused) = (Instant::now(), 0);
    while let Err(why) = save(place, bytes) {
        assert!(since.elapsed() < OWED, "a save was refused for {OWED:?}, {refused} times: {why}");
        refused += 1;
        thread::sleep(Duration::from_millis(20));
    }
    refused
}

/// Tells whoever reads that it is over, whichever way this one's end came: else a save that fell would be waited out by a reader that
/// reads for ever.
struct Over<'a>(&'a AtomicBool);

impl Drop for Over<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Whoever reads while a file is saved over reads one whole or the other, and finds one at every moment; and every save goes through.
fn renames(at: &Path) {
    let (place, done) = (at.join("over.json"), AtomicBool::new(false));
    save(&place, words(0).as_bytes()).expect("saved");
    let reads = || {
        let (mut read, mut refused) = (0, 0);
        while !done.load(Ordering::SeqCst) {
            match fs::read_to_string(&place) {
                Ok(text) => {
                    assert!(whole(&text).is_some(), "half a file was read: {} bytes", text.len());
                    read += 1;
                }
                Err(why) if why.kind() == io::ErrorKind::NotFound => panic!("no file was there between two: {why}"),
                // One that is another's just then: the app reads it again.
                Err(_) => refused += 1,
            }
        }
        (read, refused)
    };
    thread::scope(|both| {
        let reads = both.spawn(reads);
        let over = Over(&done);
        let mut refused = 0;
        for n in 1..=200 {
            // What the reader fell on is the word that is wanted, and not what comes after it.
            if reads.is_finished() {
                break;
            }
            refused += insists(&place, words(n).as_bytes());
        }
        drop(over);
        let (read, not) = reads.join().unwrap_or_else(|why| std::panic::resume_unwind(why));
        assert!(read >= 200, "it was read {read} times and refused {not} times, so nothing was tried");
        say(&format!(
            "rename 200 saves over a file being read, {refused} tried again; {read} reads whole, {not} refused"
        ));
    });
    assert_eq!(whole(&fs::read_to_string(&place).expect("read")), Some(200));
    // One that a program keeps open all the while: a figure, for the app owes a save that is refused.
    let open = fs::File::open(&place).expect("opened");
    let over = save(&place, words(201).as_bytes());
    say(&format!("rename over a file kept open: {}", over.map_or_else(|why| why.to_string(), |()| "done".into())));
    drop(open);
    insists(&place, words(202).as_bytes());
    assert_eq!(whole(&fs::read_to_string(&place).expect("read")), Some(202));
}

fn figures(name: &str, mut took: Vec<Duration>) {
    took.sort_unstable();
    let ms = |at: usize| took[at].as_secs_f64() * 1_000.0;
    let all: Duration = took.iter().sum();
    let last = took.len() - 1;
    say(&format!(
        "{name} {} in {:.1} s: middle {:.1} ms, one in a hundred over {:.1} ms, longest {:.1} ms",
        took.len(),
        all.as_secs_f64(),
        ms(took.len() / 2),
        ms(last - last / 100),
        ms(last)
    ));
}

fn saves(at: &Path, many: u32) {
    let timed = |does: &mut dyn FnMut(u32)| -> Vec<Duration> {
        let one = |n| {
            let began = Instant::now();
            does(n);
            began.elapsed()
        };
        (1..=many).map(one).collect()
    };
    let took = timed(&mut |n| save(&at.join(format!("{}.json", n % 50)), words(n).as_bytes()).expect("saved"));
    figures("files", took);
    let library = library(at).expect("a library");
    let took = timed(&mut |n| {
        library.execute("INSERT OR REPLACE INTO saved VALUES (?1, ?2)", (n, words(n))).expect("kept");
    });
    figures("rows", took);
    library.execute_batch("DELETE FROM saved").expect("cleared");
}

/// Saves without end, a row and a file at a time, each said once it is done; and what stopped it.
fn goes_on(at: &Path) {
    let mut n = 0;
    let why = loop {
        n += 1;
        if planted("early") {
            say(&format!("done {n}"));
        }
        let row = library(at).and_then(|library| {
            library.execute("INSERT INTO saved VALUES (?1, ?2)", (n, words(n)))?;
            Ok(())
        });
        if let Err(why) = row {
            break format!("a row: {why}");
        }
        if let Err(why) = save(&at.join("last.json"), words(n).as_bytes()) {
            break format!("a file: {why}");
        }
        if !planted("early") {
            say(&format!("done {n}"));
        }
    };
    say(&format!("stopped at {n}, {why}"));
}

/// The library sound and everything in it that was said to be done, and the file whole.
fn is_there(at: &Path, done: u32) {
    let library = library(at).expect("it opens");
    let sound: String = library.query_row("PRAGMA integrity_check", [], |row| row.get(0)).expect("asked");
    assert_eq!(sound, "ok");
    let mut asked = library.prepare("SELECT n, words FROM saved ORDER BY n").expect("asked");
    let rows: Vec<(u32, String)> = asked
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("read")
        .map(|row| row.expect("a row"))
        .collect();
    for (at, (n, text)) in (1..).zip(&rows) {
        assert_eq!((*n, whole(text)), (at, Some(at)), "a row is missing or not whole");
    }
    let (rows, file) =
        (u32::try_from(rows.len()).expect("few"), whole(&fs::read_to_string(at.join("last.json")).expect("read")));
    let file = file.expect("the file is not whole");
    assert!(rows >= done && file >= done, "{done} were said to be done; {rows} rows are there, and the file of {file}");
    // One more may have been done, and its answer lost with the way to it.
    assert!(rows <= done + 1 && file <= done + 1, "{rows} rows, and the file of {file}, after {done}");
    say(&format!("there {rows} rows and the file of {file}, after {done} said to be done"));
}

#[test]
#[ignore = "tools/rewrite/on-a-share.py asks for it"]
fn a_part() {
    let at = PathBuf::from(std::env::var_os(AT).expect("a folder"));
    let part = std::env::var(PART).expect("a part");
    match part.split_once(' ').unwrap_or((&part, "")) {
        ("holds", _) => holds(&at),
        ("lives", _) => lives(&at),
        ("tries", _) => tries(&at),
        ("locks", _) => locks(&at),
        ("renames", _) => renames(&at),
        ("saves", many) => saves(&at, many.parse().expect("how many")),
        ("goes-on", _) => goes_on(&at),
        ("is-there", done) => is_there(&at, done.parse().expect("how many")),
        (part, _) => panic!("no part is called {part}"),
    }
}

/// The same on this computer's own disk: a writer is ended by force in the middle of a save.
#[test]
fn a_plain_folder_holds_all_of_it() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let at = dir.path();
    locks(at);
    renames(at);
    saves(at, 20);
    let mut writer = other("goes-on", at);
    let mut says = BufReader::new(writer.stdout.take().expect("its words"));
    let mut done = 0;
    while let Some(said) = hear(&mut says) {
        done = said.strip_prefix("done ").and_then(|n| n.parse().ok()).expect("no more than that");
        if done == 25 {
            writer.kill().expect("ended by force");
        }
    }
    writer.wait().expect("ended");
    is_there(at, done);
}
