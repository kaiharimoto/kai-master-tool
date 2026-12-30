//! Every text a skill of Ai's has had: when it came, from whom and why, `ai/better/skills/<name>/<id>.json`, a file a version. The
//! skill's own file stays what Ai reads and stays the truth of what is in force; this is what it can go back to.
//!
//! - **A version's file is written once and never again.** Going back, and keeping one's own over a newer one of the app's, are versions
//!   too, so nothing done here takes anything away. Two devices have both sides' by having the files, a sync carries only what is new, and
//!   one that is torn or that a newer app wrote loses no other: it is passed over and left as it is.
//! - **What was there before is kept first** ([`History::changed`]): a text nobody wrote down, an older app's or another device's, goes
//!   in as [`FOUND`] before it is written over, and the app's own text goes in when Ai's first stands in its place.
//! - **Each knows which text of the app's it stands in place of** ([`Version::over`]), so that when a release changes the app's own, the
//!   skill can say so ([`History::standing`]). Only the person makes it stop saying so: nothing Ai writes, or deletes and writes again, does.
//!
//! No file is touched and no clock is read here. Tested by `tests/skill_versions.rs`.

use crate::ai::skills::skills;
use crate::ai::web::one_line;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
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

/// What a skill's file has been: the versions that read, each under its id.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct History(Vec<(String, Version)>);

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

/// What was done, in words, `ai` being what the assistant is called.
#[must_use]
pub fn words(version: &Version, ai: &str) -> String {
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
        (SHIPPED, _) => "The app's own".to_string(),
        (KEPT, _) => format!("{who} kept it, though the app's own had changed"),
        (BACK, Some(_)) => format!("{who} went back to an earlier text"),
        (_, None) => format!("{who} took it away"),
        _ => format!("{who} wrote it"),
    }
}

/// What a version is called: when it was, and what it says, so that no two devices ever give one name to two.
fn id(version: &Version) -> String {
    format!("{}-{}", version.at, crate::ai::take(&print(&write(version).unwrap_or_default()), 12))
}

impl History {
    /// Of the versions that are kept, each with its id.
    #[must_use]
    pub fn of(versions: Vec<(String, Version)>) -> Self {
        Self(versions)
    }

    /// The versions that are here and were not in `before`: what is to be written.
    #[must_use]
    pub fn since(&self, before: &History) -> Vec<(String, Version)> {
        self.0.iter().filter(|(id, _)| before.0.iter().all(|(held, _)| held != id)).cloned().collect()
    }

    /// Every version, the newest first. A text that was found, or that the app shipped, is one however many devices wrote it down: the
    /// earliest; and one found that somebody had written before then is that one.
    #[must_use]
    pub fn versions(&self) -> Vec<(String, Version)> {
        let place = |(id, v): &(String, Version)| (v.at, id.clone());
        let twice = |of: &(String, Version)| {
            let v = &of.1;
            self.0.iter().any(|o| match v.how.as_str() {
                FOUND if o.1.text != v.text => false,
                FOUND if o.1.how != FOUND => o.1.at <= v.at,
                FOUND => place(o) < place(of),
                SHIPPED => o.1.how == SHIPPED && o.1.text == v.text && place(o) < place(of),
                _ => false,
            })
        };
        let mut out: Vec<(String, Version)> = self.0.iter().filter(|of| !twice(of)).cloned().collect();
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
        self.with(version).shipped(app, at)
    }

    /// The app's own text, kept once.
    fn shipped(&self, app: Option<&str>, at: i64) -> History {
        let Some(app) = app else { return self.clone() };
        if self.0.iter().any(|(_, v)| v.by == APP && v.text.as_deref() == Some(app)) {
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
        let held = held.filter(|(_, v)| v.text.is_some() || v.by != PERSON);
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
        let last = self.0.iter().map(|(_, v)| v.at).max();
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
        let mut all = self.0.clone();
        all.push((id(&version), version));
        History(all)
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
        let versions = self.versions();
        let shipped = |over: &str| versions.iter().map(|(_, v)| v).find(|v| v.by == APP && v.over == over);
        let was = shipped(&held.over);
        // The app here says what it said before the one this stands in place of: this device is behind, and nothing has changed.
        if was.zip(shipped(&print(app))).is_some_and(|(was, here)| here.at < was.at) {
            return Standing::Same;
        }
        Standing::Moved { was: was.and_then(|v| v.text.clone()) }
    }
}
