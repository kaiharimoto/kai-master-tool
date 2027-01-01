//! What stands in for the network, a browser and an ear in the round trip: each says one made-up thing.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use neue_core::ai::course::browse_guard::PageElement;
use neue_core::ai::course::page_snapshot::PageImage;
use neue_core::ai::course::transcript::Line;
use neue_core::ai::course::web_surface::{Fault, Judge, Loaded, Received, Video, WebSurface};
use neue_core::ai::seminar::seminar_listening::Raw;
use neue_core::duel::verbs::{DuelCardInfo, DuelCatalog};
use neue_core::sync::http::{Answer, Http, Request, Unreached};
use neue_pages::seminars::ways::{Ear, Microphone};
use neue_pages::site::Reach;
use neue_pages::study::halt::Halt;
use neue_pages::study::ways::{Model, Wanted};
use neue_pages::{seminars, study};
use neue_profile::DataRoot;

use super::NOW;

/// A GitHub with nothing in it that takes whatever it is sent, and what it was asked.
#[derive(Clone, Default)]
pub struct GitHub(pub Arc<Mutex<Vec<String>>>);

impl Http for GitHub {
    fn send(&self, request: &Request) -> Result<Answer, Unreached> {
        self.0.lock().expect("asked").push(format!("{} {}", request.method, request.url));
        Ok(Answer {
            status: if request.method == "GET" { 404 } else { 201 },
            body: b"{}".to_vec(),
            retry_after: None,
            on: None,
        })
    }
}

impl Reach for GitHub {
    fn github(&self) -> Box<dyn Http + Send> {
        Box::new(self.clone())
    }
    fn picture(&self, _: &str) -> Option<Vec<u8>> {
        None
    }
}

/// Somebody who hears two words in any sound.
pub struct Hears;

impl seminars::ways::Ways for Hears {
    fn microphone(&self, _: Option<&str>) -> Option<Box<dyn Microphone>> {
        None
    }
    fn taken(&self) -> bool {
        false
    }
    fn ear(&self, _: &str) -> Ear {
        Ear::Ready
    }
    fn segments(&self, _: &str, _: &[f32], _: &str, _: &str) -> Result<Vec<Raw>, String> {
        Ok(vec![Raw { t0: 0, t1: 100, text: "Two lanterns.".into() }])
    }
    fn event(&self, _: &str) {}
    fn now(&self) -> i64 {
        NOW
    }
}

/// The study's browser on a replay's page, which the page is sent whole, and nothing else.
pub struct Browses;

/// A made-up duel of one turn, as its page is sent it.
const PLAYED: &str =
    r#"{"player1":{"username":"Reed"},"player2":{"username":"Moss"},"plays":[{"play":"End turn","username":"Reed"}]}"#;

impl study::ways::Ways for Browses {
    fn missing(&self, _: &str) -> Option<String> {
        None
    }
    fn launch(&self, _: &DataRoot, _: &str, _: &str, _: &Halt) -> Result<Box<dyn WebSurface>, Fault> {
        Ok(Box::new(Page))
    }
    fn model(&self, _: Wanted) -> Result<Model, String> {
        Err("no model here".into())
    }
    fn deaf(&self, _: &str) -> Option<String> {
        Some("nothing is heard here".into())
    }
    fn transcribe(&self, _: &[u8], _: &str, _: f64, _: &Halt) -> (Vec<Line>, Option<String>) {
        (Vec::new(), Some("nothing is heard here".into()))
    }
    fn event(&self, _: &str) {}
    fn now(&self) -> i64 {
        NOW
    }
    fn chance(&self) -> f64 {
        0.5
    }
    fn rest(&self, _: i64, _: &Halt) -> bool {
        true
    }
}

struct Page;

fn no<T>() -> Result<T, Fault> {
    Err(Fault::Said("nobody asks this of a replay's page".into()))
}

impl WebSurface for Page {
    fn open(&mut self, url: &str, _: Option<&str>) -> Result<Loaded, Fault> {
        Ok(Loaded { url: url.into(), title: "A made-up page".into() })
    }
    fn here(&mut self) -> Result<Loaded, Fault> {
        no()
    }
    fn asks_login(&mut self) -> Result<bool, Fault> {
        Ok(false)
    }
    fn open_receiving(&mut self, url: &str, _: &dyn Fn(&str) -> bool, _: Duration) -> Result<Received, Fault> {
        Ok(Received { loaded: self.open(url, None)?, body: Some(PLAYED.into()) })
    }
    fn html(&mut self) -> Result<String, Fault> {
        no()
    }
    fn links(&mut self) -> Result<Vec<(String, String)>, Fault> {
        no()
    }
    fn elements(&mut self) -> Result<Vec<PageElement>, Fault> {
        no()
    }
    fn element_at(&mut self, _: i32, _: i32) -> Result<Option<PageElement>, Fault> {
        no()
    }
    fn press(&mut self, _: i32, _: Judge<'_>) -> Result<Option<String>, Fault> {
        no()
    }
    fn scroll(&mut self, _: bool) -> Result<(), Fault> {
        no()
    }
    fn screenshot(&mut self) -> Result<Vec<u8>, Fault> {
        no()
    }
    fn has_video(&mut self) -> Result<bool, Fault> {
        no()
    }
    fn pictures(&mut self) -> Vec<PageImage> {
        Vec::new()
    }
    fn marked_html(&mut self) -> Result<String, Fault> {
        no()
    }
    fn resource(&mut self, _: &str) -> Result<Option<Vec<u8>>, Fault> {
        no()
    }
    fn video(&mut self) -> Result<Option<Video>, Fault> {
        no()
    }
    fn captions(&mut self) -> Result<Vec<(f64, String)>, Fault> {
        no()
    }
    fn listen(&mut self, _: f64) -> Result<String, Fault> {
        no()
    }
    fn take_sound(&mut self) -> Result<Vec<Vec<u8>>, Fault> {
        no()
    }
    fn stop_listening(&mut self) -> Result<(), Fault> {
        no()
    }
    fn video_frame(&mut self, _: f64) -> Result<Option<Vec<u8>>, Fault> {
        no()
    }
    fn alive(&mut self) -> bool {
        true
    }
    fn close(&mut self) {}
}

/// A table that is told of no card.
pub struct NoCards;

impl DuelCatalog for NoCards {
    fn info(&self, _: i32) -> Option<DuelCardInfo> {
        None
    }
}
