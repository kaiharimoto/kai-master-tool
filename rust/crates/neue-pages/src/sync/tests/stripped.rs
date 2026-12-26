//! Made-up plays of two devices of this version beside one that drops what it does not know of a document, as the Kotlin app does.
//! Of each field that app does not know: what nobody who knew it cleared is still there, what one cleared stays cleared, and every
//! play comes to rest.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use neue_core::json::{Element, to_text};
use neue_core::stored::generated::{DeckWeb, PrepDoc, WebEntry};
use neue_core::sync::sync::SyncState;

use super::three_versions::{Old, PREP, SETTINGS, WEB, known, read};
use super::*;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % sides
    }
}

fn web(d: &Device, change: impl FnOnce(DeckWeb) -> DeckWeb) {
    let app = &mut *d.app.borrow_mut();
    app.with(|w: &mut Webs, app| {
        let web = w.library().by_id(Some("w")).expect("a web").clone();
        w.adopt(app, DeckWeb { updated_at_epoch_ms: now(), ..change(web) });
    });
}

fn prep(d: &Device, change: impl FnOnce(PrepDoc) -> PrepDoc) {
    let app = &mut *d.app.borrow_mut();
    app.with(|p: &mut crate::prep::Prep, app| {
        let doc = change(p.doc().clone());
        p.commit(app, doc, false);
    });
}

/// What `d` holds of each field followed; the first six the older app does not know.
fn holds(d: &Device) -> BTreeMap<&'static str, String> {
    let app = &mut *d.app.borrow_mut();
    let s = app.settings().clone();
    let doc = app.with(|p: &mut crate::prep::Prep, _| p.doc().clone());
    let web = app.with(|w: &mut Webs, _| w.library().by_id(Some("w")).expect("a web").clone());
    let ids: Vec<&str> = web.entries.iter().map(|e| e.deck_id.as_str()).collect();
    let mine = |id: &str| web.entries.iter().find(|e| e.deck_id == id).map(|e| e.mine.to_string()).unwrap_or_default();
    BTreeMap::from([
        ("cap", s.genesys_cap.to_string()),
        ("look", s.look.clone().unwrap_or_default()),
        ("speak", s.duel.speak.to_string()),
        ("earlier", doc.earlier.to_string()),
        ("notes", web.notes.clone()),
        ("mine", mine("b")),
        ("auto save", s.auto_save_on.to_string()),
        ("active", doc.active.clone().unwrap_or_default()),
        ("name", web.name.clone()),
        ("ids", ids.join(" ")),
    ])
}

/// A setting that may be empty, cleared on one device, is cleared on the other: *Material* turned off, or no default deck any more.
#[test]
fn a_setting_cleared_is_cleared_there() {
    let pair = Pair::new();
    let look = |d: &Device, to: Option<&str>| {
        NOW.set(NOW.get() + 1_000);
        d.app.borrow_mut().update_settings(|s| s.look = to.map(str::to_string));
    };
    look(&pair.desk, Some("material"));
    pair.settle();
    assert_eq!(pair.phone.app.borrow().settings().look.as_deref(), Some("material"));
    look(&pair.desk, None);
    pair.settle();
    assert_eq!(pair.phone.app.borrow().settings().look, None);
    // And no other change made there brings it back here.
    NOW.set(NOW.get() + 1_000);
    pair.phone.app.borrow_mut().update_settings(|s| s.auto_save_on = !s.auto_save_on);
    pair.settle();
    assert_eq!(pair.desk.app.borrow().settings().look, None);
}

const UNKNOWN: [&str; 6] = ["cap", "look", "speak", "earlier", "notes", "mine"];

type Said = BTreeMap<&'static str, String>;

/// What the older app does: whether it did anything.
fn older_does(
    old: &Old,
    (what, n, heard): (u64, u64, bool),
    before: &HashMap<String, (String, i64)>,
    said: &mut Said,
) -> bool {
    let entries = |change: &dyn Fn(Vec<Element>) -> Vec<Element>| {
        let list = match read(&old.files.borrow()[WEB].0).get("entries") {
            Some(Element::Array(list)) => list.clone(),
            _ => Vec::new(),
        };
        old.edit(WEB, "entries", &to_text(&Element::Array(change(list))));
    };
    let word = |s: &str| format!("\"{s}\"");
    match what {
        0..=2 => {
            let next = said["auto save"] != "true";
            old.edit(SETTINGS, "autoSaveOn", &next.to_string());
            said.insert("auto save", next.to_string());
        }
        3 => {
            old.edit(PREP, "active", &word(&format!("e{n}")));
            said.insert("active", format!("e{n}"));
        }
        4 | 5 => {
            old.edit(WEB, "name", &word(&format!("Old {n}")));
            said.insert("name", format!("Old {n}"));
        }
        6 => {
            entries(&|mut list| {
                list.reverse();
                list
            });
            let ids: Vec<&str> = said["ids"].split(' ').rev().collect();
            let ids = ids.join(" ");
            said.insert("ids", ids);
        }
        7 if said["ids"].contains('a') => {
            entries(&|list| {
                let a =
                    |e: &Element| e.as_object().and_then(|o| o.get("deckId")).map(to_text).as_deref() == Some("\"a\"");
                list.into_iter().filter(|e| !a(e)).collect()
            });
            said.insert("ids", "b".into());
        }
        _ if heard => {
            // A backup of before put back: what that app knows is as it was, and nothing else is touched.
            for (path, (text, _)) in before {
                if [SETTINGS, PREP].contains(&path.as_str()) {
                    old.files.borrow_mut().insert(path.clone(), (known(path, text), now()));
                }
            }
            for (field, was) in [("auto save", "autoSaveOn"), ("active", "")] {
                let of = read(&before[SETTINGS].0);
                let value = of.get(was).map(to_text).unwrap_or_default();
                said.insert(field, value);
            }
        }
        _ => return false,
    }
    true
}

/// What one of the two does that know every field.
fn knowing_does(d: &Device, (what, n): (u64, u64), said: &mut Said) {
    let here = holds(d);
    match what {
        0 | 1 => {
            let next = 50 + i32::try_from(n).expect("few") * 10;
            d.app.borrow_mut().update_settings(|s| s.genesys_cap = next);
            said.insert("cap", next.to_string());
        }
        2 => {
            d.app.borrow_mut().update_settings(|s| s.duel.speak = !s.duel.speak);
            said.insert("speak", (here["speak"] != "true").to_string());
        }
        3 => {
            prep(d, |doc| PrepDoc { earlier: !doc.earlier, ..doc });
            said.insert("earlier", (here["earlier"] != "true").to_string());
        }
        4 | 5 => {
            // Written, and cleared again.
            let next = if here["notes"].is_empty() { format!("written {n}") } else { String::new() };
            said.insert("notes", next.clone());
            web(d, |web| DeckWeb { notes: next, ..web });
        }
        6 => {
            said.insert("mine", (here["mine"] != "true").to_string());
            web(d, |web| {
                let turned = |e: WebEntry| if e.deck_id == "b" { WebEntry { mine: !e.mine, ..e } } else { e };
                DeckWeb { entries: web.entries.iter().cloned().map(turned).collect(), ..web }
            });
        }
        7 if n % 2 == 0 => {
            // Chosen, and cleared again.
            let next = here["look"].is_empty().then(|| "material".to_string());
            said.insert("look", next.clone().unwrap_or_default());
            d.app.borrow_mut().update_settings(|s| s.look = next);
        }
        7 => {
            d.app.borrow_mut().update_settings(|s| s.auto_save_on = !s.auto_save_on);
            said.insert("auto save", (here["auto save"] != "true").to_string());
        }
        8 => {
            prep(d, |doc| PrepDoc { active: Some(format!("e{n}")), ..doc });
            said.insert("active", format!("e{n}"));
        }
        _ => {
            web(d, |web| DeckWeb { name: format!("Name {n}"), ..web });
            said.insert("name", format!("Name {n}"));
        }
    }
}

/// A play: how it went, and what is wrong at its end. `heard`: every device hears of a change before the next is made.
fn play(seed: u64, heard: bool) -> (String, Vec<String>) {
    let mut dice = Dice(seed.wrapping_mul(0x5851_F42D_4C95_7F2D));
    let mut pair = Pair::new();
    (pair.desk.switched, pair.phone.switched) = (true, true);
    let place = pair.place();
    let old = Old {
        files: RefCell::default(),
        state: RefCell::new(SyncState::new("old")),
        lists: RefCell::default(),
        less: true,
    };
    newer(
        &pair,
        &[(
            WEB,
            r#"{"id":"w","name":"A field","notes":"","entries":[{"deckId":"a"},{"deckId":"b"}],"updatedAtEpochMs":5}"#,
        )],
    );
    let sync = |who: u64| {
        NOW.set(NOW.get() + 1_000);
        match who {
            0 => _ = pair.sync(&pair.desk),
            1 => old.sync(&place),
            _ => _ = pair.sync(&pair.phone),
        }
    };
    let rounds = |n: usize, first: u64| (0..n).for_each(|_| (0..3).for_each(|i| sync((first + i) % 3)));
    rounds(4, 0);
    // As the older app had them once, for a backup of before put back there.
    let before = old.files.borrow().clone();
    let mut said = holds(&pair.desk);
    let (mut told, mut wrong) = (String::new(), Vec::new());
    for n in 0..dice.roll(7) + 2 {
        NOW.set(NOW.get() + 1_000);
        let who = dice.roll(3);
        let what = dice.roll(10);
        if who == 1 {
            if !older_does(&old, (what, n, heard), &before, &mut said) {
                continue;
            }
            told += &format!("; old {what}");
        } else {
            let d = if who == 0 { &pair.desk } else { &pair.phone };
            knowing_does(d, (what, n), &mut said);
            told += &format!("; {} {what}", d.name);
        }
        if heard {
            // The two that know come first, or the older one would strip it before the other looked.
            let first = if who == 1 { 1 } else { who };
            for i in [first, 0, 2, 1] {
                sync(i);
            }
            rounds(2, 0);
        } else {
            for _ in 0..dice.roll(4) {
                let who = dice.roll(3);
                sync(who);
                told += &format!(", {who}");
            }
        }
    }
    rounds(6, dice.roll(3));
    let rest = pair.everything();
    rounds(3, 0);
    if rest != pair.everything() {
        wrong.push("no end to it".into());
    }
    for d in [&pair.desk, &pair.phone] {
        let here = holds(d);
        for (field, value) in &said {
            if here[field] != *value {
                let which = if UNKNOWN.contains(field) { "unknown" } else { "known" };
                wrong.push(format!("{which} {field} on the {}: {:?}, not {value:?}", d.name, here[field]));
            }
        }
    }
    (told, wrong)
}

fn plays(heard: bool) -> (u64, HashMap<String, (u64, String)>) {
    let plays = std::env::var("PLAYS").ok().and_then(|n| n.parse().ok()).unwrap_or(60);
    let mut kinds: HashMap<String, (u64, String)> = HashMap::new();
    for seed in 1..=plays {
        let (told, wrong) = play(seed, heard);
        for one in wrong {
            let kind = one.split(" on the ").next().expect("a word").to_string();
            let of = kinds.entry(kind).or_insert((0, format!("{seed}{told} => {one}")));
            of.0 += 1;
        }
    }
    (plays, kinds)
}

/// Each change is heard by both devices that know the field before the older app sends it back without.
#[test]
fn what_an_older_app_drops_is_kept() {
    let (plays, wrong) = plays(true);
    assert!(wrong.is_empty(), "of {plays}: {wrong:#?}");
}

#[test]
fn however_they_sync_it_comes_to_rest() {
    let (plays, wrong) = plays(false);
    println!("of {plays}: {wrong:#?}");
    assert!(!wrong.contains_key("no end to it"), "{wrong:#?}");
}
