//! `LeftTunnel.kt`: the tunnel this app began, written down in `operator/tunnel.txt` (this computer's alone, like all of
//! `operator/`), so that one left by a start that was ended by force is ended by the next, whichever of the two apps began it.
//!
//! Only where it is proved to be that very process, by its number, its program and the moment it began: somebody may run a
//! `cloudflared` of their own. `sysinfo` says the moment to the second, so Kotlin's is read to the second too; and Kotlin, which
//! compares to the thousandth, leaves one of this app's alone. On Linux the moment is reckoned from when the computer started,
//! which moves when its clock is set right: the tunnel is then not known again and is left alone, the safe way to be wrong.

use std::fs;
use std::path::{Path, PathBuf};

use neue_core::prep::dates;
use neue_net::tunnel::Left;
use neue_profile::DataRoot;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System, UpdateKind};

const FILE: &str = "operator/tunnel.txt";

/// Where it is written down.
pub struct LeftTunnel(DataRoot);

impl LeftTunnel {
    /// In the app's own folder.
    pub fn new(root: DataRoot) -> Self {
        LeftTunnel(root)
    }
}

impl Left for LeftTunnel {
    fn began(&self, pid: u32) {
        let said = with(pid, |process| {
            let program = process.exe()?.to_str()?;
            Some(format!("{pid}\n{}Z\n{program}", moment(process.start_time())))
        });
        // One that could not be read is written down as none, never as the one before it.
        let _ = self.0.create_dir("operator");
        let _ = self.0.write(FILE, said.unwrap_or_default().as_bytes());
    }

    fn end(&self) -> bool {
        let Some(was) = self.0.read(FILE).ok().and_then(|bytes| String::from_utf8(bytes).ok()) else { return false };
        let [pid, began, program] = was.lines().collect::<Vec<_>>()[..] else { return false };
        let Ok(pid) = pid.parse() else { return false };
        with(pid, |process| {
            let same = began.trim_end_matches('Z').split('.').next() == Some(moment(process.start_time()).as_str())
                && the_same(process.exe()?, Path::new(program));
            // Asked to end, as Kotlin asks it; where a system has no asking, ended.
            same.then(|| process.kill_with(Signal::Term).unwrap_or_else(|| process.kill()))
        })
        .unwrap_or(false)
    }
}

/// What `reads` says of the process with this number, if there is one.
fn with<T>(pid: u32, reads: impl FnOnce(&sysinfo::Process) -> Option<T>) -> Option<T> {
    let (mut system, pid) = (System::new().ok()?, Pid::from_u32(pid));
    let program = ProcessRefreshKind::nothing().with_exe(UpdateKind::Always);
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, program);
    system.process(pid).and_then(reads)
}

/// Whether both are one file: a Mac tells Java the link a program was started by, and `sysinfo` what it leads to.
fn the_same(one: &Path, other: &Path) -> bool {
    let whole = |path: &Path| -> PathBuf { fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()) };
    one == other || whole(one) == whole(other)
}

/// The second `at`, from 1970, as Java's `Instant` writes one, without its fraction and its `Z`.
fn moment(at: u64) -> String {
    let (day, second) = (at / 86_400, at % 86_400);
    let day = dates::iso(i64::try_from(day).unwrap_or(0));
    format!("{day}T{:02}:{:02}:{:02}", second / 3_600, second / 60 % 60, second % 60)
}

#[cfg(test)]
mod tests {
    use std::process::{Child, Command, Stdio};
    use std::thread;
    use std::time::{Duration, Instant};

    use neue_net::tunnel::Left;

    use super::{FILE, LeftTunnel, moment};

    /// This test's own program, waiting, in `cloudflared`'s place on every system.
    struct Waits(Child);

    impl Waits {
        fn new() -> Self {
            let me = std::env::current_exe().expect("a program");
            let mut waits = Command::new(me);
            waits.args(["--exact", "left_tunnel::tests::waits_for_the_other_test", "--ignored"]).stdout(Stdio::null());
            Waits(waits.spawn().expect("it runs"))
        }

        fn lives(&mut self) -> bool {
            self.0.try_wait().expect("known").is_none()
        }
    }

    impl Drop for Waits {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    #[ignore = "a program for the other test to end"]
    fn waits_for_the_other_test() {
        thread::sleep(Duration::from_mins(2));
    }

    #[test]
    fn only_the_very_process_written_down_is_ended() {
        let scratch = neue_profile::DataRoot::scratch().expect("a folder");
        let root = scratch.root().clone();
        let left = LeftTunnel::new(root.clone());
        assert!(!left.end(), "nothing was written");
        let (mut mine, mut theirs) = (Waits::new(), Waits::new());
        left.began(mine.0.id());
        let was = String::from_utf8(root.read(FILE).expect("written")).expect("words");
        let [pid, began, program] = was.lines().collect::<Vec<_>>()[..] else { panic!("{was}") };
        assert!(began.ends_with('Z') && pid == mine.0.id().to_string(), "{was}");
        let second = began.trim_end_matches('Z');
        // The number was given to somebody else since, at another moment or with another program; or it is half written.
        for other in [
            format!("{pid}\n2026-01-01T00:00:00Z\n{program}"),
            format!("{pid}\n{began}\n{program}-made-up"),
            format!("{}\n{began}\n{program}", u32::MAX),
            format!("{pid}\n{began}"),
            String::new(),
        ] {
            root.write(FILE, other.as_bytes()).expect("written");
            assert!(!left.end(), "{other}");
            assert!(mine.lives());
        }
        // As Kotlin writes it, to the thousandth.
        root.write(FILE, format!("{pid}\n{second}.120Z\n{program}").as_bytes()).expect("written");
        assert!(left.end());
        let until = Instant::now() + Duration::from_secs(20);
        while mine.lives() {
            assert!(Instant::now() < until, "it is ended");
            thread::sleep(Duration::from_millis(20));
        }
        assert!(theirs.lives());
        assert!(!left.end(), "it is gone");
    }

    #[test]
    fn a_moment_is_said_as_java_says_it() {
        assert_eq!(moment(0), "1970-01-01T00:00:00");
        assert_eq!(moment(1_798_162_496), "2026-12-25T01:34:56");
    }
}
