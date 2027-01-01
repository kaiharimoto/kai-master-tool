//! The preview's own releases, asked of GitHub and read as `core/update/GitHubReleaseApi.kt` reads the Kotlin app's.
//!
//! Kotlin lists every release of the repository and leaves out those of other tracks. The preview must not look at the Kotlin
//! app's, so it never asks for that list: it asks which tags begin with its own prefix, then for the release of the newest of
//! them, and [`allowed`] refuses every other address there. An installer is fetched only from one of its own releases
//! ([`installer`]), whose page sends the request on to the host GitHub keeps files at ([`FILES`]).
//!
//! The reading is the core's ([`one`]), which the lane `operator-updates` holds to Kotlin's.

use neue_core::ai::wire::unreachable;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Failure};
use neue_core::kotlinx_class;
use neue_core::update::AppVersion;
use neue_core::update::github_release_api::{ANSWERS, one};
use neue_core::update::release_track::{Release, Track};

use crate::{NetError, OnPiece};

/// This app's own releases: no other is ever asked after.
const TRACK: Track = neue_core::edition::THIS.track();

/// The one host releases are asked of (`GitHubReleaseApi.DEFAULT_BASE_URL`).
pub(crate) const HOST: &str = "api.github.com";

/// Where GitHub keeps the files themselves: a release's address answers with one of these, signed for a few minutes.
const FILES: [&str; 2] = ["release-assets.githubusercontent.com", "objects.githubusercontent.com"];

/// This repository, by its owner and its name (`DEFAULT_OWNER`, `DEFAULT_REPO`).
const REPOSITORY: &str = "https://api.github.com/repos/kaiharimoto/kai-master-tool";

/// Whether `url` asks GitHub for the preview's own tags or for the release of one of them: nothing else there may be asked,
/// so no answer ever holds a release of the Kotlin app.
pub(crate) fn allowed(url: &str) -> bool {
    let Some(asked) = url.strip_prefix(REPOSITORY) else { return false };
    let tag = asked.strip_prefix("/git/matching-refs/tags/").or_else(|| asked.strip_prefix("/releases/tags/"));
    let plain = |rest: &str| rest.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'));
    tag.and_then(|tag| tag.strip_prefix(TRACK.prefix)).is_some_and(plain)
}

/// Whether `url` is a file of one of the preview's own releases.
pub(crate) fn a_file(url: &str) -> bool {
    let path = url.strip_prefix("https://github.com/kaiharimoto/kai-master-tool/releases/download/");
    let Some((tag, name)) = path.and_then(|path| path.split_once('/')) else { return false };
    let plain = |part: &str| part.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    tag.strip_prefix(TRACK.prefix).is_some_and(plain) && !name.is_empty() && plain(name) && !name.contains("..")
}

/// Whether `url`, which GitHub sent a request for a file on to, is where it keeps files.
fn kept_at(url: &str) -> bool {
    let rest = url.strip_prefix("https://");
    rest.and_then(|rest| rest.split(['/', '?', '#']).next()).is_some_and(|host| FILES.contains(&host))
}

/// The installer at `url` from its byte `from` on: each piece handed to `on_piece` with the byte it begins at, which is 0
/// for a server that sends the whole of it however it is asked. `on_piece` ends it by answering an error, in its own words.
///
/// # Errors
///
/// The address is not a file of the preview's own, GitHub is not reached, or `on_piece` ended it.
pub fn installer(url: &str, from: u64, on_piece: OnPiece<'_>) -> Result<(), NetError> {
    if !a_file(url) {
        return Err(NetError::Refused(url.to_string()));
    }
    let sent_on = match crate::asked(url, (None, None), &mut crate::Said::default(), &mut |_, _| Ok(())) {
        Err(NetError::Moved(to)) => to,
        Err(why) => return Err(why),
        Ok(_) => return Err(NetError::Unreadable("GitHub did not say where the file is".to_string())),
    };
    if !kept_at(&sent_on) {
        return Err(NetError::Refused(sent_on));
    }
    crate::asked(&sent_on, (Some(from), None), &mut crate::Said::default(), on_piece).map(|_| ())
}

/// Where GitHub tells the tags of this app's own.
fn tags_of_ours() -> String {
    format!("{REPOSITORY}/git/matching-refs/tags/{}", TRACK.prefix)
}

/// Where GitHub tells the release of this app's `version`.
fn release_of(version: &str) -> String {
    format!("{REPOSITORY}/releases/tags/{}{version}", TRACK.prefix)
}

/// The newest release of the preview there is, older than this one or not; none when it has never had one.
///
/// # Errors
///
/// When GitHub is not reached, or answers what is no release.
pub fn newest() -> Result<Option<Release>, NetError> {
    let tags = crate::get(&tags_of_ours())?;
    let Some(tag) = newest_tag(&text(&tags)?).map_err(|why| NetError::Unreadable(why.to_string()))? else {
        return Ok(None);
    };
    match crate::get(&format!("{REPOSITORY}/releases/tags/{tag}")) {
        // A tag whose release is not out yet, or never came out.
        Err(NetError::Status(404)) => Ok(None),
        Err(why) => Err(why),
        Ok(answer) => one(&text(&answer)?).map(Some).map_err(|why| NetError::Unreadable(why.to_string())),
    }
}

/// The release of the preview's `version`; none when there is none by its tag.
///
/// # Errors
///
/// As [`newest`].
pub fn of(version: &str) -> Result<Option<Release>, NetError> {
    let url = release_of(version);
    if !allowed(&url) {
        return Err(NetError::Refused(url));
    }
    match crate::get(&url) {
        Err(NetError::Status(404)) => Ok(None),
        Err(why) => Err(why),
        Ok(answer) => is_of(&text(&answer)?, version).map(Some),
    }
}

/// The release GitHub answered with, held to be `version`'s own.
fn is_of(answer: &str, version: &str) -> Result<Release, NetError> {
    let release = one(answer).map_err(|why| NetError::Unreadable(why.to_string()))?;
    if release.tag_name == format!("{}{version}", TRACK.prefix) {
        Ok(release)
    } else {
        Err(NetError::Unreadable(format!("GitHub answered with another release than {version}'s")))
    }
}

/// The versions of the preview after `current`, the oldest first, by their tags alone.
///
/// # Errors
///
/// As [`newest`].
pub fn after(current: &str) -> Result<Vec<String>, NetError> {
    let tags = crate::get(&tags_of_ours())?;
    versions_after(&text(&tags)?, current).map_err(|why| NetError::Unreadable(why.to_string()))
}

/// Why GitHub gave no answer, for the person who asked: never how the request says it.
pub fn said(why: &NetError) -> String {
    match why {
        NetError::Failed(words) => unreachable::say(REPOSITORY, Some(words), None),
        NetError::Status(code) => {
            let reason = ureq::http::StatusCode::from_u16(*code).ok().and_then(|status| status.canonical_reason());
            kotlin::trim(&format!("GitHub returned {code} {}", reason.unwrap_or_default())).to_string()
        }
        NetError::Unreadable(_) => "GitHub's answer could not be read".to_string(),
        NetError::Refused(_) | NetError::Moved(_) | NetError::Stopped(_) => why.to_string(),
    }
}

fn versions_after(answer: &str, current: &str) -> Result<Vec<String>, Failure> {
    let mut all = versions(answer)?;
    let current = AppVersion::parse(current);
    all.retain(|(version, _)| version.compare(&current).is_gt());
    all.sort_by(|a, b| a.0.compare(&b.0));
    Ok(all.into_iter().filter_map(|(_, tag)| TRACK.version_of(&tag)).collect())
}

fn text(bytes: &[u8]) -> Result<String, NetError> {
    String::from_utf8(bytes.to_vec()).map_err(|why| NetError::Unreadable(why.to_string()))
}

kotlinx_class! {
    /// A tag as GitHub lists it: `refs/tags/` and its name.
    #[derive(Debug, Clone, PartialEq)]
    struct RefDto {
        "ref" => name: String = String::new(),
    }
}

/// The preview's tags in GitHub's list of them that say a version, with it.
fn versions(answer: &str) -> Result<Vec<(AppVersion, String)>, Failure> {
    let refs = kotlinx::decode::<Vec<RefDto>>(answer, &ANSWERS)?;
    let mut all = Vec::new();
    for tag in refs.iter().filter_map(|tag| tag.name.strip_prefix("refs/tags/")) {
        let Some(version) = TRACK.version_of(tag) else { continue };
        all.push((AppVersion::parse(&version), tag.to_string()));
    }
    Ok(all)
}

/// The newest of them; none among them, or none that says a version.
fn newest_tag(answer: &str) -> Result<Option<String>, Failure> {
    let mut newest: Option<(AppVersion, String)> = None;
    for (version, tag) in versions(answer)? {
        if newest.as_ref().is_none_or(|(held, _)| version.compare(held).is_gt()) {
            newest = Some((version, tag));
        }
    }
    Ok(newest.map(|(_, tag)| tag))
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::update::release_track::ReleaseAsset;

    const ANSWER: &str = r#"{"tag_name":"v1.2.3","name":null,"body":"\n  What is new.  \n","draft":false,
        "prerelease":true,"html_url":"https://example.org/r","extra":[1],
        "assets":[{"name":"a.msi","browser_download_url":"https://example.org/a.msi","size":12,"digest":"sha256:0f","id":4}]}"#;

    #[test]
    fn why_github_gave_no_answer_is_said_in_words() {
        let far = "api.github.com: Name or service not known".to_string();
        assert!(said(&NetError::Failed(far)).starts_with("This device could not look up api.github.com, so"));
        let cut = said(&NetError::Failed("Network is unreachable".into()));
        assert_eq!(
            cut,
            "Could not connect to api.github.com: the network did not answer. Check the connection and try again."
        );
        assert_eq!(said(&NetError::Status(403)), "GitHub returned 403 Forbidden");
        assert_eq!(said(&NetError::Unreadable("line 1 column 2".into())), "GitHub's answer could not be read");
    }

    #[test]
    fn a_release_is_its_tag_its_notes_and_its_files() {
        let release = one(ANSWER).unwrap();
        assert_eq!(release.version_name, "1.2.3");
        assert_eq!(release.tag_name, "v1.2.3");
        assert_eq!(release.notes, "What is new.");
        assert_eq!(release.html_url, "https://example.org/r");
        assert!(release.pre_release);
        let file = ReleaseAsset {
            name: "a.msi".to_string(),
            url: "https://example.org/a.msi".to_string(),
            size_bytes: 12,
            digest: Some("sha256:0f".to_string()),
        };
        assert_eq!(release.assets, [file]);
    }

    #[test]
    fn what_a_release_leaves_out_is_nothing_and_not_a_fault() {
        assert_eq!(one("{}").unwrap(), Release::default());
        let bare = one(r#"{"tag_name":"neue-v1.0.0","body":null,"draft":null,"assets":[{}]}"#).unwrap();
        assert_eq!((bare.version_name.as_str(), bare.notes.as_str()), ("neue-v1.0.0", ""));
        assert_eq!(
            bare.assets,
            [ReleaseAsset { name: String::new(), url: String::new(), size_bytes: 0, digest: None }]
        );
        assert!(one("not json at all {").is_err());
        assert!(one("[]").is_err());
    }

    #[test]
    fn one_v_and_then_one_large_v_are_taken_off_a_tag() {
        let version = |tag: &str| one(&format!(r#"{{"tag_name":"{tag}"}}"#)).unwrap().version_name;
        assert_eq!(version("vV1"), "1");
        assert_eq!(version("Vv1"), "v1");
        assert_eq!(version("vv1"), "v1");
        assert_eq!(version("neue-v1"), "neue-v1");
    }

    /// `words`, written with the preview's tags, with this build's own in their place: the same is asked of both builds.
    fn here(words: &str) -> String {
        words.replace(Track::PREVIEW.prefix, TRACK.prefix)
    }

    /// Claude's update at the desk asks after a version by these: in the app itself they were the preview's, which it may not ask for, so
    /// that way to update never found anything there.
    #[test]
    fn what_is_asked_of_a_version_is_this_builds_own() {
        assert!(tags_of_ours().ends_with(TRACK.prefix) && allowed(&tags_of_ours()), "{}", tags_of_ours());
        let url = release_of("2.0.0");
        assert!(url.ends_with(&format!("/{}2.0.0", TRACK.prefix)) && allowed(&url), "{url}");
    }

    /// The tags of the tracks this build has nothing to do with.
    fn others() -> Vec<&'static str> {
        [Track::NEUE, Track::PHONE, Track::PREVIEW].iter().filter(|track| **track != TRACK).map(|t| t.prefix).collect()
    }

    #[test]
    fn the_newest_of_the_previews_tags_is_the_one_asked_for() {
        let tags = |names: &[&str]| {
            let refs: Vec<String> =
                names.iter().map(|name| format!(r#"{{"ref":"refs/tags/{}","url":"u"}}"#, here(name))).collect();
            newest_tag(&format!("[{}]", refs.join(","))).unwrap()
        };
        assert_eq!(tags(&[]), None);
        assert_eq!(tags(&["neue-rs-v0.3.0", "neue-rs-v0.10.0", "neue-rs-v0.9.0"]), Some(here("neue-rs-v0.10.0")));
        assert_eq!(tags(&["neue-rs-vnext", "neue-rs-v99999999999", "neue-rs-v0.3.0"]), Some(here("neue-rs-v0.3.0")));
        assert_eq!(tags(&["another-v9.9.9", "3ds-v9.9.9"]), None, "another track's is never the preview's");
        assert!(newest_tag("{}").is_err());
        // And those after one, the oldest first.
        let all = [
            "neue-rs-v0.10.0",
            "neue-rs-v0.3.0",
            "neue-rs-vnext",
            "neue-rs-v0.4.0",
            "another-v9.9.9",
            "neue-rs-v0.3.1",
        ];
        let all: Vec<String> = all.iter().map(|name| format!(r#"{{"ref":"refs/tags/{}"}}"#, here(name))).collect();
        let after = |current: &str| versions_after(&format!("[{}]", all.join(",")), current).unwrap();
        assert_eq!(after("0.3.0"), ["0.3.1", "0.4.0", "0.10.0"]);
        assert!(after("0.10.0").is_empty());
        assert!(matches!(is_of(ANSWER, "1.2.3"), Err(NetError::Unreadable(why)) if why.contains("another release")));
        assert_eq!(is_of(&ANSWER.replace("v1.2.3", &here("neue-rs-v1.2.3")), "1.2.3").unwrap().notes, "What is new.");
        for other in ["../../v1.2.3", "0.3.0/x", "0.3.0?x"] {
            assert!(matches!(of(other), Err(NetError::Refused(_))), "{other}");
        }
    }

    #[test]
    fn only_a_file_of_the_previews_own_and_only_from_where_github_keeps_files() {
        let ours = "https://github.com/kaiharimoto/kai-master-tool/releases/download";
        assert!(a_file(&here(&format!("{ours}/neue-rs-v0.3.0/an-installer-0.3.0.msi"))));
        for other in [
            format!("{ours}/neue-rs-v0.3.0/"),
            format!("{ours}/neue-rs-v0.3.0/a/b.msi"),
            format!("{ours}/neue-rs-v0.3.0/..%2fb.msi"),
            format!("{ours}/neue-rs-v0.3.0/a..msi"),
            "https://github.com/else/kai-master-tool/releases/download/neue-rs-v0.3.0/a.msi".to_string(),
            "http://github.com/kaiharimoto/kai-master-tool/releases/download/neue-rs-v0.3.0/a.msi".to_string(),
        ] {
            let other = here(&other);
            assert!(!a_file(&other), "{other}");
            let asked = installer(&other, 0, &mut |_, _| panic!("nothing is asked"));
            assert!(matches!(asked, Err(NetError::Refused(_))), "{other}");
        }
        for other in others() {
            assert!(!a_file(&format!("{ours}/{other}1.3.0/a.msi")), "{other}");
        }
        assert!(kept_at("https://release-assets.githubusercontent.com/a?b=c"));
        for other in [
            "http://release-assets.githubusercontent.com/a",
            "https://release-assets.githubusercontent.com.evil.example/a",
            "https://evil.example/release-assets.githubusercontent.com",
            "https://x@release-assets.githubusercontent.com/a",
            "/a",
        ] {
            assert!(!kept_at(other), "{other}");
        }
    }

    #[test]
    fn only_the_previews_own_tags_and_releases_may_be_asked_for() {
        for own in [
            "/git/matching-refs/tags/neue-rs-v",
            "/releases/tags/neue-rs-v0.3.0",
            "/releases/tags/neue-rs-v1.0.0-beta.1",
        ] {
            let url = here(&format!("{REPOSITORY}{own}"));
            assert!(allowed(&url) && crate::allowed(&url), "{url}");
        }
        for other in [
            "/releases",
            "/releases/latest",
            "/releases?per_page=30",
            "/git/matching-refs/tags/neue-",
            "/git/matching-refs/tags/",
            "/releases/tags/neue-rs-v1/../../latest",
            "/releases/tags/neue-rs-v0.3.0?x=1",
            "/releases/assets/1",
            "",
        ] {
            let url = here(&format!("{REPOSITORY}{other}"));
            assert!(!allowed(&url) && !crate::allowed(&url), "{url}");
        }
        for other in others() {
            let url = format!("{REPOSITORY}/releases/tags/{other}1.2.24");
            assert!(!allowed(&url) && !crate::allowed(&url), "{url}");
        }
        assert!(!crate::allowed(&here("https://api.github.com/repos/someone/else/releases/tags/neue-rs-v0.3.0")));
        assert!(!crate::allowed(&here(
            "https://github.com/kaiharimoto/kai-master-tool/releases/download/neue-rs-v0.3.0/a.msi"
        )));
        assert!(!crate::allowed(&here(
            "http://api.github.com/repos/kaiharimoto/kai-master-tool/releases/tags/neue-rs-v0.3.0"
        )));
    }

    /// `cargo test -p neue-net -- --ignored` asks GitHub: the newest preview's Linux installer whole, in two halves.
    #[test]
    #[ignore = "it asks GitHub for about ten megabytes"]
    fn the_newest_preview_s_installer_comes_in_two_halves_and_is_what_was_published() {
        use neue_core::update::download::{Seen, Wanted};
        let release = newest().expect("GitHub answered").expect("a preview");
        let asset = release.assets.iter().find(|asset| asset.name.contains(".deb")).expect("Linux's");
        let wanted = Wanted::of(asset).expect("it can be checked");
        let half = wanted.size / 2;
        let mut seen = Seen::default();
        let first = installer(&wanted.url, 0, &mut |_, piece| {
            let room = usize::try_from(half - seen.length()).expect("small").min(piece.len());
            seen.take(&piece[..room]);
            if seen.length() == half { Err("cut off".to_string()) } else { Ok(()) }
        });
        assert!(matches!(first, Err(NetError::Stopped(why)) if why == "cut off"));
        let mut begun = None;
        installer(&wanted.url, half, &mut |at, piece| {
            begun.get_or_insert(at);
            seen.take(piece);
            Ok(())
        })
        .expect("the rest");
        assert_eq!(begun, Some(half), "from where it was asked");
        assert_eq!(seen.is(&wanted), Ok(()));
    }
}
