//! The preview's installers keep identities of their own (`rust/packaging/README.md`, `docs/perf/RUST-PLAN.md` §1): no
//! name, upgrade id, bundle id or package the Kotlin app uses, and a release track that is never the latest. Held as text
//! read from both sides, so a change to either that brings them together fails here.

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::repository;

    fn read(path: &str) -> String {
        fs::read_to_string(repository().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    /// The text between `start` and the next `end` after it.
    fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let from = text.find(start).unwrap_or_else(|| panic!("no {start:?}")) + start.len();
        let rest = &text[from..];
        &rest[..rest.find(end).unwrap_or_else(|| panic!("no {end:?} after {start:?}"))]
    }

    #[test]
    fn the_preview_s_identities_are_its_own() {
        let kotlin = read("app/neue/build.gradle.kts");
        let kotlin_upgrade = between(&kotlin, "upgradeUuid = \"", "\"");
        let kotlin_bundle = between(&kotlin, "bundleID = \"", "\"");
        let kotlin_names: Vec<&str> = kotlin
            .match_indices("packageName = \"")
            .map(|(at, _)| {
                let rest = &kotlin[at + "packageName = \"".len()..];
                &rest[..rest.find('"').expect("a closing quote")]
            })
            .collect();
        assert!(kotlin_names.len() >= 2, "the Kotlin app's package names: {kotlin_names:?}");

        let wxs = read("rust/packaging/windows/neue-preview.wxs");
        let upgrade = between(&wxs, "UpgradeCode=\"", "\"");
        let plist = read("rust/packaging/macos/Info.plist");
        let bundle = between(&plist, "<key>CFBundleIdentifier</key><string>", "</string>");
        let control = read("rust/packaging/linux/control");
        let package = between(&control, "Package: ", "\n");

        assert_eq!(upgrade, "8E048CB1-6437-4F7F-86E2-2FEEE39438D1", "the preview's upgrade id is permanent");
        assert!(!upgrade.eq_ignore_ascii_case(kotlin_upgrade), "the Kotlin app's upgrade id");
        assert_ne!(bundle, kotlin_bundle, "the Kotlin app's bundle id");
        for name in [package, bundle, "neue-preview", "Neue Rust Preview", "NeueRsPreview"] {
            assert!(!kotlin_names.contains(&name), "{name} is the Kotlin app's");
            assert!(!crate::deps::reserved(name), "{name} is one of the Kotlin app's names");
        }
    }

    /// The app that takes the Kotlin one's place carries its every name (`docs/rust/R8.md`): one that differs installs beside
    /// it, or leaves a person's shortcuts pointing at nothing.
    #[test]
    fn the_app_s_identities_are_the_kotlin_app_s() {
        let kotlin = read("app/neue/build.gradle.kts");
        let wxs = read("rust/packaging/app/windows/neue.wxs");
        let upgrade = between(&kotlin, "upgradeUuid = \"", "\"");
        assert_eq!(upgrade, "4E7A1C52-9B3D-4F0E-8A6B-2D51C0E3F7A9", "permanent");
        assert_eq!(between(&wxs, "UpgradeCode=\"", "\""), upgrade);
        let name = between(&kotlin, "packageName = \"", "\"");
        assert_eq!(between(&wxs, "<Product Id=\"*\" Name=\"", "\""), name);
        assert!(wxs.contains(&format!("<Directory Id=\"INSTALLDIR\" Name=\"{name}\">")), "%LOCALAPPDATA%\\{name}");
        assert!(wxs.contains(&format!("Name=\"{name}.exe\"")), "the program's name");
        assert!(wxs.contains("InstallScope=\"perUser\""), "no administrator is asked");
        assert!(
            wxs.contains(&format!("Name=\"{}\"", between(&kotlin, "menuGroup = \"", "\""))),
            "the Start menu's folder"
        );
        // Two would be two icons under one number, and Windows' linker refuses the program.
        let linked = read("rust/crates/neue-app/build.rs").matches("rustc-link-arg-bins").count();
        assert_eq!(linked, 1, "the program's icon and version, linked once");
        for shortcut in ["DesktopShortcut", "MenuShortcut"] {
            assert_eq!(between(&wxs, &format!("Shortcut Id=\"{shortcut}\" Name=\""), "\""), name);
        }

        let plist = read("rust/packaging/app/macos/Info.plist");
        let bundle = between(&kotlin, "bundleID = \"", "\"");
        assert_eq!(between(&plist, "<key>CFBundleIdentifier</key><string>", "</string>"), bundle);
        assert_eq!(between(&plist, "<key>CFBundleExecutable</key><string>", "</string>"), name);
        for said in ["NSMicrophoneUsageDescription", "NSCameraUsageDescription"] {
            let words = |text: &str| between(text, said, "</string>").split("<string>").nth(1).map(str::to_string);
            assert_eq!(words(&plist), words(&kotlin), "{said}");
        }

        let package = between(&kotlin[kotlin.find("linux {").expect("its Linux")..], "packageName = \"", "\"");
        assert_eq!(between(&read("rust/packaging/app/linux/control"), "Package: ", "\n"), package);
        let script = read("rust/packaging/app/linux/package.sh");
        assert!(script.contains(&format!("opt/{package}/bin/{name}")), "the program's path");
        assert!(script.contains(&format!("usr/share/applications/{package}-{name}.desktop")), "the menu entry's name");

        let gradle = read("app/androidApp/build.gradle.kts");
        let ours = read("rust/crates/neue-android/apk/build.gradle.kts");
        let id = between(&gradle, "applicationId = \"", "\"");
        assert!(ours.contains(&format!("\"{id}\"")), "the APK's id");
        let manifest = read("rust/crates/neue-android/apk/src/takesOver/AndroidManifest.xml");
        assert!(manifest.contains(&format!("android:name=\"{id}.MainActivity\"")), "the icon on a home screen");
        for sdk in ["minSdk", "targetSdk"] {
            let version = between(&read("app/gradle/libs.versions.toml"), &format!("\n{sdk} = \""), "\"").to_string();
            assert!(ours.contains(&format!("{sdk} = {version}")), "{sdk}: a phone that ran the old app runs this");
        }
    }

    /// The last Kotlin app offers the newest version to every device but two kinds: a Mac under macOS 11 and an Android with no
    /// 64-bit programs (`NewBuild.kt`). It is installed as it is, so a version that asks for more is offered where it cannot run.
    #[test]
    fn the_app_asks_no_more_of_a_device_than_the_old_app_knows_of() {
        let plist = read("rust/packaging/app/macos/Info.plist");
        assert_eq!(between(&plist, "<key>LSMinimumSystemVersion</key><string>", "</string>"), "11.0");
        let ours = read("rust/crates/neue-android/apk/build.gradle.kts");
        assert!(ours.contains("minSdk = 26"), "Android 8");
    }

    #[test]
    fn the_preview_releases_on_its_own_track_and_never_as_the_latest() {
        // Its steps, not its comments, which name what it never touches.
        let workflow: String = read(".github/workflows/release-rust-preview.yml")
            .lines()
            .filter(|line| !neue_core::kotlin::trim_start(line).starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(workflow.contains("gh release create \"neue-rs-v$VERSION\""), "its own tag shape");
        assert!(workflow.contains("--prerelease --latest=false"), "a pre-release, never /releases/latest");
        for kotlin in ["release-neue.yml", "versionCode", "upgradeUuid", "\"neue-v", "\"v$"] {
            assert!(!workflow.contains(kotlin), "{kotlin}: the Kotlin app's track");
        }
    }

    /// Only the build that takes the Kotlin app's place opens the Kotlin app's data (`neue-profile`'s `switched`): the release's
    /// and its trials' (the switch, from a Windows account in other letters, and the new Android key rehearsed). The preview's never
    /// does, and no other crate asks for it.
    #[test]
    fn nothing_but_the_release_and_its_trial_opens_the_kotlin_app_s_data() {
        let crates = crate::repository().join("rust/crates");
        for entry in std::fs::read_dir(crates).expect("the crates").map(|entry| entry.expect("a crate")) {
            let name = entry.file_name().into_string().expect("text");
            let Ok(manifest) = std::fs::read_to_string(entry.path().join("Cargo.toml")) else { continue };
            let said: Vec<&str> = manifest.lines().filter(|line| line.contains("switched")).collect();
            let own: &[&str] = match name.as_str() {
                "neue-app" | "neue-android" => &[r#"switched = ["neue-core/switched", "neue-profile/switched"]"#],
                "neue-core" | "neue-profile" => &["switched = []"],
                _ => &[],
            };
            let said: Vec<&str> = said.into_iter().filter(|line| !line.starts_with('#')).collect();
            assert_eq!(said, own, "{name}");
        }
        for all in ["rust/Cargo.toml", "rust/.cargo/config.toml"] {
            assert!(!read(all).contains("switched"), "{all}: for every build at once");
        }

        let workflows = crate::repository().join(".github/workflows");
        for entry in std::fs::read_dir(workflows).expect("the workflows").map(|entry| entry.expect("a workflow")) {
            let name = entry.file_name().into_string().expect("text");
            // The bare word, however the feature is asked for (`-F`, `=`, `neue-app/switched`); a comment builds nothing.
            let steps = std::fs::read_to_string(entry.path()).expect("read");
            let text: Vec<&str> =
                steps.lines().filter(|line| !neue_core::kotlin::trim_start(line).starts_with('#')).collect();
            let text = text.join("\n");
            let builds = text.contains("switched") || text.contains("neueTakesOver");
            let trials = ["rust-switch-trial.yml", "windows-letters.yml", "rust-android-sign-rehearsal.yml"];
            let may = name == "rust-release.yml" || trials.contains(&name.as_str());
            assert_eq!(builds, may, "{name}");
            // Those that only try it can write nothing to GitHub, so nothing they build is ever let out.
            if may && name != "rust-release.yml" {
                assert!(
                    !text.contains("contents: write") && !text.contains("gh release create"),
                    "{name} lets nothing out"
                );
            }
            assert!(!text.contains("--all-features"), "{name}: that is `switched` too");
        }
        // The APK's build is handed the feature only with the version it takes over as.
        let gradle = read("rust/crates/neue-android/apk/build.gradle.kts");
        assert_eq!(gradle.matches("\"switched\"").count(), 1);
        assert!(gradle.contains("(if (takesOver != null) listOf(\"--features\", \"switched\") else emptyList())"));
        let java = read("rust/crates/neue-android/apk/src/main/java/rs/neue/preview/StartActivity.java");
        assert!(java.contains(&format!("KOTLINS = \"{}\"", neue_profile::KOTLIN_APK)), "Java looks where Rust does");
    }
}
