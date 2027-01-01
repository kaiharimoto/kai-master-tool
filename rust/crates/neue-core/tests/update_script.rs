//! Where this app's update on Windows is otherwise than Kotlin's, on purpose: the lane holds Kotlin's own script.

use neue_core::kotlin;
use neue_core::operator::unattended::{self, ALIVE, WindowsUpdate};

const UPDATE: WindowsUpdate<'_> = WindowsUpdate {
    new_msi: r"C:\made up\new.msi",
    kept_msi: Some(r"C:\made up\old.msi"),
    exe: r"C:\made up\neue.exe",
    alive: r"C:\made up\alive.json",
    version: "1.2.4",
    from: "1.2.3",
    log: r"C:\made up\update.log",
    pid: 7,
    quit: r"C:\made up\quit",
    server: true,
};

/// An installer that ended with 3010 did install: the script goes on, and says that a restart is owed. And the new
/// build is taken out again only while there is a kept one to put in its place. Nothing else is otherwise.
#[test]
fn an_installer_owed_a_restart_did_install() {
    let (kotlins, ours) = (unattended::windows(&UPDATE), unattended::windows_owing(&UPDATE));
    let only = |of: &str, other: &str| -> Vec<String> {
        of.lines().filter(|line| !other.lines().any(|o| o == *line)).map(str::to_string).collect()
    };
    let say = r#">>"%LOG%" echo %DATE% %TIME%"#;
    assert_eq!(
        only(&kotlins, &ours),
        [
            "if errorlevel 1 (".to_string(),
            format!("  {say} failed 1.2.4: the installer ended with code %ERRORLEVEL%, so 1.2.3 stays"),
            format!("{say} installed 1.2.4, starting it"),
            r#"if "%KEPT%"=="" ("#.to_string(),
            format!("{say} alive 1.2.4"),
        ]
    );
    assert_eq!(
        only(&ours, &kotlins),
        [
            r#"set "ENDED=%ERRORLEVEL%""#.to_string(),
            r#"set "OWED=""#.to_string(),
            r#"if "%ENDED%"=="3010" set "OWED= (Windows is owed a restart: a file was held open)""#.to_string(),
            r#"if "%ENDED%"=="3010" set "ENDED=0""#.to_string(),
            r#"if not "%ENDED%"=="0" ("#.to_string(),
            format!("  {say} failed 1.2.4: the installer ended with code %ENDED%, so 1.2.3 stays"),
            format!("{say} installed 1.2.4, starting it%OWED%"),
            r#"if not exist "%KEPT%" ("#.to_string(),
            format!("{say} alive 1.2.4%OWED%"),
        ]
    );
    // Its end is read as one that is alive, with why a restart is owed in its words.
    let line = "2026-12-25 10:00:00 alive 1.2.4 (Windows is owed a restart: a file was held open)";
    let last = unattended::last(Some(line)).expect("an outcome");
    assert_eq!((last.word, last.version.as_str(), last.line.as_str()), (ALIVE, "1.2.4", line));
}

/// Whatever a script was for, it asks Windows for the program until it has it, thirty times at the most, and nothing else of it is
/// otherwise (B1646).
#[test]
fn a_script_asks_again_where_windows_turns_the_program_away() {
    let (exe, log, quit) = (UPDATE.exe, UPDATE.log, UPDATE.quit);
    let once = "start \"\" \"%EXE%\"";
    let begins = |script: &str| script.lines().filter(|line| kotlin::trim_start(line).starts_with(once)).count();
    for (script, times) in [
        (unattended::windows_owing(&UPDATE), 3),
        (unattended::windows_manual(UPDATE.new_msi, Some(exe), 7, log, quit), 1),
        (unattended::windows_restart(exe, 7, log, quit), 1),
    ] {
        let ours = unattended::windows_opens(&script);
        let (body, opens) = ours.split_once("exit /b\n:open\n").expect("its end, and how it opens");
        assert_eq!((begins(&script), begins(body), body.matches("call :open\n").count()), (times, 0, times), "{ours}");
        assert_eq!(body.replace("call :open\n", &format!("{once}\n")), script);
        // It lets go of the keeper's hold once the program was asked for, as before.
        assert!(body.rfind("call :open") < body.rfind("del /q \"%QUIT%\""), "{ours}");
        let say = r#">>"%LOG%" echo %DATE% %TIME% Windows"#;
        assert_eq!(
            opens,
            format!(
                "set /a ASKED=1\n:asks\nif exist \"%EXE%\" {once} && goto opened\nif %ASKED% GEQ 30 goto unopened\nping -n 2 127.0.0.1 >nul\nset /a ASKED+=1\ngoto asks\n\
                 :opened\nif %ASKED% GTR 1 {say} opened it when asked %ASKED% times\nexit /b\n\
                 :unopened\n{say} did not open it, asked %ASKED% times: open it yourself\nexit /b\n"
            )
        );
    }
    // What it says is no end of an update.
    let said = "2027-01-01 10:00:00 Windows opened it when asked 3 times\n2027-01-01 10:00:00 Windows did not open it, asked 30 times: open it yourself";
    assert_eq!(unattended::outcomes(Some(said)), []);
}
