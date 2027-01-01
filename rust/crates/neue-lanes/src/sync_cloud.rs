//! `sync-cloud`, in the shapes `ParitySyncCloud.kt` wrote Kotlin's answers: the answers of a service handed over beforehand,
//! and every request made for them.

use std::cell::RefCell;

use neue_core::kotlinx::{self, Config};
use neue_core::sync::cloud_sign_in::{self as sign_in, CloudClient, CloudTokens, DRIVE};
use neue_core::sync::cloud_stores::{self, GoogleDriveStore};
use neue_core::sync::http::{Answer, Http, Request, Unreached};
use neue_core::sync::sync::{SyncError, SyncStore};
use neue_core::sync::web_dav_store::{self, WebDavStore};
use neue_parity::{from_hex, to_hex};
use serde_json::{Map, Value, json};

use crate::learn::{asked, field, int_of, items, list, maybe, text, texts, texts_of};
use crate::sync_engine::outcome;

fn bytes(text: &str) -> Vec<u8> {
    text.strip_prefix("hex:")
        .map_or_else(|| text.as_bytes().to_vec(), |digits| from_hex(digits).expect("the case's own digits"))
}

fn shown(bytes: &[u8]) -> String {
    std::str::from_utf8(bytes).map_or_else(|_| format!("hex:{}", to_hex(bytes)), str::to_string)
}

/// The next of the answers for each request; past the last, nothing comes back.
struct Scripted {
    answers: Vec<Option<Answer>>,
    asked: RefCell<Vec<Value>>,
}

impl Http for Scripted {
    fn send(&self, r: &Request) -> Result<Answer, Unreached> {
        let headers: Map<String, Value> = r.headers.iter().map(|(k, v)| ((*k).to_string(), json!(v))).collect();
        let mut asked = self.asked.borrow_mut();
        asked.push(json!([r.method, r.url, headers, r.content_type, shown(&r.body)]));
        self.answers.get(asked.len() - 1).cloned().flatten().ok_or(Unreached)
    }
}

fn http(input: &Value, of: impl FnOnce(&Scripted) -> Result<Value, SyncError>) -> Value {
    let answer = |a: &Value| {
        let status = i32::try_from(a[0].as_i64()?).expect("a status");
        Some(Answer { status, body: bytes(a[1].as_str().expect("a body")), retry_after: None, on: None })
    };
    let http = Scripted { answers: list(input, "answers").iter().map(answer).collect(), asked: RefCell::default() };
    let end = outcome(of(&http));
    json!({ "end": end, "asked": http.asked.into_inner() })
}

fn tokens(t: &CloudTokens) -> Value {
    json!(kotlinx::encode(t, &Config::DEFAULT).expect("tokens are written"))
}

fn now(input: &Value) -> i64 {
    field(input, "now").as_i64().expect("a time")
}

fn each(input: &Value, store: &dyn SyncStore, more: &dyn Fn(&str) -> Result<Value, SyncError>) -> Value {
    let call = |c: &Value| {
        let c = texts_of(c);
        outcome(match c[0].as_str() {
            "label" => Ok(json!(store.label())),
            "list" => store.list(&c[1]).map(|v| json!(v)),
            "stamps" => store.stamps(&c[1]).map(|v| json!(v)),
            "lengths" => Ok(json!(store.lengths(&c[1]))),
            "read" => store.read(&c[1]).map(|v| json!(v.map(|b| shown(&b)))),
            "write" => store.write(&c[1], &bytes(&c[2])).map(|()| Value::Null),
            "delete" => store.delete(&c[1]).map(|()| Value::Null),
            other => more(other),
        })
    };
    Value::Array(items(field(input, "calls")).iter().map(call).collect())
}

/// Every text of a value changed.
fn each_text(v: &Value, change: &dyn Fn(&str) -> String) -> Value {
    match v {
        Value::String(s) => json!(change(s)),
        Value::Array(a) => Value::Array(a.iter().map(|x| each_text(x, change)).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), each_text(x, change))).collect()),
        other => other.clone(),
    }
}

/// Names the fixtures write with a `~`, since whole each reads as a real folder of a computer: Google's for the app's
/// hidden folder, the app's own, and a preset's.
const NAMES: [(&str, &str); 4] =
    [("appdata", "app~data"), ("appData", "app~Data"), ("NeueMasterTool", "Neue~MasterTool"), ("/home/", "/home~/")];

/// `sync-cloud`.
pub fn sync_cloud(input: &Value) -> Value {
    let whole = each_text(input, &|t| NAMES.iter().fold(t.to_string(), |t, (name, held)| t.replace(held, name)));
    each_text(&answered(&whole), &|t| NAMES.iter().fold(t.to_string(), |t, (name, held)| t.replace(name, held)))
}

fn answered(input: &Value) -> Value {
    // This build is registered with no service, as the one that wrote the answers was not.
    let client = CloudClient::default();
    asked(input, |input| match text(input, "op") {
        "cloud" => json!({
            "drive": [DRIVE.id, DRIVE.label, DRIVE.authorize, DRIVE.token, DRIVE.scope, DRIVE.place],
            "of": (["gdrive", "webdav", ""].map(|id| sign_in::of(id).map(|c| c.id))),
            "ready": client.ready(),
            "port": sign_in::PORT,
            "redirect": sign_in::REDIRECT,
            "box": cloud_stores::DRIVE_BOX,
        }),
        "challenge" => json!(texts(input, "of").iter().map(|v| sign_in::challenge(v)).collect::<Vec<_>>()),
        "page" => json!(sign_in::authorize_url(&DRIVE, &client, text(input, "verifier"), text(input, "state"))),
        "code" => outcome(sign_in::code_from(text(input, "query"), text(input, "state")).map(|c| json!(c))),
        "exchange" => http(input, |h| {
            let (code, verifier) = (text(input, "code"), text(input, "verifier"));
            sign_in::exchange(h, &DRIVE, &client, code, verifier, now(input)).map(|t| tokens(&t))
        }),
        "refresh" => http(input, |h| {
            let old = kotlinx::decode(text(input, "tokens"), &Config::DEFAULT).expect("Kotlin's own tokens");
            sign_in::refresh(h, &DRIVE, &client, &old, now(input)).map(|t| tokens(&t))
        }),
        "account" => http(input, |h| Ok(json!(sign_in::account(h, text(input, "access"))))),
        "kept" => json!(kotlinx::decode::<CloudTokens>(text(input, "text"), &Config::DEFAULT).ok().map(|t| tokens(&t))),
        "explain" => {
            let body = text(input, "body");
            let of = |c: &Value| cloud_stores::explain(DRIVE.label, int_of(c), body, "list its files");
            json!(list(input, "codes").iter().map(|c| outcome(Ok(json!(of(c))))).collect::<Vec<_>>())
        }
        "drive" => http(input, |h| {
            let token = |refused: Option<&str>| {
                let held = maybe(input, "token");
                let fresh = maybe(input, "fresh").filter(|_| refused == held);
                fresh.or(held).map(str::to_string).ok_or_else(|| SyncError::said("Sign in again."))
            };
            let store = GoogleDriveStore::new(h, &token, text(input, "account"));
            Ok(each(input, &store, &|_| store.device_stamps().map(|s| json!(s))))
        }),
        "dav" => http(input, |h| {
            let of = |key: &str| text(input, key);
            let store = WebDavStore::new(h, of("url"), of("user"), of("password"), "Cloud");
            Ok(each(input, &store, &|_| store.test().map(|()| Value::Null)))
        }),
        "waits" => {
            json!(list(input, "of").iter().map(|t| web_dav_store::wait_ms(t.as_str())).collect::<Vec<_>>())
        }
        "presets" => json!([web_dav_store::ROOT, web_dav_store::PRESETS]),
        other => panic!("no such question: {other}"),
    })
}
