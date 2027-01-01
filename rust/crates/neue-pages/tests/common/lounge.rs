//! A door nobody but a test comes to, and a friend at it, by what they are told and what they say.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

use neue_core::duel::lounge::lounge_wire::{self, Create, DeckSave, Enter, Hi, LoungeWire, Table as TableWire};
use neue_core::duel::net::duel_wire::{Update, Wire};
use neue_pages::lounge::center::{self, Center, Ended, House, Line, Opened, PASSCODE, Ways};
use neue_pages::lounge::client::Client;
use neue_pages::shell::App;
use neue_store::secrets::Secrets;

#[derive(Default)]
pub struct Seen {
    pub house: Option<Arc<House>>,
    pub opened: Vec<(u16, bool)>,
    pub tunnel: Option<(Line, Ended)>,
    pub wants: usize,
    pub releases: usize,
    pub knocks: usize,
    /// How often the door was asked to answer on the network too, and whether another program answers there.
    pub networks: usize,
    pub taken: bool,
    /// How often the computer was looked over.
    pub looks: usize,
    /// The computer the studio drew its pictures on, which has no `cloudflared`.
    pub studio: bool,
}

/// A door nobody but this test comes to.
#[derive(Clone, Default)]
pub struct Door(pub Arc<Mutex<Seen>>);

struct Holds(Arc<Mutex<Seen>>);

impl center::Holds for Holds {
    fn network(&self) -> Result<(), String> {
        let mut seen = self.0.lock().unwrap();
        seen.networks += 1;
        if seen.taken { Err("it is in use".into()) } else { Ok(()) }
    }
}

impl Drop for Holds {
    fn drop(&mut self) {
        self.0.lock().unwrap().house = None;
    }
}

fn chance() -> u64 {
    static ASKED: AtomicU64 = AtomicU64::new(7);
    ASKED.fetch_add(0x9e37_79b9_7f4a_7c15, Ordering::SeqCst).rotate_left(17).wrapping_mul(0x2545_f491_4f6c_dd1d)
}

#[allow(clippy::unnecessary_wraps)] // As an address is asked.
fn answers(url: &str) -> Result<(u16, String), String> {
    let nonce = url.split_once("?n=").unwrap().1;
    Ok((200, neue_core::duel::lounge::lounge_probe::answer(nonce, "this-door")))
}

impl Ways for Door {
    fn open(&self, house: Arc<House>, port: u16, lan: bool) -> Result<Opened, String> {
        let mut seen = self.0.lock().unwrap();
        if port == 1024 {
            return Err("it is in use".into());
        }
        seen.house = Some(house);
        seen.opened.push((port, lan));
        Ok(Opened { holds: Box::new(Holds(Arc::clone(&self.0))), id: "this-door".into() })
    }
    fn tunnel(&self, line: Line, ended: Ended) -> Result<(), String> {
        let mut seen = self.0.lock().unwrap();
        seen.wants += 1;
        seen.tunnel = Some((line, ended));
        Ok(())
    }
    fn release(&self) {
        self.0.lock().unwrap().releases += 1;
    }
    fn installed(&self) -> bool {
        let mut seen = self.0.lock().unwrap();
        seen.looks += 1;
        !seen.studio
    }
    fn lan(&self) -> Option<String> {
        let mut seen = self.0.lock().unwrap();
        seen.looks += 1;
        Some(if seen.studio { "192.0.2.2" } else { "192.168.0.7" }.into())
    }
    fn knock(&self) -> fn(&str) -> Result<(u16, String), String> {
        self.0.lock().unwrap().knocks += 1;
        answers
    }
    fn chance(&self) -> fn() -> u64 {
        chance
    }
}

/// The studio's app (`--lounge`): with ways to a door, the Lounge's dialog open, and with `open` the Lounge, a room in it.
pub fn studio(app: &mut App, how: Option<&str>) {
    let secrets = Secrets::new(app.folder.clone().expect("a folder"), None);
    if how == Some("open") {
        secrets.put(PASSCODE, "a hash").expect("kept");
        app.update_settings(|s| {
            s.lounge.address = "https://duel.example.com".into();
            s.lounge.tunnel = false;
        });
    }
    let seen = Seen { studio: true, ..Seen::default() };
    center::opened_by(app, Box::new(Door(Arc::new(Mutex::new(seen)))), secrets);
    if how == Some("open") {
        app.with(|center: &mut Center, app| center.open(app));
        app.with(|client: &mut Client, _| {
            client.ask(LoungeWire::Create(Create { name: "Locals".into() }));
            client.ask(LoungeWire::Enter(Enter { room: None }));
        });
    }
}

impl Door {
    pub fn house(&self) -> Arc<House> {
        self.0.lock().unwrap().house.clone().expect("the door is open")
    }
}

/// A friend's browser, by what it is told.
pub struct Friend {
    pub id: u64,
    pub house: Arc<House>,
    pub heard: Receiver<Option<String>>,
}

impl Friend {
    pub fn at(door: &Door, id: u64, nick: &str) -> Self {
        let (tells, heard) = channel();
        let house = door.house();
        house.opened(id, Box::new(move |text| drop(tells.send(text))));
        let friend = Friend { id, house, heard };
        friend.says(&LoungeWire::Hi(Hi { nick: nick.into(), token: None, proto: lounge_wire::PROTO }));
        friend
    }

    pub fn says(&self, wire: &LoungeWire) {
        self.house.heard(self.id, &lounge_wire::encode(wire).unwrap());
    }

    /// Everything told since, and whether it was let go of.
    pub fn told(&self) -> (Vec<LoungeWire>, bool) {
        let mut gone = false;
        let mut all = Vec::new();
        for text in self.heard.try_iter() {
            match text {
                Some(text) => all.push(lounge_wire::decode(&text).unwrap()),
                None => gone = true,
            }
        }
        (all, gone)
    }

    pub fn update(&self) -> Update {
        let table = |w| if let LoungeWire::Table(TableWire { wire: Wire::Update(u) }) = w { Some(u) } else { None };
        self.told().0.into_iter().filter_map(table).next_back().expect("the table was sent")
    }

    pub fn deck(&self, main: &[i32]) -> String {
        let text = format!("#main\n{}\n", main.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"));
        self.says(&LoungeWire::DeckSave(DeckSave { id: None, name: "Theirs".into(), text, library: None, from: None }));
        String::new()
    }
}
