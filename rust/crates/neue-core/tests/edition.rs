//! Which app a build is (`edition.rs`), asked as the desk and the phone ask it. Kotlin has only the one app.

use neue_core::edition;

#[test]
fn each_looks_for_its_own_releases_and_never_for_the_others() {
    let tags = ["neue-v2.0.0", "v2.0.0", "neue-rs-v0.4.0", "3ds-v1.0.0"];
    let own = |track: neue_core::update::release_track::Track| tags.map(|tag| track.version_of(tag).expect("read"));
    let version = |version: &str| Some(version.to_string());
    assert_eq!(own(edition::NEUE.desk), [version("2.0.0"), None, None, None]);
    assert_eq!(own(edition::NEUE.phone), [None, version("2.0.0"), None, None]);
    for track in [edition::PREVIEW.desk, edition::PREVIEW.phone] {
        assert_eq!(own(track), [None, None, version("0.4.0"), None]);
    }
}

#[test]
fn a_build_is_the_preview_unless_it_was_asked_to_be_the_app() {
    assert_eq!(edition::THIS, if edition::SWITCHED { edition::NEUE } else { edition::PREVIEW });
    assert_eq!(edition::NAME == "Neue Master Tool", edition::SWITCHED);
    assert_eq!(edition::THIS.track(), edition::THIS.desk, "no test runs on a phone");
    assert_ne!(edition::NEUE.back, edition::PREVIEW.back, "a sign-in comes back to the app it began in");
}

/// What Kotlin's sources name the entries a desk starts it by: the app itself uses those, and the preview none of them.
#[test]
fn the_app_starts_by_the_kotlin_app_s_own_names() {
    let read = |file: &str| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app").join(file);
        std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{}: {why}", path.display()))
    };
    let unattended = read("core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/operator/Unattended.kt");
    let desk = read("neue/src/jvmMain/kotlin/com/kaiharimoto/neue/operator/DeskLaunch.jvm.kt");
    let login = read("neue/src/jvmMain/kotlin/com/kaiharimoto/neue/platform/KeepAwake.jvm.kt");
    let (app, preview) = (edition::NEUE.starts, edition::PREVIEW.starts);
    for (source, line) in [
        (&unattended, format!("const val TASK = \"{}\"", app.task)),
        (&unattended, format!("const val AGENT = \"{}\"", app.agent)),
        (&desk, "\"${Unattended.TASK}.vbs\"".to_string()),
        (&desk, "\"Library/LaunchAgents/${Unattended.AGENT}.plist\"".to_string()),
        (&login, format!("const val NAME = \"{}\"", app.run)),
        (&login, format!("Library/LaunchAgents/{}.plist", app.login)),
        (&login, format!("<key>Label</key><string>{}</string>", app.login)),
        (&login, format!("autostart/{}\"", app.autostart)),
        (&login, format!("Name={}\\n", edition::NEUE.name)),
    ] {
        assert!(source.contains(&line), "Kotlin no longer says {line}");
    }
    for name in [preview.task, preview.agent, preview.run, preview.login, preview.autostart] {
        assert!(![&unattended, &desk, &login].iter().any(|source| source.contains(name)), "{name} is Kotlin's");
    }
}
