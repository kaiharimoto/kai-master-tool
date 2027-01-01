//! `core/duel/net/DuelWire.kt`: two players over a network, as messages ([`Wire`], [`encode`], [`decode`]), a line of the log
//! as one seat saw it ([`Line`]), and which moves ask the other player to respond ([`opens`]).
//!
//! The host holds the duel: the log, the seed, both decks. A guest holds what its seat may see.
//!
//! Parity lanes: `duel-wire`, `duel-table`.

use crate::duel::action::{DuelAction, Place};
use crate::duel::log::LenientAction;
use crate::duel::lounge::lounge_match::MatchScore;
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
        /// `side`: the Side Deck it brings, by an app that plays a match ([`net_match`](super::net_match)); none from one that does
        /// not know of any.
        "side" => pub side: Option<Vec<i32>> = None,
    }
}

kotlinx_class! {
    /// Guest to host: it is ready for a game of a match, with the deck for it, or no longer is.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Next {
        /// `game`: the one it is ready for, from 1.
        "game" => pub game: i32,
        /// `ready`.
        "ready" => pub ready: bool = true,
        /// `main`.
        "main" => pub main: Vec<i32> = Vec::new(),
        /// `extra`.
        "extra" => pub extra: Vec<i32> = Vec::new(),
        /// `side`.
        "side" => pub side: Vec<i32> = Vec::new(),
        /// `first`: whether it goes first, said by whoever chooses.
        "first" => pub first: Option<bool> = None,
    }
}

kotlinx_class! {
    /// Either way: the name of the deck a player played, which they chose to say once a game was over.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Played {
        /// `name`.
        "name" => pub name: String,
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
        /// `seen`: the cursor of the table they were made at; none from an app that does not say.
        "seen" => pub seen: Option<i32> = None,
        /// `deck`: [`Update::deck`] as the guest had it, when they were made with its Deck open: what a card named out of it is
        /// read by.
        "deck" => pub deck: Option<Vec<i32>> = None,
        /// `game`: [`Update::game`] of the table they were made at; none from an app that does not say.
        "game" => pub game: Option<i32> = None,
    }
}

impl Intent {
    /// `Wire.Intent(seq, actions, force)`.
    #[must_use]
    pub fn new(seq: i32, actions: Vec<DuelAction>, force: bool) -> Self {
        Self {
            seq,
            actions: actions.into_iter().map(LenientAction).collect(),
            force,
            seen: None,
            deck: None,
            game: None,
        }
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
        /// `game`: [`Update::game`] of the table it is about; none from an app that does not say.
        "game" => pub game: Option<i32> = None,
        /// `taken`: [`Update::taken`] of the table it is asked at.
        "taken" => pub taken: Option<i32> = None,
    }
}

impl TakeBack {
    /// `Wire.TakeBack(ask, yes)`.
    #[must_use]
    pub fn new(ask: bool, yes: bool) -> Self {
        Self { ask, yes, game: None, taken: None }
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
        /// `looks`: this host answers a [`Look`].
        "looks" => pub looks: bool = false,
    }
}

kotlinx_class! {
    /// `Wire.Look`: the guest laid its own Deck open, or shut it: while it is open it is told what is in it. A host that does
    /// not say it [`looks`](Welcome::looks) never answers.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Look {
        /// `open`.
        "open" => pub open: bool,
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
        /// `heard`: the last of this guest's intents that the host has answered; none from an app that does not say.
        "heard" => pub heard: Option<i32> = None,
        /// `unmade`: why the `heard` one was not made, when it was refused: its answer may have gone with a line that died.
        "unmade" => pub unmade: Option<String> = None,
        /// `deck`: what is in this seat's own Deck while it lies open on their screen, by name: never its order, a place in it
        /// or a uid. Empty where nothing is told; none when it is not open.
        "deck" => pub deck: Option<Vec<i32>> = None,
        /// `match`: how the match stands; none before its first game has ended, and from a host that plays none. A guest that has one may
        /// say a [`Next`].
        "match" => pub score: Option<MatchScore> = None,
        /// `game`: which of the games dealt at this table it is, from 1, over every match; none from an app that deals one. What is made at a
        /// table says it back, since a card's number and the log's length mean another thing in the next game.
        "game" => pub game: Option<i32> = None,
        /// `taken`: how many moves have been taken back at this table; none from an app that does not say. An ask says it back: one
        /// made before the last was taken back is about that one, not about the move before it.
        "taken" => pub taken: Option<i32> = None,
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
        Look(Look) = "look",
        /// Guest to host.
        Next(Next) = "next",
        /// Either way.
        Played(Played) = "played",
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
    // An answer is no move at the table: with two players on [`ALWAYS`] each Pass asked the other one again, without end (B1258).
    // Nor are the dice and who goes first: there is no duel yet to respond in, and whoever won the roll waited for the other.
    let before = |a: &DuelAction| matches!(a, DuelAction::OpeningRoll(_) | DuelAction::GoFirst(_));
    let table: Vec<&DuelAction> =
        actions.iter().filter(|a| !a.social() && !matches!(a, DuelAction::Answer(_)) && !before(a)).collect();
    if table.is_empty() {
        return false;
    }
    if setting == ALWAYS {
        return true;
    }
    let activation = table.iter().any(|a| matches!(a, DuelAction::ChainAdd(_)));
    let summon = table.iter().any(|a| match a {
        // A Tribute given is no Summon yet, one made with it is.
        DuelAction::Move(m) => {
            matches!(m.how.as_deref(), Some("normal" | "special"))
                || m.how.as_deref() == Some("tribute") && matches!(m.to, Place::Zone(_))
        }
        DuelAction::Token(_) => true,
        _ => false,
    });
    let battle_or_phase = table.iter().any(|a| matches!(a, DuelAction::Attack(_) | DuelAction::Phase(_)));
    activation || ((setting == SUMMONS || setting == FULL) && summon) || (setting == FULL && battle_or_phase)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part this version does not know is passed over, JSON or not, as kotlinx passes over it; one it knows is not, nor
    /// one whose brackets or quotes do not close.
    #[test]
    fn a_greeting_is_read_past_a_part_it_does_not_know() {
        let plain = decode(r#"{"t":"hello","name":"Rin"}"#).expect("a greeting");
        let past = |part: &str| decode(&format!(r#"{{"t":"hello","later":{part},"name":"Rin"}}"#));
        for part in ["{1 2 [,,:] \"}\" \\}", "[1,,]", r#"{"a":[1 2],"b":{"c" 3}}"#] {
            assert_eq!(past(part).map(|w| encode(&w)), Some(encode(&plain)), "{part}");
        }
        for part in ["{1 2", "[1 2}", r#"["a]"#, r#"{"\x"}"#, r#"{"b":[}"]"]}"#, "}", ","] {
            assert!(past(part).is_none(), "{part}");
        }
        assert!(decode(r#"{"t":"hello","name":{1 2}}"#).is_none(), "a part it knows");
        // However many it passes over, the next is read as deep as the first.
        let many = r#""x":{"a":[1 2]},"#.repeat(1_200);
        assert!(decode(&format!(r#"{{"t":"hello",{many}"later":[[[1]]],"name":"Rin"}}"#)).is_some());
        assert!(decode(r#"{"name":"Rin","later":{1 2},"t":"hello"}"#).is_none(), "read as a tree, where all is JSON");
    }

    /// However deep it goes and however late it fails, no part of it is passed over twice.
    #[test]
    fn a_deep_part_that_is_no_json_takes_no_time() {
        let deep = 400;
        let part = format!("{}[1 2{}]{}", r#"{"a":"#.repeat(deep), ",[]".repeat(100_000), " :}".repeat(deep));
        let began = crate::own_time::Own::begin();
        assert!(decode(&format!(r#"{{"t":"hello","later":{part},"name":"Rin"}}"#)).is_some());
        assert!(began.spent().as_secs() < 5);
    }
}
