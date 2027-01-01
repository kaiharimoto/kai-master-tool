//! A Side Deck and a plan against each deck of the web, chosen from the evidence there is (`SideChoice.kt`): what
//! Shootout's judged hands and the games logged with their opening hands rate each card, every choice with the numbers it rests
//! on, and what nothing rates; and the choice played out against the side deck and plans as they are, by simulated matches.
//! Nothing is written: a choice worth making is the person's to make on the page.

use neue_core::duel::matches::series::match_series::SeriesDeck;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::prep::matchup_ledger;
use neue_core::shootout::bench::deck_bench::{self, Bench, BenchInput};
use neue_core::shootout::bench::shootout_run::ShootoutRun;
use neue_core::shootout::store::{shootout_log, shootout_paths};
use neue_core::siding::deck_siding::{Matchup, Turn, counted};
use neue_core::siding::side_chooser::{self, Opponent, SideWorth, Suggestion, pts};
use neue_core::stored::generated::TestGame;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_store::decks::StoredDeck;

use super::read;
use crate::effects::Effects;
use crate::mapper::Mappers;
use crate::mapper::series::{self, Series};
use crate::pages::mapper;
use crate::prep::Prep;
use crate::saved_groups;
use crate::shell::{After, App, Dialog};
use crate::webs::{self, Webs};

const CLOSE: &str = "choice:close";
const PLAY: &str = "choice:play";

/// `PAIRS`: the seeds a suggestion is played out on.
const PAIRS: i32 = 8;

/// What was chosen, and the names it is said by.
pub(super) struct Choice {
    pub(super) suggestion: Suggestion,
    pub(super) opponents: Vec<Opponent>,
    /// The deck it was chosen for, and its name.
    me: (String, String),
    /// The series that plays it out, once one was begun.
    run: Option<String>,
}

/// The games of a deck the evidence is read from (`MatchupLedger.select`): people's, and those of the sources the person
/// counts beside them.
fn games(app: &App, deck: &str) -> Vec<TestGame> {
    let Some(doc) = app.held::<Prep>().map(Prep::doc) else { return Vec::new() };
    let sources = &doc.sources;
    let counts = |g: &TestGame| matchup_ledger::people(g) || g.source.as_ref().is_some_and(|s| sources.contains(s));
    doc.games.iter().filter(|g| counts(g) && g.deck_id.as_deref() == Some(deck)).cloned().collect()
}

/// What Shootout's judged hands of `me` against `them` rate each card (`Shootouts.resultsFor`); nothing where none was judged,
/// or the hands cannot be read of the decks as they are now.
fn judged(app: &App, me: &StoredDeck, them: &StoredDeck) -> Vec<SideWorth> {
    let path = shootout_paths::file(&me.entry.id, Some(&them.entry.id));
    let text = app.folder.as_ref().and_then(|root| root.read(&path).ok()).and_then(|b| String::from_utf8(b).ok());
    let Some(log) = shootout_log::decode(text.as_deref()).filter(|log| !log.trials.is_empty()) else {
        return Vec::new();
    };
    let between = |of: &StoredDeck, against: &StoredDeck| {
        let siding = webs::siding_of(app, of);
        siding.against(Some(&against.entry.id), Some(&against.entry.name)).cloned()
    };
    let (mine, theirs) = (between(me, them), between(them, me));
    let plans = |m: &Option<Matchup>| Turn::ENTRIES.map(|turn| m.as_ref().map(|m| m.plan(turn).clone()));
    let (mine, theirs) = (plans(&mine), plans(&theirs));
    let state = &app.builder;
    let groups = if state.deck_id.as_deref() == Some(&*me.entry.id) {
        state.groups.groups.clone()
    } else {
        saved_groups::of(&state.cards, &me.entry.deck, me.extended.as_ref())
    };
    let find = |id: CardId| state.cards.by_id(id);
    let input = BenchInput {
        deck: webs::deck_of(app, me),
        cards: &find,
        groups: &groups,
        opponent: Some(deck_bench::Opponent {
            id: &them.entry.id,
            name: &them.entry.name,
            deck: webs::deck_of(app, them),
        }),
        mine: [mine[0].as_ref(), mine[1].as_ref()],
        theirs: [theirs[0].as_ref(), theirs[1].as_ref()],
        trials: &log.trials,
        swap: None,
        priors: None,
    };
    if Bench::problem(&input).is_some() {
        return Vec::new();
    }
    let read = || {
        let bench = Bench::of(&input).ok()?;
        let run = ShootoutRun::new(&bench, log.clone(), None, SEED, true).ok()?;
        Some(side_chooser::from_shootout(&run.results(&[]).ok()?, &them.entry.id))
    };
    read().unwrap_or_default()
}

/// The seed Kotlin's runs are read with.
const SEED: i64 = 7;

impl Choice {
    /// Chosen now for the deck on the page; none where its web has gone.
    pub(super) fn read(app: &mut App) -> Option<Self> {
        // What it is played out with: the effects written, read by the time it is asked.
        app.with(|_: &mut Effects, _| ());
        app.with(|_: &mut Mappers, _| ());
        app.with(|_: &mut Series, _| ());
        let me = read(app, |m| Some(m.me.clone()))?;
        Self::of(app, &me)
    }

    /// Chosen now for `me` (`sideChoice`); none where it is in no web.
    pub(super) fn of(app: &App, me: &StoredDeck) -> Option<Self> {
        let webs = app.held::<Webs>()?;
        let web = webs.library().web_of(Some(&me.entry.id))?;
        let field = web.entries.iter().filter(|e| !e.mine && e.deck_id != me.entry.id);
        let field: Vec<_> = field.filter_map(|e| Some((webs.deck(&e.deck_id)?, e.share.unwrap_or(1)))).collect();
        let named = field.iter().map(|(d, share)| Opponent {
            id: d.entry.id.clone(),
            name: d.entry.name.clone(),
            share: f64::from(*share),
        });
        let opponents: Vec<Opponent> = named.collect();
        let judged: Vec<_> = field.iter().map(|(d, _)| judged(app, me, d)).collect();
        let games = games(app, &me.entry.id);
        let deck = webs::deck_of(app, me).clone();
        let state = &app.builder;
        let card = |code: i32| state.cards.by_id(CardId(code));
        let canonical = |code: i32| card(code).map_or(code, |c| c.id.0);
        // Each opponent's judged hands, then the games logged against it.
        let worth: Vec<_> = opponents
            .iter()
            .zip(judged)
            .flat_map(|(o, judged)| judged.into_iter().chain(side_chooser::from_games(&games, &o.id, canonical)))
            .collect();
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
        let me = (me.entry.id.clone(), me.entry.name.clone());
        Some(Choice { suggestion, opponents, me, run: None })
    }

    /// Why it cannot be played out.
    fn refusal(&self, app: &App) -> Option<&'static str> {
        if app.held::<Series>().is_some_and(|s| s.playing().is_some()) {
            Some("A series is playing")
        } else if !self.suggestion.plans.iter().any(|p| p.first.sided()) {
            Some("No plan to play out")
        } else {
            None
        }
    }

    /// The Side Deck and plans chosen, played against those the deck has.
    fn play(&mut self, app: &mut App) {
        if self.refusal(app).is_some() {
            return;
        }
        let (id, name) = self.me.clone();
        let Some(deck) = app.held::<Webs>().and_then(|webs| webs.deck(&id)).map(|me| webs::deck_of(app, me).clone())
        else {
            return;
        };
        let Some(kit) = app.held::<Effects>().filter(|e| e.loaded).map(|e| e.kit(app)) else {
            app.note("Reading the written effects");
            return;
        };
        let sided = Deck { side: self.suggestion.cards(), ..deck.clone() };
        let other = (format!("{id}+side"), format!("{name} with this Side Deck"));
        let version = |(id, name): (String, String), deck: Deck| SeriesDeck { id, name, deck, ..SeriesDeck::default() };
        let versions = [version((id, name), deck), version(other, sided)];
        let plans = self.suggestion.plans.iter().map(|p| (p.opponent.clone(), (p.first.clone(), p.second.clone())));
        let field = series::field(app, [&versions[0], &versions[1]], None, &kit, &plans.collect::<Vec<_>>());
        if let Some(why) = series::refusal(&field) {
            app.note(why);
            return;
        }
        let label = "This Side Deck and its plans";
        self.run = app.with(|s: &mut Series, app| s.start(app, versions, label, &field, PAIRS));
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
                     Shootout's judged hands and your games rate each card against them. A card nothing rates is \
                     never chosen for a number it does not have.";
        Some(words.into())
    }

    fn width(&self) -> f32 {
        720.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        if let Some(run) = &self.run {
            return mapper::series_shown(kit, app, run);
        }
        let s = &self.suggestion;
        let name =
            |code: i32| app.builder.cards.by_id(CardId(code)).map_or_else(|| format!("#{code}"), |c| c.name.clone());
        let line = |words: &str, quiet: bool| kit.words(words, false, quiet);
        if s.side.is_empty() && !s.plans.iter().any(|p| p.first.sided()) {
            let words = side_chooser::words(s, name, |id| self.who(id));
            return Some(Node::column(kit.px(24.0), Bias::START, vec![line(&words, true)]));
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
            // What it rests on ends the card's line, or has lines of its own where that has no room (B539).
            let card = kit.words_line(&name(x.card), false, skia_safe::textlayout::TextAlign::Left);
            let card =
                Node::stack((Bias::START, Bias::START), vec![card]).with(Modifier::Padding(0, 0, kit.px(10.0), 0));
            let says = Node::flow(0, Along::Between, 0, vec![card, line(&rests, true)]).weighted(1.0, true);
            let row = vec![line(&format!("{}\u{d7}", x.copies), false), says];
            Node::row(kit.px(10.0), Bias::START, row).with(Modifier::FillMaxWidth)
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
        let why = self.refusal(app);
        let style = ActionStyle { primary: true, disabled: why.is_some(), ..ActionStyle::default() };
        let act = kit.action("Play them out", style).pressing(Press::new(PLAY).unless(why.is_some(), why));
        form.push(act.outside(vec![kit.flush_start()]));
        Some(Node::column(kit.px(24.0), Bias::START, form).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            CLOSE => return After::Closes,
            PLAY => self.play(app),
            _ => {
                mapper::series_chose(app, name);
            }
        }
        After::Stays
    }
}
