//! `core/files/DataTree.kt`: the data folder as Android's Files app is lent it, read only: a document's id is its path behind
//! [`ROOT`], and an id that names anything hidden, or climbs out of the folder, names nothing.
//!
//! Parity lane: `operator-files`.

/// `ROOT`.
pub const ROOT: &str = "data";
/// `HIDDEN`: never lent: the keys, the command-line apps' working folder, the course browser's cookies.
pub const HIDDEN: &[&str] = &["secrets", "cli-run", "browser"];

/// `visible(rel)`: whether the file at a path under the folder may be shown.
#[must_use]
pub fn visible(rel: &str) -> bool {
    if rel.is_empty() {
        return true;
    }
    let segments: Vec<&str> = rel.split('/').collect();
    let plain = |s: &&str| !s.is_empty() && !s.starts_with('.') && !s.contains('\\');
    let keys = matches!(segments[..], ["ai", inside, ..] if inside.starts_with("credentials.") || inside == "run");
    segments.iter().all(plain) && !HIDDEN.contains(&segments[0]) && !keys
}

/// `idOf(rel)`.
#[must_use]
pub fn id_of(rel: &str) -> String {
    if rel.is_empty() { ROOT.to_string() } else { format!("{ROOT}/{rel}") }
}

/// `relOf(id)`: the path an id names, or none when it names nothing that may be shown.
#[must_use]
pub fn rel_of(id: &str) -> Option<&str> {
    let rest = id.strip_prefix(ROOT)?;
    if rest.is_empty() { Some(rest) } else { rest.strip_prefix('/').filter(|rel| visible(rel)) }
}
