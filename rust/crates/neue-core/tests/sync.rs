//! What the `sync-*` lanes cannot ask (R7.10a): what never leaves a device, and a sign-in by an app that has a secret,
//! which Kotlin's own registration is not one of.

use std::cell::RefCell;

use neue_core::ai::playbook::playbook::{self, Kind, Play, Playbook, Source};
use neue_core::ai::playbook::playbook_ids;
use neue_core::json::Element;
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::stored::generated::NeuePreferences;
use neue_core::sync::cloud_sign_in::{self, CloudClient, DRIVE};
use neue_core::sync::cloud_stores::GoogleDriveStore;
use neue_core::sync::http::{Answer, Http, Request, Unreached};
use neue_core::sync::sync::{self, LocalItem, SyncError, SyncState, SyncStore};
use neue_core::sync::sync_merges;
use neue_core::sync::synced_prefs::{self, AI_DEVICE, AI_SYNCED, DEVICE, SYNCED};
use neue_core::sync::web_dav_store::WebDavStore;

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
        Ok(Answer { status: 200, body: self.0.into(), retry_after: None, on: None })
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

/// B1168: a network that puts its own page in the way is said in words, and never a parser's.
#[test]
fn a_page_in_drives_place_is_said_in_words() {
    let token = |_: Option<&str>| Ok("token".to_string());
    for page in ["<html>Sign in to our network</html>", "", "[]"] {
        let http = Says(page, RefCell::default());
        let why = GoogleDriveStore::new(&http, &token, "").list("devices").expect_err("no list");
        let words =
            "Google Drive answered with a page instead of your files: a network's sign-in page may be in the way.";
        assert_eq!(why, SyncError::Said(words.into()));
    }
}

/// `aServerThatSendsOnToPlainHttpIsNotFollowed` (B1537): said for what it is, and only of an address on the internet.
#[test]
fn a_server_that_sends_on_to_a_plain_address_is_said_to() {
    struct Sends(&'static str);
    impl Http for Sends {
        fn send(&self, _: &Request) -> Result<Answer, Unreached> {
            Ok(Answer { status: 301, body: Vec::new(), retry_after: None, on: Some(self.0.into()) })
        }
    }
    let said = |to: &'static str| {
        let http = Sends(to);
        let store = WebDavStore::new(&http, "https://cloud.example/dav", "rowan", "word", "WebDAV");
        let said = [
            store.list("devices").map(drop),
            store.read("blobs/a").map(drop),
            store.write("blobs/a", &[1]),
            store.delete("blobs/a"),
            store.test(),
        ];
        said.map(|said| said.expect_err("not done").to_string())
    };
    for to in ["http://cloud.example/dav/", " HTTP://other.example/x "] {
        assert!(said(to).iter().all(|why| why.contains("not encrypted")), "{to}: {:?}", said(to));
    }
    for to in ["https://cloud.example/dav/", "/dav/", "http://192.168.1.20/dav/"] {
        assert!(said(to).iter().all(|why| why.ends_with("(301).")), "{to}: {:?}", said(to));
    }
}

/// B1230: 207 said of what is no whole list was an empty folder too, and the other device's news was missed by a sync that went well.
#[test]
fn a_list_that_is_not_whole_is_no_empty_folder() {
    struct Lists(String);
    impl Http for Lists {
        fn send(&self, _: &Request) -> Result<Answer, Unreached> {
            Ok(Answer { status: 207, body: self.0.clone().into_bytes(), retry_after: None, on: None })
        }
    }
    let list = |said: &str| {
        WebDavStore::new(&Lists(said.into()), "https://cloud.example/dav", "kai", "word", "WebDAV").list("devices")
    };
    let own = "/dav/NeueMasterTool/devices/";
    let of = |at: &str, more: &str| format!("<d:response><d:href>{at}</d:href>{more}</d:response>");
    let all = |inside: &str| format!(r#"<d:multistatus xmlns:d="DAV:">{inside}</d:multistatus>"#);
    let whole = all(&[of(own, ""), of(&format!("{own}a.json"), ""), of(&format!("{own}b.json"), "")].concat());
    assert_eq!(list(&whole), Ok(vec!["a.json".to_string(), "b.json".to_string()]));
    let cut: Vec<usize> = (0..whole.len()).filter(|n| list(&whole[..*n]).is_ok()).collect();
    assert!(cut.is_empty(), "cut off after so many characters it is taken for a list: {cut:?}");
    assert!(list("<html>multistatus</html>").is_err());
    let itself = |status: &str| list(&all(&of(own, status)));
    for (code, words) in [(403, "permissions"), (507, "out of space"), (503, "will try again"), (500, "(500)")] {
        let why = itself(&format!("<d:status>HTTP/1.1 {code} No</d:status>")).expect_err("no list").to_string();
        assert!(why.contains(words), "{why}");
    }
    let none =
        "<d:propstat><d:prop><d:getcontentlength/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>";
    assert_eq!((itself(none), itself("<d:status>HTTP/1.1 404 Not Found</d:status>")), (Ok(vec![]), Ok(vec![])));
    assert_eq!(list(r#"<multistatus xmlns="DAV:"/>"#), Ok(vec![]));
    let named = format!(
        r#"<D:multistatus xmlns:D="DAV:"><D:response><D:href xmlns:D="DAV:">{own}a.json</D:href></D:response></D:multistatus>"#
    );
    assert_eq!(list(&named), Ok(vec!["a.json".to_string()]));
    // B1290: what is said of a file is found by its place, wherever a letter past ASCII stands before it.
    let called = |name: &str| {
        let size =
            |n: i32| format!("<d:displayname>{name}</d:displayname><d:getcontentlength>{n}</d:getcontentlength>");
        let lists = Lists(all(&[
            of(own, &size(0)),
            of(&format!("{own}a.json"), &size(12)),
            of(&format!("{own}b.json"), &size(345)),
        ]
        .concat()));
        let store = WebDavStore::new(&lists, "https://cloud.example/dav", "kai", "word", "WebDAV");
        store.list("devices").expect("a list");
        store.lengths("devices").expect("their lengths")
    };
    for name in ["plain", "é", &"Gerät".repeat(9), &"端末の一覧".repeat(6), &"\u{1f600}".repeat(20)] {
        let long = called(name);
        assert_eq!((long.get("a.json"), long.get("b.json")), (Some(&12), Some(&345)), "{name}");
    }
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

fn learned(id: &str, title: &str, at: i64, body: &str) -> Play {
    let sources = vec![Source { ref_: "ch. 1".into(), note: String::new() }];
    Play { body: body.into(), updated_at: at, sources, ..Play::new(id, Kind::Principle, title) }
}

fn book(entries: &[Play]) -> Playbook {
    let next = 1 + i32::try_from(entries.len()).expect("few");
    Playbook { entries: entries.to_vec(), next, ..Playbook::new("deck") }
}

fn merged(base: &Playbook, mine: &Playbook, theirs: &Playbook) -> Playbook {
    let text = |b| playbook::write(b).expect("written");
    let out = sync_merges::playbook(Some(&text(base)), &text(mine), &text(theirs)).expect("merged");
    playbook::read(Some(&out), "deck").expect("a playbook")
}

fn titles(b: &Playbook) -> Vec<String> {
    let mut out: Vec<String> = b.entries.iter().map(|e| e.title.clone()).collect();
    out.sort_unstable();
    out
}

/// `oneTakenOutBeforeItMetTheOtherTakesNothingWithIt`: one device took out its own entry, or merged it away, before it met the
/// other's of the same id.
#[test]
fn an_entry_taken_out_takes_no_other_of_its_id_with_it() {
    let old = learned("principle-1", "Old", 1, "b");
    let (a, c) = (learned("principle-2", "Lantern first", 5, "b"), learned("principle-2", "Compass first", 6, "b"));
    let had = book(&[old.clone(), a]);
    let there = merged(&book(std::slice::from_ref(&old)), &had, &book(&[old.clone(), c.clone()]));
    assert_eq!(titles(&there), ["Compass first", "Lantern first", "Old"]);
    let gone = book(std::slice::from_ref(&old));
    let mut slept = gone.clone();
    slept.forwards.0.push(("principle-2".into(), "principle-1".into()));
    for mine in [&gone, &slept] {
        for out in [merged(&had, mine, &there), merged(&had, &there, mine)] {
            assert_eq!(titles(&out), ["Compass first", "Old"]);
            assert!(out.entries.contains(&old) && out.entries.contains(&c), "{out:?}");
        }
    }
}

/// `oneMergedAwayBeforeItEverSyncedForwardsNoOther`: Sleep merged away what no other device ever had.
#[test]
fn an_entry_merged_away_before_it_synced_forwards_no_other() {
    let (old, c) = (learned("principle-1", "Old", 1, "b"), learned("principle-2", "Compass first", 6, "b"));
    let base = book(std::slice::from_ref(&old));
    let mut slept = base.clone();
    slept.forwards.0.push(("principle-2".into(), "principle-1".into()));
    let there = book(&[old, c]);
    for out in [merged(&base, &slept, &there), merged(&base, &there, &slept)] {
        assert_eq!(titles(&out), ["Compass first", "Old"]);
        assert_eq!(out.forward("principle-2"), "principle-1");
    }
}

/// `threeDevicesLoseNothingAndBringNothingBack`: whatever three devices add, change and take away in whatever order, nothing is
/// lost that nobody took away, nothing comes back but what another had changed since, and all agree.
#[test]
fn three_devices_lose_nothing_and_bring_nothing_back() {
    for seed in 1..=400_u64 {
        let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut roll = |most: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            usize::try_from(state >> 33).expect("small") % most
        };
        let start = book(&[learned("principle-1", "Old", 1, "b")]);
        let mut books = [start.clone(), start.clone(), start.clone()];
        let (mut bases, mut cloud, mut met) = (books.clone(), start, [false; 3]);
        let (mut made, mut taken, mut changed) = (vec!["Old".to_string()], Vec::new(), Vec::new());
        for step in 0..24 {
            // The last six let every device hear of everything, twice.
            let (d, does) = if step < 18 { (roll(3), roll(5)) } else { (step % 3, 0) };
            let now = i64::try_from(step).expect("small") + 2;
            if does == 0 {
                cloud = merged(&bases[d], &books[d], &cloud);
                (books[d], bases[d], met[d]) = (cloud.clone(), cloud.clone(), true);
                continue;
            }
            let own = &mut books[d];
            if does == 1 || own.entries.is_empty() {
                let mut new = learned(&format!("principle-{}", own.next), &format!("Made {}", made.len()), now, "b");
                if met[d] {
                    new.id = playbook_ids::of(&new, own.next);
                }
                made.push(new.title.clone());
                own.entries.push(new);
                own.next += 1;
                continue;
            }
            let at = roll(own.entries.len());
            if does == 4 {
                taken.push(own.entries.remove(at).title);
            } else {
                let e = &mut own.entries[at];
                (e.body, e.updated_at) = (format!("words {now}"), now);
                changed.push(e.title.clone());
            }
        }
        made.retain(|title| !taken.contains(title));
        made.sort_unstable();
        for own in &books {
            let mut there = titles(own);
            there.retain(|title| !taken.contains(title) || !changed.contains(title));
            assert_eq!(there, made, "seed {seed}");
            assert!(own.entries.iter().all(|e| books[0].entries.contains(e)), "seed {seed}");
            assert_eq!(own.entries.len(), books[0].entries.len(), "seed {seed}");
        }
    }
}
