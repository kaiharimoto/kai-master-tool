//! What is held to a deck's rules: whatever Ai writes, as one shape, whichever door it comes in by.

use crate::ai::distinct;
use crate::ai::playbook::line_read;
use crate::ai::playbook::matchup_words;
use crate::ai::playbook::playbook::{Going, Kind, Play, Step};
use crate::ai::rules::ygo_org;
use crate::ai::web::untrusted;
use crate::kotlin;
use crate::kotlinx_class;
use crate::siding::deck_siding::Turn;

use super::forms;

/// The tool that looks a ruling up.
pub const RULINGS: &str = "rulings";
/// What its answer says before the card's name where Konami's own documents were read.
pub const KONAMI: &str = "Official rulings (Konami's OCG FAQ and Q&A) for ";
/// And where Yugipedia's page has rulings on it.
pub const YUGIPEDIA: &str = "Yugipedia's rulings for ";

/// Going first, as a rule and a claim say it. Nothing is said of either.
pub const FIRST: &str = "first";
/// Going second.
pub const SECOND: &str = "second";

kotlinx_class! {
    /// A siding plan in it.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Move {
        /// [`FIRST`], [`SECOND`] or nothing.
        "going" => pub going: String = String::new(),
        /// The cards that go out, by name.
        "out" => pub out: Vec<String> = Vec::new(),
        /// The cards that come in.
        "in" => pub into: Vec<String> = Vec::new(),
    }
}

kotlinx_class! {
    /// Something Ai wrote, or the person said.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Claim {
        /// Its words, a field or a paragraph each.
        "texts" => pub texts: Vec<String> = Vec::new(),
        /// What it is called, one of its words: a name, and no claim of a card it does not name.
        "title" => pub title: String = String::new(),
        /// The cards it says it is about.
        "cards" => pub cards: Vec<String> = Vec::new(),
        /// The deck across, by name.
        "against" => pub against: String = String::new(),
        /// The same by its id in the library.
        "againstId" => pub against_id: String = String::new(),
        /// The turn all of it is for.
        "going" => pub going: String = String::new(),
        /// Its siding plans.
        "plans" => pub plans: Vec<Move> = Vec::new(),
        /// What it names as its sources.
        "sources" => pub sources: Vec<String> = Vec::new(),
        /// The cards of it that a ruling was looked up on, and found: said by the app, never by the one who wrote it.
        "rulings" => pub ruled: Vec<String> = Vec::new(),
        /// What a run of the engine proved of it: each step's card and the one thing done with it, in the app's own words where the step
        /// says more, and the board where it is cards and places alone. All else it says is only told.
        "ran" => pub ran: Vec<String> = Vec::new(),
        /// Whether it says what an opponent plays.
        "theirs" => pub theirs: bool = false,
    }
}

impl Claim {
    /// What of it a run proves, by itself: no plan, for a run sides nothing, and no source, for it needs none.
    #[must_use]
    pub fn proved(&self) -> Self {
        Self { texts: self.ran.clone(), plans: Vec::new(), sources: Vec::new(), ..self.clone() }
    }
}

/// What the deck's rules say of something written: a sentence a rule that refuses it.
pub type Ruled<'a> = &'a dyn Fn(&Claim) -> Vec<String>;

/// How a turn is written here.
#[must_use]
pub fn turn(turn: Option<Turn>) -> &'static str {
    match turn {
        Some(Turn::First) => FIRST,
        Some(Turn::Second) => SECOND,
        None => "",
    }
}

/// Which of `cards` a ruling was looked up on, and found: by what the app's own tool answered, never by what is written of it. A page with
/// nothing on it is no ruling, and one on another card is none on this. `sources`: each tool with what it said.
#[must_use]
pub fn looked_up<'a>(sources: impl Iterator<Item = (&'a str, &'a str)>, cards: &[String]) -> Vec<String> {
    let found: Vec<String> =
        sources.filter(|(tool, _)| *tool == RULINGS).flat_map(|(_, said)| found_on(said)).collect();
    cards.iter().filter(|card| found.iter().any(|of| forms::same_name(of, card))).cloned().collect()
}

/// The cards an answer of the rulings' tool holds something on: by the lines the app wrote round what it read.
fn found_on(said: &str) -> Vec<String> {
    let name = |rest: &str| rest.strip_prefix('\u{201c}')?.split('\u{201d}').next().map(String::from);
    let (mut out, mut inside, mut konami, mut counted) = (Vec::new(), false, None, false);
    for line in kotlin::lines(said) {
        if line == format!("</{}>", untrusted::TAG) {
            inside = false;
        } else if line.starts_with(&format!("<{} ", untrusted::TAG)) {
            inside = true;
        } else if !inside {
            konami = line.strip_prefix(KONAMI).and_then(name).or(konami);
            out.extend(line.strip_prefix(YUGIPEDIA).and_then(name));
        } else if line.starts_with("FAQ notes") && line != ygo_org::NO_NOTES {
            out.extend(konami.clone());
        } else if let Some((of, many)) =
            (!counted).then_some(line).and_then(|line| line.strip_prefix("Q&A")?.rsplit_once(": "))
        {
            // The first such line is the app's own: a question's words follow it.
            counted = true;
            // Of two cards asked together, the questions are those both are in.
            if many.split(' ').next().and_then(|n| n.parse::<i32>().ok()).is_some_and(|n| n > 0) {
                out.extend(konami.clone().into_iter().chain(of.strip_prefix(" shared with ").and_then(name)));
            }
        }
    }
    out
}

/// An entry of the playbook, or one about to be. `ruled`: its cards that the app saw a ruling found on.
#[must_use]
pub fn of_play(p: &Play, ruled: &[String]) -> Claim {
    of_run(p, ruled, p.checked())
}

/// The same where the caller says whether a run stands behind it: a draft's own run is no check on the entry yet.
#[must_use]
pub fn of_run(p: &Play, ruled: &[String], ran: bool) -> Claim {
    let some = |all: Vec<String>| all.into_iter().filter(|t| !kotlin::is_blank(t)).collect::<Vec<_>>();
    // What a run proves is what it read of a line and played: each step's card with the one verb its words name, and the board where it is
    // cards and places alone. A step that says more is put in the app's words; the rest of it is the writer's telling, as a decision is.
    let named: Vec<Vec<String>> = p.all_cards().iter().map(|c| forms::plain(c)).collect();
    let moves: Vec<String> = p.steps.iter().map(|s| format!("{}: {}", s.card, s.action)).collect();
    let played = |(s, whole): (&Step, &String)| {
        let verb = line_read::verb(&s.action)?;
        let bare = forms::says_only(&forms::plain(&s.action), &[forms::plain(&s.card)], forms::words_of(verb));
        Some(if bare { whole.clone() } else { format!("{}: {}", s.card, verb.words()) })
    };
    let mut proved: Vec<String> = p.steps.iter().zip(&moves).filter_map(played).collect();
    if p.kind == Kind::Line && forms::says_only(&forms::plain(&p.end_board), &named, forms::BOARD) {
        proved.extend(some(vec![p.end_board.clone()]));
    }
    let told = p.steps.iter().map(|s| &s.result).chain([&p.body, &p.why, &p.situation, &p.choice]);
    let told = some(told.chain(&p.through).chain(&p.weak_to).cloned().collect());
    let shown = some([moves, vec![p.end_board.clone()]].concat());
    // A run is source enough for what it proves, with nothing but its name beside it.
    let sourced = !ran || !told.is_empty() || !shown.iter().all(|t| proved.contains(t));
    let texts: Vec<String> = some([vec![p.title.clone()], told, shown].concat());
    let plans = if p.kind == Kind::Matchup { matchup_words::plans(&texts.join("\n")) } else { Vec::new() };
    let going = match p.going {
        Going::First => FIRST,
        Going::Second => SECOND,
        Going::Either => "",
    };
    let plan = |w: &matchup_words::Written| Move {
        going: if w.turn.is_some() { turn(w.turn) } else { going }.to_string(),
        out: w.out.clone(),
        into: w.into.clone(),
    };
    Claim {
        plans: plans.iter().map(plan).collect(),
        texts,
        title: p.title.clone(),
        cards: p.all_cards(),
        against: p.against.clone(),
        against_id: p.against_id.clone(),
        going: going.to_string(),
        sources: p.sources.iter().filter(|_| sourced).map(|s| s.ref_.clone()).collect(),
        ruled: ruled.to_vec(),
        ran: if ran { proved } else { Vec::new() },
        theirs: matchup_words::about_them(p),
    }
}

/// A siding plan, with the reason written beside it.
#[must_use]
pub fn of_plan((against_id, against): (&str, &str), plan: Move, why: &str) -> Claim {
    Claim {
        texts: Some(why).filter(|w| !kotlin::is_blank(w)).map(String::from).into_iter().collect(),
        cards: distinct(plan.out.iter().chain(&plan.into).cloned()),
        against: against.to_string(),
        against_id: against_id.to_string(),
        going: plan.going.clone(),
        plans: vec![plan],
        ..Claim::default()
    }
}

/// What the person said, without what they asked: "do we side out this card?" tells nobody to. Nothing, where they complain: an order in
/// the same breath may be the one they complain of.
#[must_use]
pub fn of_speech(text: &str) -> Claim {
    if forms::complains(text) {
        return Claim::default();
    }
    let mut told = String::new();
    for part in text.split_inclusive(['.', ';', '!', '?', '\n']) {
        if !part.ends_with('?') {
            told.push_str(part);
        }
    }
    of_words(Some(told).filter(|t| !kotlin::is_blank(t)).into_iter().collect(), Vec::new())
}

/// Words alone: a paragraph of a guide.
#[must_use]
pub fn of_words(texts: Vec<String>, cards: Vec<String>) -> Claim {
    Claim { texts, cards, ..Claim::default() }
}
