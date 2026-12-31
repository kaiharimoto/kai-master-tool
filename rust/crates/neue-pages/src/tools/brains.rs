//! A deck's brain read, checked by running it, and what the app finds in the person's own games (`AiBrainTools`).

use neue_core::ai::web::one_line;
use std::collections::HashMap;

use neue_core::ai::brain::brain_checks::BrainCheck;
use neue_core::ai::brain::brain_items::{self, BrainItem, BrainState, Of};
use neue_core::ai::brain::insight::{hypotheses, miners};
use neue_core::ai::brain::{brain_checks, brain_measure, brain_series, matchup_check};
use neue_core::ai::exam::author_exam;
use neue_core::ai::playbook::line_check;
use neue_core::ai::playbook::playbook::{Kind, Play};
use neue_core::ai::report::session_report;
use neue_core::ai::swarm::rate::counted::{Counted, Decided, Game, Opening};
use neue_core::ai::{brain_tools, tool_spec};
use neue_core::duel::coach::review::Judged;
use neue_core::duel::coach::{misplay_rate, win_chance};
use neue_core::duel::effects::fx_library;
use neue_core::duel::effects::goldfish::goldfish_result::{self, GoldfishDoc, HandEnd};
use neue_core::duel::log::SeatSetup;
use neue_core::duel::mapper::mapper_files;
use neue_core::duel::mapper::starter_table::Row;
use neue_core::duel::provenance::Provenance;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::model::card::CardId;

use neue_core::prep::prep_model::{LOSS, WIN};
use neue_core::shootout::bench::{shootout_patterns, shootout_results, shootout_words};
use neue_core::stored::generated::TestGame;

use super::measure::{Bench, Measured, record, replays};
use super::{Answer, Desk, Group, Reply, brain, files, learn, predict};
use crate::effects;
use crate::library::{fixed, now};
use crate::pages::duel::reviews::{field_of, version_in_use};
use crate::pages::duel::store::Store;
use crate::prep::Prep;
use crate::shell::App;
use crate::shootout::Shootouts;
use crate::webs::Webs;

/// The brain's tools.
pub(super) struct Brains;

type Said = Result<Answer, String>;

/// `AiBrainTools.PAGE`.
const PAGE: usize = 30;

impl Group for Brains {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        if !brain_tools::names().iter().any(|tool| tool == name) {
            return None;
        }
        let insights = desk.prefs().brain_insights;
        let app = &mut *desk.app;
        let named = tool_spec::string(i, "deck_id").filter(|id| !kotlin::is_blank(id) && *id != "open");
        let Some(id) = named.map(String::from).or_else(|| app.builder.deck_id.clone()) else {
            let why = "The builder's deck is not saved yet: a brain belongs to a saved deck.";
            return Some(Answer::fail(why).into());
        };
        let id = id.as_str();
        let Some(items) = brain::read(app, id).map(|read| read.items(app)) else {
            let why = "The deck's playbook could not be read; nothing is shown rather than half of it.";
            return Some(Answer::fail(why).into());
        };
        Some(match name {
            "brain_state" => state(id, &items).into(),
            "brain_search" => search(&items, i).into(),
            "brain_check" => check(app, id, &tool_spec::strings(i, "ids")),
            "brain_measure" => measured(app, id).into(),
            "brain_read" => read(&items, &tool_spec::strings(i, "ids")).into(),
            _ if !insights => {
                Answer::fail("The brain's insights are off: the person turns them on in Settings \u{203a} Assistant \u{203a} Studies & memory \u{203a} The brain's insights.").into()
            }
            _ => looked_into(app, name, id, &items, i).into(),
        })
    }
}

fn state(deck: &str, items: &[BrainItem]) -> Answer {
    let counts = brain_items::count(items);
    let mut lines = vec![format!("Deck {deck}: {} entries.", counts.total())];
    for layer in [brain_items::PLAYBOOK, brain_items::GUIDE] {
        let by = counts.by_layer.iter().find(|(l, _)| *l == layer).map(|(_, by)| by.as_slice()).unwrap_or_default();
        let of = |state: BrainState| by.iter().find(|(s, n)| *s == state && *n > 0);
        let each = BrainState::ENTRIES.into_iter().filter_map(of).map(|(s, n)| format!("{n} {}", s.word()));
        let each = each.collect::<Vec<_>>().join(", ");
        lines.push(format!("{layer}: {}", if by.is_empty() { "none" } else { &each }));
    }
    lines.push(
        "Only checked is proven. brain_search state 'said' lists what still needs a run; 'uncheckable' what needs cards \
         written."
            .into(),
    );
    let did = format!("Brain: {} of {} checked", counts.of(BrainState::Checked), counts.total());
    Answer::ok(lines.join("\n"), did)
}

fn search(items: &[BrainItem], i: &Object) -> Answer {
    let state = tool_spec::string(i, "state").and_then(|w| BrainState::ENTRIES.into_iter().find(|s| s.word() == w));
    let of = Of { layer: tool_spec::string(i, "layer"), state, card: tool_spec::string(i, "card") };
    let found = brain_items::search(items, tool_spec::string(i, "query").unwrap_or_default(), of);
    let from = usize::try_from(tool_spec::int(i, "from").unwrap_or(1).saturating_sub(1)).unwrap_or(0);
    let page: Vec<String> = found.iter().skip(from).take(PAGE).map(line).collect();
    if page.is_empty() {
        return Answer::ok("No entries match.", "No entries match");
    }
    let end = from + page.len();
    let more = if end < found.len() { format!("\n(More: from {}.)", end + 1) } else { String::new() };
    let head = format!("Matches {}\u{2013}{end} of {}:", from + 1, found.len());
    Answer::ok(format!("{head}\n{}{more}", page.join("\n")), format!("Found {} entries", found.len()))
}

fn read(items: &[BrainItem], ids: &[String]) -> Answer {
    let ids = &ids[..ids.len().min(20)];
    let one = |id: &String| {
        // Of two entries of one id the last is read, as in a map.
        let item = items.iter().rfind(|item| item.id == kotlin::trim(id));
        item.map_or_else(|| format!("{id}: no such entry"), whole)
    };
    let got = ids.iter().map(one).collect::<Vec<_>>().join("\n\n");
    Answer::ok(got, format!("Read {} entries", ids.len()))
}

fn line(it: &BrainItem) -> String {
    let some = |text: &str, said: String| if kotlin::is_blank(text) { String::new() } else { said };
    let why = some(&it.why, format!(" ({})", it.why));
    let source = some(it.source, format!(" \u{b7} {}'s word", it.source));
    format!("{} \u{b7} {} {} \u{b7} {}{why}{source} \u{b7} {}", it.id, it.layer, it.kind, it.state.word(), it.title)
}

fn whole(it: &BrainItem) -> String {
    let cards = if it.cards.is_empty() { String::new() } else { format!("\nCards: {}", it.cards.join(", ")) };
    line(it) + &cards
}

/// `brainMeasure(deck)`: the exam and its control, the predictions by brain, the last report, and Ai against itself without it.
fn measured(app: &mut App, deck: &str) -> Said {
    let runs = author_exam::read(files::read(app, &author_exam::path(deck)).as_deref());
    let reports = session_report::read(files::read(app, &session_report::path(deck)).as_deref());
    // Of several as new, the first.
    let newest = reports.iter().rev().max_by_key(|r| r.at);
    let predictions = predict::all(app)?;
    let series = brain_series::read(&predict::results(app), deck, None);
    let r = brain_measure::read(&runs, &predictions, newest, Some(&series));
    Ok(Answer::ok(r.lines().join("\n"), "Measured the brain"))
}

// ---- checked by running it ---------------------------------------------------------------------------------------------

/// `brain_check`: what each entry is found to be, kept in the brain's own records; a line's own verifying run first, which alone
/// marks it verified.
fn check(app: &mut App, deck: &str, ids: &[String]) -> Reply {
    let mut asked: Vec<String> = Vec::new();
    for id in ids.iter().map(|id| kotlin::trim(id)) {
        let id = id.strip_prefix("p:").unwrap_or(id);
        if !id.is_empty() && !asked.iter().any(|had| had == id) {
            asked.push(id.to_string());
        }
    }
    let no = |why: String| Reply::Done(Answer::fail(why));
    if asked.is_empty() {
        return no("Name the entries to check (ids from brain_search, p:\u{2026}).".into());
    }
    if asked.len() > usize::try_from(line_check::MOST).unwrap_or(0) {
        return no(format!("At most {} entries a call.", line_check::MOST));
    }
    if app.builder.cards.cards().is_empty() {
        return no(learn::NO_CARDS.into());
    }
    let ies = if asked.len() == 1 { "y" } else { "ies" };
    let did = format!("Checked {} entr{ies} by running them", asked.len());
    let Some(book) = files::playbook(app, deck) else {
        return Answer::ok("The deck's playbook could not be read.", did).into();
    };
    // What a run can measure: all but a principle.
    let entries: Vec<Play> =
        asked.iter().filter_map(|id| book.entry(id)).filter(|p| p.kind != Kind::Principle).cloned().collect();
    let not = "not a line, a decision, a matchup, a card or a ruling \u{2014} those are what this version checks.";
    let said: Vec<String> =
        asked.iter().filter(|id| entries.iter().all(|p| p.id != **id)).map(|id| format!("{id}: {not}")).collect();
    let (lines, others): (Vec<Play>, Vec<Play>) = entries.into_iter().partition(|p| p.kind == Kind::Line);
    let bench = match bench(app, deck) {
        Ok(bench) => bench,
        Err(why) => return Reply::Threw(why),
    };
    let verifying = if lines.is_empty() {
        None
    } else {
        match learn::lines(app, deck, lines.iter().map(|p| p.id.clone()).collect(), None) {
            Ok(ready) => Some(ready),
            Err(why) => return Reply::Threw(why),
        }
    };
    let matchups: Vec<Play> = others.iter().filter(|p| p.kind == Kind::Matchup).cloned().collect();
    let pool = app.builder.cards.clone();
    let run = move |stop: &crate::work::Asked| {
        let kit = effects::kit(bench.root.as_ref(), &pool);
        let first = bench.measure(&others, &kit, &pool, stop)?;
        let followed = verifying.map(|ready| {
            ready.map(|lines| (lines.deck.fingerprint.clone(), learn::follow(lines, (&kit, &pool), stop)))
        });
        Ok::<_, String>((first, followed, bench.measure(&lines, &kit, &pool, stop)?))
    };
    let deck = deck.to_string();
    learn::away(app, "a brain checked", run, move |app, ran| {
        let (first, followed, then) = match ran {
            Ok(ran) => ran,
            Err(thrown) => return Reply::Threw(thrown),
        };
        kept(app, &deck, said, &matchups, first, followed, then).map(|said| Answer::ok(said, did)).into()
    })
}

/// A verifying run as it came back: the deck's print it ran on and what came of it; or why it could not run.
type Verified = Result<(String, learn::Followed), String>;

/// What was found said in its order, and kept: the lines' checks in the playbook, the rest in the brain's own records.
fn kept(
    app: &mut App,
    deck: &str,
    mut said: Vec<String>,
    matchups: &[Play],
    first: [Measured; 2],
    followed: Option<Verified>,
    then: [Measured; 2],
) -> Result<String, String> {
    let [mut found, run] = first;
    if !matchups.is_empty() {
        found.add(by_games(app, deck, matchups));
    }
    found.add(run);
    said.append(&mut found.said);
    if let Some(followed) = followed {
        said.push(match followed {
            Ok((print, ran)) => learn::proved(app, deck, &print, &ran, None)?.content,
            Err(why) => why,
        });
        for more in then {
            found.add(more);
        }
        said.append(&mut found.said);
    }
    records(app, deck, found.records)?;
    Ok(said.join("\n"))
}

/// What was found put in the brain's own records of `deck`, each its item's latest.
pub(crate) fn records(app: &mut App, deck: &str, found: Vec<BrainCheck>) -> Result<(), String> {
    if found.is_empty() {
        return Ok(());
    }
    let path = brain_checks::path(deck);
    let had = files::known_as(app, &path, brain_checks::read_or_none)?;
    let all = found.into_iter().fold(had, |all, r| brain_checks::put(&all, r));
    files::write(app, &path, &brain_checks::write(&all))
}

/// `recheckMatchups(deck)`: a sync brought games or what Ai learned, so the open deck's matchups are measured again. No engine
/// is asked.
pub(crate) fn measured_again(app: &mut App) {
    let Some(deck) = app.builder.deck_id.clone().filter(|_| app.settings().ai.enabled) else { return };
    let matchups = crate::playbooks::matchups(app, &deck);
    if !matchups.is_empty() {
        let found = by_games(app, &deck, &matchups).records;
        // Records that do not read are left as they are, and the entries stand as they were last measured.
        let _ = records(app, &deck, found);
    }
}

pub(crate) fn bench(app: &App, deck: &str) -> Result<Bench, String> {
    let cards = learn::deck_of(app, deck)?;
    Ok(Bench {
        root: app.folder.clone(),
        id: deck.to_string(),
        deck: cards.map(|d| {
            let as_dealt = learn::goldfish(app, deck, &d);
            (d, as_dealt)
        }),
        seconds: line_check::SECONDS,
        version: version_in_use(&Store::new(app.folder.clone())),
        chances: field_of(app).map(|(cards, _)| cards).unwrap_or_default(),
    })
}

/// `matchupRecords(deck, matchups)`: each measured by the person's own games against it.
pub(crate) fn by_games(app: &mut App, deck: &str, matchups: &[Play]) -> Measured {
    let games = games(app, deck);
    let mut out = Measured::default();
    for p in matchups {
        let Some(r) = matchup_check::read(p, &games) else { continue };
        out.said.push(format!("{}: {} \u{2014} {}", p.id, r.state.word(), r.why));
        out.records.push(record(p, "matchup", "", r.state, r.why));
    }
    out
}

fn games(app: &mut App, deck: &str) -> Vec<TestGame> {
    app.with(|prep: &mut Prep, app| prep.ledger(app, Some(deck), None).all.clone())
}

// ---- what the app finds --------------------------------------------------------------------------------------------------

/// `insights`: the patterns found by counting, and the hypotheses fixed before the games that judge them.
fn looked_into(app: &mut App, name: &str, deck: &str, items: &[BrainItem], i: &Object) -> Said {
    let games = games(app, deck);
    let decisions = misplays(app, deck);
    let hands = hands(app, deck);
    let lifts = lifts(app, deck);
    let app = &*app;
    let cards = &app.builder.cards;
    let named = |code: i32| cards.by_id(CardId(code)).map_or_else(|| code.to_string(), |c| c.name.clone());
    let mut candidates = miners::losses_by_card(&games, deck, &named);
    candidates.extend(miners::disagreements(items));
    candidates.extend(miners::misplays(&decisions));
    candidates.extend(miners::dead_ends(&hands, &named));
    candidates.extend(miners::shootout(&lifts));
    let (path, at) = (hypotheses::path(deck), now());
    let judged = hypotheses::judge(&files::known_as(app, &path, hypotheses::read_or_none)?, &games, deck, at);
    if name == "brain_hypothesis" {
        let of = tool_spec::string(i, "candidate").map(kotlin::trim);
        let c = candidates.iter().find(|c| Some(c.id.as_str()) == of);
        let words = |key: &str| tool_spec::string(i, key).unwrap_or_default();
        let next = match hypotheses::register(&judged, c, words("statement"), words("shows"), at) {
            Ok(next) => next,
            Err(why) => return Ok(Answer::fail(format!("Not registered: {why}"))),
        };
        files::write(app, &path, &hypotheses::write(&next)?)?;
        let h = next.last().expect("the one just registered");
        let said = format!(
            "Registered {}, fixed now: {}. It spends {} of the deck's 5 %, and only games logged from now count.",
            h.id,
            hypotheses::words(h, &named),
            fixed(h.alpha, 4)
        );
        return Ok(Answer::ok(said, format!("Registered {}", h.id)));
    }
    if !judged.is_empty() {
        files::write(app, &path, &hypotheses::write(&judged)?)?;
    }
    let mut lines = vec!["Patterns the app found by counting (to look into; not checks):".to_string()];
    if candidates.is_empty() {
        lines.push("none yet".into());
    }
    lines.extend(candidates.iter().take(PAGE).map(|c| format!("{} \u{2014} {}", c.id, c.words)));
    if !judged.is_empty() {
        lines.extend([String::new(), "Hypotheses:".into()]);
        lines.extend(judged.iter().map(|h| hypotheses::words(h, &named)));
    }
    let did = format!("{} patterns, {} hypotheses", candidates.len(), judged.len());
    Ok(Answer::ok(lines.join("\n"), did))
}

/// One of the person's own judged decisions at a seat that played the deck: the replay, the decision, and the seat across.
struct Mine {
    replay: String,
    played: i64,
    judged: Judged,
    across: Option<SeatSetup>,
}

/// Every one, of the replays still kept.
fn judged_decisions(app: &mut App, deck: &str) -> Vec<Mine> {
    let books = app.with(|duels: &mut crate::pages::duel::Duels, _| {
        duels.load_reviews();
        duels.reviews.books.clone()
    });
    let headers: HashMap<String, _> =
        replays(app.folder.as_ref()).into_iter().map(|(id, record)| (id, record.header)).collect();
    // What the person did in a duel Ai still plays, their Set cards by name too, is theirs until it ends.
    let live = |app: &App, of: &str| {
        let game = app.held::<crate::pages::duel::Duels>().and_then(|d| d.game.as_ref());
        super::duel::plays_on(game, app, of)
    };
    let mut out = Vec::new();
    for b in &books {
        let Some(header) = headers.get(&b.replay) else { continue };
        if live(app, &b.duel) || live(app, &header.id) {
            continue;
        }
        let seat = |n: i32| usize::try_from(n).ok().and_then(|n| header.seats.get(n));
        for j in &b.decisions {
            let mine = seat(j.seat).is_some_and(|s| s.deck_id.as_deref() == Some(deck));
            if misplay_rate::judged(j) && j.by.as_deref() == Some(Provenance::PERSON) && mine {
                out.push(Mine {
                    replay: b.replay.clone(),
                    played: if b.played > 0 { b.played } else { b.at },
                    judged: j.clone(),
                    across: seat(1 - j.seat).cloned(),
                });
            }
        }
    }
    out
}

/// The same as the miners read them.
fn misplays(app: &mut App, deck: &str) -> Vec<miners::Decision> {
    let of = |m: Mine| miners::Decision {
        phase: m.judged.phase,
        against: m.across.map(|s| one_line::joined(&s.deck_name)).unwrap_or_default(),
        mark: m.judged.mark,
        ref_: format!("{}:{}", m.replay, m.judged.at),
    };
    judged_decisions(app, deck).into_iter().map(of).collect()
}

/// What the app has counted of how a deck is played, for Heavy Swarm.
pub(crate) fn counted(app: &mut App, deck: &str) -> Counted {
    let decided = |m: Mine| {
        let j = &m.judged;
        Decided {
            gave_up: win_chance::is_misplay(j.mark.as_deref()).then_some(j.drop),
            words: format!("turn {}, {}: played {}; better was {}", j.turn, j.phase, j.played, j.best),
            game: m.replay.clone(),
            against: m.across.as_ref().and_then(|s| s.deck_id.clone()).unwrap_or_default(),
            at: m.played,
        }
    };
    let decisions = judged_decisions(app, deck).into_iter().map(decided).collect();
    let web = app.with(|webs: &mut Webs, _| webs.library().web_of(Some(deck)).cloned());
    // The people's games alone, an earlier list of an opponent's as its deck in the web.
    let games = app.with(|prep: &mut Prep, app| prep.ledger(app, Some(deck), web.as_ref()).games.clone());
    let games = games.iter().filter(|g| g.result == WIN || g.result == LOSS).map(|g| Game {
        against: g.opponent.clone(),
        won: g.result == WIN,
        sided: g.game > 1,
        at: g.at,
    });
    Counted { openings: openings(app, deck), decisions, games: games.collect() }
}

/// The openings of the deck as it is: those the Mapper found a board for going first, or going second where it was never mapped
/// first. A table of another list says nothing of this one.
fn openings(app: &App, deck: &str) -> Vec<Opening> {
    let print = learn::deck_print(app, deck);
    let read = |first: bool| {
        let path = format!("{}/{}", fx_library::FOLDER, mapper_files::starters(deck, first));
        let run = mapper_files::decode_starters(&files::beside(app, &path)?)?;
        (run.deck == print && !run.rows.is_empty()).then_some(run)
    };
    let Some(run) = read(true).or_else(|| read(false)) else { return Vec::new() };
    let name = |code: &i32| app.builder.cards.by_id(CardId(*code)).map(|c| c.name.clone());
    let one = |r: &Row| {
        let cards: Option<Vec<String>> = r.cards.iter().map(name).collect();
        Some(Opening { cards: cards?, share: r.odds, together: !r.together.is_empty() })
    };
    run.rows.iter().filter(|r| !r.ends.is_empty()).filter_map(one).collect()
}

/// The hands the goldfish decided.
fn hands(app: &App, deck: &str) -> Vec<miners::Hand> {
    let path = format!("{}/{}", fx_library::FOLDER, goldfish_result::path(deck));
    let doc = GoldfishDoc::decode(files::beside(app, &path).as_deref());
    let of = |r: &goldfish_result::GoldfishResult| {
        let one = |o: &goldfish_result::HandOutcome| miners::Hand {
            cards: o.hand.clone(),
            no_line: o.end == HandEnd::NoLine,
            ref_: format!("goldfish:{}:{}", r.seed, o.index),
        };
        r.outcomes.iter().filter(|o| o.end != HandEnd::Undecided).map(one).collect::<Vec<_>>()
    };
    doc.results.iter().flat_map(of).collect()
}

/// Shootout's called opening patterns, when the deck's run is the one open.
fn lifts(app: &mut App, deck: &str) -> Vec<miners::Lift> {
    if app.held::<Shootouts>().is_none() {
        return Vec::new();
    }
    app.with(|s: &mut Shootouts, _| {
        let on = s.read_deck() == Some(deck);
        let Some(r) = s.results.as_ref().filter(|_| on) else { return Vec::new() };
        let alone = s.stand.as_ref().is_none_or(crate::shootout::Stand::alone);
        let called = shootout_patterns::called(&r.patterns, shootout_results::CALL_ALPHA);
        let mut out = Vec::new();
        for row in &r.patterns {
            for (stratum, c) in &row.cells {
                if called.iter().any(|(key, of)| *key == row.pattern.key && of == stratum) {
                    let words = shootout_patterns::cell_words(&row.pattern, c, alone);
                    out.push(miners::Lift {
                        key: row.pattern.key.clone(),
                        stratum: stratum.name().into(),
                        words: format!("{}: {words}", shootout_words::stratum(*stratum)),
                        points: c.lift.value,
                        trials: i32::try_from(c.trials).unwrap_or(i32::MAX),
                    });
                }
            }
        }
        out
    })
}
