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
