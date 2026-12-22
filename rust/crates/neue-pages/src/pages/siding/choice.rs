//! A Side Deck and a plan against each deck of the web, chosen from the evidence there is (`SideChoice.kt`): what the games
//! logged with their opening hands rate each card, every choice with the numbers it rests on, and what nothing rates. Nothing
//! is written: a choice worth making is the person's to make on the page. Shootout's judged hands are read with Shootout, and
//! playing the choice out is the simulated series'; neither is here yet, and the dialog says so.

use neue_core::model::card::{Card, CardId};
use neue_core::prep::matchup_ledger;
use neue_core::siding::deck_siding::counted;
use neue_core::siding::side_chooser::{self, Opponent, Suggestion, pts};
use neue_core::stored::generated::TestGame;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_store::prefs;

use super::read;
use crate::shell::{After, App, Dialog};

const CLOSE: &str = "choice:close";

/// What was chosen, and the names it is said by.
pub(super) struct Choice {
    suggestion: Suggestion,
    opponents: Vec<Opponent>,
}

/// The games of a deck the evidence is read from (`MatchupLedger.select`): people's, and those of the sources the person
/// counts beside them.
fn games(app: &App, deck: &str) -> Vec<TestGame> {
    let Some(doc) = app.library.as_ref().and_then(|library| prefs::prep(library).ok()).map(|read| read.value) else {
        return Vec::new();
    };
    let sources = &doc.sources;
    let counts = |g: &TestGame| matchup_ledger::people(g) || g.source.as_ref().is_some_and(|s| sources.contains(s));
    doc.games.iter().filter(|g| counts(g) && g.deck_id.as_deref() == Some(deck)).cloned().collect()
}

impl Choice {
    /// Chosen now for the deck on the page; none where its web has gone.
    pub(super) fn read(app: &mut App) -> Option<Self> {
        let (deck, opponents, games) = read(app, |m| {
            let web = m.web?;
            let field = web.entries.iter().filter(|e| !e.mine && e.deck_id != m.me.entry.id);
            let field = field.filter_map(|e| Some((m.webs.deck(&e.deck_id)?, e.share.unwrap_or(1))));
            let named = field.map(|(d, share)| Opponent {
                id: d.entry.id.clone(),
                name: d.entry.name.clone(),
                share: f64::from(share),
            });
            Some((m.deck.clone(), named.collect::<Vec<_>>(), games(m.app, &m.me.entry.id)))
        })?;
        let state = &app.builder;
        let card = |code: i32| state.cards.by_id(CardId(code));
        let canonical = |code: i32| card(code).map_or(code, |c| c.id.0);
        let worth: Vec<_> = opponents.iter().flat_map(|o| side_chooser::from_games(&games, &o.id, canonical)).collect();
        // The Side Deck as it is, and every card the evidence rates that the deck does not play.
        let held: Vec<i32> = deck.main.iter().chain(&deck.extra).map(|id| canonical(id.0)).collect();
        let rated = worth.iter().map(|w| w.card).filter(|c| !held.contains(c));
        let mut candidates: Vec<i32> = Vec::new();
        for code in deck.side.iter().map(|id| canonical(id.0)).chain(rated) {
            if !candidates.contains(&code) {
                candidates.push(code);
            }
        }
        let rules = state.rules();
        let allowed = |code: i32| card(code).map_or(3, |c| i32::try_from(rules.copy_limit(c)).unwrap_or(3));
        let extra = |id: CardId| card(id.0).is_some_and(Card::is_extra_deck);
        let suggestion = side_chooser::choose(&deck, &opponents, &worth, &candidates, allowed, extra, canonical);
        Some(Choice { suggestion, opponents })
    }

    fn who(&self, id: &str) -> String {
        self.opponents.iter().find(|o| o.id == id).map_or_else(|| id.to_string(), |o| o.name.clone())
    }
}

impl Dialog for Choice {
    fn title(&self, _: &App) -> String {
        "Choose for the field".into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let words = "A Side Deck and a plan against each deck of the web, from the evidence there is: what \
                     Shootout\u{2019}s judged hands and your games rate each card against them. A card nothing rates is \
                     never chosen for a number it does not have.";
        Some(words.into())
    }

    fn width(&self) -> f32 {
        720.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let s = &self.suggestion;
        let name =
            |code: i32| app.builder.cards.by_id(CardId(code)).map_or_else(|| format!("#{code}"), |c| c.name.clone());
        let line = |words: &str, quiet: bool| kit.words(words, false, quiet);
        let not_yet = "Shootout\u{2019}s hands and playing a choice out are not in this version yet: this is from your \
                       games alone. The app you have now has them.";
        if s.side.is_empty() && !s.plans.iter().any(|p| p.first.sided()) {
            let words = side_chooser::words(s, name, |id| self.who(id));
            return Some(Node::column(kit.px(24.0), Bias::START, vec![line(&words, true), line(not_yet, true)]));
        }
        let side = s.side.iter().map(|x| {
            let rests = if x.kept {
                "kept from your Side Deck".to_string()
            } else {
                let read = side_chooser::readings(x).into_iter().map(|w| {
                    format!("{} {} ({} to {})", self.who(&w.opponent), pts(w.points), pts(w.low), pts(w.high))
                });
                read.collect::<Vec<_>>().join(" \u{b7} ")
            };
            let row = vec![
                line(&format!("{}\u{d7}", x.copies), false),
                kit.words_line(&name(x.card), false, skia_safe::textlayout::TextAlign::Left).weighted(1.0, true),
                line(&rests, true),
            ];
            Node::row(kit.px(10.0), Bias::CENTER, row).with(Modifier::FillMaxWidth)
        });
        let copies = |cards: &[CardId]| {
            let said = counted(cards).into_iter().map(|(id, n)| format!("{n}\u{d7} {}", name(id.0)));
            said.collect::<Vec<_>>().join(", ")
        };
        let plans = s.plans.iter().map(|p| {
            let plan = if p.first.sided() {
                format!("out {}; in {}", copies(&p.first.out), copies(&p.first.into))
            } else {
                p.why.clone()
            };
            line(&format!("Against {}: {plan}", p.name), false)
        });
        let labelled = |label: String, inside: Vec<Node>| {
            let parts = std::iter::once(kit.label(&label, false)).chain(inside);
            Node::column(0, Bias::START, parts.collect()).with(Modifier::FillMaxWidth)
        };
        let mut form = vec![
            labelled(format!("The Side Deck, {}", s.cards().len()), side.collect()),
            labelled("The plans".to_string(), plans.collect()),
        ];
        if !s.unrated.is_empty() {
            let who = s.unrated.iter().map(|id| self.who(id)).collect::<Vec<_>>().join(", ");
            form.push(line(&format!("Nothing rates a card against {who}: their plans are yours to write."), false));
        }
        form.extend(s.problems.iter().map(|problem| line(problem, false)));
        let points = "Points of win chance with their 95 % ranges; a range across zero is not a verdict. Play them out \
                      before keeping any of it.";
        form.push(line(points, true));
        form.push(line(not_yet, true));
        Some(Node::column(kit.px(24.0), Bias::START, form).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))]
    }

    fn chose(&mut self, _: &mut App, name: &str) -> After {
        if name == CLOSE { After::Closes } else { After::Stays }
    }
}
