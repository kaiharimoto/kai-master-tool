//! What a stranger may send of a crash holds nothing of theirs, and the desk's report and the APK's are one.

use std::path::{Path, PathBuf};
use std::process::Command;

use neue_core::crash::crash_entry::crash_fingerprint;
use neue_host::{crash_report, panics};

/// Words of a made-up person's, each somewhere in the crashes below.
const THEIRS: [&str; 7] = ["Rowan", "rowan", "Moss Golem", "secret", "regional", "example.com", "Quarry"];

fn crashes() -> Vec<String> {
    let here = |message: &str| panics::trace(message, Some(("crates/neue-pages/src/decks.rs", 40)));
    let desk = |trace: &str| format!("Neue (Rust preview) 2.0.0 \u{b7} windows (x86_64)\n\n{trace}");
    vec![
        desk(&here("byte index 3 is not a char boundary; it is inside '\u{e9}' of `Moss Golem for the regional`")),
        desk(&here("Rowan's deck\n\n\tat the regional\n\tat com.kaiharimoto \u{e9} Rowan\nsecret")),
        desk(&here("called `Result::unwrap()` on an `Err` value: \"C:\\\\Users\\\\rowan\\\\Quarry.ydk\"")),
        desk(&here("index out of bounds: the len is 40 but the index is 41")),
        desk(&here("called `Option::unwrap()` on a `None` value")),
        here("no line before it, and Quarry"),
        desk("/home/rowan/secret"),
        "Rowan\n\nsecret".to_string(),
        String::new(),
        "Neue (Rust preview) 2.0.0 \u{b7} Android 14 (API 34)\n\njava.lang.IllegalStateException: rowan@example.com\n\
         \tat rs.neue.preview.NeueActivity.open(NeueActivity.java:12)\n\tat com.rowan.secret.Thing.run(Thing.java:1)\n\
         \t... 12 more\nCaused by: java.io.IOException: https://example.com/secret\n\
         \tat java.base/java.io.FileInputStream.open0(Native Method)\nCaused by: java.lang.Error\n\
         \tSuppressed: rowan: secret\n"
            .to_string(),
        "Neue (Rust preview) 2.0.0 \u{b7} Android 14 (API 34)\n\nThe app ended in native code at 2027-01-02 03:04:05\n\n\
         reason: crash (native)\ndescription: crash\nsignal: SIGSEGV (SEGV_MAPERR) at 0x0\nabort message: Moss Golem\n\
         thread: main\nbacktrace:\n    #00 pc 0000000000012345  /data/app/rowan/lib/arm64/libneue_android.so \
         (neue_android::shell::Shell::draw+16) (BuildId: ab12)\n    #01 pc 0000000000000001  <unknown>\n"
            .to_string(),
        desk(&format!("panic: explicit panic\n{}", "\tat com.kaiharimoto.rs.neue_app.main(main.rs:1)\n".repeat(200))),
        desk(&format!("{}.Long: x", "a".repeat(400))),
        // It begins as one of the standard library's own, and goes on in somebody's words.
        desk(&here("index out of bounds: the len is 40 but the index is 41 of Quarry")),
        desk(&here("explicit panic, said Rowan")),
    ]
}

#[test]
fn a_report_says_where_it_broke_and_nothing_of_whose_it_was() {
    let crashes = crashes();
    for crash in &crashes {
        let report = crash_report::named(crash);
        for theirs in THEIRS {
            assert!(!report.contains(theirs), "{theirs} in {report}");
        }
        assert!(report.lines().all(|line| line.chars().count() <= 260), "{report}");
        assert!(report.lines().count() <= 80, "{report}");
    }
    let said = |n: usize| crash_report::named(&crashes[n]);
    assert!(
        said(0).contains(
            "\nNeue (Rust preview) 2.0.0 \u{b7} windows (x86_64)\n\npanic: (its words stay on this device)\n"
        )
    );
    assert!(said(0).contains("  at com.kaiharimoto.rs.neue_pages.decks(decks.rs:40)\n"), "{}", said(0));
    assert!(said(2).contains("panic: called `Result::unwrap()` on an `Err` value (its words stay on this device)\n"));
    assert!(said(3).contains("panic: index out of bounds: the len is 40 but the index is 41\n"));
    assert!(
        said(9).contains("java.lang.IllegalStateException: (its words") && said(9).contains("NeueActivity.java:12")
    );
    assert!(
        said(9).contains("Caused by: java.io.IOException: (its words")
            && said(9).contains("Caused by: java.lang.Error\n")
    );
    assert!(said(10).contains("  signal: SIGSEGV (SEGV_MAPERR) at 0x0\n"), "{}", said(10));
    assert!(said(10).contains(" libneue_android.so (neue_android::shell::Shell::draw+16)"), "{}", said(10));
}

/// A release says "Fixes crash <id>" of the name in the journal, so a report has to say the same one.
#[test]
fn a_report_names_the_crash_as_the_journal_does() {
    for n in [0, 3, 4, 9] {
        let crash = &crashes()[n];
        let trace = crash.split_once("\n\n").expect("its system's line").1;
        let kept = crash_fingerprint::of_trace(trace).expect("a class").id;
        assert!(crash_report::named(crash).starts_with(&format!("Crash {kept}\n")), "{crash}");
    }
}

/// The same crashes through the APK's own class, on this computer's Java.
#[test]
fn the_apks_report_is_the_desks() {
    let java = |name: &str| Command::new(name).arg("-version").output().is_ok_and(|said| said.status.success());
    if !(java("java") && java("javac")) {
        assert!(std::env::var_os("NEUE_NEEDS_JAVA").is_none(), "there is no Java here to hold the APK's report with");
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch folder");
    let at = |name: &str| -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join(name) };
    let built = Command::new("javac")
        .args(["-encoding", "UTF-8", "-d"])
        .arg(dir.path())
        .arg(at("../neue-android/apk/src/main/java/rs/neue/preview/CrashReport.java"))
        .arg(at("tests/CrashReports.java"))
        .output()
        .expect("javac");
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let crashes = crashes();
    for (n, crash) in crashes.iter().enumerate() {
        std::fs::write(dir.path().join(format!("{n}.txt")), crash).expect("written");
    }
    let mut run = Command::new("java");
    run.arg("-cp").arg(dir.path()).arg("rs.neue.preview.CrashReports").arg(dir.path()).arg(crashes.len().to_string());
    let ran = run.output().expect("java");
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    for (n, crash) in crashes.iter().enumerate() {
        let theirs = std::fs::read_to_string(dir.path().join(format!("{n}.out"))).expect("its report");
        assert_eq!(theirs, crash_report::of(crash), "crash {n}");
    }
}
