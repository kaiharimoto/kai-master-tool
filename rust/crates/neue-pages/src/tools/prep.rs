//! Tournament preparation (`AiPrep`): the event, its field and countdown, the games logged and what they come to, and the
//! drills, on the same document the Prep page reads.

use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::evidence::evidence;
use neue_core::ai::tool_spec;
use neue_core::deck::deck_validator;
use neue_core::duel::coach::misplay_drills::{self, Item};
use neue_core::duel::net::net_match;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::card_identity;
use neue_core::model::deck::Deck;
use neue_core::prep::event_odds;
use neue_core::prep::prep_model::{
    BY_AI, DECKLIST_NEURON, DECKLIST_ONLINE, DECKLIST_PAPER, DRAW, FIRST, LOSS, REASON_BRICK, REASON_INTERRUPTED,
    REASON_OTHER, REASON_OUTPLAYED, REASON_TIME, SECOND, SOURCE_PERSON, WIN,
};
use neue_core::prep::test_stats::{self, Prior, Rate};
use neue_core::prep::{backtest, drill, pct, policy, practice_plan, prep_plan};
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding::{self, SidePlan, Turn};
use neue_core::stored::generated::DeckWeb;
use neue_core::stored::generated::{PrepEvent, TestGame};
use neue_store::decks::StoredDeck;

use super::decks::{follow, stored};
use super::duel::plays_on;
use super::{Answer, Desk, Group, Reply, must};
use crate::library::now;
use crate::pages::{self, duel::Duels};
use crate::prep::{self, Prep};
use crate::rules;
use crate::shell::{App, PageId};
use crate::webs::{self, Webs};

/// The tools of the Prep page.
pub(super) struct PrepTools;

type Said = Result<Answer, String>;

/// `REASONS`: why a game was lost, as it is kept.
const REASONS: [&str; 5] = [REASON_BRICK, REASON_INTERRUPTED, REASON_OUTPLAYED, REASON_TIME, REASON_OTHER];

/// `EventOdds.read`'s draws.
const DRAWS: i32 = 4_000;

impl Group for PrepTools {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let string = |key: &str| tool_spec::string(i, key);
        if !matches!(name, "prep_state" | "set_event" | "log_game" | "matchup_matrix" | "expected_winrate" | "drill") {
            return None;
        }
        let app = &mut *desk.app;
        // The saved decks and webs as they are now: another page may have changed them since they were last read.
        follow(app);
        let said = match name {
            "prep_state" => state(app, string("event_id")),
            "set_event" => set_event(app, i),
            "log_game" => log_game(app, i),
            "matchup_matrix" => matrix(app, string("deck_id")),
            "expected_winrate" => expected(app, string("event_id")),
            _ if string("kind") == Some("mistake") => Ok(mistake(app, i)),
            _ => plan(app, i),
        };
        Some(said.into())
    }
}

/// `x.roundToInt()`: a rate as it is said, never cut (0.29 of a hundred is 28.999…).
fn rounded(x: f64) -> i32 {
    i32::try_from(kotlin::round_to_long(x)).unwrap_or(i32::MAX)
}

/// `x.toInt()` of a count of minutes.
#[allow(clippy::cast_possible_truncation)] // Between nothing and a thousand.
fn whole(x: f64) -> i32 {
    x as i32
}

/// `(x * 1000).roundToInt() / 10.0`, as Kotlin writes it.
fn tenth(x: f64) -> String {
    kotlin::double_to_string(f64::from(rounded(x * 1000.0)) / 10.0)
}

fn prep<R>(app: &mut App, read: impl FnOnce(&mut Prep, &mut App) -> R) -> R {
    app.with(read)
}

/// The event called `id`, or the one being prepared for.
fn event(app: &mut App, id: Option<&str>) -> Option<PrepEvent> {
    prep(app, |p, _| if id.is_none() { p.active().cloned() } else { p.doc().event(id).cloned() })
}

fn deck(app: &App, id: Option<&str>) -> Result<Option<StoredDeck>, String> {
    id.map_or(Ok(None), |id| stored(app, id))
}

fn web(app: &mut App, id: Option<&str>) -> Option<neue_core::stored::generated::DeckWeb> {
    app.with(|webs: &mut Webs, _| webs.library().by_id(id).cloned())
}

fn days(today: &str, date: &str) -> Option<String> {
    prep_plan::days_between(Some(today), Some(date)).map(prep_plan::days_words)
}

/// `day(e)`: "Regional (id ev-1): 2027-01-09, in 14 days, Tier 1, 200 players, decklist paper due …".
fn day(e: &PrepEvent, today: &str) -> String {
    let mut out = format!("{} (id {}): {}", e.name, e.id, e.date);
    if let Some(days) = days(today, &e.date) {
        out += &format!(", {days}");
    }
    out += &format!(", Tier {}", e.tier);
    if e.attendance > 0 {
        out += &format!(", {} players", e.attendance);
    }
    out += &format!(", decklist {}", kotlin::lowercase(&e.decklist));
    if let Some(due) = &e.deadline {
        out += &format!(" due {due}");
    }
    out
}

/// The deck checked for the event's day, as the Prep page checks it: a line an item.
fn ready(app: &App, e: &PrepEvent, mine: &StoredDeck) -> String {
    let state = &app.builder;
    let find = |id| state.cards.by_id(id);
    let day = Some(e.date.as_str()).filter(|day| prep_plan::epoch_day(Some(day)).is_some());
    let deck = webs::deck_of(app, mine);
    let validation = match day.and_then(|day| Some((day, rules::on_day(app, day)?))) {
        Some((day, rules)) => rules.validate(deck, find, day),
        None => deck_validator::validate(deck, find, state.format, day, None),
    };
    let extra = |id| find(id).map(Card::is_extra_deck);
    let items = prep_plan::check(deck, &validation, &webs::in_use_at_event(app, mine), e.tier, Some(&extra));
    let items = prep::waiting(items, state.unjudged_of(deck));
    let one = |item: prep_plan::Item| {
        let sign = match (item.ok, item.warning) {
            (false, _) => "\u{2715}",
            (true, true) => "\u{b7}",
            (true, false) => "\u{2713}",
        };
        let blank = kotlin::is_blank(&item.detail);
        let detail = if blank { String::new() } else { format!(": {}", item.detail.replace('\n', "; ")) };
        format!("- {sign} {}{detail}\n", item.title)
    };
    items.into_iter().map(one).collect()
}

/// `nobodys(text, games)`: `text` with no number in a name anybody gave: an event's, a web's, a deck's or an opponent's proves
/// none.
fn nobodys(app: &mut App, text: &str, games: &[TestGame]) -> Result<String, String> {
    let events = prep(app, |p, _| p.doc().events.clone());
    let webs = app.with(|webs: &mut Webs, _| webs.library().webs.clone());
    let mut names: Vec<String> = events.iter().map(|e| e.name.clone()).chain(webs.iter().map(DeckWeb::named)).collect();
    let decks = webs.iter().flat_map(|w| w.entries.iter().map(|e| e.deck_id.clone()));
    // The matchups its plans are for, named where one is not ready to register.
    for played in events.iter().filter_map(|e| e.deck_id.as_deref()) {
        let plans = deck(app, Some(played))?.map(|d| webs::siding_of(app, &d).matchups);
        names.extend(plans.into_iter().flatten().map(|m| m.name));
    }
    for id in decks.chain(events.iter().filter_map(|e| e.deck_id.clone())).collect::<Vec<_>>() {
        names.extend(deck(app, Some(&id))?.map(|d| d.entry.named()));
    }
    names.extend(games.iter().flat_map(|g| [g.opponent_name.clone(), g.opponent.clone()]));
    Ok(evidence::unproved(text, &names))
}

fn state(app: &mut App, id: Option<&str>) -> Said {
    let (doc, today) = prep(app, |p, _| (p.doc().clone(), p.today()));
    if doc.events.is_empty() {
        return Ok(Answer::ok("No events yet. Make one with set_event.", "Prep: no events"));
    }
    let Some(e) = event(app, id) else {
        return Ok(Answer::fail(format!("No event {}.", id.unwrap_or("null"))));
    };
    let field = web(app, e.web_id.as_deref());
    let mine = deck(app, e.deck_id.as_deref())?;
    let mut out = String::from("Events:\n");
    for of in &doc.events {
        let now = if of.id == e.id { " \u{2190} being prepared for" } else { "" };
        out += &format!("- {}{now}\n", day(of, &today));
    }
    let field = field.map_or_else(|| "no web linked".to_string(), |w| format!("{} (id {})", w.named(), w.id));
    let whose = mine.as_ref().map(|d| format!("{} (id {})", d.entry.named(), d.entry.id));
    out += &format!("\nField: {field}\nDeck: {}\n", whose.as_deref().unwrap_or("none chosen"));
    if let Some(check_in) = &e.check_in {
        out += &format!("Check-in: {check_in}\n");
    }
    if !kotlin::is_blank(&e.notes) {
        out += &format!("Notes: {}\n", e.notes);
    }
    out += "\nCountdown:\n";
    for m in prep_plan::milestones(&e, &today) {
        let days = m.days.map_or_else(|| "?".to_string(), prep_plan::days_words);
        out += &format!("- {}: {} ({days})\n", m.label, m.date);
    }
    if e.attendance > 0 {
        let swiss = policy::swiss(e.tier, e.attendance);
        let split = if swiss.two_days() { format!(" ({} + {})", swiss.day1, swiss.day2) } else { String::new() };
        let cut = if swiss.top_cut > 0 { format!(", Top {}", swiss.top_cut) } else { String::new() };
        let record = policy::cut_record(swiss, e.attendance);
        out += &format!("\nPolicy: {} rounds of Swiss{split}{cut}. {record}.\n", swiss.rounds);
    }
    if let Some(mine) = &mine {
        out += &format!("\nReady to register:\n{}", ready(app, &e, mine));
    }
    // As Prep's page counts them: the people's, and beside them what is not counted.
    let whose = mine.as_ref().map(|m| m.entry.id.clone());
    let met = web(app, e.web_id.as_deref());
    let read = prep(app, |p, app| p.read_ledger(app, whose.as_deref(), met.as_ref()));
    let games: Vec<&TestGame> = read.games.iter().filter(|g| g.round.is_none()).collect();
    let came = |result: &str| games.iter().filter(|g| g.result == result).count();
    out += &format!("\nPractice: {} games, {}-{}-{}.\n", games.len(), came(WIN), came(LOSS), came(DRAW));
    out += &format!("{}\n", prep::ledger_words(&read, &doc.sources));
    let at_it = |g: &&TestGame| g.round.is_some() && g.event_id.as_deref() == Some(e.id.as_str());
    let mut rounds: Vec<&TestGame> = doc.games.iter().filter(at_it).collect();
    if !rounds.is_empty() {
        rounds.sort_by_key(|g| g.round);
        let one = |g: &&TestGame| format!("R{} {} vs {}", g.round.unwrap_or(0), g.result, g.opponent_name);
        out += &format!("At the event: {}\n", rounds.iter().map(one).collect::<Vec<_>>().join(", "));
    }
    let scored = prep(app, |p, app| p.scored(app));
    if !scored.calls.is_empty() || scored.undecided > 0 {
        out += &format!("\nPredictions scored: {}\n", backtest::words(&scored));
    }
    let (mistakes, plans): (Vec<_>, Vec<_>) = doc.drills.0.iter().partition(|(key, _)| drill::is_misplay(key));
    let known = |of: &[&(String, neue_core::stored::generated::DrillStat)]| {
        of.iter().filter(|(_, stat)| stat.box_ >= drill::TOP_BOX).count()
    };
    if !plans.is_empty() {
        out += &format!("Drills: {} plans drilled, {} known.\n", plans.len(), known(&plans));
    }
    if !mistakes.is_empty() {
        out += &format!("Drills from mistakes: {} drilled, {} known.\n", mistakes.len(), known(&mistakes));
    }
    Ok(Answer::ok(nobodys(app, kotlin::trim(&out), &doc.games)?, "Read the Prep page"))
}

fn set_event(app: &mut App, i: &Object) -> Said {
    let string = |key: &str| tool_spec::string(i, key);
    let id = string("event_id");
    let base = match id {
        Some(id) => match event(app, Some(id)) {
            Some(e) => e,
            None => return Ok(Answer::fail(format!("No event {id}."))),
        },
        None => prep(app, |p, _| PrepEvent {
            id: p.new_id("ev"),
            name: "New event".to_string(),
            date: prep_plan::iso_of(prep_plan::epoch_day(Some(&p.today())).unwrap_or(0) + 14),
            ..neue_core::kotlinx::constant(r#"{"id":"","name":"","date":""}"#)
        }),
    };
    let date = string("date");
    if let Some(date) = date.filter(|date| prep_plan::epoch_day(Some(date)).is_none()) {
        return Ok(Answer::fail(format!("The date must be yyyy-mm-dd, not \u{201c}{date}\u{201d}.")));
    }
    let web_id = string("web_id");
    let field = web(app, web_id);
    if let (Some(web), None) = (web_id, &field) {
        return Ok(Answer::fail(format!("No web {web}.")));
    }
    let deck_id = string("deck_id");
    if let (Some(id), None) = (deck_id, deck(app, deck_id)?) {
        return Ok(Answer::fail(format!("No deck {id}.")));
    }
    if let Some(why) = super::webs::too_long(&base.notes, string("notes")) {
        return Ok(Answer::fail(why));
    }
    let given = |key: &str, was: &Option<String>| string(key).map(String::from).or_else(|| was.clone());
    let starred = field.and_then(|w| w.entries.into_iter().find(|e| e.mine)).map(|e| e.deck_id);
    let lists = [DECKLIST_PAPER, DECKLIST_NEURON, DECKLIST_ONLINE];
    let list = string("decklist").and_then(|d| lists.into_iter().find(|l| kotlin::equals_ignore_case(l, d)));
    let e = PrepEvent {
        name: string("name").unwrap_or(&base.name).to_string(),
        date: date.unwrap_or(&base.date).to_string(),
        tier: tool_spec::int(i, "tier").map_or(base.tier, |t| t.clamp(1, 4)),
        attendance: tool_spec::int(i, "players").unwrap_or(base.attendance),
        web_id: given("web_id", &base.web_id),
        deck_id: given("deck_id", &base.deck_id).or(starred),
        decklist: list.unwrap_or(&base.decklist).to_string(),
        deadline: given("deadline", &base.deadline),
        check_in: given("check_in", &base.check_in),
        notes: string("notes").unwrap_or(&base.notes).to_string(),
        ..base.clone()
    };
    let today = prep(app, |p, app| {
        p.put_event(app, e.clone(), true, false);
        p.today()
    });
    app.go(PageId::Prep, None);
    let did = if id.is_none() { "Made" } else { "Changed" };
    let over = super::webs::replaced(&base.notes, string("notes"));
    Ok(Answer::ok(format!("Saved: {}.{over}", day(&e, &today)), format!("{did} the event {}", e.name)))
}

/// The deck of the library `against` names: by its id, one of the event's web when it has one, else by its name there.
fn opponent(app: &mut App, against: &str, active: Option<&PrepEvent>) -> Result<Option<StoredDeck>, String> {
    let field = web(app, active.and_then(|e| e.web_id.as_deref()));
    let in_it = |id: &str| field.as_ref().is_none_or(|w| w.entries.iter().any(|e| e.deck_id == id));
    if let Some(by_id) = deck(app, Some(against))?.filter(|d| in_it(&d.entry.id)) {
        return Ok(Some(by_id));
    }
    for entry in field.iter().flat_map(|w| &w.entries) {
        let of = deck(app, Some(&entry.deck_id))?;
        if let Some(d) = of.filter(|d| kotlin::equals_ignore_case(&d.entry.named(), against)) {
            return Ok(Some(d));
        }
    }
    Ok(None)
}

fn found<'a>(cards: &'a CardIndex, word: &str) -> Option<&'a Card> {
    cards.by_name(word).or_else(|| match card_words::resolve(word, cards) {
        Resolved::Found { card, .. } => Some(card),
        Resolved::Unknown { .. } => None,
    })
}

fn log_game(app: &mut App, i: &Object) -> Said {
    let string = |key: &str| tool_spec::string(i, key);
    let active = event(app, None);
    let deck_id = string("deck_id").map(String::from).or_else(|| active.as_ref().and_then(|e| e.deck_id.clone()));
    let against = kotlin::trim(must(i, "against")?);
    let foe = opponent(app, against, active.as_ref())?;
    let mut named: Vec<String> = Vec::new();
    for word in tool_spec::strings(i, "key_cards") {
        let word = kotlin::trim(&word).to_string();
        if !word.is_empty() && !named.contains(&word) {
            named.push(word);
        }
    }
    let (mut key_cards, mut unknown) = (Vec::new(), Vec::new());
    for word in named {
        match found(&app.builder.cards, &word).map(|c| c.id.0) {
            Some(id) if key_cards.contains(&id) => {}
            Some(id) => key_cards.push(id),
            None => unknown.push(word),
        }
    }
    let open = deck_id.is_some() && deck_id == app.builder.deck_id;
    let played: Option<Deck> =
        if open { Some(app.builder.deck.clone()) } else { deck(app, deck_id.as_deref())?.map(|d| d.entry.deck) };
    let entry = foe.map(|d| d.entry);
    let game = tool_spec::int(i, "game").map_or(1, |n| n.max(1));
    let whom = entry.as_ref().map_or(against, |e| &e.id);
    let most = prep(app, |p, _| p.doc().most_games(deck_id.as_deref(), whom));
    if game > most {
        let past = if most == 3 {
            "a match has no game past the third but where one was drawn and nobody has won two".to_string()
        } else {
            format!("with what was drawn so far this match has {most} games at the most")
        };
        return Ok(Answer::fail(format!(
            "Game {game} against {against} is not logged: {past}. Log the match's games in their order, a drawn one with result draw."
        )));
    }
    let game = TestGame {
        id: prep(app, |p, _| p.new_id("g")),
        at: now(),
        deck_id: deck_id.clone(),
        opponent: entry.as_ref().map_or(against, |e| &e.id).to_string(),
        opponent_name: entry.as_ref().map_or_else(|| against.to_string(), neue_core::model::deck::DeckEntry::named),
        turn: (if string("turn") == Some("second") { SECOND } else { FIRST }).to_string(),
        game,
        result: match string("result") {
            Some("win") => WIN,
            Some("loss") => LOSS,
            _ => DRAW,
        }
        .to_string(),
        reason: string("reason")
            .map(|r| REASONS.into_iter().find(|known| kotlin::equals_ignore_case(known, r)).unwrap_or(r).to_string()),
        minutes: tool_spec::int(i, "minutes"),
        note: string("note").unwrap_or_default().to_string(),
        key_cards,
        deck_print: played.as_ref().and_then(|deck| prep::print_of(app, deck)),
        source: Some(SOURCE_PERSON.to_string()),
        // Ai wrote it down: the person's game everywhere but in the score of Ai's own suggestions.
        by: Some(BY_AI.to_string()),
        ..neue_core::kotlinx::constant(
            r#"{"id":"","at":0,"deckId":null,"opponent":"","opponentName":"","turn":"","result":""}"#,
        )
    };
    let field = web(app, active.as_ref().and_then(|e| e.web_id.as_deref()));
    let n = prep(app, |p, app| {
        p.log(app, game.clone());
        let same = |g: &&TestGame| g.opponent == game.opponent && g.deck_id == deck_id && g.round.is_none();
        p.read_ledger(app, deck_id.as_deref(), field.as_ref()).games.iter().filter(same).count()
    });
    let turn = if game.turn == FIRST { "first" } else { "second" };
    let mut said = format!(
        "Logged game {} against {}, going {turn}: {}. {n} games against them so far.",
        game.game, game.opponent_name, game.result
    );
    if !unknown.is_empty() {
        said += &format!(" Not a card the pool knows, so not kept as a key card: {}.", unknown.join(", "));
    }
    Ok(Answer::ok(said, format!("Logged {} vs {}", game.result, game.opponent_name)))
}

fn matrix(app: &mut App, deck_id: Option<&str>) -> Said {
    let active = event(app, None);
    let id = deck_id.map(String::from).or_else(|| active.as_ref().and_then(|e| e.deck_id.clone()));
    let field = active.filter(|e| e.deck_id == id).and_then(|e| web(app, e.web_id.as_deref()));
    let (read, sources) =
        prep(app, |p, app| (p.read_ledger(app, id.as_deref(), field.as_ref()), p.doc().sources.clone()));
    let games = net_match::as_told(read.games.iter().filter(|g| g.round.is_none()).cloned().collect());
    if games.is_empty() {
        let with = id.map(|id| format!(" with deck {id}")).unwrap_or_default();
        return Ok(Answer::ok(format!("No games logged{with} yet."), "Matchup table: empty"));
    }
    let rows = test_stats::matrix(&games, None);
    let risk = test_stats::time_risk(&rows, policy::ROUND_MINUTES);
    let r = |x: Rate| {
        if x.games == 0 { "--".to_string() } else { format!("{}% ({}/{})", rounded(x.pct() * 100.0), x.wins, x.games) }
    };
    let mut out = String::from(
        "| Against | First | Second | Game 1 | Games 2\u{2013}3 | All | Minutes |\n|---|---:|---:|---:|---:|---:|---:|\n",
    );
    for row in &rows {
        let slow = if risk.contains(&row.opponent.as_str()) { " (time risk)" } else { "" };
        let minutes = row.avg_minutes.map_or_else(|| "--".to_string(), |m| whole(m).to_string());
        let rates = [row.first, row.second, row.pre_side, row.post_side, row.all].map(r).join(" | ");
        out += &format!("| {}{slow} | {rates} | {minutes} |\n", row.name);
    }
    if !risk.is_empty() {
        out += &format!(
            "\nTime risk: three games of these run past {} minutes; an unfinished match is a loss for both.\n",
            policy::ROUND_MINUTES
        );
    }
    out += &format!("\n{}\n", prep::ledger_words(&read, &sources));
    Ok(Answer::ok(nobodys(app, kotlin::trim(&out), &games)?, "Read the matchup table"))
}

fn expected(app: &mut App, id: Option<&str>) -> Said {
    let Some(e) = event(app, id) else {
        return Ok(Answer::fail("No event to expect a result at. Make one with set_event."));
    };
    let Some(web) = web(app, e.web_id.as_deref()) else {
        return Ok(Answer::fail(format!("{} has no web of the field linked: set_event with web_id.", e.name)));
    };
    let mut shares = test_stats::field(&web.entries);
    if shares.is_empty() {
        return Ok(Answer::fail(format!(
            "The web {} has no shares: give its decks their share of the field (set_web_entry).",
            web.named()
        )));
    }
    let own = e.deck_id.as_deref();
    let mine = deck(app, own)?;
    let (read, sources) = prep(app, |p, app| (p.read_ledger(app, own, Some(&web)), p.doc().sources.clone()));
    let name = mine.as_ref().map(|d| d.entry.named());
    let called = |id: &str| deck(app, Some(id)).ok().flatten().map(|d| d.entry.named());
    let games = net_match::as_told(read.games.clone());
    let reading = event_odds::read(&games, &web.entries, &e, own, name.as_deref(), DRAWS).named(called);
    let chance = |of: &[(String, i32)]| test_stats::expected(&reading.rows, of, Prior::default(), None, false);
    let total = reading.interval.map_or_else(|| chance(&shares), |i| i.point);
    let range = reading.interval.map(|i| format!(" (95% range {}\u{2013}{})", pct(i.low), pct(i.high)));
    let mut out = format!(
        "Expected match win at {}: {}%{}, from {} games. Say the range with the number: a handful of games is not a rate.\n",
        e.name,
        tenth(total),
        range.unwrap_or_default(),
        reading.games
    );
    if let Some(other) = reading.other {
        out += &format!(
            "The rest of the room ({}%, decks the web does not hold) is counted at {}, as the person set it.\n",
            other.share,
            pct(other.match_win)
        );
    }
    if e.count_time {
        out += "A match too long for the round is counted as the loss it is (\u{a7}V.B).\n";
    }
    if reading.games == 0 {
        // As the page says it: half of every match is no reading of anything (B1774).
        out += &pages::cut_words(&reading).map(|words| format!("{words}\n")).unwrap_or_default();
    } else if let (Some(cut), Some(swiss)) = (reading.cut, reading.swiss) {
        let record = reading.cut_record.as_deref().unwrap_or("null");
        let how = "rounds read as independent, a planning number.";
        out += &format!("Top {}: {} at this rate ({record}); {how}\n", swiss.top_cut, pct(cut));
    }
    if let Some(next) = &reading.next {
        let next = practice_plan::words(next);
        out +=
            &format!("Practise next: {next} \u{2014} the games that narrow the range most, not the weakest matchup.\n");
    }
    out += "Per opponent (share \u{b7} games \u{b7} best-of-three win):\n";
    let mirror = own.is_some_and(|own| shares.iter().any(|(id, _)| id == own));
    shares.sort_by_key(|(_, share)| std::cmp::Reverse(*share));
    for (id, share) in &shares {
        let row = reading.rows.iter().find(|r| r.opponent == *id);
        let name = match row {
            Some(row) => row.name.clone(),
            None => deck(app, Some(id))?.map_or_else(|| id.clone(), |d| d.entry.named()),
        };
        let own = if own == Some(id) { " (the mirror)" } else { "" };
        let one = tenth(chance(&[(id.clone(), 1)]));
        let call = reading.calls.iter().find(|(of, _)| of == id);
        let call = call.map(|(_, call)| format!(" \u{b7} win the roll: {}", event_odds::call_words(*call)));
        let games = row.map_or(0, |r| r.all.games);
        out += &format!("- {name}{own}: {share}% \u{b7} {games} games \u{b7} {one}%{}\n", call.unwrap_or_default());
    }
    if mirror {
        out += "Your own deck's share is the mirror: played at the games logged against it, else 50%.\n";
    }
    out += &prep::ledger_words(&read, &sources);
    out += "\nGame 1 is played at the Game 1 rates and games 2 and 3 at the sided ones, going first and second.\n\
        Few games are pulled toward 50%: log more against the big shares to firm these up.\n\
        The rate is only as good as the web's shares: if they were taken from ygopro_field_snapshot they are shares of \
        top cuts, which over-represent strong decks \u{2014} say so, or ask the person what the event's field looks like.";
    let out = nobodys(app, &out, &games)?;
    Ok(Answer::ok(out, format!("Expected match win {}%", rounded(total * 100.0))))
}

/// A plan that may be drilled.
struct Drilled {
    key: String,
    against: String,
    turn: Turn,
    plan: SidePlan,
}

fn plans(app: &App, mine: &StoredDeck) -> Vec<Drilled> {
    let mut out = Vec::new();
    for m in &webs::in_use_at_event(app, mine).matchups {
        for turn in Turn::ENTRIES {
            let (word, plan) = (if turn == Turn::First { "FIRST" } else { "SECOND" }, m.plan(turn));
            if plan.sided() {
                out.push(Drilled { key: drill::key(&m.id, word), against: m.name.clone(), turn, plan: plan.clone() });
            }
        }
    }
    out
}

/// The key of the drill to ask next, of these.
fn next(app: &mut App, keys: &[&str]) -> String {
    prep(app, |p, _| drill::next(keys, &p.doc().drills.0, now()).unwrap_or_default().to_string())
}

/// `names(list)`: "2× Lantern Warden, 1× 912345678".
fn names(cards: &CardIndex, ids: &[CardId]) -> String {
    let name = |id: CardId| cards.by_id(id).map_or_else(|| id.0.to_string(), |c| c.name.clone());
    let all: Vec<String> = card_identity::listed(ids, |id| cards.by_id(id))
        .into_iter()
        .map(|(id, n)| format!("{n}\u{d7} {}", name(id)))
        .collect();
    if all.is_empty() { "nothing".into() } else { all.join(", ") }
}

fn plan(app: &mut App, i: &Object) -> Said {
    let own = event(app, None).and_then(|e| e.deck_id);
    let Some(mine) = deck(app, own.as_deref())? else {
        return Ok(Answer::fail("Choose the event's deck first (set_event with deck_id)."));
    };
    let plans = plans(app, &mine);
    if plans.is_empty() {
        return Ok(Answer::fail(format!("{} has no siding plans to drill yet.", mine.entry.named())));
    }
    if tool_spec::string(i, "action") == Some("next") {
        let key = next(app, &plans.iter().map(|p| p.key.as_str()).collect::<Vec<_>>());
        let Some(p) = plans.iter().find(|p| p.key == key) else { return Err("NullPointerException".into()) };
        let (against, turn) = (&p.against, p.turn.words());
        return Ok(Answer::ok(
            format!(
                "Drill {key}: against {against}, {turn}. The plan moves {} out and {} in. Ask the person what they side \
                 out and in, without showing the plan, then call drill with action answer, this key and their words.",
                p.plan.out.len(),
                p.plan.into.len()
            ),
            format!("Drill: {against}, {turn}"),
        ));
    }
    let Some(key) = tool_spec::string(i, "key") else {
        return Ok(Answer::fail("answer needs the key from next."));
    };
    let Some(p) = plans.iter().find(|p| p.key == key) else {
        return Ok(Answer::fail(format!("No drill {key}.")));
    };
    let cards = &app.builder.cards;
    let ids = |key: &str| -> Vec<i32> {
        let mut out = Vec::new();
        for word in tool_spec::strings(i, key) {
            if let Resolved::Found { card, count, .. } = card_words::resolve(&word, cards) {
                out.extend((0..count.clamp(1, 3)).map(|_| card.id.0));
            }
        }
        out
    };
    let codes = |ids: &[CardId]| ids.iter().map(|id| id.0).collect::<Vec<_>>();
    let score = drill::score(&codes(&p.plan.out), &codes(&p.plan.into), &ids("out"), &ids("in"));
    let right = rounded(score.fraction() * 100.0);
    let mut out = if score.perfect() {
        "Exactly the plan.\n".to_string()
    } else {
        format!(
            "{right}% right: {} out and {} in right; {} out missed, {} out wrong, {} in missed, {} in wrong.\n",
            score.out_right, score.in_right, score.out_missed, score.out_wrong, score.in_missed, score.in_wrong
        )
    };
    out += &format!(
        "The plan against {}, {}: out {}; in {}.\n",
        p.against,
        p.turn.words(),
        names(cards, &p.plan.out),
        names(cards, &p.plan.into)
    );
    if !kotlin::is_blank(&p.plan.note) {
        out += &format!("Why: {}\n", p.plan.note);
    }
    if !deck_siding::stale(webs::deck_of(app, &mine), &p.plan).is_empty() {
        out += "The plan names cards the deck no longer holds: fix it on Siding.";
    }
    prep(app, |prep, app| prep.drilled(app, key, score));
    let summary = if score.perfect() { "Drill: perfect".to_string() } else { format!("Drill: {right}%") };
    Ok(Answer::ok(kotlin::trim(&out), summary))
}

/// `mistakeDrill`: a drill from the person's own mistakes.
fn mistake(app: &mut App, i: &Object) -> Answer {
    let mistakes = prep(app, |p, app| {
        p.look_again();
        p.mistakes(app)
    });
    // Never one of the duel in play, while Ai holds a seat in it.
    let items: Vec<&Item> = app.with(|d: &mut Duels, app| {
        let open = |item: &&Item| !mistakes.duel(&item.replay).is_some_and(|duel| plays_on(d.game.as_ref(), app, duel));
        mistakes.items.iter().filter(open).collect()
    });
    if items.is_empty() {
        return Answer::fail(
            "No mistakes to drill yet: the person reviews a kept replay (Review in its bar), and its mistakes and blunders \
             become drills.",
        );
    }
    if tool_spec::string(i, "action") == Some("next") {
        let key = next(app, &items.iter().map(|item| item.key.as_str()).collect::<Vec<_>>());
        let item = items.iter().find(|item| item.key == key).unwrap_or(&items[0]);
        let name = mistakes.name(&item.replay);
        let mut out = format!("Drill {key}: {}\n", misplay_drills::question(item, name));
        for (n, choice) in (1..).zip(&item.choices) {
            out += &format!("{n}. {}\n", choice.words);
        }
        out += "Ask the person which way, without saying which is best or which they played, then call drill with kind \
                mistake, action answer, this key and the number.";
        return Answer::ok(out, format!("Drill: a mistake from {name}"));
    }
    let Some(key) = tool_spec::string(i, "key") else { return Answer::fail("answer needs the key from next.") };
    let Some(item) = items.iter().find(|item| item.key == key) else {
        return Answer::fail(format!("No drill {key}."));
    };
    let Some(n) = tool_spec::int(i, "choice") else {
        return Answer::fail("answer needs the number of the way chosen.");
    };
    let at = usize::try_from(n).ok().and_then(|n| n.checked_sub(1));
    let Some(chosen) = at.and_then(|at| item.choices.get(at)) else {
        return Answer::fail(format!("Choose 1 to {}.", item.choices.len()));
    };
    prep(app, |p, app| p.answered(app, key, chosen.right()));
    let summary = if chosen.right() { "Drill: right" } else { "Drill: not this one" };
    Answer::ok(misplay_drills::verdict(item, chosen), summary)
}
