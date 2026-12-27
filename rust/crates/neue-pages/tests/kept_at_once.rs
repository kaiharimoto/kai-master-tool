//! What Ai keeps under its moment, a crew's agents asking all at once: none of it takes another's place (B1269).

use neue_pages_common as common;

use std::collections::HashSet;

use common::mapper::{DECK, app, asking, came, mapper, on, over};
use common::window::Window;
use neue_core::duel::ai::combos::{self, ComboBook};
use neue_core::duel::house_rulings::HouseRulingBook;
use neue_core::json::{self, Element};
use neue_pages::builder::Form;
use neue_pages::effects::Effects;
use neue_pages::shell::PageId;

fn names() -> Vec<String> {
    (0..12).map(|n| format!("Line {n}")).collect()
}

/// `tool` asked with each input before any is answered, and what each was told.
fn ask(w: &mut Window, tool: &str, inputs: &[String]) -> Vec<String> {
    let waiting: Vec<_> = inputs.iter().map(|input| asking(w, tool, input)).collect();
    let told = waiting.iter().map(|one| came(w, tool, one));
    told.map(|(refused, said)| {
        assert!(!refused, "{said}");
        said
    })
    .collect()
}

fn each(input: impl Fn(&str) -> String) -> Vec<String> {
    names().iter().map(|name| input(name)).collect()
}

fn read(w: &Window, path: &str) -> String {
    std::fs::read_to_string(w.dir.path().join("data").join(path)).expect("kept")
}

/// All of `kept`, by name and id, is all that was asked for, each under an id of its own.
fn all_there(mut kept: Vec<(String, String)>) {
    let ids: HashSet<String> = kept.iter().map(|(_, id)| id.clone()).collect();
    kept.sort();
    let (mut asked, kept): (Vec<String>, Vec<String>) = (names(), kept.into_iter().map(|(name, _)| name).collect());
    asked.sort();
    assert_eq!((kept, ids.len()), (asked, names().len()));
}

fn desk() -> Window {
    over(Form::Desk, (1366, 768), 1.0, PageId::Mapper, &[])
}

#[test]
fn every_combo_is_there_and_one_changed_is_still_the_one_it_was() {
    let mut w = desk();
    let said = ask(
        &mut w,
        "duel_combo",
        &each(|name| format!(r#"{{"action":"save","deck_id":"{DECK}","name":"{name}","steps":["d"]}}"#)),
    );
    let book = |w: &Window| ComboBook::read(&read(w, &format!("duel/{}", combos::path(DECK)))).expect("reads").combos;
    let kept = book(&w);
    all_there(kept.iter().map(|c| (c.name.clone(), c.id.clone())).collect());
    for (name, said) in names().iter().zip(&said) {
        let its = kept.iter().find(|c| c.name == *name).expect("kept");
        assert!(said.contains(&format!("(id {})", its.id)), "{said}");
    }
    let id = &kept[0].id;
    let input = format!(r#"{{"action":"save","deck_id":"{DECK}","name":"Changed","steps":["d"],"combo_id":"{id}"}}"#);
    ask(&mut w, "duel_combo", &[input]);
    let now = book(&w);
    assert_eq!(now.len(), names().len());
    assert_eq!(now.iter().find(|c| c.id == *id).expect("there").name, "Changed");
}

#[test]
fn a_ruling_forgotten_leaves_the_others() {
    let mut w = desk();
    ask(&mut w, "duel_ruling", &each(|name| format!(r#"{{"action":"save","text":"{name}"}}"#)));
    let book = |w: &Window| HouseRulingBook::read(&read(w, "duel/rulings.json")).expect("reads").rulings;
    let kept = book(&w);
    all_there(kept.iter().map(|r| (r.text.clone(), r.id.clone())).collect());
    ask(&mut w, "duel_ruling", &[format!(r#"{{"action":"delete","id":"{}"}}"#, kept[3].id)]);
    assert_eq!(book(&w).len(), names().len() - 1);
}

#[test]
fn every_goldfish_target_and_every_preset_is_there() {
    let mut w = desk();
    let target = |name: &str| format!(r#"{{"name":"{name}","all":[{{"t":"interruptions","n":1}}]}}"#);
    ask(&mut w, "fx_target", &each(target));
    let doc = json::parse(&read(&w, &format!("effects/goldfish/{DECK}.json"))).expect("JSON");
    let Some(Element::Array(targets)) = doc.as_object().and_then(|o| o.get("targets")) else { panic!("{doc:?}") };
    let word = |t: &Element, key: &str| match t.as_object().and_then(|o| o.get(key)) {
        Some(Element::Primitive { content, .. }) => content.clone(),
        other => panic!("{key}: {other:?}"),
    };
    all_there(targets.iter().map(|t| (word(t, "name"), word(t, "id"))).collect());

    on(&mut w, |_, _, _| ());
    common::mapper::until(&mut w, "the deck's files", |w| mapper(w).loaded());
    ask(&mut w, "mapper_preset", &each(|name| format!(r#"{{"name":"{name}","weights":{{"bodies":1}}}}"#)));
    all_there(mapper(&w).presets().presets.iter().map(|p| (p.name.clone(), p.id.clone())).collect());
}

/// Written or "Not now" is said of an offer by its id: each is its own.
#[test]
fn every_offer_is_its_own() {
    let mut w = desk();
    let ids = app(&mut w).with(|e: &mut Effects, app| {
        (0..200).map(|_| e.offer(app, &[common::mapper::SCOUT], "a card", None).id).collect::<HashSet<_>>()
    });
    assert_eq!(ids.len(), 200);
}
