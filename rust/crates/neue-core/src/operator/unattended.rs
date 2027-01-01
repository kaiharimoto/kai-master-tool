//! `core/operator/Unattended.kt`: updates with a way back: the scripts that install a new build once this one has quit and put
//! the kept one back when it never says it is alive, the log they and the app write, the crash rules, and what keeps Neue
//! running. Text alone: nothing here is run.
//!
//! Parity lanes: `operator-scripts`, and `crash-loop` for [`crash_loop`].

use super::operator_log::OperatorAlive;
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::kotlinx::Map;
use crate::update::AppVersion;
use crate::update::mac_install::{self, quote};

/// `ALIVE_SECONDS`: how long a new build has to say it is alive.
pub const ALIVE_SECONDS: i32 = 120;
/// `SERVER_SECONDS`: how long when its server must open too.
pub const SERVER_SECONDS: i32 = 180;
/// `CRASHES_TO_ROLL_BACK`.
pub const CRASHES_TO_ROLL_BACK: usize = 3;
/// `CRASH_WINDOW_MS`.
pub const CRASH_WINDOW_MS: i64 = 60 * 60 * 1000;
/// `UPDATES`: the folder of kept installers.
pub const UPDATES: &str = "updates";
/// `LOG`.
pub const LOG: &str = "update.log";
/// `KEEP`: installers kept.
pub const KEEP: usize = 3;
/// `INSTALLING`.
pub const INSTALLING: &str = "installing";
/// `ALIVE`.
pub const ALIVE: &str = "alive";
/// `INSTALLED`: the installer ended well; no outcome yet.
pub const INSTALLED: &str = "installed";
/// `ROLLED_BACK`.
pub const ROLLED_BACK: &str = "rolled back";
/// `FAILED`.
pub const FAILED: &str = "failed";
/// `STARTED`.
pub const STARTED: &str = "started";
const STEP: i32 = 5;

/// `aliveSeconds(server)`.
#[must_use]
pub fn alive_seconds(server: bool) -> i32 {
    if server { SERVER_SECONDS } else { ALIVE_SECONDS }
}

/// `needsServer(operatorOn, before)`: whether the check asks for the server too: it was on and open before the update.
#[must_use]
pub fn needs_server(operator_on: bool, before: Option<&OperatorAlive>) -> bool {
    operator_on && before.is_some_and(|a| a.server_at > 0)
}

/// `Outcome`: one outcome of an update, read back from the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Which.
    pub word: &'static str,
    /// Of which version.
    pub version: String,
    /// The line that says so.
    pub line: String,
}

/// `outcomes(log)`: every outcome, the oldest first.
#[must_use]
pub fn outcomes(log: Option<&str>) -> Vec<Outcome> {
    kotlin::lines(log.unwrap_or_default()).into_iter().filter_map(outcome).collect()
}

/// `last(log)`.
#[must_use]
pub fn last(log: Option<&str>) -> Option<Outcome> {
    outcomes(log).pop()
}

fn outcome(line: &str) -> Option<Outcome> {
    [ROLLED_BACK, INSTALLING, ALIVE, FAILED, STARTED].into_iter().find_map(|word| {
        let found = Regex::new(&format!(r"(^|\s){word} (\S+)"), false).find(line)?;
        Some(Outcome { word, version: found.group(2).to_string(), line: kotlin::trim(line).to_string() })
    })
}

/// `startedLine(version, at)`: what a new build writes at its first start after an update.
#[must_use]
pub fn started_line(version: &str, at: i64) -> String {
    format!("{STARTED} {version} at {at}")
}

/// `firstStart(log, version)`: whether a version was just installed and has not said it started.
#[must_use]
pub fn first_start(log: Option<&str>, version: &str) -> bool {
    let mine = outcomes(log).into_iter().rfind(|o| o.version == version);
    mine.is_some_and(|o| o.word == INSTALLING || o.word == ALIVE)
}

/// `startedAt(log, version)`: when a version first started after its update.
#[must_use]
pub fn started_at(log: Option<&str>, version: &str) -> Option<i64> {
    let start = format!("{STARTED} {version} at ");
    let line = kotlin::lines(log.unwrap_or_default()).into_iter().rfind(|l| kotlin::trim(l).starts_with(&start))?;
    kotlin::to_long_or_null(kotlin::trim(line.rsplit_once(" at ").map_or(line, |(_, at)| at)))
}

/// `crashRollback(startedAt, version, crashes)`: whether so many crashes of a version within an hour of its first start put the
/// one before back. Each crash is its time and its version.
#[must_use]
pub fn crash_rollback(started_at: Option<i64>, version: &str, crashes: &[(i64, String)]) -> bool {
    let Some(from) = started_at else { return false };
    let soon = |at: i64| at >= from && at.wrapping_sub(from) <= CRASH_WINDOW_MS;
    crashes.iter().filter(|(at, v)| v == version && soon(*at)).count() >= CRASHES_TO_ROLL_BACK
}

/// `keptName(version, extension)`.
#[must_use]
pub fn kept_name(version: &str, extension: &str) -> String {
    format!("neue-master-tool-{version}.{extension}")
}

/// `keptVersion(name)`: the version a kept installer is for.
#[must_use]
pub fn kept_version(name: &str) -> Option<String> {
    let kept = Regex::new(r"^neue-master-tool-(\d+\.\d+\.\d+)(-[a-z0-9]+)?\.(msi|dmg|deb)$", false);
    kept.find(name).map(|m| m.group(1).to_string())
}

/// `HOLD`: the word in the quit file while a script runs, so the keeper starts nothing in the middle of it.
pub const HOLD: &str = mac_install::HOLD;
/// `HOLD_MINUTES`: a hold older than this is stale.
pub const HOLD_MINUTES: i32 = 30;
/// `SHUTDOWN_MINUTES`: a quit written this long before a Mac started, or less, is taken for its shutdown's.
pub const SHUTDOWN_MINUTES: i32 = 5;
/// `WAIT_CEILING`: the longest a script waits for the old process, in seconds.
pub const WAIT_CEILING: i32 = 60;

/// What Windows Installer ends with when it installed, and is owed a restart: something the app has was held open by another program
/// and takes its new shape then (`ERROR_SUCCESS_REBOOT_REQUIRED`).
const RESTART_OWED: i32 = 3010;

/// A wait in a Windows script. Never `timeout`, which ends at once where a script has no console: `ping` waits about a second
/// between echoes.
fn pause(seconds: i32) -> String {
    format!("ping -n {} 127.0.0.1 >nul", seconds + 1)
}

/// A value inside a `set "NAME=value"` line: `%` doubled, so that nothing expands it.
fn cmd_value(v: &str) -> String {
    v.replace('%', "%%").replace('"', "")
}

/// `forcedLine(pid)`: the log's line for a forced end; no outcome's word.
#[must_use]
pub fn forced_line(pid: i64) -> String {
    format!("waited {WAIT_CEILING} s for the old process {pid} to end: ended it by force")
}

/// `windowsBegins(path)`: the words a script is begun by on Windows, and the folder it is begun in, none for the app's own. By its
/// name in its own folder, since a folder's name may hold what the shell reads as its own; on a server by its whole path, since the
/// shell cannot stand there. `/d`: nothing the computer has set to run in every shell runs first.
#[must_use]
pub fn windows_begins(path: &str) -> ([String; 4], Option<&str>) {
    let words = |script: String| ["cmd".to_string(), "/d".to_string(), "/c".to_string(), script];
    match path.rfind('\\') {
        Some(at) if !path.starts_with("\\\\") => (words(format!(".\\{}", &path[at + 1..])), Some(&path[..=at])),
        _ => (words(path.to_string()), None),
    }
}

/// A program's file name, as the system lists it.
fn image_of(exe: &str) -> &str {
    exe.rsplit(['\\', '/']).next().unwrap_or(exe)
}

/// Holds the keeper off, unless the person's own quit is there already.
const HOLD_LINE: &str = "if not exist \"%QUIT%\" (>\"%QUIT%\" echo update)";
/// Lets the hold go: only the script's own word.
const RELEASE_LINE: &str = "findstr /X /C:\"update\" <\"%QUIT%\" >nul 2>&1 && del /q \"%QUIT%\"";

/// A Windows script's first lines: the system's own folder to stand in, and what follows read as UTF-8 and not by the computer's
/// old code page, by which a folder with an accent in its name is another.
const WINDOWS_HEAD: &str = "@echo off\ncd /d \"%SystemRoot%\"\nchcp 65001 >nul\nsetlocal\n";

/// A Windows script, a line at a time.
struct Cmd(String);

impl Cmd {
    /// Its first lines: each name set to its value, and the keeper held off.
    fn new(set: &[(&str, &str)]) -> Self {
        let mut out = Self(WINDOWS_HEAD.to_string());
        for (name, value) in set {
            out.set(name, value);
        }
        out.line(HOLD_LINE);
        out
    }

    fn line(&mut self, line: &str) {
        self.0 += line;
        self.0.push('\n');
    }

    fn set(&mut self, name: &str, value: &str) {
        self.line(&format!("set \"{name}={}\"", cmd_value(value)));
    }

    fn say(&mut self, indent: &str, words: &str) {
        self.line(&format!("{indent}>>\"%LOG%\" echo %DATE% %TIME% {words}"));
    }

    /// Waits for a process to end, a second a turn, then ends it by force and says so. A process is known by its number and its
    /// program's name together, when that is known: a number given again to another program is never waited on, or ended.
    fn wait(&mut self, pid: i64, image: Option<&str>) {
        let image = image.map(cmd_value);
        self.line("set /a WAITED=0");
        self.line(":wait");
        // Found by its number in what is left of the list: `tasklist` cuts a name at 25 letters.
        let named = image.as_ref().map(|i| format!(" /FI \"IMAGENAME eq {i}\"")).unwrap_or_default();
        self.line(&format!("tasklist /FI \"PID eq {pid}\"{named} /NH | findstr /R /C:\" {pid} \" >nul || goto gone"));
        self.line(&format!("if %WAITED% GEQ {WAIT_CEILING} goto force"));
        self.line(&pause(1));
        self.line("set /a WAITED+=1");
        self.line("goto wait");
        self.line(":force");
        self.say("", &forced_line(pid));
        self.line(&match &image {
            Some(i) => format!("taskkill /F /FI \"PID eq {pid}\" /FI \"IMAGENAME eq {i}\" >nul 2>&1"),
            None => format!("taskkill /PID {pid} /F >nul 2>&1"),
        });
        self.line(&pause(1));
        self.line(":gone");
    }

    fn msi(&mut self, how: &str, name: &str) {
        self.line(&format!("start \"\" /wait msiexec {how} \"%{name}%\" /passive /norestart"));
    }

    fn start(&mut self, indent: &str) {
        self.line(&format!("{indent}{START}"));
    }

    fn end(mut self) -> String {
        self.line(RELEASE_LINE);
        self.line("endlocal");
        self.0
    }
}

/// The program begun, as Kotlin's scripts do it: once, whether Windows took it or not.
const START: &str = "start \"\" \"%EXE%\"";
/// How often a script asks Windows to begin the program, about a second apart, before it says that it did not.
const OPENINGS: i32 = 30;

/// A Windows script as this app runs it, otherwise than Kotlin's on purpose (B1646, the lead's word, 1 January 2027): Windows turns a
/// program away now and then in the moment after an installer, and a script that asks once ends with nothing open. This one asks again,
/// and its log says so.
#[must_use]
pub fn windows_opens(script: &str) -> String {
    let mut out = Cmd(script.replace(&format!("{START}\n"), "call :open\n"));
    out.line("exit /b");
    out.line(":open");
    out.line("set /a ASKED=1");
    out.line(":asks");
    // A program that is not there at all would be said in a box, which waits for somebody.
    out.line(&format!("if exist \"%EXE%\" {START} && goto opened"));
    out.line(&format!("if %ASKED% GEQ {OPENINGS} goto unopened"));
    out.line(&pause(1));
    out.line("set /a ASKED+=1");
    out.line("goto asks");
    out.line(":opened");
    out.line("if %ASKED% GTR 1 >>\"%LOG%\" echo %DATE% %TIME% Windows opened it when asked %ASKED% times");
    out.line("exit /b");
    out.line(":unopened");
    out.say("", "Windows did not open it, asked %ASKED% times: open it yourself");
    out.line("exit /b");
    out.0
}

/// An update on Windows ([`windows`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowsUpdate<'a> {
    /// The new build's installer.
    pub new_msi: &'a str,
    /// The kept installer of the build it replaces.
    pub kept_msi: Option<&'a str>,
    /// The program.
    pub exe: &'a str,
    /// The file it says it is alive in.
    pub alive: &'a str,
    /// The new version.
    pub version: &'a str,
    /// The one it replaces.
    pub from: &'a str,
    /// The update log.
    pub log: &'a str,
    /// This process.
    pub pid: i64,
    /// The quit file.
    pub quit: &'a str,
    /// Whether the server must open too.
    pub server: bool,
}

/// `windows(…)`: waits for this process, installs in place, starts the new build and waits for it to name its version; if it
/// never does, puts the kept build back. Every outcome is a line of the log.
#[must_use]
pub fn windows(u: &WindowsUpdate<'_>) -> String {
    update(u, false)
}

/// The same as this app runs it, otherwise than Kotlin's on purpose (the lead's word, 25 December 2026): an installer that ended with
/// [`RESTART_OWED`] did install, and the log says that a restart is owed. Kotlin's takes any code for a failure, and says that the
/// version before it stays. And it takes the new build out again only while the kept installer is there.
#[must_use]
pub fn windows_owing(u: &WindowsUpdate<'_>) -> String {
    update(u, true)
}

fn update(u: &WindowsUpdate<'_>, ours: bool) -> String {
    let WindowsUpdate { version, from, .. } = u;
    let seconds = alive_seconds(u.server);
    // Alive is the version, and when the server must open its stamp too, above nought.
    let mut said = format!("findstr /C:\"\\\"{version}\\\"\" <\"%ALIVE%\" >nul 2>&1");
    let late = if u.server {
        said += " && findstr /R /C:\"\\\"serverAt\\\":[1-9]\" <\"%ALIVE%\" >nul 2>&1";
        format!("its server did not open within {seconds} s")
    } else {
        format!("it did not say it was alive within {seconds} s")
    };
    let mut s = Cmd::new(&[
        ("NEW", u.new_msi),
        ("KEPT", u.kept_msi.unwrap_or_default()),
        ("EXE", u.exe),
        ("ALIVE", u.alive),
        ("LOG", u.log),
        ("QUIT", u.quit),
    ]);
    s.say("", &mac_install::waiting_line(version, from));
    s.wait(u.pid, Some(image_of(u.exe)));
    s.say("", &format!("{INSTALLING} {version} over {from}"));
    s.line("del /q \"%ALIVE%\" 2>nul");
    s.msi("/i", "NEW");
    let (code, owed) = if ours { ("%ENDED%", "%OWED%") } else { ("%ERRORLEVEL%", "") };
    if ours {
        s.line("set \"ENDED=%ERRORLEVEL%\"");
        s.line("set \"OWED=\"");
        s.line(&format!(
            "if \"%ENDED%\"==\"{RESTART_OWED}\" set \"OWED= (Windows is owed a restart: a file was held open)\""
        ));
        s.line(&format!("if \"%ENDED%\"==\"{RESTART_OWED}\" set \"ENDED=0\""));
        s.line("if not \"%ENDED%\"==\"0\" (");
    } else {
        s.line("if errorlevel 1 (");
    }
    s.say("  ", &format!("{FAILED} {version}: the installer ended with code {code}, so {from} stays"));
    s.start("  ");
    s.line("  goto end");
    s.line(")");
    s.say("", &format!("{INSTALLED} {version}, starting it{owed}"));
    s.start("");
    s.line(&format!("for /L %%i in (1,1,{}) do (", seconds / STEP));
    s.line(&format!("  {}", pause(STEP)));
    s.line(&format!("  {said} && goto ok"));
    s.line(")");
    // The new build deleted the hold as it started: held again before it is ended and the kept one goes back.
    s.line(HOLD_LINE);
    s.line(&format!("taskkill /IM \"{}\" /F >nul 2>&1", image_of(u.exe)));
    // Ours looks for it as well: the new build is never taken out with nothing to put in its place.
    s.line(if ours { "if not exist \"%KEPT%\" (" } else { "if \"%KEPT%\"==\"\" (" });
    s.say("  ", &format!("{FAILED} {version}: {late}, and no installer of {from} was kept to put back"));
    s.line("  goto end");
    s.line(")");
    s.msi("/x", "NEW");
    s.msi("/i", "KEPT");
    s.say("", &format!("{ROLLED_BACK} {version} to {from}: {late}"));
    s.start("");
    s.line("goto end");
    s.line(":ok");
    s.say("", &format!("{ALIVE} {version}{owed}"));
    s.line(":end");
    s.end()
}

/// A build put back on Windows ([`windows_rollback`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowsRollback<'a> {
    /// The installer of the build that goes.
    pub new_msi: &'a str,
    /// The kept one's.
    pub kept_msi: &'a str,
    /// The program.
    pub exe: &'a str,
    /// The version that goes.
    pub version: &'a str,
    /// The one put back.
    pub to: &'a str,
    /// The update log.
    pub log: &'a str,
    /// This process.
    pub pid: i64,
    /// Why, in words.
    pub why: &'a str,
    /// The quit file.
    pub quit: &'a str,
}

/// `windowsRollback(…)`: a build put back after its crashes.
#[must_use]
pub fn windows_rollback(r: &WindowsRollback<'_>) -> String {
    let set = [("NEW", r.new_msi), ("KEPT", r.kept_msi), ("EXE", r.exe), ("LOG", r.log), ("QUIT", r.quit)];
    let mut s = Cmd::new(&set);
    s.wait(r.pid, Some(image_of(r.exe)));
    s.msi("/x", "NEW");
    s.msi("/i", "KEPT");
    let why = cmd_value(r.why).replace('&', "and").replace('|', "/").replace(['>', '<'], "");
    s.say("", &format!("{ROLLED_BACK} {} to {}: {why}", r.version, r.to));
    s.start("");
    s.end()
}

/// `windowsManual(msi, exe, pid, log, quit)`: kai's own Update: waits for this process, installs, and starts the program when
/// its place is known.
#[must_use]
pub fn windows_manual(msi: &str, exe: Option<&str>, pid: i64, log: &str, quit: &str) -> String {
    let mut s = Cmd::new(&[("NEW", msi), ("LOG", log), ("QUIT", quit)]);
    s.wait(pid, exe.map(image_of));
    s.msi("/i", "NEW");
    if let Some(exe) = exe {
        s.set("EXE", exe);
        s.start("");
    }
    s.end()
}

/// `windowsRestart(exe, pid, log, quit)`.
#[must_use]
pub fn windows_restart(exe: &str, pid: i64, log: &str, quit: &str) -> String {
    let mut s = Cmd::new(&[("EXE", exe), ("LOG", log), ("QUIT", quit)]);
    s.wait(pid, Some(image_of(exe)));
    s.start("");
    s.end()
}

/// `shRestart(command, pid, quit)`: a restart on a Mac or Linux.
#[must_use]
pub fn sh_restart(command: &[String], pid: i64, quit: &str) -> String {
    let command = command.iter().map(|c| quote(c)).collect::<Vec<_>>().join(" ");
    let hold = mac_install::hold_sh(quit);
    format!("#!/bin/sh\n{hold}while kill -0 {pid} 2>/dev/null; do sleep 0.2; done\n{command} >/dev/null 2>&1 &\n")
}

/// `TASK`: the scheduled task's name on Windows.
pub const TASK: &str = "Neue Master Tool keep running";
/// `AGENT`: the agent's label on a Mac.
pub const AGENT: &str = "info.kaiharimoto.neue.keeprunning";
/// `MINUTES`: how often either looks.
pub const MINUTES: i32 = 10;

/// `windowsKeeper(exe, quit)`: the script that starts the program when none of its name runs, and not while the quit file says
/// otherwise.
#[must_use]
pub fn windows_keeper(exe: &str, quit: &str) -> String {
    let literal = |v: &str| format!("\"{}\"", v.replace('"', "\"\""));
    let image = image_of(exe).replace('\'', "''");
    let lines = [
        "' Neue Master Tool: keep it running (Settings > Sharing & integrations > Claude at your desk). Turning the switch off removes this file."
            .to_string(),
        "' A quit by the person leaves the quit file: nothing is started until the app is opened again.".to_string(),
        format!(
            "' An update, a rollback or a restart holds it with the word \"{HOLD}\" while it runs; that hold older than {HOLD_MINUTES} minutes is stale."
        ),
        "Set fso = CreateObject(\"Scripting.FileSystemObject\")".to_string(),
        format!("q = {}", literal(quit)),
        "If fso.FileExists(q) Then".to_string(),
        "  word = \"\"".to_string(),
        "  Set f = fso.GetFile(q)".to_string(),
        "  If f.Size > 0 And f.Size < 64 Then".to_string(),
        "    Set t = fso.OpenTextFile(q, 1)".to_string(),
        "    word = Trim(t.ReadLine)".to_string(),
        "    t.Close".to_string(),
        "  End If".to_string(),
        format!(
            "  If Not (word = \"{HOLD}\" And DateDiff(\"n\", f.DateLastModified, Now) > {HOLD_MINUTES}) Then WScript.Quit"
        ),
        "End If".to_string(),
        format!(
            "Set procs = GetObject(\"winmgmts:\").ExecQuery(\"select ProcessId from Win32_Process where Name='{image}'\")"
        ),
        format!(
            "If procs.Count = 0 Then CreateObject(\"WScript.Shell\").Run {}, 1, False",
            literal(&format!("\"{exe}\""))
        ),
    ];
    lines.join("\r\n") + "\r\n"
}

fn xml(v: &str) -> String {
    v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// `windowsTask(keeper, startIso)`: the scheduled task as Windows' own XML: per user, never twice at once, on battery too.
#[must_use]
pub fn windows_task(keeper: &str, start_iso: &str) -> String {
    let what = xml(
        "Starts Neue Master Tool again if it is not running. Settings > Sharing & integrations > Claude at your desk > Keep Neue running.",
    );
    let arguments = xml(&format!("//B \"{keeper}\""));
    kotlin::trim_margin(&format!(
        r#"
|<?xml version="1.0" encoding="UTF-16"?>
|<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
|  <RegistrationInfo><Description>{what}</Description></RegistrationInfo>
|  <Triggers>
|    <TimeTrigger>
|      <StartBoundary>{start_iso}</StartBoundary>
|      <Enabled>true</Enabled>
|      <Repetition><Interval>PT{MINUTES}M</Interval><StopAtDurationEnd>false</StopAtDurationEnd></Repetition>
|    </TimeTrigger>
|  </Triggers>
|  <Principals><Principal id="Author"><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
|  <Settings>
|    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
|    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
|    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
|    <StartWhenAvailable>true</StartWhenAvailable>
|    <ExecutionTimeLimit>PT5M</ExecutionTimeLimit>
|    <Enabled>true</Enabled>
|  </Settings>
|  <Actions Context="Author">
|    <Exec><Command>wscript.exe</Command><Arguments>{arguments}</Arguments></Exec>
|  </Actions>
|</Task>
|"#
    ))
}

/// `macAgent(bundle, quit)`: the agent that opens the bundle at sign-in and every [`MINUTES`] unless it runs. A person's quit
/// holds for good, a script's hold only while it is young.
#[must_use]
pub fn mac_agent(bundle: &str, quit: &str) -> String {
    let file = quote(quit);
    let stale = format!("[ \"$(head -n 1 {file})\" = {HOLD} ] && [ -n \"$(find {file} -mmin +{HOLD_MINUTES})\" ]");
    // And one written just before the Mac last started is the shutdown's own: it ends the app as a quit does.
    let down = format!(
        r#"ago=$(($(sysctl -n kern.boottime | sed 's/^{{ sec = \([0-9]*\).*/\1/') - $(stat -f %m {file}))) && [ "$ago" -ge 0 ] && [ "$ago" -lt {} ]"#,
        SHUTDOWN_MINUTES * 60
    );
    let held = format!("if [ -e {file} ]; then {{ {stale}; }} || {{ {down}; }} || exit 0; fi");
    let running = quote(&format!("{bundle}/Contents/MacOS/"));
    let check = xml(&format!("{held}; pgrep -f {running} >/dev/null || open -g {}", quote(bundle)));
    let seconds = MINUTES * 60;
    kotlin::trim_margin(&format!(
        r#"
|<?xml version="1.0" encoding="UTF-8"?>
|<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
|<plist version="1.0">
|<dict>
|  <key>Label</key><string>{AGENT}</string>
|  <key>ProgramArguments</key>
|  <array><string>/bin/sh</string><string>-c</string><string>{check}</string></array>
|  <key>RunAtLoad</key><true/>
|  <key>StartInterval</key><integer>{seconds}</integer>
|</dict>
|</plist>
|"#
    ))
}

/// `QUIT`: the file that says the person quit, or that a script runs.
pub const QUIT: &str = "quit";

/// `schemaChange(notes)`: the line of a release's notes that says the database's shape changed. A line that says it did not is
/// none.
#[must_use]
pub fn schema_change(notes: &str) -> Option<&str> {
    let names = Regex::new(r"(?i)\bschema\b|\bmigrat", false);
    let unchanged = Regex::new(r"(?i)\b(no|not|unchanged|still|same|as (it|they) w(as|ere)|nothing)\b", false);
    let mut lines = kotlin::lines(notes).into_iter().map(kotlin::trim);
    lines.find(|l| names.contains_match_in(l) && !unchanged.contains_match_in(l))
}

/// `schemaChanges(notes, from, to)`: every release after one version up to another whose notes say so, with the line.
#[must_use]
pub fn schema_changes(notes: &Map<String, String>, from: &str, to: &str) -> Vec<(String, String)> {
    let mut out: Vec<(AppVersion, String, String)> = Vec::new();
    for (v, n) in &notes.0 {
        if AppVersion::is_newer(from, v)
            && !AppVersion::is_newer(to, v)
            && let Some(line) = schema_change(n)
        {
            out.push((AppVersion::parse(v), v.clone(), line.to_string()));
        }
    }
    out.sort_by(|a, b| a.0.compare(&b.0));
    out.into_iter().map(|(_, v, line)| (v, line)).collect()
}

/// `busyWords(busy)`: what runs now, for an update or a restart to wait on or refuse with.
#[must_use]
pub fn busy_words(busy: &[String]) -> String {
    format!(
        "Running now: {}. Wait for it (wait_minutes), or pass force: true — crews resume after a restart.",
        busy.join("; ")
    )
}

/// `Unattended.AT_START_MS`: a crash this soon after its run started counts as a crash at start.
pub const AT_START_MS: i64 = 20_000;

/// `Unattended.crashLoop`: whether the last two runs each crashed within [`AT_START_MS`] of starting, so the next start
/// shows the report that needs neither the kit nor the theme instead of a note that would never be drawn.
///
/// `runs` are each entry's `(run started, crashed)`, in any order; one run's several entries count once, by its first
/// crash. `previous` is when the run just before this one started: the newest crashed run must be that one, or a loop left
/// behind would bring the report back at every start after it.
#[must_use]
pub fn crash_loop(runs: &[(i64, i64)], previous: Option<i64>) -> bool {
    let Some(previous) = previous else { return false };
    let mut first_crash: Vec<(i64, i64)> = Vec::new();
    for &(start, crashed) in runs {
        match first_crash.iter_mut().find(|(s, _)| *s == start) {
            Some((_, first)) => *first = crashed.min(*first),
            None => first_crash.push((start, crashed)),
        }
    }
    first_crash.sort_by_key(|(start, _)| std::cmp::Reverse(*start));
    let [newest, before, ..] = first_crash[..] else { return false };
    let at_start = |(start, crashed): (i64, i64)| crashed >= start && crashed.wrapping_sub(start) <= AT_START_MS;
    newest.0 == previous && at_start(newest) && at_start(before)
}
