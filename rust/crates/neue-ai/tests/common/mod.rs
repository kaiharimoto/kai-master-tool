//! What the tests of the command-line apps share: the program that stands in for one, and whether a process is there.
#![allow(dead_code)] // Each test uses its own part.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use neue_ai::programs::{self, Launch};
use neue_net::live::Stop;

/// Long enough for a busy machine, and an end to what never comes.
pub const SOON: Duration = Duration::from_secs(30);

/// A program that does what its plan says, in a folder of its own.
pub struct StandIn {
    folder: tempfile::TempDir,
    pub program: PathBuf,
}

impl StandIn {
    pub fn new(plan: &str) -> Self {
        Self::named("claude", plan)
    }

    pub fn named(name: &str, plan: &str) -> Self {
        let folder = tempfile::tempdir().expect("a folder");
        let program = folder.path().join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        let own = Path::new(env!("CARGO_BIN_EXE_neue-stand-in"));
        // A link and never a copy on Linux: a file another thread's program was handed open for writing will not run.
        #[cfg(unix)]
        std::os::unix::fs::symlink(own, &program).expect("a link");
        #[cfg(windows)]
        fs::hard_link(own, &program).or_else(|_| fs::copy(own, &program).map(drop)).expect("a program");
        fs::write(folder.path().join("plan"), plan).expect("its plan");
        Self { folder, program }
    }

    /// The same, as npm installs one: a `.cmd` on Windows, a shell's script elsewhere.
    pub fn script(&self) -> PathBuf {
        if cfg!(windows) {
            let script = self.at("installed.cmd");
            fs::write(&script, format!("@echo off\r\n\"{}\" %*\r\nexit /b %errorlevel%\r\n", self.program.display()))
                .expect("written");
            script
        } else {
            self.program.clone()
        }
    }

    pub fn at(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.at(name)).unwrap_or_else(|why| panic!("{name}: {why}"))
    }
}

pub fn launch(program: &Path, args: &[&str]) -> Launch {
    let all = std::iter::once(program.display().to_string()).chain(args.iter().map(ToString::to_string));
    Launch { args: all.collect(), ..Launch::default() }
}

/// Whether the process of this number is there, and is not only waiting to be forgotten.
pub fn alive(id: &str) -> bool {
    let id = id.trim_ascii();
    let ask = if cfg!(windows) {
        ["tasklist", "/NH", "/FO", "CSV", "/FI", &format!("PID eq {id}")].map(String::from).to_vec()
    } else {
        ["ps", "-o", "stat=", "-p", id].map(String::from).to_vec()
    };
    let ran = programs::run(&Launch { args: ask, ..Launch::default() }, SOON, &Stop::new());
    assert!(ran.err.is_empty() || cfg!(windows), "{ran:?}");
    if cfg!(windows) {
        ran.out.contains(&format!("\"{id}\""))
    } else {
        let state = ran.out.trim_ascii();
        !state.is_empty() && !state.starts_with('Z')
    }
}

pub fn eventually(what: &str, mut so: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(10);
    while !so() {
        assert!(Instant::now() < until, "not in time: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
