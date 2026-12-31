//! Whether an entry of the playbook is what the person taught (LATER 69). Where none of its sentences stands in what they wrote it is kept as Ai's
//! account of them, and code cannot tell a fair one from another: so they are asked, once an entry, and their yes makes it their own word.
//!
//! Held by `tests/questions.rs`: no Kotlin came before it.

use crate::ai::evidence::evidence::PERSON;
use crate::ai::playbook::playbook::{Confidence, Play};
use crate::ai::playbook::playbook_edits::ACCOUNT;
use crate::ai::questions::tray::{Deed, Tray};
use crate::ai::{questions::asking, take};
use crate::kotlinx::{self, Config};
use crate::kotlinx_class;
use crate::sync::sha256;

/// The kind of change.
pub const KIND: &str = "taught";

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

kotlinx_class! {
    /// The change as the question keeps it.
    #[derive(Debug, Clone, PartialEq)]
    struct Kept {
        /// The deck whose playbook it is in.
        "deck" => deck: String,
        /// The entry as it stood when it was asked.
        "entry" => entry: Play,
    }
}

/// Whether `p` stands as Ai's account of the person.
#[must_use]
pub fn is_account(p: &Play) -> bool {
    p.sources.iter().any(|s| s.ref_.starts_with(ACCOUNT))
}

/// What the entry says, by its print: not where it is from, nor how sure it is, nor a run of it.
fn key(p: &Play) -> String {
    let bare = Play { sources: Vec::new(), confidence: Confidence::Inferred, check: None, updated_at: 0, ..p.clone() };
    take(&sha256::hex_text(&kotlinx::encode(&bare, &JSON).unwrap_or_default()), 32)
}

/// The change a yes makes of `p` in the playbook of `deck`, whose list has the print `print`; none of one that is no account of theirs.
#[must_use]
pub fn deed(p: &Play, deck: &str, print: &str) -> Option<Deed> {
    is_account(p).then_some(())?;
    Some(Deed {
        kind: KIND.to_string(),
        of: p.id.clone(),
        data: kotlinx::encode(&Kept { deck: deck.to_string(), entry: p.clone() }, &JSON).ok()?,
        key: key(p),
        was: String::new(),
        deck: print.to_string(),
    })
}

/// The deck in whose playbook the entry of `deed` is; none where it does not read.
#[must_use]
pub fn deck(deed: &Deed) -> Option<String> {
    kotlinx::decode::<Kept>(&deed.data, &JSON).ok().map(|kept| kept.deck)
}

/// Whether `p` still says what the person was asked about.
#[must_use]
pub fn is_same(deed: &Deed, p: &Play) -> bool {
    deed.of == p.id && deed.key == key(p)
}

/// `p` as the person's own word: stated, where nothing else had made it surer or less.
#[must_use]
pub fn theirs(p: &Play) -> Play {
    let mut out = p.clone();
    for s in &mut out.sources {
        if let Some(rest) = s.ref_.strip_prefix(ACCOUNT) {
            s.ref_ = format!("{PERSON}{rest}");
        }
    }
    if out.confidence == Confidence::Inferred {
        out.confidence = Confidence::Stated;
    }
    out
}

/// `p` as it was before their yes. None where its sources were changed since: then it stands.
#[must_use]
pub fn undone(deed: &Deed, p: &Play) -> Option<Play> {
    let was = kotlinx::decode::<Kept>(&deed.data, &JSON).ok()?.entry;
    let mine = theirs(&was);
    (is_same(deed, p) && p.sources == mine.sources && p.confidence == mine.confidence).then(|| Play {
        sources: was.sources,
        confidence: was.confidence,
        ..p.clone()
    })
}

/// `tray` without the questions of entries that say another thing now, or are gone: a yes to one could only fail.
#[must_use]
pub fn settled(tray: &Tray, entries: &[Play], now: i64) -> Tray {
    let open = tray.open();
    let of = |deed: &Deed| deed.kind == KIND && !entries.iter().any(|p| is_same(deed, p) && is_account(p));
    let gone = open.iter().filter(|q| q.does.as_ref().is_some_and(of));
    gone.fold(tray.clone(), |tray, q| asking::drop(&tray, &q.id, "The entry says another thing now.", now))
}
