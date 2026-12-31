//! A table of two devices whose host's app ended in the middle of a duel, by a crash or by Android while it was out of sight (B1341). While
//! a guest sits at it the table is kept in a file of its own, `duel/net/current.json`, which no sync takes along. The next start finds the
//! duel and the file, and the person opens the table again: on the port it had, with the code and the seat it had, so the guest comes
//! back as after a line that dropped. Nothing is opened to the network by itself.

use neue_core::duel::net::net_match::{self, NetMatch, OpenTable};
use neue_core::duel::net::pair_code;

use super::duels::Duels;
use super::net::Role;
use super::store::Kept;
use crate::shell::App;

const FILE: &str = "net/current.json";

/// What of a table that was closed under its duel is there to go on with.
#[derive(Default)]
pub(super) enum Again {
    #[default]
    Nothing,
    /// It was open as the app ended.
    Closed(Box<OpenTable>),
    /// It is open again, and its guest is waited for.
    Waits,
}

impl Duels {
    /// The table kept as it stands, while a guest sits at it.
    pub(super) fn keeps_the_table(&mut self) {
        let duel =
            self.game.as_ref().map(|g| g.header.id.clone()).filter(|id| self.net.guest_duel.as_ref() == Some(id));
        let at = self.net.code.as_deref().and_then(pair_code::decode);
        let (Some(duel), Some(at), Some(token)) = (duel, at, self.net.guest_token.clone()) else { return };
        let Some((game, ([host, guest], before), plays)) = self.net.games.kept() else { return };
        let windows = self.net.guest_windows.clone();
        let (port, secret) = (at.port, at.secret);
        let table = OpenTable { duel, port, secret, token, windows, game, host, guest, plays, before };
        if let Err(why) = self.store.write(FILE, &net_match::write_table(&table)) {
            self.unsaid.push(format!("The table could not be kept, should the app close: {why}"));
        }
    }

    /// The table is left, and there is none to come back to.
    pub(super) fn forgets_the_table(&mut self) {
        self.net.again = Again::Nothing;
        // One that stays names a duel, and is of no other.
        let _ = self.store.remove(FILE);
    }

    /// The table of the duel read back, where this app ended while it was open.
    pub(super) fn finds_the_table(&mut self) {
        let duel = self.game.as_ref().map(|g| g.header.id.as_str());
        let kept = self.store.read(FILE, net_match::read_table);
        if let Kept::Read(table) = kept
            && duel == Some(table.duel.as_str())
        {
            self.net.again = Again::Closed(Box::new(table));
        }
    }

    /// Whether the table on the screen was closed under its duel, and may be opened again.
    pub(super) fn may_open_again(&self) -> bool {
        matches!(self.net.again, Again::Closed(_)) && self.left() && !self.net.guest()
    }

    /// Whether it is open again and nobody has come back to it yet.
    pub(super) fn waits_again(&self) -> bool {
        matches!(self.net.again, Again::Waits)
    }

    /// What is said of it, whichever it is.
    pub(super) fn said_of_again(&self) -> Option<String> {
        let them = self.net.them();
        match self.net.again {
            Again::Closed(_) if self.may_open_again() => Some(format!(
                "The app closed during this duel. Open the table again, and {them} can come back with the same code."
            )),
            Again::Waits => Some(format!("The table is open again. {them} can come back with this code.")),
            _ => None,
        }
    }

    /// The table opened again for the guest it had. On another port, where the one it had is taken, the code is another too.
    pub(super) fn opens_again(&mut self, app: &App) {
        if !self.may_open_again() {
            return;
        }
        let Again::Closed(table) = std::mem::take(&mut self.net.again) else { return };
        // The one it was kept for, whatever was put on the table since.
        let duel = self.game.as_ref().filter(|g| g.header.id == table.duel);
        let Some(seat) = duel.and_then(|g| g.header.seats.first().cloned()) else { return };
        let Some(code) = self.net.opens(app, Some((table.port, table.secret))) else {
            self.problem = Some("No local network to open the table on. Join the same Wi-Fi as before.".into());
            self.net.again = Again::Closed(table);
            return;
        };
        let (rules, mine) = (NetMatch::again(&table), super::net::brings(&seat, &table.host));
        let over = self.game.as_ref().is_some_and(|g| super::chrome::is_over(&g.state));
        self.net.role = Some(Role::Host);
        self.net.code = Some(code);
        self.net.host_seat = Some(mine.clone());
        self.net.guest_token = Some(table.token.clone());
        self.net.guest_duel = Some(table.duel.clone());
        self.net.guest_windows.clone_from(&table.windows);
        self.net.games.goes_on(rules, (mine, table.host.side.clone()), table.game, over);
        self.net.status = Some(format!("Waiting for {} to come back", self.net.them()));
        self.net.again = Again::Waits;
        // Kept anew, with the code it has now.
        self.keeps_the_table();
        self.follow_the_games();
        self.turned();
    }
}
