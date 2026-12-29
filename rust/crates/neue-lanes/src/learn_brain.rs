//! `ai-brain`, in the shapes `ParityAiBrain.kt` wrote Kotlin's answers.

use neue_core::ai::brain::brain_checks::{self, BrainCheck};
use neue_core::ai::brain::brain_items::{self, BrainItem, BrainState, Known, Of};
use neue_core::ai::evidence::ledger;
use serde_json::{Value, json};

use crate::learn::{asked, field, items, list, maybe, pairs, text, texts};
use crate::learn_playbook::book;

fn item(i: &BrainItem) -> Value {
    json!([i.id, i.layer, i.kind, i.title, i.cards, i.state.word(), i.why, i.source])
}

fn state(word: &str) -> BrainState {
    *BrainState::ENTRIES.iter().find(|s| s.word() == word).unwrap_or_else(|| panic!("no state {word}"))
}

/// The check records a question hands over.
fn checks(input: &Value) -> Vec<BrainCheck> {
    brain_checks::read(maybe(input, "checks"))
}

fn nothing(_: &[i32]) -> Vec<String> {
    Vec::new()
}

/// A playbook's items with nothing known but its check records.
fn of_book(input: &Value) -> Vec<BrainItem> {
    let checks = checks(input);
    let known = Known { prints: &[], checks: &checks, ai_scripts: &nothing, inert: &|_| false };
    brain_items::of(&book(input), &known)
}

/// A question's playbook and guide as items.
fn stores(input: &Value) -> Vec<BrainItem> {
    let mut all = of_book(input);
    all.extend(guided(input));
    all
}

fn guided(input: &Value) -> Vec<BrainItem> {
    brain_items::guide(&texts(input, "entries"), &ledger::read(maybe(input, "ledger")))
}

fn known(input: &Value) -> Value {
    let (book, prints, inert) = (book(input), texts(input, "prints"), texts(input, "inert"));
    let scripts = field(input, "scripts");
    let ai_scripts = |cards: &[i32]| {
        cards.iter().filter_map(|c| scripts.get(c.to_string())?.as_str().map(str::to_string)).collect::<Vec<_>>()
    };
    let one = |c: &Value| {
        let checks = brain_checks::read(c.as_str());
        let known = Known {
            prints: &prints,
            checks: &checks,
            ai_scripts: &ai_scripts,
            inert: &|n| inert.iter().any(|x| x == n),
        };
        let found = brain_items::of(&book, &known);
        json!([found[0].state.word(), found[0].why])
    };
    list(input, "checks").iter().map(one).collect()
}

/// `ai-brain`.
pub fn ai_brain(input: &Value) -> Value {
    asked(input, answer)
}

fn answer(input: &Value) -> Value {
    match text(input, "op") {
        "read" => {
            let read = brain_checks::read(maybe(input, "text"));
            json!([read.len(), brain_checks::write(&read)])
        }
        "paths" => {
            let mut out = vec![brain_checks::FOLDER.to_string()];
            out.extend(texts(input, "ids").iter().map(|id| brain_checks::path(id)));
            json!(out)
        }
        "put" => {
            let list_of = checks(input);
            let one = |c: &Value| {
                let c = brain_checks::read(c.as_str()).remove(0);
                json!(brain_checks::write(&brain_checks::put(&list_of, c)))
            };
            list(input, "put").iter().map(one).collect()
        }
        "standing" => {
            let (all, prints) = (checks(input), texts(input, "prints"));
            let one = |(item, print): &(String, String)| {
                brain_checks::standing(&all, item, print, &prints)
                    .map_or(Value::Null, |c| json!([c.state, c.why, c.at]))
            };
            pairs(input, "asked").iter().map(one).collect()
        }
        "unrefuted" => {
            let left = brain_checks::unrefuted(&book(input), &checks(input), &texts(input, "prints"));
            left.entries.iter().map(|e| json!(e.id)).collect()
        }
        "sources" => {
            let all = checks(input);
            let one = |deck: &String| {
                let of = brain_checks::sources(&all, deck);
                of.iter().map(|s| json!([s.tool, s.input, s.content])).collect::<Value>()
            };
            texts(input, "decks").iter().map(one).collect()
        }
        "words" => {
            let mut out: Vec<Value> = BrainState::ENTRIES.iter().map(|s| json!([s.word(), s.means()])).collect();
            out.push(json!([
                brain_items::PLAYBOOK,
                brain_items::GUIDE,
                brain_items::PERSON,
                brain_items::AUTHOR,
                brain_items::AI,
                brain_items::HERE
            ]));
            Value::Array(out)
        }
        "of" => known(input),
        "items" => of_book(input).iter().map(item).collect(),
        "sourceOf" => book(input).entries.iter().map(|p| json!(brain_items::source_of(p))).collect(),
        "guide" => guided(input).iter().map(item).collect(),
        "guideId" => texts(input, "entries").iter().map(|e| json!(brain_items::guide_id(e))).collect(),
        "count" => {
            let c = brain_items::count(&stores(input));
            let states = |of: &[(BrainState, i32)]| of.iter().map(|(s, n)| json!([s.word(), n])).collect::<Value>();
            let layers: Vec<Value> = c.by_layer.iter().map(|(l, s)| json!([l, states(s)])).collect();
            json!([layers, c.total(), BrainState::ENTRIES.iter().map(|s| c.of(*s)).collect::<Vec<_>>()])
        }
        "search" => {
            let all = stores(input);
            let one = |q: &Value| {
                let q = items(q);
                let of = Of { layer: q[1].as_str(), state: q[2].as_str().map(state), card: q[3].as_str() };
                let found = brain_items::search(&all, q[0].as_str().expect("a query"), of);
                found.iter().map(|i| json!(i.id)).collect::<Value>()
            };
            list(input, "asked").iter().map(one).collect()
        }
        "here" => texts(input, "whys").iter().map(|w| json!(brain_items::here(w))).collect(),
        op => panic!("no op {op}"),
    }
}
