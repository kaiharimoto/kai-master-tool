//! Ai's panel (`AiPanel.kt`, `AiChat.kt`'s `Composer`, `QueuedRows.kt`): its head, what teaches it, the conversation, and the
//! box the person writes in. It stands beside every page, in the side column's place on the builder, and over a phone's.

use neue_core::ai::ai_tools;
use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chat::{
    AiSession, MODE_PRINCIPLES, MODE_PROFILE, MODE_REFACTOR, MODE_RUBRIC, MODE_SEMINAR, MODE_STUDY, MODE_WRITE,
};
use neue_core::ai::claude_tools;
use neue_core::ai::context_windows;
use neue_core::ai::crew_tools;
use neue_core::ai::providers::{model_names, providers};
use neue_core::ai::schedule_tools;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::answer::Sheet;
use super::face;
use super::hearing::{self, Hearing};
use super::pictures;
use super::seminar::bar;
use super::state::{AiState, Writing};
use super::talk::{self, Talk};
use crate::ai_face::{BAR, COMPOSER, COMPOSER_PHONE};
use crate::builder::Form;
use crate::chessy;
use crate::pages::duel::duels::Duels;
use crate::parts;
use crate::shell::{App, keys};
use crate::sound::ORDINARY;
use crate::{nights, tray};

pub(super) const NAME: &str = "ai:name";
pub(super) const MODEL: &str = "ai:model";
pub(super) const CONTEXT: &str = "ai:context";
pub(super) const CREW: &str = "ai:crew";
pub(super) const SEMINAR: &str = "ai:seminar";
pub(super) const CHAT: &str = "ai:chat";
pub(super) const GROUPS: &str = "ai:groups";
pub(super) const MORE: &str = "ai:more";
/// The way out of it on a phone, whose page it covers.
pub(super) const CLOSE: &str = "ai:close";
pub(super) const FINISH: &str = "ai:finish";
pub(super) const READ: &str = "ai:read";
pub(super) const TEACH: &str = "ai:teach";
pub(super) const ABOUT: &str = "ai:about";
pub(super) const BOX: &str = "ai:box";
pub(super) const PICTURE: &str = "ai:picture";
pub(super) const PHOTO: &str = "ai:photo";
pub(super) const SPEAK: &str = "ai:speak";
pub(super) const TALK: &str = "ai:talk";
pub(super) const SEND: &str = "ai:send";
pub(super) const QUEUE: &str = "ai:queue";
pub(super) const STOP: &str = "ai:stop";
pub(super) const EDIT: &str = "ai:edit:";
pub(super) const REMOVE: &str = "ai:remove:";
/// The panel's left edge, held and dragged for its width.
pub(super) const EDGE: &str = "ai:edge";

/// Under this many dp the head folds Swarm and Seminar into More, so the model's name keeps its room (`HEAD_ROOMY`).
const ROOMY: f32 = 400.0;
/// What the builder's Chat and Groups add to that.
const WITH_GROUPS: f32 = 128.0;
/// The edge, in dp: as it is laid out, and as wide as a finger needs to find it.
const EDGE_DP: f32 = 7.0;
const EDGE_TOUCH: f32 = 32.0;
/// The panel's width, in dp, from which a phone lying down has the box beside the conversation, and the box's share of it.
const BESIDE_LEAST: i32 = 560;
const BESIDE: (i32, i32) = (2, 5);
/// What that column scrolls in.
const ASIDE: &str = "scroll:ai:aside";
/// The most the box grows to, in dp, before it scrolls.
const BOX_MOST: f32 = 160.0;
/// The tools this build's phase offers (`AiState.PHASE`).
const PHASE: i32 = 3;

/// The panel and the face at its box, by the names the assistant's copies stand clear of them by (`ChessyPoint`).
const SPOT: &str = "spot:chessy.panel";
/// What is said of a course, where it scrolls, and the least of it and of what is said under it, dp.
const COURSE: &str = "scroll:ai:course";
const LEAST_TALK: i32 = 72;
/// What waits to be sent, where it scrolls: on a phone lying down, past so many dp.
const QUEUED: &str = "scroll:ai:queued";
const QUEUE_LYING: i32 = 96;
const FACE_SPOT: &str = "spot:chessy.chat";

/// Where the panel stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Beside a page, with its edge to drag.
    Beside {
        /// How far its foot stands above the window's.
        under: i32,
    },
    /// In the builder's side column, whose width is the page's.
    Column,
    /// Over a phone's page.
    Phone {
        /// Whether that page is the builder.
        builder: bool,
    },
}

/// The tools a conversation is offered on this device.
pub(super) fn tools(app: &App) -> Vec<ToolSpec> {
    let desk = !app.android;
    let hears = desk && app.settings().operator.on;
    let crews = if desk { Vec::new() } else { [crew_tools::names(), schedule_tools::names()].concat() };
    let claudes = if hears { Vec::new() } else { claude_tools::names() };
    let offered = ai_tools::offered(PHASE);
    let offered = offered.into_iter().filter(|tool| !crews.contains(&tool.name) && !claudes.contains(&tool.name));
    offered.cloned().collect()
}

/// How many tokens the model on the connection in use reads at once.
pub(super) fn window(app: &App) -> i32 {
    let Some(connection) = app.settings().ai.connection() else { return 0 };
    let local = providers::by_id(Some(&connection.provider)).is_some_and(|p| p.kind == providers::ConnectKind::Local);
    connection.window.unwrap_or_else(|| context_windows::of(&connection.provider, &connection.model, local))
}

struct Panel<'a> {
    kit: &'a Kit,
    app: &'a App,
    ai: &'a AiState,
    place: Place,
    /// Its width, in pixels.
    width: i32,
}

/// The panel, `width` × `height` pixels.
pub fn draw(kit: &Kit, app: &App, (width, height): (i32, i32), place: Place) -> Node {
    if crate::GUESTS_ALONE {
        return Node::space();
    }
    let kit = &kit.clone().for_words();
    let empty = AiState::default();
    let ai = app.held::<AiState>().unwrap_or(&empty);
    let (edge, under) = match place {
        Place::Beside { under } => (kit.px(EDGE_DP), under),
        Place::Column | Place::Phone { .. } => (0, 0),
    };
    // It ends where the soft keyboard begins, or nobody would see what they write (`imePadding`).
    let covered = (app.ime - under).clamp(0, (height - kit.px(crate::shell::CLEAR)).max(0));
    let panel = Panel { kit, app, ai, place, width: width - edge };
    let whole = panel.whole(height - covered).outside(vec![
        Modifier::Named(SPOT.into()),
        Modifier::Width(width - edge),
        Modifier::Height(height),
        // The panel is a surface, not a window onto the page: paper, and a press anywhere on it is its own.
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
    ]);
    if edge == 0 {
        return whole;
    }
    let grip = if app.builder.form.touch() { kit.px(EDGE_TOUCH) } else { edge };
    let held = Node::space()
        .with(Modifier::Width(grip))
        .with(Modifier::Height(height))
        .pressing(Press::labelled(EDGE, app.assistant()));
    Node::place(vec![(edge, 0), ((edge - grip) / 2, 0)], vec![whole, held])
        .outside(vec![Modifier::Width(width), Modifier::Height(height)])
}

impl Panel<'_> {
    fn px(&self, dp: i32) -> i32 {
        self.kit.px(dp as f32)
    }

    fn unit(&self, units: i32) -> i32 {
        self.px(tokens().grid.unit * units)
    }

    fn gutter(&self) -> i32 {
        self.px(tokens().grid.gutter)
    }

    fn phone(&self) -> bool {
        matches!(self.place, Place::Phone { .. })
    }

    /// Whether the builder's groups are one press away.
    fn groups(&self) -> bool {
        !self.ai.wizard_open && matches!(self.place, Place::Column | Place::Phone { builder: true })
    }

    fn name(&self) -> &str {
        self.app.assistant()
    }

    fn mode(&self) -> &str {
        self.ai.session().map_or("", |session| &session.mode)
    }

    fn action(&self, words: &str, name: &str, style: ActionStyle) -> Node {
        self.kit.action(words, style).pressing(Press::new(name))
    }

    fn whole(&self, height: i32) -> Node {
        let mut parts = vec![self.head()];
        let configured = self.app.settings().ai.connection().is_some();
        if self.groups() && self.ai.groups_shown {
            let app = self.app;
            let groups = if self.phone() {
                crate::panel::groups(self.kit, &app.builder, false).with(Modifier::FillMaxWidth)
            } else {
                let within = Constraints { min_height: 0, max_height: INFINITY, ..Constraints::fixed(self.width, 0) };
                let room = height - measure(&parts[0], within).bounds.height;
                crate::builder::groups_and_card(self.kit, &app.builder, &app.faces, (self.width, room), false)
            };
            parts.push(groups.weighted(1.0, true));
            return Node::column(0, Bias::START, parts);
        }
        if self.ai.history_open {
            let within = Constraints { min_height: 0, max_height: INFINITY, ..Constraints::fixed(self.width, 0) };
            let room = height - measure(&parts[0], within).bounds.height;
            parts.push(super::directory::draw(self.kit, self.app, self.ai, (self.width, room)).weighted(1.0, true));
            return Node::column(0, Bias::START, parts);
        }
        if self.ai.wizard_open {
            parts.push(super::setup::panel(self.kit, self.app, self.ai).weighted(1.0, true));
            return Node::column(0, Bias::START, parts);
        }
        // A phone's keyboard takes half the screen: the box and Send keep it, and what teaches steps aside. It goes down
        // for a dialog.
        let typing = self.phone() && self.ai.writing.is_some() && !self.app.dialog_open();
        // So it does where a phone lying down has large letters and something waits to be sent.
        let lying = self.app.builder.form == (Form::Phone { tall: false }) && self.kit.large();
        let typing = typing || lying && (!self.ai.queue.waiting().is_empty() || self.goes_out());
        let beside = self.beside() && !typing;
        // What stands under one another is as wide as the panel, or as the column beside the conversation.
        let own = Panel { width: if beside { self.width * BESIDE.0 / BESIDE.1 } else { self.width }, ..*self };
        if configured && !typing {
            parts.push(own.tools());
        }
        // Read by whoever opens it, it is never told that these are not the log's words (LATER 56). Opened on a phone the box is written in
        // at once, so there it stays over the keyboard where there is room for it: upright.
        let room = !typing || self.app.builder.form == (Form::Phone { tall: true });
        if room && self.app.held::<Duels>().is_some_and(|duels| duels.its_own_words(self.app)) {
            let words = format!(
                "{} talks to itself here, and may name its hidden cards. The log at the table does not.",
                self.name()
            );
            let line = self.kit.words(&words, false, true);
            parts.push(line.outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Padding(self.gutter(), 0, self.gutter(), self.unit(1)),
            ]));
        }
        let strip = super::course::strip::draw(self.kit, self.app);
        // The demo has no box to write in.
        let most = Constraints { min_height: 0, max_height: INFINITY, ..Constraints::fixed(self.width, 0) };
        let high = |part: &Node| measure(part, most).bounds.height;
        let compose = if self.ai.demo.is_some() { Node::space() } else { own.composer(typing, true) };
        // Lying down over its keyboard a phone has not room for both, and whose ear it is comes before whose face. Beside the conversation
        // the box has a column of its own, which scrolls.
        let over = !beside && self.goes_out() && parts.iter().chain([&compose]).map(high).sum::<i32>() > height;
        let compose = if over { own.composer(typing, false) } else { compose };
        let compose = self.reported(compose, typing);
        // Lying down the box and what goes with it stand beside the conversation, which has the height: under one another they left it
        // ninety dp, and forty with large letters.
        let (mut parts, aside, compose) = if beside {
            let aside = parts.split_off(1);
            let room = height - high(&parts[0]);
            (parts, Some(own.aside(aside, compose, room)), Node::space())
        } else {
            (parts, None, compose)
        };
        let wide = if aside.is_some() { self.width - own.width } else { self.width };
        if let Some(strip) = strip {
            // With large letters it took all of a phone, and there was no box to write in.
            let left = height - parts.iter().chain([&compose]).map(high).sum::<i32>() - self.px(LEAST_TALK);
            let left = left.max(self.px(LEAST_TALK));
            parts.push(if high(&strip) <= left {
                strip
            } else {
                let scrolled = Modifier::VerticalScrolled(self.px(30), self.app.scrolled(COURSE));
                strip.outside(vec![Modifier::FillMaxWidth, Modifier::Height(left), scrolled]).named(COURSE)
            });
        }
        let taken: i32 = parts.iter().chain([&compose]).map(high).sum();
        let sheet = Sheet {
            kit: self.kit,
            pool: &self.app.builder.cards,
            names: &self.ai.names,
            faces: &self.app.faces,
            corner: &|card| self.app.builder.listed(card),
            phone: self.app.builder.form.phone(),
            pictured: false,
        };
        let room = (height - taken).max(0);
        let talk = Talk { sheet, ai: self.ai, app: self.app, width: wide };
        let talk = self.ai.demo.as_ref().map_or_else(|| talk.draw(room), |demo| talk.demo(demo));
        let talk = Node::stack((Bias::START, Bias::START), vec![talk]);
        parts.push(talk.outside(vec![Modifier::FillMaxWidth, Modifier::Height(room), Modifier::Clip]));
        let Some(aside) = aside else {
            parts.push(compose);
            return Node::column(0, Bias::START, parts);
        };
        let said = Node::column(0, Bias::START, parts.split_off(1)).with(Modifier::Width(wide));
        parts.push(Node::row(0, Bias::START, vec![aside, said]));
        Node::column(0, Bias::START, parts)
    }

    /// `compose` with the lines over it that open what came in the night and what waits for the person.
    fn reported(&self, compose: Node, typing: bool) -> Node {
        // The night's report first, then what waits for the person: one line for both.
        let lines = [
            (nights::dialog::line(self.app), nights::dialog::OPEN),
            (tray::dialog::line(self.app), tray::dialog::OPEN),
        ];
        let shows = !typing && self.ai.demo.is_none();
        let opens: Vec<Node> = lines
            .into_iter()
            .filter_map(|(line, opens)| Some((line.filter(|_| shows)?, opens)))
            .map(|(line, opens)| self.action(&line, opens, ActionStyle { opens: true, ..ActionStyle::default() }))
            .collect();
        match (!opens.is_empty()).then_some(opens) {
            Some(opens) => {
                let line = Node::flow(0, Along::Start, 0, opens).outside(vec![self.kit.flush_start()]);
                let line =
                    line.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(self.gutter(), 0, self.gutter(), 0)]);
                Node::column(0, Bias::START, vec![line, compose]).with(Modifier::FillMaxWidth)
            }
            None => compose,
        }
    }

    /// Whether the conversation stands beside the box: on a phone lying down that is wide enough for two parts.
    fn beside(&self) -> bool {
        self.phone()
            && self.app.builder.form == (Form::Phone { tall: false })
            && self.ai.demo.is_none()
            && self.width >= self.px(BESIDE_LEAST)
    }

    /// The column beside the conversation, `room` pixels high: what teaches it at the top, and the box at the foot. Where they are taller
    /// than that the box comes first, and a finger draws up the rest.
    fn aside(&self, above: Vec<Node>, compose: Node, room: i32) -> Node {
        let width = Modifier::Width(self.width);
        let within = Constraints { min_height: 0, max_height: INFINITY, ..Constraints::fixed(self.width, 0) };
        let high: i32 = above.iter().chain([&compose]).map(|part| measure(part, within).bounds.height).sum();
        if high <= room {
            let mut parts = above;
            parts.push(Node::space().weighted(1.0, true));
            parts.push(compose);
            return Node::column(0, Bias::START, parts).outside(vec![width, Modifier::Height(room)]);
        }
        let parts = std::iter::once(compose).chain(above).collect();
        let scrolled = Modifier::VerticalScrolled(self.px(30), self.app.scrolled(ASIDE));
        Node::column(0, Bias::START, parts).outside(vec![width, Modifier::Height(room), scrolled]).named(ASIDE)
    }

    /// The line beside the name: what the conversation is, and the model by its name, with the one that answered where the
    /// provider says it was another.
    fn line(&self) -> Option<String> {
        let connection = self.app.settings().ai.connection()?;
        let provider = providers::by_id(Some(&connection.provider))?;
        let model = Some(&connection.model).filter(|model| !kotlin::is_blank(model));
        let mut who = model
            .map_or_else(|| provider.label.to_string(), |model| model_names::short_label(model, &connection.provider));
        if let Some((id, setting, ran)) = &self.ai.served
            && *id == connection.id
            && *setting == connection.model
            && ran != setting
        {
            who.push_str(" \u{2192} ");
            who.push_str(&model_names::short_label(ran, ""));
        }
        let mode = self.mode();
        Some(match mode {
            MODE_PROFILE => format!("Learn About You \u{b7} {who}"),
            MODE_REFACTOR => format!("Refactor guide \u{b7} {who}"),
            MODE_WRITE => format!("Player's guide \u{b7} {who}"),
            _ => match self.ai.heading() {
                Some(heading) => format!("{heading} \u{b7} {who}"),
                None if self.ai.tuning() => {
                    let how = match mode {
                        MODE_STUDY => "studying",
                        MODE_PRINCIPLES => "first principles",
                        _ => "being taught",
                    };
                    format!("Fine Tuning \u{b7} {how} \u{b7} {who}")
                }
                None => who,
            },
        })
    }

    fn head(&self) -> Node {
        let kit = self.kit;
        let wide = self.width as f32 / kit.density;
        let roomy = wide >= if self.groups() { ROOMY + WITH_GROUPS } else { ROOMY };
        let mut who = vec![match self.ai.writing {
            Some(Writing::Name) => {
                let field = &self.ai.naming;
                let field = kit.dense_typed(field.text(), self.name(), Some(field.caret()));
                field.pressing(Press::field(NAME)).outside(vec![Modifier::Width(kit.px(180.0))])
            }
            // Chessy's name is her own: shown, and never written here.
            _ if face::chessy(self.app) => {
                let own = "Chessy's name is her own. Switch back to Ai in Settings \u{203a} Assistant \u{203a} Voice & teaching to rename Ai.";
                talk::named(kit, self.app).pressing(Press::hold().tip(own, None))
            }
            _ => talk::named(kit, self.app).pressing(Press::new(NAME).caption("Rename")),
        }];
        let over = |name: &str| self.ai.over.as_deref() == Some(name);
        let (ends, costs) = self.ends(&who[0]);
        let gauge = || costs.then(|| self.gauge()).flatten();
        match self.line() {
            _ if self.ai.wizard_open => who.push(kit.label("Setting up", true)),
            _ if self.app.dropping && pictures::takes(self.app) => {
                who.push(kit.label("Drop it: the picture goes with your next message", false));
            }
            // Beside the groups there is room for one of the two, and what it costs is asked for sooner than which model it is, which
            // Settings and More say as well.
            Some(_) if self.groups() && wide < ROOMY && self.gauge().is_some() => who.extend(gauge()),
            Some(line) => {
                let press =
                    Press::new(MODEL).caption("Settings").tip("Model, effort and the rest: change them here", None);
                who.push(kit.label(&format!("{line}\u{2026}"), !over(MODEL)).pressing(press));
            }
            None => who.push(kit.label("Not connected", true)),
        }
        let mut row = vec![Node::row(self.unit(3), Bias::CENTER, who).weighted(1.0, true)];
        let configured = self.app.settings().ai.connection().is_some();
        if configured && !self.ai.wizard_open && (!self.groups() || wide >= ROOMY) {
            row.extend(gauge());
        }
        // A crew and a seminar are the desk's alone.
        if !self.ai.wizard_open && !self.phone() && !self.app.android && roomy {
            let opens = ActionStyle { opens: true, ..ActionStyle::default() };
            if configured {
                let tip = "Start a swarm: agents working at once, within a budget you set";
                row.push(kit.action("Swarm", opens).pressing(Press::new(CREW).tip(tip, None)));
            }
            let records = bar::recording(self.app);
            let (words, style, tip) = if records {
                ("Stop seminar", ActionStyle::default(), "Stop the seminar and keep it".to_string())
            } else {
                let name = self.name();
                let tip = format!("Record a seminar: talk through the deck and play it, for {name} to learn from");
                ("Seminar", opens, tip)
            };
            row.push(kit.action(words, style).pressing(Press::new(SEMINAR).tip(&tip, None)));
        }
        row.push(ends);
        Node::row(self.unit(3), Bias::CENTER, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(self.px(tokens().grid.bar)),
            Modifier::Padding(self.gutter(), 0, self.gutter(), 0),
        ])
    }

    /// What stands at the head's right, and whether there is room for what it costs beside it. On a phone that ends with the way out, which
    /// gives way to nothing: where the words do not all fit, `who` beside them, what it costs goes first, and then of Chat and Groups the one
    /// that is shown already.
    fn ends(&self, who: &Node) -> (Node, bool) {
        let kit = self.kit;
        let drawn = |both: bool| {
            let mut ends = Vec::new();
            if self.groups() {
                let shown = |on: bool| ActionStyle { toggled: both.then_some(on), ..ActionStyle::default() };
                if both || self.ai.groups_shown {
                    ends.push(self.action("Chat", CHAT, shown(!self.ai.groups_shown)));
                }
                if both || !self.ai.groups_shown {
                    ends.push(self.action("Groups", GROUPS, shown(self.ai.groups_shown)));
                }
            }
            let more = Press::new(MORE).caption("Find tools and past conversations");
            ends.push(kit.action("More...", ActionStyle::default()).pressing(more));
            if self.phone() {
                let tip = format!("Back to the page; {} stays as it is", self.name());
                ends.push(kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE).tip(&tip, None)));
            }
            Node::row(0, Bias::CENTER, ends)
        };
        let all = drawn(true);
        if !self.phone() {
            return (all, true);
        }
        let most = Constraints { min_width: 0, max_width: INFINITY, min_height: 0, max_height: INFINITY };
        let wide = |node: &Node| measure(node, most).bounds.width;
        let room = self.width - 2 * self.gutter() - self.unit(3) - wide(who);
        let costs = self.gauge().map_or(0, |gauge| wide(&gauge) + self.unit(3));
        let ends = wide(&all);
        if ends <= room { (all, ends + costs <= room) } else { (drawn(false), false) }
    }

    /// `ContextGauge`: how much the model reads each time it answers, in tokens.
    fn gauge(&self) -> Option<Node> {
        let session = self.ai.session().filter(|session| !session.turns.is_empty())?;
        let measured = session.context > 0;
        let used = self.ai.used(self.app, session);
        let window = i64::from(window(self.app).max(1));
        let share = (used as f64 / window as f64).clamp(0.0, 1.0);
        let words = context_windows::words;
        let tip = format!(
            "{}{} of {} tokens \u{2014} {}% of what the model can read at once. {}Click to see what it has cost, and what fills it.",
            if measured { "" } else { "About " },
            words(used),
            words(window),
            (share * 100.0) as i32,
            if share >= 0.6 { "Nearly full: the start will be summarised soon. " } else { "" },
        );
        let loud = share >= 0.6 || self.ai.over.as_deref() == Some(CONTEXT);
        let figure = format!("{}{}", if measured { "" } else { "\u{2248}" }, words(used));
        let press = Press::new(CONTEXT).caption("Cost").tip(&tip, None);
        // In money, until how much it reads is what there is to look at.
        let said = if share >= 0.6 { &figure } else { "Cost\u{2026}" };
        Some(self.kit.label(said, !loud).pressing(press))
    }

    /// What teaches it, or while a lesson runs what ends it.
    fn tools(&self) -> Node {
        let kit = self.kit;
        let mut row = Vec::new();
        if self.ai.tuning() {
            let mode = self.mode();
            let finish = ActionStyle { opens: true, primary: true, ..ActionStyle::default() };
            let tip = if matches!(mode, MODE_REFACTOR | MODE_WRITE) {
                "Finish: every change to the guide, to keep or undo"
            } else {
                "Finish: its report, and what it learned to keep or undo"
            };
            row.push(kit.action("Finish", finish).pressing(Press::new(FINISH).tip(tip, None)));
            if mode == MODE_WRITE {
                let goes = ActionStyle { goes: true, ..ActionStyle::default() };
                let read = Press::new(READ).tip("Read the guide as it is written", None);
                row.push(kit.action("Read", goes).pressing(read));
            }
            let deck = &self.app.builder.name;
            let what = match mode {
                MODE_PROFILE => "Learning about you".to_string(),
                MODE_REFACTOR => format!("Refactoring {deck}'s guide"),
                MODE_WRITE => format!("Writing {deck}'s guide"),
                MODE_RUBRIC => "Writing the Shootout rubric".to_string(),
                _ => format!("Learning {deck}"),
            };
            row.push(kit.label(&what, true));
        } else {
            let name = self.name();
            let teach = format!(
                "Fine Tuning: teach {name} the open deck, let it study it, learn it from first principles, or refactor \
                 its guide"
            );
            let about = format!("Learn About You: {name} interviews you, and keeps your profile");
            let plain = ActionStyle::default();
            row.push(kit.action("Teach", plain).pressing(Press::new(TEACH).tip(&teach, None)));
            row.push(kit.action("About you", plain).pressing(Press::new(ABOUT).tip(&about, None)));
        }
        Node::row(self.unit(3), Bias::CENTER, row)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(self.gutter(), 0, self.gutter(), 0)])
    }

    /// What it is doing, beside its face (`FaceStrip`); none at rest.
    fn status(&self) -> Option<String> {
        let (ai, live) = (self.ai, &self.ai.live);
        // An answer of a swarm's is looked at once its agents are done, and until then nothing is.
        let agents = || {
            let on = ai.session().map(|s| s.id.as_str());
            super::crews::busy(self.app).iter().any(|busy| Some(busy.as_str()) == on)
        };
        if !ai.running() && ai.check_waits() {
            // Between their end and the look nobody works, and it is not done all the same.
            let words = if agents() { "Waiting for its agents" } else { "Its answer is still to be checked" };
            return Some(words.into());
        }
        if ai.is_checked_now() && !ai.running() && !ai.check_waits() {
            return Some("Checking its answer against the card text".into());
        }
        let heard = self.hearing().and_then(|h| match () {
            () if h.hears() => Some("Listening"),
            () if h.writes() => Some("Writing down what you said"),
            () if h.aloud() => Some("Speaking"),
            () => None,
        });
        if heard.is_some() {
            return heard.map(Into::into);
        }
        if ai.asks.is_some() {
            return Some("Waiting on you".into());
        }
        if !ai.running() {
            let answers = face::line(self.app).map(str::to_string);
            let worn = || match face::worn(self.app) {
                Expression::Done => Some("Done"),
                Expression::Sad => Some("Stopped"),
                Expression::Sleeping => Some("Asleep"),
                _ => None,
            };
            let ended = || if ai.problem.is_some() { Some("Could not finish") } else { worn() };
            return answers.or_else(|| ended().map(str::to_string));
        }
        // A slow model, a busy provider and a line gone dead are told apart by nobody here: Stop is under it.
        if let Some(minutes) = ai.silent_for() {
            let s = if minutes == 1 { "" } else { "s" };
            return Some(format!("Nothing heard from the model for {minutes} minute{s}"));
        }
        let doing = || match self.mode() {
            _ if !live.written.is_empty() => "Writing",
            _ if studying(ai) => "Studying the deck",
            MODE_REFACTOR => "Refactoring the guide",
            MODE_WRITE => "Writing the guide",
            _ => "Thinking",
        };
        Some(live.working.clone().or_else(|| live.status.clone()).unwrap_or_else(|| doing().into()))
    }

    fn face(&self, compact: bool) -> Node {
        let kit = self.kit;
        let chessy = face::chessy(self.app);
        let size = match (chessy, self.phone()) {
            // A phone's keyboard is up: the glyph, and never her face under its least size.
            _ if compact => BAR,
            (true, true) => chessy::CHAT_PHONE,
            (true, false) => chessy::CHAT,
            (false, true) => COMPOSER_PHONE,
            (false, false) => COMPOSER,
        };
        let status = self.status().map(|status| {
            let mut letters = status.chars();
            let first: String = letters.next().into_iter().flat_map(char::to_lowercase).collect();
            format!("  {first}{}", letters.as_str())
        });
        let line = format!("{}{}", face::worn(self.app).kaomoji(), status.unwrap_or_default());
        let said = vec![kit.label(self.name(), false), kit.words_line(&line, true, TextAlign::Left)];
        let row = vec![face::at_the_box(kit, self.app, size), Node::column(0, Bias::START, said).weighted(1.0, true)];
        let row = Node::row(kit.px(if chessy { 14.0 } else { 10.0 }), Bias::CENTER, row);
        // Her copies stand clear of her.
        if chessy { row.outside(vec![Modifier::Named(FACE_SPOT.into())]) } else { row }
    }

    /// `QueuedRows`: the messages waiting, each with the ways to change it and to take it off.
    fn queued(&self) -> Option<Node> {
        let kit = self.kit;
        let waiting = self.ai.queue.waiting();
        let first = waiting.first()?;
        let reads = self.ai.reads_queue();
        let head = if reads && first.mid_run() {
            format!("Queued \u{b7} {} reads it at its next step", self.name())
        } else {
            "Queued \u{b7} sent when it finishes".to_string()
        };
        let row = |message: &super::queue::Message| {
            let pictures = match message.pictures.len() {
                0 => String::new(),
                1 => "a picture".to_string(),
                many => format!("{many} pictures"),
            };
            let mut words = if kotlin::is_blank(&message.text) {
                if message.pictures.len() == 1 { "A picture".to_string() } else { pictures }
            } else if pictures.is_empty() {
                message.text.clone()
            } else {
                format!("{}  \u{b7} {pictures}", message.text)
            };
            if reads && !message.mid_run() {
                words.push_str("  \u{b7} when it finishes");
            }
            let id = message.id;
            let parts = vec![
                kit.words_line(&words, false, TextAlign::Left).weighted(1.0, true),
                self.action("Edit", &format!("{EDIT}{id}"), ActionStyle::default()),
                self.action("Remove", &format!("{REMOVE}{id}"), ActionStyle::default()),
            ];
            Node::row(kit.px(4.0), Bias::CENTER, parts).with(Modifier::FillMaxWidth)
        };
        let lines = std::iter::once(kit.label(&head, false)).chain(waiting.iter().map(row)).collect();
        Some(Node::column(kit.px(4.0), Bias::START, lines).with(Modifier::FillMaxWidth))
    }

    /// The box itself: as many lines as are written, up to its most, and then the ones the caret is on.
    fn field(&self) -> Node {
        let kit = self.kit;
        let draft = &self.ai.draft;
        let caret = (self.ai.writing == Some(Writing::Box)).then(|| draft.caret());
        let room = self.width - 2 * self.gutter();
        let most = kit.px(BOX_MOST);
        let within = Constraints { min_height: 0, max_height: INFINITY, ..Constraints::up_to(room, 0) };
        let before = &draft.text()[..draft.caret().at];
        let down = (measure(&kit.typed_lines(before, None), within).bounds.height - most).max(0);
        let mut inside = Vec::new();
        if draft.text().is_empty() {
            inside.push(kit.words(&format!("Ask {}\u{2026}", self.name()), false, true));
        }
        inside.push(kit.typed_lines(draft.text(), caret).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Editable(draft.text().to_string()),
            Modifier::Silent,
            Modifier::VerticalScrolled(0, down),
        ]));
        // It keeps its name once a message is begun.
        let is = Is::a(What::Field).called(format!("Ask {}", self.name()));
        Node::stack((Bias::START, Bias::START), inside).is(is).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(self.px(tokens().grid.line), most),
            Modifier::Press(Press::field(BOX)),
        ])
    }

    /// `Composer`: its face and what it is doing, what waits, the box, and what goes with it.
    fn composer(&self, compact: bool, faced: bool) -> Node {
        let kit = self.kit;
        let ai = self.ai;
        let mut parts: Vec<Node> = faced.then(|| self.face(compact)).into_iter().collect();
        parts.extend(self.queued().map(|queued| {
            // On a phone lying down two of them pushed the box under them out of the window.
            let most = self.px(QUEUE_LYING);
            let within = Constraints { min_height: 0, max_height: INFINITY, ..Constraints::up_to(self.width, 0) };
            if !kit.large()
                || self.app.builder.form != (Form::Phone { tall: false })
                || measure(&queued, within).bounds.height <= most
            {
                return queued;
            }
            let scrolled = Modifier::VerticalScrolled(self.px(30), self.app.scrolled(QUEUED));
            queued.outside(vec![Modifier::FillMaxWidth, Modifier::Height(most), scrolled]).named(QUEUED)
        }));
        parts.extend(pictures::waiting(kit, self.app, ai));
        parts.push(self.field());
        if self.goes_out() && !hearing::behind(self.app) {
            parts.push(kit.nu_text(ORDINARY, Role::Label, kit.colors.quiet, None, TextAlign::Left));
        }
        let picture = Press::new(PICTURE)
            .caption("Attach a picture")
            .tip("Attach a picture \u{2014} or paste one, or drop it on the panel", None);
        let plain = ActionStyle::default();
        let mut row = vec![kit.action("Picture", plain).pressing(picture), self.speak(), self.talk()];
        if self.app.android {
            let photo = Press::new(PHOTO).tip(&format!("Take a photo for {} to see", self.name()), None);
            row.push(kit.action("Photo", ActionStyle { opens: true, ..plain }).pressing(photo));
        }
        let at = row.len();
        let holds = !kotlin::is_blank(ai.draft.text()) || !ai.attached.is_empty();
        let reading = ai.pictures.preparing();
        if ai.running() {
            if holds {
                let press = Press::new(QUEUE).unless(reading, Some(pictures::READING));
                row.push(
                    kit.action("Queue", ActionStyle { primary: true, disabled: reading, ..plain }).pressing(press),
                );
            }
            row.push(self.action("Stop", STOP, plain));
        } else {
            let why = if reading { pictures::READING } else { "Write something first" };
            let off = reading || !holds;
            let press = Press::new(SEND).unless(off, Some(why));
            row.push(kit.action("Send", ActionStyle { primary: true, disabled: off, ..plain }).pressing(press));
        }
        // A hint is shown whole or not at all.
        let between = self.unit(3);
        let most = Constraints::up_to(self.width, INFINITY);
        let taken: i32 = row.iter().map(|node| measure(node, most).bounds.width + between).sum();
        let room = self.width - 2 * self.gutter() - taken;
        let hint = self.hint();
        let hint = if let Some(line) = self.hears() {
            line
        } else if kit.width_of(&hint, Role::Label) <= room {
            Node::stack((Bias::END, Bias::CENTER), vec![kit.label(&hint, true)]).with(Modifier::FillMaxWidth)
        } else {
            Node::space()
        };
        // In a small panel the last of them had no width while Ai worked, and it is Stop.
        let last = row.split_off(at);
        // Nor was there one for Talk in a column with large letters: they go on under one another.
        let asks: i32 = row.iter().map(|node| measure(node, most).bounds.width + between).sum();
        if asks - between > self.width - 2 * self.gutter() {
            row = vec![Node::flow(between, Along::Start, 0, row)];
        }
        parts.push(parts::ends(kit, self.width - 2 * self.gutter(), between, row, hint, last));
        let around = self.gutter();
        Node::column(self.unit(2), Bias::START, parts)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(around, around, around, around)])
    }

    /// What is heard of the person, and said to them.
    fn hearing(&self) -> Option<&Hearing> {
        self.app.held::<Hearing>()
    }

    /// The phone's ordinary recogniser listens.
    fn goes_out(&self) -> bool {
        self.hearing().is_some_and(Hearing::goes_out)
    }

    /// The word that opens the microphone, and shuts it.
    fn speak(&self) -> Node {
        let on = self.hearing().is_some_and(Hearing::hears);
        let busy = on || self.hearing().is_some_and(Hearing::writes);
        let talks = self.hearing().is_some_and(Hearing::talks);
        let off = talks || self.hearing().is_some_and(|h| h.fetched().is_some());
        let why = if talks { "Talk mode is listening" } else { "The speech model is downloading" };
        let tip = if on { "Stop listening".to_string() } else { format!("Speak to {}", self.name()) };
        let style = ActionStyle { toggled: busy.then_some(true), disabled: off, ..ActionStyle::default() };
        let press = Press::new(SPEAK).tip(&tip, keys(DeskAction::AiVoice).as_deref()).unless(off, Some(why));
        self.kit.action(if on { "Stop" } else { "Speak" }, style).pressing(press)
    }

    /// The word that begins talk mode, and ends it.
    fn talk(&self) -> Node {
        let on = self.hearing().is_some_and(Hearing::talks);
        let begins = "Talk mode: a conversation out loud \u{2014} speak, hear the answer, speak again";
        let style = ActionStyle { toggled: on.then_some(true), ..ActionStyle::default() };
        let press = Press::new(TALK).tip(if on { "End talk mode" } else { begins }, None);
        self.kit.action(if on { "End talk" } else { "Talk" }, style).pressing(press)
    }

    /// What stands in the hint's place while it listens (`VoiceMeter`), fetches the speech model or talks.
    fn hears(&self) -> Option<Node> {
        let (kit, h) = (self.kit, self.hearing()?);
        if h.hears() {
            let words = if h.talks() { "Talk mode \u{b7} listening" } else { "Listening \u{b7} pause to finish" };
            return Some(kit.working(words, Some(&format!("{}%", h.percent()))));
        }
        if let Some(here) = h.fetched() {
            return Some(kit.label(&format!("Downloading the speech model \u{b7} {here}%"), true));
        }
        let words = if h.aloud() {
            "Talk mode \u{b7} speaking \u{b7} End talk ends it"
        } else {
            "Talk mode \u{b7} End talk ends it"
        };
        h.talks().then(|| kit.label(words, true))
    }

    /// What Enter does, on what the words are written with: a soft keyboard's breaks the line.
    fn hint(&self) -> String {
        let soft = self.app.builder.form.touch() && !self.app.keyboard;
        match (self.ai.running(), soft) {
            (true, false) => "Enter queues it \u{b7} Esc stops".into(),
            (true, true) => format!("{} is answering \u{b7} Queue to add", self.name()),
            (false, true) if self.phone() => "Tap Send to send".into(),
            (false, true) => "Tap Send to send \u{b7} Enter for a new line".into(),
            (false, false) => "Enter sends".into(),
        }
    }
}

/// Whether the panel stands with its box in sight.
pub(super) fn has_box(app: &App) -> bool {
    let elsewhere = |ai: &AiState| ai.groups_shown || ai.history_open || ai.wizard_open || ai.demo.is_some();
    super::hands::open(app) && !app.held::<AiState>().is_some_and(elsewhere)
}

/// `ai.studying`: Ai is the one that learns.
pub(super) fn studying(ai: &AiState) -> bool {
    ai.session().is_some_and(|session| [MODE_STUDY, MODE_PRINCIPLES, MODE_SEMINAR].contains(&session.mode.as_str()))
}

/// The tokens a conversation is, by the provider's count when it gave one, else the app's own.
pub(super) fn total(app: &App, session: &AiSession) -> i64 {
    context_windows::total(session, &tools(app))
}
