//! Where this app's update on Windows is otherwise than Kotlin's, on purpose: the lane holds Kotlin's own script.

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

/// An installer that ended with 3010 did install: the script goes on, and says that a restart is owed. Nothing else is otherwise.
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
            format!("{say} alive 1.2.4%OWED%"),
        ]
    );
    // Its end is read as one that is alive, with why a restart is owed in its words.
    let line = "2026-12-25 10:00:00 alive 1.2.4 (Windows is owed a restart: a file was held open)";
    let last = unattended::last(Some(line)).expect("an outcome");
    assert_eq!((last.word, last.version.as_str(), last.line.as_str()), (ALIVE, "1.2.4", line));
}
