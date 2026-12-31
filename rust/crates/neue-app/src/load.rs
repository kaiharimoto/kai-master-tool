//! What the computer is at beside this app, for what the app does while nobody uses it ([`neue_core::duel::matches::series`]'s
//! nights). Asked for in between and never here: what is read is what was used since the last reading.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use neue_core::duel::matches::series::night_rest::Load;
use sysinfo::{MINIMUM_CPU_UPDATE_INTERVAL, Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// The last reading, which the next is read against, and when it was.
static LAST: Mutex<Option<(System, Instant)>> = Mutex::new(None);
/// A reading against one longer ago than this says how the computer was, and not how it is.
const OLD: Duration = Duration::from_mins(1);

/// What every other program takes, and how much there is; none for the first of a while, for two at once, and where the system does not say.
pub fn read() -> Option<Load> {
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    let (mut system, since) = match last.take() {
        // Too soon for the system to have counted anything.
        Some((system, at)) if at.elapsed() < MINIMUM_CPU_UPDATE_INTERVAL => {
            *last = Some((system, at));
            return None;
        }
        Some((system, at)) => (system, Some(at.elapsed())),
        None => (System::new().ok()?, None),
    };
    let me = Pid::from_u32(std::process::id());
    system.refresh_cpu_usage();
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[me]), false, ProcessRefreshKind::nothing().with_cpu());
    let cores = i32::try_from(system.cpus().len()).ok().filter(|n| *n > 0)?;
    let all = f64::from(system.global_cpu_usage()) / 100.0 * f64::from(cores);
    let own = f64::from(system.process(me)?.cpu_usage()) / 100.0;
    *last = Some((system, Instant::now()));
    since.filter(|since| *since <= OLD).map(|_| Load { others: (all - own).max(0.0), cores })
}

#[cfg(test)]
mod tests {
    use super::read;
    use std::time::{Duration, Instant};

    /// Work of the app's own is none of the others': two of its threads at it for a second are told apart from two programs.
    /// Whatever else runs beside the test is there both times, so only what is far from both is held.
    #[test]
    fn what_the_app_does_itself_is_not_another_programs() {
        let _ = read();
        let spins = || {
            let since = Instant::now();
            while since.elapsed() < Duration::from_secs(2) {
                std::hint::spin_loop();
            }
        };
        std::thread::sleep(Duration::from_secs(1));
        let before = read().expect("read against the first");
        let threads = [std::thread::spawn(spins), std::thread::spawn(spins)];
        for thread in threads {
            thread.join().expect("spun");
        }
        let after = read().expect("read again");
        assert!(after.cores > 0 && after.others >= 0.0 && after.others <= f64::from(after.cores), "{after:?}");
        assert!(after.others < before.others + 1.2, "two threads of its own: {before:?} {after:?}");
    }
}
