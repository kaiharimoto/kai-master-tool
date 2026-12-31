//! Every text a skill of Ai's has had: when it came, from whom and why, `ai/better/skills/<name>/<id>.json`, a file a version. The
//! skill's own file stays what Ai reads and stays the truth of what is in force; this is what it can go back to.
//!
//! - **A version's file is written once and never again.** Going back, and keeping one's own over a newer one of the app's, are versions
//!   too, so nothing done here takes anything away. Two devices have both sides' by having the files, a sync carries only what is new, and
//!   one that is torn or that a newer app wrote loses no other: it is passed over and left as it is.
//! - **What was there before is kept first** ([`History::changed`]): a text nobody wrote down, an older app's or another device's, goes
//!   in as [`FOUND`] before it is written over, and the app's own text goes in when Ai's first stands in its place.
//! - **Only what this device wrote is believed of itself** ([`Here`]). A file that came from elsewhere is a text, and its words of who wrote it,
//!   why, and what it stands in place of are its own: it is said to be from another device, and quiets nothing.
//! - **A file is a version only under its own name** ([`fits`]), which holds what it says: none is changed under the date it had.
//! - **Each knows which text of the app's it stands in place of** ([`Version::over`]), so that when a release changes the app's own, the
//!   skill can say so ([`History::standing`]). Only the person makes it stop saying so: nothing Ai writes, or deletes and writes again, does.
//!
//! No file is touched and no clock is read here. Tested by `tests/skill_versions.rs`.

use std::collections::{BTreeMap, BTreeSet};

use crate::ai::skills::skills;
use crate::ai::web::one_line;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::sync::sha256;

/// The folder, under Ai's.
pub const FOLDER: &str = "better/skills";

/// Which versions this device wrote itself, under Ai's folder: in `run`, which no sync and no backup takes.
pub const HERE: &str = "run/skill-versions.json";
/// Where what stood at [`HERE`] and did not read is kept when that is begun anew.
pub const UNREAD: &str = "run/skill-versions.unread.json";

/// The longest file of a version from elsewhere that is read, and how much of all of them is, in bytes.
pub const LONGEST: u64 = 1 << 20;
/// How much of the versions of one skill that came from elsewhere is read, in bytes.
pub const MOST: u64 = 32 << 20;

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

const DAY_MS: i64 = 24 * 3_600_000;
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

kotlinx_class! {
    /// The versions this device wrote: each file under [`FOLDER`], by its skill and its id, with the print of all that is in it.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Here {
        /// The print by the file.
        "wrote" => pub wrote: BTreeMap<String, String> = BTreeMap::new(),
    }
}

impl Here {
    /// As the file holds it; none where it does not read, which is never taken for an empty one by who writes.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        kotlinx::decode(text, &JSON).ok()
    }

    /// Its file.
    ///
    /// # Errors
    ///
    /// Never, for what this class holds.
    pub fn write(&self) -> Result<String, Failure> {
        kotlinx::encode(self, &JSON)
    }

    /// Whether this device wrote a version of `name` under `id`, whatever is there now.
    #[must_use]
    pub fn names(&self, name: &str, id: &str) -> bool {
        self.wrote.contains_key(&path(name, id))
    }

    /// Whether `text` is what this device wrote for the version `id` of `name`.
    #[must_use]
    pub fn wrote(&self, name: &str, id: &str, text: &str) -> bool {
        self.wrote.get(&path(name, id)).is_some_and(|held| *held == print(text))
    }

    /// With one more, `text` being its file.
    #[must_use]
    pub fn and(mut self, name: &str, id: &str, text: &str) -> Self {
        self.wrote.insert(path(name, id), print(text));
        self
    }
}

/// How a skill of Ai's stands to the app's own of its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// The app has none of that name, or Ai has none: nothing stands in place of anything.
    Alone,
    /// It stands in place of the app's, which has not changed since.
    Same,
    /// It stands in place of the app's, and nobody has written down where it came from.
    Unknown,
    /// Another device wrote it, and it stands in place of the app's: nobody has looked at that here.
    Elsewhere,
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

/// What a skill's file has been: the versions that read, each under its id, and which of them this device wrote.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct History {
    all: Vec<(String, Version)>,
    here: BTreeSet<String>,
}

/// Where the versions of `name` are kept, under Ai's folder: a file each, `<id>.json`.
#[must_use]
pub fn folder(name: &str) -> String {
    format!("{FOLDER}/{}", skills::slug(name))
}

/// The file of one version of `name`, under Ai's folder.
#[must_use]
pub fn path(name: &str, id: &str) -> String {
    format!("{}/{id}.json", folder(name))
}

/// The id of the version kept in the file `name` of a skill's folder; none for a file that is none.
#[must_use]
pub fn id_of(name: &str) -> Option<&str> {
    name.strip_suffix(".json").filter(|id| !id.is_empty() && !id.contains(['/', '.']))
}

/// Whether the file of a version that says `text` is called what it has to be: its moment, and the print of all that is in it.
#[must_use]
pub fn fits(id: &str, text: &str) -> bool {
    read(text).is_some_and(|version| id == called(version.at, text))
}

/// The id of a version of the moment `at` whose file says `text`.
fn called(at: i64, text: &str) -> String {
    format!("{at}-{}", crate::ai::take(&print(text), 12))
}

/// Whether what came for the file `path`, under Ai's folder, may stand there: anything where that is no version's, and else only what is
/// called by its own name.
#[must_use]
pub fn may_stand(path: &str, text: &str) -> bool {
    let of = path.strip_prefix(FOLDER).and_then(|rest| rest.strip_prefix('/')?.split_once('/'));
    of.is_none_or(|(_, file)| id_of(file).is_none_or(|id| fits(id, text)))
}

/// The print of a skill's text: what tells one from another.
#[must_use]
pub fn print(text: &str) -> String {
    sha256::hex_text(text)
}

/// The version a file holds; none when it does not read, which is passed over and never written over.
#[must_use]
pub fn read(text: &str) -> Option<Version> {
    kotlinx::decode(text, &JSON).ok()
}

/// A version's file.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn write(version: &Version) -> Result<String, Failure> {
    kotlinx::encode(version, &JSON)
}

/// What was done, in words, `ai` being what the assistant is called and `app` what the app's own skill of that name says now. Of one that this
/// device did not write (`here`) nothing it says of itself is told.
#[must_use]
pub fn words(version: &Version, here: bool, app: Option<&str>, ai: &str) -> String {
    if !here {
        return if version.text.is_some() { "From another device" } else { "Taken away on another device" }.to_string();
    }
    let who = match version.by.as_str() {
        AI => ai.to_string(),
        CREW => format!("An agent of {ai}'s"),
        CLAUDE => "Claude, for you,".to_string(),
        PERSON => "You".to_string(),
        // An undone write's record does not say which of the two undid it.
        "" if version.how == BACK => "You or Claude".to_string(),
        _ => "Another version of the app".to_string(),
    };
    match (version.how.as_str(), &version.text) {
        (FOUND, _) => "It was there already. Who wrote it was not kept".to_string(),
        (SHIPPED, text) if text.as_deref() == app => "The app's own".to_string(),
        (SHIPPED, _) => "What the app's own was before".to_string(),
        (KEPT, _) => format!("{who} kept it, though the app's own had changed"),
        (BACK, Some(_)) => format!("{who} went back to an earlier text"),
        (_, None) => format!("{who} took it away"),
        _ => format!("{who} wrote it"),
    }
}

/// What a version is called: when it was, and what it says, so that no two devices ever give one name to two.
fn id(version: &Version) -> String {
    called(version.at, &write(version).unwrap_or_default())
}

impl History {
    /// Of the versions that are kept, each with its id, those of `here` written by this device.
    #[must_use]
    pub fn of(versions: Vec<(String, Version)>, here: BTreeSet<String>) -> Self {
        Self { all: versions, here }
    }

    /// Whether this device wrote the version `id`.
    #[must_use]
    pub fn is_here(&self, id: &str) -> bool {
        self.here.contains(id)
    }

    /// The versions that are here and were not in `before`: what is to be written.
    #[must_use]
    pub fn since(&self, before: &History) -> Vec<(String, Version)> {
        self.all.iter().filter(|(id, _)| before.all.iter().all(|(held, _)| held != id)).cloned().collect()
    }

    /// Every version, the newest first. A text that was found, or that the app shipped, is one however many devices wrote it down: the
    /// earliest; and one found that somebody had written before then is that one. One of this device's goes before any other's.
    #[must_use]
    pub fn versions(&self) -> Vec<(String, Version)> {
        let place = |(id, v): &(String, Version)| (!self.is_here(id), v.at, id.clone());
        let twice = |of: &(String, Version)| {
            let v = &of.1;
            self.all.iter().any(|o| match v.how.as_str() {
                FOUND if o.1.text != v.text => false,
                FOUND if o.1.how != FOUND => (!self.is_here(&o.0), o.1.at) <= (!self.is_here(&of.0), v.at),
                FOUND => place(o) < place(of),
                SHIPPED => o.1.how == SHIPPED && o.1.text == v.text && place(o) < place(of),
                _ => false,
            })
        };
        let mut out: Vec<(String, Version)> = self.all.iter().filter(|of| !twice(of)).cloned().collect();
        out.sort_by(|a, b| b.1.at.cmp(&a.1.at).then_with(|| kotlin::compare(&b.0, &a.0)));
        out
    }

    /// The version `text` is, the newest of this device's that says it, or else of any; none when nobody wrote it down.
    #[must_use]
    pub fn in_force(&self, text: &str) -> Option<(String, Version)> {
        self.own(text).or_else(|| self.versions().into_iter().find(|(_, v)| v.text.as_deref() == Some(text)))
    }

    /// The same among those this device wrote.
    fn own(&self, text: &str) -> Option<(String, Version)> {
        self.versions().into_iter().find(|(id, v)| self.is_here(id) && v.text.as_deref() == Some(text))
    }

    /// Which text of the app's the version `id` stands in place of; as if of none that is known where another device says so.
    fn over(&self, id: &str, version: Version) -> String {
        if self.is_here(id) { version.over } else { String::new() }
    }

    /// What is there now, `text`, written down where nobody has, with the app's own of that name as it is today, `app`. Which of the app's it
    /// was made from can no longer be known, nor who put it there: it may have come by a sync with no version beside it, and says so
    /// ([`Standing::Unknown`]) until the person leaves it as it is.
    #[must_use]
    pub fn found(&self, text: &str, app: Option<&str>, at: i64) -> History {
        if self.in_force(text).is_some() {
            return self.clone();
        }
        let version = Version { at, how: FOUND.to_string(), text: Some(text.to_string()), ..Version::default() };
        self.with(version).shipped(app, at)
    }

    /// The app's own text, kept once.
    fn shipped(&self, app: Option<&str>, at: i64) -> History {
        let Some(app) = app else { return self.clone() };
        if self.all.iter().any(|(id, v)| self.is_here(id) && v.by == APP && v.text.as_deref() == Some(app)) {
            return self.clone();
        }
        let (by, how) = (APP.to_string(), SHIPPED.to_string());
        self.with(Version { at, by, how, text: Some(app.to_string()), over: print(app), ..Version::default() })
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
        // So it does once Ai's was taken away and is written again, but where the person took it away and so took the app's.
        // One put back stands in place of what it did.
        let back = change.text.filter(|_| change.how == BACK).and_then(|text| before.in_force(text));
        let held = match was {
            _ if back.is_some() => back,
            Some(was) => before.in_force(was),
            None => before.versions().into_iter().find(|(_, v)| v.by != APP),
        };
        let held = held.filter(|(id, v)| !before.is_here(id) || v.text.is_some() || v.by != PERSON);
        let over = held.map_or_else(|| app.map(print).unwrap_or_default(), |(id, v)| before.over(&id, v));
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
        let over = self.over(id, version.clone());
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
        Some((before.then(&Change { how: BACK, text: text.as_deref(), ..*change }, over), done))
    }

    /// One more, after every other: a clock that went back never puts what was done last below what it was done to. Another device's that is
    /// more than a day ahead has no say in when this is.
    fn then(&self, change: &Change<'_>, over: String) -> History {
        let near = change.at.saturating_add(DAY_MS);
        let last = self.all.iter().filter(|(id, v)| self.is_here(id) || v.at <= near).map(|(_, v)| v.at).max();
        let at = last.map_or(change.at, |last| change.at.max(last.saturating_add(1)));
        self.with(Version {
            at,
            by: change.by.to_string(),
            how: change.how.to_string(),
            why: one_line::flat(change.why, WHY_MAX),
            mode: change.mode.to_string(),
            session: change.session.to_string(),
            text: change.text.map(ToString::to_string),
            over,
        })
    }

    fn with(&self, version: Version) -> History {
        let mut next = self.clone();
        let id = id(&version);
        next.here.insert(id.clone());
        next.all.push((id, version));
        next
    }

    /// How Ai's skill, whose file says `text`, stands to the app's own of its name, `app`.
    #[must_use]
    pub fn standing(&self, text: Option<&str>, app: Option<&str>) -> Standing {
        let (Some(text), Some(app)) = (text, app) else { return Standing::Alone };
        if text == app {
            return Standing::Same;
        }
        let Some((_, held)) = self.own(text) else {
            return if self.in_force(text).is_some() { Standing::Elsewhere } else { Standing::Unknown };
        };
        if held.over == print(app) {
            return Standing::Same;
        }
        if held.how == FOUND {
            return Standing::Unknown;
        }
        let versions = self.versions();
        let shipped = |over: &str| {
            let own = versions.iter().filter(|(id, _)| self.is_here(id)).map(|(_, v)| v);
            own.into_iter().find(|v| v.by == APP && v.over == over)
        };
        let was = shipped(&held.over);
        // The app here says what it said before the one this stands in place of: this device is behind, and nothing has changed.
        if was.zip(shipped(&print(app))).is_some_and(|(was, here)| here.at < was.at) {
            return Standing::Same;
        }
        Standing::Moved { was: was.and_then(|v| v.text.clone()) }
    }
}
