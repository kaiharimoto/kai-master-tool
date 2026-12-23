//! `core/world/DeckInstruments.kt`: the instruments about what a deck is: who reaches whom, read off the cards' own text
//! ([`card_text`]), and what the deck is made of. Both read text approximately and say so.
//!
//! Parity lane: `world-decks`.

use crate::ai::text::chat_chart::Type;
use crate::ai::{distinct, distinct_by};
use crate::json::{Element, Object};
use crate::kotlin;
use crate::model::card::{Card, CardCategory, CardId};

use super::card_text;
use super::instruments::{Answer, DeckRead, counted, deck_for};
use super::study::{Drawn, Study, Tabled, obj, owned, strs, whole};
use super::world::BoardKind;
use super::world_api::WorldHost;
use super::world_graph::{Edge, MAX_EDGES, MAX_NODES, Node, WorldGraph};
use super::world_show::{WorldChart, content, entries};

/// A link read between two cards.
struct Linked {
    from: String,
    to: String,
    verbs: Vec<&'static str>,
}

impl Linked {
    fn words(&self) -> String {
        self.verbs.join("/")
    }

    fn touches(&self, name: &str) -> bool {
        self.from == name || self.to == name
    }
}

/// How many cards of a deck lead to one.
struct Access {
    name: String,
    copies: i32,
    reach: i32,
    by: Vec<String>,
}

fn linked(cards: &[&Card]) -> Vec<Linked> {
    let mut out: Vec<Linked> = Vec::new();
    for a in cards {
        let links = card_text::links(a).into_iter().map(|l| (l.verb, l.filter));
        let made = if a.is_extra_deck() { card_text::materials(a) } else { Vec::new() };
        for (verb, filter) in links.chain(made.into_iter().map(|f| ("material", f))) {
            if !filter.specific() {
                continue;
            }
            for b in cards.iter().filter(|b| b.name != a.name && filter.matches(b)) {
                // A material is drawn from the material to what it makes.
                let (from, to, said) = if verb == "material" { (b, a, "is material for") } else { (a, b, verb) };
                match out.iter_mut().find(|l| l.from == from.name && l.to == to.name) {
                    Some(l) if l.verbs.contains(&said) => {}
                    Some(l) => l.verbs.push(said),
                    None => out.push(Linked { from: from.name.clone(), to: to.name.clone(), verbs: vec![said] }),
                }
            }
        }
    }
    out.truncate(MAX_EDGES);
    out
}

fn accesses(cards: &[&Card], copies: &[(String, i32)], links: &[Linked]) -> Vec<Access> {
    let held = |n: &str| copies.iter().find(|(k, _)| k == n).map_or(0, |(_, n)| *n);
    let one = |c: &&Card| {
        let searches = links.iter().filter(|l| l.to == c.name && l.words().contains("searches"));
        let by: Vec<String> = searches.map(|l| l.from.clone()).collect();
        let own = held(&c.name);
        Access { name: c.name.clone(), copies: own, reach: own + by.iter().map(|n| held(n)).sum::<i32>(), by }
    };
    let mut out: Vec<Access> = cards.iter().filter(|c| !c.is_extra_deck()).map(one).collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.reach));
    out
}

/// `DeckInstruments.cardWeb`.
///
/// # Errors
///
/// No deck.
pub fn card_web(args: &Object, host: &dyn WorldHost) -> Result<Answer, String> {
    let read = deck_for(args, host)?;
    let include: Vec<String> = match args.get("include") {
        Some(Element::Array(items)) => items.iter().filter_map(|e| content(Some(e))).map(kotlin::lowercase).collect(),
        _ => owned(&["main", "extra"]),
    };
    let deck = &read.entry.deck;
    let sections = [("main", &deck.main), ("extra", &deck.extra), ("side", &deck.side)];
    let wanted = sections.iter().filter(|(k, _)| include.iter().any(|i| i == k));
    let ids: Vec<CardId> = wanted.flat_map(|(_, ids)| ids.iter().copied()).collect();
    let copies = counted(&ids.iter().map(|id| read.name(*id)).collect::<Vec<_>>());
    let known = distinct(ids).into_iter().filter_map(|id| read.by_id(id));
    let cards: Vec<&Card> = distinct_by(known, |c| c.name.clone());
    let mut s = Study::default();
    s.say(format!(
        "card_web: {} \u{2014} which of the deck's cards reach which, by what their text says?",
        read.entry.name
    ));
    s.say("  method: each card's action clauses read off Konami's phrasing (by name, archetype or properties such as \"Level 1 FIRE monster\"), and Extra Deck materials; a clause after \"cannot\" is a lock, not a link; a phrase not wholly understood is skipped");
    let links = linked(&cards);
    let degree: Vec<(String, usize)> =
        cards.iter().map(|c| (c.name.clone(), links.iter().filter(|l| l.touches(&c.name)).count())).collect();
    let alone: Vec<String> = degree.iter().filter(|(_, n)| *n == 0).map(|(c, _)| c.clone()).collect();
    let mut hubs: Vec<&(String, usize)> = degree.iter().filter(|(_, n)| *n > 0).collect();
    hubs.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    hubs.truncate(5);
    // Access: a card searched from the Deck by others is in effect more copies.
    let access = accesses(&cards, &copies, &links);
    let named = hubs.iter().map(|(n, k)| format!("{n} ({k})")).collect::<Vec<_>>().join(", ");
    s.say(format!(
        "  {} cards, {} links; hubs: {}",
        cards.len(),
        links.len(),
        if named.is_empty() { "none" } else { &named }
    ));
    if !alone.is_empty() {
        s.say(format!("  standing alone (no link read either way): {}", alone.join(", ")));
    }
    if let Some(a) = access.iter().find(|a| a.reach > a.copies) {
        s.say(format!(
            "  most reachable: {} \u{2014} {} copies, {} counting the cards that search it",
            a.name, a.copies, a.reach
        ));
    }
    if links.is_empty() {
        s.warn(
            "no card's text names or describes another here: links by effects the text does not spell out are not read",
        );
    }
    web_boards(&mut s, &read, &cards, (&links, &degree), &access);
    let edge = |l: &Linked| strs(&[l.from.clone(), l.to.clone(), l.words()]);
    Ok(s.done(obj([
        ("nodes", whole(cards.len())),
        ("edges", Some(Element::Array(links.iter().map(edge).collect()))),
        ("hubs", Some(strs(&hubs.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()))),
        ("alone", Some(strs(&alone))),
    ])))
}

fn web_boards(
    s: &mut Study,
    read: &DeckRead,
    cards: &[&Card],
    (links, degree): (&[Linked], &[(String, usize)]),
    access: &[Access],
) {
    let group =
        |n: &String| read.groups.iter().find(|(_, v)| v.0.contains(n)).map(|(k, _)| k.clone()).unwrap_or_default();
    let node = |(c, (_, n)): (&&Card, &(String, usize))| Node {
        id: c.name.clone(),
        label: c.name.clone(),
        group: group(&c.name),
        weight: (1.0 + crate::ai::count(*n) / 3.0).min(4.0),
        card: true,
    };
    let drawn = cards.iter().zip(degree).filter(|(c, _)| links.iter().any(|l| l.touches(&c.name)));
    let graph = WorldGraph {
        title: String::new(),
        nodes: drawn.take(MAX_NODES).map(node).collect(),
        edges: links
            .iter()
            .map(|l| Edge { from: l.from.clone(), to: l.to.clone(), label: l.words(), weight: 1.0 })
            .collect(),
    };
    if !graph.nodes.is_empty() {
        s.board(
            "card-web",
            &format!("Card web \u{2014} {}", read.entry.name),
            BoardKind::Graph,
            graph.encode(),
            "Read off the cards' text: an arrow from a card to each card it searches, summons, sends or recovers, and from a material to what it makes. A card standing alone is not drawn.",
        );
    }
    s.table(
        &Tabled {
            id: "card-access",
            title: "Each card's access",
            note: "Copies plus the copies of every card that searches it from the Deck: how many cards in the deck lead to it.",
            cards: &[0],
        },
        owned(&["Card", "Copies", "With its searchers", "Searched by"]),
        access
            .iter()
            .take(30)
            .map(|a| vec![a.name.clone(), a.copies.to_string(), a.reach.to_string(), a.by.join(", ")])
            .collect(),
    );
}

/// `name.lowercase().replaceFirstChar { it.uppercase() }`, of a constant's name.
fn title(name: &str) -> String {
    let low = kotlin::lowercase(name);
    let first = low.chars().next().map_or(0, char::len_utf8);
    low[..first].to_uppercase() + &low[first..]
}

fn by_count(mut xs: Vec<(String, i32)>) -> Vec<(String, i32)> {
    xs.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    xs
}

fn tally(xs: &[(String, i32)]) -> String {
    xs.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", ")
}

fn counts(xs: &[(String, i32)]) -> Element {
    entries(xs.iter().map(|(k, n)| (k.as_str(), Element::literal(n.to_string()))))
}

fn subtype(c: &Card) -> String {
    match c.category() {
        CardCategory::Spell | CardCategory::Trap => {
            format!("{} {}", c.race.as_deref().unwrap_or("Normal"), title(c.category().name()))
        }
        _ => ["Tuner", "Pendulum", "Ritual", "Flip", "Gemini", "Spirit", "Union", "Toon", "Normal", "Effect"]
            .into_iter()
            .find(|t| kotlin::contains_ignore_case(&c.type_name, t))
            .unwrap_or("Monster")
            .to_string(),
    }
}

fn extra_kind(c: &Card) -> String {
    let kinds = ["link", "xyz", "synchro", "fusion"];
    kinds.into_iter().find(|k| kotlin::contains_ignore_case(&c.frame_type, k)).unwrap_or("other").to_string()
}

/// `DeckInstruments.composition`.
///
/// # Errors
///
/// No deck.
pub fn composition(args: &Object, host: &dyn WorldHost) -> Result<Answer, String> {
    let read = deck_for(args, host)?;
    let deck = &read.entry.deck;
    let main: Vec<&Card> = deck.main.iter().filter_map(|id| read.by_id(*id)).collect();
    let extra: Vec<&Card> = deck.extra.iter().filter_map(|id| read.by_id(*id)).collect();
    let unresolved = deck.main.iter().chain(&deck.extra).filter(|id| read.by_id(**id).is_none()).count();
    let mut s = Study::default();
    s.say(format!("composition: {} \u{2014} what is the deck made of, and what do its cards do?", read.entry.name));
    s.say(
        "  method: counted card by card, every copy; what a card does read off its text (approximate, and said to be)",
    );
    if unresolved > 0 {
        s.warn(&format!(
            "{unresolved} card{} unknown to the pool: not counted below (is the pool up to date?)",
            if unresolved == 1 { "" } else { "s" }
        ));
    }
    let of =
        |cards: &[&Card], key: &dyn Fn(&Card) -> String| counted(&cards.iter().map(|c| key(c)).collect::<Vec<_>>());
    let monsters: Vec<&Card> = main.iter().copied().filter(|c| c.category() == CardCategory::Monster).collect();
    let dash = || "\u{2014}".to_string();
    let kinds = of(&main, &|c| title(c.category().name()));
    let subtypes = by_count(of(&main, &subtype));
    let mut levels = of(&monsters, &|c| c.level.map_or_else(dash, |l| l.to_string()));
    levels.sort_by_key(|(k, _)| kotlin::to_int_or_null(k).unwrap_or(99));
    let attributes = of(&monsters, &|c| title(c.attribute.name()));
    let races = by_count(of(&monsters, &|c| c.race.clone().unwrap_or_else(dash)));
    let extra_kinds = of(&extra, &extra_kind);
    let mut roles: Vec<(&str, Vec<String>)> = Vec::new();
    for (role, name) in main.iter().flat_map(|c| card_text::roles(c).into_iter().map(|r| (r, c.name.clone()))) {
        match roles.iter_mut().find(|(r, _)| *r == role) {
            Some((_, names)) => names.push(name),
            None => roles.push((role, vec![name])),
        }
    }
    let mut most = roles.clone();
    most.sort_by_key(|(_, names)| std::cmp::Reverse(names.len()));
    let made = tally(&extra_kinds);
    let made = if made.is_empty() { "none" } else { &made };
    s.say(format!("  Main Deck: {}; Extra Deck: {made}", tally(&kinds)));
    for (role, names) in &most {
        s.say(format!("  {role}: {} cards ({})", names.len(), distinct(names.iter().cloned()).join(", ")));
    }
    let every = "Every copy counted.";
    for (id, title, xs) in [
        ("composition-kinds", "Main Deck by kind", &kinds),
        ("composition-subtypes", "By subtype", &subtypes),
        ("composition-levels", "Monsters by Level or Rank", &levels),
        ("composition-attributes", "Monsters by Attribute", &attributes),
        ("composition-types", "Monsters by Type", &races),
        ("composition-extra", "Extra Deck by kind", &extra_kinds),
    ] {
        if xs.is_empty() {
            continue;
        }
        let labels: Vec<String> = xs.iter().map(|(k, _)| k.clone()).collect();
        let values = xs.iter().map(|(_, n)| f64::from(*n)).collect();
        s.chart(&Drawn { id, title, kind: Type::Bar, unit: "", note: every }, &labels, vec![("cards", values)]);
    }
    if !most.is_empty() {
        s.table(
            &Tabled {
                id: "composition-roles",
                title: "What the cards do",
                note: "Read off the text by pattern: approximate \u{2014} check a surprising count against the cards.",
                cards: &[],
            },
            owned(&["Does", "Cards", "Which"]),
            most.iter()
                .map(|(r, n)| vec![(*r).to_string(), n.len().to_string(), distinct(n.iter().cloned()).join(", ")])
                .collect(),
        );
    }
    let atk: Vec<String> = monsters.iter().filter_map(|c| c.atk).map(|a| format!("{a}.0")).collect();
    if atk.len() >= 3 {
        let spec = format!("{{\"type\":\"histogram\",\"values\":[{}],\"bins\":8}}", atk.join(", "));
        if let Ok(chart) = WorldChart::parse(&spec) {
            s.board(
                "composition-atk",
                "ATK curve",
                BoardKind::Chart,
                chart.encode(),
                "Every monster copy's printed ATK.",
            );
        }
    }
    let sizes: Vec<(String, i32)> =
        roles.iter().map(|(r, n)| ((*r).to_string(), i32::try_from(n.len()).unwrap_or(i32::MAX))).collect();
    Ok(s.done(obj([
        ("unresolved", whole(unresolved)),
        ("kinds", Some(counts(&kinds))),
        ("levels", Some(counts(&levels))),
        ("roles", Some(counts(&sizes))),
        ("extra", Some(counts(&extra_kinds))),
    ])))
}
