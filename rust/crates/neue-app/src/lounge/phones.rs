//! A paired phone that comes from outside, through the Lounge's door to the desk's own, as the app joins the two.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

use neue_core::ai::remote::remote_messages::{self, RemoteMessage};
use neue_core::ai::remote::remote_pairing;
use neue_core::duel::lounge::lounge_auth;
use neue_net::identity::{self, Identity, Signs};
use neue_net::phone_link::{self, PhoneLink};
use neue_pages::library::now;
use neue_pages::lounge::center::{self, Center, PASSCODE};
use neue_pages::remote::{Desk as _, desk_by};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

use super::Desk;
use super::browser::app;
use crate::remote::Door;

#[test]
fn a_paired_phone_comes_through_the_lounges_door_while_the_person_lets_it() {
    let folder = DataRoot::scratch().expect("a folder");
    let root = folder.root().clone();
    let mut host = app(&root);
    let secrets = Secrets::new(root.clone(), None);
    secrets.put(PASSCODE, &lounge_auth::hash("made-up-night", &[7; 16], 1_000)).expect("a passcode");
    host.app.update_settings(|settings| {
        settings.ai.enabled = true;
        settings.lounge.lan = false;
    });
    let here = || vec![("Made-up".to_string(), IpAddr::V4(Ipv4Addr::LOCALHOST))];
    let phones = Arc::new(Door::alone(root.clone(), secrets.clone(), here));
    desk_by(&mut host.app, phones.clone());
    center::opened_by(
        &mut host.app,
        Box::new(Desk::new(root.clone(), super::tunnel(root, secrets.clone()), phones.clone())),
        secrets,
    );
    // The first port that nobody else on this computer has.
    let port = (47_400..47_420).find(|port| {
        host.app.update_settings(|settings| settings.lounge.port = *port);
        host.app.with(|center: &mut Center, app| center.open(app));
        center::is_open(&host.app)
    });
    let port = port.unwrap_or_default();
    assert!(center::is_open(&host.app), "{:?}", host.app.held::<Center>().and_then(|c| c.problem.clone()));

    // Paired at home, as every phone is.
    phones.open().expect("open");
    let code = remote_pairing::read(&phones.pairing_code().expect("a code")).expect("it reads");
    let who = Arc::new(Identity::make("made up", now()).expect("made"));
    let print = identity::fingerprint(who.certificate());
    let tls = Arc::new(identity::phone_end(who.clone(), &code.desk_fingerprint).expect("an end"));
    phone_link::pair(&code, &tls, "A made-up phone", &print, &who.public().expect("a key")).expect("paired");

    let url = format!("ws://127.0.0.1:{port}/remote");
    let comes = || {
        let (to, feeds) = channel();
        let link = PhoneLink::open_through_door(&url, &tls, Box::new(move |feed| drop(to.send(feed))))?;
        feeds.recv_timeout(Duration::from_secs(10)).map_err(|_| "no feed".to_string()).map(|_| link)
    };
    assert!(comes().is_err(), "the person did not let phones through");
    phones.set_through_door(true).expect("kept");
    let mut link = comes().expect("carried to the desk");
    let stop: RemoteMessage = remote_messages::decode(r#"{"type":"stop","conversation":"s1"}"#).expect("a message");
    let mut never = |_: &[u8]| Err("not asked".to_string());
    assert_eq!(link.send(&stop, now(), &mut never).expect("answered").ok.as_deref(), Some("Stopping."));

    // Ai turned off shuts the desk's own door, so whoever was on it is gone and nobody comes that way.
    host.app.update_settings(|settings| settings.ai.enabled = false);
    assert!(link.send(&stop, now(), &mut never).is_err() && comes().is_err());
    assert_eq!(phones.end(), None);
    assert!(center::is_open(&host.app), "the Lounge itself stays as it was");
    center::shut(&mut host.app);
}
