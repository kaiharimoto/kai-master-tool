//! `core/ai/crew/ClaimBoard.kt`: what a task may write, or read, declared at its spawn ([`Claim`]), and who holds which
//! claims now, across every crew and the app's own learning jobs ([`ClaimBoard`]): one writer a thing.
//!
//! Kotlin's `take` suspends until the way is clear. Here a holder looks once ([`ClaimBoard::look`]): it is given its
//! claims, or told why not and waits, to look again when [`ClaimBoard::changed`] has moved or after [`RECHECK_MS`].
//!
//! Parity lanes: `crew-claims`, `crew-engine`.

use std::fmt;

use super::slots::Slots;
use crate::kotlin;
use crate::kotlinx_class;
use crate::world::world_codec;

kotlinx_class! {
    /// `Claim`: `deck:<id>`, `playbook:<deck>`, `guide:<deck>`, `notes:<deck>`, `brain:<deck>`, `web:<id>`,
    /// `world:<id>/<path>`, `effects:<card>`, `prefs` or `ui`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Claim {
        /// What is claimed.
        "resource" => pub resource: String,
        /// To write it; a read blocks nobody.
        "write" => pub write: bool = false,
    }
}

impl fmt::Display for Claim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", if self.write { "write" } else { "read" }, self.resource)
    }
}

const KINDS: &[&str] = &["deck", "playbook", "guide", "notes", "brain", "web", "world", "effects"];
const WHOLE: &[&str] = &["prefs", "ui"];
const WORLD: &str = "world:";

impl Claim {
    /// `Claim(resource, write)`.
    #[must_use]
    pub fn new(resource: &str, write: bool) -> Self {
        Self { resource: resource.to_string(), write }
    }

    /// `Claim.covers(whole, part)`: whether `whole` is `part`, or a thing it is inside of: a World and a file of it (B405). A
    /// World's paths go without case, as they do on Windows and mostly on a Mac: `A.js` and `a.js` are one file there.
    #[must_use]
    pub fn covers(whole: &str, part: &str) -> bool {
        let inside = |whole: &str, part: &str| {
            part.strip_prefix(whole).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        if whole.starts_with(WORLD) && part.starts_with(WORLD) {
            inside(&whole.to_ascii_lowercase(), &part.to_ascii_lowercase())
        } else {
            inside(whole, part)
        }
    }

    /// `Claim.valid(resource)`: whether it names a thing a claim can hold.
    #[must_use]
    pub fn valid(resource: &str) -> bool {
        Self::named(resource).is_some()
    }

    /// `Claim.file(id, path)`: a file of a World as a resource: by the path it is written at, however it was spelt (B405); none
    /// for one that is not safe.
    #[must_use]
    pub fn file(id: &str, path: &str) -> Option<String> {
        world_codec::safe(path).map(|path| format!("{WORLD}{id}/{path}"))
    }

    /// `Claim.named(resource)`: in its one spelling, or none when it names nothing a claim can hold.
    fn named(resource: &str) -> Option<String> {
        if WHOLE.contains(&resource) {
            return Some(resource.to_string());
        }
        let (kind, rest) = resource.split_once(':')?;
        if !KINDS.contains(&kind) || rest.is_empty() || rest.chars().any(kotlin::is_whitespace_char) {
            return None;
        }
        match rest.split_once('/') {
            Some((id, path)) if kind == "world" => Self::file(id, path),
            _ => Some(resource.to_string()),
        }
    }

    /// `Claim.parse(word)`: "write playbook:d1", or "playbook:d1" for a read; none when it names no resource.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        let word = kotlin::trim(word);
        let write = word.starts_with("write ");
        let rest = word.strip_prefix("write ").unwrap_or(word);
        let resource = kotlin::trim(rest.strip_prefix("read ").unwrap_or(rest));
        Self::named(resource).map(|resource| Self { resource, write })
    }
}

/// `ClaimBoard.RECHECK_MS`: how often a waiter looks again.
pub const RECHECK_MS: i64 = 5_000;

/// The first write in the way of a holder's claims: its resource, and who holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocker {
    /// The resource.
    pub resource: String,
    /// Its writer.
    pub holder: String,
}

/// `ClaimBoard`: the app keeps one. Claims are granted together or not at all; a starter's claim is shared with what it
/// started; a holder no longer alive is let go of, and said.
pub struct ClaimBoard {
    alive: Box<dyn Fn(&str) -> bool + Send>,
    on_leak: Box<dyn FnMut(&str) + Send>,
    held: Vec<(String, Vec<Claim>)>,
    changed: u64,
    waiting: Slots<String>,
}

impl Default for ClaimBoard {
    fn default() -> Self {
        Self::new(Box::new(|_| true), Box::new(|_| ()))
    }
}

impl fmt::Debug for ClaimBoard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClaimBoard").field("held", &self.held).field("changed", &self.changed).finish_non_exhaustive()
    }
}

impl ClaimBoard {
    /// `ClaimBoard(alive, onLeak)`. `alive` is asked while the board is held: it may not ask the board back.
    #[must_use]
    pub fn new(alive: Box<dyn Fn(&str) -> bool + Send>, on_leak: Box<dyn FnMut(&str) + Send>) -> Self {
        Self { alive, on_leak, held: Vec::new(), changed: 0, waiting: Slots::default() }
    }

    /// Moves whenever a claim is let go of: a waiter that saw another number looks again.
    #[must_use]
    pub fn changed(&self) -> u64 {
        self.changed
    }

    /// `blocker(holder, claims, shares)`: what would stand in the way now, taking nothing.
    #[must_use]
    pub fn blocker(&self, holder: &str, claims: &[Claim], shares: &[String]) -> Option<Blocker> {
        claims.iter().filter(|c| c.write).find_map(|c| {
            let one = |t: &Claim| Claim::covers(&t.resource, &c.resource) || Claim::covers(&c.resource, &t.resource);
            let in_the_way = |(h, theirs): &&(String, Vec<Claim>)| {
                h != holder && !shares.contains(h) && theirs.iter().any(|t| t.write && one(t))
            };
            let (by, _) = self.held.iter().find(in_the_way)?;
            Some(Blocker { resource: c.resource.clone(), holder: by.clone() })
        })
    }

    /// One turn of `take`: the claims are the holder's, all together, or why not. A holder in the way that is not alive is
    /// let go of first.
    ///
    /// # Errors
    ///
    /// The words of what stands in the way.
    pub fn look(&mut self, holder: &str, claims: &[Claim], shares: &[String]) -> Result<(), String> {
        while let Some(Blocker { resource, holder: by }) = self.blocker(holder, claims, shares) {
            if (self.alive)(&by) {
                return Err(format!("{resource} is being written by {by}"));
            }
            self.held.retain(|(h, _)| *h != by);
            (self.on_leak)(&by);
            self.changed = self.changed.wrapping_add(1);
        }
        match self.held.iter_mut().find(|(h, _)| h == holder) {
            Some((_, had)) => *had = claims.to_vec(),
            None => self.held.push((holder.to_string(), claims.to_vec())),
        }
        Ok(())
    }

    /// `release(holder)`.
    pub fn release(&mut self, holder: &str) {
        let had = self.held.len();
        self.held.retain(|(h, _)| h != holder);
        if self.held.len() != had {
            self.changed = self.changed.wrapping_add(1);
        }
    }

    /// `holders()`: who holds what, in the order they took it.
    #[must_use]
    pub fn holders(&self) -> &[(String, Vec<Claim>)] {
        &self.held
    }

    /// A holder told to wait begins to.
    pub(crate) fn join(&mut self, holder: &str) {
        self.waiting.join(holder.to_string());
    }

    /// A holder waits no longer.
    pub(crate) fn leave(&mut self, holder: &str) {
        self.waiting.leave(&holder.to_string());
    }

    /// Who waits, in the order they hear of a change.
    pub(crate) fn waiting(&self) -> Vec<String> {
        self.waiting.all()
    }
}
