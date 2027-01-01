//! "Compare with…" (`MapperCompare.kt`, `SeriesPanel.kt`): a change or another saved deck put to the deck as it is, on the same
//! hands or by simulated matches against the field of its web; and the answer, each changed hand openable both ways.

use crate::effects::asks;
use neue_core::ai::evidence::ledger;
use neue_core::duel::effects::fx_asks::PANE;
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::effects::goldfish::hands;
use neue_core::duel::effects::goldfish::kit::{BLANK, GoldfishKit};
use neue_core::duel::effects::goldfish::words::{count, pct};
use neue_core::duel::mapper::compare::compare_words;
use neue_core::duel::mapper::compare::paired::{self, HandAnswer};
use neue_core::duel::mapper::compare::version_compare::{self, ChangedHand, Check, Comparison, DeckChange};
use neue_core::duel::matches::series::match_series::{self, SeriesDeck};
use neue_core::duel::matches::series::series_compare::{self, FLOOR, SeriesRun};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_filter::CardFilter;
use neue_core::search::search_query::SearchScope;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::tokens::tokens;

use super::{Sheet, going, holder};
use crate::desk::Input;
use crate::effects::{self, Effects};
use crate::mapper::Mappers;
use crate::mapper::runs::Compared;
use crate::mapper::series::{self, Field, Series, refusal};
use crate::pages::duel::duels::Duels;
use crate::pages::sheet::{PLAIN, PRIMARY};
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, PageId};
use crate::webs::{self, Webs};

const CLOSE: &str = "compare:close";
const RUN: &str = "compare:run";
const AGAIN: &str = "compare:again";
const ANOTHER: &str = "compare:another";
const STOP: &str = "compare:stop";
const STOP_MATCHES: &str = "compare:stop-matches";
const BY: &str = "compare:by:";
const AGAINST: &str = "compare:against:";
const OUT: &str = "compare:out:";
const INTO: &str = "compare:into:";
const NOT_INTO: &str = "compare:not-into";
const COPIES: &str = "compare:copies:";
const OTHER: &str = "compare:other:";
const DEPTH: &str = "compare:depth:";
const PAIRS: &str = "compare:pairs:";
const PLAY: &str = "compare:play";
const ALL: &str = "compare:all";
const AS_IS: &str = "compare:as-is:";
const WITH: &str = "compare:with:";
const CARD_FIELD: &str = "compare:in:card";

/// `PAIRS`: how many seeds an opponent may be played on, each two matches a version.
const SEEDS: [i32; 3] = [4, 8, 16];
/// How many of the hands that changed are listed at first.
const SHOWN: usize = 10;

/// The comparison being asked, or on show.
#[allow(clippy::struct_excessive_bools)] // What the dialog is turned to, each its own switch.
pub(super) struct Compare {
    /// By simulated matches, not on the same hands.
    matches: bool,
    /// Against another deck, not a change.
    deck: bool,
    out: Option<i32>,
    into: Option<i32>,
    copies: i32,
    typed: String,
    other: Option<String>,
    /// At least so many interruptions; at 0 the filters on show.
    depth: i32,
    /// The question is on show, not the last answer.
    editing: bool,
    /// The series on show.
    run: Option<String>,
    pairs: i32,
    /// Every hand that changed is listed.
    all: bool,
    writing: Option<Writing>,
}

/// The dialog opened, filled in with a change when it is of one, and on simulated matches when they are what is asked.
pub(super) fn open(app: &mut App, change: Option<DeckChange>, matches: bool) {
    if app.dialog_is::<Compare>() {
        return;
    }
    let run = app.with(|s: &mut Series, _| s.playing().map(String::from));
    filled(app, change, matches, (run, None));
}

/// The dialog opened on simulated matches against the saved deck `other`.
pub(super) fn against(app: &mut App, other: String) {
    if !app.dialog_is::<Compare>() {
        let run = app.with(|s: &mut Series, _| s.playing().map(String::from));
        filled(app, None, true, (run, Some(other)));
    }
}

/// The same, on the series called `run` when there is one.
pub(super) fn show(app: &mut App, change: Option<DeckChange>, matches: bool, run: Option<String>) {
    filled(app, change, matches, (run, None));
}

fn filled(app: &mut App, change: Option<DeckChange>, matches: bool, (run, other): (Option<String>, Option<String>)) {
    webs::start(app);
    let answered = app.with(|m: &mut Mappers, _| {
        if change.is_some() {
            m.clear_compared();
        }
        m.compared().is_some()
    });
    app.open_dialog(Compare {
        matches: matches || run.is_some(),
        deck: other.is_some(),
        out: change.and_then(|c| c.out),
        into: change.and_then(|c| c.into),
        copies: change.map_or(1, |c| c.copies),
        typed: String::new(),
        other,
        depth: 1,
        editing: !answered,
        run,
        pairs: SEEDS[0],
        all: false,
        writing: None,
    });
}

fn kit(app: &App) -> Option<std::rc::Rc<GoldfishKit>> {
    app.held::<Effects>().map(|e| e.kit(app))
}

/// A card as a comparison says it.
fn name(app: &App, code: i32) -> String {
    let card = app.builder.cards.by_id(CardId(code));
    card.map_or_else(|| if code == BLANK { "a blank card".to_string() } else { format!("#{code}") }, |c| c.name.clone())
}

/// `changeWords`: "Cut 1 this, add 1 that".
fn change_words(app: &App, change: &DeckChange) -> String {
    let n = change.copies;
    match (change.out, change.into) {
        (Some(out), Some(into)) => format!("Cut {n} {}, add {n} {}", name(app, out), name(app, into)),
        (Some(out), None) => format!("Cut {n} {}", name(app, out)),
        (None, Some(into)) => format!("Add {n} {}", name(app, into)),
        (None, None) => String::new(),
    }
}

impl Compare {
    fn change(&self) -> Option<DeckChange> {
        DeckChange::new(self.out, self.into, self.copies).ok()
    }

    /// The version the deck is held against, with its words, once one is chosen and can be made.
    fn variant(&self, app: &App) -> Option<(GoldfishDeck, String)> {
        if self.deck {
            let stored = app.held::<Webs>()?.deck(self.other.as_deref()?)?;
            let codes = |ids: &[CardId]| ids.iter().map(|id| id.0).collect::<Vec<_>>();
            let deck = &stored.entry.deck;
            let entry = GoldfishDeck {
                id: Some(stored.entry.id.clone()),
                fingerprint: ledger::fingerprint(deck, Some(&|id| app.builder.cards.by_id(id))),
                name: stored.entry.name.clone(),
                ..GoldfishDeck::new(codes(&deck.main), codes(&deck.extra))
            };
            return Some((entry, stored.entry.name.clone()));
        }
        let change = self.change()?;
        let is_extra = |code: i32| app.builder.cards.by_id(CardId(code)).is_some_and(Card::is_extra_deck);
        let made = version_compare::apply(&effects::goldfish_deck(app), &[change], &is_extra)?;
        Some((made, change_words(app, &change)))
    }

    /// The two versions as a series plays them, and the other deck when it is one.
    fn versions(&self, app: &App, kit: &GoldfishKit) -> Option<([SeriesDeck; 2], Option<String>)> {
        let b = &app.builder;
        let id = b.deck_id.clone().unwrap_or_else(|| "deck".to_string());
        let mine = SeriesDeck { id, name: b.name.clone(), deck: b.deck.clone(), ..SeriesDeck::default() };
        if self.deck {
            let stored = app.held::<Webs>()?.deck(self.other.as_deref()?)?;
            let deck = webs::deck_of(app, stored).clone();
            let (id, name) = (stored.entry.id.clone(), stored.entry.name.clone());
            let other = SeriesDeck { id: id.clone(), name, deck, ..SeriesDeck::default() };
            return Some(([mine, other], Some(id)));
        }
        let change = self.change()?;
        let is_extra = |id: CardId| b.cards.by_id(id).is_some_and(Card::is_extra_deck);
        let deck = match_series::changed(&mine.deck, &change, &is_extra, &|c| kit.canonical(c))?;
        // Kotlin's name is the change's words where the goldfish can make it too.
        let name = self.variant(app).map_or_else(|| "The change".to_string(), |(_, words)| words);
        let changed = SeriesDeck { id: format!("{}+", mine.id), name, deck, ..SeriesDeck::default() };
        Some(([mine, changed], None))
    }

    fn check(&self, app: &App, kit: &GoldfishKit) -> Option<Check> {
        let (variant, _) = self.variant(app)?;
        Some(version_compare::check(&effects::goldfish_deck(app), &variant, kit))
    }

    /// What the comparison's cards that are not written keep it from, in words.
    fn unwritten(&self, app: &App, kit: &GoldfishKit) -> Option<(String, Vec<i32>)> {
        let guard = self.check(app, kit).filter(|g| !g.unwritten.is_empty())?;
        Some((compare_words::refused(&guard, &|c| name(app, c)), guard.unwritten))
    }

    fn found<'a>(&self, app: &'a App) -> Vec<&'a Card> {
        let typed = kotlin::trim(&self.typed);
        if typed.encode_utf16().count() < 2 {
            return Vec::new();
        }
        app.builder.cards.search(typed, &CardFilter::NONE, SearchScope::Names, 8, || false).cards
    }

    fn wrote(&mut self, input: &Input<'_>) -> bool {
        let Some(w) = &mut self.writing else { return false };
        match w.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => self.typed = w.field.text().to_string(),
        }
        true
    }

    /// Whether the last answer is on show, not the question.
    fn answer<'a>(&self, app: &'a App) -> Option<&'a Compared> {
        holder(app)?.compared().filter(|_| !self.matches && !self.editing)
    }

    fn begin(&mut self, app: &mut App) {
        let Some((variant, words)) = self.variant(app) else { return };
        let deck = effects::goldfish_deck(app);
        let depth = self.depth;
        app.with(|m: &mut Mappers, app| {
            let ask = super::ask_of(depth, m.query());
            self.editing = !(m.start_compare(app, &deck, &variant, &words, &ask)
                || m.compared().is_some_and(|c| c.result.is_some()));
        });
    }

    fn play(&mut self, app: &mut App) {
        let Some(kit) = kit(app) else { return };
        let Some((versions, other)) = self.versions(app, &kit) else { return };
        let label = self.variant(app).map_or_else(|| versions[1].name.clone(), |(_, words)| words);
        let field = series::field(app, [&versions[0], &versions[1]], other.as_deref(), &kit, &[]);
        if self.unwritten(app, &kit).is_some() || refusal(&field).is_some() {
            return;
        }
        let pairs = self.pairs;
        let begun = app.with(|s: &mut Series, app| s.start(app, versions, &label, &field, pairs));
        self.run = begun.or(self.run.take());
    }
}

/// `openHand`: a hand of the comparison on the Duel page, dealt as the comparison dealt it, as an unsaved replay.
fn open_hand(app: &mut App, k: i32, changed: bool) -> bool {
    let Some(kit) = kit(app) else { return false };
    let Some(x) = holder(app).and_then(Mappers::compared) else { return false };
    let deck = if changed { &x.b } else { &x.a };
    let words = if changed { "with the change" } else { "as it is" };
    let codes = |cards: &[i32]| cards.iter().map(|c| kit.canonical(*c)).collect::<Vec<_>>();
    let keys = deck.key_as.as_deref().map(codes);
    let (main, extra) = (codes(&deck.main), codes(&deck.extra));
    let title = format!("Hand {}, {words} ({})", k.wrapping_add(1), x.label);
    let dealt = hands::game(&main, &extra, x.seed, k, x.first, &app.builder.name, hands::DEAL, keys.as_deref());
    match dealt {
        Ok(game) => {
            app.with(|duels: &mut Duels, _| duels.open_game(&title, &game));
            app.go(PageId::Duel, None);
            app.note(format!(
                "Hand {} {words}, dealt as the comparison dealt it. Play it out; nothing is kept unless you keep it.",
                k.wrapping_add(1)
            ));
            true
        }
        Err(why) => {
            app.note(format!("The hand could not be dealt: {why}"));
            false
        }
    }
}

impl Dialog for Compare {
    fn title(&self, _: &App) -> String {
        "Compare with\u{2026}".into()
    }

    fn width(&self) -> f32 {
        720.0
    }

    fn describes(&self, app: &App) -> Option<String> {
        let first = holder(app).is_none_or(|m| m.first);
        Some(if self.matches {
            "The deck as it is against a change or another deck, by best-of-three matches against the field of its web: \
             both versions on the same seeds, so only what the change does can differ."
                .to_string()
        } else {
            format!(
                "The deck as it is against a change or another deck, {}, on the same hands: each hand dealt both ways, \
                 so only the hands the change touches can differ.",
                if first { "going first" } else { "going second" }
            )
        })
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let sheet = Sheet::of(kit, app, self.writing.as_ref())?;
        if self.matches
            && let Some(run) = self.run.as_deref().and_then(|id| app.held::<Series>()?.run(id))
        {
            return Some(sheet.series_result(run));
        }
        if let Some(x) = self.answer(app) {
            return Some(sheet.compare_result(x, self.all));
        }
        Some(sheet.compare_form(self))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let Some(sheet) = Sheet::of(kit, app, None) else { return Vec::new() };
        let mut row = vec![sheet.act("Close", PLAIN, CLOSE)];
        let busy = sheet.m.busy();
        if self.matches {
            let playing = app.held::<Series>().is_some_and(|s| s.playing().is_some());
            if self.run.is_some() && !playing {
                row.push(sheet.act("New comparison", PLAIN, ANOTHER));
            }
        } else if self.answer(app).is_none() {
            let ok = self::kit(app).and_then(|kit| self.check(app, &kit)).map(|guard| guard.ok());
            let why = match ok {
                _ if busy => Some("A run is going"),
                None => Some("Choose the change, or the deck"),
                Some(false) => Some("The two versions cannot be compared fairly yet"),
                Some(true) => None,
            };
            row.push(sheet.unless("Compare the two", PRIMARY, RUN, why));
        } else {
            row.push(sheet.unless("Change it", PLAIN, AGAIN, busy.then_some("Stop the comparison first")));
        }
        row
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        let at = |prefix: &str| name.strip_prefix(prefix).and_then(|n| n.parse::<i32>().ok());
        match name {
            CLOSE => {
                self.put_away(app);
                return After::Closes;
            }
            RUN => self.begin(app),
            AGAIN => self.editing = true,
            ANOTHER => self.run = None,
            STOP => app.with(|m: &mut Mappers, _| m.stop()),
            STOP_MATCHES => app.with(|s: &mut Series, _| s.stop()),
            PLAY => self.play(app),
            _ if asks::chose(app, name) => {}
            ALL => self.all = !self.all,
            NOT_INTO => self.into = None,
            CARD_FIELD => self.writing = Some(Writing::new(CARD_FIELD, &self.typed, false)),
            _ => {
                if let Some(i) = at(BY) {
                    self.matches = i == 1;
                } else if let Some(i) = at(AGAINST) {
                    self.deck = i == 1;
                } else if let Some(code) = at(OUT) {
                    self.out = if self.out == Some(code) { None } else { Some(code) };
                } else if let Some(code) = at(INTO) {
                    self.into = Some(kit(app).map_or(code, |kit| kit.canonical(code)));
                    self.typed = String::new();
                } else if let Some(i) = at(COPIES) {
                    self.copies = i + 1;
                } else if let Some(i) = at(DEPTH) {
                    self.depth = (i + 1) % 4;
                } else if let Some(i) = at(PAIRS) {
                    self.pairs = SEEDS[usize::try_from(i).unwrap_or(0).min(SEEDS.len() - 1)];
                } else if let Some(id) = name.strip_prefix(OTHER) {
                    let chosen = self.other.as_deref() == Some(id);
                    self.other = (!chosen).then(|| id.to_string());
                } else if let Some(k) = at(AS_IS) {
                    return if open_hand(app, k, false) { After::Closes } else { After::Stays };
                } else if let Some(k) = at(WITH) {
                    return if open_hand(app, k, true) { After::Closes } else { After::Stays };
                }
            }
        }
        After::Stays
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.wrote(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.wrote(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.wrote(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut crate::shell::Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    fn put_away(&mut self, app: &mut App) {
        app.with(|m: &mut Mappers, _| m.close_compare());
    }
}

/// A series as far as it has gone, on another page's dialog.
pub(in crate::pages) fn series_shown(kit: &Kit, app: &App, run: &str) -> Option<Node> {
    Some(Sheet::of(kit, app, None)?.series_result(app.held::<Series>()?.run(run)?))
}

/// A press of [`series_shown`]'s. Whether it was one.
pub(in crate::pages) fn series_chose(app: &mut App, name: &str) -> bool {
    if name == STOP_MATCHES {
        app.with(|s: &mut Series, _| s.stop());
    }
    name == STOP_MATCHES
}

fn answer_words(a: HandAnswer) -> &'static str {
    match a {
        HandAnswer::Yes => "reaches it",
        HandAnswer::No => "does not",
        HandAnswer::Undecided => "undecided",
    }
}

impl Sheet<'_> {
    /// `Form`: parts a line apart.
    pub fn form(&self, parts: Vec<Node>) -> Node {
        self.column(tokens().grid.line as f32, parts).with(Modifier::FillMaxWidth)
    }

    /// `Labelled`: a part of a form, its name above.
    pub fn labelled(&self, label: &str, inside: Vec<Node>) -> Node {
        self.column(0.0, std::iter::once(self.label(label)).chain(inside).collect())
    }

    /// Words that stay on while they are chosen, flush, on as many lines as they take.
    pub fn picks(&self, picks: impl Iterator<Item = (String, bool, String, &'static str)>) -> Node {
        let one = |(words, on, name, caption): (String, bool, String, &'static str)| {
            self.said(&words, ActionStyle { toggled: Some(on), ..PLAIN }, name, caption)
        };
        self.flush(self.flow((0.0, 0.0), picks.map(one).collect()))
    }

    /// The cards it cannot play as they are not written, and the way to have them written.
    fn write_these(&self, cards: &[i32]) -> Node {
        let what = format!("the cards a comparison of {} needs", self.app.builder.name);
        asks::node(self.kit, self.app, (PANE, cards, &what))
    }

    fn compare_form(&self, x: &Compare) -> Node {
        let (app, m) = (self.app, self.m);
        let Some(kit) = kit(app) else { return Node::space() };
        let choice =
            |chosen: usize, options: &[&str], prefix: &str| self.flush(self.choice_row(Some(chosen), options, prefix));
        let mut form = vec![
            self.labelled(
                "Measured by",
                vec![choice(usize::from(x.matches), &["Same hands", "Simulated matches"], BY)],
            ),
            self.labelled("Against", vec![choice(usize::from(x.deck), &["A change", "Another deck"], AGAINST)]),
        ];
        if x.deck {
            let own = app.builder.deck_id.as_deref();
            let decks = app.held::<Webs>().map(Webs::saved).unwrap_or_default();
            let decks: Vec<_> = decks.iter().filter(|d| Some(&*d.entry.id) != own).collect();
            let mut inside = Vec::new();
            if decks.is_empty() {
                inside.push(self.quiet("No other saved deck yet."));
            }
            inside.push(self.picks(decks.iter().map(|d| {
                let on = x.other.as_ref() == Some(&d.entry.id);
                (d.entry.name.clone(), on, format!("{OTHER}{}", d.entry.id), "Against")
            })));
            form.push(self.labelled("The other deck", inside));
        } else {
            form.extend(self.change_form(x, &kit));
        }
        if x.matches {
            form.push(self.series_setup(x, &kit));
            if let Some((_, cards)) = x.unwritten(app, &kit) {
                form.push(self.write_these(&cards));
            }
            return self.form(form);
        }
        let mut asks = vec!["≥ 1 interruption", "≥ 2 interruptions", "≥ 3 interruptions"];
        if !m.query().filters.is_empty() {
            asks.push("Your filters");
        }
        let depth = usize::try_from((x.depth + 3) % 4).unwrap_or(0);
        let mut asked = vec![choice(depth, &asks, DEPTH)];
        if let Some((_, words)) = x.variant(app) {
            asked.push(self.words(&format!("{words}. {}, from seed {}.", going(m.first), m.seed())));
        }
        form.push(self.labelled("What a hand is asked", asked));
        if let Some(guard) = x.check(app, &kit) {
            if !guard.ok() {
                form.push(self.refused(&guard));
            }
            form.extend(guard.questions.iter().map(|q| self.words(q)));
        }
        self.form(form)
    }

    /// Why the two cannot be compared yet, and the way to have what is missing written.
    fn refused(&self, guard: &Check) -> Node {
        let words = compare_words::refused(guard, &|c| name(self.app, c));
        let mut parts = vec![self.medium(&words, None)];
        if !guard.unwritten.is_empty() {
            parts.push(self.write_these(&guard.unwritten));
        }
        self.column(0.0, parts)
    }

    fn change_form(&self, x: &Compare, kit: &GoldfishKit) -> Vec<Node> {
        let app = self.app;
        let deck = effects::goldfish_deck(app);
        let mut cards: Vec<(String, i32)> = Vec::new();
        for code in deck.main.iter().chain(&deck.extra).map(|c| kit.canonical(*c)) {
            if !cards.iter().any(|(_, had)| *had == code) {
                cards.push((name(app, code), code));
            }
        }
        cards.sort_by(|a, b| kotlin::compare(&a.0, &b.0));
        let cut = cards.into_iter().map(|(name, code)| (name, x.out == Some(code), format!("{OUT}{code}"), "Cut"));
        let into = x.into.map(|code| (name(app, code), true, NOT_INTO.to_string(), "Remove"));
        let found = x.found(app).into_iter().filter(|card| Some(card.id.0) != x.into);
        let found = found.map(|card| (card.name.clone(), false, format!("{INTO}{}", card.id.0), "Add"));
        let width = [Modifier::WidthIn(0, self.px(360.0)), Modifier::FillMaxWidth];
        let field = self.field(CARD_FIELD, &x.typed, Some("Add"), "A card's name", Modifier::FillMaxWidth);
        let copies = self.choice_row(usize::try_from(x.copies - 1).ok(), &["1", "2", "3"], COPIES);
        let words = "Cut and add together swap them: each new copy is dealt where a cut one was.";
        vec![
            self.labelled("Cut", vec![self.picks(cut)]),
            self.column(0.0, vec![field.outside(width.into()), self.picks(into.into_iter().chain(found))]),
            self.labelled("Copies", vec![self.flush(copies), self.quiet(words)]),
        ]
    }

    /// `CompareResult`: how far it is, or its answer: the headline, the verdict, and the hands that changed.
    fn compare_result(&self, x: &Compared, all: bool) -> Node {
        let grid = tokens().grid;
        let asked = format!("Asked: {}. {}, from seed {}.", x.ask, going(x.first), x.seed);
        let mut form = vec![self.column(0.0, vec![self.medium(&x.label, Some(2)), self.quiet(&asked)])];
        let Some(r) = &x.result else {
            let (words, figure) = match &x.progress {
                None => ("Dealing the first hands both ways", None),
                Some(p) => (
                    "Comparing",
                    Some(format!(
                        "{} of {} hands · {} points (95 %: {})",
                        count(p.hands),
                        count(p.most),
                        paired::points(p.paired.difference()),
                        compare_words::interval(p.paired.interval())
                    )),
                ),
            };
            let across = self.px(grid.unit as f32);
            let working = self.kit.working(words, figure.as_deref());
            let working = working.outside(vec![Modifier::Padding(across, 0, across, 0)]).weighted(1.0, false);
            let stop = self.unless("Stop", PLAIN, STOP, self.m.stopping().then_some("Stopping"));
            form.push(self.flush(self.row(0.0, vec![working, stop])));
            form.push(self.quiet(
                "It stops by itself once the answer is known: the interval clear of zero, or within a point either way.",
            ));
            return self.form(form);
        };
        if let Some(guard) = r.guard.as_ref().filter(|guard| !guard.ok()) {
            form.push(self.refused(guard));
            return self.form(form);
        }
        let p = &r.paired;
        let figure = |label: &str, value: &str| vec![self.label(label), self.title(value, 1)];
        let mut difference = figure("Difference", &format!("{} pts", paired::points(p.difference())));
        difference.push(self.quiet(&format!("95 %: {}", compare_words::interval(p.interval()))));
        let cells = [figure("As it is", &pct(p.a())), figure("With the change", &pct(p.b())), difference];
        let cells = cells.into_iter().map(|cell| self.column(0.0, cell)).collect();
        let apart = self.px(grid.pane as f32);
        form.push(if self.kit.large() {
            Node::flow_plain(apart, 0, cells)
        } else {
            Node::row(apart, Bias::START, cells)
        });
        form.push(self.column(0.0, self.compared_words(x, r)));
        if !r.changed.is_empty() {
            let shown = if all { r.changed.len() } else { r.changed.len().min(SHOWN) };
            let mut rows: Vec<Node> = r.changed[..shown].iter().map(|hand| self.changed_row(hand)).collect();
            if r.changed.len() > SHOWN {
                let words = if all { "Fewer".to_string() } else { format!("All {}", r.changed.len()) };
                rows.push(self.flush(self.act(&words, PLAIN, ALL)));
            }
            form.push(self.labelled("The hands that changed", rows));
        }
        self.form(form)
    }

    fn compared_words(&self, x: &Compared, r: &Comparison) -> Vec<Node> {
        // Kotlin's page says a card it has no name for as its number.
        let said = compare_words::all(r, &x.ask, "the change", &|c| format!("#{c}"));
        let mut words: Vec<Node> = said.iter().skip(1).map(|words| self.words(words)).collect();
        let again = if r.rechecked > 0 {
            format!(" · {} undecided hands searched again with five times the room", r.rechecked)
        } else {
            String::new()
        };
        words.push(self.quiet(&format!(
            "{} hands dealt both ways · {} maps searched, {} already known{again}",
            count(r.paired.hands()),
            count(r.mapped_a.wrapping_add(r.mapped_b)),
            count(r.cached_a.wrapping_add(r.cached_b))
        )));
        words
    }

    /// `ChangedRow`: a hand whose answer the change turned, and it opened either way.
    fn changed_row(&self, hand: &ChangedHand) -> Node {
        let names: Vec<String> = hand.hand_b.iter().map(|c| name(self.app, *c)).collect();
        let answers = format!("As it is {}; with the change {}.", answer_words(hand.a), answer_words(hand.b));
        let number = self.faint(&format!("#{}", hand.k.wrapping_add(1)));
        let said = self.column(0.0, vec![self.lines(&names.join(", "), false, 2), self.words(&answers)]);
        self.row(
            10.0,
            vec![
                number.outside(vec![Modifier::Width(self.px(48.0))]),
                said.weighted(1.0, true),
                self.act("As it is", PLAIN, format!("{AS_IS}{}", hand.k)),
                self.act("With it", PLAIN, format!("{WITH}{}", hand.k)),
            ],
        )
    }

    /// `SeriesSetupPanel`: the field the versions play, what the engine plays of every deck, how many seeds, and the start.
    fn series_setup(&self, x: &Compare, kit: &GoldfishKit) -> Node {
        let words = "Both versions play the same best-of-three matches against each deck of the field — the same seeds, \
                     each deck going first in game 1 once a pair, the loser choosing after, each side's plan put in \
                     before games 2 and 3 — by the app's own search at Fast. The difference is read match by match.";
        let mut parts = vec![self.quiet(words)];
        let Some((versions, other)) = x.versions(self.app, kit) else {
            parts.push(self.words("Choose the change, or the deck."));
            return self.column(10.0, parts);
        };
        let f = series::field(self.app, [&versions[0], &versions[1]], other.as_deref(), kit, &[]);
        parts.extend(self.series_field(&f));
        let pairs = SEEDS.map(|n| n.to_string());
        let pairs: Vec<&str> = pairs.iter().map(String::as_str).collect();
        let row =
            vec![self.label("Seed pairs"), self.choice_row(SEEDS.iter().position(|n| *n == x.pairs), &pairs, PAIRS)];
        parts.push(self.row(8.0, row));
        let matches = f.opponents.len() * usize::try_from(x.pairs).unwrap_or(0) * 4;
        parts.push(self.words(&format!(
            "{matches} matches, {} each version: about a minute a match on a desk, a few at a time. Stop keeps what is \
             played.",
            matches / 2
        )));
        let why = x.unwritten(self.app, kit).map(|(words, _)| words).or_else(|| refusal(&f));
        parts.extend(why.as_ref().map(|why| self.medium(why, None)));
        let playing = self.app.held::<Series>().is_some_and(|s| s.playing().is_some());
        let why = why.or_else(|| playing.then(|| "A series is playing".to_string()));
        parts.push(self.flush(self.unless("Play the matches", PRIMARY, PLAY, why.as_deref())));
        self.column(10.0, parts)
    }

    fn series_field(&self, f: &Field) -> Vec<Node> {
        let web = f.web.as_ref().map(|web| format!(" · {web}")).unwrap_or_default();
        let mut parts = vec![self.label(&format!("The field{web}"))];
        let total: f64 = f.opponents.iter().map(|o| o.share).sum();
        let total = if total > 0.0 { total } else { 1.0 };
        for (o, c) in f.opponents.iter().zip(f.coverage.iter().skip(2)) {
            let share = format!("{} of the field", series_compare::pct(o.share / total));
            // Mostly blanks is what to notice: in Medium, the rest quiet.
            let plays = format!("plays {}", series_compare::pct(c.share()));
            let plays = if c.share() < FLOOR {
                self.medium(&format!("{plays} · mostly blanks"), Some(1))
            } else {
                self.lines(&plays, true, 1)
            };
            let row = vec![self.lines(&o.deck.name, false, 1).weighted(1.0, true), self.lines(&share, false, 1), plays];
            parts.push(self.line(10.0, row));
        }
        // Where nothing is left to play, why it cannot says it.
        parts.extend(f.left_out().filter(|_| !f.opponents.is_empty()).map(|left| self.words(&left)));
        parts.extend(f.coverage.iter().take(2).map(|c| {
            let share = series_compare::pct(c.share());
            self.words(&format!("{}: the engine plays {share} of its Main Deck.", c.name))
        }));
        parts
    }

    /// `SeriesResultPanel`: a series as far as it has gone.
    fn series_result(&self, run: &SeriesRun) -> Node {
        let held = self.app.held::<Series>();
        let playing = held.is_some_and(|s| s.playing() == Some(&run.id));
        let reading = series_compare::read(run);
        let label = if kotlin::is_blank(&run.label) {
            format!("{} against {}", run.name_a, run.name_b)
        } else {
            run.label.clone()
        };
        let mut parts = vec![self.words(&label), self.medium(&series_compare::headline(&reading, playing), None)];
        for o in &reading.opponents {
            let p = &o.paired;
            let points = series_compare::points;
            let (low, high) = p.interval();
            let none = p.hands() == 0;
            let said = if none {
                "nothing paired yet".to_string()
            } else {
                format!(
                    "A {} · B {} · {} ({} to {}) · {}",
                    series_compare::pct(p.a()),
                    series_compare::pct(p.b()),
                    points(p.difference()),
                    points(low),
                    points(high),
                    p.hands()
                )
            };
            let row = vec![self.lines(&o.name, false, 1).weighted(1.0, true), self.lines(&said, none, 1)];
            parts.push(self.line(10.0, row));
        }
        let covered: Vec<String> =
            run.covered().map(|c| format!("{} {}", c.name, series_compare::pct(c.share()))).collect();
        parts.extend(run.left_out().map(|left| self.words(&left)));
        parts.push(self.quiet(&format!(
            "{} of {} matches, search {} at {}. What the engine plays: {}. Unwritten cards are blanks and battle \
             effects inert: the app's measurement under those limits.",
            run.played(),
            run.total(),
            run.version,
            run.strength,
            covered.join(", ")
        )));
        parts.extend(held.and_then(|s| s.problem.as_ref()).map(|why| self.medium(why, None)));
        if playing {
            let why = held.is_some_and(Series::stopping).then_some("Stopping");
            parts.push(self.flush(self.unless("Stop", PLAIN, STOP_MATCHES, why)));
        }
        self.column(10.0, parts).with(Modifier::FillMaxWidth)
    }
}
