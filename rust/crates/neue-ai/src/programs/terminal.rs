//! `AiDesk.openTerminal(command)`: a terminal window for a sign-in that wants a person at the keyboard. It is the person's:
//! it stays when the app closes.

use std::io;
use std::process::{Command, Stdio};

/// What a terminal is opened with: a program, and its arguments as a list. On Windows the arguments are one line, which is
/// what `cmd.exe` reads.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Window(&'static str, Vec<String>);

/// A terminal window running `command`, which is one of the app's own (`Providers.install`, `Providers.login`), never
/// anybody's words: whether one opened.
#[must_use]
pub fn open(command: &str) -> bool {
    // No command of the app's has a second line, and a terminal would run it as a second command.
    super::CAN_RUN && !command.contains(['\n', '\r', '\0']) && windows(command).iter().any(|w| begin(w).is_ok())
}

fn begin(Window(program, args): &Window) -> io::Result<()> {
    let mut asked = Command::new(program);
    asked.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// `CREATE_NEW_CONSOLE`.
        const NEW_CONSOLE: u32 = 0x10;
        asked = Command::new(program);
        asked.creation_flags(NEW_CONSOLE);
        for arg in args {
            asked.raw_arg(arg);
        }
    }
    #[cfg(not(windows))]
    asked.args(args);
    let mut window = asked.spawn()?;
    // Waited for, so that nothing is left of it once it is closed.
    let _ = super::named("a terminal", move || drop(window.wait()));
    Ok(())
}

fn windows(command: &str) -> Vec<Window> {
    if cfg!(windows) {
        vec![on_windows(command)]
    } else if cfg!(target_os = "macos") {
        vec![on_a_mac(command)]
    } else {
        on_linux(command)
    }
}

/// Kotlin's `cmd /c start "Neue Master Tool" cmd /k command` with one reader the fewer: the new window is asked of the system,
/// so that `cmd` reads the line once, as it is. `/s` takes off the outer quotes and those alone.
fn on_windows(command: &str) -> Window {
    Window("cmd.exe", vec![format!("/s /k \"title Neue Master Tool&{command}\"")])
}

fn on_a_mac(command: &str) -> Window {
    let escaped = command.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!("tell application \"Terminal\" to do script \"{escaped}\"");
    Window("osascript", ["-e", &script, "-e", "tell application \"Terminal\" to activate"].map(String::from).to_vec())
}

/// The first of these there is. Its shell stays open afterwards, so that what it said can be read.
fn on_linux(command: &str) -> Vec<Window> {
    let script = format!("{command}; exec \"${{SHELL:-bash}}\"");
    let all: [(&str, &[&str]); 7] = [
        ("x-terminal-emulator", &["-e"]),
        ("gnome-terminal", &["--"]),
        ("konsole", &["-e"]),
        ("xfce4-terminal", &["-x"]),
        ("kitty", &[]),
        ("alacritty", &["-e"]),
        ("xterm", &["-e"]),
    ];
    let shell = ["bash", "-lc", &script];
    all.into_iter()
        .map(|(program, before)| Window(program, before.iter().chain(&shell).map(ToString::to_string).collect()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_system_opens_its_own_terminal_with_the_command_whole() {
        assert_eq!(
            on_windows(r#""C:\Made up\claude.cmd" auth login"#),
            Window("cmd.exe", vec![r#"/s /k "title Neue Master Tool&"C:\Made up\claude.cmd" auth login""#.to_string()])
        );
        let mac = on_a_mac(r#""/Made up/claude" \x"#).1;
        assert_eq!(mac[1], r#"tell application "Terminal" to do script "\"/Made up/claude\" \\x""#);
        assert_eq!(mac[3], "tell application \"Terminal\" to activate");
        let linux = on_linux("codex login");
        assert_eq!(linux.len(), 7);
        let script = "codex login; exec \"${SHELL:-bash}\"";
        assert_eq!(linux[0], Window("x-terminal-emulator", ["-e", "bash", "-lc", script].map(String::from).to_vec()));
        assert_eq!(linux[4], Window("kitty", ["bash", "-lc", script].map(String::from).to_vec()));
    }

    #[test]
    fn a_command_of_two_lines_opens_nothing() {
        assert!(!open("codex login\nrm made-up"));
    }
}
