//! `core/world/apps/AppStore.kt`: a world's apps on disk (`docs/world/DESKTOP.md` §8.2), each in `apps/<slug>/` of its
//! world with `app.json`, `main.js`, `state.json` and the versions before this one in `versions/<n>.js`. What it changes, it
//! says as a [`WorldEvent`] for the log: every change to an app is seen.
//!
//! It works on files, so it is called off the frame's thread, by one writer a world.

use std::collections::HashSet;

use neue_core::kotlin;
use neue_core::world::apps::app_codec::{self, StateRead, code_problem, decode, encode, sane, state_problem};
use neue_core::world::apps::app_limits::{APPS, VERSIONS};
use neue_core::world::apps::app_manifest::{API, AppManifest};
use neue_core::world::apps::app_runner::{AppCode, Failed};
use neue_core::world::desk::app_ref::is_slug;
use neue_core::world::world::{EventKind, WorldEvent, YOU};
use neue_profile::DataRoot;

/// `AppStore`, for the world whose folder is `world` in the data folder.
#[derive(Debug, Clone, Copy)]
pub struct AppStore<'d> {
    root: &'d DataRoot,
    world: &'d str,
}

/// An app as it now stands, and what the log says of it.
pub type Changed = Result<(AppManifest, WorldEvent), String>;

impl<'d> AppStore<'d> {
    /// The apps of the world in `world`, `world/<id>`.
    #[must_use]
    pub fn new(root: &'d DataRoot, world: &'d str) -> Self {
        Self { root, world }
    }

    fn at(&self, path: &str) -> String {
        format!("{}/{path}", self.world)
    }

    fn text(&self, path: &str) -> Option<String> {
        self.root.read(&self.at(path)).ok().map(|bytes| kotlin::decode_to_string(&bytes))
    }

    /// The same for what is about to be written again: none only where there is none.
    fn looked_at(&self, path: &str) -> Result<Option<String>, String> {
        let at = self.at(path);
        if self.root.is_none(&at) {
            return Ok(None);
        }
        let bytes = self
            .root
            .read(&at)
            .map_err(|why| format!("{path} is there and could not be read, so nothing was changed: {why}"))?;
        Ok(Some(kotlin::decode_to_string(&bytes)))
    }

    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        let path = self.at(path);
        if let Some((folder, _)) = path.rsplit_once('/') {
            self.root.create_dir(folder).map_err(|e| e.to_string())?;
        }
        self.root.write(&path, text.as_bytes()).map_err(|e| e.to_string())
    }

    /// `list()`: every app of the world, by the order they were made.
    #[must_use]
    pub fn list(&self) -> Vec<AppManifest> {
        let folders = self.root.list(&self.at(app_codec::ROOT)).unwrap_or_default();
        let mut all: Vec<_> = folders.iter().filter_map(|slug| self.manifest(slug)).collect();
        all.sort_by(|a, b| a.created.cmp(&b.created).then_with(|| kotlin::compare(&a.slug, &b.slug)));
        all
    }

    /// `manifest(slug)`: none when there is no code.
    #[must_use]
    pub fn manifest(&self, slug: &str) -> Option<AppManifest> {
        self.code(slug)?;
        decode(self.text(&app_codec::manifest_path(slug)).as_deref(), slug)
    }

    /// `code(slug)`.
    #[must_use]
    pub fn code(&self, slug: &str) -> Option<String> {
        if is_slug(slug) { self.text(&app_codec::code_path(slug)) } else { None }
    }

    /// `appCode(slug)`: the app as a runner takes it, at its current version.
    #[must_use]
    pub fn app_code(&self, slug: &str) -> Option<AppCode> {
        let version = self.manifest(slug)?.version;
        Some(AppCode { slug: slug.to_string(), version, source: self.code(slug)? })
    }

    /// `make(m, code, now)`: a new app at version 1.
    pub fn make(&self, m: &AppManifest, code: &str, now: i64) -> Changed {
        let slug = &m.slug;
        if !is_slug(slug) {
            return Err(format!("an app's slug is a-z, 0-9 and -, at most 32: \u{201c}{slug}\u{201d}"));
        }
        if self.manifest(slug).is_some() {
            return Err(format!("there is an app \u{201c}{slug}\u{201d} already: change it, or choose another slug"));
        }
        // One whose code cannot be read now is there all the same (B1419).
        if self.looked_at(&app_codec::code_path(slug))?.is_some() {
            return Err(format!("there is an app \u{201c}{slug}\u{201d} already: choose another slug"));
        }
        if self.list().len() >= APPS {
            return Err(format!("a world holds at most {APPS} apps: delete one first"));
        }
        if let Some(why) = code_problem(code) {
            return Err(why);
        }
        let made = sane(&AppManifest { version: 1, api: API, created: now, updated: now, ..m.clone() });
        self.put(&made, code)?;
        let said = format!("Made \u{201c}{}\u{201d}", made.title());
        let by = made.by.clone();
        let event = event(&made, said, now, &by);
        Ok((made, event))
    }

    fn put(&self, m: &AppManifest, code: &str) -> Result<(), String> {
        let manifest = encode(m).map_err(|_| "the app's size is not a number".to_string())?;
        self.write(&app_codec::code_path(&m.slug), code)?;
        self.write(&app_codec::manifest_path(&m.slug), &manifest)
    }

    /// `change(slug, code, now, by, manifest)`: new code, the code it had kept, the version raised, the state left. Where the code or the
    /// manifest it has cannot be read, nothing is changed: an empty version would be kept, or the numbers begun again over it (B1419).
    pub fn change(&self, slug: &str, code: &str, now: i64, by: &str, manifest: Option<&AppManifest>) -> Changed {
        let (old, had) = self.to_change(slug)?;
        if let Some(why) = code_problem(code) {
            return Err(why);
        }
        self.write(&app_codec::version_path(slug, old.version), &had)?;
        self.prune(slug);
        let next = sane(&AppManifest {
            slug: slug.to_string(),
            version: old.version.wrapping_add(1),
            created: old.created,
            updated: now,
            ..manifest.unwrap_or(&old).clone()
        });
        self.put(&next, code)?;
        let said = format!("Changed \u{201c}{}\u{201d} to v{}", next.title(), next.version);
        let event = event(&next, said, now, by);
        Ok((next, event))
    }

    /// An app as it stands, and its code.
    fn to_change(&self, slug: &str) -> Result<(AppManifest, String), String> {
        let none = || format!("there is no app \u{201c}{slug}\u{201d}");
        let code = Some(slug).filter(|slug| is_slug(slug)).map(app_codec::code_path).ok_or_else(none)?;
        let code = self.looked_at(&code)?.ok_or_else(none)?;
        let manifest = self.looked_at(&app_codec::manifest_path(slug))?;
        Ok((decode(manifest.as_deref(), slug).ok_or_else(none)?, code))
    }

    fn known(&self, slug: &str) -> Result<AppManifest, String> {
        self.manifest(slug).ok_or_else(|| format!("there is no app \u{201c}{slug}\u{201d}"))
    }

    /// `back(slug, to, now, by)`: an earlier version's code as the next version.
    pub fn back(&self, slug: &str, to: i32, now: i64, by: &str) -> Changed {
        let kept = Some(slug).filter(|s| is_slug(s)).and_then(|s| self.text(&app_codec::version_path(s, to)));
        let code = kept.ok_or_else(|| format!("v{to} of \u{201c}{slug}\u{201d} is not kept"))?;
        self.change(slug, &code, now, by, None)
    }

    /// `versions(slug)`: the versions kept, newest first.
    #[must_use]
    pub fn versions(&self, slug: &str) -> Vec<i32> {
        let mut all: Vec<i32> = self.kept(slug).into_iter().filter_map(|(_, n)| n).collect();
        all.sort_unstable_by(|a, b| b.cmp(a));
        all
    }

    fn kept(&self, slug: &str) -> Vec<(String, Option<i32>)> {
        if !is_slug(slug) {
            return Vec::new();
        }
        let folder = self.at(&format!("{}/{}", app_codec::dir(slug), app_codec::VERSIONS));
        let names = self.root.list(&folder).unwrap_or_default();
        let read = |name: &str| kotlin::to_int_or_null(name.strip_suffix(".js").unwrap_or(name));
        names.into_iter().map(|name| (format!("{folder}/{name}"), read(&name))).collect()
    }

    fn prune(&self, slug: &str) {
        let keep: HashSet<i32> = self.versions(slug).into_iter().take(VERSIONS).collect();
        for (path, n) in self.kept(slug) {
            if n.is_none_or(|n| !keep.contains(&n)) {
                let _ = self.root.remove_file(&path);
            }
        }
    }

    /// `readState(slug)`: one that will not read is put aside and the app starts from `init()`.
    ///
    /// # Errors
    ///
    /// It is there and could not be read or put aside: begun afresh, the app would write over it (B1085).
    pub fn read_state(&self, slug: &str) -> Result<StateRead, String> {
        if !is_slug(slug) {
            return Ok(StateRead::Fresh);
        }
        let kept = self.state(slug)?.map(|bytes| kotlin::decode_to_string(&bytes));
        let read = app_codec::read_state(kept.as_deref());
        if matches!(read, StateRead::Broken(_)) {
            self.aside(slug, app_codec::BROKEN)?;
        }
        Ok(read)
    }

    /// The bytes of the state kept; none where there is none.
    fn state(&self, slug: &str) -> Result<Option<Vec<u8>>, String> {
        let at = self.at(&app_codec::state_path(slug));
        if self.root.is_none(&at) {
            return Ok(None);
        }
        self.root.read(&at).map(Some).map_err(|why| why.to_string())
    }

    /// The state moved to another name, byte for byte: written there first, and only then taken from its place.
    fn aside(&self, slug: &str, name: &str) -> Result<(), String> {
        let (from, to) = (self.at(&app_codec::state_path(slug)), self.at(&format!("{}/{name}", app_codec::dir(slug))));
        let Some(bytes) = self.state(slug)? else { return Ok(()) };
        self.root.write(&to, &bytes).map_err(|why| why.to_string())?;
        self.root.remove_file(&from).map_err(|why| why.to_string())
    }

    /// `writeState(slug, json)`.
    pub fn write_state(&self, slug: &str, json: &str) -> Result<(), String> {
        if let Some(why) = state_problem(json) {
            return Err(why);
        }
        self.known(slug)?;
        self.write(&app_codec::state_path(slug), json)
    }

    /// `startFresh(slug)`: the state kept as the one before, none in its place.
    ///
    /// # Errors
    ///
    /// It could not be kept so, and is where it was.
    pub fn start_fresh(&self, slug: &str) -> Result<(), String> {
        if is_slug(slug) { self.aside(slug, app_codec::PREVIOUS) } else { Ok(()) }
    }

    /// `delete(slug, now, by)`: the app and everything of it.
    pub fn delete(&self, slug: &str, now: i64, by: &str) -> Result<WorldEvent, String> {
        let m = self.known(slug)?;
        for file in self.root.files(&self.at(&app_codec::dir(slug))).map_err(|e| e.to_string())? {
            self.root.remove_file(&file).map_err(|e| e.to_string())?;
        }
        Ok(event(&m, format!("Deleted \u{201c}{}\u{201d}", m.title()), now, by))
    }
}

/// `threw(m, failed, now)`: an app's call that went wrong, for the log.
#[must_use]
pub fn threw(m: &AppManifest, failed: &Failed, now: i64) -> WorldEvent {
    event(m, format!("\u{201c}{}\u{201d}: {}", m.title(), failed.words()), now, YOU)
}

fn event(m: &AppManifest, text: String, now: i64, by: &str) -> WorldEvent {
    WorldEvent {
        t: now,
        kind: EventKind::App,
        by: by.to_string(),
        path: Some(app_codec::code_path(&m.slug)),
        board: None,
        text,
        run: None,
        app: Some(m.slug.clone()),
    }
}
