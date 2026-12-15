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
}
