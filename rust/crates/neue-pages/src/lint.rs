//! A deck's rules for what Ai writes (`neue_core::ai::lint`, IMPROVEMENTS 132) as the app holds them: read, asked of whatever comes in
//! by a door of Ai's, and what they refused kept with them. `<data>/ai/rules/<deck>.json`, and `every-deck.json` for those of all.
//!
//! A door asks them last, of what every other check lets through: so what a rule refuses, it alone refused.

pub(crate) mod by_hand;
pub(crate) mod drafted;

use neue_core::ai::web::one_line;
use std::cell::{Cell, RefCell};

use neue_core::ai::brain::brain_items;
use neue_core::ai::brain::sleep::sleep;
use neue_core::ai::chat::ChatTurn;
use neue_core::ai::lint::claim::{self, Claim, Move};
use neue_core::ai::lint::forms;
use neue_core::ai::lint::rule::{self, EVERY, Rules};
use neue_core::ai::lint::standing::{self, Held, Judged, Kept};
use neue_core::ai::playbook::playbook::{Kind, Play};
use neue_core::ai::seminar::{seminar, seminar_codec};
use neue_core::json::{Element, Object, to_text};
use neue_core::kotlinx::{self, Config};
use neue_core::model::card::CardId;
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding::{SidePlan, Turn};
use neue_core::sync::sha256;

use crate::library::now;
use crate::shell::App;
use crate::tools::Caller;
use crate::tools::files;
use crate::tools::learn;

/// What Ai is told when the file does not read: nothing is written past rules nobody can ask.
const UNREADABLE: &str = "This deck\u{2019}s rules could not be read, so nothing of Ai\u{2019}s is written until they can: the file is left as it is. Tell the person.";
/// The tools whose writes are held to the rules, and so are kept with where they come from.
pub(crate) const DOORS: [&str; 4] = ["set_siding_plan", "playbook_write", "memory", "reader_guide"];
/// How many calls refused on this device are known for its own.
const HERE: usize = 2_000;
/// How many rules whoever writes for a deck is told of.
const TOLD: usize = 30;

thread_local! {
    /// How often a file that rules are, or are held to, was written in this window.
    static WRITTEN: Cell<u64> = const { Cell::new(0) };
}

/// A file of Ai's is written at `path`: what was read of the rules before is out of date where it is one of theirs.
pub(crate) fn wrote(path: &str) {
    if path.starts_with(rule::FOLDER) || path.starts_with("playbooks/") {
        WRITTEN.with(|n| n.set(n.get() + 1));
    }
}

/// How often one was written: what is read at one count holds until the next.
pub(crate) fn written() -> u64 {
    WRITTEN.with(Cell::get)
}

/// A deck's rules and what they are held to, as they are now.
#[derive(Debug)]
pub(crate) struct Deck {
    id: String,
    own: Rules,
    every: Rules,
    /// Both as they were read.
    was: [Rules; 2],
    held: Held,
    /// What they said of each claim asked: of those of every deck, or of its own.
    said: RefCell<Vec<(bool, Claim, Judged)>>,
}

/// The rules of `deck`, with what they are held to.
///
/// # Errors
///
/// The file is there and does not read: in words for Ai.
pub(crate) fn of(app: &App, deck: &str) -> Result<Deck, String> {
    let read = |of: &str| files::known_as(app, &rule::path(of), rule::read).map_err(|_| UNREADABLE.to_string());
    let (own, every) = (read(deck)?, read(EVERY)?);
    let was = [own.clone(), every.clone()];
    let mut all = Deck { id: deck.into(), own, every, was, held: Held::default(), said: RefCell::default() };
    // Most decks have none, and nothing more is read then.
    if all.some() {
        all.held = held(app, deck);
    }
    Ok(all)
}

/// What no rule may refuse: what a run proves on the deck as it is, and what the person said themselves, in the playbook and in
/// their seminars.
fn held(app: &App, deck: &str) -> Held {
    let entries = learn::view(app, deck).map(|book| book.entries).unwrap_or_default();
    let kept = |p: &Play| Kept {
        name: format!("{}, {}", p.id, p.title),
        claim: claim::of_play(p, &if p.kind == Kind::Ruling { p.all_cards() } else { Vec::new() }),
        place: format!("playbook:{}", p.id),
        when: p.updated_at,
        spoken: false,
    };
    let mut said: Vec<Kept> =
        entries.iter().filter(|p| brain_items::source_of(p) == brain_items::PERSON).map(kept).collect();
    let folder = seminar::dir(deck);
    for name in files::names(app, &folder) {
        let text = files::read(app, &format!("{folder}/{name}"));
        let Some(s) = seminar_codec::read(text.as_deref()) else { continue };
        said.extend(s.speech.iter().map(|part| Kept {
            name: format!(
                "your seminar {}: \u{201c}{}\u{201d}",
                one_line::joined(&s.deck_name),
                crate::tools::units(&part.text, 80)
            ),
            claim: claim::of_speech(&part.text),
            place: String::new(),
            when: s.started_at.saturating_add(part.from),
            spoken: true,
        }));
    }
    Held { proved: entries.iter().filter(|p| p.checked()).map(kept).collect(), said }
}

/// Everything the person said in `turns`, each with when.
pub(crate) fn said_in(turns: &[ChatTurn]) -> Vec<(i64, String)> {
    turns.iter().flat_map(|turn| turn.person_words().into_iter().map(|words| (turn.at, words))).collect()
}

impl Deck {
    /// Of no deck: what only reads asks no rule.
    pub(crate) fn none() -> Self {
        let was = [Rules::default(), Rules::default()];
        let [own, every] = was.clone();
        Self { id: String::new(), own, every, was, held: Held::default(), said: RefCell::default() }
    }

    /// Whether the deck, or every deck, has a rule at all.
    fn some(&self) -> bool {
        !(self.own.rules.is_empty() && self.every.rules.is_empty())
    }

    /// What the person said in the conversation that now writes ([`said_in`]): a rule they have plainly told against since they made it
    /// stops first, and they are told of it.
    pub(crate) fn hears(&mut self, app: &mut App, said: &[(i64, String)]) {
        if !self.some() {
            return;
        }
        let mut stopped = Vec::new();
        for (at, words) in said {
            for rules in [&mut self.own, &mut self.every] {
                for id in standing::heard(rules, words, &app.builder.cards, *at) {
                    stopped.extend(rules.rule(&id).map(|r| forms::sentence(&r.says)));
                }
            }
        }
        // Written at once, whatever becomes of the call: a stop that is not kept is not told either.
        if self.keep(app, "", "").is_ok() {
            for rule in stopped {
                app.note(format!("Stopped, since you told {} to do it: {rule}", app.assistant()));
            }
        }
    }

    /// What refuses `claim`, a sentence a rule. What was said is written by [`Deck::keep`].
    pub(crate) fn asks(&self, app: &App, claim: &Claim) -> Vec<String> {
        let mut words = Vec::new();
        for (every, rules) in [(false, &self.own), (true, &self.every)] {
            let judged = standing::judge(rules, &self.held, &app.builder.cards, claim);
            words.extend(judged.refused.iter().map(|(_, why)| why.clone()));
            if judged != Judged::default() {
                self.said.borrow_mut().push((every, claim.clone(), judged));
            }
        }
        words
    }

    /// Whether nothing refuses `claim`: asked of what is not written, so it counts for no rule.
    pub(crate) fn lets(&self, app: &App, claim: &Claim) -> bool {
        let refuses = |rules| !standing::judge(rules, &self.held, &app.builder.cards, claim).refused.is_empty();
        ![&self.own, &self.every].into_iter().any(refuses)
    }

    /// What was asked since written with the rules: what they refused and would have, at `place` and as `came`, to be put through the
    /// other checks again one day; and a rule something proved outweighs is stopped by it.
    ///
    /// # Errors
    ///
    /// They could not be written.
    pub(crate) fn keep(&mut self, app: &App, place: &str, came: &str) -> Result<(), String> {
        let said = self.said.take();
        // What this device refused is known for its own: what another says of who wrote a thing is that device's word.
        if !came.is_empty() && said.iter().any(|(_, _, judged)| !judged.refused.is_empty()) {
            let _ = refused_here(app, &self.id, came);
        }
        for (every, claim, judged) in said {
            let rules = if every { &mut self.every } else { &mut self.own };
            let refused = judged.refused.iter().map(|(id, _)| (id, false));
            for (id, watches) in refused.chain(judged.watched.iter().map(|id| (id, true))) {
                if let Some(mut rule) = rules.rule(id).cloned() {
                    rule.refuse(watches, place, came, true, now());
                    rules.put(id, rule);
                }
            }
            if !judged.outdone.is_empty() {
                let why = ("a run of the app proves what it refused", true);
                standing::right(rules, &claim, why, &app.builder.cards, now());
            }
        }
        for (id, rules, was) in [(self.id.as_str(), &self.own, 0), (EVERY, &self.every, 1)] {
            if self.was[was] != *rules {
                files::write(app, &rule::path(id), &rule::write(rules).map_err(|why| why.what)?)?;
                self.was[was] = rules.clone();
            }
        }
        Ok(())
    }

    /// That Ai saved `plan` at `place`.
    pub(crate) fn saved(&mut self, app: &App, place: &str, plan: &Move) {
        self.own.wrote(place, plan, now());
        let _ = self.keep(app, "", "");
    }

    /// Whether the plan that stands at `place` is as Ai saved it.
    pub(crate) fn is_ais(&self, place: &str, plan: &Move) -> bool {
        self.own.is_ais(place, plan)
    }

    /// The rules as whoever writes for the deck is told them.
    pub(crate) fn brief(&self, app: &App) -> String {
        let of = |rules: &Rules| standing::brief(rules, &self.held, &app.builder.cards, TOLD);
        [of(&self.own), of(&self.every)].into_iter().filter(|b| !b.is_empty()).collect::<Vec<_>>().join("\n")
    }
}

/// A plan's moves by its cards' names.
pub(crate) fn moves_of(cards: &CardIndex, turn: Turn, plan: &SidePlan) -> Move {
    let each = |ids: &[CardId]| ids.iter().filter_map(|id| cards.by_id(*id)).map(|c| c.name.clone()).collect();
    Move { going: claim::turn(Some(turn)).into(), out: each(&plan.out), into: each(&plan.into) }
}

/// Where a plan stands: its matchup and its turn.
pub(crate) fn plan_at(matchup: &str, turn: Turn) -> String {
    format!("{matchup}:{}", claim::turn(Some(turn)))
}

/// Whether it is the conversation on the panel that asks, and nobody in its name.
pub(crate) fn in_conversation(caller: &Caller) -> bool {
    caller.agent.is_none() && caller.study.is_none() && caller.read_back.is_none()
}

/// Where the calls refused on this device are known by their prints: a file of this device's own, which no sync brings.
fn here(deck: &str) -> String {
    format!("{}/refused-here.json", sleep::dir(deck))
}

fn refused_here(app: &App, deck: &str, came: &str) -> Result<(), String> {
    let mut all = files::known_as(app, &here(deck), read_here)?;
    let print = print_here(came);
    if !all.contains(&print) {
        all.push(print);
        let over = all.len().saturating_sub(HERE);
        all.drain(..over);
        files::write(app, &here(deck), &kotlinx::encode(&all, &Config::DEFAULT).map_err(|why| why.what)?)?;
    }
    Ok(())
}

fn read_here(text: Option<&str>) -> Option<Vec<String>> {
    text.map_or_else(|| Some(Vec::new()), |text| kotlinx::decode(text, &Config::DEFAULT).ok())
}

fn print_here(came: &str) -> String {
    sha256::hex_text(came).chars().take(24).collect()
}

/// The prints of what was refused on this device for `deck`; none where they do not read.
fn all_here(app: &App, deck: &str) -> Vec<String> {
    files::known_as(app, &here(deck), read_here).unwrap_or_default()
}

/// Who a call came from, for the person.
fn whose(caller: &Caller) -> &'static str {
    match caller {
        Caller { study: Some(_), .. } => "A course study",
        Caller { agent: Some(_), .. } => "An agent of a swarm",
        Caller { operator, .. } if operator.is_some() => "Claude at your desk",
        Caller { read_back: Some(_), .. } => "Ai, reading back a chat that was over",
        Caller { within, .. } if within.in_crew => "Ai, with a swarm of its own",
        _ => "Ai, in a chat with you",
    }
}

/// A call of a tool on `deck` as it is kept with the rule that refused it, with who made it and what they had read outside the app, and
/// whether it may come back with no press of the person's on it: only where `caller` is the conversation on the panel, had read nothing
/// from outside, and runs no crew whose writes wait for a Keep.
pub(crate) fn call(caller: &Caller, deck: &str, tool: &str, input: &Object) -> String {
    let within = caller.within;
    let own = in_conversation(caller) && !within.read_outside && !within.in_crew;
    let mut out = Object::default();
    out.put("tool", Element::string(tool));
    out.put("deck", Element::string(deck));
    out.put("byItself", Element::literal(own.to_string()));
    out.put("by", Element::string(whose(caller)));
    if !caller.outside.is_empty() {
        out.put("outside", Element::Array(caller.outside.iter().map(|of| Element::string(of.as_str())).collect()));
    }
    out.put("input", Element::Object(input.clone()));
    to_text(&Element::Object(out))
}

/// What the rules of `deck` say of a draft's entries, by their ids: for Heavy Swarm's gates, which ask from a thread of their own. None
/// where the rules do not read: the draft waits.
pub fn of_draft(app: &App, deck: &str, entries: &[(String, Claim)]) -> Option<Vec<(String, Vec<String>)>> {
    let rules = of(app, deck).ok()?;
    Some(entries.iter().map(|(id, claim)| (id.clone(), rules.asks(app, claim))).collect())
}

/// Of a draft that was judged with [`of_draft`] and is settled: what they refused and would have, kept with them, each by where
/// it would stand. `came` names the draft, which stays where drafts are.
pub fn draft_settled(app: &App, deck: &str, entries: &[(String, Claim)], came: &str) {
    let Ok(mut rules) = of(app, deck) else { return };
    for (place, claim) in entries {
        rules.asks(app, claim);
        // Not written, it is counted no more than once too few: the draft itself is settled all the same.
        let _ = rules.keep(app, place, came);
    }
}

/// The person kept what the deck's rules refused: each that does stops at once.
pub fn person_kept(app: &App, deck: &str, entries: &[(String, Claim)]) {
    let Ok(mut rules) = of(app, deck) else { return };
    for (_, claim) in entries {
        for list in [&mut rules.own, &mut rules.every] {
            standing::right(list, claim, ("you kept what it refused", false), &app.builder.cards, now());
        }
    }
    let _ = rules.keep(app, "", "");
}

/// The rules of `deck` as a unit is told them before it writes; nothing where there are none.
#[must_use]
pub fn told(app: &App, deck: &str) -> String {
    of(app, deck).map(|rules| rules.brief(app)).unwrap_or_default()
}
