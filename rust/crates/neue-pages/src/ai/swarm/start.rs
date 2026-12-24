//! The start card of a campaign (`SwarmStartDialog.kt`): what it may do and spend, who decides and who writes, each order a
//! connection on or off with its model, and the sentence the person says yes to. Start is the person's press alone. The
//! campaign is not here yet, so it says so and nothing is begun.

use neue_core::ai::crew::run_profile::RunBudget;
use neue_core::ai::providers::model_names;
use neue_core::ai::swarm::campaign::{DEFAULT_WARN, START_WORDS};
use neue_core::ai::swarm::start_orders::{self, ONE_MAKER, Row};
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;

use crate::ai::context::{form, labelled};
use crate::shell::{After, App, Dialog, Drawn, Menu, Row as Line};

const CANCEL: &str = "ai:campaign:cancel";
const START: &str = "ai:campaign:start";
/// What each control of an order begins with, then the order's place and the row's.
const ON: &str = "ai:campaign:on:";
const MODEL: &str = "ai:campaign:model:";
const ONLY: &str = "ai:campaign:only:";
const UP: &str = "ai:campaign:up:";

/// How long one unit may take, in minutes (`Swarms.UNIT_MINUTES`).
const UNIT_MINUTES: i32 = 60;

/// Each order: what it is called, and what it does.
const ORDERS: [(&str, &str); 2] = [
    (
        "Decides",
        "The planner and the advisor who keeps or undoes each draft, in this order: the next is asked when one runs out.",
    ),
    ("Writes", "The agents that study and draft, in this order: a unit moves to the next when one runs out."),
];

/// The card: who decides, then who writes.
struct Start {
    orders: [Vec<Row>; 2],
}

/// The card opened, over the deck in the builder.
pub fn open(app: &mut App) {
    if app.builder.deck_id.is_none() {
        return;
    }
    let ai = &app.settings().ai;
    let all = start_orders::default(&ai.connections, ai.connection().map(|c| c.id.as_str()));
    app.open_dialog(Start { orders: [all.clone(), all] });
}

fn named(c: &AiConnection) -> String {
    let label = if kotlin::is_blank(&c.label) { &c.provider } else { &c.label };
    let model = if kotlin::is_blank(&c.model) {
        String::new()
    } else {
        format!(" \u{b7} {}", model_names::short_label(&c.model, &c.provider))
    };
    format!("{label}{model}")
}

/// A step's model as its choice says it: its own, or the one picked.
fn model_words(c: &AiConnection, model: &str) -> String {
    if kotlin::is_blank(model) {
        format!("Its own ({})", model_names::label(&c.model, &c.provider))
    } else {
        model_names::label(model, &c.provider)
    }
}

impl Start {
    /// Why it cannot start.
    fn why(&self, app: &App) -> Option<&'static str> {
        let none = |order: usize| start_orders::steps(&self.orders[order]).is_empty();
        if app.settings().ai.connections.is_empty() {
            Some("Set up a connection first")
        } else if none(0) {
            Some("Turn on a connection that decides")
        } else if none(1) {
            Some("Turn on a connection that writes")
        } else {
            None
        }
    }

    fn order(&self, kit: &Kit, app: &App, of: usize) -> Node {
        let (title, about) = ORDERS[of];
        let mut holds = vec![kit.words(about, false, true)];
        let plain = ActionStyle::default();
        for (i, row) in self.orders[of].iter().enumerate() {
            let Some(c) = app.settings().ai.connections.iter().find(|c| c.id == row.connection) else { continue };
            let name = named(c);
            let on = Press::new(format!("{ON}{of}:{i}")).caption(if row.on { "Turn off" } else { "Turn on" });
            let mut parts = vec![kit.toggle(row.on, &name, true).pressing(on)];
            if row.on {
                let press = Press::labelled(format!("{MODEL}{of}:{i}"), "model");
                parts.push(kit.choice_menu(&model_words(c, &row.model)).pressing(press));
            }
            parts.push(kit.action("Only", plain).pressing(Press::new(format!("{ONLY}{of}:{i}"))));
            if i > 0 {
                parts.push(kit.action("Up", plain).pressing(Press::new(format!("{UP}{of}:{i}"))));
            }
            holds.push(Node::row(kit.px(6.0), Bias::CENTER, parts).outside(vec![kit.flush_start()]));
        }
        labelled(kit, title, holds)
    }

    /// The order and the row a control's name says, after `lead`.
    fn at(&self, name: &str, lead: &str) -> Option<(usize, usize)> {
        let (of, i) = name.strip_prefix(lead)?.split_once(':')?;
        let (of, i) = (of.parse::<usize>().ok()?, i.parse::<usize>().ok()?);
        self.orders.get(of)?.get(i).map(|_| (of, i))
    }
}

impl Dialog for Start {
    fn title(&self, app: &App) -> String {
        let name = &app.builder.name;
        format!("Start a campaign on {}", if kotlin::is_blank(name) { "this deck" } else { name })
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some(START_WORDS.to_string())
    }

    fn width(&self) -> f32 {
        620.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let words = |said: &str| kit.words(said, false, false);
        let unit = format!(
            "Each unit is a swarm of one agent working on this deck's playbook: {} a unit, writing drafts only, never deleting, \
             never asking you.",
            RunBudget::of_minutes(UNIT_MINUTES).words()
        );
        let mut decides = vec![self.order(kit, app, 0)];
        let steps = start_orders::steps(&self.orders[0]);
        if !steps.is_empty() && start_orders::one_maker(&steps, &app.settings().ai.connections) {
            decides.push(words(ONE_MAKER));
        }
        let spends = format!("Spending: a warning past ${} a day. Nothing stops on it.", DEFAULT_WARN as i64);
        let until = "It runs until you stop it \u{2014} through restarts, a provider running out, and the night. Undo anything it \
                     kept from the advisor's journal.";
        let parts = vec![
            words(&unit),
            Node::column(0, Bias::START, decides).with(Modifier::FillMaxWidth),
            self.order(kit, app, 1),
            Node::column(0, Bias::START, vec![words(&spends), kit.words(until, false, true)]),
        ];
        Some(form(kit, parts))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let why = self.why(app);
        let style = ActionStyle { primary: true, disabled: why.is_some(), ..ActionStyle::default() };
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
            kit.action("Start the campaign", style).pressing(Press::new(START).unless(why.is_some(), why)),
        ]
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        let Some((of, i)) = self.at(name, MODEL) else { return self.chose(app, name) };
        // The connection's own list of models is not asked for here yet: its own is all there is to choose.
        let row = &self.orders[of][i];
        let on = app.settings().ai.connections.iter().find(|c| c.id == row.connection);
        let own = on.map(|c| Line::new("own", model_words(c, &row.model), |_: &mut App| ()).chosen(true));
        app.menu = Some(Menu::new("ai-campaign-model", drawn.under_choice(name), own.into_iter().collect()));
        After::Stays
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if let Some((of, i)) = self.at(name, ON) {
            let row = &mut self.orders[of][i];
            row.on = !row.on;
        } else if let Some((of, i)) = self.at(name, ONLY) {
            let connection = self.orders[of][i].connection.clone();
            self.orders[of] = start_orders::only(&self.orders[of], &connection);
        } else if let Some((of, i)) = self.at(name, UP) {
            self.orders[of] = start_orders::moved(&self.orders[of], i, -1);
        } else if name == CANCEL {
            return After::Closes;
        } else if name == START && self.why(app).is_none() {
            app.missing("A campaign of Heavy Swarm");
        }
        After::Stays
    }
}
