//! Pictures that are here asked for again (B1580): by themselves, where [`crate::art_again`] says that a card's English one may have
//! taken their place, and by the person's own press.
//!
//! - **In their own time.** A thread of its own, at the library's pace and once everything somebody waits for is here: the
//!   pool is gone through at the start and once a day after. A press goes first.
//! - **On a phone's own network too**, as the small pictures of what is on screen are: nearly always an answer and no picture.
//! - **Little is sent.** The server is asked for what it changed since; by hand for what it has, so that a press is
//!   sure of its answer.
//! - **Both sizes.** The large one by itself only where the large pictures are wanted. Where they are not and one is here all the
//!   same, since its card was opened large, it goes as its small one is replaced, and comes anew when the card is next opened.
//! - **What is here is never lost to a try.** A new one is decoded before it is written, beside the old one and then in its place.
//!   The person's own pictures are other files, and none of this reads their folder.

use super::{
    AWAY, Arc, Art, Card, CardId, Condvar, Duration, FOLDER, FULL, Image, Instant, Library, Newer, PoisonError, State,
    VecDeque, at, faces, is_picture, kept_as, library, unkept,
};
use crate::art_again::{self, Looked};
use crate::own_art;
use crate::shell::App;

/// What was asked and when, beside the originals: this device's alone, as they are.
const LOOKED: &str = "card-art-hd/looked.json";
/// Between two goings through the pool.
const DAILY: Duration = Duration::from_hours(24);
/// How long nothing is asked by itself once nobody answered: so many times what one that is waited for waits, an hour.
const SOON: u32 = 120;
/// How many are asked before what is remembered of them is written.
const WRITES: usize = 20;

/// What the thread is to do, and what it did since the window last looked.
#[derive(Default)]
pub(super) struct Looks {
    by_hand: VecDeque<Card>,
    /// When the pool is next gone through: at once, at first.
    next: Option<Instant>,
    /// Those with another picture now: the small one decoded, or none for the original.
    came: Vec<(i32, Option<Image>)>,
    /// What became of each press, by the card's own passcode and name.
    said: Vec<(i32, String, Outcome)>,
}

/// What came of a press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    New,
    Same,
    Away,
    Full,
}

impl Outcome {
    fn words(self, name: &str) -> String {
        match self {
            Outcome::New => format!("{name} has a newer picture now"),
            Outcome::Same => format!("There is no newer picture of {name}"),
            Outcome::Away => {
                format!("The pictures could not be reached, so {name} keeps the one it has. Try again later")
            }
            Outcome::Full => format!("The disk is full, so {name} keeps the picture it has"),
        }
    }
}

/// One picture to be asked about: whose, where it comes from, where it is kept, and whether it is the small one.
struct One {
    id: i32,
    url: String,
    file: String,
    small: bool,
}

impl One {
    /// The small one of `card`, and its original.
    fn both(card: &Card) -> impl Iterator<Item = One> {
        let id = card.id.0;
        let small = card.image_url_small.as_ref().or(card.image_url.as_ref());
        let small = small.and_then(|url| Some(One { id, url: url.clone(), file: kept_as(url)?.1, small: true }));
        let large = card.image_url.as_ref().map(|url| One { id, url: url.clone(), file: at(id), small: false });
        small.into_iter().chain(large)
    }
}

impl State {
    /// Nothing anybody waits for is left to fetch. What is on screen is wanted whether the originals are or not, and where they are not
    /// nobody fetches it.
    fn quiet(&self) -> bool {
        self.scanned && self.in_flight.is_empty() && (!self.enabled || self.cursor_done())
    }
}

impl Library {
    /// When `file` was kept, in milliseconds; none where it is not here.
    fn saved(&self, file: &str) -> Option<i64> {
        let (_, at) = self.root.stamp(file).ok()?;
        let since = at.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        i64::try_from(since.as_millis()).ok()
    }

    /// Those of the pool that are due.
    fn due(&self, looked: &Looked) -> VecDeque<One> {
        let (pool, large) = {
            let state = self.held();
            (Arc::clone(&state.pool), state.enabled)
        };
        let now = crate::library::now();
        // Whatever was kept, this card's day has come.
        let open = |card: &&Card| art_again::due(card.tcg_date.as_deref(), 0, None, now);
        let mut due = VecDeque::new();
        for card in pool.cards().iter().filter(open) {
            for one in art_again::pictures(card).iter().flat_map(One::both).filter(|one| one.small || large) {
                let kept = self.saved(&one.file);
                if kept.is_some_and(|at| art_again::due(card.tcg_date.as_deref(), at, looked.at(&one.file), now)) {
                    due.push_back(one);
                }
            }
        }
        due
    }

    /// `one` asked about, and what is newer put in its place. Whether it was.
    fn looks(&self, one: &One, by_hand: bool, looked: &mut Looked) -> Result<bool, &'static str> {
        if !self.ways.may_ask(&one.url) {
            return Ok(false);
        }
        let since = self.saved(&one.file).filter(|_| !by_hand).map(|saved| looked.since(&one.file, saved));
        self.paces();
        let came = self.ways.newer(&one.url, since.as_deref()).map_err(|_| AWAY)?;
        let now = crate::library::now();
        let Newer::Is(bytes, changed) = came else {
            looked.looks(&one.file, now, None);
            return Ok(false);
        };
        // A page of an error with a 200 on it, or half a picture, takes no picture's place.
        let Some(image) = is_picture(&bytes).then(|| faces::decode(one.id, &bytes).ok()).flatten() else {
            looked.looks(&one.file, now, None);
            return Ok(false);
        };
        let old = self.root.read(&one.file).ok();
        if old.as_ref() == Some(&bytes) {
            looked.looks(&one.file, now, changed);
            return Ok(false);
        }
        if let Some((folder, _)) = one.file.rsplit_once('/') {
            let _ = self.root.create_dir(folder);
        }
        (self.keeps)(&self.root, &one.file, &bytes).map_err(|why| unkept(&why))?;
        looked.looks(&one.file, crate::library::now(), changed);
        let mut state = self.held();
        if one.small {
            state.looks.came.push((one.id, Some(image)));
        } else {
            let size = |bytes: usize| i64::try_from(bytes).unwrap_or(0);
            state.bytes = state.bytes.saturating_add(size(bytes.len()) - size(old.map_or(0, |old| old.len())));
            state.is_here(one.id);
            state.looks.came.push((one.id, None));
        }
        drop(state);
        self.waker.wake();
        Ok(true)
    }

    /// The original of `id`, which is no longer the card's picture, let go of where nobody wants the originals: only ever once the new small
    /// one is whole on the disk, which the server gave a moment ago.
    fn lets_go(&self, id: i32) {
        if self.held().enabled || !self.has(id) || self.root.remove_file(&at(id)).is_err() {
            return;
        }
        let mut state = self.held();
        if state.present.remove(&id) {
            state.have -= state.times.get(&id).copied().unwrap_or(0);
            (state.cursor, state.news) = (0, true);
        }
        state.looks.came.push((id, None));
        drop(state);
        self.waker.wake();
    }

    /// The person's own press: both sizes of `card` that are here, and the small one whatever is.
    fn looks_by_hand(&self, card: &Card, looked: &mut Looked) -> Outcome {
        let mut outcome = Outcome::Same;
        for one in One::both(card).filter(|one| one.small || self.has(one.id)) {
            match self.looks(&one, true, looked) {
                Ok(true) => outcome = Outcome::New,
                Ok(false) => {}
                // One of the two is here: that is what is said.
                Err(_) if outcome == Outcome::New => {}
                Err(why) => return if why == FULL { Outcome::Full } else { Outcome::Away },
            }
        }
        outcome
    }

    fn remembers(&self, looked: &Looked) {
        // One that cannot be written costs a look too many another day.
        let _ = self.root.create_dir(FOLDER).and_then(|()| self.root.write(LOOKED, looked.write().as_bytes()));
    }
}

/// What the thread does next.
enum Next {
    Hand(Box<Card>),
    Pool,
    One(One),
}

/// What is next, once there is anything; none as the window lets go. `due` is what is left of the pool's, asked about from `from` on.
fn next(library: &Library, due: &mut VecDeque<One>, from: Option<Instant>) -> Option<Next> {
    let woken: &Condvar = &library.woken;
    let mut state = library.held();
    loop {
        if state.over {
            return None;
        }
        if let Some(card) = state.looks.by_hand.pop_front() {
            return Some(Next::Hand(Box::new(card)));
        }
        let now = Instant::now();
        let left = |at: Option<Instant>| at.map_or(Duration::ZERO, |at| at.saturating_duration_since(now));
        let (pool, one) = (left(state.looks.next), left(from));
        if state.quiet() && state.pool.size() > 0 {
            // A day on it is gone through anew, whatever could not be asked till then.
            if pool.is_zero() {
                return Some(Next::Pool);
            }
            if one.is_zero()
                && let Some(one) = due.pop_front()
            {
                return Some(Next::One(one));
            }
        }
        let waits = if due.is_empty() { pool } else { pool.min(one) };
        // Whatever makes it quiet wakes it; what it waits for by the clock does not.
        let waits = if waits.is_zero() { DAILY } else { waits };
        state = woken.wait_timeout(state, waits).unwrap_or_else(PoisonError::into_inner).0;
    }
}

/// The thread that asks again.
pub(super) fn looks_of(library: &Library) {
    let kept = library.root.read(LOOKED).ok();
    let mut looked = kept.map(|bytes| Looked::read(&String::from_utf8_lossy(&bytes))).unwrap_or_default();
    let (mut due, mut from, mut unwritten) = (VecDeque::new(), None, 0);
    while let Some(next) = next(library, &mut due, from) {
        match next {
            Next::Hand(card) => {
                let outcome = library.looks_by_hand(&card, &mut looked);
                library.remembers(&looked);
                library.held().looks.said.push((card.id.0, card.name.clone(), outcome));
                library.waker.wake();
            }
            Next::Pool => {
                due = library.due(&looked);
                library.held().looks.next = Some(Instant::now() + DAILY);
            }
            Next::One(one) => {
                // Turned off since the pool was gone through.
                if !one.small && !library.held().enabled {
                    continue;
                }
                match library.looks(&one, false, &mut looked) {
                    Ok(new) if new && one.small => library.lets_go(one.id),
                    Ok(_) => {}
                    Err(_) => {
                        // Last in the line: one that is always refused holds up no other.
                        due.push_back(one);
                        from = Some(Instant::now() + library.manners.again * SOON);
                    }
                }
                unwritten += 1;
                if unwritten >= WRITES || due.is_empty() || from.is_some_and(|from| from > Instant::now()) {
                    library.remembers(&looked);
                    unwritten = 0;
                }
            }
        }
    }
    if unwritten > 0 {
        library.remembers(&looked);
    }
}

/// `Get picture again`: the picture `card` is drawn with, as it is on the pictures' server now.
pub fn again(app: &mut App, card: &Card) {
    let art = own_art::chosen(app, card, &own_art::choices(app, card));
    // One of the person's own came from nowhere.
    let Some(library) = library(app).filter(|_| art > 0).cloned() else { return };
    let Some(asked) = app.builder.asks_again.as_mut().filter(|asked| !asked.contains(&art)) else { return };
    asked.push(art);
    let shown = neue_core::model::card_art::show(card, Some(CardId(art)));
    library.held().looks.by_hand.push_back(shown);
    library.woken.notify_all();
}

/// What came since the window last looked, drawn, and what became of the person's presses said. Whether any of it shows.
pub(super) fn hear(app: &mut App) -> bool {
    let Some(library) = app.held::<Art>().and_then(|art| art.library.clone()) else { return false };
    let (came, said) = {
        let mut state = library.held();
        (std::mem::take(&mut state.looks.came), std::mem::take(&mut state.looks.said))
    };
    let mut shows = false;
    for (id, small) in came {
        match small {
            Some(image) => {
                app.faces.put(id, image);
                shows |= app.faces.arrived(&[id]);
            }
            None => shows |= app.faces.renewed(id),
        }
    }
    for (id, name, outcome) in said {
        if let Some(asked) = &mut app.builder.asks_again {
            asked.retain(|asked| *asked != id);
        }
        app.note(outcome.words(&name));
        shows = true;
    }
    shows
}
