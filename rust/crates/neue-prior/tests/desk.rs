//! The trainer's process on the desk: found, asked, paused by its stop file, and never left behind. A shell script stands for
//! the person's Python, so every end it can come to is made to happen.
#![cfg(unix)]

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::cell::RefCell;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

use neue_core::duel::mapper::train::gate_set::Stop;
use neue_core::duel::mapper::train::hardware_plan::ModelTier;
use neue_core::duel::mapper::train::train_loop::{TrainHelper, Training};
use neue_core::duel::mapper::train::trainer::{Found, Trainer};
use neue_core::duel::mapper::train::trainer_link::{TrainConfig, TrainEvent};
use neue_core::kotlinx;
use neue_prior::{Desk, files};
use quick::quick;
use tempfile::TempDir;

/// A Python that is a script: what it does for each thing it is asked.
struct Made {
    dir: TempDir,
}

/// `text` made a program. A process another test starts at this moment may hold it open for writing until it is under way.
fn program(file: &Path, text: &str) {
    fs::write(file, text).expect("written");
    fs::set_permissions(file, fs::Permissions::from_mode(0o755)).expect("a program");
    let busy = || match Command::new(file).arg("--version").stdout(Stdio::null()).spawn() {
        Ok(mut child) => {
            let _ = child.kill();
            let _ = child.wait();
            false
        }
        Err(why) => why.kind() == ErrorKind::ExecutableFileBusy,
    };
    while busy() {
        std::thread::sleep(Duration::from_millis(2));
    }
}

impl Made {
    fn new(does: &str) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("python");
        let script =
            format!("#!/bin/sh\ncase \"$1\" in --version) echo 'Python 3.99.1'; exit 0;; esac\nshift\n{does}\n");
        program(&file, &script);
        Made { dir }
    }

    fn at(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn found(&self, desk: &Desk) -> Found {
        desk.python(&format!(" {} ", self.at("python").display())).expect("it answers")
    }

    fn helper(&self, desk: &Desk) -> Box<dyn TrainHelper> {
        desk.helper(&self.found(desk), &self.at("home")).expect("laid out")
    }

    /// A round trained into `out`, and every line of it.
    fn train(&self, desk: &Desk, resume: bool, stop: &Stop) -> (Option<TrainEvent>, Vec<TrainEvent>) {
        let (data, out) = (self.at("run"), self.at("out"));
        let config: TrainConfig = kotlinx::constant("{}");
        let (data, out) = (data.display().to_string(), out.display().to_string());
        let what = Training { data: &data, out: &out, tier: ModelTier::S, config: &config, resume };
        let heard = RefCell::new(Vec::new());
        let last = self.helper(desk).train(&what, stop, &mut |e| heard.borrow_mut().push(e));
        (last, heard.into_inner())
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.at(name)).unwrap_or_default().trim_ascii().to_string()
    }
}

fn never() -> Stop {
    Rc::new(|| false)
}

/// Whether the process of this number is still there.
fn lives(id: &str) -> bool {
    Command::new("kill").args(["-0", id]).stderr(Stdio::null()).status().expect("asked").success()
}

#[test]
fn a_python_is_found_where_it_is_said_to_be_and_nowhere_else() {
    let desk = Desk::default();
    let made = Made::new("");
    let found = made.found(&desk);
    assert_eq!(found.version, "Python 3.99.1");
    assert_eq!(found.command, [made.at("python").display().to_string()]);
    assert_eq!(desk.python("/no/such/python"), None);
    // One of another age, one that fails, and one that never answers are none.
    for (name, says) in [("two", "echo 'Python 2.7.18'"), ("fails", "echo 'Python 3.1'; exit 2"), ("hangs", "sleep 30")]
    {
        let file = made.at(name);
        program(&file, &format!("#!/bin/sh\n{says}\n"));
        let begun = Instant::now();
        assert_eq!(desk.python(&file.display().to_string()), None, "{name}");
        assert!(begun.elapsed() < Duration::from_secs(8), "{name}");
    }
}

#[test]
fn what_it_lacks_and_what_it_trains_on_are_asked_of_it() {
    let desk = Desk::default();
    let made = Made::new(
        r#"case "$1$2" in
-c*) echo 'a word of its own'; echo '{"torch": false, "numpy": true, "onnx": true, "onnxruntime": false}';;
-mmapper_train.hardware) echo "$PYTHONPATH" > ../../path; ls mapper_train > ../../files; echo '{"device":"cpu","device_name":"Made up","memory_bytes":8,"cpu_cores":4,"torch":"9","steps_per_s":2.5}'; echo 'later';;
esac"#,
    );
    let found = made.found(&desk);
    assert_eq!(desk.missing(&found), Ok(vec!["torch", "onnxruntime"]));
    let probe = desk.probe(&found, &made.at("home")).expect("measured");
    assert_eq!((probe.device.as_str(), probe.cpu_cores), ("cpu", 4));
    // It runs in the folder the package was laid out in, which its modules are found in.
    let path = made.read("path");
    let dir = path.split(':').next().expect("a folder");
    assert_eq!(Path::new(dir).parent(), Some(made.at("home").as_path()));
    let names: Vec<&str> = files::PACKAGE.iter().map(|(name, _)| *name).collect();
    assert_eq!(made.read("files").lines().collect::<Vec<_>>(), names);
    let silent = Made::new("echo 'no such module' >&2; exit 1");
    let found = silent.found(&desk);
    assert_eq!(desk.missing(&found), Err("Python could not be asked what it has: no such module".to_string()));
    let why = desk.probe(&found, &silent.at("home")).expect_err("it said nothing");
    assert_eq!(why, "The probe said nothing it could read: no such module");
}

#[test]
fn a_round_is_told_as_it_goes_and_ends_as_it_says() {
    let desk = Desk::default();
    let made = Made::new(
        r#"echo "$@" > ../../asked
echo '{"event":"start","tier":"S","records_train":9,"records_val":1,"skipped":0}'
echo 'words of another library'
echo '{"event":"step","step":20,"loss":1.5}'
echo '{"event":"done","checkpoint":"c.pt","step":20,"finished":true,"stopped":false}'"#,
    );
    let (last, heard) = made.train(&desk, true, &never());
    let Some(TrainEvent::Done(done)) = &last else { panic!("{last:?}") };
    assert!(done.finished && !done.stopped);
    assert_eq!(heard.len(), 4, "{heard:?}");
    let asked = made.read("asked");
    assert!(asked.starts_with("-m mapper_train.train --data ") && asked.ends_with(" --resume"), "{asked}");
    assert!(asked.contains(" --tier S --config {"), "{asked}");
    let (_, _) = made.train(&desk, false, &never());
    assert!(!made.read("asked").contains("--resume"));
}

#[test]
fn a_round_that_dies_says_the_last_it_said_was_wrong() {
    let desk = Desk::default();
    let made = Made::new("i=0; while [ $i -lt 90 ]; do echo \"line $i\" >&2; i=$((i+1)); done; exit 3");
    let (last, _) = made.train(&desk, false, &never());
    assert_eq!(last, Some(TrainEvent::Failed("line 86 line 87 line 88 line 89".to_string())));
    let quiet = Made::new("exit 3");
    assert_eq!(quiet.train(&desk, false, &never()).0, Some(TrainEvent::Failed("exit code 3".to_string())));
    let nothing = Made::new("exit 0");
    assert_eq!(nothing.train(&desk, false, &never()).0, None, "it never said it was done");
    // Its own word of a failure is the one that counts.
    let said = Made::new("echo '{\"event\":\"error\",\"message\":\"no records\"}'; echo 'a trace' >&2; exit 1");
    assert_eq!(said.train(&desk, false, &never()).0, Some(TrainEvent::Failed("no records".to_string())));
}

/// A trainer that goes on until its stop file is there, and then says so.
const PAUSES: &str = r#"out=""; while [ $# -gt 0 ]; do [ "$1" = --out ] && out="$2"; shift; done
echo $$ > ../../id
echo '{"event":"step","step":1,"loss":1.0}'
while [ ! -f "$out/stop" ]; do sleep 0.02; done
rm "$out/stop"
echo '{"event":"done","checkpoint":"c.pt","finished":false,"stopped":true}'"#;

#[test]
fn a_round_asked_to_stop_is_paused_by_its_file_within_a_second() {
    quick(Duration::from_secs(1), paused);
}

/// How long the whole round took.
fn paused() -> Duration {
    let desk = Desk::default();
    let made = Made::new(PAUSES);
    let begun = Instant::now();
    let id = made.at("id");
    let stop: Stop = Rc::new(move || id.exists());
    let (last, _) = made.train(&desk, false, &stop);
    let Some(TrainEvent::Done(done)) = &last else { panic!("{last:?}") };
    assert!(done.stopped && !done.finished);
    let took = begun.elapsed();
    assert!(!lives(&made.read("id")));
    took
}

#[test]
fn closing_the_app_leaves_none_behind() {
    // One that stops when it is asked, and one that does not, with a program of its own under it.
    let deaf = "echo $$ > ../../id; sleep 300 & echo $! > ../../under; wait";
    for (does, within) in [(PAUSES, 1), (deaf, 5)] {
        let desk = Desk::default();
        let made = Made::new(does);
        std::thread::scope(|scope| {
            let round = scope.spawn(|| made.train(&desk, false, &never()).0);
            while made.read("id").is_empty() || (does == deaf && made.read("under").is_empty()) {
                std::thread::sleep(Duration::from_millis(5));
            }
            let begun = Instant::now();
            desk.close();
            assert!(begun.elapsed() < Duration::from_secs(within), "{:?}", begun.elapsed());
            assert!(!lives(&made.read("id")), "it is gone when the app is told it may end");
            let last = round.join().expect("told");
            assert!(matches!(last, Some(TrainEvent::Done(done)) if done.stopped), "it goes on from its checkpoint");
        });
        if does == deaf {
            let under = made.read("under");
            let begun = Instant::now();
            while lives(&under) && begun.elapsed() < Duration::from_secs(2) {
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(!lives(&under), "nor what it had started");
        }
        // And none is begun after it.
        assert!(desk.missing(&made.found(&desk)).is_err());
    }
}

#[test]
fn the_package_is_the_repository_s_and_is_put_right_when_it_is_not() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools/mapper-train/mapper_train");
    let mut names: Vec<String> = fs::read_dir(&source)
        .expect("the package")
        .filter_map(|file| file.ok()?.file_name().into_string().ok())
        .filter(|name| Path::new(name).extension().is_some_and(|ext| ext == "py"))
        .collect();
    names.sort();
    assert_eq!(names, files::PACKAGE.iter().map(|(name, _)| *name).collect::<Vec<_>>(), "every file of it is taken in");
    let home = tempfile::tempdir().expect("a folder");
    let dir = files::install(home.path()).expect("laid out");
    assert_eq!(dir.parent(), Some(home.path()));
    assert_eq!(dir.file_name().map(std::ffi::OsStr::len), Some(12));
    let file = dir.join("mapper_train/train.py");
    fs::write(&file, "print('not the trainer')").expect("written");
    assert_eq!(files::install(home.path()).expect("again"), dir);
    assert_eq!(fs::read(&file).expect("there"), fs::read(source.join("train.py")).expect("there"));
}

#[test]
fn an_export_is_what_it_says_last() {
    let desk = Desk::default();
    let good = r#"echo "$@" > ../../asked; echo 'a warning'; echo '{"event":"exported","ok":true,"vocab_hash":"ab","heads":"x,y","tier":"S","bytes":2048}'"#;
    let made = Made::new(good);
    let said = made.helper(&desk).export("c.pt", "net-1.onnx");
    assert!(said.ok && said.heads == ["x", "y"] && said.bytes == 2048, "{said:?}");
    assert_eq!(made.read("asked"), "-m mapper_train.export --checkpoint c.pt --out net-1.onnx");
    let bad = Made::new("echo 'no space left' >&2; exit 1");
    let said = bad.helper(&desk).export("c.pt", "net-1.onnx");
    assert_eq!((said.ok, said.error.as_str()), (false, "no space left"));
}
