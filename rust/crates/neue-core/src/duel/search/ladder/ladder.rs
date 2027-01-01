//! `core/duel/search/ladder/Ladder.kt`: the ladder's fixed seeds, its players and what each pair plays, its games and
//! its book. How a game ended is [`crate::duel::record::duel_results::ending`]'s and the referee's.
//!
//! Parity lanes: `search-ladder`, `search-ratings`, `ladder-book`.

use std::rc::Rc;

use crate::kotlinx::{self, Config};
use crate::kotlinx_class;

use super::super::super::matches::match_table;
use super::super::search_player::{Decided, SearchPlayer, Strength, name};
use super::super::search_version::{self, SearchVersion};
use super::super::seat_door::DoorPlayer;
use super::bench;
use super::greedy_player::{self, GreedyPlayer};

/// `LadderSeed`: one of the ladder's fixed seeds, `n` from 1, the duel's seed and the decks seat 0 and seat 1 play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LadderSeed {
    /// `n`.
    pub n: i32,
    /// `seed`.
    pub seed: i64,
    /// `decks`.
    pub decks: (String, String),
}

/// `LadderSeeds.COUNT`: the deals.
pub const COUNT: i32 = 24;

/// `LadderSeeds.all`: the bench's nine pairings of decks in turn.
#[must_use]
pub fn seeds() -> Vec<LadderSeed> {
    let ids: Vec<String> = bench::decks().into_iter().map(|d| d.id).collect();
    let pairings: Vec<(String, String)> =
        ids.iter().flat_map(|a| ids.iter().map(move |b| (a.clone(), b.clone()))).collect();
    (0..COUNT)
        .map(|i| LadderSeed {
            n: i + 1,
            seed: 7_919_i64 * i64::from(i + 1) + 104_729,
            decks: pairings[usize::try_from(i).expect("not below 0") % pairings.len()].clone(),
        })
        .collect()
}

/// `LadderSeeds.of(n)`.
#[must_use]
pub fn seed_of(n: i32) -> Option<LadderSeed> {
    usize::try_from(n - 1).ok().and_then(|i| seeds().into_iter().nth(i))
}

/// `LadderPlayers.GREEDY`.
pub const GREEDY: &str = greedy_player::VERSION;
/// `LadderPlayers.BLANK_FAST`: the same search, assuming the other seat holds nothing.
pub const BLANK_FAST: &str = "search-v0/blank/fast";
/// `LadderPlayers.FAST`.
pub const FAST: &str = "search-v0/field/fast";
/// `LadderPlayers.STRONG`.
pub const STRONG: &str = "search-v0/field/strong";
/// `LadderPlayers.V1_FAST`.
pub const V1_FAST: &str = "search-v1/field/fast";

/// `LadderPlayers.fast(n)`: version `n` at Fast, guessing from the bench's decks.
#[must_use]
pub fn fast(n: i32) -> String {
    format!("search-v{n}/field/fast")
}

/// `LadderPlayer`: a player on the ladder.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct LadderPlayer {
    pub id: String,
    pub name: String,
    pub engine: String,
    pub model: String,
}

/// `LadderQuestion`: is `candidate` ahead of `parent`?
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct LadderQuestion {
    pub candidate: String,
    pub parent: String,
    pub label: String,
    pub gate: bool,
    pub attempts: i32,
}

/// `LadderPair`: two players set against each other on their first `seeds` deals, each from both seats.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct LadderPair {
    pub a: String,
    pub b: String,
    pub seeds: i32,
}

fn pair(a: &str, b: &str, seeds: i32) -> LadderPair {
    LadderPair { a: a.to_string(), b: b.to_string(), seeds }
}

/// `LadderRoster(versions)`: the ladder's players for the search versions known.
#[derive(Debug, Clone)]
pub struct LadderRoster {
    /// `versions`.
    pub versions: Vec<SearchVersion>,
}

impl LadderRoster {
    /// `LadderRoster(versions)`.
    #[must_use]
    pub fn new(versions: Vec<SearchVersion>) -> Self {
        Self { versions }
    }

    /// `LadderPlayers.builtIn`: the ladder of the built-in versions alone.
    #[must_use]
    pub fn built_in() -> Self {
        Self::new(search_version::built_in())
    }

    /// `all`: Greedy, v0 guessing nothing and at Strong, and every version at Fast.
    #[must_use]
    pub fn all(&self) -> Vec<LadderPlayer> {
        let player = |id: &str, n: &str, engine: String, model: String| LadderPlayer {
            id: id.to_string(),
            name: n.to_string(),
            engine,
            model,
        };
        let mut out = vec![
            player(GREEDY, "Greedy", greedy_player::VERSION.to_string(), "summon, attack, end".to_string()),
            player(BLANK_FAST, "Search v0, guessing nothing · Fast", name(0), format!("{} · blank · Fast", name(0))),
            player(FAST, "Search v0 · Fast", name(0), format!("{} · Fast", name(0))),
            player(STRONG, "Search v0 · Strong", name(0), format!("{} · Strong", name(0))),
        ];
        for v in self.versions.iter().filter(|v| v.n >= 1) {
            out.push(player(&fast(v.n), &format!("Search v{} · Fast", v.n), v.name(), format!("{} · Fast", v.name())));
        }
        out
    }

    /// `of(id)`.
    #[must_use]
    pub fn of(&self, id: &str) -> Option<LadderPlayer> {
        self.all().into_iter().find(|p| p.id == id)
    }

    /// `inUseVersion`.
    #[must_use]
    pub fn in_use_version(&self) -> SearchVersion {
        search_version::in_use(&self.versions)
    }

    /// `inUse`: the version in use's player at Fast.
    #[must_use]
    pub fn in_use(&self) -> String {
        fast(self.in_use_version().n)
    }

    /// Whether the version `id` plays won its place under earlier rules.
    #[must_use]
    pub fn won_under_earlier_rules(&self, id: &str) -> bool {
        self.fast_version(id).is_some_and(|v| v.won_under_earlier_rules())
    }

    /// Whether the version `id` plays passed against one that has lost its own place since.
    #[must_use]
    pub fn beat_one_that_fell(&self, id: &str) -> bool {
        self.fast_version(id).is_some_and(|v| v.passed() && !search_version::holds(&v, &self.versions))
    }

    /// `candidates`: every version made from another, oldest first.
    #[must_use]
    pub fn candidates(&self) -> Vec<SearchVersion> {
        let mut out: Vec<SearchVersion> =
            self.versions.iter().filter(|v| v.n >= 1 && v.parent.is_some()).cloned().collect();
        out.sort_by_key(|v| v.n);
        out
    }

    /// `questions`: what the ladder answers, each a sign test on paired deals.
    #[must_use]
    pub fn questions(&self) -> Vec<LadderQuestion> {
        let q = |c: &str, p: &str, label: &str, gate: bool, attempts: i32| LadderQuestion {
            candidate: c.to_string(),
            parent: p.to_string(),
            label: label.to_string(),
            gate,
            attempts,
        };
        let mut out = vec![
            q(FAST, GREEDY, "Search v0 against Greedy", false, 1),
            q(FAST, BLANK_FAST, "Search v0 against itself guessing nothing", false, 1),
            q(V1_FAST, GREEDY, "Search v1 against Greedy", false, 1),
        ];
        for v in self.candidates() {
            let Some(p) = v.parent else { continue };
            let what =
                v.step.clone().or_else(|| (!crate::kotlin::is_blank(&v.note) && v.n > 1).then(|| v.note.clone()));
            let label = format!(
                "Search v{} against v{p}{}, to replace it",
                v.n,
                what.map(|w| format!(" ({w})")).unwrap_or_default()
            );
            out.push(q(&fast(v.n), &fast(p), &label, true, search_version::attempts(&v, &self.versions)));
        }
        out
    }

    /// `pairs`: what the ladder plays.
    #[must_use]
    pub fn pairs(&self) -> Vec<LadderPair> {
        let mut out = vec![
            pair(FAST, GREEDY, COUNT),
            pair(BLANK_FAST, GREEDY, COUNT),
            pair(FAST, BLANK_FAST, COUNT),
            pair(STRONG, FAST, COUNT / 2),
        ];
        for v in self.candidates() {
            let Some(p) = v.parent else { continue };
            out.push(pair(&fast(v.n), &fast(p), COUNT));
            if v.n == 1 {
                out.push(pair(V1_FAST, GREEDY, COUNT));
            }
        }
        out
    }

    /// The version a player id plays at Fast, guessing from the bench: `search-v<n>/field/fast`.
    fn fast_version(&self, id: &str) -> Option<SearchVersion> {
        let digits = id.strip_prefix("search-v")?.strip_suffix("/field/fast")?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let n = crate::kotlin::to_int_or_null(digits)?;
        self.versions.iter().find(|v| v.n == n).cloned()
    }

    /// `make(id)`: `id` as a seat to play; none for an id this roster does not know.
    #[must_use]
    pub fn make(&self, id: &str) -> Option<Box<dyn DoorPlayer>> {
        let never: Rc<dyn Fn() -> bool> = Rc::new(|| false);
        self.make_until(id, &never)
    }

    /// `make(id)`, its search given up once `stop` says so: Kotlin's cancellation of a run.
    #[must_use]
    pub fn make_until(&self, id: &str, stop: &Rc<dyn Fn() -> bool>) -> Option<Box<dyn DoorPlayer>> {
        let no = || stop.clone();
        let quiet = || -> Decided { Box::new(|_, _| {}) };
        match id {
            GREEDY => Some(Box::new(GreedyPlayer)),
            BLANK_FAST => Some(Box::new(SearchPlayer::new(
                Rc::new(|_| super::super::worlds::Prior::Blank),
                Strength::Fast,
                no(),
                search_version::v0(),
                quiet(),
            ))),
            STRONG => Some(Box::new(SearchPlayer::new(
                Rc::new(|_| bench::prior()),
                Strength::Strong,
                no(),
                search_version::v0(),
                quiet(),
            ))),
            _ => {
                let v = self.fast_version(id)?;
                let player: Box<dyn DoorPlayer> =
                    Box::new(SearchPlayer::new(Rc::new(|_| bench::prior()), Strength::Fast, no(), v, quiet()));
                Some(player)
            }
        }
    }
}

/// `MatchTable.PAIRING`: how a game now is played. One played another way is kept and never counted.
pub const PAIRING: i32 = match_table::PAIRING;

kotlinx_class! {
    /// `LadderGame`: one game on the ladder.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LadderGame {
        /// `seed`: the ladder's own number of it.
        "seed" => pub seed: i32,
        /// `players`, in seat order.
        "players" => pub players: Vec<String>,
        /// `winner`: the seat that won, none for a draw.
        "winner" => pub winner: Option<i32> = None,
        /// `how`.
        "how" => pub how: String = String::new(),
        /// `turns`.
        "turns" => pub turns: i32 = 0,
        /// `bench`: the bench's print it was played on.
        "bench" => pub bench: String = String::new(),
        /// `at`.
        "at" => pub at: i64 = 0,
        /// `pairing`: how its seats were named; 1, absent, for a game from before they were named by place.
        "pairing" => pub pairing: i32 = 1,
    }
}

impl LadderGame {
    /// `score(player)`: 1 a win, ½ a draw, 0 a loss; none when it did not play.
    #[must_use]
    pub fn score(&self, player: &str) -> Option<f64> {
        let seat = self.players.iter().position(|p| p == player)?;
        let seat = i32::try_from(seat).expect("two seats");
        Some(match self.winner {
            None => 0.5,
            Some(w) if w == seat => 1.0,
            Some(_) => 0.0,
        })
    }
}

kotlinx_class! {
    /// `LadderBook`: every game played, on any bench.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LadderBook {
        /// `version`.
        "version" => pub version: i32 = 1,
        /// `games`.
        "games" => pub games: Vec<LadderGame> = Vec::new(),
    }
}

impl Default for LadderBook {
    fn default() -> Self {
        Self { version: 1, games: Vec::new() }
    }
}

/// `LadderCodec.FILE`: under the duel's own folder, beside the replays and records.
pub const FILE: &str = "ladder.json";

/// `LadderCodec.json`.
const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

/// `LadderCodec.encode(b)`.
#[must_use]
pub fn encode(b: &LadderBook) -> String {
    kotlinx::encode(b, &JSON).unwrap_or_default()
}

/// `LadderCodec.read(text)`: none when this version cannot read it, never to be written over as if it held nothing.
#[must_use]
pub fn read(text: &str) -> Option<LadderBook> {
    kotlinx::decode(text, &JSON).ok()
}

/// `LadderCodec.decode(text)`: a file that does not read is an empty ladder.
#[must_use]
pub fn decode(text: &str) -> LadderBook {
    read(text).unwrap_or_default()
}

impl LadderBook {
    /// `on(bench)`: the games on `bench` and the ladder's deals, named by place.
    #[must_use]
    pub fn on(&self, bench: &str) -> Vec<LadderGame> {
        self.games
            .iter()
            .filter(|g| g.bench == bench && (1..=COUNT).contains(&g.seed) && match_table::played_as_now(g.pairing))
            .cloned()
            .collect()
    }

    /// `earlierPairing()`: games kept from before seats were named by place, never paired with the rest.
    #[must_use]
    pub fn earlier_pairing(&self) -> Vec<LadderGame> {
        self.games.iter().filter(|g| !match_table::played_as_now(g.pairing)).cloned().collect()
    }

    /// `with(g)`: `g` kept, replacing a game of the same seed, players, bench and pairing.
    #[must_use]
    pub fn with(&self, g: LadderGame) -> Self {
        let mut games: Vec<LadderGame> = self
            .games
            .iter()
            .filter(|x| !(x.seed == g.seed && x.players == g.players && x.bench == g.bench && x.pairing == g.pairing))
            .cloned()
            .collect();
        games.push(g);
        Self { version: self.version, games }
    }
}

/// `LadderMatch`: a game the ladder owes, a seed with players in seat order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LadderMatch {
    /// `seed`.
    pub seed: LadderSeed,
    /// `players`.
    pub players: Vec<String>,
}

/// `LadderRun.owed(book, pair, roster)`: the games `pair` still owes.
#[must_use]
pub fn owed_of(book: &LadderBook, pair: &LadderPair, roster: &LadderRoster, bench: &str) -> Vec<LadderMatch> {
    let of = |m: &LadderMatch| {
        m.seed.n <= pair.seeds
            && m.players.iter().all(|p| *p == pair.a || *p == pair.b)
            && [&pair.a, &pair.b].iter().all(|p| m.players.contains(p))
    };
    owed(book, roster, bench).into_iter().filter(of).collect()
}

/// `LadderRun.owed(book, roster)`: the games `book` lacks for the roster's pairs, on `bench`, in a fixed order.
#[must_use]
pub fn owed(book: &LadderBook, roster: &LadderRoster, bench: &str) -> Vec<LadderMatch> {
    let have: Vec<(i32, Vec<String>)> = book.on(bench).into_iter().map(|g| (g.seed, g.players)).collect();
    let all = seeds();
    let mut out = Vec::new();
    for p in roster.pairs() {
        for s in all.iter().take(usize::try_from(p.seeds).unwrap_or(0)) {
            for players in [vec![p.a.clone(), p.b.clone()], vec![p.b.clone(), p.a.clone()]] {
                if have.iter().any(|(n, ps)| *n == s.n && *ps == players) {
                    continue;
                }
                if !players.iter().all(|x| roster.make(x).is_some()) {
                    continue;
                }
                out.push(LadderMatch { seed: s.clone(), players });
            }
        }
    }
    out
}
