//! What the `sync-*` lanes cannot ask (R7.10a): what never leaves a device, and a sign-in by an app that has a secret,
//! which Kotlin's own registration is not one of.

use std::cell::RefCell;

use neue_core::json::Element;
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::stored::generated::NeuePreferences;
use neue_core::sync::cloud_sign_in::{self, CloudClient, DRIVE};
use neue_core::sync::http::{Answer, Http, Request, Unreached};
use neue_core::sync::sync::{self, LocalItem, SyncState};
use neue_core::sync::synced_prefs::{self, AI_DEVICE, AI_SYNCED, DEVICE, SYNCED};

const WHOLE: Config = Config { encode_defaults: true, ignore_unknown_keys: true, ..Config::DEFAULT };

fn settings(text: &str) -> NeuePreferences {
    kotlinx::decode(text, &WHOLE).expect("settings")
}

/// Every key of `e`, at any depth.
fn keys(e: &Element, out: &mut Vec<String>) {
    match e {
        Element::Object(o) => {
            for (k, v) in o.entries() {
                out.push(k.to_string());
                keys(v, out);
            }
        }
        Element::Array(items) => items.iter().for_each(|i| keys(i, out)),
        _ => {}
    }
}

#[test]
fn every_setting_is_sorted_as_shared_or_as_this_devices() {
    let whole = settings("{}").write(&WHOLE).expect("written");
    let sorted = |of: &[&str], shared: &[&str], own: &[&str]| {
        for k in of {
            assert!(shared.contains(k) != own.contains(k), "{k} is in both lists or in neither");
        }
        for k in shared.iter().chain(own) {
            assert!(of.contains(k), "{k} is sorted, and no setting is called that");
        }
    };
    let all = whole.as_object().expect("an object");
    sorted(&all.keys().collect::<Vec<_>>(), SYNCED, DEVICE);
    let ai = all.get("ai").and_then(Element::as_object).expect("Ai's settings");
    sorted(&ai.keys().collect::<Vec<_>>(), AI_SYNCED, AI_DEVICE);
}

#[test]
fn no_address_key_or_connection_is_in_what_is_sent() {
    let mine = settings(
        r#"{"theme":"INK","ai":{"name":"Fox","active":"c-mark","connections":[{"id":"c-mark","provider":"other","label":"label-mark","baseUrl":"http://192.0.2.1/mark"}]},
            "sync":{"service":"webdav","url":"https://mark.example/","user":"user-mark","folder":"folder-mark"}}"#,
    );
    let whole = kotlinx::encode(&mine, &WHOLE).expect("written");
    assert!(whole.contains("c-mark") && whole.contains("label-mark"), "the settings hold what is looked for");
    let sent = synced_prefs::extract(&mine).expect("written");
    assert!(sent.contains("Fox") && sent.contains("INK"), "{sent}");
    assert!(!sent.contains("mark"), "{sent}");
    let mut held = Vec::new();
    keys(&neue_core::json::parse_strict(&sent).expect("JSON"), &mut held);
    for own in DEVICE.iter().chain(AI_DEVICE).filter(|k| !SYNCED.contains(k) && !AI_SYNCED.contains(k)) {
        assert!(!held.iter().any(|k| k == own), "{own} is sent");
    }
    let secret = |k: &&String| {
        ["password", "secret", "token", "apikey", "credential"].iter().any(|w| k.to_lowercase().contains(w))
    };
    assert_eq!(held.iter().find(secret), None);
}

/// Answers every request with one text, and keeps what was asked.
struct Says(&'static str, RefCell<Vec<Request>>);

impl Http for Says {
    fn send(&self, request: &Request) -> Result<Answer, Unreached> {
        self.1.borrow_mut().push(request.clone());
        Ok(Answer { status: 200, body: self.0.into() })
    }
}

#[test]
fn an_apps_secret_is_sent_where_it_has_one_and_nowhere_where_it_has_none() {
    assert!(!CloudClient::default().ready() && !CloudClient { id: " ", secret: "s" }.ready());
    assert!(CloudClient { id: "an-app", secret: "" }.ready());
    let body = |client: &CloudClient| {
        let http = Says(r#"{"access_token":"a","refresh_token":"r"}"#, RefCell::default());
        let t = cloud_sign_in::exchange(&http, &DRIVE, client, "4/x", "v", 1_000).expect("tokens");
        assert_eq!((t.refresh.as_str(), t.access.as_str(), t.expires_at), ("r", "a", 1_000 + 3_540_000));
        let asked = http.1.borrow();
        assert_eq!(asked.len(), 1);
        String::from_utf8(asked[0].body.clone()).expect("a form")
    };
    let rest =
        "grant_type=authorization_code&code=4%2Fx&redirect_uri=http%3A%2F%2Flocalhost%3A53682%2F&code_verifier=v";
    assert_eq!(body(&CloudClient { id: "an-app", secret: "" }), format!("client_id=an-app&{rest}"));
    assert_eq!(body(&CloudClient { id: "an-app", secret: " " }), format!("client_id=an-app&{rest}"));
    assert_eq!(
        body(&CloudClient { id: "an-app", secret: "s&1" }),
        format!("client_id=an-app&client_secret=s%261&{rest}")
    );
}

#[test]
fn the_challenge_is_the_one_rfc_7636_works_out() {
    assert_eq!(
        cloud_sign_in::challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn a_file_in_hand_is_named_by_its_content() {
    let item = LocalItem::of(b"abc".to_vec(), 3);
    assert_eq!(item.hash, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!((item.at, (item.bytes)().expect("its bytes")), (3, b"abc".to_vec()));
}

#[test]
fn a_device_that_never_met_a_store_remembers_nothing() {
    let new = SyncState::new("desk");
    assert_eq!((new.device.as_str(), new.items.0.len(), new.last_sync), ("desk", 0, 0));
    let read: SyncState = sync::decode(r#"{"device":"desk"}"#).expect("a state");
    assert_eq!(read, new);
}
