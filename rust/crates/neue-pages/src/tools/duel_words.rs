//! What a search of the table came to, in words for Ai (`SearchWords.decision` of `core/duel/search/SearchVersion.kt`), and the
//! log read back a line an entry. Its Kotlin file is pinned, and `duel_search` in `fixtures/tools/` holds what it says.

use neue_core::duel::Thrown;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::effects::script_book::ScriptBook;
use neue_core::duel::log::DuelGame;
use neue_core::duel::rules::{self, Outcome};
use neue_core::duel::search::regret::{Decision, Weighed};
use neue_core::duel::search::search_words;
use neue_core::duel::search::turn_search::Root;
use neue_core::duel::state::DuelState;
use neue_core::duel::text::words;
use neue_core::duel::verbs::DuelCatalog;
use neue_core::kotlin;

/// The table a way is said on, as its seat may read it.
pub(super) struct Table<'a> {
    pub s: &'a DuelState,
    pub seat: i32,
    pub catalog: &'a dyn DuelCatalog,
    pub kit: &'a GoldfishKit,
    pub secret: i64,
}

impl Table<'_> {
    /// `SearchWords.root(…)`.
    pub fn root(&self, root: &Root) -> String {
        search_words::root(root, self.s, self.seat, self.catalog, Some(self.kit), self.secret)
    }
}

/// How many ways are said.
const MOST: usize = 12;

/// `SearchWords.decision(…)`: the way chosen, then every way by least regret, with how many worlds valued each.
pub(super) fn decision(d: &Decision, on: &Table<'_>) -> String {
    let worlds = d.worlds.len();
    let mut out = match &d.choice {
        Some(way) => format!("It would: {}.\n", on.root(&way.root)),
        None => "It found no way it could value within its budget.\n".to_string(),
    };
    out += "Every way, least regret first (regret: how much worse than the best, world by world; value: its mean at the \
            turn's end):\n";
    let mut all: Vec<&Weighed> = d.all.iter().collect();
    all.sort_by(|a, b| a.regret.total_cmp(&b.regret));
    #[allow(clippy::cast_precision_loss)] // A search's numbers are small.
    let r = |x: f64| kotlin::double_to_string(kotlin::round_to_long(x * 100.0) as f64 / 100.0);
    for w in all.iter().take(MOST) {
        let (way, regret, value) = (on.root(&w.root), r(w.regret), r(w.mean));
        out += &format!("- {way}: regret {regret}, value {value}, valued in {} of {worlds} worlds\n", w.worlds);
    }
    if all.len() > MOST {
        out += &format!("- and {} more ways\n", all.len() - MOST);
    }
    out += if d.complete {
        "Every world was searched to the turn's end."
    } else {
        "Not every line was searched within the budget: the values are lower bounds where it stopped."
    };
    out
}

/// The duel's log, a line an entry, as `viewer` read it.
pub(super) fn log(g: &DuelGame, viewer: Option<i32>, catalog: &dyn DuelCatalog) -> Result<Vec<String>, Thrown> {
    let book = ScriptBook::empty();
    let mut s = g.state_at(0)?;
    let mut lines = Vec::new();
    for e in g.played() {
        let after = match rules::apply(&s, &e.action, e.seat)? {
            Outcome::Ok(next) => next,
            Outcome::Refused(_) => s.clone(),
        };
        lines.push(format!("{}. {}", e.i, words::say(&s, &after, e, viewer, catalog, &book)?));
        s = after;
    }
    Ok(lines)
}

/// How many of the moves played no longer fit the table (`DuelSetup.fold(…).second.size`).
pub(super) fn struck(g: &DuelGame) -> Result<usize, Thrown> {
    let mut s = g.state_at(0)?;
    let mut struck = 0;
    for e in g.played() {
        match rules::apply(&s, &e.action, e.seat)? {
            Outcome::Ok(next) => s = next,
            Outcome::Refused(_) => struck += 1,
        }
    }
    Ok(struck)
}

/// A line of the log's that changes nothing on the table.
pub(super) fn note(text: &str, seat: i32) -> DuelAction {
    DuelAction::Note(action::Note { text: text.to_string(), seat: Some(seat) })
}
