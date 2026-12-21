//! A Rust panic written as the crash journal reads a crash (R5.2): a trace shaped as a JVM writes an exception's, so
//! `CrashFingerprint` reads it as Kotlin's own, and what a debug build's walk can provoke. Pure, so the host's tests hold
//! it; the hook that uses it is `crashes`, Android's alone.

use std::backtrace::Backtrace;

use neue_core::crash::crash_entry::crash_fingerprint;

use crate::frames;

/// What the walk can provoke, by the number the Java layer hands over (`Rust.provoke`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provoked {
    /// A Rust panic on the app's thread.
    Panic,
    /// The process ended in native code (`abort`), for `ApplicationExitInfo`.
    Abort,
    /// The deck written to a document the platform makes (`CreateDocument`).
    Export,
    /// The deck's `ydke://` code to the share sheet.
    ShareText,
    /// The deck's `.ydkx` to the share sheet.
    ShareFile,
    /// One request to the pool's host, its status said.
    NetCheck,
}

impl Provoked {
    /// The provocation numbered `n`, as `NeueActivity.java` numbers them.
    pub fn of(n: i32) -> Option<Self> {
        Some(match n {
            1 => Provoked::Panic,
            2 => Provoked::Abort,
            3 => Provoked::Export,
            4 => Provoked::ShareText,
            5 => Provoked::ShareFile,
            6 => Provoked::NetCheck,
            _ => return None,
        })
    }
}

/// The frame a panic's place is: a file of the workspace's crates written as a frame of the app's own packages
/// (`com.kaiharimoto.rs.<crate>.<module>(<file>:<line>)`), so the fingerprint reads it as it reads Kotlin's own frames;
/// a place outside them (the standard library, a dependency) as it is, which the fingerprint passes by.
pub fn frame(file: &str, line: u32) -> String {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let ours = file.strip_prefix("crates/").and_then(|rest| {
        let (krate, rest) = rest.split_once('/')?;
        let module = rest.strip_prefix("src/")?.strip_suffix(".rs")?.replace('/', ".");
        Some(format!("{}rs.{}.{module}", crash_fingerprint::OURS, krate.replace('-', "_")))
    });
    match ours {
        Some(ours) => format!("{ours}({name}:{line})"),
        None => format!("{file}({name}:{line})"),
    }
}

/// The most lines of a backtrace a trace keeps.
const BACKTRACE_LINES: usize = 120;

/// A panic's trace: `panic: <message>`, its place as the first frame, the functions of the app's own it was in under it
/// ([`frames::of_backtrace`]), then the backtrace's lines, indented further.
pub fn trace(message: &str, place: Option<(&str, u32)>) -> String {
    let backtrace = Backtrace::force_capture().to_string();
    let mut out = format!("panic: {message}\n");
    if let Some((file, line)) = place {
        out.push_str(&format!("\tat {}\n", frame(file, line)));
    }
    for function in frames::of_backtrace(&backtrace) {
        out.push_str(&format!("\tat {function}\n"));
    }
    for line in backtrace.lines().take(BACKTRACE_LINES) {
        out.push_str("\t\t");
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panics_place_in_the_workspace_is_a_frame_of_the_apps_own() {
        assert_eq!(frame("crates/neue-android/src/shell.rs", 12), "com.kaiharimoto.rs.neue_android.shell(shell.rs:12)");
        assert_eq!(
            frame("crates/neue-pages/src/menus/inner.rs", 3),
            "com.kaiharimoto.rs.neue_pages.menus.inner(inner.rs:3)"
        );
        assert_eq!(frame("/rustc/library/core/src/option.rs", 9), "/rustc/library/core/src/option.rs(option.rs:9)");
        let one = crash_fingerprint::of_trace(&trace("boom", Some(("crates/neue-android/src/shell.rs", 40))));
        let other = crash_fingerprint::of_trace(&trace("bang", Some(("crates/neue-android/src/shell.rs", 41))));
        let key = one.clone().expect("a class").key;
        assert!(key.starts_with("panic @ com.kaiharimoto.rs.neue_android.shell(shell.rs)"), "{key}");
        // Named by the test's own symbols: the reporter's frames are left out, and this test is where it was thrown.
        assert!(key.contains(" > com.kaiharimoto.rs.neue_android.panics.tests.a_panics_place"), "{key}");
        assert_eq!(one, other, "one place, one fingerprint, whatever the line and the words");
        assert_eq!(Provoked::of(6), Some(Provoked::NetCheck));
        assert_eq!(Provoked::of(7), None);
    }
}
