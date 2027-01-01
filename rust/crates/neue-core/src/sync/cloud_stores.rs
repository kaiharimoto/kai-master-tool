//! `core/sync/CloudStores.kt`: Google Drive's hidden app folder as a store, and a refused call in words that say what to do.
//! Drive has no folders there: a file's name is its whole path, and the names are read once a sync to find each file's id.
//!
//! Parity lane: `sync-cloud`.
#![allow(clippy::case_sensitive_file_extension_comparisons)]

use std::cell::RefCell;
use std::collections::HashMap;

use super::cloud_sign_in::{Cloud, DRIVE, unreached};
use super::hash_order::HashOrdered;
use super::http::{Answer, Http, Request, field, items, json_object, object, url_parameter};
use super::sha256;
use super::sync::{DEVICES, SyncError, SyncStore};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `CloudErrors.DRIVE_BOX`: what Google's page asks leave for, as it words it.
pub const DRIVE_BOX: &str = "“See, create, and delete its own configuration data in your Google Drive”";

const API: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";

/// `CloudErrors.explain(label, code, body, doing)`: the service's own reason read from its answer.
/// What is not in the shape Google gives it is passed over (B150).
#[must_use]
pub fn explain(label: &str, code: i32, body: &str, doing: &str) -> String {
    let root = json_object(body).unwrap_or_default();
    let none = Object::default();
    let error = root.get("error").and_then(Element::as_object).unwrap_or(&none);
    let mut reasons: Vec<&str> = Vec::new();
    let list = |key: &str| match error.get(key) {
        Some(Element::Array(items)) => items.as_slice(),
        _ => &[],
    };
    for e in list("errors").iter().chain(list("details")) {
        reasons.extend(e.as_object().and_then(|e| content(e.get("reason"))));
    }
    reasons.extend(content(error.get("status")));
    let message = content(error.get("message")).filter(|m| !kotlin::is_blank(m));
    let said = |any: &[&str]| reasons.iter().any(|r| any.contains(r));
    let colon = message.map_or_else(|| ".".to_string(), |m| format!(": {m}"));
    if said(&["accessNotConfigured", "SERVICE_DISABLED"]) {
        let project = message.and_then(|m| Regex::new(r"project (\d+)", false).find(m));
        let project = project.map(|p| format!("?project={}", p.group(1))).unwrap_or_default();
        format!(
            "The {label} API is switched off for this app's Google Cloud project, so {label} refuses every request — \
             signing in again will not help. Whoever registered the app turns it on: \
             https://console.cloud.google.com/apis/library/drive.googleapis.com{project} › Enable."
        )
    } else if said(&["insufficientPermissions", "ACCESS_TOKEN_SCOPE_INSUFFICIENT", "insufficientScopes"]) {
        format!(
            "{label} was not given leave to keep the app's files. Sign in again in Settings › Data & offline › Device sync, and on Google's page tick {DRIVE_BOX}."
        )
    } else if said(&["storageQuotaExceeded"]) || code == 507 {
        format!("Your {label} is full.")
    } else if said(&["rateLimitExceeded", "userRateLimitExceeded"]) || code == 429 {
        format!("{label} asked the app to slow down. Sync will try again in a few minutes.")
    } else if code == 401 {
        format!("{label} has signed this device out. Sign in again in Settings › Data & offline › Device sync.")
    } else if code == 403 {
        format!(
            "{label} would not let the app {doing}{colon} Signing in again in Settings › Data & offline › Device sync may help."
        )
    } else {
        format!("{label} could not {doing} ({code}){colon}")
    }
}

/// `(e as? JsonPrimitive)?.content`.
fn content(e: Option<&Element>) -> Option<&str> {
    match e? {
        Element::Primitive { content, .. } => Some(content),
        _ => None,
    }
}

/// What gives a current access token, a new one when the last has run out, or is the one given, which the service refused.
pub type Token<'a> = &'a dyn Fn(Option<&str>) -> Result<String, SyncError>;

/// `GoogleDriveStore`: one sync's view of the folder. The names are read once, so a store lives for one sync.
pub struct GoogleDriveStore<'a> {
    http: &'a dyn Http,
    cloud: &'static Cloud,
    token: Token<'a>,
    label: String,
    /// Each file's id, by its name.
    ids: RefCell<Option<HashOrdered<String>>>,
    /// Drive's own hash of each file as listed, but for one this store has written since.
    sums: RefCell<HashOrdered<String>>,
}

impl<'a> GoogleDriveStore<'a> {
    /// `GoogleDriveStore(http, token, account)`.
    #[must_use]
    pub fn new(http: &'a dyn Http, token: Token<'a>, account: &str) -> Self {
        let whose = if kotlin::is_blank(account) { String::new() } else { format!(" · {account}") };
        let label = format!("{}{whose}", DRIVE.label);
        Self { http, cloud: &DRIVE, token, label, ids: RefCell::default(), sums: RefCell::default() }
    }

    fn call(&self, mut request: Request) -> Result<Answer, SyncError> {
        let token = (self.token)(None)?;
        let send = |request: &Request| self.http.send(request).map_err(|_| unreached(self.cloud));
        let at = request.headers.len();
        request.headers.push(("Authorization", format!("Bearer {token}")));
        let r = send(&request)?;
        if r.status != 401 {
            return Ok(r);
        }
        // Its hour may be up by the service's clock and not by this device's: a new one is asked for, once (B1166).
        let fresh = (self.token)(Some(&token))?;
        if fresh == token {
            return Ok(r);
        }
        request.headers[at].1 = format!("Bearer {fresh}");
        send(&request)
    }

    fn check(&self, r: &Answer, doing: &str) -> Result<(), SyncError> {
        if r.ok() {
            return Ok(());
        }
        let why = explain(self.cloud.label, r.status, &r.text(), doing);
        // The box is named where the person gave no leave for the files, which only signing in again does.
        Err(if r.status == 401 || why.contains(DRIVE_BOX) { SyncError::SignIn(why) } else { SyncError::Said(why) })
    }

    /// `json(r)`: what is no JSON is not Drive's: a network has put its own page in the way (B1168).
    fn json(&self, r: &Answer) -> Result<Object, SyncError> {
        json_object(&r.text()).map_err(|_| {
            SyncError::Said(format!(
                "{} answered with a page instead of your files: a network's sign-in page may be in the way.",
                self.cloud.label
            ))
        })
    }

    /// `deviceStamps()`: a stamp for each device's manifest, asked for alone between whole syncs; none when one has none.
    ///
    /// # Errors
    ///
    /// Drive could not be read.
    pub fn device_stamps(&self) -> Result<Option<HashMap<String, String>>, SyncError> {
        let sums = RefCell::default();
        let devices = self.listing(&sums, true)?;
        let sums = sums.borrow();
        let mut out = HashMap::new();
        for (name, _) in devices.entries() {
            let Some(device) = within(name, DEVICES).filter(|_| name.ends_with(".json")) else { continue };
            let Some(sum) = sums.get(name) else { return Ok(None) };
            out.insert(device.to_string(), sum.clone());
        }
        Ok(Some(out))
    }

    fn index<T>(&self, then: impl FnOnce(&mut HashOrdered<String>) -> T) -> Result<T, SyncError> {
        if self.ids.borrow().is_none() {
            let listed = self.listing(&self.sums, false)?;
            *self.ids.borrow_mut() = Some(listed);
        }
        Ok(then(self.ids.borrow_mut().get_or_insert_default()))
    }

    fn listing(
        &self,
        sums: &RefCell<HashOrdered<String>>,
        devices_only: bool,
    ) -> Result<HashOrdered<String>, SyncError> {
        let mut out: HashOrdered<String> = HashOrdered::default();
        let mut modified: HashMap<String, String> = HashMap::new();
        let query = if devices_only {
            format!("trashed = false and name contains '{DEVICES}/'")
        } else {
            "trashed = false".to_string()
        };
        let mut page = String::new();
        loop {
            let url = format!(
                "{API}?spaces=appDataFolder&pageSize=1000&fields=nextPageToken,files(id,name,md5Checksum,modifiedTime)&q={}{page}",
                url_parameter(&query)
            );
            let r = self.call(Request::new("GET", url))?;
            self.check(&r, "list its files")?;
            let o = self.json(&r)?;
            for f in items(&o, "files")? {
                let f = object(f)?;
                let need = |key: &str| field(f, key)?.ok_or_else(|| SyncError::Fault(format!("a file with no {key}")));
                let (name, id) = (need("name")?, need("id")?);
                let change = field(f, "modifiedTime")?.unwrap_or("");
                // Drive lets two files share a name, as when a create is tried again whose answer was lost.
                if let (Some(held), Some(when)) = (out.get(name), modified.get(name)) {
                    let order = kotlin::compare(when, change);
                    if order.then_with(|| kotlin::compare(held, id)).is_ge() {
                        continue;
                    }
                }
                modified.insert(name.to_string(), change.to_string());
                out.put(name.to_string(), id.to_string());
                match field(f, "md5Checksum")?.filter(|s| !kotlin::is_blank(s)) {
                    Some(sum) => sums.borrow_mut().put(name.to_string(), sum.to_string()),
                    None => sums.borrow_mut().remove(name),
                }
            }
            match field(&o, "nextPageToken")? {
                Some(next) => page = format!("&pageToken={}", url_parameter(next)),
                None => return Ok(out),
            }
        }
    }
}

/// `name` without its folder, when it is in it.
fn within<'n>(name: &'n str, folder: &str) -> Option<&'n str> {
    name.strip_prefix(folder)?.strip_prefix('/')
}

impl SyncStore for GoogleDriveStore<'_> {
    fn label(&self) -> String {
        self.label.clone()
    }

    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        self.index(|ids| ids.entries().iter().filter_map(|(n, _)| within(n, folder)).map(str::to_string).collect())
    }

    fn stamps(&self, folder: &str) -> Result<Option<HashMap<String, String>>, SyncError> {
        self.index(|_| ())?;
        let sums = self.sums.borrow();
        let of = sums.entries().into_iter().filter_map(|(n, sum)| Some((within(n, folder)?.to_string(), sum.clone())));
        Ok(Some(of.collect()))
    }

    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        let Some(id) = self.index(|ids| ids.get(name).cloned())? else { return Ok(None) };
        let r = self.call(Request::new("GET", format!("{API}/{id}?alt=media")))?;
        if r.status == 404 {
            return Ok(None);
        }
        self.check(&r, "read a file")?;
        Ok(Some(r.body))
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        let known = self.index(|ids| ids.get(name).cloned())?;
        // Forgotten once the names are read, since reading them brings the mark of what is written over (B150).
        self.sums.borrow_mut().remove(name);
        if let Some(known) = known {
            let request = Request::new("PATCH", format!("{UPLOAD}/{known}?uploadType=media"))
                .with("application/octet-stream", bytes.to_vec());
            return self.check(&self.call(request)?, "save a file");
        }
        let hash = sha256::hex(name.as_bytes());
        let boundary = format!("neue-{}", &hash[..16]);
        let mut meta = Object::default();
        meta.put("name", Element::string(name));
        meta.put("parents", Element::Array(vec![Element::string("appDataFolder")]));
        let meta = json::to_text(&Element::Object(meta));
        let mut body = format!(
            "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let request = Request::new("POST", format!("{UPLOAD}?uploadType=multipart&fields=id"))
            .with(&format!("multipart/related; boundary={boundary}"), body);
        let r = self.call(request)?;
        self.check(&r, "save a file")?;
        if let Some(id) = field(&self.json(&r)?, "id")? {
            self.index(|ids| ids.put(name.to_string(), id.to_string()))?;
        }
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), SyncError> {
        let Some(id) = self.index(|ids| ids.get(name).cloned())? else { return Ok(()) };
        let r = self.call(Request::new("DELETE", format!("{API}/{id}")))?;
        if r.status != 404 {
            self.check(&r, "delete a file")?;
        }
        self.index(|ids| ids.remove(name))?;
        self.sums.borrow_mut().remove(name);
        Ok(())
    }
}
