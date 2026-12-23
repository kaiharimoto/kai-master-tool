//! The stand-in program, put in a folder of its own and told what to play (`stand-in/main.rs`).
#![allow(dead_code)] // Each of the tests uses a part of it.

use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;

pub struct Stand {
    pub folder: TempDir,
    /// Where it is.
    pub at: String,
}

impl Stand {
    /// It, called `name`, playing `mode`.
    pub fn new(name: &str, mode: &str) -> Self {
        let folder = tempfile::tempdir().expect("a folder");
        let at = folder.path().join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        let real = env!("CARGO_BIN_EXE_neue-stand-in");
        fs::hard_link(real, &at).or_else(|_| fs::copy(real, &at).map(|_| ())).expect("the program");
        fs::write(folder.path().join("mode"), mode).expect("its part");
        Self { at: at.to_string_lossy().into_owned(), folder }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// What it wrote down, once it has.
    pub fn kept(&self, name: &str) -> String {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            match fs::read_to_string(self.path(name)) {
                Ok(said) if !said.is_empty() || Instant::now() > until => return said,
                Err(why) if Instant::now() > until => panic!("{name}: {why}"),
                _ => thread::sleep(Duration::from_millis(10)),
            }
        }
    }
}

/// Whether the program of this number still runs, waited for a little.
pub fn gone(number: &str) -> bool {
    let until = Instant::now() + Duration::from_secs(6);
    while runs(number) {
        if Instant::now() > until {
            return false;
        }
        thread::sleep(Duration::from_millis(20));
    }
    true
}

#[cfg(unix)]
pub fn runs(number: &str) -> bool {
    // One that ended and is not yet waited for by whoever has it now runs no more.
    let said = std::process::Command::new("ps").args(["-o", "stat=", "-p", number]).output().expect("ps");
    let state = String::from_utf8_lossy(&said.stdout).into_owned();
    !state.starts_with('Z') && state.chars().any(|c| c.is_ascii_alphabetic())
}

#[cfg(windows)]
pub fn runs(number: &str) -> bool {
    let asked = std::process::Command::new("tasklist").args(["/nh", "/fi", &format!("PID eq {number}")]).output();
    String::from_utf8_lossy(&asked.expect("tasklist").stdout).contains(number)
}
