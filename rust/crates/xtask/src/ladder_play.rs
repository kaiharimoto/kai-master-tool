//! `ladder-play`: the ladder of the bench played by the app's own players, as Test scores plays it, every game its book still
//! lacks, side by side. Its book is written after each, so a run that was stopped goes on where it was.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use std::{fs, thread};

use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::ladder::ladder::{self, LadderBook, LadderRoster};
use neue_core::duel::search::ladder::ladder_run::{self, Playing};
use neue_core::duel::search::ladder::{ladder_ratings, ladder_words};

use crate::args::{Args, Takes};

fn now() -> i64 {
    let past = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(past.as_millis()).unwrap_or_default()
}

pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read("ladder-play", args, &[("--book", Takes::One), ("--jobs", Takes::One)])?;
    let file = PathBuf::from(args.one("--book").ok_or("--book names the file its games are kept in")?);
    let said = |e: std::io::Error| format!("{}: {e}", file.display());
    let threads = thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    let jobs = args.one("--jobs").map_or(Ok(threads), str::parse).map_err(|_| "--jobs is not a number")?;
    let book = match fs::read_to_string(&file) {
        Ok(text) => ladder::read(&text).ok_or_else(|| format!("{} is no ladder's book", file.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => LadderBook::default(),
        Err(e) => return Err(said(e)),
    };
    let print = bench::print(&bench::kit());
    let owed = ladder::owed(&book, &LadderRoster::built_in(), &print);
    println!("{} games to play on {jobs} threads", owed.len());
    let (next, book, wrong) = (AtomicUsize::new(0), Mutex::new(book), Mutex::new(None));
    let started = Instant::now();
    thread::scope(|all| {
        for _ in 0..jobs.max(1) {
            all.spawn(|| {
                let (kit, roster) = (bench::kit(), LadderRoster::built_in());
                let with = Playing { roster: &roster, kit: &kit, now: Rc::new(now), stop: Rc::new(|| false) };
                while let Some(m) = owed.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let kept = ladder_run::play(m, &with).map_err(|t| t.what.to_string()).and_then(|game| {
                        let mut book = book.lock().unwrap_or_else(PoisonError::into_inner);
                        *book = book.with(game.ok_or("a game was stopped")?);
                        fs::write(&file, ladder::encode(&book)).map_err(said)
                    });
                    if let Err(why) = kept {
                        *wrong.lock().unwrap_or_else(PoisonError::into_inner) = Some(why);
                        return;
                    }
                }
            });
        }
    });
    if let Some(why) = wrong.into_inner().unwrap_or_else(PoisonError::into_inner) {
        return Err(why);
    }
    let (book, roster) = (book.into_inner().unwrap_or_else(PoisonError::into_inner), LadderRoster::built_in());
    println!("played in {:.0} s\n", started.elapsed().as_secs_f64());
    println!("{}", ladder_words::of(&ladder_ratings::reading(&book, &roster, &print), &roster, None, 0));
    Ok(())
}
