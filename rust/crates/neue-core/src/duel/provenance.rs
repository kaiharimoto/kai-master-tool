//! `core/duel/Provenance.kt`: who made a move, and how the table was set when they did, kept on every entry of the log
//! and stamped on commit ([`Provenance::seal`]). An Ai move carries a fingerprint of the view it acted on, never the
//! view.
//!
//! Parity lane: `duel-log`.

use crate::kotlinx;
use crate::kotlinx_class;
use crate::sync::sha256;

use super::Thrown;
use super::ai::brief;
use super::log::{DuelCodec, DuelEntry, DuelHeader};
use super::state::DuelState;
use super::view::DuelView;

kotlinx_class! {
    /// `Provenance`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Provenance {
        /// `by`: who moved.
        "by" => pub by: String = Provenance::PERSON.to_string(),
        /// `aiSeat`: the seat Ai held then.
        "aiSeat" => pub ai_seat: Option<i32> = None,
        /// `aiKnows`: Ai's knowledge setting then.
        "aiKnows" => pub ai_knows: Option<String> = None,
        /// `eyes`: the person's eyes on a hot-seat then.
        "eyes" => pub eyes: Option<String> = None,
        /// `view`: Ai's own move, the first 16 hex digits of its view's SHA-256.
        "view" => pub view: Option<String> = None,
        /// `peeks`: Ai's own move, the peeks it had taken before it.
        "peeks" => pub peeks: Option<i32> = None,
        /// `peek`: this entry is one of Ai's peeks.
        "peek" => pub peek: bool = false,
        /// `net`: a networked table.
        "net" => pub net: bool = false,
        /// `engine`: Ai's move made by the app's own search, its version.
        "engine" => pub engine: Option<String> = None,
        /// `via`: the person's move made for them by Claude at the desk.
        "via" => pub via: Option<String> = None,
    }
}

impl Default for Provenance {
    fn default() -> Self {
        Self {
            by: Self::PERSON.to_string(),
            ai_seat: None,
            ai_knows: None,
            eyes: None,
            view: None,
            peeks: None,
            peek: false,
            net: false,
            engine: None,
            via: None,
        }
    }
}

impl Provenance {
    /// `PERSON`.
    pub const PERSON: &str = "person";
    /// `AI`.
    pub const AI: &str = "ai";
    /// `GUEST`: the player at the other end of a networked table.
    pub const GUEST: &str = "guest";
    /// `TABLE`: the table itself, or its referee.
    pub const TABLE: &str = "table";

    /// `byAi`.
    #[must_use]
    pub fn by_ai(&self) -> bool {
        self.by == Self::AI
    }

    /// `seal(by, state, header, played)`: `by` as it is written into the log. An Ai move gets the fingerprint of the
    /// view it acted on and the peeks it had taken; anyone else's carries no fingerprint, whatever it was handed.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws building the view.
    pub fn seal(
        by: Option<&Self>,
        state: &DuelState,
        header: &DuelHeader,
        played: &[DuelEntry],
    ) -> Result<Option<Self>, Thrown> {
        let Some(by) = by else { return Ok(None) };
        let plain = || Self { view: None, peeks: None, ..by.clone() };
        if !by.by_ai() {
            return Ok(Some(plain()));
        }
        let Some(seat) = by.ai_seat else { return Ok(Some(plain())) };
        let viewer = brief::viewer(by.ai_knows.as_deref().unwrap_or(brief::SELF), seat);
        let peeks = played.iter().filter(|e| e.by.as_ref().is_some_and(|b| b.peek)).count();
        Ok(Some(Self {
            view: Some(Self::view_hash(state, viewer, header.seed)?),
            peeks: Some(i32::try_from(peeks).expect("a count")),
            ..by.clone()
        }))
    }

    /// `viewHash(state, viewer, secret)`: the fingerprint of the table as `viewer` sees it.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws building the view.
    pub fn view_hash(state: &DuelState, viewer: Option<i32>, secret: i64) -> Result<String, Thrown> {
        let view = DuelView::of(state, viewer, secret)?;
        let text = kotlinx::encode(&view, &DuelCodec::JSON).expect("a view holds no number that is not finite");
        let mut hex = sha256::hex_text(&text);
        hex.truncate(16);
        Ok(hex)
    }
}
