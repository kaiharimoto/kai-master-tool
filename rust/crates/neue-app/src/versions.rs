//! The app's own releases as Claude's update asks after them ([`neue_operator::desk::Releases`]): the ones after this version with
//! their notes, and an installer fetched and held to GitHub's own sum of it before it has a name (`neue_pages::installers`).

use neue_core::edition;
use neue_core::operator::{operator_log, unattended};
use neue_core::update::download::Wanted;
use neue_core::update::release_track::{CpuArch, DesktopOs, Release, ReleaseAsset, Track, installer_for};
use neue_host::crash;
use neue_net::releases;
use neue_operator::desk::{Install, Launch, Newer, Releases, kept_among};
use neue_pages::installers;
use neue_profile::DataRoot;

use crate::crashes;
use crate::launch::Launches;

/// `Unattended.LOG`, in the operator's folder.
fn log(root: &DataRoot) -> Option<String> {
    let bytes = root.of_this_computer().ok()?.read(&format!("{}/{}", operator_log::FOLDER, unattended::LOG)).ok()?;
    Some(neue_core::kotlin::decode_to_string(&bytes))
}

fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// Whether an update put this version here within the hour in which its crashes put it out again.
pub fn new_here(root: &DataRoot, version: &str) -> bool {
    let began = unattended::started_at(log(root).as_deref(), version);
    began.is_some_and(|at| now().saturating_sub(at) <= 2 * unattended::CRASH_WINDOW_MS)
}

/// `atLaunch(data, version)`: the first start of a version an update put here is written in the update's log; and one that crashed
/// three times within an hour of it is put out again, for the version before it. Whether that was begun, and this program is to
/// go now.
pub fn puts_back(root: &DataRoot, version: &str, launch: &Launches) -> bool {
    let Some(mut said) = log(root) else { return false };
    if unattended::first_start(Some(&said), version) {
        let line = unattended::started_line(version, now()) + "\n";
        said += &line;
        let at = format!("{}/{}", operator_log::FOLDER, unattended::LOG);
        if let Err(why) = root.of_this_computer().and_then(|own| own.append(&at, line.as_bytes())) {
            crashes::event(&format!("the update's log could not be written: {why}"));
        }
    }
    let crashed: Vec<(i64, String)> = crash::crashes(root).into_iter().map(|c| (c.at, c.version)).collect();
    if !unattended::crash_rollback(unattended::started_at(Some(&said), version), version, &crashed) {
        return false;
    }
    let times = unattended::CRASHES_TO_ROLL_BACK;
    let begins = format!("{} {version} over ", unattended::INSTALLING);
    let from = said.lines().filter_map(|line| line.rsplit_once(&begins)).next_back();
    let from = from.map(|(_, rest)| neue_core::kotlin::trim(rest).split(' ').next().unwrap_or_default().to_string());
    let there = root.of_this_computer().and_then(|own| own.list(unattended::UPDATES)).unwrap_or_default();
    let kept = |of: &str| kept_among(&there, of, launch.extension());
    let back = from.and_then(|from| Some((kept(&from)?, kept(version)?, from)));
    let Some((before, this, from)) = back.filter(|_| launch.can_install().is_ok()) else {
        crashes::event(&format!(
            "{version} crashed {times} times within an hour of its update, but there is no kept build to put back"
        ));
        return false;
    };
    let why = format!("it crashed {times} times within an hour of its update");
    crashes::event(&format!("Putting {from} back: {version} {why}"));
    let what = Install { installer: &this, kept: &before, version, from: &from, server: false };
    match launch.put_back(&what, &why) {
        Ok(()) => true,
        Err(why) => {
            crashes::event(&format!("{from} could not be put back: {why}"));
            false
        }
    }
}

/// This app's own releases: the preview's in the preview, the app's in the app.
const TRACK: Track = edition::THIS.track();

/// How many releases' notes are read at the most: more behind than this, the app is updated by hand.
const MOST: usize = 40;

/// This computer's own.
pub struct Versions {
    pub root: DataRoot,
    pub version: &'static str,
}

fn machine() -> (DesktopOs, Option<CpuArch>) {
    (DesktopOs::of(std::env::consts::OS), CpuArch::of(std::env::consts::ARCH))
}

impl Releases for Versions {
    fn newer(&self) -> Result<Option<Newer>, String> {
        let versions = releases::after(self.version).map_err(|why| why.to_string())?;
        if versions.len() > MOST {
            return Err(format!("{} releases came after this one, too many to read the notes of", versions.len()));
        }
        let mut all: Vec<Release> = Vec::new();
        for version in versions {
            // A tag whose release is not out yet is no release.
            all.extend(releases::of(&version).map_err(|why| format!("{version}: {why}"))?);
        }
        let (os, arch) = machine();
        let newest = TRACK.newest(&all, self.version, os, arch);
        let said = |release: &Release| {
            let version = TRACK.version_of(&release.tag_name)?;
            Some((version, release.notes.clone()))
        };
        Ok(newest.map(|update| (update, all.iter().filter_map(said).collect())))
    }

    fn installer_of(&self, version: &str) -> Result<Option<ReleaseAsset>, String> {
        let release = releases::of(version).map_err(|why| why.to_string())?;
        let (os, arch) = machine();
        Ok(release.and_then(|release| installer_for(&release, os, arch).cloned()))
    }

    fn keep(&self, asset: &ReleaseAsset, name: &str, keep: Option<&str>) -> Result<(), String> {
        let wanted = Wanted::of(asset).map_err(|why| why.to_string())?;
        let wanted = Wanted { name: name.to_string(), ..wanted };
        let fetch: &installers::Fetch =
            &|url, from, on_piece| releases::installer(url, from, on_piece).map_err(|why| why.to_string());
        installers::take(&self.root, &wanted, keep.as_slice(), fetch, &mut |_| {})
    }
}
