//! "Compare with…" by simulated matches (`MapperCompare.kt`'s dialog, `SeriesPanel.kt`): the deck as it is against a change or
//! another deck, over the field of its web, and how it comes out as it is played. On the same hands it is the Mapper's, and
//! comes with that page.

use neue_core::duel::mapper::compare::version_compare::DeckChange;
use neue_core::duel::matches::series::match_series::SeriesDeck;
use neue_core::duel::matches::series::series_compare::{FLOOR, SeriesCoverage, headline, pct, points, read};
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::card_identity;
use neue_core::search::card_filter::CardFilter;
use neue_core::search::search_query::SearchScope;
use neue_core::siding::deck_siding::SidePlan;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_store::decks::StoredDeck;
use skia_safe::textlayout::TextAlign;

use crate::desk::Input;
use crate::parts::{self, Writing, Wrote};
use crate::series::{Against, Field as Met, Series};
use crate::shell::{After, App, Dialog, Field};
use crate::webs::{self, Webs};

const TITLE: &str = "Compare with\u{2026}";
const HANDS: &str = "compare:by:hands";
const MATCHES: &str = "compare:by:matches";
const CHANGE: &str = "compare:against:change";
const DECK: &str = "compare:against:deck";
const CUT: &str = "compare:cut:";
const ADD: &str = "compare:add:";
const REMOVE: &str = "compare:remove";
const TYPED: &str = "compare:typed";
const COPIES: &str = "compare:copies:";
const OTHER: &str = "compare:other:";
const PAIRS: &str = "compare:pairs:";
const PLAY: &str = "compare:play";
const STOP: &str = "compare:stop";
const AGAIN: &str = "compare:again";
const CLOSE: &str = "compare:close";

/// How many seed pairs a comparison plays: each pair is two matches a version an opponent.
const SEED_PAIRS: [i32; 3] = [4, 8, 16];
/// How many cards a name typed finds.
const FOUND: usize = 8;
/// The deck's own id where it was never saved.
const UNSAVED: &str = "deck";

/// "Compare with…".
struct Compare {
    /// The deck as it was when the dialog opened: what is compared.
    a: SeriesDeck,
    /// Against another deck, not a change.
    by_deck: bool,
    out: Option<i32>,
    into: Option<i32>,
    copies: i32,
    other: Option<String>,
    typed: String,
    writing: Option<Writing>,
    pairs: i32,
    /// The comparison shown as it is played.
    shown: Option<String>,
}

/// Opens it, once, on the comparison that plays if one does.
pub fn open(app: &mut App) {
    if app.top_dialog().is_some_and(|d| d.title(app) == TITLE) {
        return;
    }
    let b = &app.builder;
    let a = SeriesDeck {
        id: b.deck_id.clone().unwrap_or_else(|| UNSAVED.into()),
        name: b.name.clone(),
        deck: b.deck.clone(),
        first: SidePlan::default(),
        second: SidePlan::default(),
    };
    let shown = app.with(|series: &mut Series, _| {
        series.reload();
        series.running.clone()
    });
    app.open_dialog(Compare {
        a,
        by_deck: false,
        out: None,
        into: None,
        copies: 1,
        other: None,
        typed: String::new(),
        writing: None,
        pairs: SEED_PAIRS[0],
        shown,
    });
}

/// The other saved decks.
fn library(app: &App) -> impl Iterator<Item = &StoredDeck> {
    let mine = app.builder.deck_id.as_deref();
    let saved = app.held::<Webs>().map(Webs::saved).unwrap_or_default();
    saved.iter().filter(move |d| Some(d.entry.id.as_str()) != mine)
}

fn name(app: &App, code: i32) -> String {
    app.builder.cards.by_id(CardId(code)).map_or_else(|| format!("#{code}"), |c| c.name.clone())
}

impl Compare {
    /// `changeWords`.
    fn change_words(&self, app: &App) -> String {
        let n = self.copies;
        match (self.out, self.into) {
            (Some(out), Some(into)) => format!("Cut {n} {}, add {n} {}", name(app, out), name(app, into)),
            (Some(out), None) => format!("Cut {n} {}", name(app, out)),
            (None, Some(into)) => format!("Add {n} {}", name(app, into)),
            (None, None) => String::new(),
        }
    }

    /// What is chosen, once enough is.
    fn against(&self, app: &App) -> Option<Against> {
        if !self.by_deck {
            let change = DeckChange::new(self.out, self.into, self.copies).ok()?;
            return Some(Against::Change(change, self.change_words(app)));
        }
        let stored = library(app).find(|d| Some(&d.entry.id) == self.other.as_ref())?;
        Some(Against::Deck(Box::new(SeriesDeck {
            id: stored.entry.id.clone(),
            name: stored.entry.name.clone(),
            deck: webs::deck_of(app, stored).clone(),
            first: SidePlan::default(),
            second: SidePlan::default(),
        })))
    }

    /// The field read again for what is chosen now.
    fn chosen(&self, app: &mut App) {
        let against = self.against(app);
        app.with(|series: &mut Series, app| match against {
            Some(against) => series.read_field(app, &self.a, against),
            None => series.forget_field(),
        });
    }

    fn label(&self, app: &App) -> String {
        match self.against(app) {
            Some(Against::Change(_, words)) => words,
            Some(Against::Deck(deck)) => deck.name,
            None => String::new(),
        }
    }

    /// Every card of the deck once, by name.
    fn cards(&self, app: &App) -> Vec<(i32, String)> {
        let find = |id: CardId| app.builder.cards.by_id(id);
        let mut out: Vec<i32> = Vec::new();
        for id in self.a.deck.main.iter().chain(&self.a.deck.extra) {
            let code = card_identity::canonical(*id, find).0;
            if !out.contains(&code) {
                out.push(code);
            }
        }
        let mut named: Vec<_> = out.into_iter().map(|code| (code, name(app, code))).collect();
        named.sort_by(|a, b| a.1.cmp(&b.1));
        named
    }

    fn change(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let cards = self.cards(app);
        let cut =
            cards.iter().map(|(code, name)| toggle(kit, &format!("{CUT}{code}"), name, self.out == Some(*code), "Cut"));
        let cut = flow(kit, cut.collect());
        let (said, caret) = parts::written(self.writing.as_ref(), TYPED, &self.typed);
        let field = kit
            .field_typed(said, Some("Add"), "A card's name", caret, None)
            .outside(vec![
                Modifier::WidthIn(0, kit.px(360.0)),
                Modifier::FillMaxWidth,
                Modifier::Press(Press::field(TYPED)),
            ])
            .named(TYPED);
        let mut adds: Vec<Node> =
            self.into.iter().map(|code| toggle(kit, REMOVE, &name(app, *code), true, "Remove")).collect();
        let query = kotlin::trim(&self.typed);
        if query.chars().count() >= 2 {
            let found = app.builder.cards.search(query, &CardFilter::NONE, SearchScope::Names, FOUND, || false);
            let found = found.cards.iter().filter(|c| Some(c.id.0) != self.into);
            adds.extend(found.map(|c| toggle(kit, &format!("{ADD}{}", c.id.0), &c.name, false, "Add")));
        }
        let copies = [1, 2, 3].map(|n| {
            let on = self.copies == n;
            kit.chosen_word(&n.to_string(), on, on).pressing(Press::new(format!("{COPIES}{n}")))
        });
        let together = "Cut and add together swap them: each new copy is dealt where a cut one was.";
        vec![
            labelled(kit, "Cut", vec![cut]),
            Node::column(0, Bias::START, vec![field, flow(kit, adds)]).with(Modifier::FillMaxWidth),
            labelled(kit, "Copies", vec![flow(kit, copies.into()), kit.words(together, false, true)]),
        ]
    }

    fn decks(&self, kit: &Kit, app: &App) -> Node {
        let decks: Vec<Node> = library(app)
            .map(|d| {
                let id = &d.entry.id;
                toggle(kit, &format!("{OTHER}{id}"), &d.entry.name, self.other.as_ref() == Some(id), "Against")
            })
            .collect();
        let held = if decks.is_empty() { kit.words("No other saved deck yet.", false, true) } else { flow(kit, decks) };
        labelled(kit, "The other deck", vec![held])
    }

    /// `SeriesSetupPanel`: the field, what the engine plays of every deck, how many pairs, what they cost, and Play.
    fn setup(&self, kit: &Kit, app: &App, series: &Series) -> Vec<Node> {
        let about = "Both versions play the same best-of-three matches against each deck of the field \u{2014} the same seeds, \
                     each deck going first in game 1 once a pair, the loser choosing after, each side's plan put in before games \
                     2 and 3 \u{2014} by the app's own search at Fast. The difference is read match by match.";
        let mut out = vec![kit.words(about, false, true)];
        if self.against(app).is_none() {
            out.push(kit.words("Choose the change, or the deck.", false, false));
            return out;
        }
        let Some(met) = &series.field else {
            out.push(match series.problem.as_ref().filter(|_| !series.reads()) {
                Some(why) => kit.words(why, true, false),
                None => kit.working("Reading the field", None),
            });
            return out;
        };
        let web = met.web.as_ref().map(|w| format!(" \u{b7} {w}")).unwrap_or_default();
        out.push(kit.label(&format!("The field{web}"), false));
        out.extend(field_rows(kit, met));
        out.extend(met.coverage.iter().take(2).map(|c| {
            kit.words(&format!("{}: the engine plays {} of its Main Deck.", c.name, pct(c.share())), false, false)
        }));
        let pairs = SEED_PAIRS.map(|n| {
            let on = self.pairs == n;
            kit.chosen_word(&n.to_string(), on, on).pressing(Press::new(format!("{PAIRS}{n}")))
        });
        let mut row = vec![kit.label("Seed pairs", false)];
        row.extend(pairs);
        out.push(Node::row(kit.px(8.0), Bias::CENTER, row));
        let matches = i32::try_from(met.opponents.len()).unwrap_or(0) * self.pairs * 4;
        let cost = format!(
            "{matches} matches, {} each version: about a minute a match on a desk, a few at a time. Stop keeps what is played.",
            matches / 2
        );
        out.push(kit.words(&cost, false, false));
        let undone = || met.other.is_none().then(|| "The deck does not hold the copies to cut.".to_string());
        let why = undone().or_else(|| met.unwritten.clone()).or_else(|| met.refusal());
        out.extend(why.as_ref().map(|why| kit.words(why, true, false)));
        let why = why.or_else(|| series.running.as_ref().map(|_| "A series is playing".to_string()));
        let style = ActionStyle { primary: true, disabled: why.is_some(), ..ActionStyle::default() };
        let press = Press::new(PLAY).unless(why.is_some(), why.as_deref());
        out.push(kit.action("Play the matches", style).pressing(press).outside(vec![kit.flush_start()]));
        out
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        match self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(input)) {
            Wrote::Nothing => return false,
            Wrote::Moved | Wrote::Done => {}
            Wrote::Changed => {
                self.typed = self.writing.as_ref().map(|w| w.field.text().to_string()).unwrap_or_default();
            }
        }
        true
    }
}

fn labelled(kit: &Kit, label: &str, held: Vec<Node>) -> Node {
    let mut said = vec![kit.label(label, false)];
    said.extend(held);
    Node::column(0, Bias::START, said).with(Modifier::FillMaxWidth)
}

fn flow(kit: &Kit, words: Vec<Node>) -> Node {
    Node::flow(0, Along::Start, 0, words).outside(vec![kit.flush_start(), Modifier::FillMaxWidth])
}

/// A word that stays on while it is chosen.
fn toggle(kit: &Kit, press: &str, words: &str, on: bool, does: &str) -> Node {
    let style = ActionStyle { toggled: Some(on), ..ActionStyle::default() };
    kit.action(words, style).pressing(Press::new(press).caption(does))
}

fn line(kit: &Kit, words: &str, medium: bool, quiet: bool) -> Node {
    let role = if medium { Role::TextMedium } else { Role::Text };
    let tone = if quiet { kit.colors.quiet } else { kit.colors.ink };
    kit.nu_text(words, role, tone, Some(1), TextAlign::Left)
}

fn row(kit: &Kit, held: Vec<Node>) -> Node {
    Node::row(kit.px(10.0), Bias::CENTER, held).with(Modifier::FillMaxWidth)
}

/// Each deck of the field: its share, and what the engine plays of it.
fn field_rows(kit: &Kit, met: &Met) -> Vec<Node> {
    let all: f64 = met.opponents.iter().map(|o| o.share).sum();
    let all = if all > 0.0 { all } else { 1.0 };
    let of = |o: &neue_core::duel::matches::series::series_compare::SeriesOpponent| {
        let mut held = vec![
            line(kit, &o.deck.name, false, false).weighted(1.0, true),
            line(kit, &format!("{} of the field", pct(o.share / all)), false, false),
        ];
        // Mostly blanks is what to notice.
        held.extend(met.coverage.iter().find(|c| c.deck == o.deck.id).map(|c: &SeriesCoverage| {
            let thin = c.share() < FLOOR;
            let more = if thin { " \u{b7} mostly blanks" } else { "" };
            line(kit, &format!("plays {}{more}", pct(c.share())), thin, !thin)
        }));
        row(kit, held)
    };
    met.opponents.iter().map(of).collect()
}

/// `SeriesResultPanel`: a comparison as far as it has gone: the headline, each opponent, coverage, and Stop.
fn result(kit: &Kit, series: &Series, id: &str) -> Vec<Node> {
    let Some(run) = series.run(id) else { return Vec::new() };
    let (reading, playing) = (read(run), series.running.as_deref() == Some(id));
    let label =
        if kotlin::is_blank(&run.label) { format!("{} against {}", run.name_a, run.name_b) } else { run.label.clone() };
    let mut out = vec![kit.words(&label, false, false), kit.words(&headline(&reading, playing), true, false)];
    out.extend(reading.opponents.iter().map(|o| {
        let p = &o.paired;
        let none = p.hands() == 0;
        let words = if none {
            "nothing paired yet".to_string()
        } else {
            let (low, high) = p.interval();
            format!(
                "A {} \u{b7} B {} \u{b7} {} ({} to {}) \u{b7} {}",
                pct(p.a()),
                pct(p.b()),
                points(p.difference()),
                points(low),
                points(high),
                p.hands()
            )
        };
        row(kit, vec![line(kit, &o.name, false, false).weighted(1.0, true), line(kit, &words, false, none)])
    }));
    let plays: Vec<String> = run.coverage.iter().map(|c| format!("{} {}", c.name, pct(c.share()))).collect();
    let about = format!(
        "{} of {} matches, search {} at {}. What the engine plays: {}. Unwritten cards are blanks and battle effects inert: the \
         app's measurement under those limits.",
        run.played(),
        run.total(),
        run.version,
        run.strength,
        plays.join(", ")
    );
    out.push(kit.words(&about, false, true));
    out.extend(series.problem.as_ref().map(|why| kit.words(why, true, false)));
    if playing {
        let stop = kit.action("Stop", ActionStyle::default()).pressing(Press::new(STOP));
        out.push(stop.outside(vec![kit.flush_start()]));
    }
    out
}

impl Dialog for Compare {
    fn title(&self, _: &App) -> String {
        TITLE.into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let words = "The deck as it is against a change or another deck, by best-of-three matches against the field of its web: \
                     both versions on the same seeds, so only what the change does can differ.";
        Some(words.into())
    }

    fn width(&self) -> f32 {
        720.0
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let series = app.held::<Series>()?;
        let ten = kit.px(10.0);
        if let Some(id) = &self.shown {
            return Some(
                Node::column(ten, Bias::START, result(kit, series, id)).with(Modifier::WidthIn(room, INFINITY)),
            );
        }
        let choose = |of: [(&str, &str, bool); 2]| {
            let words = of.map(|(name, words, on)| kit.chosen_word(words, on, on).pressing(Press::new(name)));
            flow(kit, words.into())
        };
        let by = choose([(HANDS, "Same hands", false), (MATCHES, "Simulated matches", true)]);
        let against = choose([(CHANGE, "A change", !self.by_deck), (DECK, "Another deck", self.by_deck)]);
        let mut parts = vec![labelled(kit, "Measured by", vec![by]), labelled(kit, "Against", vec![against])];
        if self.by_deck {
            parts.push(self.decks(kit, app));
        } else {
            parts.extend(self.change(kit, app));
        }
        parts.push(Node::column(ten, Bias::START, self.setup(kit, app, series)).with(Modifier::FillMaxWidth));
        let gap = kit.px(tokens().grid.line as f32);
        Some(Node::column(gap, Bias::START, parts).with(Modifier::WidthIn(room, INFINITY)))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let plain = ActionStyle::default;
        let mut row = vec![kit.action("Close", plain()).pressing(Press::new(CLOSE))];
        let idle = app.held::<Series>().is_some_and(|s| s.running.is_none());
        if self.shown.is_some() && idle {
            row.push(kit.action("New comparison", plain()).pressing(Press::new(AGAIN)));
        }
        row
    }

    fn put_away(&mut self, app: &mut App) {
        app.with(|series: &mut Series, _| series.forget_field());
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        let of = |from: &str| name.strip_prefix(from).and_then(|n| n.parse::<i32>().ok());
        if let Some(n) = of(PAIRS) {
            self.pairs = n;
            return After::Stays;
        }
        if let Some(code) = of(CUT) {
            self.out = if self.out == Some(code) { None } else { Some(code) };
        } else if let Some(code) = of(ADD) {
            (self.into, self.typed) = (Some(code), String::new());
        } else if let Some(n) = of(COPIES) {
            self.copies = n;
        } else if let Some(id) = name.strip_prefix(OTHER) {
            self.other = if self.other.as_deref() == Some(id) { None } else { Some(id.to_string()) };
        } else {
            match name {
                REMOVE => self.into = None,
                CHANGE => self.by_deck = false,
                DECK => self.by_deck = true,
                AGAIN => self.shown = None,
                HANDS => {
                    app.missing("Comparing on the same hands");
                    return After::Stays;
                }
                TYPED => {
                    self.writing = Some(Writing::new(TYPED, &self.typed, false));
                    return After::Stays;
                }
                PLAY => {
                    let (label, pairs) = (self.label(app), self.pairs);
                    self.shown = app.with(|series: &mut Series, app| series.start(app, &self.a, &label, pairs));
                    return After::Stays;
                }
                STOP => {
                    app.with(|series: &mut Series, _| series.stop());
                    return After::Stays;
                }
                CLOSE => {
                    self.put_away(app);
                    return After::Closes;
                }
                _ => return After::Stays,
            }
        }
        self.chosen(app);
        After::Stays
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.takes(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}
