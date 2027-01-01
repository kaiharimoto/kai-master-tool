//! A deck's versions in a dialog (`VersionsDialog.kt`): when each was saved, what changed from the one before it by card,
//! and the way to put one back on the builder, as one step of undo. A duplicate says where it came from.
//!
//! The games played at each version are Prep's to count (`MatchupLedger`, R7.5), so nothing is said of them here yet.

use std::collections::HashMap;

use neue_core::deck::deck_versions::{self, DeckVersion};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::prep::matchup_ledger::{self, ByVersion};
use neue_core::prep::test_stats::Rate;
use neue_core::stored::generated::TestGame;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use crate::builder::BuilderState;
use crate::library;
use crate::prep::{self, Prep};
use crate::shell::{After, App, Dialog, PageId};
use crate::webs::Webs;

/// What putting a version back is called: `versions:back:<print>`.
/// What is said of the games with no print: nothing says what was played.
pub const BEFORE: &str = "from before Neue kept your lists";
/// What is said of those whose print is no kept version's: a list that was never saved, or a deck sided by an older app (B1802).
pub const NOT_KEPT: &str = "with a list Neue has not kept";

const BACK: &str = "versions:back:";
const CLOSE: &str = "versions:close";
/// How many changes a version says before it says how many more there are.
const MOST: usize = 5;

const APART: &str = "Each version's games are its own, against whatever opponents came up: a difference says most when \
                     both were played against the same field.";

/// The dialog, on what it read as it opened.
pub struct Versions {
    id: String,
    name: String,
    kept: Vec<DeckVersion>,
    /// The print of the deck as it is saved now.
    now: Option<String>,
    /// The deck it was duplicated from, and what is said of that.
    from: Option<String>,
    /// What games are counted, in words, and those of each version, by its print.
    counted: String,
    games: Vec<ByVersion>,
}

impl Versions {
    /// The versions of the deck called `id`, whose name is `name`; the deck as it stands is given one first when it has
    /// none.
    pub fn open(app: &App, id: &str, name: &str) -> Self {
        let mut read = Versions {
            id: id.into(),
            name: name.into(),
            kept: Vec::new(),
            now: None,
            from: None,
            counted: String::new(),
            games: Vec::new(),
        };
        let (Some(root), Some(db)) = (&app.folder, &app.library) else { return read };
        let cards = &app.builder.cards;
        let find = |id: CardId| cards.by_id(id);
        let known: Option<deck_versions::Cards<'_, '_>> = if cards.cards().is_empty() { None } else { Some(&find) };
        if let Ok(Some(stored)) = neue_store::decks::by_id(db, id) {
            library::record(root, &library::of_entry(&stored.entry), known);
            read.now = Some(neue_core::ai::evidence::ledger::fingerprint(&stored.entry.deck, known));
        }
        read.kept = library::versions(root, id);
        let lineage = deck_versions::lineage(id, |deck| library::versions(root, deck));
        read.from = lineage.first().map(|(deck, print)| {
            let names: HashMap<String, String> = library::names(app);
            let whose = names.get(deck).map_or("a deck no longer kept", String::as_str);
            let which = deck_versions::name_of(Some(print), &library::versions(root, deck));
            format!("Duplicated from \u{201c}{whose}\u{201d} at its {which}: its games at that list count here too.")
        });
        if let (Some(prep), Some(webs)) = (app.held::<Prep>(), app.held::<Webs>()) {
            // As the files are now, the version just kept among them.
            let ledger = prep.read_ledger(app, Some(id), webs.library().web_of(Some(id)));
            read.counted = prep::ledger_words(&ledger, &prep.doc().sources);
            let practice: Vec<TestGame> = ledger.games.iter().filter(|g| g.round.is_none()).cloned().collect();
            read.games = matchup_ledger::by_version(&practice);
        }
        read
    }

    fn one(&self, kit: &Kit, app: &App, n: usize, version: &DeckVersion) -> Node {
        let current = self.now.as_ref() == Some(&version.print);
        let word = match () {
            () if current => "Now",
            () if neue_core::kotlin::is_blank(&version.label) => "Saved",
            () => version.label.as_str(),
        };
        let role = if current { Role::TextMedium } else { Role::Text };
        let word = kit.nu_text(word, role, kit.colors.ink, Some(1), TextAlign::Left).weighted(1.0, true);
        let head =
            vec![kit.label(&format!("v{n}"), false), word, kit.label(&library::day_of(version.at, app.zone), true)];
        let mut said = vec![
            Node::row(kit.px(10.0), Bias::CENTER, head).with(Modifier::FillMaxWidth),
            kit.words(&self.changed(&app.builder, version), false, false),
        ];
        let played = |print: Option<&str>| self.games.iter().find(|g| g.print.as_deref() == print);
        let games = played(Some(&version.print));
        said.push(match games {
            Some(g) => kit.words(&format!("Games: {}", matchup_ledger::rate_words(g.all)), false, false),
            None => kit.words("No games at this version.", false, true),
        });
        let before = deck_versions::changed_from(version, &self.kept);
        let before = before.and_then(|(n, v)| Some((n, played(Some(&v.print))?)));
        let apart = before.zip(games).and_then(|((n, a), b)| Some((n, matchup_ledger::difference(a.all, b.all)?)));
        if let Some((n, d)) = apart {
            let words = matchup_ledger::difference_words(d);
            said.push(kit.words(&format!("Against v{n}: {words}."), false, false));
        }
        if !current {
            let style = ActionStyle::default();
            let back = kit.action("Put it back on the builder", style);
            said.push(back.pressing(Press::new(format!("{BACK}{}", version.print))).outside(vec![kit.flush_start()]));
        }
        Node::column(0, Bias::START, said).with(Modifier::FillMaxWidth)
    }

    /// What a version changed of the one it came from.
    fn changed(&self, state: &BuilderState, version: &DeckVersion) -> String {
        let Some((n, parent)) = deck_versions::changed_from(version, &self.kept) else {
            let first = version.parent_deck.is_none();
            return if first { "The first version kept." } else { "The list it was duplicated as." }.to_string();
        };
        let find = |id: CardId| state.cards.by_id(id);
        let changes = deck_versions::changes(&parent.deck(), &version.deck(), Some(&find));
        let name = |id: CardId| find(id).map_or_else(|| format!("#{}", id.0), |card| card.name.clone());
        format!("From v{n}: {}", deck_versions::words(&changes, name, MOST))
    }
}

impl Dialog for Versions {
    fn title(&self, _: &App) -> String {
        format!("Versions of \u{201c}{}\u{201d}", self.name)
    }

    fn describes(&self, _: &App) -> Option<String> {
        let words = "A version is kept each time a save changes the Main or Extra Deck by card. The games at each are the \
                     people's, as Prep counts them.";
        Some(words.to_string())
    }

    fn width(&self) -> f32 {
        640.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let mut said = vec![kit.words(&self.counted, false, false)];
        said.extend(self.from.iter().map(|from| kit.words(from, false, false)));
        let numbered = deck_versions::numbered(&self.kept);
        said.extend(numbered.into_iter().rev().map(|(n, v)| self.one(kit, app, n, v)));
        let unknown = |g: &&ByVersion| !self.kept.iter().any(|v| Some(&v.print) == g.print.as_ref());
        let (known, before): (Vec<_>, Vec<_>) = self.games.iter().filter(unknown).partition(|g| g.print.is_some());
        for (of, what) in [(known, NOT_KEPT), (before, BEFORE)] {
            if !of.is_empty() {
                let all = of.iter().fold(Rate::NONE, |sum, g| sum.plus(g.all));
                said.push(kit.words(&format!("Games {what}: {}.", matchup_ledger::rate_words(all)), false, true));
            }
        }
        said.push(kit.words(APART, false, true));
        Some(
            Node::column(kit.px(neue_kit::tokens::tokens().grid.line as f32), Bias::START, said)
                .with(Modifier::FillMaxWidth),
        )
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == CLOSE {
            return After::Closes;
        }
        let Some(print) = name.strip_prefix(BACK) else { return After::Stays };
        let numbered = deck_versions::numbered(&self.kept);
        let Some((n, deck)): Option<(usize, Deck)> =
            numbered.into_iter().find(|(_, v)| v.print == print).map(|(n, v)| (n, v.deck()))
        else {
            return After::Stays;
        };
        let elsewhere = app.builder.deck_id.as_deref() != Some(&self.id);
        if elsewhere && !(library::keep_standing(app) && library::load(app, &self.id)) {
            return After::Stays;
        }
        app.builder.set_cards(deck, &format!("Put v{n} back. Save to keep it."));
        app.go(PageId::Builder, None);
        After::Closes
    }
}
