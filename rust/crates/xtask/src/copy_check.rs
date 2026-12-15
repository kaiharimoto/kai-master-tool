//! `cargo xtask copy-check <folder>`: §3's first and third conditions on a copy of a data folder
//! (`neue_store::check`, `docs/rust/R2.md`): the copy's database read, written into a store of the preview's own and
//! read back equal as data, and every backup in it restored. It prints counts and names only, and refuses the Kotlin
//! app's own folder. Run on a copy of kai's data, on kai's own machine; CI runs it on a copy made of Kotlin's exchange
//! database and the backups the Kotlin app made.

use std::path::Path;

use neue_profile::DataRoot;
use neue_store::{backup, check};

/// Runs the check on the copy at the one argument.
///
/// # Errors
///
/// Not one folder given, the check did not run, or something was lost.
pub fn run(args: &[String]) -> Result<(), String> {
    let [folder] = args else {
        return Err("usage: cargo xtask copy-check <a copy of a data folder>".to_string());
    };
    let report = check::check_copy(Path::new(folder)).map_err(|e| match e {
        check::CheckError::KotlinsOwn => format!(
            "{folder} is the Kotlin app's own data folder, or inside or round it: copy it somewhere else and check the copy"
        ),
        check::CheckError::Open(why) => format!("the check did not run: {why}"),
        other => format!("the check did not run: {other:?}"),
    })?;
    for line in &report.lines {
        println!("copy-check: {line}");
    }
    for line in &report.unread {
        println!("copy-check: not read as data yet: {line}");
    }
    if !report.lost.is_empty() {
        return Err(format!("copy-check: lost\n  {}", report.lost.join("\n  ")));
    }
    if !report.moved.is_empty() {
        return Err(format!(
            "copy-check: nothing lost, but reading moved {} stored values; the run passes only once each is traced to a \
             sanitised() or coercion the stored-docs lane holds (docs/rust/R2.md):\n  {}",
            report.moved.len(),
            report.moved.join("\n  ")
        ));
    }
    if report.passed() {
        println!("copy-check: nothing lost of the database and the backups");
        if !report.unread.is_empty() {
            println!(
                "copy-check: {} folders above are carried as files and not yet read as data, so this run says nothing of them",
                report.unread.len()
            );
        }
        Ok(())
    } else {
        Err(format!("copy-check: lost\n  {}", report.lost.join("\n  ")))
    }
}

/// `cargo xtask backup-out <folder>`: the backup the Kotlin app made (`fixtures/backups/kotlin-2026-12-15.nmtbackup`)
/// restored into a scratch store of the preview's own and backed up again by the preview, written as
/// `<folder>/rust-wrote.nmtbackup`, for the Kotlin app to restore (`BackupRoundTripTest.aBackupTheRustPreviewMade`)
/// and hold to the same expectations.
///
/// # Errors
///
/// Not one folder given, or the backup did not read, restore or write.
pub fn backup_out(args: &[String]) -> Result<(), String> {
    let [folder] = args else {
        return Err("usage: cargo xtask backup-out <folder>".to_string());
    };
    let source = crate::repository().join("fixtures/backups/kotlin-2026-12-15.nmtbackup");
    let bytes = std::fs::read(&source).map_err(|e| format!("{}: {e}", source.display()))?;
    let read = backup::read(&bytes).map_err(|e| format!("the Kotlin backup: {e:?}"))?;
    let scratch = DataRoot::scratch().map_err(|e| format!("a scratch folder: {e:?}"))?;
    let store = neue_store::open(scratch.root()).map_err(|e| format!("a scratch store: {e:?}"))?;
    let done = backup::restore(&store, scratch.root(), &read, 0).map_err(|e| format!("restored: {e:?}"))?;
    let made = backup::Made { version: "rust-preview", reason: "By hand", device: "vm", at: read.manifest.at };
    let out = backup::write(&store, scratch.root(), &made).map_err(|e| format!("written: {e:?}"))?;
    std::fs::create_dir_all(folder).map_err(|e| format!("{folder}: {e}"))?;
    let target = Path::new(folder).join("rust-wrote.nmtbackup");
    std::fs::write(&target, out).map_err(|e| format!("{}: {e}", target.display()))?;
    println!(
        "backup-out: {} decks and {} files restored and backed up again into {}",
        done.decks,
        done.files,
        target.display()
    );
    Ok(())
}
