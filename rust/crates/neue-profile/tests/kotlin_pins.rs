//! The Kotlin lines this crate's rules were read from, held to the Kotlin source.
//!
//! The wall round the Kotlin app's data computes the Kotlin app's folders the way Kotlin does. Kotlin has no
//! function to ask (its folder is a `lazy` property of the real process), so the lines are pinned as text: when one
//! of them changes, this fails, and the change is made on both sides or not at all.

use std::fs;
use std::path::PathBuf;

/// A Kotlin file, and the lines of it `neue-profile` depends on.
const PINS: &[(&str, &[&str])] = &[
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/platform/Platform.jvm.kt",
        &[
            r#"val home = System.getProperty("user.home")"#,
            r#"DesktopOs.MAC -> File(home, "Library/Application Support/NeueMasterTool")"#,
            r#"DesktopOs.WINDOWS -> File(System.getenv("APPDATA") ?: File(home, "AppData/Roaming").path, "NeueMasterTool")"#,
            r#"DesktopOs.LINUX, DesktopOs.ANDROID -> File(System.getenv("XDG_DATA_HOME") ?: File(home, ".local/share").path, "neue-master-tool")"#,
        ],
    ),
    ("app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/platform/InstanceLock.kt", &[r#"const val FILE = "neue.lock""#]),
    (
        "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/data/DatabaseFactory.kt",
        &[r#"const val DATABASE_NAME = "kai_master_tool.db""#],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/Main.kt",
        &["File(Platform.dataDir, DatabaseFactory.DATABASE_NAME)"],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/platform/KeepAwake.jvm.kt",
        &[
            r#"File(home, "Library/LaunchAgents/com.kaiharimoto.neue.login.plist")"#,
            r#"File(System.getenv("XDG_CONFIG_HOME")?.let(::File) ?: File(home, ".config"), "autostart/neue-master-tool.desktop")"#,
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/operator/DeskLaunch.jvm.kt",
        &[
            r#"File(System.getenv("APPDATA").orEmpty(), "Microsoft\\Windows\\Start Menu\\Programs\\Startup")"#,
            r#"File(System.getProperty("user.home"), "Library/LaunchAgents")"#,
        ],
    ),
    (
        "app/studio/src/jvmMain/kotlin/com/kaiharimoto/mastertool/studio/NeueStudio.kt",
        &[
            r#"File(System.getProperty("user.home"), ".cache/mastertool-studio")"#,
            r#"File(data, "neue-" + DatabaseFactory.DATABASE_NAME)"#,
        ],
    ),
];

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

#[test]
fn the_kotlin_lines_the_wall_was_read_from_are_still_there() {
    let mut held = 0;
    for (file, lines) in PINS {
        let path = repository().join(file);
        let source = fs::read_to_string(&path).unwrap_or_else(|error| {
            panic!("{file} cannot be read ({error}). neue-profile computes the Kotlin app's folders from it: find where the rule went and pin it here.")
        });
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nneue-profile refuses the Kotlin app's folders by this rule. Change `production_roots`, its fingerprints and their tests to match the new Kotlin, then pin the new line here."
            );
            held += 1;
        }
    }
    assert!(held >= 13, "pinned lines were lost: {held}");
}
