//! R7.13's lanes, the builder's last pieces, in the shapes `ParityBuilder.kt` wrote Kotlin's answers: `group-sets`,
//! `group-stats`, `group-cards`, `group-drafts`, `hand-goals`, `card-lists`, `text-first` and `desk-lean`. A float or a double is its raw bits in hexadecimal.

use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::deck::group_drafts::GroupDraft;
use neue_core::deck::group_sets::{GroupSet, GroupSets};
use neue_core::deck::group_stats;
use neue_core::hand::hand_goal::{self, Ask, HandGoal};
use neue_core::layout::text_first;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::motion::desk_lean::{self, LeanField};
use neue_core::motion::lean_pose::{self, LeanPose};
use neue_core::settings::card_lists;
use neue_core::stored::generated::CardList;
use serde_json::{Value, json};

use crate::input::{field, flag, text};

const BASE: i32 = 900_000_000;

fn rows(input: &Value, key: &str) -> Vec<Vec<String>> {
    let words = |row: &Value| {
        let row = row.as_array().unwrap_or_else(|| panic!("{row} is not a row"));
        row.iter().map(|w| w.as_str().unwrap_or_else(|| panic!("{w} is not text")).to_string()).collect()
    };
    field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list")).iter().map(words).collect()
}

fn whole(v: &Value) -> i32 {
    v.as_i64().and_then(|n| i32::try_from(n).ok()).unwrap_or_else(|| panic!("{v} is not an Int"))
}

fn ints(input: &Value, key: &str) -> Vec<i32> {
    field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list")).iter().map(whole).collect()
}

fn number(words: &str) -> i32 {
    words.parse().unwrap_or_else(|_| panic!("{words:?} is not a number"))
}

fn bits(x: f32) -> String {
    format!("{:08x}", x.to_bits())
}

fn double(x: f64) -> String {
    format!("{:016x}", x.to_bits())
}

fn float(words: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(words, 16).unwrap_or_else(|_| panic!("{words:?} is not a float's bits")))
}

// ---- group-sets --------------------------------------------------------------------------------------------------------

fn groups_of(key: &str) -> DeckGroups {
    if key == "-" {
        return DeckGroups::default();
    }
    let group = DeckGroup { id: key.into(), name: key.into(), color: 0, order: 0 };
    DeckGroups { groups: vec![group], assignments: vec![(CardId(BASE + 1), key.into())], fitted: Vec::new() }
}

fn key_of(groups: &DeckGroups) -> &str {
    groups.groups.first().map_or("-", |g| g.name.as_str())
}

/// `group-sets`: a deck's sets of groups after each step of a script.
pub fn group_sets(input: &Value) -> Value {
    let sets = rows(input, "sets");
    let sets = sets.iter().map(|w| GroupSet { id: w[0].clone(), name: w[1].clone(), groups: groups_of(&w[2]) });
    let mut s = GroupSets { sets: sets.collect(), active: text(input, "active").to_string() };
    let mut live = groups_of("first");
    let mut says = Vec::new();
    for w in rows(input, "steps") {
        let named = |at: usize| Some(w[at].as_str()).filter(|name| *name != "-");
        let mut found = String::new();
        match w[0].as_str() {
            "use" => (s, live) = s.switch_to(&w[1], &live),
            "new" => (s, live) = s.add(&live, false, named(1)),
            "copy" => (s, live) = s.add(&live, true, named(1)),
            "name" => s = s.rename(&w[1], &w[2]),
            "gone" => (s, live) = s.remove(&w[1], &live),
            "to" => s = s.moved(&w[1], number(&w[2])),
            "draw" => live = groups_of(&w[1]),
            "stash" => s = s.stashed(&live),
            _ => found = format!(" found {}", s.by_id(&w[1]).map_or("null", |set| set.name.as_str())),
        }
        let each: Vec<String> =
            s.sets.iter().map(|set| format!("[{}|{}|{}]", set.id, set.name, key_of(&set.groups))).collect();
        let plain = if s.is_plain() { " plain" } else { "" };
        says.push(format!(
            "{} {} in {}{plain}, live {}{found}",
            each.join(" "),
            s.active,
            s.current().id,
            key_of(&live)
        ));
    }
    json!({ "says": says })
}

// ---- group-stats -------------------------------------------------------------------------------------------------------

/// Ten made-up cards: Monsters 1 to 4 (the first with a second printing, 11), Spells 5 to 7, Traps 8 and 9.
fn pool() -> Vec<Card> {
    let one = |n: i32| {
        let (kind, frame) = match n {
            1..=4 => ("Effect Monster", "effect"),
            5..=7 => ("Spell Card", "spell"),
            _ => ("Trap Card", "trap"),
        };
        Card {
            id: CardId(BASE + n),
            name: format!("Made-up {n}"),
            type_name: kind.into(),
            frame_type: frame.into(),
            alternate_ids: if n == 1 { vec![CardId(BASE + 1), CardId(BASE + 11)] } else { Vec::new() },
            ..Card::default()
        }
    };
    (1..=9).map(one).collect()
}

/// `group-stats`: a deck's groups in numbers.
pub fn group_stats(input: &Value) -> Value {
    let ids = |key: &str| ints(input, key).into_iter().map(|n| CardId(BASE + n)).collect();
    let deck = Deck { main: ids("main"), extra: ids("extra"), side: ids("side") };
    let group = |w: &Vec<String>| DeckGroup {
        id: w[0].clone(),
        name: w[1].clone(),
        color: number(&w[2]),
        order: number(&w[3]),
    };
    let groups = DeckGroups {
        groups: rows(input, "groups").iter().map(group).collect(),
        assignments: rows(input, "given").iter().map(|w| (CardId(BASE + number(&w[0])), w[1].clone())).collect(),
        fitted: Vec::new(),
    };
    let pool = pool();
    let card = |id: CardId| pool.iter().find(|c| c.id == id || c.alternate_ids.contains(&id));
    let report = group_stats::of(&deck, &groups, card, whole(field(input, "hand")));
    let mut says: Vec<String> = report
        .groups
        .iter()
        .map(|g| {
            let odds = [g.opening, g.opening_second, g.expected, g.flood].map(double).join(" ");
            let held = format!("{} {} {}, {} {} {}", g.main, g.extra, g.side, g.monsters, g.spells, g.traps);
            format!("{} {} {}: {held}, {odds}", g.id, g.name, g.color)
        })
        .collect();
    says.push(format!("{} of {}", report.ungrouped_main, report.main_size));
    json!({ "says": says })
}

// ---- group-cards -------------------------------------------------------------------------------------------------------

/// `group-cards`: cards given to groups, every printing together: a card is itself by what is left over twenty.
pub fn group_cards(input: &Value) -> Value {
    let canonical = |id: CardId| CardId(BASE + (id.0 - BASE) % 20);
    let group = |id: &str| DeckGroup { id: id.into(), name: id.into(), color: 0, order: 0 };
    let mut assignments: Vec<(CardId, String)> = Vec::new();
    for w in rows(input, "start") {
        let id = CardId(BASE + number(&w[0]));
        match assignments.iter_mut().find(|(card, _)| *card == id) {
            Some(given) => given.1.clone_from(&w[1]),
            None => assignments.push((id, w[1].clone())),
        }
    }
    let mut g = DeckGroups { groups: ["a", "b", "c"].map(group).into(), assignments, fitted: Vec::new() };
    let ids: Vec<CardId> = ints(input, "ids").into_iter().map(|n| CardId(BASE + n)).collect();
    let mut says = Vec::new();
    for w in rows(input, "steps") {
        let to = Some(w[1].as_str()).filter(|group| *group != "-");
        g = g.assign_card(CardId(BASE + number(&w[0])), to, &ids, canonical);
        let each: Vec<String> = g.assignments.iter().map(|(id, group)| format!("{}:{group}", id.0 - BASE)).collect();
        let name = |id: &str| g.by_id(id).map_or("null", |g| g.name.as_str());
        says.push(format!("{} b {} d {}", each.join(" "), name("b"), name("d")));
    }
    json!({ "says": says })
}

// ---- group-drafts ------------------------------------------------------------------------------------------------------

fn drafted(g: &DeckGroups, d: Option<&GroupDraft>) -> String {
    let joined = |all: Vec<String>, by: &str| all.join(by);
    let cards = |ids: &[CardId]| joined(ids.iter().map(|id| (id.0 - BASE).to_string()).collect(), ", ");
    let groups = g.groups.iter().map(|g| format!("[{}|{}|{}|{}]", g.id, g.name, g.color, g.order)).collect();
    let given = g.assignments.iter().map(|(id, group)| format!("{}:{group}", id.0 - BASE)).collect();
    let order: String = g.ordered().iter().map(|g| g.id.as_str()).collect();
    let draft = d.map_or(String::new(), |d| {
        let editing = d.editing.as_deref().unwrap_or("null");
        format!(", draft {editing}|{}|{}|{}|[{}]", d.name, d.color, d.is_new(), cards(&d.selection))
    });
    format!(
        "{} in {order}, cards {}, fitted [{}], next {}{draft}",
        joined(groups, " "),
        joined(given, " "),
        cards(&g.fitted),
        g.next_color()
    )
}

/// `group-drafts`: a deck's groups after each step of a script, and the one being drawn up.
pub fn group_drafts(input: &Value) -> Value {
    let card = |n: i32| CardId(BASE + n);
    let group = |id: &str, name: &str, color, order| DeckGroup { id: id.into(), name: name.into(), color, order };
    let section: Vec<CardId> = ints(input, "cards").into_iter().map(card).collect();
    let mut g = DeckGroups {
        groups: vec![group("a", "Starters", 2, 0), group("b", "Extenders", 3, 1), group("c", "Bricks", 0, 2)],
        assignments: [(1, "a"), (2, "a"), (3, "b"), (90, "a"), (4, "gone")].map(|(n, id)| (card(n), id.into())).into(),
        fitted: vec![card(3), card(1)],
    };
    let mut d: Option<GroupDraft> = None;
    let mut says = Vec::new();
    for w in rows(input, "steps") {
        match (w[0].as_str(), &mut d) {
            ("put", _) => g = g.upsert(group(&w[1], &w[2], number(&w[3]), number(&w[4]))),
            ("gone", _) => g = g.remove(&w[1]),
            ("to", _) => g = g.reorder(&w[1], number(&w[2])),
            ("new", _) => d = Some(GroupDraft { color: number(&w[1]), ..GroupDraft::default() }),
            ("edit", _) => d = g.by_id(&w[1]).map(|group| GroupDraft::edit(&g, group, &section)),
            ("name", Some(d)) => d.name.clone_from(&w[1]),
            ("colour", Some(d)) => d.color = number(&w[1]),
            ("pick", Some(d)) => d.toggle(&[card(number(&w[1]))]),
            ("keep", _) => {
                if let Some(draft) = d.take() {
                    g = draft.commit(&g, &w[1]);
                }
            }
            _ => {}
        }
        says.push(drafted(&g, d.as_ref()));
    }
    json!({ "says": says })
}

// ---- hand-goals --------------------------------------------------------------------------------------------------------

/// `hand-goals`: a deck's questions after each step of a script.
pub fn hand_goals(input: &Value) -> Value {
    if text(input, "op") == "asks" {
        return json!({ "says": Ask::ENTRIES.map(|ask| format!("{} {}", ask.name(), ask.label())) });
    }
    let mut all: Vec<HandGoal> = Vec::new();
    let mut says = Vec::new();
    for w in rows(input, "steps") {
        let kept = all.iter().find(|g| Some(&g.id) == w.get(1)).cloned();
        match w[0].as_str() {
            "put" => {
                let goal = kept.unwrap_or_else(|| HandGoal::blank(&w[1]));
                all = hand_goal::upsert(&all, &HandGoal { name: w[2].clone(), condition: w[3].clone(), ..goal });
            }
            "ask" => {
                if let Some(goal) = kept {
                    let ask = usize::try_from(number(&w[3])).ok().and_then(|at| Ask::ENTRIES.get(at));
                    let ask = *ask.unwrap_or_else(|| panic!("{w:?} asks nothing"));
                    all = hand_goal::upsert(&all, &goal.with(&w[2], ask));
                }
            }
            _ => {
                let group = |id: &String| DeckGroup { id: id.clone(), name: id.clone(), color: 0, order: 0 };
                let groups = DeckGroups { groups: w[1..].iter().map(group).collect(), ..DeckGroups::default() };
                all = hand_goal::pruned(&all, &groups, &GroupSets::default());
            }
        }
        let said = |g: &HandGoal| {
            let asks: Vec<String> = g.asks.iter().map(|(id, ask)| format!("{id}={}", ask.name())).collect();
            let (asks, ask) = (asks.join(","), g.ask("a").name());
            format!("[{}|{}|{}|{asks}|{}|{}|{ask}]", g.id, g.name, g.hand_size, g.condition, g.is_empty())
        };
        says.push(all.iter().map(said).collect::<Vec<_>>().join(" "));
    }
    json!({ "says": says })
}

// ---- card-lists --------------------------------------------------------------------------------------------------------

/// `card-lists`: a list's cards put on and off it, and the next list's id and name.
pub fn card_lists(input: &Value) -> Value {
    let said = |l: &CardList| {
        let ids: Vec<String> = l.ids.iter().map(ToString::to_string).collect();
        format!("{}|{}|{}", l.id, l.name, ids.join(","))
    };
    let all: Vec<CardList> = rows(input, "lists")
        .iter()
        .map(|w| CardList {
            id: w[0].clone(),
            name: w[1].clone(),
            ids: w[2].split_ascii_whitespace().map(number).collect(),
        })
        .collect();
    let mut says = vec![card_lists::new_id(&all), card_lists::new_name(&all)];
    for list in &all {
        for card in ints(input, "cards") {
            let toggled = card_lists::toggle(list, card);
            let every: Vec<String> = card_lists::replace(&all, &toggled).iter().map(said).collect();
            says.extend([said(&toggled), said(&card_lists::add(list, card)), every.join(" ")]);
        }
    }
    json!({ "says": says })
}

// ---- text-first --------------------------------------------------------------------------------------------------------

/// `text-first`: words fitted before the picture.
pub fn text_first(input: &Value) -> Value {
    let says: Vec<String> = if input.get("steps").is_some() {
        let steps = |w: &Vec<String>| {
            let sizes: Vec<String> =
                text_first::steps(number(&w[0]), number(&w[1])).iter().map(ToString::to_string).collect();
            sizes.join(" ")
        };
        rows(input, "steps").iter().map(steps).collect()
    } else {
        let sizes = ints(input, "sizes");
        let fit = |w: &Vec<String>| {
            let a: Vec<i32> = w.iter().map(|w| number(w)).collect();
            let room = Some(a[0]).filter(|room| *room >= 0);
            let f = text_first::fit(room, a[1], a[2], a[3], &sizes, |size| size * a[4]);
            format!("{} {} {}", f.art, f.size, f.whole)
        };
        rows(input, "asks").iter().map(fit).collect()
    };
    json!({ "says": says })
}

// ---- desk-lean ---------------------------------------------------------------------------------------------------------

fn pose(p: &LeanPose) -> String {
    [p.rotation_x, p.rotation_y, p.lift, p.dx, p.dy, p.spin].map(bits).join(" ")
}

/// `desk-lean`: the bump under the pointer, a carried card's lean, and the bump as it follows.
pub fn desk_lean(input: &Value) -> Value {
    let op = text(input, "op");
    let asked = |lean: fn(f32, f32, f32) -> LeanPose| -> Vec<String> {
        rows(input, "asked").iter().map(|w| pose(&lean(float(&w[0]), float(&w[1]), float(&w[2])))).collect()
    };
    let says = match op {
        "measures" => [
            lean_pose::MAX_DEGREES,
            desk_lean::REACH,
            desk_lean::HOVER_LIFT,
            desk_lean::CARRY_LIFT,
            desk_lean::FLAT_DEGREES,
            desk_lean::FLAT_LIFT,
            desk_lean::CARRY_DEGREES,
            desk_lean::DREAM_REACH,
        ]
        .map(bits)
        .into(),
        "toward" => asked(desk_lean::toward),
        "dreamy" => asked(desk_lean::dreamy),
        "carried" => asked(desk_lean::carried),
        _ => {
            let mut lean = if flag(input, "dreamy") { LeanField::dreamy() } else { LeanField::default() };
            let step = |w: &Vec<String>| {
                match w[0].as_str() {
                    "leave" => lean.release(),
                    "aim" => lean.aim(float(&w[1]), float(&w[2])),
                    _ => lean.step(float(&w[1])),
                }
                format!("{} {} {} {}", bits(lean.x), bits(lean.y), bits(lean.presence), lean.settled())
            };
            rows(input, "steps").iter().map(step).collect()
        }
    };
    json!({ "says": says })
}
