//! `core/update/NeueReleaseTrack.kt`: a track of releases told apart by its tag, the newest on it, and the installer this
//! machine takes.
//!
//! Kotlin has one such track, [`Track::NEUE`]. The preview has its own, [`Track::PREVIEW`], and asks of no other: nothing it
//! does looks at, downloads or replaces the Kotlin app.
//!
//! Parity lane: `release-track`.

use std::cmp::Ordering;

use crate::kotlin::{self, NumberFormatError};
use crate::update::AppVersion;

/// A published release (`Release`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Release {
    /// The tag with a `v` before it taken off.
    pub version_name: String,
    /// The tag as it is.
    pub tag_name: String,
    /// The release's notes, trimmed.
    pub notes: String,
    /// The release's page.
    pub html_url: String,
    /// Whether it was published as a pre-release.
    pub pre_release: bool,
    /// Every file attached.
    pub assets: Vec<ReleaseAsset>,
}

/// One file attached to a release (`ReleaseAsset`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    /// Its name.
    pub name: String,
    /// Where it is.
    pub url: String,
    /// Its size.
    pub size_bytes: i64,
    /// Its SHA-256 as GitHub says it (`sha256:…`), which Kotlin does not read; none where GitHub said none.
    pub digest: Option<String>,
}

/// The systems Neue is packaged for, and the installer each takes (`DesktopOs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopOs {
    /// Windows.
    Windows,
    /// A Mac.
    Mac,
    /// Linux.
    Linux,
    /// A phone or a tablet; never answered by [`DesktopOs::of`].
    Android,
}

impl DesktopOs {
    /// Every system, in order.
    pub const ENTRIES: [DesktopOs; 4] = [Self::Windows, Self::Mac, Self::Linux, Self::Android];

    /// What an installer's name ends in.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Windows => "msi",
            Self::Mac => "dmg",
            Self::Linux => "deb",
            Self::Android => "apk",
        }
    }

    /// The system of this name (`System.getProperty("os.name")`); any other is taken for Linux.
    #[must_use]
    pub fn of(name: &str) -> Self {
        let name = kotlin::lowercase(name);
        if name.starts_with("win") {
            Self::Windows
        } else if name.contains("mac") || name.contains("darwin") {
            Self::Mac
        } else {
            Self::Linux
        }
    }
}

/// The processor a Mac's build is for (`CpuArch`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuArch {
    /// Apple silicon.
    Arm64,
    /// Intel.
    X64,
}

impl CpuArch {
    /// Every processor, in order.
    pub const ENTRIES: [CpuArch; 2] = [Self::Arm64, Self::X64];

    /// What an installer built for it says before its ending.
    #[must_use]
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Arm64 => "arm64",
            Self::X64 => "x64",
        }
    }

    /// The processor of this name (`System.getProperty("os.arch")`); none for any other.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        match kotlin::lowercase(name).as_str() {
            "aarch64" | "arm64" => Some(Self::Arm64),
            "x86_64" | "amd64" | "x64" => Some(Self::X64),
            _ => None,
        }
    }
}

/// A newer build, and the installer for this machine if it has one (`NeueUpdate`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    /// Its version.
    pub version_name: String,
    /// Its release.
    pub release: Release,
    /// This machine's installer.
    pub installer: Option<ReleaseAsset>,
}

/// A track of releases: every tag of one shape, published as pre-releases (`NeueReleaseTrack`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Track {
    /// What its tags begin with.
    pub prefix: &'static str,
}

impl Track {
    /// The app's on a desk. The preview never asks for them.
    pub const NEUE: Track = Track { prefix: "neue-v" };

    /// The app's on a phone or a tablet, whose tags have nothing before the `v`.
    pub const PHONE: Track = Track { prefix: "v" };

    /// The preview's own (`rust/packaging/README.md`).
    pub const PREVIEW: Track = Track { prefix: "neue-rs-v" };

    /// `versionOf`: the version a tag on this track says; none for a tag off it, or one that says no version.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws: a number too long to be read ([`AppVersion::parse`]).
    pub fn version_of(self, tag: &str) -> Result<Option<String>, NumberFormatError> {
        let Some(version) = kotlin::trim(tag).strip_prefix(self.prefix) else { return Ok(None) };
        Ok((!AppVersion::parse(version)?.is_unknown()).then(|| version.to_string()))
    }

    /// `newest`: the newest release on this track that is newer than `current`; the first of those that are the same.
    ///
    /// # Errors
    ///
    /// Where [`Track::version_of`] does, on any release at all.
    pub fn newest(
        self,
        releases: &[Release],
        current: &str,
        os: DesktopOs,
        arch: Option<CpuArch>,
    ) -> Result<Option<Update>, NumberFormatError> {
        let mut on_track = Vec::new();
        for release in releases {
            if let Some(version) = self.version_of(&release.tag_name)? {
                on_track.push((version, release));
            }
        }
        let mut newest: Option<(String, &Release)> = None;
        for (version, release) in on_track {
            if !AppVersion::is_newer(current, &version)? {
                continue;
            }
            let above = match &newest {
                None => true,
                Some((held, _)) => AppVersion::parse(&version)?.compare(&AppVersion::parse(held)?) == Ordering::Greater,
            };
            if above {
                newest = Some((version, release));
            }
        }
        Ok(newest.map(|(version_name, release)| Update {
            version_name,
            installer: installer_for(release, os, arch).cloned(),
            release: release.clone(),
        }))
    }
}

/// Whether `name` ends in `ending`, in any letter case (`endsWith(…, ignoreCase = true)`).
pub(super) fn ends_in(name: &str, ending: &str) -> bool {
    let from = name.len().checked_sub(ending.len());
    from.and_then(|from| name.get(from..)).is_some_and(|end| kotlin::equals_ignore_case(end, ending))
}

/// `installerFor`: this machine's installer on `release`: the one built for its processor, then one built for no processor
/// in particular, then any at all.
#[must_use]
pub fn installer_for(release: &Release, os: DesktopOs, arch: Option<CpuArch>) -> Option<&ReleaseAsset> {
    let extension = format!(".{}", os.extension());
    let all: Vec<&ReleaseAsset> = release.assets.iter().filter(|asset| ends_in(&asset.name, &extension)).collect();
    let first = all.first().copied();
    let Some(arch) = arch else { return first };
    let built = |asset: &ReleaseAsset, arch: CpuArch| ends_in(&asset.name, &format!("-{}{extension}", arch.suffix()));
    let own = all.iter().copied().find(|asset| built(asset, arch));
    own.or_else(|| all.iter().copied().find(|asset| !CpuArch::ENTRIES.iter().any(|a| built(asset, *a)))).or(first)
}

/// `apkUpdate`: a phone's or a tablet's update: the newest full release, when it is newer than `current` and has an APK.
///
/// # Errors
///
/// Where [`AppVersion::is_newer`] does.
pub fn apk_update(latest: Option<&Release>, current: &str) -> Result<Option<Update>, NumberFormatError> {
    let Some(release) = latest.filter(|release| !release.pre_release) else { return Ok(None) };
    if !AppVersion::is_newer(current, &release.version_name)? {
        return Ok(None);
    }
    let apk = release.assets.iter().find(|asset| ends_in(&asset.name, ".apk"));
    Ok(apk.map(|apk| Update {
        version_name: release.version_name.clone(),
        release: release.clone(),
        installer: Some(apk.clone()),
    }))
}

/// `installerName`: the name a release gives an installer of the Kotlin app.
#[must_use]
pub fn installer_name(version: &str, os: DesktopOs, arch: Option<CpuArch>) -> String {
    let arch = arch.map(|arch| format!("-{}", arch.suffix())).unwrap_or_default();
    format!("neue-master-tool-{version}{arch}.{}", os.extension())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> Release {
        Release { tag_name: tag.to_string(), ..Release::default() }
    }

    #[test]
    fn the_preview_reads_its_own_tags_and_no_others() {
        let version = |tag: &str| Track::PREVIEW.version_of(tag).unwrap();
        assert_eq!(version("neue-rs-v0.3.0").as_deref(), Some("0.3.0"));
        for other in ["neue-v1.2.24", "v1.4.98", "3ds-v1.0.0", "neue-rs-v", "neue-rs-vnext", ""] {
            assert_eq!(version(other), None, "{other}");
        }
        assert_eq!(Track::NEUE.version_of("neue-rs-v0.3.0").unwrap(), None, "and Kotlin's track does not read it");
    }

    #[test]
    fn the_newest_of_the_previews_is_never_the_kotlin_app() {
        let releases = ["neue-v9.9.9", "neue-rs-v0.3.1", "neue-rs-v0.4.0", "v9.9.9", "neue-rs-v0.3.9"].map(release);
        let newest = |now: &str| {
            let found = Track::PREVIEW.newest(&releases, now, DesktopOs::Linux, None).unwrap();
            found.map(|update| update.version_name)
        };
        assert_eq!(newest("0.3.0").as_deref(), Some("0.4.0"));
        assert_eq!(newest("0.4.0"), None);
    }
}
