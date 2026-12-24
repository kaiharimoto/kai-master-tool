//! How many files and connections the system lets this app have open at once. A Mac gives a program 256 at first and many Linux
//! desktops 1,024, with leave to ask for more, as Java does by itself; Windows sets no such number.

/// As many as the app asks for: far more than it uses, where the system allows it.
#[cfg(unix)]
const WANTED: u64 = 65_536;
/// What a Mac allows a program that asks, whatever it says it would (`OPEN_MAX`).
#[cfg(unix)]
const OPEN_MAX: u64 = 10_240;

/// How many may be open now; none where the system sets no number.
#[cfg(unix)]
pub fn most() -> Option<usize> {
    let limit = rustix::process::getrlimit(rustix::process::Resource::Nofile).current;
    limit.map(|n| usize::try_from(n).unwrap_or(usize::MAX))
}

/// How many may be open now; none where the system sets no number.
#[cfg(not(unix))]
pub fn most() -> Option<usize> {
    None
}

/// Leave for more asked of the system as the app starts; what it refuses stays as it was.
#[cfg(unix)]
pub fn ask_for_more() {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
    let now = getrlimit(Resource::Nofile);
    for wanted in [WANTED, OPEN_MAX] {
        let wanted = now.maximum.map_or(wanted, |most| wanted.min(most));
        if now.current.is_none_or(|current| current >= wanted)
            || setrlimit(Resource::Nofile, Rlimit { current: Some(wanted), maximum: now.maximum }).is_ok()
        {
            return;
        }
    }
}

/// Leave for more asked of the system as the app starts: there is nothing to ask here.
#[cfg(not(unix))]
pub fn ask_for_more() {}
