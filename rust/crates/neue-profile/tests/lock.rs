//! The folder's lock between processes, and between this and Java's (`InstanceLock.kt`).

use std::env;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use neue_profile::{DataRoot, lock};

const HOLDER: &str = "NEUE_LOCK_HOLDER";

fn root(dir: &Path) -> DataRoot {
    DataRoot::open_at(&dir.join("preview")).expect("a folder of the preview's own")
}

/// Not a test of its own: the other process, which says what it got and keeps it until its input ends.
#[test]
#[ignore = "the other tests run it as a process of its own"]
fn the_other_process() {
    let folder = env::var(HOLDER).expect("run by a test");
    let held = root(Path::new(&folder)).hold(Duration::ZERO).expect("asked");
    println!("\n{}", if held.is_some() { "taken" } else { "held" });
    let _ = std::io::stdin().lines().count();
}

/// `command` started, and the word it says.
fn said(mut command: Command) -> (Child, String) {
    let mut child =
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("a process");
    let out = BufReader::new(child.stdout.take().expect("its words"));
    let word = out.lines().map_while(Result::ok).find(|line| line == "taken" || line == "held");
    (child, word.expect("one of the two words"))
}

fn another(dir: &Path) -> (Child, String) {
    let mut command = Command::new(env::current_exe().expect("this program"));
    command.args(["--exact", "the_other_process", "--ignored", "--nocapture"]).env(HOLDER, dir);
    said(command)
}

fn ended(mut child: Child) {
    drop(child.stdin.take());
    child.wait().expect("ended");
}

#[test]
fn one_process_holds_the_folder_and_the_next_gets_it_when_that_one_ends() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = root(dir.path());
    let (child, word) = another(dir.path());
    assert_eq!(word, "taken");
    assert!(root.hold(Duration::ZERO).expect("asked").is_none(), "another has it");
    assert_eq!(another(dir.path()).1, "held");

    // Ended the hard way, as a crash ends it: the system lets the lock go.
    let mut child = child;
    child.kill().expect("killed");
    child.wait().expect("ended");
    let mine = root.hold(lock::WAIT).expect("asked").expect("free again");
    let (child, word) = another(dir.path());
    assert_eq!(word, "held");
    ended(child);
    drop(mine);
    let (child, word) = another(dir.path());
    assert_eq!(word, "taken");
    ended(child);
}

/// Java, when this machine has one: `NEUE_NEEDS_JAVA` makes its absence a failure, for CI.
fn java() -> Option<PathBuf> {
    let homes = ["JAVA_HOME", "JAVA_HOME_21_X64", "JAVA_HOME_21_arm64"];
    let mut found: Vec<PathBuf> =
        homes.iter().filter_map(env::var_os).map(|h| Path::new(&h).join("bin/java")).collect();
    found.push(PathBuf::from("java"));
    let java =
        found.into_iter().find(|java| Command::new(java).arg("-version").output().is_ok_and(|o| o.status.success()));
    assert!(java.is_some() || env::var_os("NEUE_NEEDS_JAVA").is_none(), "no java, and it was asked for");
    java
}

#[test]
fn java_s_lock_and_this_one_keep_each_other_out() {
    let Some(java) = java() else {
        println!("no java here: not tried");
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = root(dir.path());
    let holds = || {
        let mut command = Command::new(&java);
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/Holds.java");
        command.arg(source).arg(root.file_path(lock::FILE).expect("its path"));
        said(command)
    };
    let (child, word) = holds();
    assert_eq!(word, "taken");
    assert!(root.hold(Duration::ZERO).expect("asked").is_none(), "Java has it");
    ended(child);
    let mine = root.hold(lock::WAIT).expect("asked").expect("Java let it go");
    let (child, word) = holds();
    assert_eq!(word, "held", "Java sees this one");
    ended(child);
    drop(mine);
}
