//! A deck may hold two plans against one opponent, from before one was kept for each (IMPROVEMENTS 16): one of them is sided by, and the
//! other counts nowhere, is drilled by nobody and is said to be there.

use neue_pages_common as common;

use common::crews::over;
use common::said::object;
use common::window::Window;
use neue_core::ai::chat::ToolUse;
use neue_core::ai::goal::record;
use neue_core::kotlinx;
use neue_core::model::card::CardId;
use neue_core::siding::deck_siding::{self, DeckSiding, Matchup, SidePlan, Turn};
use neue_core::stored::generated::PrepDoc;
use neue_pages::shell::PageId;
use neue_pages::siding_guide;
use neue_pages::tools::{Caller, Host};
use neue_pages::webs::Webs;

fn asks(w: &mut Window, name: &str, input: &str) -> String {
    let call =
        ToolUse { id: "c".into(), name: name.into(), input: object(input), extra: None, extra_from: String::new() };
    let calls = w.hands.app.with(|host: &mut Host, _| host.calls());
    let waiting = calls.ask(call, Caller::default);
    for _ in 0..30_000 {
        w.settled();
        if let Some(answer) = waiting.now() {
            return answer.content;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("{name} never answered")
}

fn plan(out: CardId, into: CardId, why: &str) -> SidePlan {
    SidePlan { out: vec![out], into: vec![into], note: why.into(), ..SidePlan::default() }
}

/// The first deck of the field with an older plan by name, and a newer one linked to the deck of that name.
fn two_plans() -> (Window, [String; 2], String) {
    let mut w = Window::desk(PageId::Format);
    let ids = [w.ids()[0].clone(), w.ids()[1].clone()];
    let (deck, name) = (w.deck(&ids[0]).entry.deck, w.deck(&ids[1]).entry.name);
    let [old, new] =
        [0, 1].map(|at| plan(deck.main[at], deck.side[at], if at == 0 { "The older." } else { "The newer." }));
    let called = |name: &str| Matchup { name: name.into(), ..Matchup::default() };
    let siding = DeckSiding {
        matchups: vec![
            Matchup { id: "old".into(), first: old, ..called(&format!(" {} ", name.to_uppercase())) },
            Matchup { id: "empty".into(), ..called(&name) },
            Matchup { id: "other".into(), first: new.clone(), ..called("Somebody else") },
            Matchup { id: "new".into(), deck_id: Some(ids[1].clone()), first: new, ..called(&name) },
        ],
    };
    w.hands.app.with(|webs: &mut Webs, app| webs.save_siding(app, &ids[0], &siding)).expect("kept");
    w.settled();
    (w, ids, name)
}

#[test]
fn a_second_plan_is_said_and_counts_nowhere() {
    let (mut w, ids, name) = two_plans();
    let me = w.deck(&ids[0]);
    let c = w.hands.app.with(|webs: &mut Webs, app| webs.coverage(app, &me));
    assert_eq!(c.second, std::slice::from_ref(&name));
    let of = |card: CardId| c.cards.iter().find(|s| s.card == card).expect("a side card");
    assert_eq!((of(me.entry.deck.side[0]).needed, &of(me.entry.deck.side[0]).against[..]), (0, &[][..]));
    assert_eq!(of(me.entry.deck.side[1]).against, [name.clone(), "Somebody else".to_string()]);
    // Ai is told, by the coverage and by the plans themselves.
    let said = asks(&mut w, "side_coverage", &format!(r#"{{"deck_id":"{}"}}"#, ids[0]));
    assert!(said.contains(&format!("A second plan is kept against {name}, and not counted")), "{said}");
    let said = asks(&mut w, "get_siding", &format!(r#"{{"deck_id":"{}"}}"#, ids[0]));
    let marked: Vec<&str> = said.lines().filter(|l| l.contains("a second plan, which no page sides by")).collect();
    assert_eq!(marked.len(), 2, "{said}");
    assert!(marked.iter().all(|line| !line.contains("web deck") && !line.contains("Somebody else")), "{said}");
    // The person too, on the page, and there it can be taken away.
    w.hands.app.with(|webs: &mut Webs, app| webs.side(app, &ids[0], Some(&ids[1])));
    w.settled();
    w.click("siding:to:coverage");
    assert!(w.mentions("A second plan is kept against"), "{:?}", w.said());
    w.click("siding:to:m:old");
    w.click("siding:remove");
    w.click("siding:to:coverage");
    assert!(!w.mentions("A second plan"), "an empty one is nothing to tell of: {:?}", w.said());
}

#[test]
fn a_second_plan_is_neither_drilled_nor_printed_nor_checked() {
    let (mut w, ids, _) = two_plans();
    let doc = format!(
        r#"{{"events":[{{"id":"e1","name":"A made-up event","date":"2027-01-10","deckId":"{}"}}],"active":"e1"}}"#,
        ids[0]
    );
    w.prepare(kotlinx::constant::<PrepDoc>(&doc));
    // Each drill once: what was answered comes last.
    let mut keys = Vec::new();
    for _ in 0..2 {
        let said = asks(&mut w, "drill", r#"{"action":"next"}"#);
        let key = said.strip_prefix("Drill ").and_then(|s| s.split(": against").next()).expect("a key").to_string();
        asks(&mut w, "drill", &format!(r#"{{"action":"answer","key":"{key}","out":[],"in":[]}}"#));
        keys.push(key);
    }
    keys.sort();
    assert!(!keys.iter().any(|k| k.starts_with("old")), "{keys:?}");
    let guide = siding_guide::content(&w.hands.app, &ids[0], false).expect("a guide");
    let whys: Vec<&str> =
        guide.matchups.iter().flat_map(|m| &m.turns).filter_map(|t| Some(t.plan.as_ref()?.note.as_str())).collect();
    assert!(whys.contains(&"The newer.") && !whys.contains(&"The older."), "{whys:?}");
    // The cards of the older are gone from the deck: the plan that is sided by is still good.
    let used = w.hands.app.with(|webs: &mut Webs, app| webs.in_use(app, &webs.deck(&ids[0]).expect("it").clone()).0);
    assert_eq!(used.matchups.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["other", "new"]);
    // Nothing of it is changed on disk: both are in the file, as an older app reads it.
    let kept = deck_siding::read(w.deck(&ids[0]).extended.as_ref());
    assert_eq!(kept.matchups.len(), 4);
    assert!(kept.by_id(Some("old")).is_some_and(|m| m.plan(Turn::First).sided()));
}

/// A goal of so many siding plans takes the pair for the one plan it is.
#[test]
fn a_second_plan_proves_no_goal() {
    let (mut w, ids, name) = two_plans();
    let acts = over(&mut w);
    let wishes = acts.at(|kept| kept.wishes.clone()).expect("its wishes");
    let deck = ids[0].clone();
    let asks = std::thread::spawn(move || neue_pages::goals::look(&wishes, &deck));
    w.until("it came", |_| asks.is_finished());
    let facts = asks.join().expect("it ran").expect("it reads").facts;
    let plans: Vec<(&str, &str)> =
        facts.iter().filter(|f| f.kind == record::PLAN).map(|f| (f.key.as_str(), f.says.as_str())).collect();
    let (linked, against) = (format!("siding:{}", ids[1]), format!("against {name}"));
    assert_eq!(plans, [("siding:~somebody else", "against Somebody else"), (linked.as_str(), against.as_str())]);
}

/// A plan against a deck of the web goes by what that deck is called now, where it is checked and drilled, and is kept on disk as it was
/// written.
#[test]
fn a_plan_goes_by_its_decks_name_of_today() {
    let (mut w, ids, name) = two_plans();
    w.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[1]));
    w.hands.app.builder.name = "Reed Lantern".into();
    w.hands.app.builder.dirty = true;
    neue_pages::library::save_builder(&mut w.hands.app).expect("kept");
    neue_pages::webs::reread(&mut w.hands.app);
    w.settled();
    let used = w.hands.app.with(|webs: &mut Webs, app| webs.in_use(app, &webs.deck(&ids[0]).expect("it").clone()).0);
    let names: Vec<&str> = used.matchups.iter().map(|m| m.name.as_str()).collect();
    assert!(names.contains(&"Reed Lantern") && names.contains(&"Somebody else"), "{names:?}");
    let kept = deck_siding::read(w.deck(&ids[0]).extended.as_ref());
    assert_eq!(kept.by_id(Some("new")).map(|m| m.name.clone()), Some(name));
}
