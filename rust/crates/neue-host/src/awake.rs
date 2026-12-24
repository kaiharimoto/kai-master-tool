//! Keeping the desk awake while something long runs (`platform/KeepAwake.jvm.kt`): the system is asked not to sleep, the screen
//! may. The asking is a program of the system's own that holds the request and ends with the app, so nothing is left held by an
//! app that died: `caffeinate` on a Mac, `systemd-inhibit` on Linux, and on Windows a PowerShell that asks for it, since
//! asking needs what this workspace's own code may not write.
//!
//! In Kotlin a Heavy Swarm campaign holds it, and nothing else does; here it waits for that page. A phone or tablet holds none.

use std::io::{BufRead as _, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use neue_core::ydk::deck_exports;

/// How long Windows has to say it took the request.
const TAKES: Duration = Duration::from_secs(20);
/// What the PowerShell says once Windows took it.
const HELD: &str = "HELD";
/// Who asks, as the system shows it.
const WHO: &str = neue_core::edition::NAME;

/// A system it can be asked of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Desk {
    /// Windows.
    Windows,
    /// The Mac.
    Mac,
    /// Linux with systemd.
    Linux,
}

/// The system this was built for; none where nothing is ever held.
pub const HERE: Option<Desk> = if cfg!(target_os = "windows") {
    Some(Desk::Windows)
} else if cfg!(target_os = "macos") {
    Some(Desk::Mac)
} else if cfg!(target_os = "linux") {
    Some(Desk::Linux)
} else {
    None
};

/// The program that holds it on `desk` for as long as the process `pid` lives, because of `why`: its name and its arguments.
pub fn asks(desk: Desk, pid: u32, why: &str) -> (&'static str, Vec<String>) {
    let words = |words: &[&str]| words.iter().map(ToString::to_string).collect::<Vec<_>>();
    match desk {
        Desk::Windows => {
            let script = encoded(&keep_awake(pid));
            let mut asks = words(&["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand"]);
            asks.push(script);
            ("powershell", asks)
        }
        Desk::Mac => ("caffeinate", words(&["-i", "-w", &pid.to_string()])),
        Desk::Linux => {
            let (who, why) = (format!("--who={WHO}"), format!("--why={why}"));
            let holds =
                ["--what=idle:sleep", &who, &why, "--mode=block", "tail", &format!("--pid={pid}"), "-f", "/dev/null"];
            ("systemd-inhibit", words(&holds))
        }
    }
}

/// `WinScripts.keepAwake`: `ES_CONTINUOUS | ES_SYSTEM_REQUIRED` held while the process lives, and said once it is.
fn keep_awake(pid: u32) -> String {
    format!(
        "Add-Type -Name P -Namespace W -MemberDefinition '[DllImport(\"kernel32.dll\")] public static extern uint \
         SetThreadExecutionState(uint e);'; if ([W.P]::SetThreadExecutionState([uint32]2147483649) -eq 0) {{ exit 1 }}; \
         Write-Output '{HELD}'; [Console]::Out.Flush(); while (Get-Process -Id {pid} -ErrorAction SilentlyContinue) {{ \
         Start-Sleep 30 }}"
    )
}

/// `WinScripts.encode`: UTF-16, the low byte first, in Base64, so no rule of the command line's quotes can change it.
fn encoded(script: &str) -> String {
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    deck_exports::base64(&bytes)
}

/// The request, while it is held. Let go of, it is given back.
#[derive(Debug, Default)]
pub struct KeepAwake {
    child: Option<Child>,
}

impl KeepAwake {
    /// Whether it is held now.
    pub fn held(&mut self) -> bool {
        self.child.as_mut().is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }

    /// The system asked to stay awake because of `why`. It may take Windows seconds to say it does, so this is never called on
    /// the window's thread.
    ///
    /// # Errors
    ///
    /// Why it could not be, in words for the person.
    pub fn hold(&mut self, why: &str) -> Result<(), String> {
        if self.held() {
            return Ok(());
        }
        let desk = HERE.ok_or("This system has no way to stay awake that the app knows.")?;
        let (program, args) = asks(desk, std::process::id(), why);
        self.begin(desk, program, &args)
    }

    fn begin(&mut self, desk: Desk, program: &str, args: &[String]) -> Result<(), String> {
        self.release();
        let says = if desk == Desk::Windows { Stdio::piped() } else { Stdio::null() };
        let mut command = Command::new(program);
        command.args(args).stdin(Stdio::null()).stdout(says).stderr(Stdio::null());
        // A program of the console's, started by one with none, is given a black window of its own, which whoever closes ends
        // the request with (B542). `CREATE_NO_WINDOW`, as Java starts it.
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        let mut child = command.spawn().map_err(|error| match desk {
            Desk::Linux => "systemd-inhibit is not on this computer: it may sleep meanwhile.".to_string(),
            _ => format!("It could not be held: {error}"),
        })?;
        if let Some(says) = child.stdout.take() {
            // Until Windows took the request nothing is held, whatever was started.
            let (said, hears) = channel();
            let listens = move || {
                let mut lines = BufReader::new(says).lines().map_while(Result::ok);
                let _ = said.send(lines.any(|line| neue_core::kotlin::trim(&line) == HELD));
            };
            let listening = thread::Builder::new().name("keep awake".into()).spawn(listens).is_ok();
            if !(listening && hears.recv_timeout(TAKES) == Ok(true)) {
                end(child);
                return Err("Windows did not take the request to stay awake: it may sleep meanwhile.".to_string());
            }
        }
        self.child = Some(child);
        Ok(())
    }

    /// It may sleep again.
    pub fn release(&mut self) {
        if let Some(child) = self.child.take() {
            end(child);
        }
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        self.release();
    }
}

/// Ended and waited for, so nothing of it is left.
fn end(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_system_is_asked_by_a_program_of_its_own_that_ends_with_the_app() {
        let here = match std::env::consts::OS {
            "windows" => Some(Desk::Windows),
            "macos" => Some(Desk::Mac),
            "linux" => Some(Desk::Linux),
            _ => None,
        };
        assert_eq!(HERE, here);
        assert_eq!(asks(Desk::Mac, 7, "x"), ("caffeinate", vec!["-i".into(), "-w".into(), "7".into()]));
        let (program, args) = asks(Desk::Linux, 7, "A campaign is running");
        assert_eq!(
            (program, args.join("|").as_str()),
            (
                "systemd-inhibit",
                "--what=idle:sleep|--who=Neue (Rust preview)|--why=A campaign is running|--mode=block|tail|--pid=7|-f|/dev/null"
            )
        );
        let (program, args) = asks(Desk::Windows, 7, "x");
        assert_eq!((program, args.len(), args[4].as_str()), ("powershell", 6, "-EncodedCommand"));
        assert!(args[5].starts_with("QQBkAGQALQBUAHkAcABlACAA") && args[5].len() % 4 == 0, "{}", args[5]);
        // Word for word as `WinScripts.keepAwake(7)`: no one else reads it until Windows does.
        assert_eq!(
            keep_awake(7),
            "Add-Type -Name P -Namespace W -MemberDefinition '[DllImport(\"kernel32.dll\")] public static extern uint SetThreadExecutionState(uint e);'; if ([W.P]::SetThreadExecutionState([uint32]2147483649) -eq 0) { exit 1 }; Write-Output 'HELD'; [Console]::Out.Flush(); while (Get-Process -Id 7 -ErrorAction SilentlyContinue) { Start-Sleep 30 }"
        );
    }

    #[test]
    fn a_script_is_sent_as_powershell_reads_it() {
        assert_eq!(["", "A", "AB", "ABC", "\u{e9}"].map(encoded), ["", "QQA=", "QQBCAA==", "QQBCAEMA", "6QA="]);
    }

    /// Held by a program that stays, given back at once, and never thought held by one that is gone.
    #[cfg(unix)]
    #[test]
    fn it_is_held_while_its_program_lives_and_given_back_when_let_go() {
        let sh = |script: &str| vec!["-c".to_string(), script.to_string()];
        let mut awake = KeepAwake::default();
        assert!(!awake.held());
        awake.begin(Desk::Linux, "/bin/sh", &sh("exec sleep 60")).expect("begun");
        assert!(awake.held());
        let first = awake.child.as_ref().expect("one").id();
        awake.hold("x").expect("held already");
        assert_eq!(awake.child.as_ref().expect("one").id(), first, "asked for once");
        awake.release();
        assert!(!awake.held());
        awake.release();
        awake.begin(Desk::Mac, "/bin/sh", &sh("exit 0")).expect("begun");
        let until = std::time::Instant::now() + Duration::from_secs(20);
        while awake.held() {
            assert!(std::time::Instant::now() < until, "a program that ended holds nothing");
            thread::sleep(Duration::from_millis(5));
        }
        let missing = awake.begin(Desk::Linux, "/no/such/program", &[]).expect_err("none");
        assert_eq!(missing, "systemd-inhibit is not on this computer: it may sleep meanwhile.");
        // As Windows: held once it says so, and not where it ends without a word.
        awake.begin(Desk::Windows, "/bin/sh", &sh("echo; echo ' HELD '; exec sleep 60")).expect("said");
        assert!(awake.held());
        assert!(awake.begin(Desk::Windows, "/bin/sh", &sh("echo no")).is_err());
        assert!(!awake.held());
    }

    /// Let go of, refused, or the app's part of it gone: the program is ended with it, or the computer never sleeps again.
    #[cfg(target_os = "linux")]
    #[test]
    fn no_program_is_left_holding_it() {
        let runs = |pid: &str| std::path::Path::new("/proc").join(pid).exists();
        let held = |awake: &KeepAwake| awake.child.as_ref().expect("one").id().to_string();
        let sleeps = ["-c".to_string(), "exec sleep 60".to_string()];
        let mut awake = KeepAwake::default();
        awake.begin(Desk::Linux, "/bin/sh", &sleeps).expect("begun");
        let first = held(&awake);
        assert!(runs(&first));
        awake.begin(Desk::Linux, "/bin/sh", &sleeps).expect("begun again");
        let second = held(&awake);
        assert!(!runs(&first) && runs(&second));
        awake.release();
        assert!(!runs(&second));
        awake.begin(Desk::Linux, "/bin/sh", &sleeps).expect("begun");
        let third = held(&awake);
        drop(awake);
        assert!(!runs(&third));
        // One that closes its words without the one waited for, and stays.
        let dir = tempfile::tempdir().expect("a folder");
        let pid = dir.path().join("pid");
        let stays = format!("echo $$ > '{}'; echo no; exec sleep 60 > /dev/null", pid.display());
        let refused = KeepAwake::default().begin(Desk::Windows, "/bin/sh", &["-c".to_string(), stays]);
        assert!(refused.is_err());
        let pid = std::fs::read_to_string(pid).expect("it ran");
        assert!(!runs(neue_core::kotlin::trim(&pid)));
    }
}
