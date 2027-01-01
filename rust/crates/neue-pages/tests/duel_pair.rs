//! This app at one end of a duel for two whose other end is the other app: it does what `tools/rewrite/pair-duel.py` tells it, a
//! line of JSON at a time on the port `NEUE_PAIR` names, and says how its table stands. With no such port it does nothing.

use neue_pages_common as common;
/// What ends the socket's reading.
#[path = "../../neue-net/src/ends.rs"]
#[allow(dead_code)]
mod ends;
/// The socket itself, as the app hands it to the pages.
#[path = "../../neue-net/src/table.rs"]
#[allow(dead_code)]
mod table;
/// What the socket's file asks of the system for a quiet line: nothing here, where nobody goes quiet.
mod alive {
    pub fn asked_after<S>(_: &S) {}
}

use std::collections::BTreeSet;
use std::fmt::Debug;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::Ipv4Addr;
use std::sync::mpsc::{TryRecvError, channel};
use std::time::Duration;

use common::table::Table;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::log::DuelGame;
use neue_core::duel::net::{duel_host, duel_wire};
use neue_core::duel::search::ladder::bench;
use neue_core::duel::state::{CardInst, DuelState, PileKind};
use neue_core::duel::view::DuelSight;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::net::{Network, table_over};
use neue_pages::shell::{App, PageId};
use serde_json::{Value, json};

fn app(o: &Value) -> Table {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    set_up(&mut t, o);
    t
}

/// The app ended with no word to anybody and started again over its folder.
fn started_again(t: &mut Table, o: &Value) {
    let folder = t.window.hands.app.folder.clone();
    t.window.hands = common::hands::Hands::new(Form::Desk, 1920, 1080, 1.0);
    t.window.hands.app.folder = folder;
    set_up(t, o);
    t.window.go(PageId::Duel);
    t.still();
}

fn set_up(t: &mut Table, o: &Value) {
    let app = &mut t.window.hands.app;
    app.builder.renew_pool(CardIndex::build(fx_ref::cards()));
    let i = usize::try_from(o["deck"].as_u64().expect("a deck")).expect("small");
    let deck = &bench::decks()[i];
    let ids = |all: &[i32]| all.iter().map(|c| CardId(*c)).collect::<Vec<_>>();
    // A Side Deck of cards that are not in the deck, where one is asked for.
    let sided = usize::try_from(o["side"].as_u64().unwrap_or(0)).expect("small");
    let new = |c: &&Card| !c.is_extra_deck() && !deck.main.contains(&c.id.0);
    let side = fx_ref::cards().iter().filter(new).map(|c| c.id).take(sided).collect();
    app.builder.deck = Deck { main: ids(&deck.main), extra: ids(&deck.extra), side };
    app.builder.name = "A made-up deck".into();
    let open = |guests, port| table::open_at(Ipv4Addr::LOCALHOST, guests, port).map(Some);
    table_over(app, Network { open, dial: table::dial, talk: table::talk });
    app.update_settings(|s| {
        s.duel.opening_roll = o["roll"] == true;
        s.duel.windows = o["windows"].as_str().unwrap_or("activations").to_string();
    });
}

/// One thing told, and whether it was taken.
fn does(t: &mut Table, o: &Value) -> bool {
    let text = |k: &str| o[k].as_str().unwrap_or_default().to_string();
    let yes = o["yes"] == true;
    let with = |t: &mut Table, f: &mut dyn FnMut(&mut Duels, &mut App) -> bool| t.window.hands.app.with(f);
    with(t, &mut |d, _| {
        d.problem = None;
        true
    });
    let press = |t: &mut Table, name: &str| {
        t.still();
        let there = t.window.has(name);
        if there {
            t.click(name);
        }
        there
    };
    match text("do").as_str() {
        "host" => {
            press(t, "duel:bar:new")
                && press(t, "duel:setup:who:3")
                && press(t, "duel:setup:where:1")
                && press(t, "duel:setup:open")
        }
        "join" => {
            let typed = press(t, "duel:bar:new")
                && press(t, "duel:setup:who:3")
                && press(t, "duel:setup:where:2")
                && press(t, "duel:setup:code");
            t.window.hands.typed(&text("code"));
            typed && press(t, "duel:setup:join")
        }
        "line" => with(t, &mut |d, app| d.run_line(app, &text("text")).ok()),
        "say" => with(t, &mut |d, app| {
            d.say(app, &text("text"));
            true
        }),
        "undo" => with(t, &mut |d, app| {
            d.undo(app);
            true
        }),
        "answer" => with(t, &mut |d, app| {
            d.answer_take_back(app, yes);
            true
        }),
        "respond" => press(t, if yes { "duel:net:respond" } else { "duel:net:pass" }),
        "anyway" => with(t, &mut |d, _| {
            d.net.force_next = true;
            true
        }),
        "propose" => with(t, &mut |d, app| d.answer_proposal(app, yes)),
        "throw" => with(t, &mut |d, app| {
            let seat = d.my_seat();
            d.throw_dice(app, seat, None)
        }),
        "first" => with(t, &mut |d, app| {
            let seat = d.my_seat();
            d.go_first(app, seat, yes)
        }),
        "windows" => {
            t.window.hands.app.update_settings(|s| s.duel.windows = text("windows"));
            true
        }
        "deck" => with(t, &mut |d, _| {
            d.close_strip();
            if yes {
                d.open_pile(d.my_seat(), PileKind::Deck);
            }
            true
        }),
        "leave" => with(t, &mut |d, _| {
            d.leave_table();
            true
        }),
        "again" => press(t, "duel:net:again"),
        "next" => press(t, "duel:games:next"),
        "unready" => press(t, "duel:games:not-yet"),
        "goes" => press(t, if yes { "duel:games:first:0" } else { "duel:games:first:1" }),
        "played" => press(t, "duel:games:say"),
        // So many cards out and as many in, on the board, and ready with it.
        "side" => {
            let open = press(t, "duel:games:side");
            press(t, "lounge:side:undo");
            open && (0..o["n"].as_u64().unwrap_or(0))
                .all(|_| press(t, "lounge:pile:0:0") && press(t, "lounge:pile:2:0"))
                && press(t, "lounge:side:done")
        }
        "state" => true,
        other => panic!("no such thing: {other}"),
    }
}

fn state(t: &mut Table, ok: bool) -> Value {
    t.window.hands.app.with(|d: &mut Duels, app| {
        let host = !d.net.guest();
        let mut out = json!({
            "ok": ok, "problem": d.problem, "role": d.net.role.map(|r| format!("{r:?}").to_lowercase()), "code": d.net.code,
            "status": d.net.status, "peer": d.net.peer, "left": d.left(), "waiting": d.waiting_for(), "asked": d.net.asked,
        });
        let Some(g) = d.shown().cloned() else { return out };
        let pool = d.pool(app);
        let lines = if host { duel_host::lines(&g, 0, Some(1), &pool).expect("its lines") } else { d.net.lines.clone() };
        let null = |n: Option<i32>| n.map_or_else(|| "null".to_string(), |n| n.to_string());
        let said: Vec<String> =
            lines.iter().map(|l| format!("{} {} {} {} {}", l.i, null(l.seat), l.turn, l.chat, l.text)).collect();
        out["cursor"] = if host { json!(g.cursor) } else { json!(lines.last().map_or(0, |l| l.i + 1)) };
        out["table"] = json!(table_of(&g.state, host));
        out["active"] = json!(g.state.active);
        out["turn"] = json!(g.state.turn);
        out["winner"] = json!(g.state.opening.as_ref().and_then(|o| o.winner));
        out["opening"] = json!(g.state.before_turn_one());
        out["lines"] = json!(said);
        if host {
            out["seed"] = json!(g.header.seed);
            out["visible"] = json!(seen(&g));
        }
        out
    })
}

/// What the page says and offers of the games of a match.
fn matched(t: &mut Table) -> Value {
    t.still();
    let said = t.window.said();
    let line = said.iter().find(|w| w.contains(" of 3") && !w.contains('\u{b7}') || w.contains("won the match"));
    let has = |name: &str| t.window.has(name);
    let sided = said.iter().find(|w| w.starts_with("Your deck is sided"));
    json!({
        "says": line, "sided": sided, "offered": has("duel:games:next") || has("duel:games:not-yet"),
        "sides": has("duel:games:side"), "chooses": has("duel:games:first:0"),
    })
}

/// The codes of which the guest may see a copy now.
fn seen(g: &DuelGame) -> BTreeSet<i32> {
    g.state.cards.values().filter(|c| DuelSight::sees(&g.state, c.uid, Some(1))).map(|c| c.code).collect()
}

fn plain(x: impl Debug) -> String {
    format!("{x:?}").chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase()
}

struct Said<'a> {
    s: &'a DuelState,
    masked: bool,
}

impl Said<'_> {
    fn code(&self, c: &CardInst) -> i32 {
        if self.masked && !DuelSight::sees(self.s, c.uid, Some(1)) { 0 } else { c.code }
    }

    fn hidden(&self, all: &[i32]) -> String {
        let mut codes: Vec<i32> = all.iter().map(|u| self.s.card(*u).map_or(0, |c| self.code(c))).collect();
        codes.sort_unstable();
        codes.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
    }

    fn card(&self, u: Option<i32>) -> String {
        let Some(c) = u.and_then(|u| self.s.card(u)) else { return "-".into() };
        let null = |n: Option<i32>| n.map_or_else(|| "null".to_string(), |n| n.to_string());
        let mut counters: Vec<String> = c.counters.0.iter().map(|(k, n)| format!("{k}={n}")).collect();
        counters.sort();
        let token = if c.token {
            format!("token {} {}/{}", c.name.as_deref().unwrap_or("null"), null(c.atk), null(c.def))
        } else {
            String::new()
        };
        let under = self.cards(&c.under, ",");
        format!("{}:{}:{}:{}:{token}:[{under}]", self.code(c), plain(c.pos), counters.join("+"), c.controller)
    }

    fn cards(&self, all: &[i32], between: &str) -> String {
        all.iter().map(|u| self.card(Some(*u))).collect::<Vec<_>>().join(between)
    }

    fn zones(&self, all: &[Option<i32>]) -> String {
        all.iter().map(|u| self.card(*u)).collect::<Vec<_>>().join("|")
    }
}

/// The table in words both apps spell alike, as the guest may see it: `masked` where this is the host's own.
fn table_of(s: &DuelState, masked: bool) -> String {
    let say = Said { s, masked };
    let null = |n: Option<i32>| n.map_or_else(|| "null".to_string(), |n| n.to_string());
    let seat = |x: &neue_core::duel::state::SeatState| {
        format!(
            "{} h {} d {} x {} g {} b {} m {} s {} f {}",
            x.lp,
            say.hidden(&x.hand),
            say.hidden(&x.deck),
            say.hidden(&x.extra),
            say.cards(&x.gy, ","),
            say.cards(&x.banished, ","),
            say.zones(&x.monsters),
            say.zones(&x.spells),
            say.card(x.field)
        )
    };
    let all = |parts: Vec<String>| parts.join(",");
    let seats = s.seats.iter().map(|x| seat(x)).collect::<Vec<_>>().join("\n");
    let chain = s.chain.iter().map(|l| format!("{} {} {} {}", l.seat, l.note, l.targets.len(), l.negated)).collect();
    let locks = s.locks.iter().map(|l| format!("{} {} {} {}", l.id, l.seat, l.text, l.until)).collect();
    let chance = s.chance.iter().map(|c| format!("{} {} {}", c.seat, c.coin, c.value)).collect();
    let mut thinking: Vec<i32> = s.thinking.0.clone();
    thinking.sort_unstable();
    let opening = s.opening.as_ref().map_or_else(
        || "null".to_string(),
        |o| format!("{:?} {} {} {} {}", o.dice, o.round, o.tied, null(o.winner), null(o.first)),
    );
    let proposal = s.proposal.as_ref().map_or_else(
        || "null".to_string(),
        |p| format!("{} {} {}", p.seat, p.phase.map_or_else(|| "null".to_string(), plain), p.end),
    );
    format!(
        "{seats}\nemz {}\nturn {} {} {}\nchain {}\narrows {}\nwindow {} {}\nthinking {thinking:?}\nconceded {}\nproposal \
         {proposal}\nlocks {}\nchance {}\nopening {opening}\nattacks {}",
        say.zones(&s.emz),
        s.turn,
        s.active,
        plain(s.phase),
        all(chain),
        s.arrows.len(),
        null(s.window.as_ref().map(|w| w.opener)),
        null(s.window.as_ref().map(|w| w.responder)),
        null(s.conceded),
        all(locks),
        all(chance),
        s.attacks.len()
    )
}

#[test]
#[expect(clippy::disallowed_types, reason = "the script that tells it what to do is on this computer")]
fn does_as_it_is_told() {
    let Some(port) = std::env::var("NEUE_PAIR").ok().and_then(|p| p.parse::<u16>().ok()) else { return };
    let socket = std::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("whoever tells it");
    let mut says = socket.try_clone().expect("a socket");
    writeln!(says, "{}", json!({"app": "rust"})).expect("heard");
    let (tell, told) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(socket).lines().map_while(Result::ok) {
            if tell.send(line).is_err() {
                return;
            }
        }
    });
    let mut t: Option<Table> = None;
    let mut set = Value::Null;
    loop {
        let line = match told.try_recv() {
            Ok(line) => line,
            Err(TryRecvError::Disconnected) => return,
            Err(TryRecvError::Empty) => {
                if let Some(t) = &mut t {
                    t.window.hands.dispatch(Input::Tick);
                }
                std::thread::sleep(Duration::from_millis(2));
                continue;
            }
        };
        let o: Value = serde_json::from_str(&line).expect("JSON");
        let answer = match o["do"].as_str() {
            Some("reset") => {
                t = Some(app(&o));
                set = o;
                json!({})
            }
            Some("ends") => {
                started_again(t.as_mut().expect("a table"), &set);
                json!({})
            }
            Some("names") => {
                let names: serde_json::Map<String, Value> =
                    fx_ref::cards().iter().map(|c| (c.id.0.to_string(), json!(c.name))).collect();
                json!({ "names": names })
            }
            Some("match") => matched(t.as_mut().expect("a table")),
            Some("decks") => {
                let game = t.as_ref().expect("a table").duel().game.as_ref();
                json!({ "main": game.map(|g| g.header.seats.iter().map(|s| s.main.clone()).collect::<Vec<_>>()) })
            }
            Some("read") => {
                let read = duel_wire::decode(o["text"].as_str().unwrap_or_default());
                json!({"again": read.and_then(|w| duel_wire::encode(&w).ok())})
            }
            _ => {
                let t = t.as_mut().expect("a table");
                let ok = does(t, &o);
                t.window.hands.dispatch(Input::Tick);
                state(t, ok)
            }
        };
        writeln!(says, "{answer}").expect("heard");
    }
}
