//! Whether the run before this one was ended with the person's Windows session: signed out of, shut down or started again. Windows says
//! that to a window alone, in a message neither winit hands on nor this workspace may hear (it asks for `unsafe`), and then ends the
//! app; so the next start asks Windows' own log, and does not count a computer turned off as a crash. When the computer was last
//! started would not say it: with Fast Startup, as Windows comes, turning it off and on is no start.
//!
//! Linux and the Mac ask the app to stop, which it hears (`stops_when_asked`).

use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use neue_core::crash::crash_entry::crash_journal::LastRun;

use crate::crash;
use crate::log::{self, Stamps, Zone};

/// How long after a run's last line its session may have ended: it writes one a minute, and Windows waits some seconds for it.
const AFTER: i64 = 120_000;
/// A session's end is written down as it begins, a moment before the last of what still runs.
const BEFORE: i64 = 5_000;

/// How long Windows' log may take to answer. The first starts of a new version wait for it, and are put back by whoever waits for them.
const ANSWERS: Duration = Duration::from_secs(5);

/// What Windows' log is asked, with `wevtutil`: a sign-out (Winlogon's 7002, "User Logoff Notification", which a shutdown is too) or
/// a shutdown asked for (User32's 1074) about when a run wrote its last line, at `last`. Microsoft's own pages name 1074; 7002 is
/// named by their forum and by makers of log readers alone. Another person's sign-out on this computer is one too, and hides a crash
/// of those two minutes: the log says what was found and no more.
fn asks(last: i64) -> Vec<String> {
    let at = |ms: i64| format!("{}.000Z", log::stamp(ms).replace(' ', "T"));
    let query = format!(
        "*[System[((Provider[@Name='Microsoft-Windows-Winlogon'] and EventID=7002) or (Provider[@Name='User32'] and \
         EventID=1074)) and TimeCreated[@SystemTime>='{}' and @SystemTime<='{}']]]",
        at(last - BEFORE),
        at(last + AFTER)
    );
    ["qe".to_string(), "System".into(), format!("/q:{query}"), "/c:1".into(), "/f:xml".into()].into()
}

/// Whether `last`, which never said that it closed, was ended so, as `log` answers what it is asked; no where it does not answer.
fn ended_by(last: &LastRun, zone: Zone, log: impl FnOnce(&[String]) -> Option<String>) -> bool {
    let stamps = Stamps::of(&crash::version_of(&last.lines).unwrap_or_default(), zone);
    let wrote = last.lines.last().and_then(|line| stamps.moment(line.get(..19)?, log::now()));
    !last.closed && wrote.is_some_and(|at| log(&asks(at)).is_some_and(|said| said.contains("<Event ")))
}

/// Whether a Windows session ended as `last` did, which never said that it closed. Windows alone is asked, for [`ANSWERS`] at most.
/// `zone` is the person's.
#[must_use]
pub fn ended(last: &LastRun, zone: Zone) -> bool {
    cfg!(windows) && ended_by(last, zone, windows)
}

fn windows(asks: &[String]) -> Option<String> {
    let mut command = std::process::Command::new("wevtutil");
    command.args(asks).stdin(std::process::Stdio::null());
    // No console window flashes up.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    answered(ANSWERS, move || {
        let answer = command.output().ok().filter(|answer| answer.status.success())?;
        Some(String::from_utf8_lossy(&answer.stdout).into_owned())
    })
}

/// What `asks` comes to within `time`; none for one that takes longer, which is left to end by itself.
fn answered(time: Duration, asks: impl FnOnce() -> Option<String> + Send + 'static) -> Option<String> {
    let (tell, told) = channel();
    thread::Builder::new().name("Windows' own log".into()).spawn(move || tell.send(asks())).ok()?;
    told.recv_timeout(time).ok()?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quick::quick;

    const EVENT: &str = "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System/></Event>";

    fn run(closed: bool, last: &str) -> LastRun {
        let lines = vec!["2026-12-24 17:00:00  started \u{b7} Neue".to_string(), last.to_string()];
        LastRun { session: "2026-12-24 17:00:00".into(), closed, lines }
    }

    #[test]
    fn a_run_ended_with_its_session_is_told_from_one_that_crashed() {
        let minute = "2026-12-24 23:59:10  memory \u{b7} a minute's line";
        let asked = std::cell::RefCell::new(String::new());
        let says = |said: Option<&str>| {
            let asked = &asked;
            let said = said.map(str::to_string);
            move |asks: &[String]| {
                *asked.borrow_mut() = asks.join(" ");
                said
            }
        };
        assert!(ended_by(&run(false, minute), |_| 0, says(Some(EVENT))));
        let words = asked.borrow().clone();
        assert!(words.starts_with("qe System /q:*[System[") && words.ends_with("/c:1 /f:xml"), "{words}");
        assert!(
            words.contains("@SystemTime>='2026-12-24T23:59:05.000Z' and @SystemTime<='2026-12-25T00:01:10.000Z'"),
            "over midnight as well: {words}"
        );
        assert!(!ended_by(&run(false, minute), |_| 0, says(Some("\r\n"))), "nothing was written down then: it crashed");
        assert!(!ended_by(&run(false, minute), |_| 0, says(None)), "not known, which is no reason to hide one");
        // What is asked is Windows' own time, UTC, whatever the line is stamped in.
        let kotlins = LastRun {
            lines: vec!["2026-12-24 17:00:00  started \u{b7} Neue Master Tool 1.3.9".into(), minute.into()],
            ..run(false, "")
        };
        assert!(ended_by(&kotlins, |_| 3_600_000, says(Some(EVENT))));
        assert!(asked.borrow().contains(">='2026-12-24T22:59:05.000Z'"), "{}", asked.borrow());
        let ours = LastRun { lines: vec![kotlins.lines[0].replace("1.3.9", "1.90.3"), minute.into()], ..kotlins };
        assert!(ended_by(&ours, |_| 3_600_000, says(Some(EVENT))));
        assert!(asked.borrow().contains(">='2026-12-24T23:59:05.000Z'"), "{}", asked.borrow());
        let never = |_: &[String]| -> Option<String> { panic!("not asked") };
        assert!(!ended_by(&run(true, minute), |_| 0, never), "it closed by itself");
        assert!(!ended_by(&run(false, "no stamp"), |_| 0, never));
        assert!(!ended_by(&run(false, "\u{2014}\u{2014}\u{2014}\u{2014}\u{2014}\u{2014}\u{2014}"), |_| 0, never));
    }

    #[test]
    fn a_log_that_does_not_answer_holds_nobody() {
        quick(Duration::from_secs(5), || {
            let begun = std::time::Instant::now();
            let never = || {
                thread::sleep(Duration::from_secs(20));
                Some(EVENT.to_string())
            };
            assert_eq!(answered(Duration::from_millis(50), never), None);
            begun.elapsed()
        });
        assert_eq!(answered(ANSWERS, || Some("said".into())).as_deref(), Some("said"));
    }

    /// Windows' own log reads the question, and in a minute nobody was there it has no answer to it.
    #[cfg(windows)]
    #[test]
    fn windows_answers_what_it_is_asked() {
        assert_eq!(windows(&asks(1_000_000_000_000)).as_deref().map(neue_core::kotlin::trim), Some(""));
    }

    /// A shutdown asked for a moment ago and called off again is in Windows' own log, and a run that wrote its last line then was ended
    /// by it. For a machine that somebody set to shut down first: `shutdown /r /t 3600`, then `shutdown /a`.
    #[cfg(windows)]
    #[test]
    #[ignore = "a shutdown is to be asked for first"]
    fn windows_says_that_a_shutdown_was_asked_for() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock").as_millis();
        let now = i64::try_from(now).expect("a time");
        // A line a minute: the last one was written a while before.
        let last = |before: i64| run(false, &format!("{}  memory", log::stamp(now - before)));
        assert!(ended(&last(60_000), |_| 0), "Windows' log has no shutdown in the last two minutes");
        assert!(!ended(&last(24 * 3_600_000 * 365 * 20), |_| 0), "twenty years ago nobody asked for one");
    }
}
