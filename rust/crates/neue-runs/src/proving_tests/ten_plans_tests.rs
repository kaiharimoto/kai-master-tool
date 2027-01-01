//! Ten nights that change one siding plan, and a person who answers twice, late, after the app was closed and on another device, and who sides by
//! hand in between. The plan moves by their yes, by that taken back, and by hand, and by nothing else; and what they said no to is asked no more.

use neue_core::ai::questions::asking::{self, Here};
use neue_core::ai::questions::siding::{self, KIND};
use neue_core::model::deck::Deck;
use neue_core::siding::deck_siding::{SidePlan, Turn};
use neue_pages::webs::{self, Webs};

use super::ten_nights_tests::Dice;
use super::*;

const FOE: &str = "The made-up foe";
/// What goes out in the plans, and what comes in.
const OUT: [&str; 5] = ["Made-up Harbour", "Made-up Moth", "Made-up Lantern", "Made-up Hinge", "Made-up Heron"];
const IN: &str = "Made-up River";

struct Evening {
    room: Room,
    there: Tray,
    dice: Dice,
    late: Option<[f32; 4]>,
    /// When something was pressed last.
    last: Instant,
    /// The cards the person said no to in place of a plan, by the plan that was wanted.
    noes: Vec<SidePlan>,
    told: Vec<String>,
}

fn id(name: &str) -> CardId {
    let at = OUT.iter().chain([&IN]).position(|n| *n == name).expect("one of them");
    CardId(i32::try_from(at).expect("few") + 1)
}

/// The app as it is opened: the cards, and the deck `kept` in the library and in the Builder.
fn deck(room: &mut Room, kept: &StoredDeck) {
    let all = (1..).zip(OUT.iter().chain([&IN])).map(|(n, name)| card(n, name, "Draw 1 card."));
    let app = &mut room.host.app;
    app.builder.cards = Arc::new(CardIndex::build(all.collect()));
    decks::put(app.library.as_deref().expect("a library"), kept).expect("saved");
    assert!(neue_pages::library::step_to(app, DECK), "it opens");
}

/// The deck before the first night.
fn new() -> StoredDeck {
    let deck = Deck { main: (0..40).map(|n| CardId(1 + n % 5)).collect(), side: vec![id(IN); 3], ..Deck::default() };
    let (id, name, notes) = (DECK.to_string(), "Lanterns".to_string(), String::new());
    StoredDeck { entry: DeckEntry { id, name, deck, created_at: 1, updated_at: 1, notes }, extended: None }
}

/// What the scripted model does with the person's "PLAN n, why".
fn plans(body: &str) -> Says {
    let last = &body[body.rfind("PLAN ").unwrap_or(0)..];
    if last.contains("\"role\":\"tool\"") || !last.starts_with("PLAN ") {
        return Says::Words("There.");
    }
    let n: usize = last[5..6].parse().expect("a number");
    let why = last[8..].split('.').next().unwrap_or_default();
    let input = format!(
        r#"{{"deck_id":"{DECK}","against":"{FOE}","turn":"second","out":["{}"],"in":["{IN}"],"why":"{why}."}}"#,
        OUT[n]
    );
    Says::Calls("set_siding_plan", Box::leak(input.into_boxed_str()))
}

impl Evening {
    fn new(seed: u64) -> Self {
        let (mut room, _) = Room::new(plans);
        // Its show has been seen: it would break in by the clock.
        room.host.app.update_settings(|s| s.ai.takeover = "seen".into());
        deck(&mut room, &new());
        let (there, dice) = (Tray::of(DECK), Dice(seed));
        Self { room, there, dice, late: None, last: Instant::now(), noes: Vec::new(), told: Vec::new() }
    }

    fn notes(&mut self, what: impl Into<String>) {
        self.told.push(what.into());
        if std::env::var_os("NEUE_NIGHTS_TOLD").is_some() {
            println!("{}", self.told.last().expect("one"));
        }
    }

    /// The plan as the deck is kept.
    fn stands(&mut self) -> SidePlan {
        self.room
            .host
            .app
            .with(|webs: &mut Webs, app| {
                let stored = webs.as_kept(app, DECK).expect("it is kept");
                webs::siding_of(app, &stored).against(None, Some(FOE)).map(|m| m.plan(Turn::Second).clone())
            })
            .unwrap_or_default()
    }

    /// Ai wants a plan, in this conversation or in another.
    fn wants(&mut self, night: usize) {
        if self.dice.roll(3) == 0 {
            neue_pages::ai::hands::new_chat(&mut self.room.host.app);
        }
        let n = self.dice.roll(OUT.len());
        let was = self.stands();
        let next = SidePlan { out: vec![id(OUT[n])], into: vec![id(IN)], ..SidePlan::default() };
        let open = trays(&self.room).open().len();
        self.room.says(&format!("PLAN {n}, Night {night}."));
        self.room.answered();
        on_show(&mut self.room);
        self.notes(format!("night {night}: {} out is wanted", OUT[n]));
        let is = self.stands();
        if was.out.is_empty() && was.into.is_empty() {
            assert_eq!(is.out, next.out, "where none stands it is written: {:#?}", self.told);
            return;
        }
        assert_eq!(is, was, "nobody said yes: {:#?}", self.told);
        // Where those moves stand already, by another device's hand, another reason for them is a matter of its own.
        if was.out != next.out && self.noes.iter().any(|no| (&no.out, &no.into) == (&next.out, &next.into)) {
            assert!(trays(&self.room).open().len() <= open, "they said no to it: {:#?}", self.told);
        }
    }

    /// The person's own hand, which the tray hears of, or a sync, of which it does not.
    fn by_hand(&mut self) {
        let heard = self.dice.roll(2) == 0;
        let n = self.dice.roll(OUT.len());
        let mut next = self.stands();
        if next.out.is_empty() || next.out == [id(OUT[n])] {
            return;
        }
        if heard {
            self.closes();
            self.room.host.app.with(|webs: &mut Webs, app| webs.side(app, DECK, None));
            on_show(&mut self.room);
            self.room.host.app.with(|webs: &mut Webs, _| webs.editor.turn = Turn::Second);
            on_show(&mut self.room);
            press(&mut self.room, &format!("siding:out:1:{}:0", next.out[0].0));
            press(&mut self.room, &format!("siding:card:main:{n}"));
        } else {
            next.out = vec![id(OUT[n])];
            self.room.host.app.with(|webs: &mut Webs, app| {
                let stored = webs.as_kept(app, DECK).expect("it is kept");
                let siding = webs::siding_of(app, &stored);
                let matchup = siding.against(None, Some(FOE)).expect("there").clone().with_plan(Turn::Second, next);
                webs.save_siding(app, DECK, &siding.with_matchup(matchup)).expect("saved");
            });
        }
        self.notes(format!("{}: {} out", if heard { "by hand" } else { "by a sync" }, OUT[n]));
        assert_eq!(self.stands().out, [id(OUT[n])], "{:#?}", self.told);
    }

    fn closes(&mut self) {
        if names(&mut self.room).iter().any(|n| n == "tray:close") {
            press(&mut self.room, "tray:close");
            on_show(&mut self.room);
        }
        // What it left said stands over the plan for a while.
        if names(&mut self.room).iter().any(|n| n == "shell:note-away") {
            press(&mut self.room, "shell:note-away");
            on_show(&mut self.room);
        }
    }

    /// The other device hears of the questions, and answers one of them there.
    fn syncs(&mut self) {
        let was = self.stands();
        let both = tray::join(&trays(&self.room), &self.there);
        assert_eq!(both, tray::join(&self.there, &trays(&self.room)));
        self.there = both;
        let open: Vec<_> = self.there.open().into_iter().cloned().collect();
        if !open.is_empty() && self.dice.roll(2) == 0 {
            let q = &open[self.dice.roll(open.len())];
            let (yes, here) = (self.dice.roll(2) == 0, Here { now: crate::talk::now(), on: "Another", via: "desk" });
            self.there = asking::answer(&self.there, &q.id, &q.print(), yes, "", &here).expect("it waits");
            self.notes(format!("there: {} to {}", if yes { "yes" } else { "no" }, q.why));
        }
        put(&self.room, &tray_file(), &tray::encode(&self.there).expect("written"));
        self.notes("synced");
        on_show(&mut self.room);
        assert_eq!(self.stands(), was, "a sync sets nothing going: {:#?}", self.told);
    }

    fn restarts(&mut self) {
        let was = self.stands();
        // The deck with its plans is in the library, which a room that is cut does not bring along.
        let kept = self.room.host.app.with(|webs: &mut Webs, app| webs.as_kept(app, DECK)).expect("it is kept");
        self.room = self.room.cut();
        deck(&mut self.room, &kept);
        on_show(&mut self.room);
        self.late = None;
        self.notes("restarted");
        assert_eq!(self.stands(), was, "{:#?}", self.told);
    }

    /// One thing pressed in the tray: now, twice, or where it stood a while ago.
    fn answers(&mut self) {
        let in_it = |room: &mut Room| {
            on_show(room);
            let drawn = room.host.lay_out().expect("drawn");
            let all: Vec<(String, [f32; 4])> =
                drawn.placed.presses().into_iter().map(|(p, at)| (p.name.clone(), at)).collect();
            // *Never again* makes a rule, which is another test's.
            let other = |n: &str| n == "tray:why" || n.starts_with("tray:never:");
            all.into_iter()
                .filter(|(n, _)| (n == "shell:note" || n.starts_with("tray:")) && !other(n))
                .collect::<Vec<_>>()
        };
        let mut all = in_it(&mut self.room);
        if !all.iter().any(|(n, _)| n == "tray:close") {
            if trays(&self.room).all().next().is_none() {
                return;
            }
            let back = all.iter().find(|(n, _)| n == "shell:note").cloned();
            if let Some((name, at)) = back.filter(|_| self.dice.roll(2) == 0) {
                return self.pressed(&name, at);
            }
            if names(&mut self.room).iter().any(|n| n == "ai:tray") {
                press(&mut self.room, "ai:tray");
            } else {
                press(&mut self.room, "ai:more");
                press(&mut self.room, "ai:directory:find");
                self.room.host.dispatch(neue_pages::desk::Input::Typed("waiting tray"));
                press(&mut self.room, "ai:directory:row:");
            }
            all = in_it(&mut self.room);
        }
        let does: Vec<_> = all
            .iter()
            .filter(|(n, _)| ["tray:yes:", "tray:no:", "tray:back:", "tray:do:"].iter().any(|b| n.starts_with(b)))
            .cloned()
            .collect();
        let from = if does.is_empty() || self.dice.roll(3) == 0 { &all } else { &does };
        let (name, at) = from[self.dice.roll(from.len())].clone();
        let how = self.dice.roll(6);
        let at = match (how, self.late.take()) {
            (0, _) => return self.late = Some(at),
            (1, Some(late)) => late,
            _ => at,
        };
        // What stands under the hand now, which a late press does not know.
        let name =
            all.iter().rfind(|(_, r)| r.map(f32::to_bits) == at.map(f32::to_bits)).map_or(name, |(n, _)| n.clone());
        // The second click of two on Close falls on the page under it (r67c's handoff page).
        rests(&mut self.last);
        for _ in 0..=usize::from(how == 2 && name != "tray:close") {
            self.pressed(&name, at);
        }
    }

    /// `name` pressed at `at`, and the plan held to what that may do.
    fn pressed(&mut self, name: &str, at: [f32; 4]) {
        let (was, before) = (self.stands(), trays(&self.room));
        self.room.click(at);
        self.room.ticks(3);
        on_show(&mut self.room);
        self.notes(name.split('/').next().unwrap_or_default());
        let (is, tray) = (self.stands(), trays(&self.room));
        // Whatever was pressed: each plan that came of it is one that a question, whose answer moved by this press, tells of.
        let moved: Vec<&Question> = tray
            .all()
            .filter(|q| before.get(&q.id).is_none_or(|b| b.events.len() != q.events.len()))
            .filter(|q| q.does.as_ref().is_some_and(|d| d.kind == KIND))
            .collect();
        for q in &moved {
            let deed = q.does.as_ref().expect("there");
            let [wanted, stood] = [&deed.data, &deed.was].map(|text| siding::read(text).expect("read").plan());
            // A no to another reason for the same moves is none to the moves.
            if (&wanted.out, &wanted.into) == (&stood.out, &stood.into) {
                continue;
            }
            if tray.state(q) == State::No && before.get(&q.id).is_none_or(|b| b.state() != State::No) {
                self.noes.push(wanted);
            } else if tray.state(q) != State::No {
                self.noes.retain(|no| (&no.out, &no.into) != (&wanted.out, &wanted.into));
            }
        }
        if is == was {
            return;
        }
        let same = |a: &SidePlan, b: &SidePlan| (&a.out, &a.into) == (&b.out, &b.into);
        let allowed = moved.iter().any(|q| {
            let deed = q.does.as_ref().expect("there");
            let (next, stood) = (siding::read(&deed.data).expect("read"), siding::read(&deed.was).expect("read"));
            match tray.state(q) {
                State::Yes => same(&is, &next.plan()) && same(&was, &stood.plan()),
                // What this device did for a yes that stands no more is undone, by *Take it back* or by *Undo it here* afterwards.
                State::No | State::Open | State::Dropped => same(&is, &stood.plan()) && same(&was, &next.plan()),
            }
        });
        assert!(allowed, "{name} made {was:?} {is:?}: {:#?}", self.told);
    }
}

fn ten_nights(seed: u64) {
    let mut e = Evening::new(seed);
    for night in 0..10 {
        e.wants(night);
        for _ in 0..9 {
            match e.dice.roll(12) {
                0 => e.restarts(),
                1 => e.syncs(),
                2 => e.by_hand(),
                3 => e.wants(night),
                _ => e.answers(),
            }
        }
    }
    if std::env::var_os("NEUE_NIGHTS_TOLD").is_some() {
        println!("{:#?}", e.told);
    }
}

#[test]
fn ten_nights_over_one_siding_plan_move_it_by_the_persons_word_alone() {
    let of = |name: &str, or| std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(or);
    let first: u64 = of("NEUE_NIGHTS", 1);
    for seed in first..first + of("NEUE_NIGHTS_MANY", 2) {
        println!("seed {seed}");
        ten_nights(seed);
    }
}
