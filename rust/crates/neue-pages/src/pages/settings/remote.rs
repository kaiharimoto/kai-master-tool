//! Settings › Remote (`SettingsPage.kt`'s `RemoteRows`): on a desk its door for paired phones, and on a phone the desk it is
//! paired with. With Ai off, only the ways to stop it.

use std::rc::Rc;

use neue_core::ai::remote::remote_devices;
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Along, Bias, Modifier, Node, Painter};

use super::rows::{Sheet, Switch};
use crate::faces;
use crate::pages::duel::ai_name;
use crate::remote;
use crate::shell::{App, Drawn, Menu, Row};

const ALL: &str = "settings:remote:";
const NETWORK: &str = "settings:remote:network";
const OPEN: &str = "settings:remote:open";
const PAIR: &str = "settings:remote:pair";
const CLOSE: &str = "settings:remote:close";
const LET_GO: &str = "settings:remote:unpair:";
const CAMERA: &str = "settings:remote:scan:camera";
const PICTURE: &str = "settings:remote:scan:picture";
const DESK: &str = "settings:remote:desk";
const UNPAIR: &str = "settings:remote:unpair";
const NOTICES: &str = "settings:remote:notices";

/// How wide a code stands, in dp.
const CODE: f32 = 180.0;

/// `Also through your door`.
pub(super) const THROUGH: Switch = Switch {
    name: "settings:remote:through:",
    read: |app| remote::held(app).is_some_and(|remote| remote.view.through),
    write: |app, on| remote::asked(app, |desk| desk.set_through_door(on)),
};

/// A day as a file says it, and the time.
fn moment(app: &App, at: i64) -> String {
    format!("{}, {}", crate::library::written_day(app, at), app.clock(at))
}

impl Sheet<'_> {
    /// The remote's own row; whether this window has one.
    pub(super) fn remote(&mut self) -> bool {
        if remote::desk(self.app).is_some() {
            self.door();
        } else if remote::phone(self.app).is_some() {
            if self.app.unnoticed {
                self.unnoticed();
            }
            self.paired();
        } else {
            return false;
        }
        true
    }

    fn door(&mut self) {
        let (kit, app) = (self.kit, self.app);
        let Some(its) = remote::held(app) else { return };
        let (view, on) = (&its.view, app.settings().ai.enabled);
        let mut lines = Vec::new();
        match view.addresses.as_slice() {
            [] => {}
            [(words, _)] => lines.push(kit.words(&format!("On {words}"), false, false)),
            several => {
                let chosen = several.iter().find(|(_, at)| Some(at) == view.chosen.as_ref());
                let words = chosen.map_or("Choose the network your phone is on", |(words, _)| words);
                lines.push(self.menu(NETWORK, words, "network your phone is on"));
            }
        }
        let mut does = Vec::new();
        if !view.open && on {
            does.push(self.action(OPEN, "Open the door", ActionStyle::default(), None));
        } else if view.open {
            if on {
                does.push(self.action(PAIR, "Pair a phone", ActionStyle::default(), None));
            }
            does.push(self.action(CLOSE, "Close the door", ActionStyle::default(), None));
        }
        if !does.is_empty() {
            lines.push(Node::flow(self.px(8.0), Along::Start, self.px(8.0), does));
        }
        if on {
            let address = &app.settings().lounge.address;
            let words = if remote::addressed(app) {
                format!(
                    "Also through your door ({address}), while the Lounge's door is open: a paired phone away from home \
                     reaches this computer, end to end encrypted to it. Pairing stays on this network."
                )
            } else {
                "Also through your door: set the Lounge's address first (Settings › Sharing & integrations › Lounge hosting).".to_string()
            };
            let toggle = self.toggle(&THROUGH).with(Modifier::Describes("Also through your door".to_string()));
            let words = kit.words(&words, false, false).weighted(1.0, true);
            lines.push(Node::row(self.px(8.0), Bias::START, vec![toggle, words]));
        }
        if let Some(problem) = &its.problem {
            lines.push(kit.words(problem, true, false));
        }
        if let Some(code) = &its.code {
            let (picture, side) = (Rc::clone(&code.picture), self.px(CODE));
            let draws = Painter::still(Rc::new(move |canvas, r| picture.draw(canvas, faces::skia_rect(r))));
            // Whoever sees it may pair a phone by it.
            let key = Modifier::HoldsKey(code.words.clone());
            let square = vec![Modifier::Width(side), Modifier::Height(side), key, Modifier::Draw(draws)];
            lines.push(Node::space().outside(square).named("settings:remote:code"));
            let words =
                format!("Scan it with Neue on your phone: good for {}, for one phone.", remote::clock(code.left));
            lines.push(kit.words(&words, false, false));
        }
        if view.devices.is_empty() {
            lines.push(kit.words("No phone is paired.", false, false));
        }
        for (at, phone) in view.devices.iter().enumerate() {
            let mut words = remote_devices::shown(&phone.name);
            if phone.paired_at > 0 {
                words.push_str(&format!(" \u{b7} paired {}", moment(app, phone.paired_at)));
            }
            if phone.last_seen > 0 {
                words.push_str(&format!(" \u{b7} last here {}", moment(app, phone.last_seen)));
            }
            let unpair = self.action(&format!("{LET_GO}{at}"), "Unpair", ActionStyle::default(), None);
            let words = kit.words(&words, false, false).weighted(1.0, false);
            lines.push(Node::row(self.px(8.0), Bias::CENTER, vec![words, unpair]));
        }
        let name = ai_name(app);
        let help = if on {
            format!(
                "Your phone, paired with this computer, follows {name}'s swarms, answers their questions and starts or stops \
                 them while you are away from the desk \u{2014} on this network, or away from home when Also through your \
                 door is on; every yes signed after you unlock the phone. The door listens only while it is open here. \
                 Letters a phone sends through sync are taken at each sync while {name} is on."
            )
        } else {
            "The assistant is off: the door is closed and nothing a phone sends is acted on \u{2014} not through the door, \
             not through sync. Unpair a phone here."
                .to_string()
        };
        self.row("Remote", &help, None, Node::column(self.px(6.0), Bias::START, lines));
    }

    /// Android shows nothing this app tells of: said here alone, and only while it is so.
    fn unnoticed(&mut self) {
        let name = ai_name(self.app);
        let words = format!(
            "Android shows no notifications of Neue, so nothing tells you that {name} has finished, or that your desk asks \
             something, while another app is in front. {name} works on all the same."
        );
        let on = self.action(NOTICES, "Turn on in Android", ActionStyle::default(), None);
        self.row("Notifications", &words, None, on);
    }

    fn paired(&mut self) {
        let (kit, app) = (self.kit, self.app);
        let (Some(phone), Some(its)) = (remote::phone(app), remote::held(app)) else { return };
        let on = app.settings().ai.enabled;
        let mut lines = Vec::new();
        if let Some((address, since)) = phone.desk() {
            let mut words = format!("Paired with {address}");
            if since > 0 {
                words.push_str(&format!(" since {}", crate::library::written_day(app, since)));
            }
            lines.push(kit.words(&words, false, false));
            let mut does = Vec::new();
            if on {
                does.push(self.action(DESK, "Open the desk", ActionStyle::default(), None));
            }
            does.push(self.action(UNPAIR, "Unpair", ActionStyle::default(), None));
            lines.push(Node::row(self.px(8.0), Bias::START, does));
        } else if let Some(locked) = phone.refusal() {
            lines.push(kit.words(&locked, true, false));
        } else if !on {
            lines.push(kit.words("Turn the assistant on to pair this phone.", false, false));
        } else {
            let off = remote::pairing(app).then_some("Pairing");
            let scans = [(CAMERA, "Scan its code"), (PICTURE, "Code from a picture")];
            let scans = scans.map(|(name, words)| self.action(name, words, ActionStyle::default(), off));
            lines.push(Node::flow(self.px(8.0), Along::Start, self.px(8.0), scans.into()));
            if off.is_some() {
                lines.push(kit.working("Pairing", None));
            }
        }
        if let Some(said) = &its.said {
            lines.push(kit.words(said, true, false));
        }
        let name = ai_name(app);
        let help = format!(
            "This phone, paired with Neue on your computer, follows {name}'s swarms there, answers their questions and starts \
             or stops them \u{2014} on the same network, every yes only after you unlock the phone. On the computer, open the \
             door in Settings › Assistant › Runs & usage › Remote and choose Pair a phone."
        );
        self.row("Remote", &help, None, Node::column(self.px(6.0), Bias::START, lines));
    }
}

/// What pressing `name` does; whether it was one of these.
pub(super) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    if !name.starts_with(ALL) {
        return false;
    }
    if let Some(at) = name.strip_prefix(LET_GO).and_then(|at| at.parse::<usize>().ok()) {
        let phone = remote::held(app).and_then(|remote| remote.view.devices.get(at)).map(|p| p.fingerprint.clone());
        if let Some(phone) = phone {
            remote::asked(app, |desk| desk.revoke(&phone));
        }
        return true;
    }
    match name {
        NOTICES => app.asked.push(crate::menus::Ask::Notices),
        NETWORK => app.menu = Some(networks(app, drawn.under_choice(NETWORK))),
        OPEN => remote::asked(app, |desk| desk.open()),
        PAIR => remote::pair(app),
        CLOSE => {
            remote::shut(app);
            remote::asked(app, |_| Ok(()));
        }
        DESK => remote::open_desk(app),
        UNPAIR => remote::unpair(app),
        CAMERA | PICTURE => {
            if let Some(phone) = remote::phone(app) {
                phone.scan(name == CAMERA);
            }
        }
        _ => return false,
    }
    true
}

/// The networks to choose from. Chosen while the door is open, it opens again on that one.
fn networks(app: &App, at: (f32, f32)) -> Menu {
    let held = remote::held(app);
    let row = |(words, address): (String, String)| {
        let chosen = held.is_some_and(|remote| remote.view.chosen.as_ref() == Some(&address));
        let to = address.clone();
        let choose = move |app: &mut App| {
            remote::asked(app, |desk| {
                desk.choose(&to)?;
                if desk.is_open() { desk.open() } else { Ok(()) }
            });
        };
        Row::new(address, words, choose).chosen(chosen)
    };
    let all = held.map(|remote| remote.view.addresses.clone()).unwrap_or_default();
    Menu::new("network", at, all.into_iter().map(row).collect())
}
