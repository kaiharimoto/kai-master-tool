//! Every text a skill of Ai's has had: when it came, from whom and why, `ai/better/skills/<name>.json`, a file a skill. The skill's
//! own file stays what Ai reads and stays the truth of what is in force; this is what it can go back to.
//!
//! - **A version never changes once it is there.** Going back, and keeping one's own over a newer one of the app's, are versions too, so
//!   nothing done here takes anything away, and two devices' files are joined by having both ([`merge`]).
//! - **What was there before is kept first** ([`History::changed`]): a text nobody wrote down, an older app's or another device's, goes
//!   in as [`FOUND`] before it is written over, and the app's own text goes in when Ai's first stands in its place.
//! - **Each knows which text of the app's it stands in place of** ([`Version::over`]), so that when a release changes the app's own, the
//!   skill can say so ([`History::standing`]).
//! - A version a newer app wrote that does not read here is passed over, and stays in the file as it is.
//!
//! No file is touched and no clock is read here. Tested by `tests/skill_versions.rs`.

use crate::ai::skills::skills;
use crate::ai::web::one_line;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Config};
use crate::kotlinx_class;
use crate::sync::sha256;

/// The folder, under Ai's.
pub const FOLDER: &str = "better/skills";

/// [`Version::by`]: Ai, in a conversation or a run of its own.
pub const AI: &str = "ai";
/// [`Version::by`]: an agent of a crew.
pub const CREW: &str = "crew";
/// [`Version::by`]: Claude at the person's desk.
pub const CLAUDE: &str = "claude";
/// [`Version::by`]: the person.
pub const PERSON: &str = "person";
/// [`Version::by`]: the app itself, its own text as it shipped.
pub const APP: &str = "app";
/// [`Version::by`]: another device, in a sync.
pub const SYNC: &str = "sync";

/// [`Version::how`]: a new text.
pub const WROTE: &str = "wrote";
/// [`Version::how`]: the skill was taken away.
pub const DELETED: &str = "deleted";
/// [`Version::how`]: an earlier version was put back.
pub const BACK: &str = "back";
/// [`Version::how`]: the text was left as it is, the app's own having changed.
pub const KEPT: &str = "kept";
/// [`Version::how`]: it was there, and nobody had written down where it came from. `at` is when it was found.
pub const FOUND: &str = "found";
/// [`Version::how`]: the app's own, as Ai's first stood in its place.
pub const SHIPPED: &str = "shipped";

/// The longest reason kept, in UTF-16 units.
pub const WHY_MAX: usize = 300;

const VERSIONS: &str = "versions";
const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

kotlinx_class! {
    /// One text a skill had, or its being taken away.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Version {
        /// When.
        "at" => pub at: i64,
        /// Who, one of the words above; empty when it is not known.
        "by" => pub by: String = String::new(),
        /// What was done.
        "how" => pub how: String = String::new(),
        /// Why, in one line, as whoever did it gave it; empty when none was given.
        "why" => pub why: String = String::new(),
        /// The kind of conversation it was done in.
        "mode" => pub mode: String = String::new(),
        /// The conversation.
        "session" => pub session: String = String::new(),
        /// The skill's whole file; none once it was taken away.
        "text" => pub text: Option<String> = None,
        /// The print of the app's own skill of that name which this stands in place of ([`print`]); empty when the app had none.
        "over" => pub over: String = String::new(),
    }
}

/// A change about to be made to a skill's file.
#[derive(Debug, Clone, Copy, Default)]
pub struct Change<'a> {
    /// When.
    pub at: i64,
    /// Who.
    pub by: &'a str,
    /// What is done.
    pub how: &'a str,
    /// Why.
    pub why: &'a str,
    /// The kind of conversation.
    pub mode: &'a str,
    /// The conversation.
    pub session: &'a str,
    /// The file as it will be; none to take it away.
    pub text: Option<&'a str>,
}

/// How a skill of Ai's stands to the app's own of its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// The app has none of that name, or Ai has none: nothing stands in place of anything.
    Alone,
    /// It stands in place of the app's, which has not changed since.
    Same,
    /// Nobody has written down yet which text of the app's it stands in place of.
    Unknown,
    /// It stands in place of the app's, and a release has changed the app's own since.
    Moved {
        /// What the app's own said then, where that was kept.
        was: Option<String>,
    },
}

/// What going back to a version does to the skill's file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Back {
    /// This is written.
    Write(String),
    /// The file is taken away: the skill was gone then, or what was in force was the app's own, which is the app's still.
    Remove,
}

/// What a skill's file has been.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct History {
    root: Object,
}

/// Where the versions of `name` are kept, under Ai's folder.
#[must_use]
pub fn path(name: &str) -> String {
    format!("{FOLDER}/{}.json", skills::slug(name))
}

/// Whose versions are kept at `path`, under Ai's folder; none for any other file.
#[must_use]
pub fn of(path: &str) -> Option<&str> {
    let name = path.strip_prefix(FOLDER)?.strip_prefix('/')?.strip_suffix(".json")?;
    (!name.is_empty() && !name.contains(['/', '.'])).then_some(name)
}

/// The print of a skill's text: what tells one from another.
#[must_use]
pub fn print(text: &str) -> String {
    sha256::hex_text(text)
}

/// The versions `text` holds, none of them where there is no file. None when the file does not read: it is left as it is, and nothing is
/// written over it.
#[must_use]
pub fn read(text: Option<&str>) -> Option<History> {
    let Some(text) = text else { return Some(History::default()) };
    let Ok(Element::Object(root)) = json::parse_strict(text) else { return None };
    matches!(root.get(VERSIONS), Some(Element::Object(_))).then_some(History { root })
}

/// Two devices' versions of one skill: both sides'. One that both have under the same name and not alike, a text each found or the app
/// shipped to each, stands as the earlier says. None when either side does not read.
#[must_use]
pub fn merge(mine: &str, theirs: &str) -> Option<String> {
    let (mine, theirs) = (read(Some(mine))?, read(Some(theirs))?);
    let versions = joined(mine.held(), theirs.held());
    let mut root = joined(&mine.root, &theirs.root);
    root.put(VERSIONS, Element::Object(versions));
    History { root }.write()
}

/// Both objects' entries, by key, sorted, so that whichever device joins them writes the same.
fn joined(a: &Object, b: &Object) -> Object {
    // By time first where it has one, then by what is written: the same choice on either side.
    let rank = |e: &Element| (at(e).unwrap_or(i64::MAX), json::to_text(e));
    let mut all: Vec<(&str, &Element)> = a.entries().collect();
    for (key, theirs) in b.entries() {
        match all.iter_mut().find(|(k, _)| *k == key) {
            Some(held) if rank(theirs) < rank(held.1) => held.1 = theirs,
            Some(_) => {}
            None => all.push((key, theirs)),
        }
    }
    all.sort_by(|a, b| kotlin::compare(a.0, b.0));
    let mut out = Object::default();
    for (key, value) in all {
        out.put(key, value.clone());
    }
    out
}

fn at(e: &Element) -> Option<i64> {
    e.as_object()?.get("at")?.long_or_null()
}

static NOTHING: std::sync::LazyLock<Object> = std::sync::LazyLock::new(Object::default);

impl History {
    fn held(&self) -> &Object {
        self.root.get(VERSIONS).and_then(Element::as_object).unwrap_or(&NOTHING)
    }

    /// The file; none where it cannot be written, which nothing read or made here comes to.
    #[must_use]
    pub fn write(&self) -> Option<String> {
        let mut root = self.root.clone();
        if root.get(VERSIONS).is_none() {
            root.put(VERSIONS, Element::Object(Object::default()));
        }
        json::write(&Element::Object(root)).ok()
    }

    /// Every version that reads, the newest first, each with its id. A text found that another device had written down before it was
    /// found is that one, not a second.
    #[must_use]
    pub fn versions(&self) -> Vec<(String, Version)> {
        let read = |(id, e): (&str, &Element)| Some((id.to_string(), kotlinx::from_tree::<Version>(e, &JSON).ok()?));
        let all: Vec<(String, Version)> = self.held().entries().filter_map(read).collect();
        let known = |v: &Version| all.iter().any(|(_, o)| o.how != FOUND && o.text == v.text && o.at <= v.at);
        let mut out: Vec<(String, Version)> =
            all.iter().filter(|(_, v)| v.how != FOUND || !known(v)).cloned().collect();
        out.sort_by(|a, b| b.1.at.cmp(&a.1.at).then_with(|| kotlin::compare(&b.0, &a.0)));
        out
    }

    /// The version `text` is, the newest that says it; none when nobody wrote it down.
    #[must_use]
    pub fn in_force(&self, text: &str) -> Option<(String, Version)> {
        self.versions().into_iter().find(|(_, v)| v.text.as_deref() == Some(text))
    }

    /// What is there now, `text`, written down where nobody has: with the app's own of that name as it is today, `app`, for which of the
    /// app's it was made from can no longer be known.
    #[must_use]
    pub fn found(&self, text: &str, app: Option<&str>, at: i64) -> History {
        if self.in_force(text).is_some() {
            return self.clone();
        }
        let (how, over) = (FOUND.to_string(), app.map(print).unwrap_or_default());
        let version = Version { at, how, text: Some(text.to_string()), over, ..Version::default() };
        self.with(format!("found-{}", print(text)), &version).shipped(app, at)
    }

    /// The app's own text, kept once.
    fn shipped(&self, app: Option<&str>, at: i64) -> History {
        let Some(app) = app else { return self.clone() };
        let id = format!("app-{}", print(app));
        if self.held().get(&id).is_some() {
            return self.clone();
        }
        let (by, how) = (APP.to_string(), SHIPPED.to_string());
        self.with(id, &Version { at, by, how, text: Some(app.to_string()), over: print(app), ..Version::default() })
    }

    /// The versions once `change` is made to the file that says `was`, the app's own of that name being `app`: what was there kept first,
    /// then the change. A change to the very same text is none.
    #[must_use]
    pub fn changed(&self, was: Option<&str>, app: Option<&str>, change: &Change<'_>) -> History {
        let before = match was {
            Some(was) => self.found(was, app, change.at),
            None => self.shipped(app, change.at),
        };
        if change.text == was {
            return before;
        }
        // Written over Ai's own text it still stands in place of what that stood in place of: nobody has looked at a newer one of the app's.
        let held = was.and_then(|was| before.in_force(was));
        let over = held.map_or_else(|| app.map(print).unwrap_or_default(), |(_, v)| v.over);
        before.then(change, over)
    }

    /// Ai's text, `text`, left as it is though the app's own is now `app`: it stands in place of that one from here on.
    #[must_use]
    pub fn kept(&self, text: &str, app: Option<&str>, change: &Change<'_>) -> History {
        let before = self.found(text, app, change.at).shipped(app, change.at);
        before.then(&Change { how: KEPT, text: Some(text), ..*change }, app.map(print).unwrap_or_default())
    }

    /// Going back to the version `id`, from the file that says `was`: the versions then, and what is done to the file. None when there
    /// is no such version.
    #[must_use]
    pub fn back(&self, id: &str, was: Option<&str>, app: Option<&str>, change: &Change<'_>) -> Option<(History, Back)> {
        let version = self.versions().into_iter().find(|(held, _)| held == id)?.1;
        let text = version.text.filter(|text| version.by != APP || app != Some(text.as_str()));
        let before = match was {
            Some(was) => self.found(was, app, change.at),
            None => self.shipped(app, change.at),
        };
        let done = match &text {
            Some(text) => Back::Write(text.clone()),
            None => Back::Remove,
        };
        if text.as_deref() == was {
            return Some((before, done));
        }
        Some((before.then(&Change { how: BACK, text: text.as_deref(), ..*change }, version.over), done))
    }

    /// One more, after every other: a clock that went back never puts what was done last below what it was done to.
    fn then(&self, change: &Change<'_>, over: String) -> History {
        let last = self.held().entries().filter_map(|(_, e)| at(e)).max();
        let at = last.map_or(change.at, |last| change.at.max(last.saturating_add(1)));
        let version = Version {
            at,
            by: change.by.to_string(),
            how: change.how.to_string(),
            why: one_line::flat(change.why, WHY_MAX),
            mode: change.mode.to_string(),
            session: change.session.to_string(),
            text: change.text.map(ToString::to_string),
            over,
        };
        let told = kotlinx::encode(&version, &JSON).unwrap_or_default();
        self.with(format!("{at}-{}", crate::ai::take(&print(&told), 8)), &version)
    }

    fn with(&self, id: String, version: &Version) -> History {
        let mut versions = self.held().clone();
        if let Ok(told) = kotlinx::encode(version, &JSON)
            && let Ok(told) = json::parse(&told)
        {
            versions.put(id, told);
        }
        let mut root = self.root.clone();
        root.put(VERSIONS, Element::Object(versions));
        History { root }
    }

    /// How Ai's skill, whose file says `text`, stands to the app's own of its name, `app`.
    #[must_use]
    pub fn standing(&self, text: Option<&str>, app: Option<&str>) -> Standing {
        let (Some(text), Some(app)) = (text, app) else { return Standing::Alone };
        if text == app {
            return Standing::Same;
        }
        let Some((_, held)) = self.in_force(text) else { return Standing::Unknown };
        if held.over == print(app) {
            return Standing::Same;
        }
        let own = |(_, v): &(String, Version)| v.by == APP && v.over == held.over;
        Standing::Moved { was: self.versions().into_iter().find(own).and_then(|(_, v)| v.text) }
    }
}
