//! Whether an entry of the playbook is what the person taught (LATER 69). Where none of its sentences stands in what they wrote it is kept as Ai's
//! account of them, and code cannot tell a fair one from another: so they are asked, once an entry, and their yes makes it their own word.
//!
//! Held by `tests/questions.rs`: no Kotlin came before it.

use crate::ai::brain::brain_items::said_by_person;
use crate::ai::evidence::evidence::PERSON;
use crate::ai::playbook::playbook::{Confidence, Play, Source};
use crate::ai::playbook::playbook_edits::{self, ACCOUNT, Draft};
use crate::ai::questions::tray::{Deed, State, Tray};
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

/// What the entry says, by its print: not where it is from, nor how sure it is, nor a run of it. None for one that cannot be
/// written, which is the same as no other.
fn key(p: &Play) -> Option<String> {
    let bare = Play { sources: Vec::new(), confidence: Confidence::Inferred, check: None, updated_at: 0, ..p.clone() };
    Some(take(&sha256::hex_text(&kotlinx::encode(&bare, &JSON).ok()?), 32))
}

/// Whether two entries say the same.
fn same(a: &Play, b: &Play) -> bool {
    key(a).is_some_and(|key| self::key(b) == Some(key))
}

/// The change a yes makes of `p` in the playbook of `deck`, whose list has the print `print`; none of one that is no account of theirs.
#[must_use]
pub fn deed(p: &Play, deck: &str, print: &str) -> Option<Deed> {
    is_account(p).then_some(())?;
    Some(Deed {
        kind: KIND.to_string(),
        of: p.id.clone(),
        data: kotlinx::encode(&Kept { deck: deck.to_string(), entry: p.clone() }, &JSON).ok()?,
        key: key(p)?,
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
    deed.of == p.id && key(p).is_some_and(|key| deed.key == key)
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

/// `p`, written in place of the entries `was`, as Ai's account of the person again, where one of those was theirs by their yes alone and its words are
/// others now: the yes was to the words they were shown. None where nothing of it was, or what is new in it stands in what they wrote (`said`).
/// A source that was theirs without a yes stays theirs, whoever changes the words beside it. `is_card`: as [`playbook_edits::from_person`] takes it.
#[must_use]
pub fn reworded(tray: &Tray, was: &[&str], p: &Play, said: &[String], is_card: &dyn Fn(&str) -> bool) -> Option<Play> {
    let yes = tray.all().filter(|q| tray.state(q) == State::Yes).filter_map(|q| q.does.as_ref());
    let yes = yes.filter(|deed| deed.kind == KIND && was.contains(&deed.of.as_str()));
    let of: Vec<(&Deed, Play)> =
        yes.filter_map(|deed| Some((deed, kotlinx::decode::<Kept>(&deed.data, &JSON).ok()?.entry))).collect();
    // One of the things they said yes to, word for word.
    if of.is_empty() || of.iter().any(|(_, was)| same(&Play { id: p.id.clone(), ..was.clone() }, p)) {
        return None;
    }
    // What the yes made theirs, and not what was before it. The two may read alike, of one day or of none: then the note tells them apart, and
    // where that is the same as well, how many there were.
    let account = |s: &&Source| s.ref_.starts_with(ACCOUNT);
    let made: Vec<String> = of
        .iter()
        .flat_map(|(_, was)| was.sources.iter().zip(theirs(was).sources))
        .filter_map(|(was, now)| account(&was).then_some(now.ref_))
        .collect();
    let own = |s: &Source| of.iter().map(|(_, was)| was.sources.iter().filter(|o| *o == s).count()).max().unwrap_or(0);
    let made_theirs =
        |i: usize, s: &Source| made.contains(&s.ref_) && p.sources[..i].iter().filter(|o| *o == s).count() >= own(s);
    let old = |f: fn(&Play) -> &String| of.iter().any(|(_, was)| f(was) == f(p));
    let new = |f: fn(&Play) -> &String| (!old(f)).then(|| f(p).clone());
    let (sources, others): (Vec<_>, Vec<_>) =
        p.sources.iter().cloned().enumerate().partition(|(i, s)| made_theirs(*i, s));
    let bare = |all: Vec<(usize, Source)>| all.into_iter().map(|(_, s)| s).collect::<Vec<_>>();
    let (sources, others) = (bare(sources), bare(others));
    if !sources.iter().any(|s| said_by_person(&s.ref_)) {
        return None;
    }
    let bare = |s: Source| Source { note: String::new(), ..s };
    let draft = Draft {
        sources: Some(sources.iter().cloned().map(bare).collect()),
        title: new(|p| &p.title),
        body: new(|p| &p.body),
        situation: new(|p| &p.situation),
        choice: new(|p| &p.choice),
        why: new(|p| &p.why),
        end_board: new(|p| &p.end_board),
        ..Draft::default()
    };
    let (draft, told) = playbook_edits::from_person(&draft, said, &[], is_card);
    told?;
    let of_account = draft.sources.unwrap_or_default().into_iter().zip(sources);
    let of_account = of_account.map(|(now, was)| Source { note: was.note, ..now });
    let stated = others.iter().any(|s| said_by_person(&s.ref_));
    let confidence = if p.confidence == Confidence::Stated && !stated { Confidence::Inferred } else { p.confidence };
    Some(Play { sources: of_account.chain(others).collect(), confidence, ..p.clone() })
}

/// `tray` without the questions of entries that say another thing now, or are gone: a yes to one could only fail.
#[must_use]
pub fn settled(tray: &Tray, entries: &[Play], now: i64) -> Tray {
    let open = tray.open();
    let of = |deed: &Deed| deed.kind == KIND && !entries.iter().any(|p| is_same(deed, p) && is_account(p));
    let gone = open.iter().filter(|q| q.does.as_ref().is_some_and(of));
    gone.fold(tray.clone(), |tray, q| asking::drop(&tray, &q.id, "The entry says another thing now.", now))
}
