//! `cargo xtask update-scripts <a new folder>`: the scripts an update runs, as this app writes them, for a real Windows and a real
//! Mac to run against stand-ins (`tools/harness/WinScripts.java`) and against real packages (`tools/rewrite/switch-*`). The
//! runner puts its own paths in place of `@DIR@`, `@IMAGE@`, `@DMG@`, `@APP@`, `@VERSION@` and `@FROM@`.
//!
//! The Kotlin app writes the same two folders, `windows-scripts` and `mac-scripts` (`WindowsScriptsExportTest`,
//! `MacScriptsExportTest`), and the lane of `unattended` holds one app's scripts to the other's.

use std::fs;
use std::path::Path;

use neue_core::operator::unattended::{self, WindowsRollback, WindowsUpdate};
use neue_core::update::mac_install::{self, Check};

/// A process that is none.
const PID: i64 = 987_654_321;
const VERSION: &str = "9.9.9";
const FROM: &str = "9.9.8";

const NEW: &str = "@DIR@\\new.msi";
const KEPT: &str = "@DIR@\\kept.msi";
const EXE: &str = "@DIR@\\@IMAGE@.exe";
const LOG: &str = "@DIR@\\update.log";
const QUIT: &str = "@DIR@\\quit";

/// Windows' scripts by their files' names.
fn windows() -> Vec<(&'static str, String)> {
    let update = |server: bool| {
        unattended::windows_owing(&WindowsUpdate {
            new_msi: NEW,
            kept_msi: Some(KEPT),
            exe: EXE,
            alive: "@DIR@\\alive.json",
            version: VERSION,
            from: FROM,
            log: LOG,
            pid: PID,
            quit: QUIT,
            server,
        })
    };
    let rollback = unattended::windows_rollback(&WindowsRollback {
        new_msi: NEW,
        kept_msi: KEPT,
        exe: EXE,
        version: VERSION,
        to: FROM,
        log: LOG,
        pid: PID,
        why: "three crashes within the hour",
        quit: QUIT,
    });
    vec![
        ("update.cmd", unattended::windows_opens(&update(false))),
        ("update-served.cmd", unattended::windows_opens(&update(true))),
        ("rollback.cmd", unattended::windows_opens(&rollback)),
        ("restart.cmd", unattended::windows_opens(&unattended::windows_restart(EXE, PID, LOG, QUIT))),
        ("manual.cmd", unattended::windows_opens(&unattended::windows_manual(NEW, Some(EXE), PID, LOG, QUIT))),
        ("keeper.vbs", unattended::windows_keeper(EXE, QUIT)),
    ]
}

/// What the Windows runner is told of them.
fn properties(scripts: &[(&str, String)]) -> String {
    let names: Vec<&str> = scripts.iter().map(|(name, _)| *name).collect();
    let words = [
        ("INSTALLING", unattended::INSTALLING),
        ("INSTALLED", unattended::INSTALLED),
        ("ALIVE", unattended::ALIVE),
        ("ROLLED_BACK", unattended::ROLLED_BACK),
        ("FAILED", unattended::FAILED),
    ];
    let words: Vec<String> = words.iter().map(|(name, word)| format!("{name}:{word}")).collect();
    format!(
        "# What this build's scripts are, for tools/harness/WinScripts.java (cargo xtask update-scripts)\n\
         scripts={}\npid={PID}\nversion={VERSION}\nfrom={FROM}\naliveSeconds={}\nwaitCeiling={}\nhold={}\nholdMinutes={}\nwords={}\n",
        names.join(","),
        unattended::ALIVE_SECONDS,
        unattended::WAIT_CEILING,
        unattended::HOLD,
        unattended::HOLD_MINUTES,
        words.join(","),
    )
}

/// The Mac's scripts by their files' names.
fn mac() -> Vec<(&'static str, String)> {
    let script =
        |check: Option<&Check>| mac_install::script("@DMG@", "@APP@", PID, "@DIR@/out.log", check, Some("@DIR@/quit"));
    let check = |server: bool| Check {
        alive: "@DIR@/alive.json".to_string(),
        version: "@VERSION@".to_string(),
        from: "@FROM@".to_string(),
        report: "@DIR@/update.log".to_string(),
        seconds: unattended::alive_seconds(server),
        server,
    };
    vec![
        ("manual.sh", script(None)),
        ("update.sh", script(Some(&check(false)))),
        ("update-served.sh", script(Some(&check(true)))),
    ]
}

/// `text` in the bytes the app gives a file of that name: UTF-16 with its mark for Windows' script host, which reads UTF-8 by the
/// computer's old code page, and UTF-8 for the rest.
fn bytes(name: &str, text: &str) -> Vec<u8> {
    if Path::new(name).extension().is_some_and(|kind| kind == "vbs") {
        [0xff, 0xfe].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect()
    } else {
        text.as_bytes().to_vec()
    }
}

/// Writes both folders.
///
/// # Errors
///
/// No folder is named, one is there already, or it cannot be written.
pub fn run(args: &[String]) -> Result<(), String> {
    let [folder] = args else { return Err("update-scripts: name one new folder".to_string()) };
    let folder = Path::new(folder);
    if folder.exists() {
        return Err(format!("update-scripts: {} is there already", folder.display()));
    }
    let write = |place: &str, files: &[(&str, String)]| -> Result<(), String> {
        let place = folder.join(place);
        let why = |e: std::io::Error| format!("{}: {e}", place.display());
        fs::create_dir_all(&place).map_err(why)?;
        files.iter().try_for_each(|(name, text)| fs::write(place.join(name), bytes(name, text))).map_err(why)
    };
    let mut windows: Vec<(&str, String)> =
        windows().into_iter().map(|(name, text)| (name, text.replace("\r\n", "\n").replace('\n', "\r\n"))).collect();
    let told = properties(&windows);
    windows.push(("scripts.properties", told));
    write("windows-scripts", &windows)?;
    write("mac-scripts", &mac())?;
    println!("update-scripts: written to {}", folder.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_script_names_what_its_runner_puts_in_place() {
        for (name, text) in windows() {
            assert!(text.contains("@DIR@") && text.contains("@IMAGE@"), "{name}");
        }
        for (name, text) in mac() {
            assert!(text.contains("@DMG@") && text.contains("@APP@") && text.contains("@DIR@"), "{name}");
        }
        assert!(properties(&windows()).contains("words=INSTALLING:installing,INSTALLED:installed,"));
    }

    #[test]
    fn only_the_script_hosts_file_is_utf_16() {
        for (name, text) in windows() {
            let written = bytes(name, &text);
            if name == "keeper.vbs" {
                assert_eq!(written[..4], [0xff, 0xfe, b'\'', 0], "{name}");
                assert_eq!(written.len(), 2 + 2 * text.encode_utf16().count(), "{name}");
            } else {
                assert_eq!(written, text.as_bytes(), "{name}");
            }
        }
    }
}
