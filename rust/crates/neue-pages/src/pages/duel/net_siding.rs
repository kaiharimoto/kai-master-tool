//! The board a player sides on between two games at a table of two devices: their own deck as they brought it, the plans the Siding page
//! holds for it, and who goes first where they choose. Of the other player it says nothing: they are known by what they played.

use neue_core::duel::log::SeatSetup;
use neue_core::kotlin;
use neue_core::siding::deck_siding::{Matchup, SidePlan, Turn};
use neue_kit::kit::Kit;
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_store::decks;

use super::duels::Duels;
use crate::lounge::sides::{self, AS_IT_CAME, SIDED, Sides};
use crate::shell::{After, App, Dialog};
use crate::webs;

const PLAN: &str = "duel:siding:plan:";
/// What a guest ought to know of where its deck is.
const THEIRS: &str = "The host's device deals the games, so your deck and your Side Deck are there. Its app shows them to nobody; one that \
                      somebody changed could.";

/// How wide a board is, in dp.
pub(super) const WIDTH: f32 = 760.0;

/// A plan of the deck's own: what it is against, and which turn.
pub(super) struct Plan {
    called: String,
    pub turn: Turn,
    pub cards: SidePlan,
}

/// The plans the Siding of the deck called `id` holds; of one matchup alone where the deck across is known. Read from the library as it
/// is now.
pub(super) fn plans(app: &App, id: &str, across: Option<&SeatSetup>) -> Vec<Plan> {
    let stored = app.library.as_deref().and_then(|library| decks::by_id(library, id).ok().flatten());
    let Some(stored) = stored else { return Vec::new() };
    let siding = webs::siding_of(app, &stored);
    // Of several against one deck every page sides by the same one, and so does a table (B1864).
    let plain = |m: &Matchup| kotlin::lowercase(kotlin::trim(&m.name));
    let counts = |m: &&Matchup| {
        // One by name alone is against the deck another of that name is linked to.
        let linked = || siding.matchups.iter().filter(|n| plain(n) == plain(m)).find_map(|n| n.deck_id.as_deref());
        let used = siding.against(m.deck_id.as_deref().or_else(linked), Some(&m.name));
        used.is_some_and(|used| used.id == m.id)
    };
    let of: Vec<&Matchup> = match across {
        Some(seat) => siding.against(seat.deck_id.as_deref(), Some(&seat.deck_name)).into_iter().collect(),
        None => siding.matchups.iter().filter(counts).collect(),
    };
    let mut plans = Vec::new();
    for matchup in of {
        for turn in [Turn::First, Turn::Second] {
            let cards = matchup.plan(turn).clone();
            if cards.sided() {
                plans.push(Plan { called: format!("{}, {}", matchup.name, going(turn)), turn, cards });
            }
        }
    }
    plans
}

/// A turn, as a plan is called by it.
pub(super) fn going(turn: Turn) -> &'static str {
    if turn == Turn::First { "going first" } else { "going second" }
}

/// The plans as words to press, the one laid out marked; none where there are none.
pub(super) fn chips(kit: &Kit, title: &str, plans: &[Plan], laid: Option<usize>) -> Option<Node> {
    let one = |(i, p): (usize, &Plan)| {
        let now = laid == Some(i);
        kit.chosen_word(&p.called, now, now).pressing(Press::new(format!("{PLAN}{i}")))
    };
    let all = Node::flow(0, Along::Start, 0, plans.iter().enumerate().map(one).collect());
    let titled = vec![kit.label(title, false), all.outside(vec![kit.flush_start()])];
    (!plans.is_empty()).then(|| Node::column(0, Bias::START, titled))
}

/// Which of them was pressed.
pub(super) fn plan_pressed(name: &str) -> Option<usize> {
    name.strip_prefix(PLAN)?.parse().ok()
}

/// The board.
struct Board {
    plans: Vec<Plan>,
    laid: Option<usize>,
}

/// The board opened, over the table that waits.
pub(super) fn open(app: &mut App, duels: &Duels) {
    let plans = duels.my_deck().map(str::to_string).map(|id| plans(app, &id, None)).unwrap_or_default();
    app.open_dialog(Board { plans, laid: None });
}

fn sides_of(app: &App) -> Option<Sides> {
    app.held::<Duels>()?.sides()
}

impl Dialog for Board {
    fn title(&self, app: &App) -> String {
        let game = app.held::<Duels>().and_then(Duels::siding).map(|s| s.game);
        game.map_or("Side your deck".into(), |game| format!("Side for game {game}"))
    }

    fn describes(&self, app: &App) -> Option<String> {
        app.held::<Duels>().filter(|duels| duels.net.guest()).map(|_| THEIRS.to_string())
    }

    fn width(&self) -> f32 {
        WIDTH
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let Some(sides) = sides_of(app) else {
            return Some(kit.words(
                "There is nothing to side for now: the next game was dealt, or the table is gone.",
                false,
                true,
            ));
        };
        let mut parts = Vec::new();
        parts.extend(chips(kit, "Your plans", &self.plans, self.laid));
        parts.push(sides::counts(kit, &sides, None));
        parts.extend(sides::piles(kit, app, &sides, "You choose who goes first"));
        Some(Node::column(kit.px(12.0), Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    /// On the screen however far the piles go down.
    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        sides_of(app).map(|sides| sides::ready(kit, app, &sides)).unwrap_or_default()
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        let Some(mut sides) = sides_of(app) else { return After::Stays };
        if name == SIDED {
            app.with(|duels: &mut Duels, app| {
                duels.says_ready(app, true);
                // What stops it is said over the table, which is there again.
                if let Some(why) = duels.problem.take() {
                    app.note(why);
                }
            });
            return After::Closes;
        }
        if name == AS_IT_CAME {
            sides = sides.as_it_came();
            self.laid = None;
        } else if let Some(i) = plan_pressed(name) {
            let Some(p) = self.plans.get(i) else { return After::Stays };
            sides.plans(app, &p.cards.out, &p.cards.into);
            self.laid = Some(i);
        } else if sides.takes(app, name) {
            self.laid = None;
        } else {
            return After::Stays;
        }
        app.with(|duels: &mut Duels, _| duels.sides_as(sides));
        After::Stays
    }
}
