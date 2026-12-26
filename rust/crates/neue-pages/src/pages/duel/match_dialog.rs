//! Starting Ai against Ai (`AiVsAi.kt`'s `AiVsAiDialog`): each seat's deck and connection, the turns and the budget it is held
//! to, and what it may cost, said beside the action that spends it.

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::ai::brain::brain_pairs;
use neue_core::ai::providers::prices;
use neue_core::duel::matches::ai_match;
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::MatchSeat;
use neue_core::duel::net::duel_wire::{ACTIVATIONS, FULL, SUMMONS};
use neue_core::duel::search::search_player::Strength;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::stored::generated::AiConnection;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens as sizes;

use super::brain_pairs as series;
use super::combos::labelled;
use super::duels::Duels;
use super::match_bar::tokens;
use super::matches::{self, MatchChoice, SEARCH_PROVIDER, called, player_name, price_of, search};
use super::reviews::version_in_use;
use super::seat_dialog::thousands;
use super::setup::{DeckChoice, choices};
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Drawn, Field, Menu, Row, Stands};

const TITLE: &str = "Ai vs Ai";
const DECK: &str = "duel:match:deck:";
const CONNECTION: &str = "duel:match:connection:";
const TURNS: &str = "duel:match:turns:";
const BUDGET: &str = "duel:match:budget:";
const MORE: &str = "duel:match:more";
const SEED: &str = "duel:match:seed";
const WINDOWS: &str = "duel:match:windows:";
const BLANK: &str = "duel:match:blank:";
const PAIRS: &str = "duel:match:pairs:";
const CANCEL: &str = "duel:match:cancel";
const START: &str = "duel:match:start";

const TURN_CAPS: [i32; 4] = [6, 12, 20, 40];
/// What each seat is asked about, and what it is called.
const ASKED: [(&str, &str); 3] =
    [(FULL, "Attacks and phases too"), (SUMMONS, "Summons too"), (ACTIVATIONS, "On activations")];
/// The most digits of a seed.
const DIGITS: usize = 12;

/// `connectionWords(c)`: a connection by its name and its model.
fn connection_words(c: &AiConnection) -> String {
    if c.provider == SEARCH_PROVIDER {
        return "Search \u{b7} the app's own, no key".into();
    }
    let name = called(c);
    if kotlin::is_blank(&c.model) { name.to_string() } else { format!("{name} \u{b7} {}", c.model) }
}

/// Each seat's deck and connection, a place among those there are.
struct Seated {
    deck: [usize; 2],
    connection: [usize; 2],
}

/// "Ai vs Ai".
struct AiVsAi {
    decks: Rc<Vec<DeckChoice>>,
    connections: Rc<Vec<AiConnection>>,
    seated: Rc<RefCell<Seated>>,
    /// The seat at the bottom of the table, which stands first.
    near: usize,
    seed: String,
    turns: i32,
    windows: &'static str,
    /// The budget chosen; none while it follows the turns.
    budget: Option<i64>,
    more: bool,
    /// The seat that plays without its brain.
    blank: Option<usize>,
    pairs: i32,
    writing: Option<Writing>,
}

/// Opens it, once.
pub(super) fn open(app: &mut App) {
    if crate::GUESTS_ALONE {
        return;
    }
    if app.top_dialog().is_some_and(|d| d.title(app) == TITLE) {
        return;
    }
    let near = usize::from(app.held::<Duels>().is_some_and(|d| d.bottom == 1));
    let decks = choices(app);
    let ai = &app.settings().ai;
    // Every connection, then the app's own search.
    let mut connections = ai.connections.clone();
    connections.push(search());
    let active = ai.connections.iter().position(|c| Some(&c.id) == ai.active.as_ref()).unwrap_or(0);
    // Two different sessions: the top seat takes another connection when there is one.
    let other = ai.connections.iter().position(|c| c.id != connections[active].id).unwrap_or(active);
    let seats = |bottom: usize, top: usize| if near == 0 { [bottom, top] } else { [top, bottom] };
    let seated = Seated { deck: seats(0, usize::from(decks.len() > 1)), connection: seats(active, other) };
    app.open_dialog(AiVsAi {
        decks: Rc::new(decks),
        connections: Rc::new(connections),
        seated: Rc::new(RefCell::new(seated)),
        near,
        seed: String::new(),
        turns: 12,
        // Every moment a player answers at a real table.
        windows: FULL,
        budget: None,
        more: false,
        blank: None,
        pairs: 0,
        writing: None,
    });
}

impl AiVsAi {
    fn budget(&self) -> i64 {
        self.budget.unwrap_or_else(|| ai_match::budget_for(self.turns))
    }

    fn rules(&self) -> MatchRules {
        MatchRules {
            turn_cap: self.turns,
            windows: self.windows.into(),
            token_cap: self.budget(),
            ..MatchRules::default()
        }
    }

    fn connection(&self, i: usize) -> &AiConnection {
        &self.connections[self.seated.borrow().connection[i]]
    }

    /// Each seat's player as the table names it, two of one name told apart.
    fn names(&self) -> [String; 2] {
        let [a, b] = [0, 1].map(|i| player_name(Some(self.connection(i))));
        if a == b { [format!("{a} A"), format!("{b} B")] } else { [a, b] }
    }

    fn choice(&self, app: &App) -> MatchChoice {
        let names = self.names();
        let seat = |i: usize| {
            let deck = &self.decks[self.seated.borrow().deck[i]];
            let c = self.connection(i);
            let search = c.provider == SEARCH_PROVIDER;
            let codes = |cards: &[CardId]| cards.iter().map(|c| c.0).collect();
            // A search's record names its version and its strength.
            let model = match app.held::<Duels>().filter(|_| search) {
                Some(duels) => {
                    let strength = Strength::of(&app.settings().duel.ai_strength);
                    format!("{} \u{b7} {}", version_in_use(&duels.store).name(), strength.label())
                }
                None => c.model.clone(),
            };
            MatchSeat {
                name: names[i].clone(),
                deck_id: deck.id.clone(),
                deck_name: deck.name.strip_suffix(" (the builder)").unwrap_or(&deck.name).to_string(),
                main: codes(&deck.deck.main),
                extra: codes(&deck.deck.extra),
                connection: called(c).to_string(),
                model,
                no_brain: self.blank == Some(i) && !search,
            }
        };
        MatchChoice {
            seats: [seat(0), seat(1)],
            connections: [0, 1].map(|i| self.connection(i).clone()),
            seed: kotlin::to_long_or_null(kotlin::trim(&self.seed)),
            rules: self.rules(),
            series: None,
        }
    }

    fn problems(&self, app: &App) -> Vec<String> {
        matches::problems(app, app.held::<Duels>(), &self.choice(app))
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(input));
        match wrote {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                let said = self.writing.as_ref().map_or("", |w| w.field.text());
                let digits: String = said.chars().filter(char::is_ascii_digit).take(DIGITS).collect();
                if digits != said {
                    self.writing = Some(Writing::new(SEED, &digits, false));
                }
                self.seed = digits;
            }
        }
        true
    }

    /// The decks, or the connections, a seat may have, each a row.
    fn menu(&self, of: &str, i: usize, at: (f32, f32)) -> Menu {
        let decks = of == DECK;
        let words: Vec<String> = if decks {
            self.decks.iter().map(|d| d.name.clone()).collect()
        } else {
            self.connections.iter().map(connection_words).collect()
        };
        let seated = self.seated.borrow();
        let now = if decks { seated.deck[i] } else { seated.connection[i] };
        let rows = words.into_iter().enumerate().map(|(k, words)| {
            let to = Rc::clone(&self.seated);
            let pick = move |_: &mut App| {
                let mut seated = to.borrow_mut();
                let place = if decks { &mut seated.deck[i] } else { &mut seated.connection[i] };
                *place = k;
            };
            Row::new(k.to_string(), words, pick).chosen(now == k)
        });
        Menu::new(if decks { "matchdeck" } else { "matchconnection" }, at, rows.collect())
    }

    fn begin(&mut self, app: &mut App) -> After {
        let choice = self.choice(app);
        let why = match self.blank.filter(|_| self.pairs > 0) {
            Some(seat) => series::start(app, &choice, seat, self.pairs),
            None => matches::start(app, &choice),
        };
        let Some(why) = why else { return After::Closes };
        app.note(why);
        After::Stays
    }

    /// A seat: its name, its deck and its connection.
    fn seat(&self, kit: &Kit, app: &App, i: usize) -> Node {
        let unit = sizes().grid.unit as f32;
        let menu = |name: &str, label: &str, value: &str| {
            kit.choice_menu(value).outside(vec![
                Modifier::Describes(label.to_string()),
                Modifier::Press(
                    Press::new(format!("{name}{i}")).caption(format!("Choose the {}", kotlin::lowercase(label))),
                ),
            ])
        };
        let deck = &self.decks[self.seated.borrow().deck[i]].name;
        let deck = labelled(kit, "Deck", vec![menu(DECK, "Deck", deck)]);
        let c = self.connection(i);
        let mut held = vec![menu(CONNECTION, "Connection", &connection_words(c))];
        if c.provider == SEARCH_PROVIDER {
            let st = Strength::of(&app.settings().duel.ai_strength);
            let words = format!(
                "Searches every line the written effects allow: {}, {} engine moves over {} guesses at the other hand a \
                 decision. A card with no written effect plays as its printed facts.",
                st.label(),
                thousands(st.moves()),
                st.worlds()
            );
            held.push(kit.words(&words, false, true));
        }
        let connection = labelled(kit, "Connection", held);
        let which = kit.words(if i == self.near { "Bottom seat" } else { "Top seat" }, true, false);
        let gap = kit.px(unit * 2.0);
        let mut parts = vec![which];
        parts.extend(beside(kit, app, deck, connection));
        Node::column(gap, Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    fn options(&self, kit: &Kit) -> Vec<Node> {
        let quiet = |words: &str| kit.words(words, false, true);
        let (said, caret) = parts::written(self.writing.as_ref(), SEED, &self.seed);
        let seed = kit
            .field_typed(said, Some("Seed"), "A fresh one each match", caret, None)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(SEED))])
            .named(SEED);
        let asked = ASKED.iter().position(|(kept, _)| *kept == self.windows);
        let windows = row(kit, WINDOWS, asked, ASKED.iter().map(|(_, words)| (*words).to_string()));
        let blank = self.blank.map_or(0, |i| i + 1);
        let who = std::iter::once("Both with it".to_string())
            .chain(self.names().into_iter().map(|name| format!("{name} without")));
        let brain = row(kit, BLANK, Some(blank), who);
        let mut parts = vec![
            seed,
            quiet("The same seed deals the same hands."),
            labelled(
                kit,
                "Response windows",
                vec![windows, quiet("When the other player is asked whether it responds.")],
            ),
            labelled(
                kit,
                "Without its brain",
                vec![
                    brain,
                    quiet(
                        "A seat without its brain plays with no guide, playbook or study. Played on the same seed both \
                         ways, Test scores pairs the two: does the brain help.",
                    ),
                ],
            ),
        ];
        if self.blank.is_some() {
            let counts = brain_pairs::COUNTS;
            let words = counts.iter().map(|n| if *n == 0 { "Off".to_string() } else { n.to_string() });
            let picked = row(kit, PAIRS, counts.iter().position(|n| *n == self.pairs), words);
            parts.push(labelled(kit, "Pairs, played by themselves", vec![picked, quiet(&self.pairs_words())]));
        }
        parts
    }

    fn pairs_words(&self) -> String {
        if self.pairs == 0 {
            return "Off: one match. Or play each deal both ways, one match after another, from this one Start.".into();
        }
        let words = brain_pairs::words(kotlin::to_long_or_null(kotlin::trim(&self.seed)).unwrap_or(0), self.pairs);
        let words = if kotlin::is_blank(&self.seed) {
            let before = words.split_once(" on seeds").map_or(words.as_str(), |(before, _)| before);
            format!("{before}, from a fresh seed")
        } else {
            words
        };
        format!("{words}. Each match spends as above; Stop ends the series.")
    }
}

/// Two parts side by side a gutter apart, or on a phone one under the other.
fn beside(kit: &Kit, app: &App, one: Node, two: Node) -> Vec<Node> {
    if app.builder.form.phone() {
        return vec![one.with(Modifier::FillMaxWidth), two.with(Modifier::FillMaxWidth)];
    }
    let gutter = kit.px(sizes().grid.gutter as f32);
    vec![
        Node::row(gutter, Bias::START, vec![one.weighted(1.0, true), two.weighted(1.0, true)])
            .with(Modifier::FillMaxWidth),
    ]
}

/// A row of words to choose one of.
fn row(kit: &Kit, name: &str, now: Option<usize>, words: impl Iterator<Item = String>) -> Node {
    let words = words.enumerate().map(|(i, words)| {
        let on = now == Some(i);
        kit.chosen_word(&words, on, on).pressing(Press::new(format!("{name}{i}")))
    });
    Node::flow(0, Along::Start, 0, words.collect()).outside(vec![kit.flush_start()])
}

impl Dialog for AiVsAi {
    fn title(&self, _: &App) -> String {
        TITLE.into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let words = "Two Ai players play each other, each seeing only its own hand, deck guide and combos. You watch both \
                     hands. Your own duel waits, untouched.";
        Some(words.into())
    }

    /// It is the page's own: the bar stands clear of it.
    fn stands(&self) -> Stands {
        Stands::Page
    }

    fn width(&self) -> f32 {
        600.0
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let quiet = |words: &str| kit.words(words, false, true);
        let mut parts: Vec<Node> = [self.near, 1 - self.near].map(|i| self.seat(kit, app, i)).into();
        parts.push(Node::space());
        let caps =
            row(kit, TURNS, TURN_CAPS.iter().position(|n| *n == self.turns), TURN_CAPS.iter().map(ToString::to_string));
        let turns = labelled(kit, "Turns at most", vec![caps, quiet("Then a draw by limit.")]);
        let budgets = ai_match::BUDGETS;
        let budget = self.budget();
        let sums = row(kit, BUDGET, budgets.iter().position(|b| *b == budget), budgets.iter().map(|b| tokens(*b)));
        let sums = labelled(kit, "Token budget", vec![sums, quiet("Both players together.")]);
        parts.extend(beside(kit, app, turns, sums));
        if ai_match::cost(&self.rules()).capped() {
            let words = format!(
                "{} stops it at about turn {}, decided on life points.",
                tokens(budget),
                ai_match::stops_at(budget)
            );
            parts.push(kit.words(&words, true, false));
        }
        let opens = ActionStyle { opens: !self.more, ..ActionStyle::default() };
        let more = kit.action(if self.more { "Fewer options" } else { "More options" }, opens);
        parts.push(more.pressing(Press::new(MORE)).outside(vec![kit.flush_start()]));
        if self.more {
            parts.extend(self.options(kit));
        }
        let mut last = vec![quiet(
            "Each turn costs both players a few requests. The budget is a hard stop: past it the player ahead on life \
             points wins, or it is a draw when they are level. Stop ends both at once.",
        )];
        last.extend(self.problems(app).iter().map(|why| kit.words(why, true, false)));
        parts.push(Node::column(0, Bias::START, last));
        let gap = kit.px(sizes().grid.line as f32);
        Some(Node::column(gap, Bias::START, parts).with(Modifier::WidthIn(room, INFINITY)))
    }

    /// What it may spend, beside the action that spends it: in tokens, and in money at each seat's list prices.
    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let cost = ai_match::cost(&self.rules());
        let prices: Vec<_> = [0, 1].iter().map(|i| price_of(self.connection(*i))).collect();
        let most = if cost.capped() { "" } else { " at most" };
        let spends =
            format!("\u{2248} {} tokens{most} \u{b7} stops at {}", tokens(cost.estimate), tokens(self.budget()));
        let phone = app.builder.form.phone();
        let line = |words: &str| {
            if phone { kit.words(words, false, true) } else { super::table::line_of(kit, words, false, true, 1) }
        };
        let end = kit.px((sizes().grid.unit * 2) as f32);
        let words = vec![line(&spends), line(&prices::words(ai_match::dollars(&cost, &prices)))];
        let words = Node::column(0, Bias::START, words);
        let why = self.problems(app).into_iter().next();
        let primary = ActionStyle { primary: true, disabled: why.is_some(), ..ActionStyle::default() };
        let start = if self.pairs > 0 && self.blank.is_some() {
            format!("Start {} pairs", self.pairs)
        } else {
            "Start the match".to_string()
        };
        let cancel = kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL));
        let start = kit.action(&start, primary).pressing(Press::new(START).unless(why.is_some(), why.as_deref()));
        if phone {
            // A line of its own over the two words, in as many lines as it needs: never cut.
            return vec![words.with(Modifier::FillMaxWidth), cancel, start];
        }
        let words = words.with(Modifier::Padding(0, 0, end, 0));
        // In the middle of the row, whose actions stand at its top.
        let words =
            Node::stack((Bias::START, Bias::CENTER), vec![words]).with(Modifier::HeightIn(kit.line(), INFINITY));
        let row = vec![words.weighted(1.0, false), cancel, start];
        // One row, whose words give way before its actions do.
        vec![Node::row_along(kit.px(8.0), Along::At(Bias::END), Bias::START, row).with(Modifier::FillMaxWidth)]
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        for of in [DECK, CONNECTION] {
            if let Some(i) = name.strip_prefix(of).and_then(|i| i.parse().ok()) {
                self.writing = None;
                app.menu = Some(self.menu(of, i, drawn.under_choice(name)));
                return After::Stays;
            }
        }
        self.chose(app, name)
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        let at = |of: &str| name.strip_prefix(of).and_then(|i| i.parse::<usize>().ok());
        if let Some(turns) = at(TURNS).and_then(|i| TURN_CAPS.get(i)) {
            self.turns = *turns;
        } else if let Some(budget) = at(BUDGET).and_then(|i| ai_match::BUDGETS.get(i)) {
            self.budget = Some(*budget);
        } else if let Some((windows, _)) = at(WINDOWS).and_then(|i| ASKED.get(i)) {
            self.windows = windows;
        } else if let Some(i) = at(BLANK) {
            self.blank = i.checked_sub(1);
        } else if let Some(pairs) = at(PAIRS).and_then(|i| brain_pairs::COUNTS.get(i)) {
            self.pairs = *pairs;
        } else {
            match name {
                MORE => self.more = !self.more,
                SEED => self.writing = Some(Writing::new(SEED, &self.seed, false)),
                CANCEL => return After::Closes,
                START => return self.begin(app),
                _ => {}
            }
        }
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
