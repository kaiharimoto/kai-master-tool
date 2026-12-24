//! `core/update/GitHubReleaseApi.kt`: the releases GitHub answers, read as Kotlin reads them. Asking is the caller's.
//!
//! Parity lane: `operator-updates`.

use super::release_track::{Release, ReleaseAsset, ends_in};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// `DEFAULT_OWNER`.
pub const OWNER: &str = "kaiharimoto";
/// `DEFAULT_REPO`: the repository's own name: a name it was moved from is one anybody can register.
pub const REPO: &str = "kai-master-tool";
/// `DEFAULT_BASE_URL`.
pub const BASE_URL: &str = "https://api.github.com";
/// The headers every request carries.
pub const HEADERS: [(&str, &str); 2] =
    [("Accept", "application/vnd.github+json"), ("X-GitHub-Api-Version", "2022-11-28")];

/// Where the newest full release is, the APK's by construction.
#[must_use]
pub fn latest_url() -> String {
    format!("{BASE_URL}/repos/{OWNER}/{REPO}/releases/latest")
}

/// Where the most recent releases of every track are, pre-releases among them.
#[must_use]
pub fn releases_url(per_page: i32) -> String {
    format!("{BASE_URL}/repos/{OWNER}/{REPO}/releases?per_page={per_page}")
}

kotlinx_class! {
    /// `ReleaseDto`.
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
    /// `AssetDto`, and what GitHub says of a file's bytes, which Kotlin does not read yet.
    #[derive(Debug, Clone, PartialEq)]
    struct AssetDto {
        "name" => name: String = String::new(),
        "browser_download_url" => browser_download_url: String = String::new(),
        "size" => size: i64 = 0,
        "digest" => digest: Option<String> = None,
    }
}

/// `YgoProDeckApi.json`, the settings Kotlin's client reads every answer with.
pub const ANSWERS: Config = Config {
    ignore_unknown_keys: true,
    is_lenient: true,
    coerce_input_values: true,
    explicit_nulls: false,
    ..Config::DEFAULT
};

/// `ReleaseDto.toDomain`: the tag over the name, which is free text and often blank.
fn release(dto: ReleaseDto) -> Release {
    let tag = dto.tag_name.strip_prefix('v').unwrap_or(&dto.tag_name);
    let file =
        |a: AssetDto| ReleaseAsset { name: a.name, url: a.browser_download_url, size_bytes: a.size, digest: a.digest };
    Release {
        version_name: tag.strip_prefix('V').unwrap_or(tag).to_string(),
        notes: kotlin::trim(dto.body.as_deref().unwrap_or("")).to_string(),
        html_url: dto.html_url,
        pre_release: dto.prerelease,
        assets: dto.assets.into_iter().map(file).collect(),
        tag_name: dto.tag_name,
    }
}

/// One release as GitHub answers it.
///
/// # Errors
///
/// Where Kotlin's reader refuses it.
pub fn one(answer: &str) -> Result<Release, Failure> {
    kotlinx::decode::<ReleaseDto>(answer, &ANSWERS).map(release)
}

/// A list of them, the drafts left out.
///
/// # Errors
///
/// Where Kotlin's reader refuses it.
pub fn many(answer: &str) -> Result<Vec<Release>, Failure> {
    let all = kotlinx::decode::<Vec<ReleaseDto>>(answer, &ANSWERS)?;
    Ok(all.into_iter().filter(|r| !r.draft).map(release).collect())
}

/// `Release.apkUrl` and `apkSizeBytes`: the first APK attached, `hasApk` whether there is one.
#[must_use]
pub fn apk(release: &Release) -> Option<&ReleaseAsset> {
    release.assets.iter().find(|a| ends_in(&a.name, ".apk"))
}
