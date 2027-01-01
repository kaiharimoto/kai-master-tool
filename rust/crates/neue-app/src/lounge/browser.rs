//! The Lounge served to a real browser, as `LoungeBrowserHarness` serves Kotlin's: this app over a made-up library, its Lounge
//! open on `LOUNGE_PORT` (47391) with the passcode `made-up-night`, kai in a room and ready, throwing once the browser has and
//! giving it the first turn (or only looking on, with `LOUNGE_SITS=0`), for `LOUNGE_HOLD_MS`. `tools/lounge/walk-rust.sh` runs it, with the page put inside at build.
//!
//! With `LOUNGE_DIR` the app's folder is that one and stays, so that another run goes on from it, this app's or Kotlin's; and once
//! there is a file at `LOUNGE_STOP` kai closes the Lounge, as leaving the app does.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use neue_core::duel::action::{DuelAction, GoFirst, OpeningRoll};
use neue_core::duel::lounge::lounge_auth;
use neue_core::duel::lounge::lounge_wire::{Create, DeckSave, LoungeWire, Ready, Sit};
use neue_host::Host;
use neue_host::builder::{Source, load};
use neue_host::kept::kept_as;
use neue_kit::fonts::Fonts;
use neue_pages::lounge::center::{self, Center, PASSCODE};
use neue_pages::lounge::client::Client;
use neue_pages::pages::duel::duels::Duels;
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

use super::{Desk, PAGE};

fn told(name: &str, otherwise: u64) -> u64 {
    env::var(name).ok().and_then(|said| said.parse().ok()).unwrap_or(otherwise)
}

/// kai's app over a folder of its own, its cards' pictures there already, so nobody else is asked for one.
pub(super) fn app(root: &DataRoot) -> Host {
    let scene = format!("{}/../../../fixtures/ui/builder", env!("CARGO_MANIFEST_DIR"));
    for file in fs::read_dir(format!("{scene}/art")).expect("the pictures") {
        let file = file.expect("a picture").path();
        let id = file.file_stem().and_then(|name| name.to_str()).expect("a passcode");
        let url = format!("https://images.ygoprodeck.com/images/cards_small/{id}.jpg");
        let (folder, kept) = kept_as(&url).expect("a place");
        let bytes = fs::read(&file).expect("its bytes");
        root.create_dir(&folder).and_then(|()| root.write(&kept, &bytes)).expect("kept");
    }
    let mut loaded = load(&Source::Scene(scene)).expect("the scene");
    loaded.app.folder = Some(root.clone());
    let mut host =
        Host::new(Fonts::new().expect("the fonts"), loaded, None, Box::new(|said| println!("[lounge] {said}")));
    host.set_window(1280, 800, 1.0);
    host
}

fn asks(host: &mut Host, wire: LoungeWire) {
    host.app.with(|client: &mut Client, _| client.ask(wire));
}

#[test]
#[ignore = "opens a door for a browser: tools/lounge/walk-rust.sh"]
fn serve_for_a_browser() {
    assert!(PAGE.contains_key("index.html"), "build with NEUE_LOUNGE_PAGE naming the page's folder");
    let dir = tempfile::tempdir().expect("a folder");
    let kept = env::var_os("LOUNGE_DIR").map(PathBuf::from);
    let root = DataRoot::open_at(&kept.unwrap_or_else(|| dir.path().join("data"))).expect("a data folder");
    let mut host = app(&root);
    let secrets = Secrets::new(root.clone(), None);
    let hash = lounge_auth::hash("made-up-night", &[7; 16], 1_000);
    secrets.put(PASSCODE, &hash).expect("a passcode");
    let port = told("LOUNGE_PORT", 47391) as i32;
    host.app.update_settings(|settings| {
        settings.lounge.port = port;
        settings.lounge.lan = false;
    });
    let phones = Arc::new(crate::remote::Door::alone(root.clone(), secrets.clone(), Vec::new));
    center::opened_by(
        &mut host.app,
        Box::new(Desk::new(root.clone(), super::tunnel(root, secrets.clone()), phones)),
        secrets,
    );
    host.app.with(|center: &mut Center, app| center.open(app));
    assert!(center::is_open(&host.app), "{:?}", host.app.held::<Center>().and_then(|c| c.problem.clone()));
    println!("[lounge] open at http://127.0.0.1:{port}");
    let some: Vec<i32> =
        host.app.builder.cards.cards().iter().filter(|c| c.type_name == "Effect Monster").map(|c| c.id.0).collect();
    let main: Vec<String> = (0..40).map(|i| some[i % some.len()].to_string()).collect();
    // Every card that a Main Deck may hold, for the browsers' own decks.
    let pool = host.app.builder.cards.cards();
    let all: Vec<String> = pool.iter().filter(|c| !c.is_extra_deck()).map(|c| c.id.0.to_string()).collect();
    println!("[lounge] cards {}", all.join(" "));
    println!("[lounge] deck {}", main.join(" "));
    let text = format!("#main\n{}\n#extra\n!side\n", main.join("\n"));
    asks(&mut host, LoungeWire::Create(Create { name: "Locals".into() }));
    let until = Instant::now() + Duration::from_millis(told("LOUNGE_HOLD_MS", 600_000));
    let (mut sat, mut ready, mut threw, mut lines) = (told("LOUNGE_SITS", 1) == 0, false, None, 0);
    let plays = !sat;
    let mut online: HashMap<String, bool> = HashMap::new();
    let stop = env::var_os("LOUNGE_STOP").map(PathBuf::from);
    while Instant::now() < until {
        if stop.as_ref().is_some_and(|stop| stop.exists()) {
            center::shut(&mut host.app);
            println!("[lounge] shut");
            return;
        }
        host.tick();
        host.dispatch(neue_pages::desk::Input::Tick);
        thread::sleep(Duration::from_millis(15));
        let Some(client) = host.app.held::<Client>() else { continue };
        let (sits, decks, members) = (client.room().cloned(), client.decks.clone(), client.lounge.members.clone());
        let Some(locals) = sits else { continue };
        if !sat {
            sat = true;
            asks(&mut host, LoungeWire::Sit(Sit { seat: 0, room: None }));
            let name = "The host's deck".to_string();
            asks(
                &mut host,
                LoungeWire::DeckSave(DeckSave { id: None, name, text: text.clone(), library: None, from: None }),
            );
            continue;
        }
        if let Some(deck) = decks.first().filter(|_| !ready) {
            ready = true;
            asks(&mut host, LoungeWire::Ready(Ready { deck: deck.id.clone() }));
        }
        for m in members {
            let was = online.insert(m.id.clone(), m.online);
            if was != Some(m.online) {
                println!("[lounge] {} is {}", m.nick, if m.online { "here" } else { "away" });
            }
            if was == Some(false) && m.online && locals.seats.iter().any(|seat| seat.member.as_ref() == Some(&m.id)) {
                println!("[lounge] {} came back to their seat", m.nick);
            }
        }
        for line in said(&host).into_iter().skip(lines) {
            lines += 1;
            println!("[lounge] said in the room: {line}");
        }
        let opening = host.app.held::<Duels>().and_then(Duels::state).and_then(|state| state.opening.clone());
        let Some(opening) = opening.filter(|opening| opening.first.is_none()) else { continue };
        if !plays {
            continue;
        }
        let act = |host: &mut Host, action| host.app.with(|duels: &mut Duels, app| duels.do_one(app, action));
        if opening.winner == Some(0) {
            act(&mut host, DuelAction::GoFirst(GoFirst { seat: 0, first: false }));
        } else if opening.winner.is_none() && !opening.dice[1].is_empty() && threw.as_ref() != Some(&opening.dice[1]) {
            println!("[lounge] the browser threw {:?}", opening.dice[1]);
            threw = Some(opening.dice[1].clone());
            act(&mut host, DuelAction::OpeningRoll(OpeningRoll { seat: 0, values: vec![], toss: None }));
        }
    }
}

/// What is said in kai's room, as lines.
fn said(host: &Host) -> Vec<String> {
    let client = host.app.held::<Client>();
    client
        .map(|client| client.said.iter().map(|line| format!("{}: {}", line.nick, line.text)).collect())
        .unwrap_or_default()
}
