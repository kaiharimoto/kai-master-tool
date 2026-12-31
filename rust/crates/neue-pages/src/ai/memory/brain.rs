//! What Ai knows of a deck, and how (`BrainPane`): every entry of its playbook and guide with how it is known in a word,
//! worked out from what is kept each time it is opened and never written down. Only checked is proven.

use std::sync::Arc;

use neue_core::ai::brain::brain_checks;
use neue_core::ai::brain::brain_items::{self, BrainItem, BrainState, Known};
use neue_core::ai::brain::insight::hypotheses::Hypothesis;
use neue_core::ai::evidence::ledger;
use neue_core::ai::lint::claim::{self, Claim};
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::playbook::playbook;
use neue_core::duel::effects::fx_asks::{self, FxAsked};
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_profile::DataRoot;
use skia_safe::textlayout::TextAlign;

use super::super::again::Again;
use super::super::lazy::Lazy;
use super::on_disk;
use super::ruled::Rulebook;
use super::sleep::Sleeping;
use super::supported;
use crate::effects;
use crate::parts::{self, Writing};
use crate::shell::App;
use crate::tools::files;
use crate::work::{Came, Work};

/// Under this many dp the pane is a phone's.
const NARROW: f32 = 640.0;

/// The least of the list, in dp, that stands under what is over it.
const LEAST_LIST: f32 = 60.0;
/// The box the entries scroll in.
pub(super) const ITEMS: &str = "scroll:dialog:memory:items";
/// An entry marked wrong, by its id.
pub(super) const AGAIN: &str = "ai:again:";
/// What the person has asked an effect for (`FxAsks`).
const ASKED: &str = "effects/asked.json";

/// What is known of a deck, read away from the window.
pub(super) struct Brain {
    deck: String,
    /// Sleep on it; none where this app has none.
    pub sleep: Option<Sleeping>,
    /// The rules made of Ai's mistakes on it.
    pub ruled: Rulebook,
    /// What the person's later games bore out, and what came of adding one.
    supported: Vec<Hypothesis>,
    added: Option<String>,
    items: Option<Result<Vec<BrainItem>, String>>,
    /// An entry is being marked wrong, over this.
    marking: bool,
    work: Option<Work<Result<Vec<BrainItem>, String>>>,
    list: Lazy,
}

/// The prints the deck in the builder stands under, or none when that cannot be said (`printsNow`).
fn prints(app: &App, deck: &str) -> Vec<String> {
    let of = &app.builder;
    if of.deck_id.as_deref() != Some(deck) || of.dirty || of.deck.main.is_empty() {
        return Vec::new();
    }
    let on: &Deck = &of.deck;
    let find = |id: CardId| of.cards.by_id(id);
    vec![ledger::fingerprint(on, Some(&find)), ledger::fingerprint_v1(on)]
}

/// `brainItems(deck)`: its playbook and its guide, each entry with how it is known.
fn items(root: &DataRoot, deck: &str, prints: &[String], pool: &Arc<CardIndex>) -> Result<Vec<BrainItem>, String> {
    let book = playbook::read(on_disk(root, &playbook::path(deck))?.as_deref(), deck)
        .ok_or_else(|| "its playbook does not read".to_string())?;
    let guide = on_disk(root, &ai_memory::path(MemoryKind::Guide, Some(deck)))?;
    let guide = guide.map(|text| ai_memory::parse(&text).entries).unwrap_or_default();
    let proofs = ledger::read(on_disk(root, &ledger::path(deck))?.as_deref());
    let checks = brain_checks::read(on_disk(root, &brain_checks::path(deck))?.as_deref());
    let kit = effects::kit(Some(root), pool);
    let asked = root.read(ASKED).ok().and_then(|bytes| String::from_utf8(bytes).ok());
    let asked = FxAsked::decode(asked.as_deref());
    let ai_scripts = |cards: &[i32]| {
        let through =
            |code: &&i32| fx_asks::by_profile(asked.of(kit.canonical(**code))) && !kit.trust.played_by_you(**code);
        let name = |code: &i32| pool.by_id(CardId(*code)).map_or_else(|| format!("#{code}"), |card| card.name.clone());
        cards.iter().filter(through).map(name).collect()
    };
    let inert = |name: &str| pool.by_name(name).is_some_and(|card| kit.inert(card.id.0));
    let known = Known { prints, checks: &checks, ai_scripts: &ai_scripts, inert: &inert };
    Ok(brain_items::of(&book, &known).into_iter().chain(brain_items::guide(&guide, &proofs)).collect())
}

impl Brain {
    /// What is known of `deck`, being read.
    pub fn of(app: &App, deck: &str) -> Self {
        let (own, sleep) = (deck.to_string(), Sleeping::of(app, deck));
        let (supported, ruled) = (supported::of(app, deck), Rulebook::of(app, deck));
        let mut brain = Brain {
            deck: own,
            sleep,
            ruled,
            supported,
            added: None,
            items: None,
            marking: false,
            work: None,
            list: Lazy::default(),
        };
        brain.look(app);
        brain
    }

    /// Everything known read again; what was read before stands until it has come.
    fn look(&mut self, app: &App) {
        let deck = self.deck.as_str();
        let Some(root) = app.folder.clone() else {
            self.items = Some(Ok(Vec::new()));
            return;
        };
        let (deck, prints, pool) = (deck.to_string(), prints(app, deck), app.builder.cards.clone());
        let work = Work::begin("What Ai knows", app.waker.clone(), move |_, tell| {
            tell.say(items(&root, &deck, &prints, &pool));
        });
        match work {
            Ok(work) => self.work = Some(work),
            Err(why) => self.items = Some(Err(why)),
        }
    }

    /// The person adds the hypothesis `id` to the playbook.
    pub fn adds(&mut self, app: &App, id: &str) {
        self.added = Some(supported::add(app, &self.deck, id).unwrap_or_else(|why| why));
        self.supported = supported::of(app, &self.deck);
        self.look(app);
    }

    /// What was read taken. Whether anything was.
    pub fn hears(&mut self, app: &App) -> bool {
        // Heard again once what was open over this has closed: a rule may have been made there.
        let marked = std::mem::take(&mut self.marking);
        if marked {
            self.ruled.look(app);
        }
        let (slept, moved) = self.sleep.as_mut().map_or((false, false), Sleeping::hears);
        if moved {
            self.look(app);
        }
        let Some(came) = self.work.as_ref().and_then(Work::next) else { return slept || marked };
        self.items = Some(match came {
            Came::Found(items) => items,
            Came::Died(why) => Err(why),
            Came::Over => Err("the reading of it ended early".to_string()),
        });
        self.work = None;
        true
    }

    pub fn scrolled(&self, pixels: f32) -> bool {
        self.list.scrolled(pixels)
    }

    /// What Ai wrote under `id`, to be marked wrong: what it says, and where it stands.
    fn wrote(&self, app: &App, id: &str) -> Option<(Claim, String)> {
        if let Some(entry) = id.strip_prefix("p:") {
            let book = files::playbook(app, &self.deck)?;
            return Some((claim::of_play(book.entry(entry)?, false), format!("playbook:{entry}")));
        }
        let guide = files::read(app, &ai_memory::path(MemoryKind::Guide, Some(&self.deck)))?;
        let entry = ai_memory::parse(&guide).entries.into_iter().find(|e| brain_items::guide_id(e) == id)?;
        Some((claim::of_words(vec![entry], Vec::new()), "guide-notes".into()))
    }

    /// The person marks the entry `id` wrong.
    pub fn never_again(&mut self, app: &mut App, id: &str) {
        match self.wrote(app, id) {
            Some((claim, place)) => {
                let dialog = Again::new(app, &self.deck, claim, &place);
                app.open_dialog(dialog);
                self.marking = true;
            }
            None => app.note("It has changed since: open the deck\u{2019}s knowledge again."),
        }
    }

    /// An entry: how it is known, what it is, and why it stands so.
    fn row(kit: &Kit, of: &BrainItem) -> Node {
        let checked = of.state == BrainState::Checked;
        let title = kit.nu_text(&of.title, Role::Text, kit.colors.ink, Some(2), TextAlign::Left);
        let mut head = vec![kit.label(of.state.word(), !checked), title.weighted(1.0, true)];
        // What the person said themselves is no mistake of Ai's.
        if of.source != brain_items::PERSON {
            let press = Press::new(format!("{AGAIN}{}", of.id));
            head.push(kit.action("Never again", ActionStyle::default()).pressing(press));
        }
        let mut why = format!("{} \u{b7} {}", of.layer, of.kind);
        if !kotlin::is_blank(&of.why) {
            why.push_str(&format!(" \u{b7} {}", of.why));
        }
        if !kotlin::is_blank(of.source) {
            why.push_str(&format!(" \u{b7} {}'s word", of.source));
        }
        Node::column(0, Bias::START, vec![Node::row(kit.px(8.0), Bias::CENTER, head), kit.label(&why, true)])
    }

    /// It in `size` pixels.
    pub fn draw(&self, kit: &Kit, app: &App, (width, height): (i32, i32), writing: Option<&Writing>) -> Node {
        let name = app.assistant();
        let said = |words: &str| kit.words(words, false, true).with(Modifier::HeightIn(height, INFINITY));
        let items = match &self.items {
            None => return said("Reading\u{2026}"),
            Some(Err(why)) => return kit.words(&format!("What it knows cannot be read: {why}"), false, false),
            Some(Ok(items)) if items.is_empty() && !self.ruled.some() => {
                return said("Nothing learned about this deck yet.");
            }
            Some(Ok(items)) => items,
        };
        let counts = brain_items::count(items);
        let of = BrainState::ENTRIES.into_iter().filter(|state| counts.of(*state) > 0);
        let of: Vec<String> = of.map(|state| format!("{} {}", counts.of(state), state.word())).collect();
        let about = format!(
            "Only checked is proven: a run of the app proved it on the deck as it is. Said is {name}'s or a source's word."
        );
        let narrow = parts::under(kit, width, NARROW);
        let over = || {
            let mut parts = vec![kit.label(&of.join(" \u{b7} "), false), kit.words(&about, false, true)];
            // Every window with a deck to know of has Sleep: one with no folder reads nothing here.
            parts.extend(self.sleep.iter().flat_map(|sleep| sleep.draw(kit, app, writing)));
            parts.extend(self.ruled.over(kit));
            parts.extend(self.added.iter().map(|words| kit.words(words, false, false)));
            parts.extend(self.supported.iter().map(|of| supported::row(kit, of)));
            parts
        };
        let reviewed = self.sleep.as_ref().and_then(Sleeping::reviewed);
        let ruled = self.ruled.shown();
        let rows = reviewed.map_or(items.len(), |record| record.ops.len() + 1);
        let rows = if ruled { self.ruled.rows() } else { rows };
        let row = |at: usize| match reviewed {
            _ if ruled => self.ruled.row(kit, name, at),
            Some(record) => Sleeping::row(kit, record, at),
            None => Brain::row(kit, &items[at]),
        };
        let mut parts = over();
        let within = Constraints { min_height: 0, max_height: INFINITY, ..Constraints::up_to(width, 0) };
        let gap = kit.px(10.0);
        let taken: i32 = parts.iter().map(|part| measure(part, within).bounds.height + gap).sum();
        // On a narrow or a low window what stands over the list goes with it as it scrolls, or nothing of the list would be in
        // sight.
        if narrow || height - taken < kit.px(LEAST_LIST) {
            let head = || Node::column(kit.px(10.0), Bias::START, over());
            let all = |at: usize| at.checked_sub(1).map_or_else(head, row);
            return self.list.draw((kit, ITEMS), (width, height), (rows + 1, kit.px(8.0)), all);
        }
        let size = (width, height - taken);
        parts.push(self.list.draw((kit, ITEMS), size, (rows, kit.px(8.0)), row));
        Node::column(gap, Bias::START, parts)
    }
}
