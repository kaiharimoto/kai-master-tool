//! The person's way into the Lounge from the duel page (`LoungeDesk.kt`): opening it, and the lobby their friends see, with
//! their library's decks brought in. Sitting at a room whose duel is on puts it away: the page then draws that room's table.

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use neue_core::duel::lounge::lounge_wire::{DeckSave, LoungeWire};
use neue_core::duel::record::duel_scores;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::ydk::ydk_codec;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_store::decks::{self, StoredDeck};

use super::center::{self, Center};
use super::client::Client;
use super::lobby::{Lobby, Went};
use crate::desk::Input;
use crate::menus::Ask;
use crate::pages::duel::duels::Duels;
use crate::pages::duel::online::waits_for;
use crate::shell::{After, App, Dialog, Drawn, Field, Menu, Row};

const TITLE: &str = "The Lounge";
const DONE: &str = "loungedesk:done";
const OPEN: &str = "loungedesk:open";
const SHUT: &str = "loungedesk:close";
const SETTINGS: &str = "loungedesk:settings";
const COPY: &str = "loungedesk:copy";
const NETWORK: &str = "loungedesk:network";
const DECK: &str = "loungedesk:deck";
const BRING: &str = "loungedesk:bring";
/// The box the lobby scrolls in.
pub(super) const LOBBY_LIST: &str = "scroll:dialog:lobby";
/// How wide the lobby stands, in dp.
const WIDE: f32 = 760.0;
/// How tall the lobby in it stands, in dp.
const LOBBY: f32 = 480.0;
/// `RESULTS_SHOWN`: the pairings the dialog names, the most played first.
const PAIRINGS: usize = 5;

struct Desk {
    lobby: Lobby,
    /// The library's decks, the last changed first, and the one to bring.
    library: Rc<Vec<StoredDeck>>,
    chosen: Rc<Cell<usize>>,
    /// The one brought last.
    brought: Option<(usize, String)>,
    results: Vec<String>,
    /// Whether the table's duel was on when this was last looked at: only one that begins puts the dialog away.
    playing: Cell<bool>,
    /// Whether the Lounge is open, which is as wide as the lobby in it.
    open: Cell<bool>,
}

/// `LoungeDialog`, opened once.
pub fn open(app: &mut App) {
    if crate::GUESTS_ALONE {
        return;
    }
    if !center::available(app) {
        return app.missing(TITLE);
    }
    if app.top_dialog().is_some_and(|d| d.title(app) == TITLE) {
        return;
    }
    let library = app.library.as_deref().and_then(|library| decks::all(library).ok()).unwrap_or_default();
    let mut library: Vec<StoredDeck> = library;
    library.sort_by_key(|d| std::cmp::Reverse(d.entry.updated_at));
    let builders = library.iter().position(|d| Some(&d.entry.id) == app.builder.deck_id.as_ref());
    let results = app.with(|duels: &mut Duels, _| duel_scores::lounge(duels.results_read()));
    let pairing = |p: &duel_scores::Pairing| {
        let drawn = if p.draws > 0 { format!(" ({} drawn)", p.draws) } else { String::new() };
        format!("{} {} \u{2013} {} {}{drawn}", p.names[0], p.wins[0], p.wins[1], p.names[1])
    };
    let desk = Desk {
        lobby: Lobby::default(),
        library: Rc::new(library),
        chosen: Rc::new(Cell::new(builders.unwrap_or(0))),
        brought: None,
        results: results.iter().take(PAIRINGS).map(pairing).collect(),
        playing: Cell::new(plays(app)),
        open: Cell::new(center::is_open(app)),
    };
    app.open_dialog(desk);
}

/// Whether the room this window is in has a duel on.
fn plays(app: &App) -> bool {
    app.held::<Client>().and_then(Client::room).is_some_and(|room| room.playing)
}

/// The dialog put away once the duel of the room it shows begins.
pub(crate) fn follow(app: &mut App) -> bool {
    let playing = plays(app);
    let desk = app.top_dialog().and_then(|dialog| (dialog as &dyn Any).downcast_ref::<Desk>());
    let Some(desk) = desk else { return false };
    desk.open.set(center::is_open(app));
    let begins = playing && !desk.playing.replace(playing);
    desk.playing.set(playing);
    if begins {
        app.close_dialog();
    }
    begins
}

fn act(kit: &Kit, name: &str, words: &str, style: ActionStyle) -> Node {
    kit.action(words, style).pressing(Press::new(name))
}

fn labelled(kit: &Kit, label: &str, parts: Vec<Node>) -> Node {
    let mut said = vec![kit.label(label, false)];
    said.extend(parts);
    Node::column(0, Bias::START, said).with(Modifier::FillMaxWidth)
}

impl Desk {
    /// Where friends come in, and how its tunnel stands. An address is one another device can open, or there is none (B1721).
    fn address(kit: &Kit, app: &App, center: &Center) -> Node {
        let share = center.to_share(app);
        let (none, alone) = (share.is_none(), center.nobody_can_come());
        let unit = kit.px(neue_kit::tokens::tokens().grid.unit as f32);
        let mut parts = Vec::new();
        if let Some(at) = share {
            // Sent now, a friend would open an address that answers nothing.
            let rests = alone.then_some("Nobody can come in by it yet");
            let copy = kit.action("Copy", ActionStyle { disabled: alone, ..ActionStyle::default() });
            let copy = copy.pressing(Press::new(COPY).unless(alone, rests));
            parts.push(kit.across(unit, vec![kit.words(&at, false, false), copy]));
        }
        let stands = match center.tunnel.as_deref() {
            _ if none || alone => Some(if center.has_token {
                "No friend has an address to open yet. Local network is off, and the tunnel's address is not typed in."
            } else {
                "Nobody but this computer can come in yet. Local network is off, and no tunnel is set up."
            }),
            tunnel => tunnel,
        };
        parts.extend(stands.map(|words| kit.words(words, false, true)));
        if none || alone {
            let off = center.lan().is_none().then_some("This computer is on no network");
            let on = ActionStyle { disabled: off.is_some(), ..ActionStyle::default() };
            let goes = ActionStyle { goes: true, ..ActionStyle::default() };
            let on = kit.action("Turn on Local network", on).pressing(Press::new(NETWORK).unless(off.is_some(), off));
            let row = vec![on, act(kit, SETTINGS, "Settings", goes)];
            parts.push(kit.across(unit, row).outside(vec![kit.flush_start()]));
        }
        labelled(kit, "The address", parts)
    }

    /// `BringDeck`: one of the library's decks, brought in to sit down with.
    fn bring(&self, kit: &Kit, client: &Client) -> Option<Node> {
        let pick = self.library.get(self.chosen.get())?;
        let menu = kit.choice_menu(&pick.entry.name).outside(vec![
            Modifier::Describes("Bring a deck".into()),
            Modifier::Press(Press::new(DECK).caption("Choose the deck")),
        ]);
        // The deck's name stands under its label as it is: it is no word control, with room before it to take away.
        let mut parts =
            vec![Node::row(0, Bias::CENTER, vec![menu, act(kit, BRING, "Bring it", ActionStyle::default())])];
        let brought = self.brought.as_ref().filter(|(at, _)| *at == self.chosen.get());
        let said = |(_, name): &(usize, String)| {
            client.notice.clone().unwrap_or_else(|| format!("{name} is in your Lounge decks"))
        };
        parts.extend(brought.map(|brought| kit.words(&said(brought), false, true)));
        Some(labelled(kit, "Bring a deck", parts))
    }

    fn menu(&self, at: (f32, f32)) -> Menu {
        let row = |(i, deck): (usize, &StoredDeck)| {
            let to = Rc::clone(&self.chosen);
            Row::new(i.to_string(), deck.entry.name.as_str(), move |_: &mut App| to.set(i))
                .chosen(self.chosen.get() == i)
        };
        Menu::new("loungedeck", at, self.library.iter().enumerate().map(row).collect())
    }

    /// Its library's id goes with it: a game played with it counts for that deck.
    fn brings(&mut self, app: &mut App) {
        let at = self.chosen.get();
        let Some(pick) = self.library.get(at) else { return };
        let Ok(text) = ydk_codec::write(&pick.entry.deck, None, None) else { return };
        let (name, library) = (pick.entry.name.clone(), Some(pick.entry.id.clone()));
        self.brought = Some((at, name.clone()));
        app.with(|client: &mut Client, _| {
            client.ask(LoungeWire::DeckSave(DeckSave { id: None, name, text, library, from: None }));
        });
    }
}

impl Dialog for Desk {
    fn title(&self, _: &App) -> String {
        TITLE.into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let words = "Friends duel at your tables from a browser, with a passcode you give them: rooms to sit or watch in, \
                     their decks kept on this computer. Open while Neue is.";
        (!center::is_open(app)).then(|| words.into())
    }

    fn width(&self) -> f32 {
        let grid = neue_kit::tokens::tokens().grid;
        if self.open.get() { WIDE } else { (5 * grid.module + 4 * grid.gutter) as f32 }
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let center = app.held::<Center>()?;
        let gap = kit.px(neue_kit::tokens::tokens().grid.line as f32);
        let mut parts = Vec::new();
        parts.extend(center.problem.as_deref().map(|why| kit.words(why, true, false)));
        let Some(client) = app.held::<Client>().filter(|_| center.is_open()) else {
            if !center.has_passcode {
                let place = crate::places::to(SettingsTopic::Lounge, None, "Lounge hosting");
                let words = format!("A passcode, the address and Cloudflare's tunnel are set in {place}.");
                let goes = ActionStyle { goes: true, ..ActionStyle::default() };
                let goes = act(kit, SETTINGS, "Settings", goes).outside(vec![kit.flush_start()]);
                parts.push(Node::column(0, Bias::START, vec![kit.words(&words, false, true), goes]));
            }
            return Some(Node::column(gap, Bias::START, parts).with(Modifier::FillMaxWidth));
        };
        // While a match or a duel is on its room comes first: what friends open, and what one sits down with, is of before it.
        let on = client.room().is_some_and(|room| room.playing || room.siding());
        let mut before = vec![Self::address(kit, app, center)];
        before.extend(self.bring(kit, client));
        if !self.results.is_empty() {
            let words = self.results.join(" \u{b7} ");
            before.push(labelled(kit, "Results here", vec![kit.words(&words, false, false)]));
        }
        // The lobby scrolls in a room of its own, so the dialog stands still whoever comes and goes.
        let lobby = super::guest::scrolled(kit, app, LOBBY_LIST, self.lobby.body(kit, app, client, false));
        let lobby = lobby.outside(vec![Modifier::FillMaxWidth, Modifier::Height(kit.px(LOBBY))]);
        if on {
            parts.push(lobby);
            parts.extend(before);
        } else {
            parts.extend(before);
            parts.push(lobby);
        }
        Some(Node::column(gap, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        if center::is_open(app) {
            let (shut, done) =
                (act(kit, SHUT, "Close the Lounge", ActionStyle::default()), act(kit, DONE, "Done", primary));
            let row = vec![shut, Node::space().weighted(1.0, true), done];
            return vec![Node::row(0, Bias::CENTER, row).with(Modifier::FillMaxWidth)];
        }
        let off = !app.held::<Center>().is_some_and(|center| center.has_passcode);
        let open = kit.action("Open the Lounge", ActionStyle { disabled: off, ..primary });
        vec![
            act(kit, DONE, "Close", ActionStyle::default()),
            open.pressing(Press::new(OPEN).unless(off, Some("Set a passcode first"))),
        ]
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        if name == DECK {
            app.menu = Some(self.menu(drawn.under_choice(DECK)));
            return After::Stays;
        }
        self.chose(app, name)
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            DONE => return After::Closes,
            OPEN => {
                app.with(|center: &mut Center, app| center.open(app));
                self.open.set(center::is_open(app));
            }
            SHUT => {
                app.with(|center: &mut Center, app| center.close(app));
                return After::Closes;
            }
            SETTINGS => {
                app.go_to_settings(SettingsTopic::Lounge);
                return After::Closes;
            }
            COPY => {
                if let Some(text) = app.held::<Center>().and_then(|center| center.to_share(app)) {
                    app.asked.push(Ask::Copy { text, said: "The address is copied".into() });
                }
            }
            NETWORK => app.with(|center: &mut Center, app| center.lets_the_network_in(app)),
            BRING => self.brings(app),
            _ => {
                let went = app.with(|client: &mut Client, app| self.lobby.chose(app, client, name));
                match went {
                    Went::Table => return After::Closes,
                    Went::Waits(at) => drop(waits_for(app, at)),
                    Went::Done | Went::Decks | Went::Elsewhere => {}
                }
            }
        }
        After::Stays
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        app.with(|client: &mut Client, _| self.lobby.takes(client, &Input::Typed(words)))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        app.with(|client: &mut Client, _| self.lobby.takes(client, &Input::Key(key, false, false, false)))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        app.with(|client: &mut Client, _| self.lobby.takes(client, &Input::Query(words)))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        self.lobby.edits(change)
    }

    fn field(&self) -> Option<&str> {
        self.lobby.field_says()
    }
}
