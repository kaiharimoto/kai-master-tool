//! The board a player sides on between two games at a table of two devices: their own deck as they brought it, the plans the Siding page
//! holds for it, and who goes first where they choose. Of the other player it says nothing: they are known by what they played.

use neue_core::siding::deck_siding::{SidePlan, Turn};
use neue_kit::kit::Kit;
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;

use super::duels::Duels;
use crate::lounge::sides::{self, AS_IT_CAME, SIDED, Sides};
use crate::shell::{After, App, Dialog};
use crate::webs::{self, Webs};

const PLAN: &str = "duel:siding:plan:";
/// What a guest ought to know of where its deck is.
const THEIRS: &str = "The host's device deals the games, so your deck and your Side Deck are there. Its app shows them to nobody; one that \
                      somebody changed could.";

/// A plan of the deck's own: what it is against, and which turn.
struct Plan {
    called: String,
    plan: SidePlan,
}

/// The board.
struct Board {
    plans: Vec<Plan>,
    laid: Option<usize>,
}

/// The board opened, over the table that waits.
pub(super) fn open(app: &mut App, duels: &Duels) {
    let mut plans = Vec::new();
    if let Some(id) = duels.my_deck().map(str::to_string) {
        app.with(|webs: &mut Webs, app| {
            webs.follow(app);
            let Some(stored) = webs.deck(&id) else { return };
            for matchup in webs::siding_of(app, stored).matchups {
                for (turn, words) in [(Turn::First, "going first"), (Turn::Second, "going second")] {
                    let plan = matchup.plan(turn).clone();
                    if plan.sided() {
                        plans.push(Plan { called: format!("{}, {words}", matchup.name), plan });
                    }
                }
            }
        });
    }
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
        760.0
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
        if !self.plans.is_empty() {
            let one = |(i, p): (usize, &Plan)| {
                let now = self.laid == Some(i);
                kit.chosen_word(&p.called, now, now).pressing(Press::new(format!("{PLAN}{i}")))
            };
            let plans = Node::flow(0, Along::Start, 0, self.plans.iter().enumerate().map(one).collect());
            parts.push(Node::column(
                0,
                Bias::START,
                vec![kit.label("Your plans", false), plans.outside(vec![kit.flush_start()])],
            ));
        }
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
        } else if let Some(i) = name.strip_prefix(PLAN).and_then(|i| i.parse::<usize>().ok()) {
            let Some(p) = self.plans.get(i) else { return After::Stays };
            sides.plans(app, &p.plan.out, &p.plan.into);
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
