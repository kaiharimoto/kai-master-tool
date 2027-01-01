//! The ways to the Lounge's door, as this computer has them (`LoungeDoor.jvm.kt`): the door itself, Cloudflare's tunnel, the
//! page put inside the app, and the cards' pictures, each kept once it was fetched, so a duel's cards cost their server one
//! request each, ever. What is asked here is asked on the door's own threads, never the window's.

use neue_core::edition::NAME;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use neue_host::kept::kept_as;
use neue_net::knock::knock;
use neue_net::lounge_door::{self as door, Art, Behind};
use neue_net::table::lan_address;
use neue_net::tunnel::{self, LOUNGE, Tunnel};
use neue_net::ws;
use neue_pages::card_back;
use neue_pages::faces;
use neue_pages::lounge::center::{self, Ended, House, Line, Opened, Says, TUNNEL, Ways};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

use crate::left_tunnel::LeftTunnel;
use crate::remote;

use pictures::{Got, Turns};

mod page {
    include!(concat!(env!("OUT_DIR"), "/lounge_page.rs"));
}

/// The page's files, each copied out once.
static PAGE: LazyLock<HashMap<&str, Arc<Vec<u8>>>> =
    LazyLock::new(|| page::FILES.iter().map(|(name, bytes)| (*name, Arc::new(bytes.to_vec()))).collect());

/// Where Kotlin's page has the back of a card.
const KOTLINS_BACK: &str = "composeResources/com.kaiharimoto.table.res/drawable/card_back.png";

/// A file of the page. A page of Kotlin's that is still open once this app stands in its place fetches one thing late, as its
/// first table is drawn, and stops for good without it.
fn served(path: &str) -> Option<Arc<Vec<u8>>> {
    PAGE.get(path).cloned().or_else(|| (path == KOTLINS_BACK).then(|| Arc::new(card_back::ART.to_vec())))
}

/// This computer's ways.
pub struct Desk {
    root: DataRoot,
    tunnel: Tunnel,
    /// The door for the person's paired phones, which a phone away from home reaches through this one.
    phones: Arc<remote::Door>,
}

impl Desk {
    /// With the pictures kept in the app's folder, over the app's one `tunnel`; `phones` is the door a paired phone is carried
    /// to.
    pub fn new(root: DataRoot, tunnel: Tunnel, phones: Arc<remote::Door>) -> Self {
        Desk { root, tunnel, phones }
    }
}

/// This computer's one tunnel, for the Lounge's door and the operator's (`NeueHolders.tunnel`): its token is read among the
/// app's keys each time it starts, and one an app left running in `root`'s name is ended first.
pub fn tunnel(root: DataRoot, secrets: Secrets) -> Tunnel {
    Tunnel::new(tunnel::running(tunnel::cloudflared, LeftTunnel::new(root)), Box::new(move || secrets.get(TUNNEL)))
}

/// The door held open.
struct Held(door::Holds);

impl center::Holds for Held {
    fn network(&self) -> Result<(), String> {
        self.0.answers_at(lan_address().ok_or("this computer is on no network")?)
    }
}

impl Ways for Desk {
    fn open(&self, house: Arc<House>, port: u16, lan: bool) -> Result<Opened, String> {
        let id = format!("{:016x}{:016x}", door::chance(), door::chance());
        let behind = Doorman { house, root: self.root.clone(), phones: self.phones.clone(), turns: Turns::default() };
        let holds = door::open(Box::new(behind), &id, port, lan)?;
        Ok(Opened { holds: Box::new(Held(holds)), id })
    }

    fn tunnel(&self, line: Line, ended: Ended) -> Result<(), String> {
        if self.tunnel.wanting().iter().any(|who| who == LOUNGE) {
            self.tunnel.restart()
        } else {
            self.tunnel.want(LOUNGE, &line, &ended)
        }
    }

    fn release(&self) {
        self.tunnel.release(LOUNGE);
    }

    fn installed(&self) -> bool {
        tunnel::cloudflared().is_some()
    }

    fn lan(&self) -> Option<String> {
        lan_address().map(|at| at.to_string())
    }

    fn knock(&self) -> fn(&str) -> Result<(u16, String), String> {
        knock
    }

    fn chance(&self) -> fn() -> u64 {
        door::chance
    }
}

/// What stands behind the door: the pages' own house, the page and the pictures.
struct Doorman {
    house: Arc<House>,
    root: DataRoot,
    phones: Arc<remote::Door>,
    /// One picture is asked for at a time, whoever wants it.
    turns: Turns,
}

impl Doorman {
    /// A picture kept, so that its maker is asked for it once. Only a picture is.
    fn keep(&self, id: i32, (folder, file): (&str, &str), bytes: &[u8]) {
        if faces::decode(id, bytes).is_err() {
            return;
        }
        let kept = self.root.create_dir(folder).and_then(|()| self.root.write(file, bytes));
        if let Err(why) = kept {
            eprintln!("{NAME}: the picture of {id} was not kept: {why}");
        }
    }
}

impl Behind for Doorman {
    fn passcode(&self) -> Option<String> {
        self.house.passcode()
    }

    fn page(&self, path: &str) -> Option<Arc<Vec<u8>>> {
        served(path)
    }

    fn cards(&self) -> (u64, Arc<Vec<u8>>) {
        self.house.cards()
    }

    fn art(&self, _original: bool, id: i32) -> Art {
        // Only a card of the pool's: nobody has this computer ask for whatever number they like. The original pictures are
        // not in this version, so the small one stands for each.
        if !self.house.knows(id) {
            return Art::None;
        }
        let url = format!("https://images.ygoprodeck.com/images/cards_small/{id}.jpg");
        let Some((folder, file)) = kept_as(&url) else { return Art::None };
        let kept = || self.root.read(&file).ok();
        if let Some(kept) = kept() {
            return Art::Here(kept);
        }
        // Kept while its turn is still its own, so that whoever waited for the same one finds it.
        let ask = || neue_net::get_or_wait(&url).inspect(|bytes| self.keep(id, (&folder, &file), bytes));
        match self.turns.get(kept, ask) {
            // Only a picture is handed on.
            Got::Here(bytes) if faces::decode(id, &bytes).is_ok() => Art::Here(bytes),
            Got::Here(_) | Got::None => Art::None,
            Got::Later(wait) => Art::Later(wait),
        }
    }

    fn knows(&self, token: &str) -> bool {
        self.house.knows_friend(token)
    }

    fn came(&self, guest: u64, token: &str) {
        self.house.came(guest, token);
    }

    fn opened(&self, guest: u64, says: ws::Says) {
        let tells: Says = Box::new(move |message| match message {
            Some(text) => says.say(&text),
            None => says.close(),
        });
        self.house.opened(guest, tells);
    }

    fn heard(&self, guest: u64, message: String) {
        self.house.heard(guest, &message);
    }

    fn gone(&self, guest: u64) {
        self.house.gone(guest);
    }

    /// Asked as each phone comes: the person opens and shuts their own door, and lets phones through this one, while it is open.
    fn remote(&self) -> Option<u16> {
        self.phones.end()
    }

    fn now(&self) -> i64 {
        neue_pages::library::now()
    }
}

mod pictures;

#[cfg(test)]
mod browser;
#[cfg(test)]
mod phones;

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{KOTLINS_BACK, served};

    #[test]
    fn a_page_of_kotlins_still_open_has_the_back_of_a_card() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/table");
        // Named as Kotlin's build names it: the module's package, and the file as it lies there.
        let build = fs::read_to_string(format!("{folder}/build.gradle.kts")).expect("Kotlin's build");
        let (package, file) =
            KOTLINS_BACK.strip_prefix("composeResources/").and_then(|p| p.split_once('/')).expect("a package");
        assert!(build.contains(&format!("packageOfResClass = \"{package}\"")), "{package}");
        let theirs = fs::read(format!("{folder}/src/commonMain/composeResources/{file}")).expect("Kotlin's file");
        let same = served(KOTLINS_BACK).is_some_and(|ours| *ours == theirs);
        assert!(same, "another picture");
        assert!(served("composeResources/another.png").is_none());
    }
}
