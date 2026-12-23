//! The preview's own releases, asked of GitHub and read as `core/update/GitHubReleaseApi.kt` reads the Kotlin app's.
//!
//! Kotlin lists every release of the repository and leaves out those of other tracks. The preview must not look at the Kotlin
//! app's, so it never asks for that list: it asks which tags begin with its own prefix, then for the release of the newest of
//! them, and [`allowed`] refuses every other address there. Nothing here downloads an installer; installing is R8's.
//!
//! Kotlin's reader is a private type behind its network client, which no lane can call, so its lines are held as text
//! (`neue-lanes/tests/settings_pins.rs`) and the reading by the tests below.

use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Failure};
use neue_core::kotlinx_class;
use neue_core::update::AppVersion;
use neue_core::update::release_track::{Release, ReleaseAsset, Track};

use crate::NetError;

/// The one host releases are asked of (`GitHubReleaseApi.DEFAULT_BASE_URL`).
pub(crate) const HOST: &str = "api.github.com";

/// This repository, by its owner and its name (`DEFAULT_OWNER`, `DEFAULT_REPO`).
const REPOSITORY: &str = "https://api.github.com/repos/kaiharimoto/kai-master-tool";

/// Whether `url` asks GitHub for the preview's own tags or for the release of one of them: nothing else there may be asked,
/// so no answer ever holds a release of the Kotlin app.
pub(crate) fn allowed(url: &str) -> bool {
    let Some(asked) = url.strip_prefix(REPOSITORY) else { return false };
    let tag = asked.strip_prefix("/git/matching-refs/tags/").or_else(|| asked.strip_prefix("/releases/tags/"));
    let plain = |rest: &str| rest.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'));
    tag.and_then(|tag| tag.strip_prefix(Track::PREVIEW.prefix)).is_some_and(plain)
}

/// The newest release of the preview there is, older than this one or not; none when it has never had one.
///
/// # Errors
///
/// When GitHub is not reached, or answers what is no release.
pub fn newest() -> Result<Option<Release>, NetError> {
    let tags = crate::get(&format!("{REPOSITORY}/git/matching-refs/tags/{}", Track::PREVIEW.prefix))?;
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

/// The newest of the preview's tags in GitHub's list of them; none among them, or none that says a version.
fn newest_tag(answer: &str) -> Result<Option<String>, Failure> {
    let refs = kotlinx::decode::<Vec<RefDto>>(answer, &ANSWERS)?;
    let mut newest: Option<(AppVersion, String)> = None;
    for tag in refs.iter().filter_map(|tag| tag.name.strip_prefix("refs/tags/")) {
        let Ok(Some(version)) = Track::PREVIEW.version_of(tag) else { continue };
        let Ok(version) = AppVersion::parse(&version) else { continue };
        if newest.as_ref().is_none_or(|(held, _)| version.compare(held).is_gt()) {
            newest = Some((version, tag.to_string()));
        }
    }
    Ok(newest.map(|(_, tag)| tag))
}

kotlinx_class! {
    /// `GitHubReleaseApi.ReleaseDto`.
    #[derive(Debug, Clone, PartialEq)]
    struct ReleaseDto {
        "tag_name" => tag_name: String = String::new(),
        "name" => name: Option<String> = None,
        "body" => body: Option<String> = None,
        "draft" => draft: bool = false,
        "prerelease" => prerelease: bool = false,
        "html_url" => html_url: String = String::new(),
        "assets" => assets: Vec<AssetDto> = Vec::new(),
    }
}

kotlinx_class! {
    /// `GitHubReleaseApi.AssetDto`.
    #[derive(Debug, Clone, PartialEq)]
    struct AssetDto {
        "name" => name: String = String::new(),
        "browser_download_url" => browser_download_url: String = String::new(),
        "size" => size: i64 = 0,
    }
}

/// `YgoProDeckApi.json`, the settings Kotlin's client reads every answer with.
const ANSWERS: Config = Config {
    ignore_unknown_keys: true,
    is_lenient: true,
    coerce_input_values: true,
    explicit_nulls: false,
    ..Config::DEFAULT
};

/// `ReleaseDto.toDomain`: the tag over the name, which is free text and often blank.
fn release(dto: ReleaseDto) -> Release {
    let tag = dto.tag_name.strip_prefix('v').unwrap_or(&dto.tag_name);
    let file = |a: AssetDto| ReleaseAsset { name: a.name, url: a.browser_download_url, size_bytes: a.size };
    Release {
        version_name: tag.strip_prefix('V').unwrap_or(tag).to_string(),
        notes: kotlin::trim(dto.body.as_deref().unwrap_or("")).to_string(),
        html_url: dto.html_url,
        pre_release: dto.prerelease,
        assets: dto.assets.into_iter().map(file).collect(),
        tag_name: dto.tag_name,
    }
}

/// One release as GitHub answers it; refused where Kotlin's reader refuses it.
fn one(answer: &str) -> Result<Release, Failure> {
    kotlinx::decode::<ReleaseDto>(answer, &ANSWERS).map(release)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = r#"{"tag_name":"v1.2.3","name":null,"body":"\n  What is new.  \n","draft":false,
        "prerelease":true,"html_url":"https://example.org/r","extra":[1],
        "assets":[{"name":"a.msi","browser_download_url":"https://example.org/a.msi","size":12,"id":4}]}"#;

    #[test]
    fn a_release_is_its_tag_its_notes_and_its_files() {
        let release = one(ANSWER).unwrap();
        assert_eq!(release.version_name, "1.2.3");
        assert_eq!(release.tag_name, "v1.2.3");
        assert_eq!(release.notes, "What is new.");
        assert_eq!(release.html_url, "https://example.org/r");
        assert!(release.pre_release);
        let file =
            ReleaseAsset { name: "a.msi".to_string(), url: "https://example.org/a.msi".to_string(), size_bytes: 12 };
        assert_eq!(release.assets, [file]);
    }

    #[test]
    fn what_a_release_leaves_out_is_nothing_and_not_a_fault() {
        assert_eq!(one("{}").unwrap(), Release::default());
        let bare = one(r#"{"tag_name":"neue-v1.0.0","body":null,"draft":null,"assets":[{}]}"#).unwrap();
        assert_eq!((bare.version_name.as_str(), bare.notes.as_str()), ("neue-v1.0.0", ""));
        assert_eq!(bare.assets, [ReleaseAsset { name: String::new(), url: String::new(), size_bytes: 0 }]);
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

    #[test]
    fn the_newest_of_the_previews_tags_is_the_one_asked_for() {
        let tags = |names: &[&str]| {
            let refs: Vec<String> =
                names.iter().map(|name| format!(r#"{{"ref":"refs/tags/{name}","url":"u"}}"#)).collect();
            newest_tag(&format!("[{}]", refs.join(","))).unwrap()
        };
        assert_eq!(tags(&[]), None);
        assert_eq!(tags(&["neue-rs-v0.3.0", "neue-rs-v0.10.0", "neue-rs-v0.9.0"]).as_deref(), Some("neue-rs-v0.10.0"));
        assert_eq!(
            tags(&["neue-rs-vnext", "neue-rs-v99999999999", "neue-rs-v0.3.0"]).as_deref(),
            Some("neue-rs-v0.3.0")
        );
        assert_eq!(tags(&["neue-v9.9.9", "v9.9.9"]), None, "another track's is never the preview's");
        assert!(newest_tag("{}").is_err());
    }

    #[test]
    fn only_the_previews_own_tags_and_releases_may_be_asked_for() {
        for own in [
            "/git/matching-refs/tags/neue-rs-v",
            "/releases/tags/neue-rs-v0.3.0",
            "/releases/tags/neue-rs-v1.0.0-beta.1",
        ] {
            let url = format!("{REPOSITORY}{own}");
            assert!(allowed(&url) && crate::allowed(&url), "{url}");
        }
        for other in [
            "/releases",
            "/releases/latest",
            "/releases?per_page=30",
            "/releases/tags/neue-v1.2.24",
            "/releases/tags/v1.4.98",
            "/git/matching-refs/tags/neue-",
            "/git/matching-refs/tags/",
            "/releases/tags/neue-rs-v1/../../latest",
            "/releases/tags/neue-rs-v0.3.0?x=1",
            "/releases/assets/1",
            "",
        ] {
            let url = format!("{REPOSITORY}{other}");
            assert!(!allowed(&url) && !crate::allowed(&url), "{url}");
        }
        assert!(!crate::allowed("https://api.github.com/repos/someone/else/releases/tags/neue-rs-v0.3.0"));
        assert!(!crate::allowed(
            "https://github.com/kaiharimoto/kai-master-tool/releases/download/neue-rs-v0.3.0/a.msi"
        ));
        assert!(!crate::allowed(
            "http://api.github.com/repos/kaiharimoto/kai-master-tool/releases/tags/neue-rs-v0.3.0"
        ));
    }
}
