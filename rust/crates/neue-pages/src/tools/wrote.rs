//! What a study changed in the deck's guide and its playbook, written down as it was made (`CourseStudies.wrote`): its review lists it, and
//! undoing the study takes back that and nothing else.

use neue_core::ai::course::course;
use neue_core::ai::memory::memory_review::MemoryChange;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Failure};
use neue_core::kotlinx_class;

use super::files;
use crate::shell::App;

kotlinx_class! {
    /// `CourseStudies.Written`.
    #[derive(Debug, Clone, PartialEq)]
    struct Written {
        "path" => path: String,
        "added" => added: Vec<String> = Vec::new(),
        "removed" => removed: Vec<String> = Vec::new(),
    }
}

/// `CourseStudies.wrote(courseId, change)`: `changes` written down after what the study of `course` changed before.
///
/// # Errors
///
/// Why the list could not be read or kept.
pub(super) fn add(app: &App, course: &str, changes: Vec<MemoryChange>) -> Result<(), String> {
    let list = path(course);
    let mut all = read(files::known(app, &list)?.as_deref());
    all.extend(changes);
    files::write(app, &list, &write(&all).map_err(|why| why.what)?)
}

/// `writesPath(courseId)`.
pub fn path(course: &str) -> String {
    let of = course::course_path(course);
    format!("{}/wrote.json", of.rsplit_once('/').map_or(of.as_str(), |(dir, _)| dir))
}

/// `readWrites(text)`: nothing where it does not read.
pub fn read(text: Option<&str>) -> Vec<MemoryChange> {
    let Some(text) = text.filter(|t| !kotlin::is_blank(t)) else { return Vec::new() };
    let json = Config { ignore_unknown_keys: true, ..Config::DEFAULT };
    let all = kotlinx::decode::<Vec<Written>>(text, &json).unwrap_or_default();
    all.into_iter().map(|w| MemoryChange { path: w.path, added: w.added, removed: w.removed }).collect()
}

/// The list as it is kept.
///
/// # Errors
///
/// A text kotlinx cannot write.
pub fn write(all: &[MemoryChange]) -> Result<String, Failure> {
    let one = |c: &MemoryChange| Written { path: c.path.clone(), added: c.added.clone(), removed: c.removed.clone() };
    kotlinx::encode(&all.iter().map(one).collect::<Vec<_>>(), &Config::DEFAULT)
}
