//! A playbook's entries measured by running them (`AiBrainTools.measure`): a decision by the search at moments of the person's
//! kept replays, a card held to the card and the role it claims, a line's reach on real hands and what the Mapper keeps of its
//! board, a ruling's position played. Nothing is written here. Asked on a thread of its own.

use std::rc::Rc;
use std::time::{Duration, Instant};

use neue_core::ai::brain::brain_checks::BrainCheck;
use neue_core::ai::brain::brain_items::BrainState;
use neue_core::ai::brain::card_check::{self, Reading};
use neue_core::ai::brain::starter_role::{self, Table};
use neue_core::ai::brain::{decision_check, ruling_check};
use neue_core::ai::playbook::line_reach::{self, Ran, Reading as Reach, Verdict};
use neue_core::ai::playbook::mapper_corroboration::{self, Found, Of};
use neue_core::ai::playbook::playbook::{Going, Kind, Play, line_print};
use neue_core::ai::playbook::{line_check, line_reach::seed};
use neue_core::duel::coach::judge::{self, Judge};
use neue_core::duel::effects::fx_library;
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelRecord};
use neue_core::duel::mapper::board_library::{BoardEntry, BoardLibrary};
use neue_core::duel::mapper::board_read::{BoardCards, BoardTraits};
use neue_core::duel::mapper::{mapper, mapper_files};
use neue_core::duel::search::search_player::Strength;
use neue_core::duel::search::search_version::SearchVersion;
use neue_core::duel::search::search_words;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config};
use neue_core::kotlinx_class;
use neue_core::model::card::CardId;
use neue_core::model::card_identity;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_profile::DataRoot;

use crate::library::now;
use crate::pages::duel::reviews::prior_of;
use crate::work::Asked;

/// What entries were found to be: the words said of each, and the records to keep.
#[derive(Default)]
pub(crate) struct Measured {
    pub said: Vec<String>,
    pub records: Vec<BrainCheck>,
}

impl Measured {
    /// One entry's reading said and recorded.
    fn put(&mut self, p: &Play, kind: &str, on: &str, r: Reading) -> &mut BrainCheck {
        self.said.push(format!("{}: {} \u{2014} {}", p.id, r.state.word(), r.why));
        self.records.push(record(p, kind, on, r.state, r.why));
        self.records.last_mut().expect("the one just put")
    }

    pub fn add(&mut self, more: Self) {
        self.said.extend(more.said);
        self.records.extend(more.records);
    }
}

pub(crate) fn record(p: &Play, kind: &str, on: &str, state: BrainState, why: String) -> BrainCheck {
    BrainCheck {
        item: format!("p:{}", p.id),
        kind: kind.into(),
        print: line_print(p),
        deck: on.into(),
        state: state.word().into(),
        why,
        at: now(),
        seed: None,
        followed: None,
        decided: None,
        library: String::new(),
        cards: Vec::new(),
    }
}

/// What entries are measured with, handed to the thread.
pub(crate) struct Bench {
    pub root: Option<DataRoot>,
    /// The deck by its id, its cards, and those as the goldfish takes them; none when no deck of that id is kept.
    pub id: String,
    pub deck: Option<(Deck, GoldfishDeck)>,
    /// How long its lines and its rulings' positions may take between them.
    pub seconds: i32,
    pub version: SearchVersion,
    /// The field's interaction, each card with its chance.
    pub chances: Vec<(i32, f64)>,
}

fn of(entries: &[Play], kind: Kind) -> Vec<&Play> {
    entries.iter().filter(|p| p.kind == kind).collect()
}

impl Bench {
    fn text(&self, path: &str) -> Option<String> {
        String::from_utf8(self.root.as_ref()?.read(&format!("{}/{path}", fx_library::FOLDER)).ok()?).ok()
    }

    /// The entries but the matchups, which the person's own games measure: decisions, rulings, cards and lines, in that order.
    pub fn measure(
        &self,
        entries: &[Play],
        kit: &GoldfishKit,
        pool: &CardIndex,
        stop: &Asked,
    ) -> Result<[Measured; 2], String> {
        let mut out = Measured::default();
        let decisions = of(entries, Kind::Decision);
        if !decisions.is_empty() {
            self.decisions(&decisions, kit, stop, &mut out)?;
        }
        let (positioned, rest): (Vec<&Play>, Vec<&Play>) =
            of(entries, Kind::Ruling).into_iter().partition(|p| ruling_check::has_position(p));
        for p in rest {
            out.put(p, "ruling", "", ruling_check::read(p, None));
        }
        self.cards(&of(entries, Kind::Card), kit, pool, &mut out);
        // The matchups' readings stand between these and what the engine runs.
        let mut run = Measured::default();
        let lines = of(entries, Kind::Line);
        if lines.is_empty() && positioned.is_empty() {
            return Ok([out, run]);
        }
        let Some((_, deck)) = &self.deck else {
            run.said.push(format!("No saved deck {}.", self.id));
            return Ok([out, run]);
        };
        let by_name = |name: &str| pool.by_name(name).map(|c| c.id.0);
        let until = Instant::now() + Duration::from_secs(u64::try_from(self.seconds).unwrap_or(0));
        let ran = |p: &Play, hands: i32, cancelled: &dyn Fn() -> bool| {
            let seed = seed(&deck.fingerprint, &format!("p:{}", p.id));
            line_reach::run(p, deck, kit, &by_name, seed, hands, line_check::BUDGET, cancelled)
        };
        let late = || stop.stopped() || Instant::now() > until;
        let read: Vec<(&Play, Reach)> =
            lines.into_iter().map(|p| (p, ran(p, line_reach::hands_for(p), &late))).collect();
        for p in positioned {
            let r = ruling_check::read(p, Some(&ran(p, line_reach::HANDS, &late)));
            let mut played: Vec<i32> = Vec::new();
            for code in p.all_cards().iter().filter_map(|n| by_name(n)) {
                if !played.contains(&code) {
                    played.push(code);
                }
            }
            let kept = run.put(p, "ruling", &deck.fingerprint, r);
            kept.seed = Some(seed(&deck.fingerprint, &kept.item));
            kept.cards = played;
        }
        let scripts = mapper::scripts(deck, kit);
        let libraries = [true, false]
            .map(|first| self.text(&mapper_files::library(&self.id, first)).and_then(|text| boards(&text)));
        let [first, second] = &libraries;
        let of = Of {
            main: &deck.main,
            extra: &deck.extra,
            kit,
            by_name: &by_name,
            deck_print: &deck.fingerprint,
            scripts: &scripts,
        };
        for (p, r) in read {
            let library = if p.going == Going::Second { second } else { first };
            let found = library.as_ref().and_then(|library| mapper_corroboration::find(p, &of, library));
            line(p, &r, found.as_ref(), (&deck.fingerprint, &scripts), pool, &mut run);
        }
        Ok([out, run])
    }

    /// Each decision judged at the moments found in the person's kept replays of the deck, by the search in use at Fast.
    fn decisions(
        &self,
        decisions: &[&Play],
        kit: &GoldfishKit,
        stop: &Asked,
        out: &mut Measured,
    ) -> Result<(), String> {
        let records = self.replays();
        let print = self.deck.as_ref().map(|(_, d)| d.fingerprint.clone()).unwrap_or_default();
        let prior = prior_of(self.chances.clone());
        for p in decisions {
            let seed = seed(if print.is_empty() { &self.id } else { &print }, &format!("p:{}", p.id));
            let mut judge = |game: &DuelGame, d: &_| {
                let stop = stop.clone();
                let words = |root: &_, s: &_, seat| {
                    search_words::root(root, s, seat, &kit.catalog, Some(kit), game.header.seed)
                };
                let with = Judge {
                    kit,
                    prior: &prior,
                    version: &self.version,
                    strength: Strength::Fast,
                    words: &words,
                    line_words: &|_| Vec::new(),
                    cancelled: Rc::new(move || stop.stopped()),
                };
                judge::judge(game, d, &with)
            };
            let cancelled = || stop.stopped();
            let r = decision_check::run(p, &self.id, &records, &kit.catalog, seed, &mut judge, &cancelled)
                .map_err(|thrown| thrown.what.to_string())?;
            let counts = [r.within, r.judged].map(|n| i32::try_from(n).ok());
            let kept = out.put(p, "decision", &print, Reading { state: r.state, why: r.why });
            kept.seed = Some(seed);
            [kept.followed, kept.decided] = counts;
        }
        Ok(())
    }

    fn replays(&self) -> Vec<(String, DuelRecord)> {
        replays(self.root.as_ref())
    }

    /// Each card entry held to the card, to the deck, and to the role it claims.
    fn cards(&self, entries: &[&Play], kit: &GoldfishKit, pool: &CardIndex, out: &mut Measured) {
        let by_id = |id| pool.by_id(id);
        let held = self.deck.as_ref().map(|(d, _)| {
            let all: Vec<CardId> = d.main.iter().chain(&d.extra).chain(&d.side).copied().collect();
            card_identity::distinct(&all, by_id)
        });
        let held = held.unwrap_or_default();
        let holds =
            |name: &str| pool.by_name(name).is_some_and(|c| held.contains(&card_identity::canonical(c.id, by_id)));
        for p in entries {
            let Some(shown) = card_check::read(p, &|n| pool.by_name(n).is_some(), &holds) else { continue };
            let role = if shown.state == BrainState::Shown { self.role(p, kit, pool) } else { None };
            // A role read off the starter table holds for this version of the deck only; the card's facts for any.
            let on = self.deck.as_ref().filter(|_| role.is_some()).map(|(_, d)| d.fingerprint.as_str());
            out.put(p, "card", on.unwrap_or_default(), role.unwrap_or(shown));
        }
    }

    /// `roleOf(p, …)`: the role it claims read off the deck's starter table; none when it claims none or nothing measures it.
    fn role(&self, p: &Play, kit: &GoldfishKit, pool: &CardIndex) -> Option<Reading> {
        let role = starter_role::claimed(p)?;
        let (_, d) = self.deck.as_ref()?;
        let card = kit.canonical(pool.by_name(p.cards.first()?)?.id.0);
        let shown = |why: String| Some(Reading { state: BrainState::Shown, why });
        let path = mapper_files::starters(&self.id, p.going != Going::Second);
        let Some(table) = self.text(&path).and_then(|text| mapper_files::decode_starters(&text)) else {
            let why = "the deck holds it; map its starters (the Mapper) to measure it as";
            return shown(format!("{why} {}", role.word()));
        };
        if table.adopted(&d.also, &d.fingerprint).stale(&d.fingerprint, &mapper::scripts(d, kit)) {
            let why = "the deck holds it; its starter table is of another version of the deck or its effects \u{2014} map \
                       its starters again to measure it as";
            return shown(format!("{why} {}", role.word()));
        }
        let name = |code: i32| named(pool, code);
        let mut unwritten: Vec<i32> = Vec::new();
        for code in d.main.iter().chain(&d.extra).map(|c| kit.canonical(*c)) {
            if !unwritten.contains(&code) && (kit.inert(code) || !kit.trust.open_warnings(code).is_empty()) {
                unwritten.push(code);
            }
        }
        let unwritten: Vec<String> = unwritten.into_iter().map(name).collect();
        let table = Table { rows: &table.rows, stopped: table.stopped, pairs: table.pairs };
        starter_role::measure(card, role, table, &name, &unwritten)
    }
}

kotlinx_class! {
    /// The cards of a board as the Mapper's file has them, but what a line's end is not held to.
    #[derive(Debug, Clone, PartialEq, Default)]
    struct KeptCards {
        "monsters" => monsters: Vec<i32> = Vec::new(),
        "setMonsters" => set_monsters: Vec<i32> = Vec::new(),
        "spells" => spells: Vec<i32> = Vec::new(),
        "set" => set: Vec<i32> = Vec::new(),
        "hand" => hand: Vec<i32> = Vec::new(),
        "gy" => gy: Vec<i32> = Vec::new(),
        "banished" => banished: Vec<i32> = Vec::new(),
        "under" => under: Vec<String> = Vec::new(),
    }
}

kotlinx_class! {
    /// One of its boards.
    #[derive(Debug, Clone, PartialEq)]
    struct KeptBoard {
        "key" => key: String,
        "cards" => cards: KeptCards,
        "starters" => starters: Vec<Vec<i32>> = Vec::new(),
        "stale" => stale: bool = false,
    }
}

kotlinx_class! {
    /// The Mapper's library of a deck as a line is looked up in it: its whole file is read with its page (R7.5).
    #[derive(Debug, Clone, PartialEq)]
    struct KeptLibrary {
        "deck" => deck: String = String::new(),
        "library" => library: String = String::new(),
        "boards" => boards: Vec<KeptBoard> = Vec::new(),
    }
}

/// `BoardLibrary.decode(text)`, for its boards and what reached each.
fn boards(text: &str) -> Option<BoardLibrary> {
    let kept: KeptLibrary = kotlinx::decode(text, &Config { ignore_unknown_keys: true, ..Config::DEFAULT }).ok()?;
    let board = |b: KeptBoard| BoardEntry {
        key: b.key,
        cards: BoardCards {
            monsters: b.cards.monsters,
            set_monsters: b.cards.set_monsters,
            spells: b.cards.spells,
            set: b.cards.set,
            hand: b.cards.hand,
            gy: b.cards.gy,
            banished: b.cards.banished,
            under: b.cards.under,
            ..BoardCards::default()
        },
        traits: BoardTraits::default(),
        lines: Vec::new(),
        starters: b.starters,
        found: 0,
        run: 0,
        stale: b.stale,
    };
    let boards = kept.boards.into_iter().map(board).collect();
    Some(BoardLibrary { deck: kept.deck, library: kept.library, boards, ..BoardLibrary::default() })
}

/// The person's kept replays, by their ids.
pub(crate) fn replays(root: Option<&DataRoot>) -> Vec<(String, DuelRecord)> {
    let Some(root) = root else { return Vec::new() };
    let mut names = root.list("duel/replays").unwrap_or_default();
    names.sort();
    let one = |name: String| {
        let text = String::from_utf8(root.read(&format!("duel/replays/{name}")).ok()?).ok()?;
        Some((name.strip_suffix(".json")?.to_string(), DuelCodec::decode(&text)?))
    };
    names.into_iter().filter_map(one).collect()
}

fn named(pool: &CardIndex, code: i32) -> String {
    pool.by_id(CardId(code)).map_or_else(|| format!("#{code}"), |c| c.name.clone())
}

/// A line's reach said, and what it is recorded as; too few hands decided to say a rate is no record, unless the Mapper gets
/// there from its needs.
fn line(p: &Play, r: &Reach, found: Option<&Found>, on: (&str, &str), pool: &CardIndex, out: &mut Measured) {
    let (print, scripts) = on;
    let also = found.map(|f| {
        let from = f.starter.iter().map(|c| named(pool, *c)).collect::<Vec<_>>().join(" + ");
        format!("; the Mapper reaches its board from {from}")
    });
    let also = also.unwrap_or_default();
    match r {
        Reach::Uncheckable { why, .. } => {
            out.said.push(format!("{}: uncheckable \u{2014} {why}{also}", p.id));
            out.records.push(record(p, "line", print, BrainState::Uncheckable, why.clone()));
        }
        Reach::Ran(r) => {
            let conditional = line_reach::conditional(p);
            let words = line_reach::words(r, conditional);
            out.said.push(format!("{}: {words}{also}", p.id));
            let claimed = line_reach::claim(p);
            let Some(state) = reached(r, claimed, conditional, found.is_some()) else { return };
            let claims =
                claimed.map(|c| format!("claims {} %; ", kotlin::round_to_long(c * 100.0))).unwrap_or_default();
            let kept = record(p, "line", print, state, format!("{claims}{words}{also}"));
            let seed = Some(seed(print, &kept.item));
            let decided = Some(r.decided());
            out.records.push(BrainCheck { seed, followed: Some(r.followed), decided, library: scripts.into(), ..kept });
        }
    }
}

/// What a line's hands say of it. "Verified" is never said here: the run that follows it alone says so.
fn reached(r: &Ran, claimed: Option<f64>, conditional: bool, found: bool) -> Option<BrainState> {
    let judged = claimed.and_then(|c| line_reach::judge_claim(r, c));
    match judged.unwrap_or_else(|| line_reach::verdict(r, conditional)) {
        Verdict::Contradicted => Some(BrainState::Contradicted),
        Verdict::TooFew if !found => None,
        _ => Some(BrainState::Measured),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::ai::playbook::playbook::Step;
    use neue_core::duel::effects::fx_ref;
    use neue_core::duel::search::ladder::bench;

    /// B689: a ruling's position had no clock, where a line has a minute.
    #[test]
    fn a_rulings_position_is_played_on_the_lines_clock() {
        let kit = bench::kit();
        let pool = CardIndex::build(fx_ref::cards());
        let scout = pool.by_id(CardId(fx_ref::SCOUT)).expect("a card").name.clone();
        let ruling = Play {
            needs: vec![scout.clone()],
            steps: vec![Step { card: scout.clone(), action: "Normal Summon".into(), result: String::new() }],
            end_board: format!("{scout} on the field"),
            ..Play::new("ruling-1", Kind::Ruling, "It may be Summoned")
        };
        let mut main = vec![fx_ref::SCOUT; 3];
        main.extend(bench::decks()[0].main.iter().filter(|c| **c != fx_ref::SCOUT));
        let read = |seconds| {
            let deck = Some((Deck::default(), GoldfishDeck::new(main.clone(), Vec::new())));
            let version = SearchVersion::new(0);
            let bench = Bench { root: None, id: "d1".into(), deck, seconds, version, chances: Vec::new() };
            let [_, run] =
                bench.measure(std::slice::from_ref(&ruling), &kit, &pool, &Asked::default()).expect("measured");
            run.records.into_iter().next().expect("a record")
        };
        let whole = read(line_check::SECONDS);
        assert_eq!(whole.state, "checked", "{}", whole.why);
        let late = read(0);
        assert_eq!(late.state, "said", "{}", late.why);
        assert!(late.why.contains("too few hands of its position decided to say (0 of 40)"), "{}", late.why);
    }
}
