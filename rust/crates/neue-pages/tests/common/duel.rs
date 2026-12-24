//! A duel in each of the states the studio puts it in (`NeueStudio.kt`'s `--duel-…`): the same moves by the same calls, over
//! the builder's made-up deck on both sides.

use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{self, DuelAction, Place, Zone};
use neue_core::duel::coach::decisions;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::net::{duel_host, duel_mirror};
use neue_core::duel::state::{DuelState, PileKind, ResponseWindow, ZoneKind};
use neue_core::duel::verbs::{self, DuelVerb};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::layout::duel_focus::{self, FocusSlot, Shape};
use neue_pages::desk::Input;
use neue_pages::pages::duel::duels::{Aim, Drawer, Duels};
use neue_pages::pages::duel::net::Role;
use neue_pages::shell::{App, PageId};

use super::decks::{DAY, Shot, settle};
use super::frame::Framed;

/// When the moves are made; a shot is looked at then, while the ping among them still stands, or [`later`], once it has gone:
/// as quick as the studio was.
fn moves() -> i64 {
    DAY
}

/// How long the cards are given to come to rest, in milliseconds.
const GLIDES: i64 = 1_600;

fn later() -> i64 {
    DAY + 60_000
}

/// The two decks and who has them.
fn header(app: &App, solo: bool) -> DuelHeader {
    let ids = |cards: &[neue_core::model::card::CardId]| cards.iter().map(|c| c.0).collect::<Vec<i32>>();
    let (main, extra) = (ids(&app.builder.deck.main), ids(&app.builder.deck.extra));
    let seat = |name: &str, empty: bool| SeatSetup {
        name: name.into(),
        main: if empty { Vec::new() } else { main.clone() },
        extra: if empty { Vec::new() } else { extra.clone() },
        ..SeatSetup::default()
    };
    DuelHeader {
        id: "studio".into(),
        seed: 7,
        seats: vec![seat("You", false), seat("Rival", solo)],
        solo,
        opening_roll: false,
        ..DuelHeader::default()
    }
}

fn state(d: &Duels) -> DuelState {
    (**d.state().expect("a duel")).clone()
}

fn hand(d: &Duels, seat: i32) -> Vec<i32> {
    state(d).seat(seat).expect("a seat").hand.to_vec()
}

fn pile(d: &Duels, seat: i32, kind: PileKind) -> Vec<i32> {
    state(d).seat(seat).expect("a seat").pile(kind).to_vec()
}

fn to_pile(uid: i32, kind: PileKind, pos: Option<CardPosition>, how: &str) -> DuelAction {
    DuelAction::Move(action::Move {
        uid,
        to: Place::Pile(action::Pile { seat: 0, kind, at: None }),
        pos,
        how: Some(how.into()),
        over: false,
    })
}

fn chain(seat: i32, uid: i32, targets: Vec<i32>) -> DuelAction {
    DuelAction::ChainAdd(action::ChainAdd { seat, uid: Some(uid), note: "".into(), targets })
}

fn controlled(d: &Duels, by: i32) -> Option<i32> {
    let s = state(d);
    s.on_field().into_iter().find(|u| s.card(*u).is_some_and(|c| c.controller == by))
}

/// `studioDuelMoves`: a turn's worth of moves on both sides, and the other seat asking to move on.
fn play(app: &mut App, d: &mut Duels) {
    d.act(app, &[DuelAction::Phase(action::Phase { phase: DuelPhase::Main1 })], Some(0));
    for seat in 0..2 {
        if state(d).solo && seat == 1 {
            break;
        }
        d.bottom = seat;
        for uid in hand(d, seat).into_iter().take(3) {
            d.verb(app, uid, DuelVerb::Default, Aim::default());
        }
        if let Some(x) = pile(d, seat, PileKind::Extra).first().copied()
            && d.verb(app, x, DuelVerb::Summon, Aim::default())
            && let Some(m) = hand(d, seat).first().copied()
        {
            d.verb(app, m, DuelVerb::Attach, Aim { host: Some(x), ..Aim::default() });
        }
        let sent: Vec<DuelAction> = pile(d, seat, PileKind::Deck)
            .into_iter()
            .take(2)
            .map(|uid| {
                DuelAction::Move(action::Move {
                    uid,
                    to: Place::Pile(action::Pile { seat, kind: PileKind::Gy, at: None }),
                    pos: None,
                    how: Some("send".into()),
                    over: false,
                })
            })
            .collect();
        d.act(app, &sent, Some(seat));
    }
    d.bottom = 0;
    if let (Some(theirs), Some(mine)) = (controlled(d, 1), controlled(d, 0)) {
        d.act(app, &[chain(1, theirs, vec![mine])], Some(1));
        let wait = action::Ping { seat: 0, kind: action::PING_WAIT.into(), uid: Some(theirs), place: None };
        d.act(app, &[DuelAction::Ping(wait)], Some(0));
    }
    d.act(app, &[DuelAction::Lp(action::Lp { seat: 1, delta: -1500, set: None })], Some(1));
    d.act(app, &[DuelAction::Thinking(action::Thinking { seat: 1, on: true })], Some(1));
    d.act(app, &[DuelAction::Chat(action::Chat { seat: 0, text: "Anything on that?".into() })], Some(0));
    d.run_line(app, "lock Synchro Monsters only from the Extra Deck");
    d.run_line(app, "token sheep atk 0 def 0 def");
    d.bottom = 1;
    d.run_line(app, "bp");
    d.bottom = 0;
}

impl Shot {
    fn flag(&self, name: &str) -> bool {
        self.arg(name) == Some("true")
    }

    /// The duel the shot is of, on the page.
    pub fn duelled(&self, framed: &mut Framed) {
        let Some(mode) = self.arg("duel") else { return };
        framed.app.update_settings(|s| {
            s.duel.two_sided = mode != "one";
            s.duel.knowledge = if self.arg("duel-know") == Some("seat") { "seat" } else { "all" }.into();
            s.duel.facing = self.flag("duel-facing");
            s.duel.coordinates = self.flag("duel-coords");
        });
        if self.arg("duel-records").is_some() {
            tallied(framed);
        }
        let waits = self.reads("Wait");
        framed.app.with(|d: &mut Duels, app| {
            d.clock = moves;
            d.start(app, &header(app, mode == "solo"));
        });
        // The log follows a duel it has been drawn with; where the studio's window was slower than its moves, and in a drawer,
        // it is drawn with all of them there already, from the first.
        if !self.reads("Main 1 Phase") {
            settle(framed);
        }
        framed.app.with(|d: &mut Duels, app| {
            if self.flag("duel-play") {
                play(app, d);
            }
            self.on_table(app, d);
            self.picked(app, d);
            self.by_keys(app, d);
            if let Some(how) = self.arg("duel-net") {
                networked(app, d, how);
            }
            if !waits {
                d.clock = later;
            }
            d.moments(app);
        });
        // Every card glides to its place, and is there by the time the window is looked at.
        settle(framed);
        for frame in 1..=GLIDES / 16 {
            framed.dispatch_at(Input::Tick, 1_000 + frame * 16);
        }
        if self.flag("duel-setup") || matches!(self.arg("duel-net"), Some("host" | "join")) {
            framed.run(DeskAction::DuelNew);
        }
        if let Some(player) = self.arg("duel-ai") {
            at_the_table(framed, player);
        }
        if self.arg("duel-replay").is_some() {
            replayed(framed, self.arg("duel-review"));
        }
        if self.flag("duel-search") {
            searched(framed);
        }
        if let Some(how) = self.arg("duel-solve") {
            solved(framed, how == "replay");
        }
        if self.arg("duel-records").is_some() {
            framed.app.go(PageId::Duel, Some("replays".into()));
            framed.dispatch(Input::Tick);
            settle(framed);
        }
    }

    fn on_table(&self, app: &mut App, d: &mut Duels) {
        if let Some(n) = self.arg("duel-chain") {
            let n: usize = n.parse().expect("a number");
            let s = state(d);
            let mut pool: Vec<(i32, i32)> = hand(d, 0).into_iter().map(|u| (0, u)).collect();
            pool.extend(s.on_field().into_iter().filter_map(|u| s.card(u).map(|c| (c.controller, u))));
            for (seat, uid) in pool {
                let links = state(d).chain;
                if links.len() >= n {
                    break;
                }
                if !links.iter().any(|l| l.uid == Some(uid)) {
                    d.act(app, &[chain(seat, uid, Vec::new())], Some(seat));
                }
            }
        }
        if let Some(whose) = self.arg("duel-lp") {
            d.lp_pad = Some(i32::from(whose == "far"));
        }
        d.drawer = match self.arg("duel-drawer") {
            Some("card") => Some(Drawer::Card),
            Some(_) => Some(Drawer::Log),
            None => None,
        };
        if let Some(kind) = self.arg("duel-strip") {
            let kind = match kind {
                "deck" => PileKind::Deck,
                "extra" => PileKind::Extra,
                "banished" => PileKind::Banished,
                _ => PileKind::Gy,
            };
            d.open_pile(0, kind);
        }
        if let Some(how) = self.arg("duel-attack") {
            d.bottom = 0;
            d.act(app, &[DuelAction::Phase(action::Phase { phase: DuelPhase::Battle })], Some(0));
            let s = state(d);
            let mine = s.on_field().into_iter().find(|u| verbs::can_attack(&s, 0, *u)).expect("one to attack with");
            let stands = |u: i32| match s.place_of(u) {
                Some(Place::Zone(Zone { kind, .. })) => kind != ZoneKind::Spell && kind != ZoneKind::Field,
                _ => false,
            };
            let theirs = s
                .on_field()
                .into_iter()
                .find(|u| s.card(*u).is_some_and(|c| c.controller == 1 && c.face_up()) && stands(*u));
            d.verb(app, mine, DuelVerb::Default, Aim::default());
            if how == "declared" {
                d.attack(app, theirs);
            }
        }
        if self.flag("duel-over") {
            d.act(app, &[DuelAction::Concede(action::Concede { seat: 1 })], Some(1));
        }
        if self.flag("duel-defense") {
            let s = state(d);
            let up = |u: &i32| s.card(*u).is_some_and(|c| c.pos == CardPosition::FaceUpAtk);
            let turned = s.seat(0).expect("a seat").monsters.iter().flatten().copied().find(|u| up(u));
            d.verb(app, turned.expect("one to turn"), DuelVerb::Position, Aim::default());
        }
        if let Some(side) = self.arg("duel-select") {
            let seat = i32::from(side == "far");
            let s = state(d);
            let first = s.seat(seat).expect("a seat").monsters.iter().flatten().copied().next();
            show_verbs(d, first.or_else(|| hand(d, seat).first().copied()).expect("a card"));
        }
    }

    fn picked(&self, app: &mut App, d: &mut Duels) {
        let order = self.arg("duel-order");
        if !self.flag("duel-multi") && order.is_none() {
            return;
        }
        d.bottom = 0;
        let up = Some(CardPosition::FaceUpAtk);
        let gone: Vec<DuelAction> = pile(d, 0, PileKind::Deck)
            .into_iter()
            .take(2)
            .map(|uid| to_pile(uid, PileKind::Banished, up, "banish"))
            .collect();
        d.act(app, &gone, Some(0));
        let (gy, ban) = (pile(d, 0, PileKind::Gy), pile(d, 0, PileKind::Banished));
        for uid in [gy.first(), ban.first(), gy.get(1), ban.get(1)].into_iter().flatten() {
            d.toggle_select(*uid);
        }
        let Some(to) = order else {
            d.open_pile(0, PileKind::Banished);
            return;
        };
        let three = [gy.first().copied(), ban.first().copied(), hand(d, 0).first().copied()];
        d.clear_selection();
        for uid in three.into_iter().flatten() {
            d.toggle_select(uid);
        }
        d.verb_all(app, if to == "bottom" { DuelVerb::DeckBottom } else { DuelVerb::DeckTop }, None);
        d.order_move(1, None);
    }

    fn by_keys(&self, app: &mut App, d: &mut Duels) {
        if let Some(link) = self.arg("duel-chain-focus") {
            d.bottom = 0;
            for uid in [hand(d, 0).first().copied(), controlled(d, 0)].into_iter().flatten() {
                d.act(app, &[chain(0, uid, Vec::new())], Some(0));
            }
            let n = state(d).chain.len();
            let link = link.parse::<usize>().map_or(n - 1, |l| (l - 1).min(n - 1));
            d.focus_on(app, Some(FocusSlot::Link(i32::try_from(link).expect("a few links"))));
            if self.flag("duel-chain-menu") {
                (d.chain_menu, d.chain_cursor) = (Some(link), 0);
            }
        }
        if let Some(at) = self.arg("duel-focus") {
            let s = state(d);
            let shape = Shape { two_sided: app.settings().duel.two_sided, ..Shape::default() };
            let cells = duel_focus::cells(&s, d.bottom, &shape).expect("cells");
            let slot = cells.iter().map(|c| c.slot).find(|slot| duel_focus::label(*slot, d.bottom) == at);
            d.focus_on(app, Some(slot.expect("a place of that name")));
            if self.flag("duel-focus-menu") {
                let uid = d.focus_uid(app).expect("a card there");
                show_verbs(d, uid);
                d.verb_cursor = Some(1);
            }
        }
    }
}

fn show_verbs(d: &mut Duels, uid: i32) {
    d.inspected = Some(uid);
    d.selection = vec![uid];
    d.show_verbs(true);
}

/// `studioNet`: a table of two devices with no network under it.
fn networked(app: &App, d: &mut Duels, how: &str) {
    if how == "guest" {
        return guested(app, d);
    }
    d.net.role = Some(if how == "join" { Role::Guest } else { Role::Host });
    match how {
        "host" => {
            d.net.code = Some("K7Q2-M9XA-3FBCP".into());
            d.net.status = Some("Waiting for someone to join".into());
        }
        "join" => d.net.status = Some("Joining\u{2026}".into()),
        _ => {
            d.net.peer = Some("Robin".into());
            d.net.status = Some("Playing Robin over the network".into());
            let mut game = d.game.clone().expect("a duel");
            let mut state = (*game.state).clone();
            let entry = i32::try_from(game.cursor).expect("a few") - 1;
            state.window = Some(ResponseWindow { opener: 0, responder: 1, entry, what: String::new() });
            state.proposal = None;
            game.state = state.into();
            d.game = Some(game);
            d.net.asked = (how == "asked").then_some(1);
        }
    }
}

/// `studioAiDialog`: "Ai and combos" with Ai on, its seat played by `player`.
fn at_the_table(framed: &mut Framed, player: &str) {
    framed.app.update_settings(|s| {
        s.ai.enabled = true;
        s.duel.ai_player = player.into();
    });
    framed.press("duel:bar:table");
    settle(framed);
    let menu = framed.app.menu.as_ref().expect("the table's menu");
    let row = menu.rows.iter().find(|row| row.entry.label == "Ai and combos\u{2026}").expect("its row");
    let name = format!("menu:{}:{}", menu.name, row.key);
    framed.press(&name);
    settle(framed);
}

/// `studioGuest`: the duel as the guest's seat is sent it, its own view and nothing else.
pub fn guested(app: &App, d: &mut Duels) {
    let g = d.game.clone().expect("a duel");
    let sent = duel_host::update(&g, Some(1), 0, g.header.seed, &d.pool(app), None).expect("a view");
    d.net.role = Some(Role::Guest);
    d.net.remote = Some(duel_mirror::game(&sent.view, &g.header).expect("a table"));
    d.net.lines = sent.lines;
    d.net.remote_waiting = Some(1);
    d.net.peer = Some("Robin".into());
    d.net.status = Some("Playing Robin over the network".into());
    d.bottom = 1;
}

/// `--duel-search`: the first turn ended, and the second seat's played by the app's own search.
fn searched(framed: &mut Framed) {
    framed.app.update_settings(|s| {
        s.duel.ai_player = "search".into();
        s.duel.ai_plays = true;
        s.duel.ai_seat = 1;
        s.duel.ai_pace = 0;
    });
    framed.app.with(|d: &mut Duels, app| d.act(app, &[DuelAction::EndTurn], Some(0)));
    while framed.app.held::<Duels>().is_some_and(|d| state(d).active == 1 || d.search.busy()) {
        framed.dispatch(Input::Tick);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    settle(framed);
    for frame in 1..=GLIDES / 16 {
        framed.dispatch_at(Input::Tick, 5_000 + frame * 16);
    }
}

/// `studioRecords`: finished duels against two people at several settings, and Ai against itself by its models and decks.
fn tallied(framed: &mut Framed) {
    let root = framed.app.folder.clone().expect("a folder");
    root.create_dir("duel/records").expect("a folder");
    let mut n = 0;
    let mut keep = |kind: &str, rest: String| {
        let text = format!(
            r#"{{"id": "studio-{kind}{n}", "duel": "studio-{kind}{n}", "ended": {}, {rest}}}"#,
            1_760_000_000_000_i64 + n
        );
        root.write(&format!("duel/records/studio-{kind}{n}.json"), text.as_bytes()).expect("written");
        n += 1;
    };
    let won = |winner: Option<i32>| winner.map_or("null".to_string(), |w| w.to_string());
    let mut table = |person: &str, winner: Option<i32>, first: i32, ai: &str, eyes: &str, net: bool| {
        let player = if net { "guest" } else { "person" };
        keep(
            "d",
            format!(
                r#""first": {first}, "firstBy": "roll", "winner": {}, "turns": 7, "net": {net}, "eyes": {eyes}, "ai": {{"moves": 30, {ai}}},
                "seats": [{{"name": "{person}", "deckId": "lab", "deckName": "Paper Comet", "player": "{player}"}},
                    {{"name": "Ai", "deckId": "k9", "deckName": "Tin Harbour", "player": "ai"}}]"#,
                won(winner)
            ),
        );
    };
    for (winner, first) in [(Some(1), 1), (Some(1), 0), (Some(0), 0), (None, 1), (Some(1), 0)] {
        table("Robin", winner, first, r#""knows": "self""#, r#""seat""#, false);
    }
    table("Robin", Some(1), 1, r#""knows": "auto", "peeks": 2"#, r#""all""#, false);
    table("Robin", Some(0), 0, r#""knows": "auto", "peeks": 1"#, r#""all""#, false);
    table("Sam", Some(0), 1, r#""knows": "self""#, "null", true);
    let mut met = |winner: Option<i32>, first: i32, a: (&str, &str), b: (&str, &str)| {
        let seat = |(model, deck): (&str, &str)| {
            format!(r#"{{"name": "{model}", "deckName": "{deck}", "player": "ai", "model": "{model}"}}"#)
        };
        keep(
            "m",
            format!(
                r#""first": {first}, "firstBy": "roll", "winner": {}, "turns": 9, "kind": "ai-vs-ai", "seats": [{}, {}]"#,
                won(winner),
                seat(a),
                seat(b)
            ),
        );
    };
    let (one, two) = (("model-one", "Paper Comet"), ("model-two", "Tin Harbour"));
    met(Some(0), 0, one, two);
    met(Some(1), 1, two, one);
    met(Some(1), 1, one, two);
    met(None, 0, one, two);
    met(Some(0), 0, one, two);
    met(Some(1), 1, one, ("model-one", "Glass Orchard"));
}

/// `studioSolve`: the second seat's first turn solved, and its line opened and stood at its end.
fn solved(framed: &mut Framed, replay: bool) {
    framed.app.with(|d: &mut Duels, app| {
        d.act(app, &[DuelAction::EndTurn], Some(0));
        d.act(app, &[DuelAction::Phase(action::Phase { phase: DuelPhase::Main1 })], Some(1));
        d.bottom = 1;
    });
    framed.run(DeskAction::DuelSolve);
    while framed.app.held::<Duels>().is_some_and(|d| d.solver.running()) {
        std::thread::sleep(std::time::Duration::from_millis(5));
        framed.dispatch(Input::Tick);
    }
    if replay {
        framed.press("duel:solve:play");
        framed.app.with(|d: &mut Duels, _| d.seek(usize::MAX));
    }
    settle(framed);
    for frame in 1..=GLIDES / 16 {
        framed.dispatch_at(Input::Tick, 5_000 + frame * 16);
    }
}

/// When the studio's library was opened: it dates its replays by the wall's clock.
fn shot() -> i64 {
    1_798_029_240_000
}

/// `--duel-replay` and `studioReview`: the duel kept and stood halfway, a note there, and a made-up review of it; or the
/// library over it, with the months before.
fn replayed(framed: &mut Framed, review: Option<&str>) {
    let root = framed.app.folder.clone().expect("a folder");
    for folder in ["duel/replays", "duel/coach"] {
        root.create_dir(folder).expect("a folder");
    }
    let mut game = framed.app.held::<Duels>().and_then(|d| d.game.clone()).expect("a duel");
    let at = game.cursor / 2;
    let taught = review == Some("teach");
    if taught {
        framed.app.update_settings(|s| s.ai.enabled = true);
        for seat in &mut game.header.seats {
            (seat.deck_id, seat.deck_name) = (Some("far".into()), "Tin Harbour".into());
        }
    }
    // The first of the two in the studio's picture, so the later by a millisecond: two of one moment stand in the order the
    // disk lists them, which is each machine's own.
    let text = DuelCodec::encode(&game.record("Studio duel", None, None, shot() + 1)).expect("a record");
    root.write("duel/replays/studio.json", text.as_bytes()).expect("written");
    let keep = |name: &str, played: i64, decisions: &[String]| {
        let text = format!(
            r#"{{"replay": "{name}", "version": "search-v0", "played": {played}, "decisions": [{}]}}"#,
            decisions.join(", ")
        );
        root.write(&format!("duel/coach/{name}.json"), text.as_bytes()).expect("written");
    };
    if review.is_some() {
        keep("studio", 1_790_000_000_000, &made_up(&game, at, taught));
    }
    let library = review == Some("library");
    if library {
        for (k, (n, bad)) in [(9, 2), (14, 4), (22, 4), (18, 2), (25, 2), (31, 2)].into_iter().enumerate() {
            let one = |i: i32| {
                let mark = if i < bad { r#", "mark": "MISTAKE""# } else { "" };
                format!(r#"{{"at": {i}, "seat": 0, "by": "person"{mark}}}"#)
            };
            let played = 1_774_000_000_000 + i64::try_from(k).expect("a few") * 2_629_800_000;
            keep(&format!("old{k}"), played, &(0..n).map(one).collect::<Vec<_>>());
        }
    }
    framed.app.with(|d: &mut Duels, app| {
        d.clock = shot;
        assert!(d.open_replay("studio", Some(at)));
        d.annotate("A trap here would have stopped the whole line");
        if library {
            assert!(d.save_replay(app, "Studio duel"));
        }
    });
    settle(framed);
    for frame in 1..=GLIDES / 16 {
        framed.dispatch_at(Input::Tick, 5_000 + frame * 16);
    }
    if library {
        framed.app.go(PageId::Duel, Some("replays".into()));
        framed.dispatch(Input::Tick);
        settle(framed);
    }
}

/// Every decision of `game` judged, one in two of them marked, and the last before `at` a blunder; those of the far seat Ai's
/// where they are to be `taught`.
fn made_up(game: &DuelGame, at: usize, taught: bool) -> Vec<String> {
    let marks = [("BLUNDER", 38.6), ("", 1.4), ("MISTAKE", 11.2), ("", 1.4), ("INACCURACY", 6.0), ("", 1.4)];
    let decided = decisions::of(game);
    let last = decided.iter().rposition(|d| d.at < at);
    let judged = decided.iter().zip(marks.into_iter().cycle()).enumerate().map(|(k, (d, mark))| {
        let (mark, drop) = if Some(k) == last { ("BLUNDER", 38.6) } else { mark };
        let better = if mark.is_empty() {
            r#""best": "End the turn""#.to_string()
        } else {
            let line = r#"["Battle Phase", "Example Knight attacks directly", "End Phase"]"#;
            format!(r#""best": "Battle Phase", "line": {line}, "mark": "{mark}""#)
        };
        let by = if taught && d.seat == 1 { "ai" } else { "person" };
        let known = if taught { r#""knows": "self", "turn": 1, "phase": "Main 1", "# } else { "" };
        format!(
            r#"{{"at": {}, "seat": {}, "by": "{by}", {known}"played": "End the turn", "drop": {drop}, "worlds": 8, {better}}}"#,
            d.at, d.seat
        )
    });
    judged.collect()
}
