//! The Browser's own acts (`browser/WorldBrowser.kt`, `docs/world/DESKTOP.md` §4): an address opened in the tab in view or a
//! new one, and the tab in view gone back, forward, kept or closed. The tabs themselves are the desktop's, kept with it.
//! **Nothing outside the world has an address here**: `world://` is all that opens, and every other is a page that says so.

use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::browser_tabs::{BrowserTabs, Opening};
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::desk::world_address::{self, WorldAddress};
use neue_core::world::world::YOU;

use super::Worlds;

/// What the Browser shows besides the page in view.
#[derive(Default)]
pub struct Browser {
    /// Every tab as a picture, over the page.
    pub overview: bool,
    /// The tab whose page is shown, small, under the strip.
    pub peek: Option<String>,
    /// The keys are asked for on the address (`Ctrl L`).
    pub address_asked: bool,
}

impl Worlds {
    /// The tabs as they stand.
    pub fn tabs(&self) -> &BrowserTabs {
        &self.desk.desk.tabs
    }

    /// The tabs made `next`.
    pub fn set_tabs(&mut self, next: BrowserTabs) {
        if next != self.desk.desk.tabs {
            self.desk.apply(&DeskOp::Tabs(next));
        }
    }

    /// `open(address)`: a new tab of the person's on it, in view when it is `select`ed.
    pub fn new_tab(&mut self, address: &str, select: bool) {
        let next = self.tabs().open(address, &Opening { at: self.now(), by: YOU, turn: 0, select, group: None });
        self.set_tabs(next);
    }

    /// `go(raw)`: opened where one stands. An app opens its window, for an app is never a tab; a page is brought forward in the
    /// tab that shows it, else goes in the tab in view, else in a new one.
    pub fn browse(&mut self, raw: &str) {
        let address = world_address::parse(raw);
        if let WorldAddress::App(slug) = address {
            return self.desk.open(&AppRef::Made(slug));
        }
        let (text, tabs) = (address.format(), self.tabs());
        let next = match (tabs.showing(&text), tabs.current()) {
            (Some(there), _) => tabs.select(&there.id),
            (None, Some(tab)) => tabs.go(&tab.id, &text),
            (None, None) => return self.new_tab(&text, true),
        };
        self.set_tabs(next);
    }

    /// `goNew(raw)`: the same in a tab beside the one in view.
    pub fn browse_beside(&mut self, raw: &str) {
        match world_address::parse(raw) {
            WorldAddress::App(_) => self.browse(raw),
            address => self.new_tab(&address.format(), false),
        }
    }

    /// `show(address)`: the same, with the Browser brought up on it.
    pub fn browse_there(&mut self, raw: &str) {
        self.browse(raw);
        self.desk.open(&BuiltInApp::Browser.app());
    }

    /// The tab called `id` in view, whatever stood over the page put away.
    pub fn show_tab(&mut self, id: &str) {
        (self.browser.overview, self.browser.peek) = (false, None);
        let next = self.tabs().select(id);
        self.set_tabs(next);
    }
}
