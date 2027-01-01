//! One question of one deck has one answer, whoever gives it: a made-up deck with a card in two artworks, its groups, a web, an event and forty
//! games, asked of the pages, of the studies, of Present and of Ai's tools, and their numbers laid side by side.

use neue_pages_common as common;

use common::window::Window;
use neue_core::json::{Element, parse, parse_strict};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{DeckWeb, PrepDoc, PrepEvent, TestGame};
use neue_pages::prep::{Prep, Tab};
use neue_pages::present::module_data;
use neue_pages::present::service::Source;
use neue_pages::shell::PageId;
use neue_pages::webs::{self, Webs};
use neue_store::decks::{self, StoredDeck};

const MINE: &str = "d41";
const OTHER: CardId = CardId(900_500_001);

/// Ai's own `tool`, as the panel runs it.
fn asked(w: &mut Window, tool: &str, input: &str) -> String {
    use neue_core::ai::chat::{AiSession, ToolUse};
    use neue_pages::tools::{Caller, Host};
    let calls = w.hands.app.with(|host: &mut Host, _| {
        host.talk.session = Some(AiSession::new("talk"));
        host.calls()
    });
    let Ok(Element::Object(input)) = parse(input) else { panic!("{input}") };
    let call = ToolUse { id: "call".into(), name: tool.into(), input, extra: None, extra_from: String::new() };
    let waiting = calls.ask(call, Caller::default);
    loop {
        w.settled();
        if let Some(result) = waiting.now() {
            return result.content;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn keep(w: &mut Window, id: &str, name: &str, main: Vec<CardId>, extended: Option<&str>) {
    let extended = extended.map(|text| match parse_strict(text) {
        Ok(Element::Object(read)) => read,
        other => panic!("{text}: {other:?}"),
    });
    let entry = DeckEntry {
        id: id.into(),
        name: name.into(),
        deck: Deck { main, ..Deck::default() },
        created_at: 1,
        updated_at: 1,
        notes: String::new(),
    };
    decks::put(w.hands.app.library.as_deref().expect("a library"), &StoredDeck { entry, extended }).expect("kept");
}

/// Forty games of practice and three rounds: against three decks of the web, the mirror by its name, a deck of no web; against people, and eight
/// against Ai, which are not counted until the person says so.
fn games() -> Vec<TestGame> {
    let foes = [("f0", "Reed"), ("f1", "Kiln"), ("f2", "Moss"), ("Forty-one", "Forty-one"), ("Thistle", "Thistle")];
    let one = |n: usize| {
        let (id, name) = foes[n % foes.len()];
        let result = if n == 16 {
            "D"
        } else if n.is_multiple_of(3) {
            "L"
        } else {
            "W"
        };
        let source = if n % 5 == 2 { r#","source":"ai""# } else { "" };
        let turn = if n.is_multiple_of(2) { "FIRST" } else { "SECOND" };
        let text = format!(
            r#"{{"id":"g{n}","at":{},"deckId":"{MINE}","opponent":"{id}","opponentName":"{name}","turn":"{turn}","game":{},"result":"{result}"{source}}}"#,
            1_000 * (n + 1),
            1 + n % 3
        );
        neue_core::kotlinx::constant::<TestGame>(Box::leak(text.into_boxed_str()))
    };
    let mut all: Vec<TestGame> = (0..40).map(one).collect();
    for round in 1..=3 {
        let game = one(round);
        let (event_id, round) = (Some("e".to_string()), Some(i32::try_from(round).expect("small")));
        all.push(TestGame { id: format!("r{}", round.unwrap_or(0)), event_id, round, source: None, ..game });
    }
    all
}

fn scene() -> Window {
    let mut w = Window::desk(PageId::Builder);
    let mut cards: Vec<Card> = w.hands.app.builder.cards.cards().to_vec();
    let main: Vec<usize> = (0..cards.len()).filter(|i| !cards[*i].is_extra_deck()).take(20).collect();
    let (id, second) = (cards[main[0]].id, cards[main[1]].id.0);
    cards[main[0]].alternate_ids = vec![id, OTHER];
    let mut ids = vec![id, OTHER, OTHER];
    ids.extend(main[1..].iter().flat_map(|i| [cards[*i].id, cards[*i].id]));
    w.hands.app.builder.renew_pool(CardIndex::build(cards));
    let asks = r#"{"id":"q","name":"Opens","hand":5,"asks":{},"condition":"Starters>=1"}"#;
    let text = format!(
        r#"{{"groups":{{"cards":{{"{}":"g","{second}":"g"}},"defs":[{{"color":0,"id":"g","name":"Starters","order":0}}],"goals":[{asks}]}}}}"#,
        id.0
    );
    keep(&mut w, MINE, "Forty-one", ids.clone(), Some(&text));
    for (id, name) in [("f0", "Reed"), ("f1", "Kiln"), ("f2", "Moss")] {
        keep(&mut w, id, name, ids.iter().rev().copied().collect(), None);
    }
    webs::reread(&mut w.hands.app);
    w.settled();
    let web: DeckWeb = neue_core::kotlinx::constant(
        r#"{"id":"w","name":"The field","entries":[{"deckId":"d41","mine":true,"share":10},{"deckId":"f0","share":40},{"deckId":"f1","share":30},{"deckId":"f2","share":20}]}"#,
    );
    w.hands.app.with(|webs: &mut Webs, app| {
        webs.adopt(app, web);
        webs.select("w");
    });
    let event: PrepEvent = neue_core::kotlinx::constant(
        r#"{"id":"e","name":"Regional","date":"2031-05-03","webId":"w","deckId":"d41","attendance":96,"tier":2,"otherShare":10,"otherWin":30}"#,
    );
    let doc = PrepDoc { games: games(), ..neue_core::kotlinx::constant::<PrepDoc>("{}").put(event) };
    w.prepare(PrepDoc { active: Some("e".into()), ..doc });
    w.settled();
    w
}

/// What stands between `before` and `after` in `said`.
fn between(said: &str, before: &str, after: &str) -> String {
    let rest = said.split_once(before).unwrap_or_else(|| panic!("no {before:?} in {said}")).1;
    kotlin::trim(rest.split_once(after).map_or(rest, |(found, _)| found)).to_string()
}

/// What everybody who answers a question says: each place by its name.
struct Asked {
    what: &'static str,
    said: Vec<(&'static str, String)>,
}

impl Asked {
    fn of(what: &'static str) -> Self {
        Self { what, said: Vec::new() }
    }

    fn says(&mut self, place: &'static str, what: impl std::fmt::Display) {
        self.said.push((place, format!("{what}")));
    }

    fn is(&self, one: &str) {
        let apart: Vec<_> = self.said.iter().filter(|(_, said)| said != one).collect();
        assert!(apart.is_empty(), "{}: {one}, but {apart:#?} of {:#?}", self.what, self.said);
    }
}

/// What the page says after the word `label`.
fn after(w: &Window, label: &str) -> String {
    let said = w.said();
    let at = said.iter().position(|one| one == label).unwrap_or_else(|| panic!("no {label:?} in {said:#?}"));
    said[at + 1].clone()
}

/// The one thing in view that has `words` in it.
fn line(w: &Window, words: &str) -> String {
    let said = w.said();
    said.iter().find(|one| one.contains(words)).unwrap_or_else(|| panic!("no {words:?} in {said:#?}")).clone()
}

fn percent(of: f64) -> String {
    format!("{:.0}%", of * 100.0)
}

/// `"54.7%"` as a page writes it.
fn rounded(said: &str) -> String {
    percent(said.trim_end_matches('%').parse::<f64>().unwrap_or_else(|_| panic!("{said:?}")) / 100.0)
}

fn prep(w: &mut Window, tab: Tab) {
    w.hands.app.with(|prep: &mut Prep, _| prep.tab = tab);
    w.go(PageId::Builder);
    w.go(PageId::Prep);
    w.settled();
}

/// The World's study of the matchups, Present's slide of them, Prep, Format and Ai's tools count the same games: people's until the person counts
/// others beside them, and no round of an event.
#[test]
fn games_are_counted_alike_wherever_they_are_told() {
    let mut w = scene();
    for with_ai in [false, true] {
        if with_ai {
            let doc = w.hands.app.held::<Prep>().expect("Prep").doc().clone();
            w.prepare(PrepDoc { sources: vec!["ai".into()], ..doc });
            w.settled();
        }
        let mut games = Asked::of("how many games of practice");
        let mut decided = Asked::of("how many of them were won or lost");
        let mut record = Asked::of("their record");
        let mut win = Asked::of("the match win to expect");
        let mut range = Asked::of("its range");
        let mut reed = Asked::of("how many games against Reed");

        prep(&mut w, Tab::Plan);
        win.says("Prep, Plan", after(&w, "Your odds at this event"));
        let said = line(&w, "to win a match");
        range.says("Prep, Plan", between(&said, "match \u{b7} ", " \u{b7}"));
        decided.says("Prep, Plan", between(&said, "% \u{b7} ", " practice games"));
        prep(&mut w, Tab::Practice);
        games.says("Prep, Practice", after(&w, "Games"));
        record.says("Prep, Practice", after(&w, "Record"));
        let said = after(&w, "Expected match win");
        win.says("Prep, Practice", said.split(' ').next().expect("a word"));
        range.says("Prep, Practice", between(&said, "(", ")"));
        decided.says("Prep, what is counted", {
            let (people, ai) = (after(&w, "People"), after(&w, "Against Ai"));
            let of = |said: &str| said.parse::<i32>().expect("a number");
            of(&people) + if with_ai { of(&ai) } else { 0 }
        });

        decided.says("Prep, every version", after(&w, "All"));

        w.go(PageId::Format);
        w.click("format:view:1");
        w.settled();
        win.says("Format, The event", after(&w, "Your match win"));
        let said = line(&w, "% \u{b7} ");
        range.says("Format, The event", said.split(" \u{b7} ").next().expect("a range"));
        decided.says("Format, The event", between(&said, "\u{b7} ", " games"));

        let said = asked(&mut w, "prep_state", "{}");
        games.says("prep_state", between(&said, "Practice: ", " games"));
        record.says("prep_state", between(&said, " games, ", "."));
        let said = asked(&mut w, "expected_winrate", "{}");
        win.says("expected_winrate", rounded(&between(&said, "at Regional: ", "%")));
        range.says("expected_winrate", between(&said, "(95% range ", ")"));
        decided.says("expected_winrate", between(&said, "), from ", " games"));
        reed.says("expected_winrate", between(&said, "- Reed: 40% \u{b7} ", " games"));
        let said = asked(&mut w, "matchup_matrix", "{}");
        let row = said.lines().find(|line| line.starts_with("| Reed")).expect("Reed's");
        let cells: Vec<&str> = row.split('|').map(kotlin::trim).collect();
        reed.says("matchup_matrix", between(cells[6], "/", ")"));
        let all =
            |line: &str| between(line.split('|').map(kotlin::trim).nth(6).expect("a cell"), "/", ")").parse::<i32>();
        decided.says("matchup_matrix", said.lines().skip(2).map_while(|line| all_of(line, all)).sum::<i32>());

        let said = asked(&mut w, "run_instrument", r#"{"name":"matchups","args":{"deck":"d41"}}"#);
        games.says("World, matchups", between(&said, "\u{201d} \u{2014} ", " games"));
        reed.says("World, matchups", between(&between(&said, "  Reed: ", " ("), "/", " "));
        let field = said.lines().find(|line| line.contains("against the field")).expect("the field's");
        win.says("World, matchups", rounded(&between(field, "): ", " match")));
        let ends = between(field, "match win (", ",");
        range.says("World, matchups", ends.split('\u{2013}').map(rounded).collect::<Vec<_>>().join("\u{2013}"));

        let snap = {
            let stored = w.deck(MINE);
            Source::stored(&w.hands.app.builder.cards, &stored).snapshot(&w.hands.app)
        };
        let p = neue_core::present::present_model::Presentation {
            deck: Some(snap),
            ..neue_core::kotlinx::constant(r#"{"id":"p","name":"A talk"}"#)
        };
        let base = neue_core::present::modules::ModuleInput::new();
        let told = module_data::gather(&mut w.hands.app, &p, neue_core::present::modules::MATCHUPS, base);
        decided.says("Present, matchups", told.rows.iter().map(|row| row.games).sum::<i32>());
        reed.says("Present, matchups", told.rows.iter().find(|row| row.name == "Reed").expect("Reed's").games);
        win.says("Present, matchups", percent(told.expected.expect("a match win")));

        let (all, won, out_of, expected) =
            if with_ai { ("40", "25-14-1", "39", "58%") } else { ("32", "19-12-1", "31", "55%") };
        games.is(all);
        record.is(won);
        decided.is(out_of);
        reed.is("8");
        win.is(expected);
        let one = range.said[0].1.clone();
        range.is(&one);
    }
}

/// An event's round is a match's result, and what Ai knows of a matchup is measured by the games that Prep counts against it.
#[test]
fn a_round_is_no_game_where_a_matchup_is_measured() {
    let mut w = scene();
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/playbooks").expect("a folder");
    let book = r#"{"deckId":"d41","entries":[{"id":"matchup-1","kind":"MATCHUP","title":"Kiln","body":"Go second.","against":"Kiln","againstId":"f1"}]}"#;
    root.write(&format!("ai/{}", neue_core::ai::playbook::playbook::path(MINE)), book.as_bytes()).expect("kept");
    let mut games = Asked::of("how many games against Kiln were won or lost");
    let said = asked(&mut w, "matchup_matrix", "{}");
    let row = said.lines().find(|line| line.starts_with("| Kiln")).expect("Kiln's");
    games.says("matchup_matrix", between(row.split('|').nth(6).expect("a cell"), "/", ")"));
    let said = asked(&mut w, "brain_check", r#"{"deck_id":"d41","ids":["p:matchup-1"]}"#);
    games.says("brain_check", between(&between(&said, "won ", "("), " of ", " "));
    games.is("7");
}

/// A line of a table, while there are any.
fn all_of<T, E>(line: &str, read: impl Fn(&str) -> Result<T, E>) -> Option<T> {
    line.starts_with('|').then(|| read(line).ok()).flatten()
}

/// How many starters there are, and how often one is opened: the builder, the studies, Present and Ai's tools, of the deck on the builder and not.
#[test]
fn starters_and_their_odds_are_alike_wherever_they_are_told() {
    let mut w = scene();
    for open in [false, true] {
        if open {
            assert!(neue_pages::library::load(&mut w.hands.app, MINE));
        }
        w.go(PageId::Builder);
        w.settled();
        let mut many = Asked::of("how many starters");
        let mut odds = Asked::of("how often one is opened, going first and second");
        let said = asked(&mut w, "analyze_deck", r#"{"deck_id":"d41"}"#);
        many.says("analyze_deck", between(&said, "Starters (", ")"));
        odds.says("analyze_deck", between(&said, "Starters (5): ", "\n").replace(" / ", " "));
        for (place, input) in [
            ("hand_odds, the group", r#"{"deck_id":"d41","group":"Starters"}"#),
            ("hand_odds, a condition", r#"{"deck_id":"d41","condition":"Starters>=1"}"#),
            ("hand_odds, the cards", r#"{"deck_id":"d41","cards":["Made-up Lantern","Made-up Heron"]}"#),
        ] {
            let said = asked(&mut w, "hand_odds", input);
            let of = |at: &str| rounded(&between(&said, at, "%"));
            odds.says(place, format!("{} {}", of("first (5 cards): "), of("second (6 cards): ")));
        }
        let said = asked(&mut w, "run_instrument", r#"{"name":"openings","args":{"deck":"d41","trials":0}}"#);
        odds.says("World, openings", {
            let of = |at: &str| rounded(&between(&said, at, "%"));
            format!("{} {}", of(">=1: first "), of(", second "))
        });
        let snap = Source::stored(&w.hands.app.builder.cards, &w.deck(MINE)).snapshot(&w.hands.app);
        let told = module_data::odds(&snap, |id| w.hands.app.builder.cards.by_id(id));
        many.says("Present, odds", told[0].count);
        odds.says("Present, odds", format!("{} {}", percent(told[0].opening), percent(told[0].opening_second)));
        if open {
            let said = line(&w, "Opens ");
            odds.says("Builder, the first question", said[6..].replace(" \u{b7} ", "% ") + "%");
        }
        many.is("5");
        odds.is("50% 57%");
    }
}
