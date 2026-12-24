//! The trainer on the desk (`MapperTrainer.jvm.kt`): the person's own Python running [`crate::files`]' package, its environment
//! kept, their graphics card and their modules with it. Every line it prints is a [`TrainEvent`]; what it says went wrong is
//! kept for the words of a failure.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use neue_core::duel::mapper::train::gate_set::Stop;
use neue_core::duel::mapper::train::hardware_plan::{self, HardwareProbe};
use neue_core::duel::mapper::train::net_prior::PriorNet;
use neue_core::duel::mapper::train::train_loop::{Exported, TrainHelper, Training};
use neue_core::duel::mapper::train::train_words;
use neue_core::duel::mapper::train::trainer::{Found, Trainer};
use neue_core::duel::mapper::train::trainer_link::{Done, TrainEvent};

use crate::files;
use crate::process::{Run, Running, quiet};

/// The desktop's own.
#[derive(Default)]
pub struct Desk {
    running: Arc<Running>,
}

/// A round's process.
struct Helper {
    running: Arc<Running>,
    python: Found,
    dir: PathBuf,
}

/// The Pythons a system may have on its PATH, the likeliest first.
fn on_path() -> &'static [&'static [&'static str]] {
    if cfg!(windows) { &[&["py", "-3"], &["python"], &["python3"]] } else { &[&["python3"], &["python"]] }
}

/// What a program says its version is, in five seconds at most.
fn version(command: &[String]) -> Option<String> {
    let (program, before) = command.split_first()?;
    let mut asked = quiet(program);
    asked.args(before).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = asked.spawn().ok()?;
    let begun = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if begun.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let said = child.wait_with_output().ok().filter(|said| said.status.success())?;
    let words = [said.stdout, said.stderr].concat();
    let words = String::from_utf8_lossy(&words).trim_ascii().to_string();
    words.starts_with("Python 3").then_some(words)
}

impl Desk {
    /// What a short question of Python's is answered with, line by line, and how it ended.
    fn ask(&self, python: &Found, dir: Option<&Path>, args: &[&str], seconds: u64) -> (Vec<String>, String) {
        let mut lines = Vec::new();
        let most = Duration::from_secs(seconds);
        let run = Run { python, dir, args, most, stop_file: None, stop: &|| false };
        let ended = self.running.run(&run, &mut |line| lines.push(line.to_string()));
        (lines, ended.tail())
    }
}

impl Trainer for Desk {
    fn python(&self, path: &str) -> Option<Found> {
        let path = path.trim_ascii();
        let words = |c: &[&str]| c.iter().map(ToString::to_string).collect::<Vec<_>>();
        let all: Vec<Vec<String>> =
            if path.is_empty() { on_path().iter().map(|c| words(c)).collect() } else { vec![vec![path.to_string()]] };
        all.into_iter().find_map(|command| version(&command).map(|version| Found { command, version }))
    }

    fn missing(&self, python: &Found) -> Result<Vec<&'static str>, String> {
        let (lines, why) = self.ask(python, None, &["-c", train_words::CHECK], 60);
        train_words::missing_of(&lines.join("\n"))
            .ok_or_else(|| format!("Python could not be asked what it has: {why}"))
    }

    fn probe(&self, python: &Found, home: &Path) -> Result<HardwareProbe, String> {
        let dir = files::install(home)?;
        let (lines, why) = self.ask(python, Some(&dir), &["-m", "mapper_train.hardware"], 180);
        let read = lines.iter().rev().find_map(|line| hardware_plan::parse(line));
        read.ok_or_else(|| format!("The probe said nothing it could read: {why}"))
    }

    fn helper(&self, python: &Found, home: &Path) -> Result<Box<dyn TrainHelper>, String> {
        let dir = files::install(home)?;
        Ok(Box::new(Helper { running: self.running.clone(), python: python.clone(), dir }))
    }

    fn load(&self, file: &Path, version: i32) -> Result<Rc<dyn PriorNet>, String> {
        crate::load(file, version)
    }

    fn close(&self) {
        self.running.close();
    }
}

impl TrainHelper for Helper {
    fn train(&self, what: &Training<'_>, stop: &Stop, event: &mut dyn FnMut(TrainEvent)) -> Option<TrainEvent> {
        let (tier, config) = (what.tier.serial_name(), what.config.json());
        let mut args = vec!["-m", "mapper_train.train", "--data", what.data, "--out", what.out, "--tier", tier];
        args.extend(["--config", &config]);
        if what.resume {
            args.push("--resume");
        }
        let minutes = u64::try_from(what.config.max_minutes).unwrap_or(0) + 30;
        let stop_file = Path::new(what.out).join("stop");
        let run = Run {
            python: &self.python,
            dir: Some(&self.dir),
            args: &args,
            most: Duration::from_secs(minutes * 60),
            stop_file: Some(&stop_file),
            stop: &|| stop(),
        };
        let mut last = None;
        let ended = self.running.run(&run, &mut |line| {
            let e = TrainEvent::parse(line);
            if matches!(e, TrainEvent::Done(_) | TrainEvent::Failed(_)) {
                last = Some(e.clone());
            }
            event(e);
        });
        // One the app's own closing ended goes on from its last checkpoint, as one that was paused does.
        let paused = || TrainEvent::Done(Done { checkpoint: String::new(), finished: false, stopped: true });
        last.or_else(|| self.running.closing().then(paused))
            .or_else(|| (ended.code != Some(0)).then(|| TrainEvent::Failed(ended.tail())))
    }

    fn export(&self, checkpoint: &str, out: &str) -> Exported {
        let args = ["-m", "mapper_train.export", "--checkpoint", checkpoint, "--out", out];
        let mut lines = Vec::new();
        let most = Duration::from_mins(15);
        let run =
            Run { python: &self.python, dir: Some(&self.dir), args: &args, most, stop_file: None, stop: &|| false };
        let ended = self.running.run(&run, &mut |line| lines.push(line.to_string()));
        let said = lines.iter().rev().find(|line| line.trim_ascii_start().starts_with('{'));
        said.map_or_else(|| Exported { error: ended.tail(), ..Exported::default() }, |line| Exported::parse(line))
    }
}
