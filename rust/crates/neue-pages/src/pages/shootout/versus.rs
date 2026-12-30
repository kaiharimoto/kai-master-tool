//! Card against card (`ShootoutVersusView.kt`): the two cards chosen, hands judged from either deck without being told which,
//! and what they say: which card is better on its own, beside which others, and which deck does better.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin::{is_blank, trim};
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_filter::CardFilter;
use neue_core::search::search_query::SearchScope;
use neue_core::shootout::bench::shootout_words as words;
use neue_core::shootout::model::ratings::Estimate;
use neue_core::shootout::model::trial::{Answer, Stratum};
use neue_core::shootout::versus::versus_results::{VersusResults, VersusSide};
use neue_core::shootout::versus::versus_run::SESSION_MS;
use neue_core::shootout::versus::versus_words as said;
use neue_kit::grounds::Ground;
use neue_kit::kit::Kit;
use neue_kit::layout::{Along, Bias, Modifier, Node, kotlin_round};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::axis::{Axis, ROW};
use super::hands::How;
use super::results::PROSE;
use super::setup::READ;
use super::{OPENS, PLAIN, PRIMARY, Sheet, chord, nought};
use crate::builder::CARD_RATIO;
use crate::cursor;
use crate::faces::{self, Shown, Slot};
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Drawn, Field, Menu, Room, Row, Stands};
use crate::shootout::versus::Phase;
use crate::shootout::{Dealt, Shootouts};

/// A card of the deck to weigh, by passcode; which turns, by place; an earlier comparison, by place.
const CARD: &str = "versus:card:";
const TURN: &str = "versus:turn:";
const TURN_MENU: &str = "versus:turn";
const SUBSTITUTE: &str = "versus:substitute";
const BEGIN: &str = "versus:begin";
const EARLIER: &str = "versus:earlier:";
const MORE: &str = "versus:more:";
const OTHERS: &str = "versus:others";
const PARTNERS: &str = "versus:partners";
const STOP: &str = "versus:stop";

const BOTH: &str = "Both turns";

pub(super) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    app.with(|s: &mut Shootouts, app| {
        let at = |prefix: &str| name.strip_prefix(prefix).and_then(|at| at.parse::<usize>().ok());
        if let Some(card) = name.strip_prefix(CARD).and_then(|card| card.parse().ok()) {
            s.compare_card(card);
        } else if let Some(at) = at(TURN) {
            s.versus.pinned = at.checked_sub(1).and_then(|at| s.versus_strata().get(at).copied());
        } else if let Some((at, shows)) = at(EARLIER).map(|at| (at, true)).or(at(MORE).map(|at| (at, false))) {
            if let Some((pick, _)) = s.versus.earlier.get(at).copied() {
                s.resume(app, pick, shows);
            }
        } else {
            match name {
                TURN_MENU => app.menu = Some(turn_menu(s, drawn.under_choice(TURN_MENU))),
                SUBSTITUTE => app.open_dialog(Chooser::default()),
                BEGIN => s.compare(app, false),
                OTHERS => s.versus_setup(app),
                PARTNERS => s.partners = !s.partners,
                STOP => s.versus_stop(),
                _ => return false,
            }
        }
        true
    })
}

fn turn_menu(s: &Shootouts, at: (f32, f32)) -> Menu {
    let row = |of: Option<Stratum>| {
        let does = move |app: &mut App| app.with(|s: &mut Shootouts, _| s.versus.pinned = of);
        let words = of.map_or(BOTH, words::situation);
        Row::new(of.map_or("both", Stratum::name), words, does).chosen(s.versus.pinned == of)
    };
    let rows = std::iter::once(None).chain(s.versus_strata().into_iter().map(Some)).map(row);
    Menu::new("versusturn", at, rows.collect())
}

/// `runVersus`: the page's keys while it is open. Whether the key was its own.
pub(super) fn run(app: &mut App, action: DeskAction, answer: Option<Answer>) -> bool {
    app.with(|s: &mut Shootouts, app| {
        if let Some(answer) = answer {
            s.versus_answer(answer);
            return true;
        }
        match action {
            DeskAction::ShootoutDrawMine | DeskAction::ShootoutDrawTheirs if s.compares() => {
                s.versus_draw(action == DeskAction::ShootoutDrawTheirs);
            }
            DeskAction::ShootoutStart if s.versus.phase == Phase::Setup => s.compare(app, false),
            DeskAction::ShootoutStop | DeskAction::ShootoutResults => s.versus_stop(),
            DeskAction::ShootoutDrawMine
            | DeskAction::ShootoutDrawTheirs
            | DeskAction::ShootoutStart
            | DeskAction::ShootoutLeft
            | DeskAction::ShootoutRight
            | DeskAction::ShootoutAccept
            | DeskAction::ShootoutTrust => {}
            _ => return false,
        }
        true
    })
}

/// A sentence begun again as part of another (`replaceFirstChar { it.lowercase() }`).
fn joined(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| neue_core::kotlin::lowercase(&first.to_string()) + letters.as_str())
}

/// A part of the results: its title, what it says of the two, the number that rests on, and a line of how it was read.
struct Section<'a> {
    title: &'a str,
    verdict: String,
    worth: Estimate,
    help: &'a str,
}

impl Sheet<'_> {
    pub fn versus(&self, room: Room) -> Node {
        match self.s.versus.phase {
            Phase::Setup => self.versus_setup(),
            Phase::Trial => self.versus_trial(room),
            Phase::Results => self.versus_results(),
        }
    }

    /// `VersusSetup`.
    fn versus_setup(&self) -> Node {
        let (kit, s) = (self.kit, self.s);
        let v = &s.versus;
        if s.input.is_none() {
            return match &s.problem {
                Some(problem) => parts::empty(kit, "Nothing to deal yet.", problem, None),
                None => self.working("Reading the deck"),
            };
        }
        let about = "The deck is the same either way but for one card: the substitute takes the place of every copy. Each \
                     hand comes from one deck or the other, about half each, and is judged on the same five answers as any \
                     Shootout hand. Going second, the card drawn for your turn is rated apart from the opening five.";
        let mut page = vec![self.held(READ, 10.0, vec![self.title("Compare two cards", 1), self.words(about)])];
        let thumb = if self.phone { 56.0 } else { 72.0 };
        let chosen = v.card.map(|card| format!(" · {}", self.card(card))).unwrap_or_default();
        let cards = s.deck_cards().into_iter().map(|(id, copies)| {
            let press = Press::labelled(format!("{CARD}{id}"), self.card(id));
            self.pick(id, thumb, v.card == Some(id), Some(&format!("×{copies}")), press)
        });
        page.push(self.column(
            8.0,
            vec![
                kit.label(&format!("1 · The card in your deck{chosen}"), false),
                self.flow((8.0, 8.0), cards.collect()),
            ],
        ));
        let mut row = Vec::new();
        let mut words = Vec::new();
        if let Some(sub) = v.substitute {
            let press = Press::labelled(SUBSTITUTE, self.card(sub));
            row.push(self.pick(sub, thumb, true, None, press));
            words.push(self.medium(&self.card(sub), Some(1)));
            let place = v.card.map(|card| format!("In place of every copy of {}", self.card(card)));
            words.push(self.words(place.as_deref().unwrap_or("Choose the card it replaces")));
        }
        let (choose, off) = (if v.substitute.is_none() { "Choose a card" } else { "Change" }, v.card.is_none());
        let why = Some("Choose the card in your deck first");
        words.push(self.flush(self.act_unless(choose, OPENS, SUBSTITUTE, off, why)));
        row.push(self.column(6.0, words).weighted(1.0, false));
        page.push(self.column(8.0, vec![kit.label("2 · Its substitute", false), self.row(16.0, row)]));

        let strata = s.versus_strata();
        let which = if self.phone {
            self.choice_menu(v.pinned.map_or(BOTH, words::situation), TURN_MENU, "hands", Modifier::FillMaxWidth)
        } else {
            let mut options = vec![BOTH];
            options.extend(strata.iter().map(|of| words::stratum(*of)));
            let at = v.pinned.and_then(|pin| strata.iter().position(|of| *of == pin)).map_or(0, |at| at + 1);
            self.flush(self.choice_row(at, &options, TURN))
        };
        let mut hands = vec![kit.section("Which hands"), which];
        if s.stand.is_some() && !self.alone() {
            hands.push(
                self.quiet(
                    "Against an opponent the cards are compared in game 1: a siding plan may take the card out.",
                ),
            );
        }
        page.push(self.column(8.0, hands));
        let problem = s.versus_problem(self.app);
        let off = problem.is_some() || v.thinking;
        let begin = self.act_unless("Begin", PRIMARY, BEGIN, off, problem.as_deref());
        let begin = std::iter::once(begin).chain(self.key(DeskAction::ShootoutStart));
        page.push(self.flush(self.row(8.0, begin.collect())));
        if !v.earlier.is_empty() {
            let label = kit.section("Earlier comparisons");
            let mut list = vec![label.outside(vec![Modifier::Padding(0, 0, 0, self.px(6.0))])];
            let down = self.px(4.0);
            list.extend(v.earlier.iter().enumerate().map(|(i, (pick, hands))| {
                let both = format!("{} for {}", self.card(pick.substitute), self.card(pick.card));
                let row = vec![
                    self.lines(&both, false, 1).weighted(1.0, true),
                    self.lines(&words::hands(*hands), true, 1),
                    self.act("Results", PLAIN, format!("{EARLIER}{i}")),
                    self.act("Judge more", PLAIN, format!("{MORE}{i}")),
                ];
                self.row(12.0, row).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
            }));
            page.push(self.held(READ, 0.0, list));
        }
        page.push(self.quiet(
            "About ten minutes is a session. Stop whenever you like: every answer is kept with these two cards, apart from \
             the deck's own ratings, and carries over to the next session.",
        ));
        self.scrolls(20.0, page)
    }

    /// `PickCard`: a card to pick, its copies over it; chosen, the focus triangle at its corner.
    fn pick(&self, id: i32, width: f32, selected: bool, tag: Option<&str>, press: Press) -> Node {
        let kit = self.kit;
        let size = (self.px(width), self.px(width / CARD_RATIO));
        let sized = |at: (Bias, Bias), node: Node| {
            Node::stack(at, vec![node]).outside(vec![Modifier::Width(size.0), Modifier::Height(size.1)])
        };
        let mut on = vec![match self.app.builder.cards.by_id(CardId(id)) {
            Some(card) => face(kit, self.app, card, size),
            None => sized((Bias::CENTER, Bias::CENTER), self.words(&id.to_string())),
        }];
        on.extend(tag.map(|tag| {
            let across = self.px(4.0);
            let tag = kit.label(tag, false);
            let over = Modifier::Ground(Ground::Over(kit.colors.paper));
            sized((Bias::START, Bias::START), tag.outside(vec![over, Modifier::Padding(across, 0, across, 0)]))
        }));
        if selected {
            let pad = self.px(4.0);
            let mark = cursor::focus_mark_on_card(kit).outside(vec![Modifier::Padding(pad, pad, pad, pad)]);
            on.push(sized((Bias::START, Bias::END), mark));
        }
        Node::stack((Bias::START, Bias::START), on).pressing(press)
    }

    /// `VersusTrial`.
    fn versus_trial(&self, room: Room) -> Node {
        let (kit, s) = (self.kit, self.s);
        let v = &s.versus;
        let Some(dealt) = &v.dealt else { return self.working("Dealing a hand") };
        let alone = v.opponent.is_none();
        let mut above = self.situation(words::situation(dealt.proposal.stratum()), &self.versus_progress(), room);
        if v.lasted >= SESSION_MS {
            above.push(self.long_enough(false));
        }
        let mut last = Vec::new();
        if self.phone {
            last.push(Node::space().weighted(1.0, true));
        } else {
            let key = |action| chord(action).unwrap_or_default();
            let answers = format!("{}–{}", key(DeskAction::ShootoutAnswer1), key(DeskAction::ShootoutAnswer5));
            for (keys, words) in
                [(answers.as_str(), "answer"), (&key(DeskAction::ShootoutDrawMine), "draw"), ("Esc", "stop")]
            {
                last.extend(self.cap(keys));
                let label = kit.label(words, true);
                last.push(if words == "stop" { label.weighted(1.0, true) } else { label });
            }
        }
        last.push(self.act_unless("Stop and see the results", PLAIN, STOP, v.thinking, Some("Thinking")));
        let mut below = if self.lying() { Vec::new() } else { vec![self.reading_strip(None)] };
        if !self.lying() {
            below.push(self.words(words::question(alone)));
        }
        below.push(self.answer_scale(v.thinking, alone, room));
        if self.lying() && !self.one_hand() {
            below.push(self.strip_beside(None, &above, room));
        }
        below.push(self.row(6.0, last));
        if self.lying() {
            below.extend(above.split_off(1));
        }
        self.filled(above, below, room, |size| self.swiped(self.versus_hands(dealt, size), alone))
    }

    fn versus_hands(&self, dealt: &Dealt, size: (f32, f32)) -> Node {
        let drawn = self.s.versus.drawn;
        self.rated(&dealt.mine(drawn.0), dealt.theirs(drawn.1).as_ref(), How::read(0), size)
    }

    /// `progressLine`: how the two stand so far, and how long the session has gone on.
    fn versus_progress(&self) -> String {
        let v = &self.s.versus;
        let mut parts = Vec::new();
        parts.extend(v.progress.as_ref().filter(|p| p.with_card + p.with_substitute > 0).map(|p| {
            let verdict = said::verdict(&p.alone, &self.card(p.card), &self.card(p.substitute));
            format!("{verdict} on its own, {}", said::known(&p.alone))
        }));
        parts.push(format!("{} this session", words::hands(v.answers)));
        if v.lasted >= 60_000 {
            parts.push(format!("{} min", v.lasted / 60_000));
        }
        parts.join(" · ")
    }

    /// `VersusResultsView`.
    fn versus_results(&self) -> Node {
        let v = &self.s.versus;
        let Some(r) = &v.results else {
            if v.thinking {
                return self.working("Reading every hand");
            }
            let pad = self.px(32.0);
            return self.words("No results yet.").outside(vec![Modifier::Padding(pad, pad, pad, pad)]);
        };
        let (card, sub) = (self.card(r.card), self.card(r.substitute));
        let ends = |s: &VersusSide| [Some(s.alone), s.drawn, Some(s.overall)];
        let axis = Axis::from(r.sides.iter().flat_map(ends).flatten().chain([r.alone, r.overall]));
        let size = if self.phone { 48.0 } else { 64.0 };
        let counts = format!(
            "{} with {card} · {} with {sub} · {} judged in all",
            words::hands(r.with_card),
            words::hands(r.with_substitute),
            words::hands(r.answered)
        );
        let named = self.column(4.0, vec![self.title(&format!("{sub} for {card}"), 2), self.words(&counts)]);
        let head = vec![
            self.hand_card(r.card, size, None, How::read(10), 0),
            self.quiet("against"),
            self.hand_card(r.substitute, size, None, How::read(10), 1),
            named.outside(vec![Modifier::Padding(self.px(8.0), 0, 0, 0)]).weighted(1.0, true),
        ];
        let mut page = vec![self.row(12.0, head)];
        if r.answered == 0 {
            let line = "Judge a few hands: the first answers stand here with their ranges.";
            page.push(parts::empty(self.kit, "No hands judged yet.", line, None));
        } else {
            let about = self.quiet(
                "Every number is in points of win chance, with its 95 % range: how much the deck gains or loses with one \
                 card in the other's place. A card is only called better once its range leaves zero behind.",
            );
            page.push(about.outside(vec![Modifier::WidthIn(0, self.px(PROSE))]));
            page.push(self.on_its_own(r, (&card, &sub), axis));
            page.push(self.partners(r, (&card, &sub)));
            page.push(self.overall(r, (&card, &sub), axis));
        }
        let does = vec![
            self.act("Choose other cards", PLAIN, OTHERS),
            self.act_unless("Judge more hands", PRIMARY, BEGIN, v.thinking, Some("Thinking")),
        ];
        page.push(self.flush(self.row(12.0, does)));
        self.scrolls(24.0, page)
    }

    fn on_its_own(&self, r: &VersusResults, (card, sub): (&str, &str), axis: Axis) -> Node {
        let mut rows = Vec::new();
        for side in &r.sides {
            let at = words::stratum(side.stratum);
            let hands = format!("{} of the report's", words::hands(side.alone_hands));
            let line = |e: &Estimate, note: &str| (said::verdict(e, card, sub), format!("{} · {note}", said::range(e)));
            rows.push(self.side_row(at, line(&side.alone, &hands), (Some(side.alone), None), axis));
            rows.extend(side.drawn.as_ref().map(|e| {
                let at = format!("{at} · as your draw");
                self.side_row(&at, line(e, "rated apart from the five"), (None, Some(*e)), axis)
            }));
        }
        let head = Section {
            title: "On its own",
            verdict: said::verdict(&r.alone, card, sub),
            worth: r.alone,
            help: "One copy in the opening hand swapped for the other, the rest of the hand the same, with what either card \
                   does beside another card set aside.",
        };
        self.section(&head, rows)
    }

    fn overall(&self, r: &VersusResults, (card, sub): (&str, &str), axis: Axis) -> Node {
        let decks = (format!("The deck with {card}"), format!("The deck with {sub}"));
        let rows = r.sides.iter().map(|side| {
            let (with, without) = (said::percent(&side.with_card), said::percent(&side.with_substitute));
            // The decks named as the section's verdict names them, so the sentence starts with its capital.
            let note = format!(
                "{} · {} · {card} is in {} hands in 10",
                said::verdict(&side.overall, &decks.0, &decks.1),
                said::range(&side.overall),
                nought(side.held_share * 10.0)
            );
            let words = format!("With {card} {with} · with {sub} {without}");
            self.side_row(words::stratum(side.stratum), (words, note), (Some(side.overall), None), axis)
        });
        let head = Section {
            title: "The deck overall",
            verdict: said::verdict(&r.overall, &decks.0, &decks.1).replace("is better", "does better"),
            worth: r.overall,
            help: "Every hand a shuffle deals, holding the card or not: how often the card turns up counts as much as what \
                   it does.",
        };
        self.section(&head, rows.collect())
    }

    /// `VersusSection`.
    fn section(&self, head: &Section<'_>, rows: Vec<Node>) -> Node {
        let rows = self.column(0.0, rows).outside(vec![self.half_a_line()]);
        let verdict = format!("{} ({})", head.verdict, said::range(&head.worth));
        self.held(PROSE, 8.0, vec![self.title(head.title, 1), self.medium(&verdict, None), self.quiet(head.help), rows])
    }

    fn half_a_line(&self) -> Modifier {
        Modifier::Padding(0, self.px(tokens().grid.line as f32 / 2.0), 0, 0)
    }

    /// `SideRow` and `OverallRow`: a situation, what it says, and its number on the axis.
    fn side_row(
        &self,
        at: &str,
        (words, note): (String, String),
        (open, draw): (Option<Estimate>, Option<Estimate>),
        axis: Axis,
    ) -> Node {
        let kit = self.kit;
        let label = kit.nu_text(
            at,
            neue_kit::kit::Role::Label,
            kit.colors.ink,
            Some(2),
            skia_safe::textlayout::TextAlign::Left,
        );
        let plot = self.plot(axis, (open, None), (draw, None));
        let down = self.px(8.0);
        let round = vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)];
        // A phone's row is too narrow for the three beside each other: its words were cut to a letter.
        if self.phone {
            let plot = plot.outside(vec![Modifier::FillMaxWidth, Modifier::Height(self.px(ROW))]);
            return self.column(2.0, vec![label, self.words(&words), self.quiet(&note), plot]).outside(round);
        }
        let wide = self.px(280.0);
        let row = vec![
            label.outside(vec![Modifier::Width(self.px(180.0))]),
            self.column(0.0, vec![self.lines(&words, false, 2), self.lines(&note, true, 2)]).weighted(1.0, true),
            plot.outside(vec![Modifier::Width(wide), Modifier::Height(self.px(ROW))]),
        ];
        self.row(16.0, row).outside(round)
    }

    /// `PartnersSection`: the cards that tell the two apart, then, on a press, every card held with them.
    fn partners(&self, r: &VersusResults, (card, sub): (&str, &str)) -> Node {
        let telling = r.telling();
        let n = telling.len();
        let verdict = if n == 0 {
            "No card tells them apart yet.".to_string()
        } else {
            format!("{n} of your cards {} them apart.", if n == 1 { "tells" } else { "tell" })
        };
        let hands = |n: usize| format!("{} of the report's", words::hands(n));
        let told = telling.iter().map(|(stratum, p)| {
            let words = said::partner(p, card, sub, &self.card(p.partner)).unwrap_or_default();
            let note = format!("{} · {} · {}", words::stratum(*stratum), said::range(&p.synergy), hands(p.hands));
            self.partner_row(p.partner, 0, &words, &note)
        });
        let all = self.s.partners;
        let mut page = vec![
            self.title("Beside your other cards", 1),
            self.medium(&verdict, None),
            self.quiet(
                "What a card held with them changes: the comparison in hands holding that card, less the two cards on their \
                 own. A card is named once its range leaves zero behind.",
            ),
            self.column(0.0, told.collect()).outside(vec![self.half_a_line()]),
            self.flush(self.act(if all { "Hide the other cards" } else { "Every card held with them" }, PLAIN, PARTNERS)),
        ];
        for side in r.sides.iter().filter(|_| all) {
            let label = self.kit.label(words::stratum(side.stratum), false);
            page.push(label.outside(vec![Modifier::Padding(0, self.px(12.0), 0, self.px(4.0))]));
            let mut others: Vec<_> = side.partners.iter().collect();
            others.sort_by(|a, b| b.both.value.total_cmp(&a.both.value));
            page.extend(others.into_iter().map(|p| {
                let verdict = joined(&said::verdict(&p.both, card, sub));
                let words = format!("Beside {}: {verdict}", self.card(p.partner));
                let note = format!("{} · {}", said::range(&p.both), hands(p.hands));
                self.partner_row(p.partner, 1 + side.stratum.ordinal(), &words, &note)
            }));
        }
        self.held(PROSE, 8.0, page)
    }

    fn partner_row(&self, partner: i32, which: usize, words: &str, note: &str) -> Node {
        let face = self.hand_card(partner, if self.phone { 32.0 } else { 40.0 }, None, How::read(11 + which), 0);
        let words = self.column(0.0, vec![self.lines(words, false, 2), self.lines(note, true, 2)]);
        let down = self.px(6.0);
        self.row(12.0, vec![face, words.weighted(1.0, true)])
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
    }
}

/// A card to pick as `NeueCard` draws it, its limit under the format played in its corner.
fn face(kit: &Kit, app: &App, card: &Card, size: (i32, i32)) -> Node {
    let state = &app.builder;
    let shown = Shown { corner: state.listed(card), ..Shown::default() };
    faces::face(kit, &app.faces, Slot::Pick(card.id.0), card, size.0, size.1, shown)
}

const FIND: &str = "chooser:find";
const TAKE: &str = "chooser:take:";
const GRID: &str = "scroll:dialog:chooser";
/// The fewest letters searched for, and the most cards shown.
const FEWEST: usize = 2;
const MOST: usize = 90;
/// The grid's height, its cards' least width and between them, in dp.
const TALL: f32 = 420.0;
const LEAST: f32 = 96.0;

/// `SubstituteChooser`: the side deck first, then any Main Deck card by name or by what it says.
#[derive(Default)]
pub(super) struct Chooser {
    query: String,
    writing: Option<Writing>,
    /// What the search found; none while too little is typed.
    found: Option<Vec<CardId>>,
}

impl Chooser {
    fn wrote(&mut self, app: &mut App, input: &crate::desk::Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                self.query = writing.field.text().to_string();
                app.scrolls.remove(GRID);
                self.found = self.searches().then(|| {
                    let found =
                        app.builder.cards.search(&self.query, &CardFilter::NONE, SearchScope::Names, MOST, || false);
                    found.cards.into_iter().filter(|card| !card.is_extra_deck()).map(|card| card.id).collect()
                });
            }
        }
        true
    }

    fn searches(&self) -> bool {
        trim(&self.query).encode_utf16().count() >= FEWEST
    }
}

impl Dialog for Chooser {
    fn stands(&self) -> Stands {
        Stands::Page
    }

    fn title(&self, _: &App) -> String {
        "Choose its substitute".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let card = app.held::<Shootouts>()?.versus.card?;
        let name = super::card_name(app, card).unwrap_or_else(|| card.to_string());
        Some(format!("It takes the place of every copy of {name}."))
    }

    fn width(&self) -> f32 {
        860.0
    }

    fn scrolls(&self) -> bool {
        false
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let s = app.held::<Shootouts>()?;
        let ids = self.found.clone().unwrap_or_else(|| s.side_cards().into_iter().map(CardId).collect());
        let cards: Vec<&Card> = ids.iter().filter_map(|id| app.builder.cards.by_id(*id)).collect();
        let (said, caret) = parts::written(self.writing.as_ref(), FIND, &self.query);
        let field = kit.field_typed(said, Some("Search"), "A name, or text: what it says", caret, None);
        let mut form = vec![
            field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(FIND))]).named(FIND),
            kit.label(if self.searches() { "Cards" } else { "From your side deck" }, false),
        ];
        if cards.is_empty() {
            let bare = is_blank(&self.query);
            let words =
                if bare { "Your side deck has no Main Deck card: type a card's name." } else { "No card matches." };
            form.push(kit.words(words, false, true));
        }
        let gap = kit.px((tokens().grid.unit * 2) as f32);
        let columns = parts::columns(room, kit.px(LEAST), gap);
        let rows = cards.chunks(columns.len()).map(|row| {
            let cell = |(card, width): (&&Card, &i32)| {
                let press = Press::labelled(format!("{TAKE}{}", card.id.0), card.name.clone());
                face(kit, app, card, (*width, kotlin_round(*width as f32 / CARD_RATIO))).pressing(press)
            };
            Node::row_along(gap, Along::Start, Bias::START, row.iter().zip(&columns).map(cell).collect())
        });
        let grid = Node::column(gap, Bias::START, rows.collect()).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(kit.px(TALL)),
            Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(GRID)),
        ]);
        form.push(grid.named(GRID));
        Some(Node::column(kit.px(tokens().grid.line as f32), Bias::START, form))
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        if name == FIND {
            self.writing = Some(Writing::new(FIND, &self.query, false));
        } else if let Some(card) = name.strip_prefix(TAKE).and_then(|card| card.parse().ok()) {
            app.with(|s: &mut Shootouts, _| s.versus.substitute = Some(card));
            return After::Closes;
        }
        After::Stays
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.wrote(app, &crate::desk::Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.wrote(app, &crate::desk::Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.wrote(app, &crate::desk::Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}
