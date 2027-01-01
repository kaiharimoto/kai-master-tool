//! The desk's ways to a synced place (`SyncPlatform.jvm.kt`): a folder on this computer, a `WebDAV` server, and the browser
//! coming back from a sign-in; and to the person's own site.

use std::path::{Path, PathBuf};

use neue_core::sync::http::Http;
use neue_core::sync::sync::{SyncError, SyncStore};
use neue_net::places::Carrier;
use neue_net::{NetError, sign_in};
use neue_pages::art_library::{Newer, Ways as ArtWays};
use neue_pages::site::Reach;
use neue_pages::sync::{Drive, Ways};
use neue_profile::DataRoot;
use neue_store::folder_place::FolderPlace;

/// The desk's, with the person's own folder, which is said as `~`.
pub struct Desk {
    home: Option<PathBuf>,
}

impl Desk {
    /// This computer's.
    pub fn new() -> Self {
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
        Desk { home: home.filter(|home| home.is_absolute()) }
    }
}

impl Ways for Desk {
    fn folder(&self, folder: &str, device: &str) -> Result<Box<dyn SyncStore>, SyncError> {
        Ok(Box::new(FolderPlace::new(Path::new(folder)).of(device)))
    }

    fn folder_label(&self, folder: &str) -> String {
        let below = self.home.as_ref().and_then(|home| Path::new(folder).strip_prefix(home).ok());
        below.map_or_else(|| folder.to_string(), |below| Path::new("~").join(below).display().to_string())
    }

    fn web_dav(&self, address: &str) -> Result<Box<dyn Http>, String> {
        Carrier::web_dav(address).map(|carrier| Box::new(carrier) as Box<dyn Http>)
    }

    /// Where this build is registered with Google; elsewhere it is said that it comes.
    fn drive(&self) -> Option<Drive> {
        let (id, secret) = sign_in::registration()?;
        Some(Drive { http: Box::new(Carrier::drive()), id, secret })
    }

    fn come_back(&self, page: &str, state: &str, stopped: &dyn Fn() -> bool) -> Result<String, SyncError> {
        sign_in::come_back(page, state, stopped).map_err(SyncError::Said)
    }

    fn random(&self, length: usize) -> Result<String, SyncError> {
        sign_in::random(length).map_err(SyncError::Said)
    }

    fn log(&self, line: &str) {
        crate::crashes::event(line);
    }
}

/// The way a guide goes up on the person's own site: GitHub, and the pictures it names.
pub struct ToSite(pub DataRoot);

impl Reach for ToSite {
    fn github(&self) -> Box<dyn Http + Send> {
        Box::new(Carrier::github())
    }

    fn picture(&self, url: &str) -> Option<Vec<u8>> {
        neue_host::kept::picture(&self.0, url, &|url| neue_net::get(url).ok())
    }
}

/// Every card's original, from the pictures' own server alone.
pub struct Originals;

impl ArtWays for Originals {
    fn may_ask(&self, url: &str) -> bool {
        neue_net::allowed(url)
    }

    fn picture(&self, url: &str) -> Result<Option<Vec<u8>>, String> {
        match neue_net::get(url) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(NetError::Status(404)) => Ok(None),
            Err(why) => Err(why.to_string()),
        }
    }

    fn newer(&self, url: &str, since: Option<&str>) -> Result<Newer, String> {
        match neue_net::newer(url, since) {
            Ok(None) => Ok(Newer::Same),
            Ok(Some(now)) => Ok(Newer::Is(now.bytes, now.when)),
            Err(NetError::Status(404)) => Ok(Newer::Nowhere),
            Err(why) => Err(why.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_of_the_persons_own_is_said_from_their_own() {
        let home = std::env::temp_dir();
        let desk = Desk { home: Some(home.clone()) };
        let below = home.join("Cloud").join("Neue").display().to_string();
        assert_eq!(desk.folder_label(&below), Path::new("~").join("Cloud").join("Neue").display().to_string());
        let beside = format!("{}-other", home.display().to_string().trim_end_matches(['/', '\\']));
        assert_eq!(desk.folder_label(&beside), beside);
        assert_eq!(desk.drive().is_some(), sign_in::registration().is_some());
    }
}
