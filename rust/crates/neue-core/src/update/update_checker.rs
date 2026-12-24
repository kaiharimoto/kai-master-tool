//! `core/update/UpdateChecker.kt`: whether the running build should be replaced by the newest full release. A pre-release is
//! passed over unless the running build is one.
//!
//! Parity lane: `operator-updates`.

use super::AppVersion;
use super::github_release_api::apk;
use super::release_track::Release;
use crate::kotlin::NumberFormatError;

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
///
/// # Errors
///
/// Where Kotlin throws: a version with a number too long to be read.
pub fn check(
    answered: Result<Option<Release>, Option<String>>,
    current: &str,
) -> Result<UpdateStatus, NumberFormatError> {
    let release = match answered {
        Err(why) => {
            let words = why.unwrap_or_else(|| "Could not reach GitHub to check for updates.".to_string());
            return Ok(UpdateStatus::Failed(words));
        }
        Ok(None) => return Ok(UpdateStatus::UpToDate),
        Ok(Some(release)) => release,
    };
    if (release.pre_release && !AppVersion::parse(current)?.is_pre_release())
        || !AppVersion::is_newer(current, &release.version_name)?
    {
        return Ok(UpdateStatus::UpToDate);
    }
    let has_apk = apk(&release).is_some();
    Ok(if has_apk { UpdateStatus::Available(release) } else { UpdateStatus::AvailableWithoutApk(release) })
}
