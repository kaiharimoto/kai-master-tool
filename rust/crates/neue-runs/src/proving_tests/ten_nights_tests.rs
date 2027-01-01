//! Ten nights of swarms beside what Ai asks itself, and a person who presses twice, late, and after the app was closed, on two devices. After every
//! step the guide, the swarms' reviews and the tray say the same, and nothing that was said is undone by a press that came too late.

use neue_core::ai::questions::asking::{self, Ask, Held, Here};
use neue_core::ai::questions::telling;
use neue_core::ai::questions::tray::{self, Asker, State, Tray};
use neue_core::ai::remote::remote_messages::Decide;

use neue_pages::desk::Input;

use super::*;

/// What the person presses of it: in the tray, and under what waits in the directory.
const PRESSES: [&str; 4] = ["tray:", "shell:note", "ai:crew:keep:", "ai:crew:undo:"];
const ANSWERS: [&str; 7] =
    ["tray:yes:", "tray:no:", "tray:back:", "shell:note", "tray:out:", "ai:crew:keep:", "ai:crew:undo:"];
const NIGHTS: [&str; 10] = ["n0", "n1", "n2", "n3", "n4", "n5", "n6", "n7", "n8", "n9"];

/// What Ai asks itself each night, none like another.
const CLAIMS: [&str; 10] = [
    "A second Moth opens more hands",
    "Going second wants the hinge removed",
    "Forty cards beat forty-two",
    "The third game is lost on time",
    "Your notes on lanterns are stale",
    "Draw engines cost too much tempo",
    "No event before March needs siding",
    "Practise resolving chains backwards",
    "Opponents bait with harbours",
    "Extra monsters sit unused",
];

/// Numbers in an order of their own, the same for the same seed.
pub(super) struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, of: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % of as u64).expect("small")
    }
}

/// Where a night writes, and in which deck's tray it is asked about.
#[derive(Clone, Copy)]
struct Place {
    file: &'static str,
    resource: &'static str,
    deck: &'static str,
}

const OF_THE_DECK: Place = Place { file: GUIDE, resource: "guide:deck-1", deck: DECK };
/// What Ai notes of a web is of no one deck: it is asked about in the tray of none, and nothing of it is proved.
const OF_A_WEB: Place = Place { file: "ai/webs/w-1.md", resource: "web:w-1", deck: "" };

impl Place {
    fn tray(self) -> String {
        format!("ai/{}", tray::path(self.deck))
    }
}

/// What the person has before them.
struct Evening {
    place: Place,
    room: Room,
    /// The other device's tray.
    there: Tray,
    dice: Dice,
    /// Where something stood that they meant to press a while ago.
    late: Option<(String, [f32; 4])>,
    /// When something was pressed last.
    last: Instant,
    /// A letter that a phone signed and that has not come yet.
    letter: Option<Decide>,
    told: Vec<String>,
    /// What they wrote into the guide themselves, and what they took out of it by hand.
    mine: Vec<String>,
    struck: Vec<String>,
    /// What was taken out of a run after the person had kept another line in its place. Left as it is (r67c's handoff page): with their yes to that one
    /// taken back too, the older line stands in the guide again.
    under_a_yes: Vec<String>,
}

fn texts() -> Vec<String> {
    (0..90).map(|n| format!("Line {n} of it.")).collect()
}

fn cards() -> Arc<CardIndex> {
    let long = texts().join("\n");
    Arc::new(CardIndex::build(vec![card(1, "Made-up Harbour", &long), card(2, "Made-up Moth", "Banish 1 card.")]))
}

/// The line `n` of the card, as an agent quotes it.
fn quote(n: usize) -> String {
    format!("Made-up Harbour: \u{201c}{}\u{201d}", texts()[n])
}

/// The prose of a night, none like another.
fn prose(night: usize, n: usize) -> String {
    let words = ["amber", "birch", "cedar", "dune", "ember", "fern", "grove", "heath", "inlet", "jetty"];
    format!(
        "In the {} the {} goes before the {}.",
        words[night],
        words[(night + n + 3) % 10],
        words[(night * 3 + n) % 10]
    )
}

fn same_as_opened(room: &mut Room) {
    opens(room, 3);
    room.host.app.builder.cards = cards();
}

impl Evening {
    fn new(seed: u64, place: Place) -> Self {
        let mut room = room();
        same_as_opened(&mut room);
        Self {
            room,
            there: Tray::of(place.deck),
            place,
            dice: Dice(seed),
            late: None,
            last: Instant::now(),
            letter: None,
            told: Vec::new(),
            mine: Vec::new(),
            struck: Vec::new(),
            under_a_yes: Vec::new(),
        }
    }

    fn tray(&self) -> Tray {
        tray::read(&read(&self.room, &self.place.tray())).unwrap_or_else(|| Tray::of(self.place.deck))
    }

    /// `entries` put to what stands there, as one write of `crew`.
    fn writes(&self, crew: &'static str, entries: &[&str]) {
        if self.place.file == GUIDE {
            return writes(&self.room, crew, entries);
        }
        let reviews = self.room.runs.crews().reviews();
        let before = reviews.snapshot("memory", &[self.place.resource.to_string()]).expect("read");
        let text = entries.iter().map(|e| format!("- {e}\n")).collect::<Vec<_>>().concat();
        put(&self.room, self.place.file, &format!("{}{text}", read(&self.room, self.place.file)));
        let by = Writer { crew, ..WORKER };
        reviews.wrote(by, ("memory", "Wrote what the page says"), &before, None, hour()).expect("put down");
    }

    fn notes(&mut self, what: impl Into<String>) {
        self.told.push(what.into());
    }

    /// A swarm's night: some that the app proves, some prose, and a question of Ai's own.
    fn night(&mut self, n: usize) {
        let crew = NIGHTS[n];
        let outside = self.room.runs.crews().reviews().outside();
        outside.begun_here(crew).expect("marked");
        outside.taint(crew, "t1", &["web_fetch a page".to_string()]).expect("kept");
        let proved = self.dice.roll(4);
        let quotes: Vec<String> = (n * 9..n * 9 + proved).map(quote).collect();
        let mut all: Vec<&str> = quotes.iter().map(String::as_str).collect();
        let words: Vec<String> = (0..=self.dice.roll(3)).map(|k| prose(n, k)).collect();
        all.push(&words[0]);
        self.writes(crew, &all);
        for w in &words[1..] {
            self.writes(crew, &[w]);
        }
        let ask = Ask {
            claim: CLAIMS[n].into(),
            why: "It lost.".into(),
            pro: Vec::new(),
            con: Vec::new(),
            changes: "The test is set.".into(),
            does: None,
            by: Asker { who: "crew".into(), run: crew.into(), task: "t1".into() },
            outside: Vec::new(),
            unlike: String::new(),
        };
        self.notes(format!("night {n}: {proved} proved, {} prose", words.len()));
        for _ in 0..4 {
            on_show(&mut self.room);
        }
        let was = self.tray();
        if let Held::New(next, _) = asking::hold(&was, &ask, now()) {
            put(&self.room, &self.place.tray(), &tray::encode(&next).expect("written"));
        }
    }

    /// What was taken out written once more by another run, or more by the run it was taken out of: neither goes in by itself.
    fn again(&mut self, n: usize) {
        let writes = self.all_writes();
        let out: Vec<_> = writes.iter().filter(|(_, w)| proven_alone::taken_back(w)).collect();
        if out.is_empty() {
            return;
        }
        let guide = read(&self.room, self.place.file);
        let (of, w) = out[self.dice.roll(out.len())];
        let (crew, entry) = if self.dice.roll(2) == 0 {
            (NIGHTS[n], w.added[0].clone())
        } else {
            let at = NIGHTS.iter().position(|n| n == of).expect("a night");
            (*of, quote(at * 9 + 4 + self.dice.roll(5)))
        };
        if guide.contains(&entry) || writes.iter().any(|(_, w)| w.state != UNDONE && w.added.contains(&entry)) {
            return;
        }
        self.notes(format!("{crew} writes {entry}"));
        self.writes(crew, &[&entry]);
        for _ in 0..4 {
            on_show(&mut self.room);
        }
        let all = self.all_writes();
        let now = all.iter().rfind(|(run, w)| *run == crew && w.added.contains(&entry)).expect("written");
        assert!(now.1.pending(), "{entry} went in by itself: {:#?}", self.told);
    }

    /// A line of an earlier night with another in its place, written by this one or by the night before once more.
    fn changes(&mut self, n: usize) {
        let guide = read(&self.room, self.place.file);
        let lines: Vec<&str> =
            guide.lines().filter(|l| !l.starts_with("- Mine ")).filter_map(|l| l.strip_prefix("- ")).collect();
        if lines.is_empty() {
            return;
        }
        let was = lines[self.dice.roll(lines.len())];
        let crew = NIGHTS[n - self.dice.roll(2).min(n)];
        let is = format!("{} instead, night {n}.", ["Hold it", "Set it", "Side it"][self.dice.roll(3)]);
        let reviews = self.room.runs.crews().reviews();
        let before = reviews.snapshot("memory", &[self.place.resource.to_string()]).expect("read");
        put(&self.room, self.place.file, &guide.replace(&format!("- {was}\n"), &format!("- {is}\n")));
        reviews
            .wrote(Writer { crew, ..WORKER }, ("memory", "Wrote what the page says"), &before, None, hour())
            .expect("put down");
        self.notes(format!("{crew} puts {is} in place of {was}"));
        for _ in 0..4 {
            on_show(&mut self.room);
        }
    }

    /// The two devices meet.
    fn syncs(&mut self) {
        let both = tray::join(&self.tray(), &self.there);
        assert_eq!(both, tray::join(&self.there, &self.tray()), "{:#?}", self.told);
        put(&self.room, &self.place.tray(), &tray::encode(&both).expect("written"));
        self.there = both;
        self.notes("synced");
    }

    /// Something said on the other device, to what stands there.
    fn there(&mut self) {
        let own: Vec<_> = self.there.all().filter(|q| q.does.is_none()).cloned().collect();
        if own.is_empty() {
            return;
        }
        let q = &own[self.dice.roll(own.len())];
        let here = Here { now: now(), on: "Another", via: "desk" };
        let (did, next) = match self.dice.roll(4) {
            0 => ("yes", asking::answer(&self.there, &q.id, &q.print(), true, "", &here)),
            1 => ("no", asking::answer(&self.there, &q.id, &q.print(), false, "", &here)),
            2 => ("back", asking::take_back(&self.there, &q.id, &here)),
            _ => ("later", asking::later(&self.there, &q.id, &here)),
        };
        if let Ok(next) = next {
            self.there = next;
            self.notes(format!("there: {did} to {}", q.claim));
        }
    }

    fn presses(&mut self) -> Vec<(String, [f32; 4])> {
        on_show(&mut self.room);
        let drawn = self.room.host.lay_out().expect("drawn");
        let all = drawn.placed.presses();
        all.into_iter()
            .filter(|(p, _)| PRESSES.iter().any(|b| p.name.starts_with(b)))
            .map(|(p, at)| (p.name.clone(), at))
            .collect()
    }

    fn clicks(&mut self, name: &str, at: [f32; 4], twice: bool) {
        self.notes(format!("{}{name}", if twice { "twice " } else { "" }));
        rests(&mut self.last);
        self.room.click(at);
        if twice {
            self.room.click(at);
        }
        self.room.ticks(3);
    }

    /// A line of their own in the guide, or one of a swarm's struck out of it.
    fn by_hand(&mut self) {
        let guide = read(&self.room, self.place.file);
        let of_a_swarm: Vec<&str> =
            guide.lines().filter(|l| !l.starts_with("- Mine ")).filter_map(|l| l.strip_prefix("- ")).collect();
        let strikes = self.dice.roll(3) == 0 && !of_a_swarm.is_empty();
        let next = if strikes {
            let out = of_a_swarm[self.dice.roll(of_a_swarm.len())].to_string();
            self.notes(format!("strikes out {out}"));
            let next = guide.replace(&format!("- {out}\n"), "");
            self.struck.push(out);
            next
        } else {
            let own = format!("Mine {}.", self.mine.len());
            self.notes(format!("writes {own}"));
            let next = if self.dice.roll(2) == 0 { format!("{guide}- {own}\n") } else { format!("- {own}\n{guide}") };
            self.mine.push(own);
            next
        };
        put(&self.room, self.place.file, &next);
    }

    /// By the line above the box where something waits, else by its row in the directory, which is found by typing.
    fn opens_the_tray(&mut self) {
        if names(&mut self.room).iter().any(|n| n == "ai:tray") {
            press(&mut self.room, "ai:tray");
            return self.notes("opens the tray");
        }
        press(&mut self.room, "ai:more");
        press(&mut self.room, "ai:directory:find");
        self.room.host.dispatch(Input::Typed("waiting tray"));
        press(&mut self.room, "ai:directory:row:");
        on_show(&mut self.room);
        self.notes("opens the tray by More");
        assert!(names(&mut self.room).iter().any(|n| n == "tray:close"), "{:#?}", names(&mut self.room));
    }

    /// One thing the person does at the desk.
    fn here(&mut self) {
        let all = self.presses();
        if !all.iter().any(|(name, _)| name == "tray:close") {
            // The last answer closed it, and its way back is in the note for a while.
            match all.iter().find(|(name, _)| name == "shell:note").cloned() {
                Some((name, at)) if self.dice.roll(2) == 0 => self.clicks(&name, at, false),
                _ => self.opens_the_tray(),
            }
            return;
        }
        // What answers is pressed more often than what only turns the page.
        let does: Vec<_> = all.iter().filter(|(n, _)| ANSWERS.iter().any(|b| n.starts_with(b))).cloned().collect();
        let from = if does.is_empty() || self.dice.roll(3) == 0 { &all } else { &does };
        let (name, at) = from[self.dice.roll(from.len())].clone();
        if name.starts_with("tray:why") {
            return;
        }
        match self.dice.roll(6) {
            // Meant now, pressed later, where something else may stand by then.
            0 => self.late = Some((name, at)),
            1 if self.late.is_some() => {
                let (name, at) = self.late.take().expect("there");
                self.clicks(&format!("late {name}"), at, false);
            }
            2 => self.clicks(&name, at, true),
            _ => self.clicks(&name, at, false),
        }
    }

    /// A phone signs for what it is shown, and its letter comes now, later, or twice.
    fn phone(&mut self) {
        if let Some(letter) = self.letter.take() {
            let said = neue_pages::remote::decided(&mut self.room.host.app, &letter, "phone-1");
            self.notes(format!("phone {} {}: {said:?}", letter.id, letter.yes));
            if self.dice.roll(2) == 0 {
                let again = neue_pages::remote::decided(&mut self.room.host.app, &letter, "phone-1");
                assert!(again.is_err(), "twice: {again:?} {:#?}", self.told);
            }
            return;
        }
        let asks = self.room.runs.phone_asks();
        if asks.is_empty() {
            return;
        }
        let a = &asks[self.dice.roll(asks.len())];
        let parts = telling::listed(a).unwrap_or_default();
        self.letter = Some(Decide {
            deck: self.place.deck.into(),
            id: a.question.as_ref().map_or_else(|| telling::SEVERAL.to_string(), |q| q.id.clone()),
            yes: self.dice.roll(2) == 0,
            why: String::new(),
            print: telling::print_ask(a).expect("whole"),
            approval: None,
            parts: parts.iter().map(|(id, print)| format!("{id}/{print}")).collect(),
        });
    }

    fn restarts(&mut self) {
        let next = self.room.cut();
        self.room = next;
        same_as_opened(&mut self.room);
        self.late = None;
        self.notes("restarted");
    }

    /// Whether a no to `w` has to wait.
    fn waits(&self, run: &str, w: &CrewWrite) -> bool {
        w.state != UNDONE && self.room.runs.crews().reviews().waits_for_later(run, w.n)
    }

    fn all_writes(&self) -> Vec<(&'static str, CrewWrite)> {
        let reviews = self.room.runs.crews().reviews();
        NIGHTS.iter().flat_map(|n| reviews.of(n).into_iter().map(move |w| (*n, w))).collect()
    }

    /// The guide, the reviews and the tray say the same.
    fn agree(&mut self) {
        for _ in 0..2 {
            on_show(&mut self.room);
        }
        let (guide, tray) = (read(&self.room, self.place.file), self.tray());
        let entries: Vec<&str> = guide.lines().filter_map(|l| l.strip_prefix("- ")).collect();
        for own in &self.mine {
            let n = entries.iter().filter(|e| *e == own).count();
            assert_eq!(n, 1, "{own} is the person's: {guide}\n{:#?}", self.told);
        }
        let writes = self.all_writes();
        let kept = |e: &String| writes.iter().any(|(_, w)| w.state == KEPT && w.removed.contains(e));
        let out = writes.iter().filter(|(_, w)| w.state == UNDONE).flat_map(|(_, w)| &w.added);
        self.under_a_yes.extend(out.filter(|e| kept(e)).cloned());
        for (of, w) in &writes {
            for entry in w.added.iter().filter(|e| !self.struck.contains(e) && !self.under_a_yes.contains(e)) {
                let n = entries.iter().filter(|e| *e == entry).count();
                // As the newest write that stands and speaks of it left it.
                let of_it = |w: &CrewWrite| w.state != UNDONE && (w.added.contains(entry) || w.removed.contains(entry));
                let last = writes.iter().map(|(_, w)| w).filter(|w| of_it(w)).max_by_key(|w| w.at);
                let there = usize::from(last.is_some_and(|w| w.added.contains(entry)));
                assert_eq!(n, there, "{of}/{} {} {entry}: {:#?}", w.n, w.state, self.told);
            }
        }
        for q in tray.all().filter(|q| q.does.is_some()) {
            let of = &q.does.as_ref().expect("there").of;
            let Some((run, w)) = writes.iter().find(|(run, w)| proven_alone::asked_of(run, w.n) == *of) else {
                panic!("{of} is asked about and written nowhere: {:#?}", self.told)
            };
            let right = match tray.state(q) {
                State::Yes => w.state == KEPT,
                State::No => w.state == UNDONE || self.waits(run, w),
                // Their yes was taken back, and a later write stands on it still.
                State::Open if w.state == KEPT => self.room.runs.crews().reviews().waits_for_later(run, w.n),
                State::Open => w.state == PENDING,
                State::Dropped => true,
            };
            assert!(right, "{of}: {:?} and {}: {:#?} {q:#?}", tray.state(q), w.state, self.told);
        }
        let said = |run: &str, w: &CrewWrite| {
            let of = proven_alone::asked_of(run, w.n);
            tray.all().any(|q| tray.state(q) == State::No && q.does.as_ref().is_some_and(|d| d.of == of))
        };
        let waiting = writes.iter().filter(|(of, w)| w.pending() && !said(of, w)).count();
        let kept = |q: &Question| {
            writes.iter().any(|(run, w)| {
                w.state == KEPT && q.does.as_ref().is_some_and(|d| d.of == proven_alone::asked_of(run, w.n))
            })
        };
        let open = tray.open().iter().filter(|q| q.does.is_some() && !kept(q)).count();
        assert_eq!(waiting, open, "each that waits is asked about once: {:#?}", self.told);
    }
}

fn now() -> i64 {
    crate::talk::now()
}

/// Ten nights by the numbers of `seed`.
fn ten_nights(seed: u64, place: Place) {
    let mut e = Evening::new(seed, place);
    for n in 0..NIGHTS.len() {
        e.night(n);
        e.agree();
        e.again(n);
        e.agree();
        if e.dice.roll(2) == 0 {
            e.changes(n);
            e.agree();
        }
        for _ in 0..8 {
            match e.dice.roll(14) {
                12 => e.by_hand(),
                0 => e.restarts(),
                1 => e.syncs(),
                2 | 3 => e.there(),
                4 | 5 => e.phone(),
                _ => e.here(),
            }
            e.agree();
        }
    }
    if std::env::var_os("NEUE_NIGHTS_TOLD").is_some() {
        println!("{:#?}", e.told);
        let of = |s: &str| e.all_writes().iter().filter(|(_, w)| w.state == s).count();
        println!("kept {}, undone {}, waiting {}", of(KEPT), of(UNDONE), of(PENDING));
    }
    e.syncs();
    let (here, there) = (e.tray(), &e.there);
    for q in here.all() {
        assert_eq!(here.state(q), there.state(there.get(&q.id).expect("there too")), "{:#?}", e.told);
    }
}

fn rounds(place: Place) {
    let of = |name: &str, or| std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(or);
    let first: u64 = of("NEUE_NIGHTS", 1);
    for seed in first..first + of("NEUE_NIGHTS_MANY", 3) {
        println!("seed {seed}");
        ten_nights(seed, place);
    }
}

#[test]
fn ten_nights_of_presses_twice_and_late_leave_guide_review_and_tray_agreed() {
    rounds(OF_THE_DECK);
}

#[test]
fn ten_nights_of_a_webs_notes_leave_them_agreed_too() {
    rounds(OF_A_WEB);
}
