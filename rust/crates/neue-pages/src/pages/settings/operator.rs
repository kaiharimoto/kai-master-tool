//! Settings › Claude at your desk (`OperatorSettings.kt`): the switch, this computer's address, the token, the line Claude Code
//! adds it with, and what Claude did. These rows are the only way the operator is turned on.
//!
//! The door through the tunnel and what goes with it keep their places and say that they are not here, and so does Keep Neue
//! running, which an installed app alone can have.

use super::rows::{Sheet, Switch};
use crate::menus::Ask;
use crate::operator::{self, AtDesk, View};
use crate::shell::{App, Drawn, Menu, Note, Row};
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Bias, Node};

const PORT: &str = "settings:operator:port";
const COPY_ADDRESS: &str = "settings:operator:copy-address";
const COPY_TOKEN: &str = "settings:operator:copy-token";
const REGENERATE: &str = "settings:operator:regenerate";
const COPY_LINE: &str = "settings:operator:copy-line";

/// The ports there are to choose from: the first stands for the one the settings begin with, which is the app's you have now
/// ([`AtDesk::address`]).
const PORTS: [i32; 5] = [47_617, 47_621, 47_623, 47_627, 47_629];

/// The switch.
pub(super) const ON: Switch = Switch {
    name: "settings:operator:on:",
    read: |app| app.settings().operator.on,
    write: |app, on| app.update_settings(|s| s.operator.on = on),
};

/// The port of an address, as it is said.
fn port_of(address: &str) -> String {
    address.rsplit_once(':').map(|(_, rest)| rest.split('/').next().unwrap_or(rest).to_string()).unwrap_or_default()
}

/// A token as it is shown: its last four alone.
fn tail(token: &str) -> String {
    let at = token.char_indices().rev().nth(3).map_or(0, |(at, _)| at);
    format!("{}{}", "\u{2022}".repeat(8), &token[at..])
}

impl Sheet<'_> {
    /// The section, or the words that it is not here where this window has no operator.
    pub(super) fn operator(&mut self) -> bool {
        let app = self.app;
        let (Some(desk), Some(view)) = (operator::desk(app), operator::view(app)) else { return false };
        self.operator_here(desk.as_ref(), view);
        true
    }

    fn operator_here(&mut self, desk: &dyn AtDesk, view: &View) {
        let kit = self.kit;
        let port = self.app.settings().operator.port;
        let address = desk.address(port);
        let state = match (&view.problem, view.running) {
            // What is wrong in medium, the state quiet.
            (Some(problem), _) => kit.words(problem, true, false),
            (None, true) => kit.words(&format!("On at {address}"), false, true),
            (None, false) => kit.words("Off", false, true),
        };
        let toggle = self.toggle(&ON);
        let control = self.line(vec![toggle, state.weighted(1.0, false)]);
        self.row(
            "Let Claude work in this app",
            "Claude Code on this computer reads this app as you see it: its files, its log, its runs, its window. Never a \
             key. It reads and changes nothing: what it may do is not in this version yet. Every call is written down below.",
            Some(&ON),
            control,
        );
        self.not_here(
            "Keep Neue running",
            "Starts the app when you sign in, and again within ten minutes if it closed without you quitting it.",
        );
        let control = vec![
            kit.words(&address, false, false),
            self.menu(PORT, &port_of(&address), "port"),
            self.action(COPY_ADDRESS, "Copy", ActionStyle::default(), None),
        ];
        let control = self.line(control);
        self.row(
            "On this computer",
            "Claude Code on this computer adds the app with the line below. It never stands where the app you have now does, \
             so both may be on.",
            None,
            control,
        );
        let shown = view.running.then(|| desk.token()).flatten().map_or("None yet".to_string(), |token| tail(&token));
        let control = vec![
            kit.words(&shown, false, false),
            self.action(COPY_TOKEN, "Copy", ActionStyle::default(), None),
            self.action(REGENERATE, "Regenerate", ActionStyle::default(), None),
        ];
        let control = self.line(control);
        self.row(
            "Token",
            "What Claude sends with every call. Kept with the app's secrets on this computer: never synced, never in a \
             backup, never in a log. Regenerate shuts out every client holding the old one at once.",
            None,
            control,
        );
        let line = desk.command(port, "<token>");
        let copy = self.action(COPY_LINE, "Copy the line", ActionStyle::default(), None);
        self.row(
            "Claude Code",
            &format!("Paste in a terminal on this computer, then start a new Claude Code session: {line}"),
            None,
            copy,
        );
        for (label, help) in [
            (
                "Through your door",
                "Claude on claude.ai reaches this app through the Cloudflare tunnel the Lounge uses.",
            ),
            ("Hostname", "The name Cloudflare carries to this computer."),
            ("Only Claude's servers", "Through the door, only calls from Anthropic's range for connectors are let in."),
            (
                "Can Claude reach it?",
                "Knocks from this computer, out through the internet and back in through the tunnel.",
            ),
            ("On claude.ai", "The address to add as a custom connector."),
        ] {
            self.not_here(label, help);
        }
        let mut help = "The last fifty calls, newest first. The whole record is operator/log.jsonl in the data folder."
            .to_string();
        if view.refused > 0 {
            help.push_str(&format!(
                " {} knocks were refused since the app opened (operator/refused.jsonl, counted a minute at a time).",
                view.refused
            ));
        }
        let mut calls: Vec<Node> = view
            .calls
            .iter()
            .map(|call| kit.words(&operator::call_line(call, self.app.zone), !call.ok, false))
            .collect();
        if calls.is_empty() {
            calls.push(kit.words("Nothing yet.", false, true));
        }
        let calls = Node::column(self.px(2.0), Bias::START, calls);
        self.row("What Claude did", &help, None, calls);
    }

    fn line(&self, of: Vec<Node>) -> Node {
        Node::row(self.px(12.0), Bias::CENTER, of)
    }
}

/// What pressing `name` does; whether it was one of these.
pub(super) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    let Some(desk) = operator::desk(app).filter(|_| name.starts_with("settings:operator:")) else { return false };
    let port = app.settings().operator.port;
    let mut copy = |text: Option<String>, said: &str| match text {
        Some(text) => app.asked.push(Ask::Copy { text, said: said.into() }),
        None => app.notes.say(Note::new("The keys file could not be read, so there is no token to copy.")),
    };
    match name {
        COPY_ADDRESS => copy(Some(desk.address(port)), "The address is on the clipboard"),
        COPY_TOKEN => copy(desk.token(), "The token is on the clipboard"),
        COPY_LINE => {
            let line = desk.token().map(|token| desk.command(port, &token));
            copy(line, "The line is on the clipboard, the token in it");
        }
        REGENERATE => {
            let said = desk.regenerate();
            app.notes.say(Note::new(
                said.map_or_else(|why| why, |()| "A new token. The old one is refused from now on.".into()),
            ));
        }
        PORT => app.menu = Some(ports(app, desk.as_ref(), drawn.under_choice(PORT))),
        _ => return false,
    }
    true
}

fn ports(app: &App, desk: &dyn AtDesk, at: (f32, f32)) -> Menu {
    let now = app.settings().operator.port;
    let row = |port: i32| {
        let set = move |app: &mut App| app.update_settings(|s| s.operator.port = port);
        Row::new(port.to_string(), port_of(&desk.address(port)), set).chosen(port == now)
    };
    let mut all = PORTS.to_vec();
    if !all.contains(&now) {
        all.push(now);
    }
    Menu::new("port", at, all.into_iter().map(row).collect())
}
