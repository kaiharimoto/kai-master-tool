//! How Gemini is reached for a video (`neue_pages::tools::video`): the keys this device keeps, and one request at a time.

use std::time::Duration;

use neue_ai::connect::secret_key;
use neue_ai::web;
use neue_core::ai::wire::unreachable::Fault;
use neue_net::live::{Place, Stop};
use neue_pages::tools::video::{Request, Watches};
use neue_store::secrets::Secrets;

/// `WATCH_MS`: a long video takes Gemini a while to watch.
const WATCH: Duration = Duration::from_mins(10);

/// This computer's way.
pub struct Desk(pub Secrets);

impl Watches for Desk {
    fn secret(&self, name: &str) -> Option<String> {
        self.0.get(name)
    }

    fn key_of(&self, id: &str) -> Option<String> {
        self.0.get(&secret_key(id))
    }

    fn secrets(&self) -> Vec<String> {
        self.0.values()
    }

    fn ask(&self, request: Request) -> Result<(i32, String), Fault> {
        // Every address here is one of two public ones, written in the core.
        let mut ask = web::request(Place::Page, &request.url);
        // The key goes in a header, so that no address holds it.
        ask.headers.extend(request.key.map(|key| ("x-goog-api-key".to_string(), key)));
        if request.body.is_some() {
            ask.headers.push(("Content-Type".into(), "application/json".into()));
            (ask.silence, ask.whole) = (WATCH, WATCH);
        }
        ask.body = request.body;
        web::read(ask, &Stop::new()).map(|page| (page.status.into(), page.body))
    }
}
