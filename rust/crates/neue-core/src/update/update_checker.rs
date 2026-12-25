//! `core/update/UpdateChecker.kt`: whether the running build should be replaced by the newest full release. A pre-release is
//! passed over unless the running build is one.
//!
//! Parity lane: `operator-updates`.

use super::AppVersion;
use super::github_release_api::apk;
use super::release_track::Release;

/// `UpdateStatus`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    /// `UpToDate`.
    UpToDate,
    /// `Available`: with its APK.
    Available(Release),
    /// `AvailableWithoutApk`: newer, its APK not there yet.
    AvailableWithoutApk(Release),
    /// `Failed`: why, in words.
    Failed(String),
}

/// `check()`, given what GitHub answered: none before the first release is published, or a failure with what it said.
#[must_use]
pub fn check(answered: Result<Option<Release>, Option<String>>, current: &str) -> UpdateStatus {
    let release = match answered {
        Err(why) => {
            let words = why.unwrap_or_else(|| "Could not reach GitHub to check for updates.".to_string());
            return UpdateStatus::Failed(words);
        }
        Ok(None) => return UpdateStatus::UpToDate,
        Ok(Some(release)) => release,
    };
    if (release.pre_release && !AppVersion::parse(current).is_pre_release())
        || !AppVersion::is_newer(current, &release.version_name)
    {
        return UpdateStatus::UpToDate;
    }
    let has_apk = apk(&release).is_some();
    if has_apk { UpdateStatus::Available(release) } else { UpdateStatus::AvailableWithoutApk(release) }
}
