//! The made-up library R7.6a's studies ask, the same as `ParityWorldStudy.kt`'s: cards whose texts are written the way
//! Konami writes them, four decks, the games logged with them, two lists, files, documents and the engine's own example
//! cards. The lane `world-api` reads all of it, so the two cannot part.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::OnceLock;

use neue_core::cards::banlists::{BanlistHistory, LimitationList};
use neue_core::duel::action::{Draw, DuelAction};
use neue_core::duel::ai::combos::Combo;
use neue_core::duel::effects::fx_library::FxEntry;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::fx_trust::{FxPlayed, FxTrust};
use neue_core::duel::effects::goldfish::end_board::EndBoard;
use neue_core::duel::effects::goldfish::goldfish_result::{self, GoldfishDoc};
use neue_core::duel::fork::{DuelFork, Source};
use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_core::model::card::{Attribute, BanStatus, Card, CardId, Format};
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::stored::generated::TestGame;
use neue_core::world::goldfish_instrument::GoldfishHost;
use neue_core::world::world_api::{KnownDoc, KnownHit, WorldHost, WorldKnowledge};
use neue_core::world::world_limits::WorldPage;

use crate::goldfish;

const UNKNOWN: i32 = 900_009_999;
const OTHER_PRINTING: i32 = 900_001_101;
/// `FxRef.LAMP`, `COLOSSUS` and `TINKER`.
const LAMP: i32 = 900_000_002;
const COLOSSUS: i32 = 900_000_003;
const TINKER: i32 = 900_000_008;

fn monster(
    (name, text): (&str, &str),
    (kind, frame): (&str, &str),
    [level, atk, def]: [Option<i32>; 3],
    attribute: Attribute,
    (race, archetype): (&str, Option<&str>),
) -> Card {
    Card {
        name: name.to_string(),
        type_name: kind.to_string(),
        frame_type: frame.to_string(),
        description: text.to_string(),
        race: Some(race.to_string()),
        attribute,
        atk,
        def,
        level,
        archetype: archetype.map(str::to_string),
        ..Card::default()
    }
}

fn spell(name: &str, text: &str, race: Option<&str>, trap: bool) -> Card {
    Card {
        name: name.to_string(),
        type_name: if trap { "Trap Card" } else { "Spell Card" }.to_string(),
        frame_type: if trap { "trap" } else { "spell" }.to_string(),
        description: text.to_string(),
        race: race.map(str::to_string),
        attribute: Attribute::Unknown,
        ..Card::default()
    }
}

/// The made-up cards, as `world-text` reads them.
pub(crate) fn studied() -> &'static [Card] {
    static CARDS: OnceLock<Vec<Card>> = OnceLock::new();
    CARDS.get_or_init(|| {
        let mut all = written();
        for (id, c) in (900_001_001..).zip(&mut all) {
            c.id = CardId(id);
        }
        all
    })
}

#[allow(clippy::too_many_lines)] // A card a few lines.
fn written() -> Vec<Card> {
    vec![
        monster(
            (
                "Pond Newt",
                "If this card is Normal Summoned: You can add 1 \"Pond\" monster from your Deck to your hand. You can only use this effect of \"Pond Newt\" once per turn.",
            ),
            ("Effect Monster", "effect"),
            [Some(1), Some(300), Some(200)],
            Attribute::Water,
            ("Aqua", Some("Pond")),
        ),
        monster(
            (
                "Pond Heron",
                "During your Main Phase: You can Special Summon 1 Level 4 or lower \"Pond\" monster from your Deck, except \"Pond Heron\".",
            ),
            ("Gemini Effect Monster", "effect"),
            [Some(4), Some(1500), Some(1200)],
            Attribute::Water,
            ("Aqua", Some("Pond")),
        ),
        monster(
            (
                "Pond Warden",
                "You can send 1 card from your hand to the GY; destroy 1 card on the field. (Quick Effect): You can negate the activation of that effect.",
            ),
            ("Spirit Effect Monster", "effect"),
            [Some(7), Some(2400), Some(1000)],
            Attribute::Water,
            ("Aqua", Some("Pond")),
        ),
        monster(
            (
                "Reed Otter",
                "If this card is Special Summoned: You can add 1 Level 3 or lower WATER Aqua monster from your Deck or GY to your hand.",
            ),
            ("Union Effect Monster", "effect"),
            [Some(3), Some(1000), Some(1000)],
            Attribute::Water,
            ("Aqua", None),
        ),
        monster(
            ("Marsh Lantern", "A quiet light over the marsh."),
            ("Normal Monster", "normal"),
            [Some(4), Some(1900), Some(0)],
            Attribute::Light,
            ("Fairy", None),
        ),
        monster(
            (
                "Marsh Tuner",
                "Cannot be used as Synchro Material, except for a \"Marsh\" monster. You can banish this card from your GY; add 1 \"Marsh\" Tuner from your Deck to your hand.",
            ),
            ("Tuner Monster", "effect"),
            [Some(2), Some(0), Some(1800)],
            Attribute::Light,
            ("Fairy", Some("Marsh")),
        ),
        monster(
            (
                "Reed Knight",
                "1 Tuner + 1+ non-Tuner monsters\nIf this card is Synchro Summoned: You can draw 2 cards, then discard 1 card.",
            ),
            ("Synchro Monster", "synchro"),
            [Some(6), Some(2300), Some(1600)],
            Attribute::Wind,
            ("Warrior", None),
        ),
        monster(
            (
                "Pond Twins",
                "2 Level 4 monsters\nOnce per turn: You can detach 1 material from this card; send 1 \"Pond\" card from your Deck to the GY.",
            ),
            ("XYZ Monster", "xyz"),
            [Some(4), Some(2000), Some(2000)],
            Attribute::Water,
            ("Aqua", Some("Pond")),
        ),
        monster(
            (
                "Pond Gate",
                "2 \"Pond\" monsters, including a WATER monster\nIf this card is Link Summoned: You can Set 1 \"Pond\" Spell/Trap directly from your Deck.",
            ),
            ("Link Monster", "link"),
            [None, Some(1400), None],
            Attribute::Water,
            ("Aqua", Some("Pond")),
        ),
        monster(
            (
                "Marsh Colossus",
                "\"Marsh Lantern\" + 1 LIGHT monster with 1500 or more ATK\nMust be Fusion Summoned. Gains 500 ATK for each \"Marsh\" monster in your GY.",
            ),
            ("Fusion Monster", "fusion"),
            [Some(8), Some(2800), Some(2500)],
            Attribute::Light,
            ("Fairy", Some("Marsh")),
        ),
        monster(
            (
                "Quiet Bell",
                "During either player's turn, when your opponent activates a card or effect that adds a card from the Deck to the hand: You can discard this card; negate that effect.",
            ),
            ("Toon Effect Monster", "effect"),
            [Some(3), Some(0), Some(1800)],
            Attribute::Fire,
            ("Zombie", None),
        ),
        monster(
            (
                "Reed Dancer",
                "Pendulum Effect: You can destroy this card; add 1 \"Reed\" monster from your Deck to your hand.\nMonster Effect: This card can be treated as a Tuner.",
            ),
            ("Pendulum Effect Monster", "effect_pendulum"),
            [Some(5), Some(1700), Some(700)],
            Attribute::Wind,
            ("Warrior", None),
        ),
        spell(
            "Pond Call",
            "Add 1 \"Pond\" monster from your Deck to your hand, then, if you control no monsters, you can Special Summon it.",
            Some("Normal"),
            false,
        ),
        spell(
            "Marsh Rite",
            "This card can be used to Ritual Summon any \"Marsh\" Ritual Monster. Draw 1 card.",
            Some("Ritual"),
            false,
        ),
        spell(
            "Reed Field",
            "All WATER monsters gain 300 ATK. Once per turn, if a WATER monster is Normal Summoned: You can add 1 \"Reed\" card from your GY to your hand.",
            Some("Field"),
            false,
        ),
        spell(
            "Pond Snare",
            "When your opponent's monster declares an attack: Target 1 monster your opponent controls; destroy that target, then you can Special Summon 1 \"Pond Newt\" from your hand or Deck.",
            Some("Normal"),
            true,
        ),
        spell("Quiet Wall", "Negate the Summon of a monster(s), and if you do, destroy it.", Some("Counter"), true),
        spell("Bell & Candle, the Quiet Pair", "Draw 1 card, then discard 1 \"Bell\" card.", Some("Quick-Play"), false),
        monster(
            (
                "7 Reed Fish",
                "This card's name is treated as \"Reed Otter\" while in the hand. You can send 1 Fish monster from your Deck to the GY. You can add 1 \"Pond Newt\" from your Deck to your hand, or Special Summon 1 \"Pond Newt\" from your GY.",
            ),
            ("Flip Effect Monster", "effect"),
            [Some(3), Some(700), Some(100)],
            Attribute::Water,
            ("Fish", None),
        ),
        spell(
            "Marsh Draw",
            "Draw 2 cards. You cannot Special Summon monsters from the Extra Deck this turn, except Fairy monsters.",
            None,
            false,
        ),
        // Neither a monster, a Spell nor a Trap.
        monster(
            ("Pond Token", "A frog of the pond."),
            ("Token", "token"),
            [Some(1), Some(0), Some(0)],
            Attribute::Water,
            ("Aqua", None),
        ),
        Card {
            name: "Pond Skill".to_string(),
            type_name: "Skill Card".to_string(),
            frame_type: "skill".to_string(),
            description: "Once per Duel, during your Draw Phase.".to_string(),
            race: None,
            attribute: Attribute::Water,
            ..Card::default()
        },
    ]
}

/// The exporter's own source of numbers.
struct SplitMix(u64);

impl SplitMix {
    fn below(&mut self, n: u64) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        usize::try_from((z >> 1) % n).expect("a number below n")
    }
}

fn game(i: u64) -> TestGame {
    const FOES: [(&str, &str); 6] = [
        ("w1", "Moor Stags"),
        ("w2", "Tide Bells"),
        ("Fen Owls", "Fen Owls"),
        ("w3", "Dune Foxes"),
        ("w4", "Glass Moths"),
        ("w5", "Never Won"),
    ];
    let mut r = SplitMix(9_100 + i);
    let (opponent, name) = FOES[r.below(6)];
    let result = if opponent == "w5" { "L" } else { ["W", "W", "L", "L", "D", "W", "W"][r.below(7)] };
    let deck = [Some("d1"), Some("d1"), Some("d1"), Some("d2"), None][r.below(5)];
    let turn = ["FIRST", "SECOND"][r.below(2)];
    let game = 1 + r.below(3);
    let reason = if result == "L" { [Some("BRICK"), Some("TIME"), None][r.below(3)] } else { None };
    TestGame {
        game: i32::try_from(game).expect("a game"),
        reason: reason.map(str::to_string),
        ..logged((&format!("g{i}"), i), deck, (opponent, name), turn, result)
    }
}

/// One opponent always beaten, and one only ever drawn with.
fn settled(i: u64) -> TestGame {
    let turn = if i.is_multiple_of(2) { "FIRST" } else { "SECOND" };
    let id = format!("s{i}");
    if i < 20 {
        logged((&id, 100 + i), Some("d1"), ("w6", "Tame Hares"), turn, "W")
    } else {
        logged((&id, 100 + i), Some("d4"), ("w7", "Even Herons"), turn, "D")
    }
}

/// A game one of a match, with no reason said.
fn logged(
    (id, at): (&str, u64),
    deck: Option<&str>,
    (opponent, name): (&str, &str),
    turn: &str,
    result: &str,
) -> TestGame {
    TestGame {
        id: id.to_string(),
        at: i64::try_from(at).expect("a time"),
        deck_id: deck.map(str::to_string),
        opponent: opponent.to_string(),
        opponent_name: name.to_string(),
        turn: turn.to_string(),
        game: 1,
        result: result.to_string(),
        reason: None,
        key_cards: Vec::new(),
        minutes: None,
        note: String::new(),
        event_id: None,
        round: None,
        deck_print: None,
        source: None,
        opponent_cards: None,
        opening: None,
        by: None,
    }
}

/// What every study asks.
pub(crate) struct Library {
    pool: Vec<Card>,
    by_id: BTreeMap<i32, usize>,
    decks: Vec<DeckEntry>,
    history: BanlistHistory,
    docs: Vec<KnownDoc>,
    targets: Vec<EndBoard>,
    trust: FxTrust,
}

thread_local! {
    static LIBRARY: Rc<Library> = Rc::new(Library::new());
}

/// The one library of this thread.
pub(crate) fn library() -> Rc<Library> {
    LIBRARY.with(Rc::clone)
}

fn copies(all: &[(&str, usize)]) -> Vec<CardId> {
    let id = |name: &str| studied().iter().find(|c| c.name == name).expect("a made-up card").id;
    all.iter().flat_map(|(n, k)| std::iter::repeat_n(id(n), *k)).collect()
}

fn deck(id: &str, name: &str, [main, extra, side]: [Vec<CardId>; 3]) -> DeckEntry {
    DeckEntry {
        id: id.to_string(),
        name: name.to_string(),
        deck: Deck { main, extra, side },
        created_at: 0,
        updated_at: 0,
        notes: String::new(),
    }
}

fn decks() -> Vec<DeckEntry> {
    let mut main = copies(&[("Pond Newt", 2)]);
    main.push(CardId(OTHER_PRINTING));
    main.extend(copies(&[
        ("Pond Heron", 3),
        ("Pond Warden", 2),
        ("Reed Otter", 3),
        ("Pond Call", 1),
        ("Quiet Bell", 2),
        ("Marsh Tuner", 3),
        ("Marsh Lantern", 3),
        ("Reed Dancer", 2),
        ("Pond Snare", 3),
        ("Quiet Wall", 3),
        ("Bell & Candle, the Quiet Pair", 3),
        ("7 Reed Fish", 3),
        ("Reed Field", 3),
        ("Marsh Draw", 3),
    ]));
    let extra = copies(&[("Reed Knight", 1), ("Pond Twins", 2), ("Pond Gate", 2), ("Marsh Colossus", 1)]);
    let mut side = copies(&[("Marsh Rite", 2), ("Quiet Bell", 1), ("7 Reed Fish", 2)]);
    side.push(CardId(UNKNOWN));
    let mut marsh = copies(&[("Marsh Lantern", 19), ("Marsh Tuner", 21)]);
    marsh.extend([CardId(UNKNOWN); 3]);
    marsh.extend(copies(&[("Marsh Lantern", 1), ("Pond Gate", 1)]));
    let of = |extra: bool| fx_ref::cards().into_iter().filter(move |c| c.is_extra_deck() == extra).map(|c| c.id);
    vec![
        deck("d1", "Pond Study", [main, extra, side]),
        deck("d2", "Marsh List", [marsh, copies(&[("Marsh Colossus", 3)]), Vec::new()]),
        deck("d3", "Nothing Yet", [Vec::new(), Vec::new(), Vec::new()]),
        deck(
            "d4",
            "Example Deck",
            [of(false).take(20).flat_map(|id| [id, id]).collect(), of(true).take(6).collect(), Vec::new()],
        ),
    ]
}

fn history() -> BanlistHistory {
    let list = |title: &str, start: &str, end: Option<&str>, all: &[(&str, BanStatus)]| {
        let statuses = all.iter().map(|(n, s)| ((*n).to_string(), *s)).collect();
        LimitationList::new(Format::Tcg, title, start, end, statuses)
    };
    let lists = [
        list(
            "April 2030 Lists (TCG)",
            "2030-04-01",
            Some("2030-06-30"),
            &[
                ("Pond Call", BanStatus::Limited),
                ("Nobody's Card", BanStatus::Forbidden),
                ("quiet bell", BanStatus::SemiLimited),
            ],
        ),
        list(
            "July 2030 Lists (TCG)",
            "2030-07-01",
            None,
            &[
                ("Pond Newt", BanStatus::Forbidden),
                ("Quiet Bell", BanStatus::Unlimited),
                ("Reed Otter", BanStatus::Limited),
            ],
        ),
    ];
    BanlistHistory::new(Format::Tcg, &lists)
}

fn docs() -> Vec<KnownDoc> {
    const KINDS: [&str; 12] = [
        "GUIDE", "BOOK", "NOTES", "REPORTS", "EVIDENCE", "RUBRIC", "WEB", "LESSONS", "SOUL", "USER", "COURSE",
        "PLAYBOOK",
    ];
    let one = |(i, kind): (i64, &str)| KnownDoc {
        path: format!("ai/doc-{i}.md"),
        kind: kind.to_string(),
        scope: ["deck:d1", "web:w1", "ai"][usize::try_from(i % 3).expect("a place")].to_string(),
        title: format!("Document {i}"),
        bytes: 100 * i,
        updated: 7 * i,
    };
    (0..).zip(KINDS).map(one).collect()
}

fn targets() -> Vec<EndBoard> {
    let one = |id: &str, name: &str, all: &str| {
        let all: Element = json::parse(all).expect("conditions");
        goldfish_result::target(id, name, "d4", Some(&all), "person", 0).expect("a target")
    };
    vec![
        one("t0", "Two Examples", r#"[{"t":"controls","where":{"t":"name-has","word":"Example"},"n":2}]"#),
        one("t1", "A set card", r#"[{"t":"set","n":1}]"#),
    ]
}

impl Library {
    fn new() -> Self {
        let mut pool: Vec<Card> = studied().to_vec();
        for c in &mut pool {
            match c.name.as_str() {
                "Pond Newt" => c.alternate_ids = vec![c.id, CardId(OTHER_PRINTING)],
                "Pond Call" => {
                    c.tcg_ban_status = BanStatus::Limited;
                    c.ocg_ban_status = BanStatus::Forbidden;
                }
                "Quiet Bell" => c.tcg_ban_status = BanStatus::SemiLimited,
                "Pond Gate" => {
                    c.link_value = Some(2);
                    c.link_markers = vec!["Left".to_string(), "Right".to_string()];
                }
                "Reed Dancer" => c.pendulum_scale = Some(4),
                _ => {}
            }
        }
        pool.extend(fx_ref::cards());
        let mut by_id = BTreeMap::new();
        for (i, c) in pool.iter().enumerate() {
            for id in std::iter::once(&c.id).chain(&c.alternate_ids) {
                by_id.insert(id.0, i);
            }
        }
        // Some of the example deck's cards have no effect written, so are played as inert.
        let written = fx_ref::cards().into_iter().map(|c| c.id.0);
        let entries = written
            .filter(|c| *c != COLOSSUS && *c != TINKER)
            .map(|c| {
                let stands = (c == LAMP).then_some("warned");
                let entry = fx_ref::script_of(c).map_or_else(|| FxEntry::new(c), |s| goldfish::entry(s, stands));
                (c, entry)
            })
            .collect();
        let own: BTreeMap<i32, i32> = by_id.iter().map(|(code, i)| (*code, pool[*i].id.0)).collect();
        let trust =
            FxTrust::new(entries, FxPlayed::default(), Rc::new(move |c: i32| own.get(&c).copied().unwrap_or(c)));
        Self { pool, by_id, decks: decks(), history: history(), docs: docs(), targets: targets(), trust }
    }

    fn live(&self) -> Source {
        let seat = |(i, d): (usize, &DeckEntry)| SeatSetup {
            name: format!("Seat {i}"),
            main: d.deck.main.iter().map(|c| c.0).collect(),
            extra: d.deck.extra.iter().map(|c| c.0).collect(),
            deck_id: Some(d.id.clone()),
            deck_name: d.name.clone(),
        };
        let seats = self.decks.iter().take(2).enumerate().map(seat).collect();
        let header = DuelHeader { id: "live-1".to_string(), seed: 99, seats, ..DuelHeader::default() };
        let mut g = DuelGame::start(&header, 0).expect("a deal");
        for action in [DuelAction::Draw(Draw { seat: 0, n: 1 }), DuelAction::EndTurn] {
            g = g.act(&[action], Some(0), 0, false, None, &[]).expect("a move").game;
        }
        DuelFork::source(&g, 1, "self").expect("a view")
    }
}

impl GoldfishHost for Library {
    fn trust(&self) -> FxTrust {
        self.trust.clone()
    }

    fn doc(&self, deck: &str) -> GoldfishDoc {
        let targets = if deck == "d4" { self.targets.clone() } else { Vec::new() };
        GoldfishDoc { version: goldfish_result::VERSION, deck: deck.to_string(), targets, results: Vec::new() }
    }

    fn default_hands(&self) -> i32 {
        7
    }
}

impl WorldKnowledge for Library {
    fn list(&self, scope: Option<&str>) -> Vec<KnownDoc> {
        self.docs.iter().filter(|d| scope.is_none_or(|s| s == d.scope)).cloned().collect()
    }

    fn read(&self, path: &str, from: i32) -> Option<(KnownDoc, WorldPage)> {
        let doc = self.docs.iter().find(|d| d.path == path)?;
        let words = format!("The words of {}. ", doc.title).repeat(12);
        Some((doc.clone(), WorldPage::of(&words, from, 200)))
    }

    fn search(&self, q: &str, scope: Option<&str>, limit: i32) -> Vec<KnownHit> {
        let hit = |d: KnownDoc| KnownHit { offset: d.bytes, line: format!("a line of {}", d.title), doc: d };
        let found = self.list(scope).into_iter().filter(|d| d.title.contains(q));
        found.take(usize::try_from(limit).unwrap_or(0)).map(hit).collect()
    }
}

impl WorldHost for Library {
    fn card_by_id(&self, id: i32) -> Option<&Card> {
        self.by_id.get(&id).map(|i| &self.pool[*i])
    }

    fn card_named(&self, name: &str) -> Option<&Card> {
        self.pool.iter().find(|c| kotlin::equals_ignore_case(&c.name, kotlin::trim(name)))
    }

    fn search(&self, query: &str, limit: i32) -> Vec<&Card> {
        let q = kotlin::lowercase(query);
        let found = self.pool.iter().filter(|c| kotlin::lowercase(&c.name).contains(&q));
        found.take(usize::try_from(limit).expect("a limit")).collect()
    }

    fn deck(&self, id: Option<&str>) -> Option<DeckEntry> {
        self.decks.iter().find(|d| d.id == id.unwrap_or("d1")).cloned()
    }

    fn decks(&self) -> Vec<DeckEntry> {
        self.decks.clone()
    }

    fn pool(&self) -> &[Card] {
        &self.pool
    }

    fn groups(&self, deck: &str) -> Vec<(String, Vec<i32>)> {
        if deck != "d1" {
            return Vec::new();
        }
        let group = |name: &str, cards: &[&str], more: &[i32]| {
            let all: Vec<(&str, usize)> = cards.iter().map(|c| (*c, 1)).collect();
            (name.to_string(), copies(&all).iter().map(|c| c.0).chain(more.iter().copied()).collect())
        };
        vec![
            group("Starters", &["Pond Newt", "Pond Call"], &[OTHER_PRINTING]),
            group("Hand traps", &["Quiet Bell"], &[]),
            group("Extenders", &["Pond Heron", "Reed Otter", "Marsh Colossus"], &[]),
            group("Bricks", &["Pond Warden", "Marsh Rite"], &[UNKNOWN]),
            group("Rest", &["Reed Field"], &[]),
        ]
    }

    fn games(&self, _: Option<&str>) -> Vec<TestGame> {
        (0..64).map(game).chain((0..21).map(settled)).collect()
    }

    fn combos(&self, deck: &str) -> Vec<Combo> {
        let combo = |id: &str, name: &str, needs: &[&str], steps: &[&str], notes: &str| Combo {
            id: id.to_string(),
            name: name.to_string(),
            deck_id: Some(deck.to_string()),
            needs: needs.iter().map(ToString::to_string).collect(),
            steps: steps.iter().map(ToString::to_string).collect(),
            notes: notes.to_string(),
            created: 0,
        };
        match deck {
            "d1" => vec![
                combo("c1", "Newt line", &["Pond Newt", "Pond Heron"], &["s h1 m1"], "a note"),
                combo("c2", "Two starters", &["Starters", "Starters"], &[], ""),
                combo("c3", "Any reed", &["any(Reed Otter, Reed Dancer)", "Extenders"], &[], ""),
            ],
            "d4" => vec![combo("e1", "Scout alone", &["Example Scout"], &["summon Example Scout to m1"], "")],
            _ => Vec::new(),
        }
    }

    fn field(&self, deck: Option<&str>) -> Vec<(String, i32)> {
        let all = [("w1", 30), ("w2", 25), ("Fen Owls", 20), ("w9", 10)];
        if deck == Some("d1") { all.iter().map(|(k, n)| ((*k).to_string(), *n)).collect() } else { Vec::new() }
    }

    fn file(&self, path: &str) -> Option<String> {
        let line = |i: i32| format!("line {i} of the plan, and a few words more to fill it out");
        match path {
            "lib/odds.js" => Some("var lib = 1;".to_string()),
            "notes/plan.md" => Some((0..4000).map(line).collect::<Vec<_>>().join("\n")),
            _ => None,
        }
    }

    fn banlists(&self, region: Format) -> Option<&BanlistHistory> {
        (region == Format::Tcg).then_some(&self.history)
    }

    fn today(&self) -> Option<String> {
        Some("2030-08-02".to_string())
    }

    fn now(&self) -> i64 {
        1_000
    }

    fn live_duel(&self) -> Option<Source> {
        Some(self.live())
    }

    fn knowledge(&self) -> Option<&dyn WorldKnowledge> {
        Some(self)
    }

    fn goldfish(&self) -> Option<&dyn GoldfishHost> {
        Some(self)
    }
}
