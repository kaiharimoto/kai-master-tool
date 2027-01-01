//! `core/sync/WebDavStore.kt`: a `WebDAV` folder as a store: Nextcloud, a NAS, any server that speaks it. The files go in a
//! folder of the app's own under the address given, made the first time something is written there.
//!
//! Parity lane: `sync-cloud`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use super::http::{Answer, Http, Request, path_part, url_decode};
use super::sync::{BLOBS, DEVICES, SyncError, SyncStore};
use crate::ai::providers::providers::plain_http_allowed;
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::ydk::deck_exports::base64;

/// `WebDavStore.ROOT`: the app's folder.
pub const ROOT: &str = "NeueMasterTool";

const PROPFIND: &str = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getcontentlength/></d:prop></d:propfind>"#;

/// `WebDavStore.PRESETS`: where the common services keep theirs, for the address field's hints.
pub const PRESETS: &[(&str, &str)] = &[
    ("Nextcloud", "https://your.server/remote.php/dav/files/USER/"),
    ("ownCloud", "https://your.server/remote.php/webdav/"),
    ("Koofr", "https://app.koofr.net/dav/Koofr/"),
    ("pCloud", "https://webdav.pcloud.com/"),
    ("Synology", "https://your.nas:5006/home/"),
];

/// `WebDavStore`.
pub struct WebDavStore<'a> {
    http: &'a dyn Http,
    root: String,
    auth: String,
    label: String,
    made: Cell<bool>,
    /// How long each file was as it was last listed, by its folder.
    lengths: RefCell<HashMap<String, HashMap<String, i64>>>,
}

impl<'a> WebDavStore<'a> {
    /// `WebDavStore(http, url, user, password, label)`.
    #[must_use]
    pub fn new(http: &'a dyn Http, url: &str, user: &str, password: &str, label: &str) -> Self {
        Self {
            http,
            root: format!("{}/{ROOT}/", kotlin::trim(url).trim_end_matches('/')),
            auth: format!("Basic {}", base64(format!("{user}:{password}").as_bytes())),
            label: label.to_string(),
            made: Cell::new(false),
            lengths: RefCell::default(),
        }
    }

    /// `test()`: signs in and reads the folder, before a connection is saved.
    ///
    /// # Errors
    ///
    /// The server could not be reached or would not.
    pub fn test(&self) -> Result<(), SyncError> {
        self.make_folders().and_then(|()| self.list(DEVICES)).map(|_| ()).map_err(untried)
    }

    fn make_folders(&self) -> Result<(), SyncError> {
        for folder in [self.root.clone(), format!("{}{DEVICES}/", self.root), format!("{}{BLOBS}/", self.root)] {
            let r = self.call(Request::new("MKCOL", folder))?;
            // 201 made it, 405 has it already; some servers answer 301 or 200 for one that is there.
            if ![200, 201, 204, 301, 405].contains(&r.status) {
                check(&r, "make the folder")?;
            }
        }
        self.made.set(true);
        Ok(())
    }

    fn call(&self, mut request: Request) -> Result<Answer, SyncError> {
        request.headers.push(("Authorization", self.auth.clone()));
        self.http.send(&request).map_err(|_| {
            SyncError::said("The server could not be reached. Check the address and that this device is online.")
        })
    }

    fn at(&self, name: &str) -> String {
        format!("{}{}", self.root, name.split('/').map(path_part).collect::<Vec<_>>().join("/"))
    }

    fn put(&self, name: &str, bytes: &[u8]) -> Result<Answer, SyncError> {
        self.call(Request::new("PUT", self.at(name)).with("application/octet-stream", bytes.to_vec()))
    }
}

/// `SENT_ON`: said of a server that sends on to an address on the internet without encryption, which nothing goes to.
const SENT_ON: &str = "The server sends this device on to an address that is not encrypted, so it was not followed. Check the \
    server's own https setting.";

/// A list with an address nobody can read: what else it holds is not known, so nothing is synced by it (B150).
const UNREAD: &str = "The server's list of files could not be read. Try again, or ask whoever runs it.";

/// `why`, of a server that is not kept yet, so that nothing tries it again by itself.
#[must_use]
pub fn untried(why: SyncError) -> SyncError {
    match why {
        SyncError::Busy(said, _) => SyncError::Said(format!("{}{SOON}", said.trim_end_matches(AGAIN))),
        why => why,
    }
}

const PAGE: &str = "The server answered with a page instead of a list of files: a network's sign-in page may be in the way, \
                    or the address is not a WebDAV folder's.";
const AGAIN: &str = " Sync will try again in a few minutes.";
const SOON: &str = " Try again in a few minutes.";

/// `WebDavStore.WAIT_MOST_MS`: the longest a server is left alone, however long it asks.
pub const WAIT_MOST_MS: i64 = 180_000;

/// `WebDavStore.waitMs(header)`: what a `Retry-After` asks for: its seconds, or for a date, which is not read, the longest there is
/// (B1167).
#[must_use]
pub fn wait_ms(header: Option<&str>) -> Option<i64> {
    let said = header.map(kotlin::trim).filter(|said| !said.is_empty())?;
    let seconds = said.bytes().all(|b| b.is_ascii_digit()).then(|| said.parse::<i64>().ok()).flatten();
    Some(seconds.map_or(WAIT_MOST_MS, |s| s.min(WAIT_MOST_MS / 1000) * 1000))
}

/// Whether what a server says of a folder is a list, and all of it. A page to sign in on is no empty folder: nothing would be kept, and
/// nobody told (B1165). Nor is a list cut off on its way, whatever the server's word for it: the other device's news would be missed,
/// and the sync said to have gone well (B1230).
fn whole(said: &str) -> Result<(), SyncError> {
    const CLOSED: &str = r"</(?:[A-Za-z0-9]+:)?multistatus\s*>|<(?:[A-Za-z0-9]+:)?multistatus(?:\s[^>]*)?/>";
    if !said.contains("multistatus") {
        return Err(SyncError::said(PAGE));
    }
    if Regex::new(CLOSED, false).find(said).is_some() { Ok(()) } else { Err(SyncError::said(UNREAD)) }
}

/// What a list says `about` the folder itself. That has a status of its own, or one for each kind of its properties: what it lacks of
/// those is no matter.
fn own_status(about: &str) -> i32 {
    let status = Regex::new(r"<(?:[A-Za-z0-9]+:)?status[^>]*>\s*HTTP/[0-9.]+\s+([0-9]{3})", false);
    let own = status.find(about).filter(|_| !about.contains("propstat"));
    own.and_then(|m| m.group(1).parse().ok()).unwrap_or(200)
}

fn check(r: &Answer, doing: &str) -> Result<(), SyncError> {
    if r.ok() {
        return Ok(());
    }
    let on = r.on.as_deref().map(kotlin::trim).filter(|_| (300..=399).contains(&r.status));
    let plain = |on: &&str| on.to_ascii_lowercase().starts_with("http://") && !plain_http_allowed(on);
    Err(if on.as_ref().is_some_and(plain) {
        SyncError::said(SENT_ON)
    } else {
        refused(r.status, doing, r.retry_after.as_deref())
    })
}

fn refused(code: i32, doing: &str, wait: Option<&str>) -> SyncError {
    let busy = |why: &str| SyncError::Busy(format!("{why}{AGAIN}"), wait_ms(wait));
    SyncError::Said(match code {
        429 => return busy("The server asked the app to slow down."),
        503 => return busy("The server is busy, or being looked after."),
        401 => {
            return SyncError::SignIn(
                "The server refused the sign-in. Check the user name, and use an app password where the service has them."
                    .to_string(),
            );
        }
        403 => format!("The server would not let this account {doing}. Check its permissions."),
        404 => "The address was not found. It should be the WebDAV address of a folder.".to_string(),
        507 => "The server is out of space.".to_string(),
        code => format!("The server could not {doing} ({code})."),
    })
}

/// An address as a decoded path, without its scheme and host.
fn path(href: &str) -> Result<String, SyncError> {
    let after = href.split_once("://").map(|(_, rest)| rest.split_once('/').map_or("", |(_, path)| path));
    let path = after.map_or_else(|| href.to_string(), |p| format!("/{p}"));
    url_decode(&path, false).ok_or_else(|| SyncError::said(UNREAD))
}

impl SyncStore for WebDavStore<'_> {
    fn label(&self) -> String {
        self.label.clone()
    }

    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        let url = format!("{}{}/", self.root, folder.trim_matches('/'));
        let mut request = Request::new("PROPFIND", url.clone()).with("application/xml", PROPFIND.into());
        request.headers.push(("Depth", "1".to_string()));
        let r = self.call(request)?;
        if r.status == 404 {
            return Ok(Vec::new());
        }
        check(&r, "list the folder")?;
        let own = path(&url)?;
        // The mark may name its own namespace (B1230).
        let href = Regex::new(r"<(?:[A-Za-z0-9]+:)?href(?:\s[^>]*)?>([^<]+)</(?:[A-Za-z0-9]+:)?href\s*>", false);
        let length = Regex::new(r"<(?:[A-Za-z0-9]+:)?getcontentlength[^>]*>\s*([0-9]+)\s*</", false);
        let said = r.text();
        whole(&said)?;
        let hrefs = href.find_all(&said);
        // A match says its places in characters.
        let places: Vec<usize> = said.char_indices().map(|(at, _)| at).chain([said.len()]).collect();
        let mut out: Vec<String> = Vec::new();
        let mut long: HashMap<String, i64> = HashMap::new();
        for (i, found) in hrefs.iter().enumerate() {
            let of = path(kotlin::trim(found.group(1)))?;
            // What is said of a file stands between its address and the next one's.
            let till = hrefs.get(i + 1).map_or(said.len(), |next| places[next.start]);
            let about = &said[places[found.end]..till];
            if of.trim_end_matches('/') == own.trim_end_matches('/') {
                match own_status(about) {
                    404 => return Ok(Vec::new()),
                    code if code >= 400 => return Err(refused(code, "list the folder", None)),
                    _ => continue,
                }
            }
            let name = of.rsplit('/').next().unwrap_or(&of);
            if name.is_empty() {
                continue;
            }
            out.push(name.to_string());
            if let Some(n) = length.find(about).and_then(|m| m.group(1).parse().ok()) {
                long.insert(name.to_string(), n);
            }
        }
        self.lengths.borrow_mut().insert(folder.trim_matches('/').to_string(), long);
        Ok(out)
    }

    fn lengths(&self, folder: &str) -> Option<HashMap<String, i64>> {
        self.lengths.borrow().get(folder.trim_matches('/')).cloned()
    }

    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        let r = self.call(Request::new("GET", self.at(name)))?;
        if r.status == 404 {
            return Ok(None);
        }
        check(&r, "read a file")?;
        Ok(Some(r.body))
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        if !self.made.get() {
            self.make_folders()?;
        }
        let mut r = self.put(name, bytes)?;
        if r.status == 409 || r.status == 404 {
            // The folder went missing since: it is made again and the file tried once more.
            self.made.set(false);
            self.make_folders()?;
            r = self.put(name, bytes)?;
        }
        check(&r, "write a file")
    }

    fn delete(&self, name: &str) -> Result<(), SyncError> {
        let r = self.call(Request::new("DELETE", self.at(name)))?;
        if r.status == 404 { Ok(()) } else { check(&r, "delete a file") }
    }
}
