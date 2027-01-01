//! Android's ways to a synced place (`SyncPlatform.android.kt`): a folder the system's picker granted, a `WebDAV` server, and
//! the browser coming back from a sign-in; and the Keystore the person's passwords are shut with.

use neue_ai::{gemini, offers};
use neue_core::ai::providers::providers::{Os, Provider};
use neue_core::ai::video::gemini_video;
use neue_core::ai::wire::unreachable::NoList;
use neue_core::sync::http::Http;
use neue_core::sync::sync::{SyncError, SyncStore};
use neue_net::live::Stop;
use neue_net::places::Carrier;
use neue_net::{NetError, sign_in};
use neue_pages::ai::setup::{Ran, Ways as SetupWays};
use neue_pages::art_library::{Newer, Ways as ArtWays};
use neue_pages::site::Reach;
use neue_pages::sync::{Drive, Ways};
use neue_profile::DataRoot;
use neue_store::secrets::Seal;
use neue_store::tree_place::{self, Document, Documents, TreePlace};

use crate::awake::Awake;
use crate::{platform, remote_keys};

/// Where the browser hands back to the app once signed in (the front door's intent filter): the preview's own, since the
/// Kotlin app's may be beside it.
const BACK: &str = neue_core::edition::THIS.back;

/// What keeps the app alive out of sight: a desk followed, a sign-in waited for.
pub static AWAKE: Awake = Awake::by(remote_keys::follow);

/// The device's.
pub struct Device;

/// The documents of the granted folder of this address.
struct Granted(String);

fn one(words: Vec<String>, folder: bool) -> Result<Document, String> {
    let [id, name] = <[String; 2]>::try_from(words).map_err(|_| "the system did not answer")?;
    Ok(Document { id, name, folder })
}

impl Documents for Granted {
    fn root(&self) -> Result<String, String> {
        platform::tree_root(&self.0)
    }

    fn children(&self, id: &str) -> Result<Vec<Document>, String> {
        let words = platform::tree_children(&self.0, id)?;
        let each = words.chunks_exact(3);
        Ok(each.map(|w| Document { id: w[0].clone(), name: w[1].clone(), folder: w[2] == "folder" }).collect())
    }

    fn make(&self, parent: &str, name: &str, folder: bool) -> Result<Document, String> {
        one(platform::tree_make(&self.0, parent, name, folder)?, folder)
    }

    fn read(&self, id: &str, most: u64) -> Result<Option<Vec<u8>>, String> {
        platform::tree_read(&self.0, id, most)
    }

    fn write(&self, id: &str, bytes: &[u8]) -> Result<(), String> {
        platform::tree_write(&self.0, id, bytes)
    }

    fn rename(&self, id: &str, name: &str) -> Result<Document, String> {
        one(platform::tree_rename(&self.0, id, name)?, false)
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        platform::tree_delete(&self.0, id)
    }
}

impl Ways for Device {
    fn folder(&self, folder: &str, device: &str) -> Result<Box<dyn SyncStore>, SyncError> {
        Ok(Box::new(TreePlace::new(self.folder_label(folder), Granted(folder.to_string())).of(device)))
    }

    fn folder_label(&self, folder: &str) -> String {
        platform::tree_root(folder).map_or_else(|_| folder.to_string(), |root| tree_place::label(&root).to_string())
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

    fn way_back(&self) -> Option<&'static str> {
        Some(BACK)
    }

    fn wait_awake(&self, waiting: Option<(&str, &str)>) {
        AWAKE.hold("sign-in", waiting);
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

/// Android's Keystore (`Keys.java`), and nothing said of why it would not: a word of that could be a word of the keys.
pub struct Keystore;

impl Seal for Keystore {
    fn shut(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        platform::keystore(false, plain).ok_or_else(|| "The keys could not be shut away.".to_string())
    }

    fn open(&self, kept: &[u8]) -> Result<Vec<u8>, String> {
        platform::keystore(true, kept).ok_or_else(|| "The keys file could not be opened.".to_string())
    }

    // Another is made as the next is shut (`Keys.shut`), so there is nothing to begin.
    fn lost(&self, kept: &[u8]) -> bool {
        platform::keystore_lost(kept)
    }
}

/// What setting up a connection to Ai reaches of a phone: a provider over the network alone. No command-line app runs here.
pub struct Setup;

impl SetupWays for Setup {
    fn runs_apps(&self) -> bool {
        false
    }

    fn os(&self) -> Os {
        Os::Android
    }

    fn env(&self, _: &str) -> Option<String> {
        None
    }

    fn which(&self, _: &str, _: Option<&str>) -> Option<String> {
        None
    }

    fn run(&self, _: &[&str], _: u64) -> Ran {
        Ran { exit: -1, ..Ran::default() }
    }

    fn open_terminal(&self, _: &str) -> bool {
        false
    }

    fn models(&self, provider: &'static Provider, key: &str, base: Option<&str>) -> Result<Vec<String>, NoList> {
        offers::models(provider, key, base)
    }

    fn calls_tools(&self, provider: &'static Provider, key: &str, base: &str, model: &str) -> Result<bool, NoList> {
        offers::calls_tools(provider, key, base, model)
    }

    fn watches(&self, key: &str) -> Result<String, String> {
        gemini::check(gemini_video::BASE, key, &Stop::new())
    }
}
