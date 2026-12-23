//! `core/duel/net/DuelWire.kt`: two players over a network, as messages ([`Wire`], [`encode`], [`decode`]), a line of the log
//! as one seat saw it ([`Line`]), and which moves ask the other player to respond ([`opens`]).
//!
//! The host holds the duel: the log, the seed, both decks. A guest holds what its seat may see.
//!
//! Parity lanes: `duel-wire`, `duel-table`.

use crate::duel::action::DuelAction;
use crate::duel::log::LenientAction;
use crate::duel::view::DuelView;
use crate::kotlinx::{self, Config, Failure};
use crate::{kotlinx_class, kotlinx_sealed};

kotlinx_class! {
    /// `Wire.Hello`: a guest arrives.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Hello {
        /// `proto`.
        "proto" => pub proto: i32 = PROTO,
        /// `name`.
        "name" => pub name: String = String::new(),
        /// `main`.
        "main" => pub main: Vec<i32> = Vec::new(),
        /// `extra`.
        "extra" => pub extra: Vec<i32> = Vec::new(),
        /// `deckName`.
        "deckName" => pub deck_name: String = String::new(),
        /// `secret`: the code that lets it in.
        "secret" => pub secret: i32 = 0,
        /// `token`: a seat token from an earlier connection.
        "token" => pub token: Option<String> = None,
        /// `windows`.
        "windows" => pub windows: String = ACTIVATIONS.to_string(),
    }
}

impl Default for Hello {
    fn default() -> Self {
        Self {
            proto: PROTO,
            name: String::new(),
            main: Vec::new(),
            extra: Vec::new(),
            deck_name: String::new(),
            secret: 0,
            token: None,
            windows: ACTIVATIONS.to_string(),
        }
    }
}

kotlinx_class! {
    /// `Wire.Intent`: moves the guest wants made, as one group, its cards named by the refs in its view.
    #[derive(Debug, Clone)]
    pub struct Intent {
        /// `seq`.
        "seq" => pub seq: i32,
        /// `actions`.
        "actions" => actions: Vec<LenientAction>,
        /// `force`.
        "force" => pub force: bool = false,
    }
}

impl Intent {
    /// `Wire.Intent(seq, actions, force)`.
    #[must_use]
    pub fn new(seq: i32, actions: Vec<DuelAction>, force: bool) -> Self {
        Self { seq, actions: actions.into_iter().map(LenientAction).collect(), force }
    }

    /// `actions`.
    #[must_use]
    pub fn actions(&self) -> Vec<DuelAction> {
        self.actions.iter().map(|a| a.0.clone()).collect()
    }
}

kotlinx_class! {
    /// `Wire.TakeBack`: asks to take back the last move, or answers such an ask.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct TakeBack {
        /// `ask`.
        "ask" => pub ask: bool = true,
        /// `yes`.
        "yes" => pub yes: bool = false,
    }
}

kotlinx_class! {
    /// `Wire.SetWindows`: the guest's own setting for response windows changed.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SetWindows {
        /// `windows`.
        "windows" => pub windows: String,
    }
}

kotlinx_class! {
    /// `Wire.Welcome`: the guest's seat, and the token to come back with.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Welcome {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `token`.
        "token" => pub token: String,
        /// `hostName`.
        "hostName" => pub host_name: String = String::new(),
        /// `proto`.
        "proto" => pub proto: i32 = PROTO,
    }
}

kotlinx_class! {
    /// `Wire.Update`: the table as the guest's seat sees it now, the lines it has not had, and whose answer is awaited.
    #[derive(Debug, Clone)]
    pub struct Update {
        /// `cursor`.
        "cursor" => pub cursor: i32,
        /// `view`.
        "view" => pub view: DuelView,
        /// `lines`.
        "lines" => pub lines: Vec<Line> = Vec::new(),
        /// `waitingFor`.
        "waitingFor" => pub waiting_for: Option<i32> = None,
        /// `takeBackFrom`.
        "takeBackFrom" => pub take_back_from: Option<i32> = None,
    }
}

kotlinx_class! {
    /// `Wire.Refused`: the guest's intent was not made, and why.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Refused {
        /// `seq`.
        "seq" => pub seq: i32,
        /// `reason`.
        "reason" => pub reason: String,
    }
}

kotlinx_class! {
    /// `Wire.Rejected`: the host will not have this guest.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Rejected {
        /// `reason`.
        "reason" => pub reason: String,
    }
}

kotlinx_sealed! {
    /// `Wire`: a message between two players' apps.
    #[derive(Debug, Clone)]
    #[allow(clippy::large_enum_variant)]
    pub enum Wire {
        /// Guest to host.
        Hello(Hello) = "hello",
        /// Guest to host.
        Intent(Intent) = "intent",
        /// Guest to host.
        TakeBack(TakeBack) = "takeback",
        /// Guest to host.
        SetWindows(SetWindows) = "windows",
        /// Guest to host.
        Bye = "bye",
        /// Host to guest.
        Welcome(Welcome) = "welcome",
        /// Host to guest.
        Update(Update) = "update",
        /// Host to guest.
        Refused(Refused) = "refused",
        /// Host to guest.
        Rejected(Rejected) = "rejected",
    }
}

/// `Wire.PROTO`: raised when a message changes shape, so an old app cannot read it.
pub const PROTO: i32 = 1;

/// `WireCodec.json`.
pub const JSON: Config = Config {
    ignore_unknown_keys: true,
    is_lenient: true,
    coerce_input_values: true,
    class_discriminator: "t",
    ..Config::DEFAULT
};

/// `WireCodec.encode(w)`.
///
/// # Errors
///
/// A number that is not finite in a throw of the dice.
pub fn encode(w: &Wire) -> Result<String, Failure> {
    kotlinx::encode(w, &JSON)
}

/// `WireCodec.decode(text)`: none for what is no message.
#[must_use]
pub fn decode(text: &str) -> Option<Wire> {
    kotlinx::decode(text, &JSON).ok()
}

kotlinx_class! {
    /// `Line`: a line of the log, as the seat it is sent to saw it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Line {
        /// `i`: its entry.
        "i" => pub i: i32,
        /// `text`.
        "text" => pub text: String,
        /// `seat`: whose.
        "seat" => pub seat: Option<i32> = None,
        /// `chat`: words, not a move.
        "chat" => pub chat: bool = false,
        /// `turn`.
        "turn" => pub turn: i32 = 0,
        /// `at`.
        "at" => pub at: i64 = 0,
    }
}

/// `Windows.OFF`: the other player is never asked.
pub const OFF: &str = "off";
/// `Windows.ACTIVATIONS`: asked on an activation.
pub const ACTIVATIONS: &str = "activations";
/// `Windows.SUMMONS`: asked on a Summon too.
pub const SUMMONS: &str = "summons";
/// `Windows.ALWAYS`: asked on every move.
pub const ALWAYS: &str = "always";
/// `Windows.FULL`: asked on activations, Summons, attacks and each new phase.
pub const FULL: &str = "full";

/// `Windows.ALL`: what a networked table offers.
pub const ALL: [&str; 4] = [OFF, ACTIVATIONS, SUMMONS, ALWAYS];

/// `Windows.opens(actions, setting)`: whether these moves ask a player with this setting.
#[must_use]
pub fn opens(actions: &[DuelAction], setting: &str) -> bool {
    if setting == OFF {
        return false;
    }
    let table: Vec<&DuelAction> = actions.iter().filter(|a| !a.social()).collect();
    if table.is_empty() {
        return false;
    }
    if setting == ALWAYS {
        return true;
    }
    let activation = table.iter().any(|a| matches!(a, DuelAction::ChainAdd(_)));
    let summon = table.iter().any(|a| match a {
        DuelAction::Move(m) => matches!(m.how.as_deref(), Some("normal" | "special" | "tribute")),
        DuelAction::Token(_) => true,
        _ => false,
    });
    let battle_or_phase = table.iter().any(|a| matches!(a, DuelAction::Attack(_) | DuelAction::Phase(_)));
    activation || ((setting == SUMMONS || setting == FULL) && summon) || (setting == FULL && battle_or_phase)
}
