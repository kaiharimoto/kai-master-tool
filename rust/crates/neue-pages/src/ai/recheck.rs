//! A guide's numbers held to the deck as it is (`AiTuning.kt`: `guideEntries`, `recheckGuide`). Read for Ai, an entry wears what
//! its proof says now; a number worked out on another deck than the builder's is marked stale there and then, and the ones the
//! app can work out alone are asked again out of sight: the same question of the same tool, on the deck as it is. The number
//! found again is checked, and another contradicted. One asks at a time.

use neue_core::ai::chat::ToolUse;
use neue_core::ai::evidence::evidence;
use neue_core::ai::evidence::ledger::{self, Proof, Proven, Status};
use neue_core::ai::evidence::numbers;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::tool_spec;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::world::instruments;

use crate::effects;
use crate::shell::{App, Held};
use crate::tools::{self, Caller, Host};
use crate::work::{Came, Work};
use crate::world::Worlds;

/// The most of a line that says what a check says now.
const LINE: usize = 160;

/// An entry asked again: as it stood, and what each of its proofs that hang on the deck says now.
type Again = (Proven, Vec<String>);

/// What is asked again now, held by the app.
#[derive(Default)]
pub struct Recheck(Option<Job>);

struct Job {
    deck: String,
    /// The deck it is asked of.
    print: String,
    work: Work<Vec<Again>>,
}

impl Held for Recheck {
    fn make(_: &App) -> Self {
        Recheck::default()
    }
}

/// What one proof is asked again.
enum Question {
    /// An instrument, on this thread.
    Study(String, Object),
    /// A tool of the app's, answered by the window.
    Tool(ToolUse),
}

/// Whether the builder holds `deck`.
fn open(app: &App, deck: &str) -> bool {
    app.builder.deck_id.as_deref() == Some(deck)
}

fn print(app: &App) -> String {
    let state = &app.builder;
    ledger::fingerprint(&state.deck, Some(&|id: CardId| state.cards.by_id(id)))
}

fn write(app: &App, deck: &str, all: &[Proven]) -> Result<(), String> {
    tools::write_file(app, &ledger::path(deck), &ledger::write(all).map_err(|why| why.what)?)
}

/// The deck's proofs as they are kept, and as they stand to the deck now.
fn stands(app: &App, deck: &str) -> (Vec<Proven>, Vec<Proven>) {
    let kept = ledger::read(tools::read_file(app, &ledger::path(deck)).as_deref());
    // Before the cards are read an alternate printing is not known for its card, so the deck reads as another: marked then, a
    // number that holds would be stale in its file.
    if !open(app, deck) || kept.is_empty() || app.builder.cards.cards().is_empty() {
        return (kept.clone(), kept);
    }
    // Only what was worked out with written effects is held to them, and they are many files to read.
    let library = kept.iter().any(|p| p.proofs.iter().any(|x| !x.library.is_empty())).then(|| {
        let state = &app.builder;
        let codes: Vec<i32> = state.deck.main.iter().chain(&state.deck.extra).map(|card| card.0).collect();
        effects::trust(app.folder.as_ref(), &state.cards).library(&codes)
    });
    let before = ledger::fingerprint_v1(&app.builder.deck);
    let now = ledger::stale_against(&kept, &print(app), library.as_deref(), &[before]);
    (kept, now)
}

/// The deck's proofs held to the deck now: what is stale marked in their file and asked again.
pub(crate) fn marked(app: &mut App, deck: &str) {
    if !open(app, deck) {
        return;
    }
    let (kept, now) = stands(app, deck);
    if now != kept {
        // One that cannot be written is marked again the next time it is read.
        let _ = write(app, deck, &now);
    }
    if now.iter().any(|p| p.status == Status::Stale) {
        again(app, deck);
    }
}

/// The deck's guide as Ai reads it, each entry wearing what its proof says now. Whoever gives it to Ai has it [`marked`] too.
pub(crate) fn said(app: &App, deck: &str) -> Vec<String> {
    let text = tools::read_file(app, &ai_memory::path(MemoryKind::Guide, Some(deck)));
    let entries = text.map(|text| ai_memory::parse(&text).entries).unwrap_or_default();
    if entries.is_empty() { entries } else { ledger::annotate(&entries, &stands(app, deck).1) }
}

/// `guideEntries(deck)`: both.
pub fn read(app: &mut App, deck: &str) -> Vec<String> {
    let said = said(app, deck);
    if !said.is_empty() {
        marked(app, deck);
    }
    said
}

/// The proofs of `p` that are asked again: none where one cannot be by the app alone, is a number of Ai's code, which only a
/// new run of an admitted package makes stand, or was found to be only put into a sum, which asking again does not mend.
fn asked_again(p: &Proven) -> Option<Vec<&Proof>> {
    let alone = |x: &Proof| x.deck.is_empty() || evidence::RERUNNABLE.contains(&x.tool.as_str());
    let known = p.note == ledger::PUT_INTO_A_SUM;
    let whole = p.status == Status::Stale && !known && p.proofs.iter().all(|x| alone(x) && x.code.is_empty());
    whole.then(|| p.proofs.iter().filter(|x| !x.deck.is_empty()).collect())
}

/// `rerun(proof, deck)`: the question of a proof as it is asked again; none where it cannot be.
fn question(proof: &Proof, deck: &str, id: String) -> Option<Question> {
    let Ok(Element::Object(mut input)) = json::parse(&proof.input) else { return None };
    match proof.tool.as_str() {
        // Odds asked of another deck are that deck's: asked of it again, never of this one.
        "hand_odds" => {
            let another = tool_spec::string(&input, "deck_id").is_some_and(|of| !kotlin::is_blank(of) && of != deck);
            if !another {
                input.put("deck_id", Element::string(deck));
            }
        }
        "world_tool" => {
            let name = tool_spec::string(&input, "name")?.to_string();
            let mut args = input.get("args").and_then(Element::as_object).cloned().unwrap_or_default();
            if args.get("deck").is_none() {
                args.put("deck", Element::string(deck));
            }
            return Some(Question::Study(name, args));
        }
        // Prep's numbers: the same question of the games logged now.
        "expected_winrate" | "matchup_matrix" => {}
        _ => return None,
    }
    let call = ToolUse { id, name: proof.tool.clone(), input, extra: None, extra_from: String::new() };
    Some(Question::Tool(call))
}

/// `recheckGuide(deck)`: the stale numbers of the deck's guide asked again, unless some are being asked already.
pub(crate) fn again(app: &mut App, deck: &str) {
    let no_cards = app.builder.cards.cards().is_empty();
    if no_cards || app.held::<Recheck>().is_some_and(|r| r.0.is_some()) || !open(app, deck) {
        return;
    }
    let all = ledger::read(tools::read_file(app, &ledger::path(deck)).as_deref());
    let mut asks: Vec<(Proven, Vec<Question>)> = Vec::new();
    for (n, p) in all.iter().enumerate() {
        let Some(proofs) = asked_again(p) else { continue };
        let of = |(i, proof): (usize, &&Proof)| question(proof, deck, format!("recheck-{n}-{i}"));
        if let Some(questions) = proofs.iter().enumerate().map(of).collect() {
            asks.push((p.clone(), questions));
        }
    }
    let print = print(app);
    if asks.is_empty() {
        settled(app, deck, &print, &[]);
        return;
    }
    let studies = asks.iter().flat_map(|(_, all)| all).any(|q| matches!(q, Question::Study(..)));
    let world = studies.then(|| app.with(|worlds: &mut Worlds, app| worlds.host_now(app)));
    let calls = app.with(|host: &mut Host, _| host.calls());
    let ask = move |question: Question| match question {
        Question::Study(name, args) => {
            instruments::run(&name, &args, world.as_deref()?).ok().map(|r| r.lines.join("\n"))
        }
        Question::Tool(call) => calls.ask(call, Caller::default).wait().filter(|r| !r.is_error).map(|r| r.content),
    };
    let work = Work::begin("a guide's numbers", app.waker.clone(), move |asked, tell| {
        let mut out = Vec::new();
        for (p, questions) in asks {
            if asked.stopped() {
                return;
            }
            // One that cannot be asked now leaves the entry as it was.
            let said: Option<Vec<String>> = questions.into_iter().map(&ask).collect();
            out.extend(said.map(|said| (p, said)));
        }
        tell.say(out);
    });
    if let Ok(work) = work {
        app.with(|r: &mut Recheck, _| r.0 = Some(Job { deck: deck.to_string(), print, work }));
    }
}

/// The entry once its proofs were asked again of the deck `print` is of.
fn judged(p: &Proven, again: &[String], print: &str, now: i64) -> Proven {
    // What never hung on the deck (the person's words, a sum) is as it was.
    let kept = p.proofs.iter().filter(|x| x.deck.is_empty());
    let (bare, said): (Vec<&Proof>, Vec<&Proof>) = kept.partition(|x| numbers::BARE_TOOLS.contains(&x.tool.as_str()));
    // An older version cut a long sum short, and its answer went with the end of it.
    let answer = |x: &&Proof| match x.tool.as_str() {
        "calculate" if !x.excerpt.contains('=') => String::new(),
        tool => numbers::answer(tool, &x.excerpt).to_string(),
    };
    let excerpts = |of: &[&Proof]| of.iter().map(answer).collect::<Vec<_>>();
    let sources: Vec<String> = again.iter().cloned().chain(excerpts(&said)).collect();
    if numbers::unsourced(&p.entry, &sources, &excerpts(&bare)).is_empty() {
        let mut answers = again.iter();
        let proof = |x: &Proof| {
            if x.deck.is_empty() {
                return x.clone();
            }
            let library = if x.library.is_empty() {
                String::new()
            } else {
                let named = answers.next().map(|said| evidence::library_of(said)).unwrap_or_default();
                if named.is_empty() { x.library.clone() } else { named }
            };
            Proof { deck: print.to_string(), at: now, library, ..x.clone() }
        };
        let proofs = p.proofs.iter().map(proof).collect();
        return Proven { status: Status::Checked, checked_at: now, note: String::new(), proofs, ..p.clone() };
    }
    // Kept before a sum's own numbers were told from its answer: it proved what was only put into it.
    let whole: Vec<String> = bare.iter().map(|x| x.excerpt.clone()).collect();
    if numbers::unsourced(&p.entry, &sources, &whole).is_empty() {
        let note = ledger::PUT_INTO_A_SUM.to_string();
        return Proven { status: Status::Stale, checked_at: now, note, ..p.clone() };
    }
    let line = |said: &String| {
        let line = said.lines().find(|l| !numbers::values(l, false).is_empty()).unwrap_or_default();
        tools::units(line, LINE)
    };
    let says: Vec<String> = again.iter().map(line).collect();
    Proven {
        status: Status::Contradicted,
        checked_at: now,
        note: format!("the check now says: {}", says.join(" / ")),
        ..p.clone()
    }
}

/// What came of it written down: on the proofs as they are now, for whatever was written meanwhile, and only while the deck is
/// the one that was asked about.
fn settled(app: &mut App, deck: &str, of: &str, came: &[Again]) {
    if open(app, deck) && print(app) == of {
        let kept = ledger::read(tools::read_file(app, &ledger::path(deck)).as_deref());
        let now = crate::library::now();
        let one = |p: &Proven| {
            let said = came.iter().find(|(was, _)| was == p);
            said.map_or_else(|| p.clone(), |(_, said)| judged(p, said, of, now))
        };
        let next: Vec<Proven> = kept.iter().map(one).collect();
        // Ai's code turned off as a proof makes stale what it vouched for.
        let held = if app.settings().ai.code_proofs { next } else { evidence::code_off(&next) };
        if held != kept {
            // One that cannot be written is stale still, and asked again the next time it is read.
            let _ = write(app, deck, &held);
        }
    }
    // A package out of use, its numbers. A list that does not read says nothing of what is.
    let _ = tools::helpers::restale(app, deck);
}

/// What was asked again, once it is answered. Whether any was written down.
pub(crate) fn hear(app: &mut App) -> bool {
    if crate::GUESTS_ALONE || app.held::<Recheck>().is_none_or(|r| r.0.is_none()) {
        return false;
    }
    let came = app.with(|r: &mut Recheck, _| r.0.as_ref().and_then(|job| job.work.next()));
    let Some(came) = came else { return false };
    let Some(job) = app.with(|r: &mut Recheck, _| r.0.take()) else { return false };
    if let Came::Found(found) = came {
        settled(app, &job.deck, &job.print, &found);
        return true;
    }
    false
}

/// Whether a guide's numbers are being asked again.
pub fn under_way(app: &App) -> bool {
    app.held::<Recheck>().is_some_and(|r| r.0.is_some())
}
