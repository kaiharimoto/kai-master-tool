//! A crash's frames named as the app's own (R5.3, `docs/rust/R5.md`). The library the APK ships keeps the names of the
//! workspace's own functions and no others (`apk/build.gradle.kts` strips the rest), so a panic's backtrace and Android's
//! trace of a native crash both name them on the device; and each is written here as the crash journal writes a frame of the
//! app's own packages, so `CrashFingerprint` reads both. Pure, so the host's tests hold it.

use neue_core::crash::crash_entry::crash_fingerprint::{self, Print};
use neue_core::kotlin;

/// A function's name as the app's own frame, `com.kaiharimoto.rs.<crate>.<module>.<type>.<function>`, or none for a
/// function of another crate. Its name is Rust's, demangled or not: a method names its type, a trait's method the type it
/// is for, generic arguments are left out, and a closure's number goes, as Kotlin leaves a lambda's out.
///
/// `<neue_android::shell::Shell>::draw` is `com.kaiharimoto.rs.neue_android.shell.Shell.draw`.
pub fn named(function: &str) -> Option<String> {
    let demangled = rustc_demangle::try_demangle(function).map(|name| format!("{name:#}"));
    let name = plain(demangled.as_deref().unwrap_or(function));
    let ours = name.starts_with("neue_") && name.contains("::");
    ours.then(|| format!("{}rs.{}", crash_fingerprint::OURS, name.replace("::", ".")))
}

/// `name` without its angle brackets: `<T>::f` and `<T as Trait>::f` are `T::f`, `f::<A>` is `f`; and `{closure#0}` is
/// `{closure}`.
fn plain(name: &str) -> String {
    let name = kotlin::trim(name);
    let (head, rest) = match name.strip_prefix('<').and_then(|inner| closing(inner).map(|end| (inner, end))) {
        // The type a method is of, a reference's or a slice's own name.
        Some((inner, end)) => {
            let what = &inner[..end];
            let what = outside(what, " as ").map_or(what, |at| &what[..at]);
            let what = what.trim_start_matches(['&', '*', '[', ' ']).trim_start_matches("mut ");
            (plain(what), &inner[end + 1..])
        }
        None => (String::new(), name),
    };
    let mut out = head;
    let mut depth = 0i32;
    for c in rest.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            _ if depth > 0 => {}
            _ => out.push(c),
        }
    }
    // `f::<A>` leaves `f::`, and `a::<A>::b` leaves `a::::b`.
    let mut out = out.replace("::::", "::");
    out.truncate(out.trim_end_matches("::").len());
    while let Some(at) = out.find("{closure#") {
        let from = at + "{closure".len();
        let to = out[from..].find('}').map_or(out.len(), |end| from + end);
        out.replace_range(from..to, "");
    }
    out
}

/// Where the bracket opened before `inner` closes.
fn closing(inner: &str) -> Option<usize> {
    let mut depth = 1;
    for (at, c) in inner.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(at);
        }
    }
    None
}

/// Where `what` first stands in `text` outside any bracket.
fn outside(text: &str, what: &str) -> Option<usize> {
    let mut depth = 0;
    for (at, c) in text.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            _ if depth == 0 && text[at..].starts_with(what) => return Some(at),
            _ => {}
        }
    }
    None
}

/// A backtrace's functions of the app's own, the innermost first, from `std::backtrace`'s words (`  12: <name>`). The
/// crash reporter's own, which every panic goes through on its way to be written down, are left out where they lead.
pub fn of_backtrace(backtrace: &str) -> Vec<String> {
    let reporter = [
        "neue_host.panics.trace",
        "neue_host.frames.",
        "neue_android.crashes.panicked",
        "neue_android.log.",
        "neue_app.crashes.",
    ];
    let within = |frame: &str| {
        let rest = frame.strip_prefix(crash_fingerprint::OURS).and_then(|f| f.strip_prefix("rs."));
        rest.is_some_and(|f| reporter.iter().any(|module| f.starts_with(module)))
    };
    let numbered = |line: &str| {
        let (number, name) = kotlin::trim_start(line).split_once(": ")?;
        number.bytes().all(|b| b.is_ascii_digit()).then(|| named(name)).flatten()
    };
    backtrace.lines().filter_map(numbered).skip_while(|frame| within(frame)).collect()
}

/// What Android's trace of a native crash says, as the Java layer wrote it (`Tombstone.text()`): its signal, and its first
/// frame of the app's own, else its first frame of any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Native {
    /// `SIGSEGV`.
    pub signal: String,
    /// `com.kaiharimoto.rs.neue_android.shell.Shell.draw`, or `libc.so (abort)`.
    pub frame: String,
}

impl Native {
    /// Read from a native end's words; none where Android kept no trace.
    pub fn read(text: &str) -> Option<Native> {
        let signal = text.lines().find_map(|line| line.strip_prefix("signal: "))?;
        let signal = signal.split_whitespace().next().unwrap_or("crash").to_string();
        let mut first = None;
        for line in text.lines().filter_map(|line| kotlin::trim_start(line).strip_prefix('#')) {
            // `03 pc 0000000000012345  /path/libx.so (function+16) (BuildId: ...)`
            let Some((_, rest)) = line.split_once(" pc ") else { continue };
            let Some((_, rest)) = rest.split_once("  ") else { continue };
            let rest = rest.split(" (BuildId: ").next().unwrap_or(rest);
            let (file, function) = rest.split_once(" (").map_or((rest, ""), |(file, f)| (file, f));
            let function = function.rsplit_once('+').map_or(function, |(name, _)| name);
            if let Some(ours) = named(function) {
                return Some(Native { signal, frame: ours });
            }
            // A library packed in the APK is `base.apk!libx.so`; the folder it is installed in is this phone's alone.
            let file = file.rsplit(['/', '!']).next().unwrap_or(file);
            first.get_or_insert_with(|| {
                if function.is_empty() { file.to_string() } else { format!("{file} ({function})") }
            });
        }
        Some(Native { signal, frame: first.unwrap_or_else(|| "unknown frame".to_string()) })
    }

    /// Its fingerprint, in the desktop's shape (`CrashFingerprint.ofNative`): `native SIGSEGV @ <frame>`.
    pub fn fingerprint(&self) -> Print {
        crash_fingerprint::of(&format!("native {} @ {}", self.signal, self.frame))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_function_of_the_workspace_is_named_as_the_apps_own() {
        for (function, want) in [
            ("neue_android::shell::run", "neue_android.shell.run"),
            ("<neue_android::shell::Shell>::after_events", "neue_android.shell.Shell.after_events"),
            ("<neue_pages::builder::Selection as core::fmt::Debug>::fmt", "neue_pages.builder.Selection.fmt"),
            ("<&mut neue_kit::layout::Node as core::fmt::Debug>::fmt", "neue_kit.layout.Node.fmt"),
            (
                "neue_android::fetch::start_pool::{closure#0}::{closure#2}",
                "neue_android.fetch.start_pool.{closure}.{closure}",
            ),
            ("neue_kit::layout::measure::<alloc::vec::Vec<i32>>", "neue_kit.layout.measure"),
            ("<neue_core::search::Index<neue_core::model::Card>>::find::<u8>", "neue_core.search.Index.find"),
            // As the linker has it, its crate's hash left out.
            ("_RNvNtCsikfBSoecBts_12neue_android8platform3log", "neue_android.platform.log"),
        ] {
            assert_eq!(named(function), Some(format!("com.kaiharimoto.rs.{want}")), "{function}");
        }
        for other in ["abort", "", "core::ptr::drop_glue::<neue_android::asks::Answer>", "neue_thing", "<unknown>"] {
            assert_eq!(named(other), None, "{other}");
        }
    }

    #[test]
    fn a_panics_backtrace_gives_its_own_frames_from_where_it_was_thrown() {
        let backtrace = "   0: neue_host::panics::trace\n   1: neue_android::crashes::panicked\n   \
                         2: <unknown>\n   3: <neue_android::shell::Shell>::after_events\n             \
                         at ./src/shell.rs:4:5\n   4: neue_android::shell::run\n   5: <unknown>\n";
        assert_eq!(
            of_backtrace(backtrace),
            ["com.kaiharimoto.rs.neue_android.shell.Shell.after_events", "com.kaiharimoto.rs.neue_android.shell.run"]
        );
        let desk = "   0: neue_host::panics::trace\n   1: neue_app::crashes::panicked\n   2: neue_app::main\n";
        assert_eq!(of_backtrace(desk), ["com.kaiharimoto.rs.neue_app.main"], "the desk's own reporter too");
    }

    #[test]
    fn a_native_crash_has_the_fingerprint_of_its_signal_and_the_first_frame_of_ours() {
        let text = "1797893759000\ncrash\nThe app ended in native code at 2026-12-21 10:00:00\n\nreason: crash (native)\n\
                    signal: SIGSEGV (SEGV_MAPERR) at 0x0\nthread: android_main\nbacktrace:\n    \
                    #00 pc 000000000005d2ee  /apex/com.android.runtime/lib64/bionic/libc.so (abort+206) (BuildId: aa)\n    \
                    #01 pc 0000000000cd1f70  /data/app/~~x==/base.apk!libneue_android.so (BuildId: bb)\n    \
                    #02 pc 0000000000ce0ee0  /data/app/~~x==/base.apk!libneue_android.so \
                    (<neue_android::shell::Shell>::after_events+1024) (BuildId: bb)\n";
        let native = Native::read(text).expect("a trace");
        assert_eq!(native.signal, "SIGSEGV");
        assert_eq!(
            native.fingerprint().key,
            "native SIGSEGV @ com.kaiharimoto.rs.neue_android.shell.Shell.after_events"
        );
        // None of ours: the first of any, with no folder and no offset.
        let other = text.lines().take(9).collect::<Vec<_>>().join("\n");
        assert_eq!(Native::read(&other).expect("a trace").frame, "libc.so (abort)");
        assert_eq!(Native::read("signal: SIGABRT\nbacktrace:\n").expect("a signal").frame, "unknown frame");
        assert_eq!(Native::read("reason: crash (native)\n"), None, "Android kept no trace");
    }
}
