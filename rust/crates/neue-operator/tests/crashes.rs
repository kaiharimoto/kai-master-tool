//! `OperatorCrashesTest`, by name: the fingerprints with their status from a release's notes, and an entry whole, paged.

mod desk;

use desk::{FakeDesk, SECRET, ask, number_after, tools};
use neue_core::crash::crash_entry::{CrashEntry, GUARD, crash_fingerprint};
use neue_core::crash::crash_status::release_notes_book;
use neue_core::operator::operator_tools as names;
use neue_operator::desk::Desk;

fn crash(version: &str, at: i64, method: &str, lines: usize) -> CrashEntry {
    let line = at % 97;
    let trace = format!(
        "java.lang.IllegalStateException: boom\n\tat com.kaiharimoto.neue.X.{method}(X.kt:{line})\n\tat \
         java.lang.Thread.run(Thread.java:1)"
    );
    let print = crash_fingerprint::of_trace(&trace).expect("a print");
    let mut e = neue_core::kotlinx::decode::<CrashEntry>(
        &format!(r#"{{"kind":"caught","at":{at},"version":"{version}"}}"#),
        &neue_core::kotlinx::Config::DEFAULT,
    )
    .expect("an entry");
    (e.trace, e.fingerprint, e.id, e.headline) = (trace, print.key, print.id, "boom".to_string());
    e.log = (1..=lines).map(|n| format!("log line {n} {}", "x".repeat(100))).collect();
    e
}

#[test]
fn the_list_says_fixed_back_and_new() {
    let desk = FakeDesk::new();
    let (fixed, back, fresh) =
        (crash("1.2.15", 1_000, "fixed", 10), crash("1.2.15", 2_000, "back", 10), crash("1.2.16", 3_000, "fresh", 10));
    let all = [&fixed, &crash("1.2.16", 1_500, "fixed", 10), &back, &crash("1.2.18", 4_000, "back", 10), &fresh];
    for e in all {
        neue_host::crash::write(desk.data(), e, |_| 0);
    }
    let notes = format!("- Fixes crash {}\n- Fixes crash {}", fixed.id, back.id);
    desk.write(release_notes_book::PATH, release_notes_book::encode(&[("1.2.17".to_string(), notes)]));
    let tools = tools(&desk);
    let list = ask(&tools, names::CRASHES, "{}").content;
    for said in [
        format!("{} \u{b7} fixed in v1.2.17", fixed.id),
        format!("{} \u{b7} back in v1.2.18 (fixed in v1.2.17)", back.id),
        format!("{} \u{b7} new", fresh.id),
        "v1.2.15 \u{d7}1, v1.2.16 \u{d7}1".to_string(),
        "3 fingerprints, 5 crashes".to_string(),
    ] {
        assert!(list.contains(&said), "{said}: {list}");
    }
    // What the memory guard wrote is beside them, and is no crash.
    neue_host::crash::write(
        desk.data(),
        &CrashEntry { kind: GUARD.to_string(), ..crash("1.2.18", 5_000, "guard", 1) },
        |_| 0,
    );
    let list = ask(&tools, names::CRASHES, "{}").content;
    assert!(list.contains("4 fingerprints, 5 crashes kept and 1 memory-guard notes"), "{list}");
}

#[test]
fn an_entry_comes_back_whole_and_paged() {
    let desk = FakeDesk::new();
    let big = CrashEntry { page: format!("pasted {SECRET}"), ..crash("1.2.16", 5_000, "big", 200) };
    neue_host::crash::write(desk.data(), &big, |_| 0);
    let tools = tools(&desk);
    let of = |more: &str| ask(&tools, names::CRASHES, &format!(r#"{{"fingerprint":"{}"{more}}}"#, big.id)).content;
    let first = of("");
    assert!(first.contains(&format!("Fingerprint {}", big.id)) && first.contains("Trace:"), "{first}");
    let next = number_after(&first, "offset=").expect("another page");
    let second = of(&format!(r#","offset":{next}"#));
    assert!(second.contains("log line 200"));
    assert!(ask(&tools, names::CRASHES, r#"{"fingerprint":"nope"}"#).is_error);
    assert!(!(first + &second).contains(SECRET));
}

#[test]
fn no_crashes_says_so() {
    let desk = FakeDesk::new();
    assert!(ask(&tools(&desk), names::CRASHES, "{}").content.contains("No crashes kept"));
}

/// Improvement 27: one call says what the entries of a crash have in common.
#[test]
fn a_crash_that_came_often_is_said_across_its_entries() {
    let desk = FakeDesk::new();
    let id = crash("1.2.18", 0, "often", 1).id;
    for n in 1..=4_i64 {
        let page = format!("page {n} {SECRET}");
        neue_host::crash::write(desk.data(), &CrashEntry { page, ..crash("1.2.18", n * 9_000_000, "often", 1) }, |_| 0);
    }
    let tools = tools(&desk);
    assert!(
        ask(&tools, names::CRASHES, "{}")
            .content
            .contains("v1.2.18 \u{d7}4 \u{b7} 4 in 7 h 30 m, about every 2 h 30 m")
    );
    let told = ask(&tools, names::CRASHES, &format!(r#"{{"fingerprint":"{id}"}}"#)).content;
    assert!(told.contains("Kept 4 times: 4 in 7 h 30 m, about every 2 h 30 m."), "{told}");
    let (first, last) = (told.find("page page 4"), told.find("page page 1"));
    assert!(first.is_some() && first < last && last < told.find("Trace:"), "{told}");
    assert!(!told.contains(SECRET));
}

/// Improvement 24: a digest with a crash in it begins with that.
#[test]
fn a_digest_leads_with_the_crashes() {
    let desk = FakeDesk::new();
    let place = |digest: &str, of: &str| digest.find(of).unwrap_or_else(|| panic!("no {of}: {digest}"));
    let digest = ask(&tools(&desk), names::DIGEST, "{}").content;
    assert!(place(&digest, "Health: no crash") > place(&digest, "Ran: "));
    neue_host::crash::write(desk.data(), &crash("1.2.18", desk.now() - 60_000, "often", 1), |_| 0);
    let digest = ask(&tools(&desk), names::DIGEST, "{}").content;
    assert!(place(&digest, "Health: 1 crash") < place(&digest, "Ran: "));
}

/// `desk_status` says the person's time, and so do the log and a crash, whichever version wrote them.
#[test]
fn the_log_and_a_crash_are_said_in_one_time() {
    let desk = FakeDesk::new();
    *desk.zone.lock().expect("the clock") = |_| -5 * 3_600_000;
    let of = |version: &str| format!("2026-12-21 02:00:00  started \u{b7} Neue Master Tool {version} \u{b7} here\n");
    desk.write("logs/neue.1.log", of("1.90.3"));
    desk.write("logs/neue.log", format!("2026-12-21 02:30:00  goes on\n2026-12-21 02:31:00  closed\n{}", of("2.0.1")));
    let tools = tools(&desk);
    let said = |input: &str| ask(&tools, names::LOG, input).content;
    let log = said("{}");
    for line in ["2026-12-20 21:30:00  goes on", "2026-12-20 21:31:00  closed", "2026-12-21 02:00:00  started"] {
        assert!(log.contains(line), "{line}: {log}");
    }
    assert!(said(r#"{"older":true}"#).contains("2026-12-20 21:00:00  started"));
    assert!(said(r#"{"grep":"2026-12-20 21:3"}"#).contains("closed"), "what is asked for is what is read");
    assert!(ask(&tools, names::LOG, r#"{"tail":-1}"#).is_error);
    // It ran for an hour, by either.
    for (version, began) in [("1.90.3", "2026-12-21 02:00:00"), ("1.3.9", "2026-12-20 21:00:00")] {
        for n in [0, 1] {
            let mut e = crash(version, 1_797_822_000_000 + n, version.split('.').next_back().expect("a part"), 0);
            (e.session, e.log) = (began.into(), vec![format!("{}  said", began.replace(":00:00", ":59:00"))]);
            neue_host::crash::write(desk.data(), &e, |_| 0);
        }
        let id = crash(version, 0, version.split('.').next_back().expect("a part"), 0).id;
        let told = ask(&tools, names::CRASHES, &format!(r#"{{"fingerprint":"{id}"}}"#)).content;
        for said in ["The launch of 2026-12-20 21:00:00", "2026-12-20 21:59:00  said", "up 59 m"] {
            assert!(told.contains(said), "{version}: {said}: {told}");
        }
    }
}
