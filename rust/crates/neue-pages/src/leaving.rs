//! Neue closed by the person while somebody is at their table, in the Lounge or from another device (B1723): that breaks it off for them both, so it
//! is asked first, in one sentence. Closed a second time it closes. The system as it shuts down is never asked anything, and an update says
//! what it would end in a way of its own ([`crate::updates::waits`]).

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::Node;
use neue_kit::press::Press;

use crate::lounge::center;
use crate::lounge::client::Client;
use crate::pages::duel::duels::Duels;
use crate::pages::duel::net::Role;
use crate::shell::{After, App, Dialog};

const STAY: &str = "leaving:stay";
const CLOSE: &str = "leaving:close";

/// What closing the app would end for somebody else; none where nobody is there.
#[must_use]
pub fn ends(app: &App) -> Option<String> {
    friends(app).or_else(|| {
        let duels = app.held::<Duels>().filter(|duels| duels.holds_the_screen())?;
        let who = duels.net.peer.as_deref()?;
        // Nothing is lost at once: the host opens the table again as Neue opens, and a guest who joins it by its code has their seat back.
        let ends = if duels.net.role == Some(Role::Guest) {
            "your seat is kept as long as their table is open"
        } else {
            "it stops until you open this table again"
        };
        Some(format!("You are in a duel with {who}. If you close Neue, {ends}."))
    })
}

/// The Lounge's friends, where it is open and any is there.
fn friends(app: &App) -> Option<String> {
    let client = app.held::<Client>().filter(|_| center::is_open(app))?;
    let there: Vec<&str> =
        client.lounge.members.iter().filter(|m| m.online && !m.host).map(|m| m.nick.as_str()).collect();
    let who = match there.as_slice() {
        [] => return None,
        [one] => format!("{one} is"),
        [one, other] => format!("{one} and {other} are"),
        [one, rest @ ..] => format!("{one} and {} others are", rest.len()),
    };
    let duel = client.lounge.rooms.iter().any(|room| room.playing);
    let ends = if duel { ", and the duel there ends" } else { "" };
    Some(format!("{who} in your Lounge. If you close Neue, the Lounge closes{ends}."))
}

/// The person closes the app: whether it is asked about first and stays open meanwhile. Asked already, it closes.
pub fn asks(app: &mut App) -> bool {
    if app.dialog_is::<Leaving>() || ends(app).is_none() {
        return false;
    }
    app.open_dialog(Leaving);
    true
}

struct Leaving;

impl Dialog for Leaving {
    fn title(&self, _: &App) -> String {
        "Close Neue?".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        // Whoever was there may have gone since.
        Some(ends(app).unwrap_or_else(|| "Nobody is at your table any more.".into()))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        vec![
            kit.action("Close Neue", ActionStyle::default()).pressing(Press::new(CLOSE)),
            kit.action("Stay", primary).pressing(Press::new(STAY)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        app.quits |= name == CLOSE;
        if name == CLOSE || name == STAY { After::Closes } else { After::Stays }
    }
}
