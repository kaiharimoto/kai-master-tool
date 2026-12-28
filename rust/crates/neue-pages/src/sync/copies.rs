//! A copy of a device's list that a cloud's folder keeps beside it ("d1f… (conflicted copy).json", "d1f… 2.json") and that does not read
//! (`docs/rust/BUGS.md`, B809). The engine stops at any list it cannot read, since one still on its way would be read a moment later.
//! A copy that stays so would stop every sync for good, and nobody finds a file by its name in a message. So after three tries, or an
//! hour, of the same bytes, sync goes on without it. It is never deleted.
//!
//! **Nothing is lost by it.** Only a copy is passed by, and only while the list it is a copy of is there and reads; a device's own list
//! that does not read still stops the sync. What a copy alone knew is as something that comes late: a thing no list names is never
//! taken for deleted, and this device's own list keeps the newest it has seen. Once its bytes are others it is looked at anew.
//!
//! Kotlin's is `SyncCopies`, and both keep the same lines, so that what one app tried the other knows.
#![allow(clippy::case_sensitive_file_extension_comparisons)] // As the engine reads a list's name.

use std::cell::RefCell;
use std::collections::HashMap;

use neue_core::kotlin;
use neue_core::sync::sha256;
use neue_core::sync::sync::{self, DEVICES, FORMAT, Manifest, SyncError, SyncStore};
use neue_profile::DataRoot;

/// What of the copies was tried, a line each: the tries, when the first was, the sum of what it held, and its name.
const TRIED: &str = "sync/copies.txt";
/// How many syncs stop at one.
const TRIES: u32 = 3;
/// How long they do at most.
const WAITS_MS: i64 = 3_600_000;

#[derive(Clone, PartialEq, Eq)]
struct Tried {
    tries: u32,
    first: i64,
    sum: String,
    name: String,
}

/// A place whose unreadable copies are passed by in time.
pub(super) struct Copies<'a> {
    place: &'a dyn SyncStore,
    root: &'a DataRoot,
    now: i64,
    /// The names passed by in this sync, once they are known.
    passed: RefCell<Option<Vec<String>>>,
    /// Those of them passed by for the first time.
    first: RefCell<Vec<String>>,
}

impl<'a> Copies<'a> {
    pub fn of(place: &'a dyn SyncStore, root: &'a DataRoot, now: i64) -> Self {
        Self { place, root, now, passed: RefCell::default(), first: RefCell::default() }
    }

    /// The copies this sync was the first to go on without, to be said once.
    pub fn first_passed(self) -> Vec<String> {
        self.first.into_inner()
    }

    /// Which of the lists `names` this sync goes on without, each unreadable one counted.
    fn passed(&self, names: &[String]) -> Result<Vec<String>, SyncError> {
        let (was, mut now, mut out) = (tried(self.root), Vec::new(), Vec::new());
        for name in names {
            let mut own = names.iter().filter(|own| is_copy_of(name, own)).peekable();
            if own.peek().is_none() {
                continue;
            }
            // One that went away meanwhile is the engine's to meet.
            let Some(held) = self.place.read(&format!("{DEVICES}/{name}"))?.filter(|held| list(held).is_none()) else {
                continue;
            };
            let mut vouched = false;
            for own in own {
                vouched = vouched || self.vouches(own)?;
            }
            if !vouched {
                continue;
            }
            let sum = sha256::hex(&held);
            let known = was.iter().find(|t| t.name == *name && t.sum == sum);
            let mut this = known.cloned().unwrap_or(Tried { tries: 0, first: self.now, sum, name: name.clone() });
            if this.tries >= TRIES || self.now - this.first >= WAITS_MS {
                if this.tries <= TRIES {
                    self.first.borrow_mut().push(name.clone());
                }
                this.tries = TRIES + 1;
                out.push(name.clone());
            } else {
                this.tries += 1;
            }
            now.push(this);
        }
        if now != was {
            // One that cannot be written down is only tried again.
            let line = |t: &Tried| format!("{} {} {} {}\n", t.tries, t.first, t.sum, t.name);
            let text: String = now.iter().map(line).collect();
            let _ = self.root.create_dir("sync").and_then(|()| self.root.write(TRIED, text.as_bytes()));
        }
        Ok(out)
    }

    /// Whether `own` is there, reads, and is the list of the device it is named after.
    fn vouches(&self, own: &str) -> Result<bool, SyncError> {
        let held = self.place.read(&format!("{DEVICES}/{own}"))?.and_then(|held| list(&held));
        Ok(held.is_some_and(|list| own.strip_suffix(".json") == Some(list.device.as_str())))
    }
}

fn tried(root: &DataRoot) -> Vec<Tried> {
    let text = root.read(TRIED).ok().and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_default();
    let read = |line: &str| {
        let mut parts = line.splitn(4, ' ');
        Some(Tried {
            tries: parts.next()?.parse().ok()?,
            first: parts.next()?.parse().ok()?,
            sum: parts.next()?.to_string(),
            name: parts.next()?.to_string(),
        })
    };
    text.lines().filter_map(read).collect()
}

/// Whether `name` is that of the list `own` with more around it. A device's own name is one word, and never a short one: "d" or "rs-",
/// and eight to twelve letters and figures.
fn is_copy_of(name: &str, own: &str) -> bool {
    let word = |device: &str| {
        device.len() > 8
            && device.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
            && name.contains(device)
    };
    name != own && name.ends_with(".json") && own.strip_suffix(".json").is_some_and(word)
}

/// The device's list that `held` is, or None where the engine can make no sync with it.
fn list(held: &[u8]) -> Option<Manifest> {
    let read = std::str::from_utf8(held).ok().and_then(|text| sync::decode::<Manifest>(text).ok());
    read.filter(|list| {
        let sum = |hash: &str| hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        let whole = list
            .items
            .0
            .iter()
            .all(|(_, v)| v.at != i64::MAX && if v.deleted { v.hash.is_empty() } else { sum(&v.hash) });
        list.format == FORMAT && !kotlin::is_blank(&list.device) && whole
    })
}

impl SyncStore for Copies<'_> {
    fn label(&self) -> String {
        self.place.label()
    }

    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        let mut names = self.place.list(folder)?;
        if folder == DEVICES {
            // Asked more than once in a sync, it is one try.
            let known = self.passed.borrow().clone();
            let passed = match known {
                Some(passed) => passed,
                None => self.passed(&names)?,
            };
            names.retain(|name| !passed.contains(name));
            self.passed.replace(Some(passed));
        }
        Ok(names)
    }

    fn stamps(&self, folder: &str) -> Result<Option<HashMap<String, String>>, SyncError> {
        self.place.stamps(folder)
    }

    fn lengths(&self, folder: &str) -> Option<HashMap<String, i64>> {
        self.place.lengths(folder)
    }

    fn near(&self) -> bool {
        self.place.near()
    }

    fn ahead(&self, files: Vec<(String, Vec<u8>)>) {
        self.place.ahead(files);
    }

    fn settle(&self) {
        self.place.settle();
    }

    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        self.place.read(name)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.place.write(name, bytes)
    }

    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.place.delete(name)
    }
}
