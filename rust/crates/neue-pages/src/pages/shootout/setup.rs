//! What is about to be judged (`SetupView`): the deck and its target in words, a hand as it will look on a first visit, which
//! hands to deal and which are waiting for a plan, then Ai's part, and the one way to begin.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::shootout::bench::shootout_words as words;
use neue_core::shootout::model::trial::Stratum;
use neue_core::shootout::teach::teach_steps;
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Bias, Modifier, Node};

use super::hands::How;
use super::{GOES, PLAIN, PRIMARY, Sheet};
use crate::library;
use crate::parts;
use crate::shell::{App, Drawn, Menu, Room, Row};
use crate::shootout::{Mode, Shootouts};
use crate::webs::Webs;

const SAVE: &str = "shootout:save";
/// Which hands to deal, by its place: 0 mixes them.
const WHICH: &str = "shootout:hands:";
const WHICH_MENU: &str = "shootout:hands";
const PLANS: &str = "shootout:plans";
const BEGIN: &str = "shootout:begin";
/// The next step of teaching Ai.
const NEXT: &str = "shootout:next";
const COMPARE: &str = "shootout:compare";

/// How wide words are read, in dp.
pub(super) const READ: f32 = 760.0;
const MIXED: &str = "Mixed (recommended)";

pub(super) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    if let Some(at) = name.strip_prefix(WHICH).and_then(|at| at.parse::<usize>().ok()) {
        app.with(|s: &mut Shootouts, _| {
            let strata = s.stand.as_ref().map(|stand| stand.strata.as_slice()).unwrap_or_default();
            s.pinned = at.checked_sub(1).and_then(|at| strata.get(at)).copied();
        });
        return true;
    }
    match name {
        SAVE => match library::save_builder(app) {
            Ok(()) => {
                app.note(library::saved_words(app));
                app.with(|s: &mut Shootouts, app| s.look(app));
            }
            Err(why) => app.note(why),
        },
        WHICH_MENU => app.menu = which_menu(app, drawn.under_choice(WHICH_MENU)),
        PLANS => {
            let on = app.held::<Shootouts>().and_then(|s| Some((s.read_deck()?.to_string(), s.opponent_id.clone())));
            if let Some((deck, against)) = on {
                app.with(|webs: &mut Webs, app| webs.side(app, &deck, against.as_deref()));
            }
        }
        BEGIN => app.with(|s: &mut Shootouts, app| s.begin(app, Mode::Judge)),
        NEXT => app.with(|s: &mut Shootouts, app| {
            let next = s.teach.progress.as_ref().and_then(|p| p.next()).map(|step| step.action);
            if let Some(action) = next {
                super::teach::act(s, app, action);
            }
        }),
        COMPARE => app.with(|s: &mut Shootouts, app| s.open_versus(app)),
        _ => return false,
    }
    true
}

fn which_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    let s = app.held::<Shootouts>()?;
    let row = |of: Option<Stratum>| {
        let does = move |app: &mut App| app.with(|s: &mut Shootouts, _| s.pinned = of);
        Row::new(of.map_or("mixed", Stratum::name), of.map_or(MIXED, words::situation), does).chosen(s.pinned == of)
    };
    let strata = s.stand.as_ref()?.strata.iter().map(|of| row(Some(*of)));
    Some(Menu::new("shootouthands", at, std::iter::once(row(None)).chain(strata).collect()))
}

impl Sheet<'_> {
    pub fn setup(&self, _room: Room) -> Node {
        let s = self.s;
        let Some(stand) = &s.stand else {
            let Some(problem) = &s.problem else { return self.working("Reading the deck") };
            let unsaved = self.app.builder.deck_id.is_none();
            let save = ActionStyle { primary: true, ..GOES };
            let save = unsaved.then(|| self.flush(self.act("Save the deck", save, SAVE)));
            return parts::empty(self.kit, "Nothing to deal yet.", problem, save);
        };
        let alone = stand.alone();
        let about = if alone {
            "You are shown an opening hand and who goes first, and say how often a hand like it does what the deck \
             wants: from plays through to bricks. Each hand is chosen for what it would teach, so the ratings settle in \
             far fewer hands than a shuffle would take."
        } else {
            "You are shown your hand and theirs, which game and who goes first, and say how the game goes: from a clear \
             win to a clear loss. Each card is rated per turn and per game, game 1 and after siding, pooled so a few \
             sided hands borrow from many game 1 ones."
        };
        let mut page = vec![self.held(READ, 10.0, vec![self.title(&self.against(), 1), self.words(about)])];
        // Lying down, a phone shows this much and no more: how to begin is in sight, not two screens under it.
        let teaching = self.ai && s.teach_shown();
        let begins_here = self.lying() && !teaching;
        if begins_here {
            page.push(self.setup_actions(false));
        }
        // A first visit sees what it is about to do.
        if s.log.as_ref().is_none_or(|log| log.trials.is_empty()) && !stand.sample.is_empty() {
            page.push(self.preview(&stand.sample, alone));
        }
        let which = if self.phone {
            // Five choices across a phone do not fit: there it is a menu.
            self.choice_menu(s.pinned.map_or(MIXED, words::situation), WHICH_MENU, "hands", Modifier::FillMaxWidth)
        } else {
            let mut options = vec![MIXED];
            options.extend(stand.strata.iter().map(|of| words::stratum(*of)));
            let at = s.pinned.and_then(|pin| stand.strata.iter().position(|of| *of == pin)).map_or(0, |at| at + 1);
            self.flush(self.choice_row(at, &options, WHICH))
        };
        page.push(self.column(8.0, vec![self.kit.section("Which hands"), which]));
        if !stand.waiting.is_empty() {
            let mut parts = vec![self.kit.section("Waiting")];
            parts.extend(stand.waiting.iter().map(|(of, why)| {
                self.row(12.0, vec![self.words(words::situation(*of)), self.quiet(why).weighted(1.0, false)])
            }));
            if s.read_deck().is_some() {
                parts.push(self.flush(self.act("Write the plans on Siding", GOES, PLANS)));
            }
            page.push(self.held(READ, 6.0, parts));
        }
        page.extend(self.reading_block(stand));
        // Teaching Ai is offered once a session's hands are judged, or once it was taught: a first visit only rates hands.
        if teaching {
            page.push(self.teach_steps());
        }
        if !begins_here {
            page.push(self.setup_actions(teaching));
        }
        page.push(self.compare_entry());
        page.push(self.quiet(
            "About ten minutes is a session. Stop whenever you like: every answer is kept, and the ratings carry over to \
             the next one. The cards are rated per copy, against the card the deck would have dealt instead.",
        ));
        if self.ai && !teaching {
            page.push(self.words(&teach_steps::line(s.tally(), self.name)));
        }
        self.scrolls(20.0, page)
    }

    /// `SetupPreview`: a hand as a shuffle would deal it over the scale it is answered on, still.
    fn preview(&self, hand: &[i32], alone: bool) -> Node {
        let width = if self.phone { 56.0 } else { 88.0 };
        let how = How { roles: true, ..How::read(5) };
        let cards = hand.iter().enumerate().map(|(i, id)| self.hand_card(*id, width, None, how, i));
        let down = self.px(16.0);
        self.column(
            10.0,
            vec![
                self.kit.section("A hand looks like this"),
                Node::row(self.px(8.0), Bias::END, cards.collect()),
                self.words(words::question(alone)),
                self.still_answers(alone),
            ],
        )
        .outside(vec![Modifier::WidthIn(0, self.px(READ)), Modifier::Padding(0, down, 0, down)])
    }

    /// `SetupActions`: the next step of teaching is the one to press while there is one, else a session of your own.
    fn setup_actions(&self, teaching: bool) -> Node {
        let s = self.s;
        let next = s.teach.progress.as_ref().filter(|_| teaching).and_then(|p| p.next());
        let style = if next.is_none() { PRIMARY } else { PLAIN };
        let sitting = self.sitting();
        let off = s.thinking || sitting.is_some();
        let begin = self.act_unless("Begin a session", style, BEGIN, off, sitting.as_deref());
        let mut row = vec![self.row(8.0, std::iter::once(begin).chain(self.key(DeskAction::ShootoutStart)).collect())];
        row.extend(next.map(|step| self.act_unless(&step.label, PRIMARY, NEXT, off, sitting.as_deref())));
        self.flush(self.flow_middle((12.0, 8.0), row))
    }

    /// `VersusEntry`: the way to card against card.
    fn compare_entry(&self) -> Node {
        let about = "Weighing two cards for one slot? Pick a card of the deck and the card that might replace it. You \
                     judge hands dealt from the deck as it is and from the deck with the other card in its place, \
                     without being told which beyond the card itself. The results say which card is better on its own, \
                     beside which of your cards, and which deck does better overall.";
        let compare = self.flush(self.act("Compare two cards", GOES, COMPARE));
        self.held(READ, 8.0, vec![self.kit.section("Card against card"), self.words(about), compare])
    }
}
