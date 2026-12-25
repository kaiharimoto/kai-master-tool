//! The replay library (`ai/course/ReplayShelf.kt`, `ReplayPlay.kt`): every `DuelingBook` replay kept on this computer, the
//! courses' and those the person adds by address, read from what was kept and never from the site again. Adding one opens it
//! once in the study's browser, as a person would, and keeps what the page receives.

use std::collections::HashMap;
use std::sync::Arc;

use neue_core::ai::course::course::{self as courses, Course};
use neue_core::ai::course::db_replay::{self, DbReplay};
use neue_core::ai::course::replay_library::{self as library, Added, Entry};
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::replay::db_convert;
use neue_core::kotlin;
use neue_profile::DataRoot;

use super::{Receiving, Studies};
use crate::ai::stored;
use crate::pages::duel::duels::Duels;
use crate::pages::duel::solve::read_back;
use crate::shell::{App, Held, PageId};
use crate::work::{Came, Work};

/// A replay being added.
struct Adding {
    url: String,
    id: String,
    note: String,
    came: Receiving,
}

/// A game of a replay made one of ours, in words: what it is called, and what is said as it opens.
struct Game {
    name: String,
    log: String,
    said: String,
}

/// `ReplayShelf`, held by the app.
#[derive(Default)]
pub struct ReplayShelf {
    /// What went wrong adding one, or what was added.
    pub said: Option<String>,
    /// Counted on every change, so that what is shown is read again.
    pub version: u64,
    adding: Option<Adding>,
    playing: Option<Work<Result<Game, String>>>,
    parsed: HashMap<String, Arc<DbReplay>>,
}

impl std::fmt::Debug for ReplayShelf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReplayShelf").field("version", &self.version).finish_non_exhaustive()
    }
}

impl Held for ReplayShelf {
    fn make(_: &App) -> Self {
        ReplayShelf::default()
    }
}

/// The window's tick. Whether anything is another thing to look at.
pub(crate) fn hear(app: &mut App) -> bool {
    app.held::<ReplayShelf>().is_some() && app.with(|shelf: &mut ReplayShelf, app| shelf.hear(app))
}

/// Ai's folder as a thread of its own reads it.
struct Shelf(Option<DataRoot>);

impl Shelf {
    fn read(&self, path: &str) -> Option<String> {
        String::from_utf8(self.0.as_ref()?.read(&format!("ai/{path}")).ok()?).ok()
    }

    /// `CourseStudies.courses()`: every course studied or begun, the one that changed last first.
    fn courses(&self) -> Vec<Course> {
        let dirs =
            self.0.as_ref().and_then(|root| root.list(&format!("ai/{}", courses::ROOT)).ok()).unwrap_or_default();
        let one = |dir: &String| courses::read(self.read(&format!("{}/{dir}/course.json", courses::ROOT)).as_deref());
        let mut all: Vec<Course> = dirs.iter().filter_map(one).collect();
        all.sort_by_key(|c| std::cmp::Reverse(c.updated_at));
        all
    }

    fn raw(&self, e: &Entry) -> Option<String> {
        self.read(&if e.added() { library::raw(&e.id) } else { courses::replay_raw_path(&e.course, e.n) })
    }

    /// `ReplayShelf.words(e)`: as the study reads it, made of what was kept when its words were not.
    fn words(&self, e: &Entry) -> Option<String> {
        let path = if e.added() { library::text(&e.id) } else { courses::replay_text_path(&e.course, e.n) };
        let made = || {
            let replay = db_replay::parse(&self.raw(e)?)?;
            Some(db_replay::render(&replay, &format!("Replay {} ({})", e.id, e.url)))
        };
        self.read(&path).or_else(made)
    }

    fn notes(&self, e: &Entry) -> Option<String> {
        let path = (!e.added()).then(|| courses::replay_notes_path(&e.course, e.n))?;
        self.read(&path).filter(|text| !kotlin::is_blank(text))
    }
}

fn kept(app: &App) -> Shelf {
    Shelf(app.folder.clone())
}

/// `added()`.
fn added(app: &App) -> Vec<Added> {
    library::read_index(kept(app).read(&library::index()).as_deref())
}

/// `toChange()`: the same list to be written again; none where it is there and does not read, and is never written over.
fn to_change(app: &App) -> Option<Vec<Added>> {
    let Some(root) = &app.folder else { return Some(Vec::new()) };
    stored::to_change(root, &format!("ai/{}", library::index()), |text| library::read_index(Some(text)))
}

impl ReplayShelf {
    /// `entries()`: one a duel, the courses' first.
    pub fn entries(app: &App) -> Vec<Entry> {
        library::entries(&kept(app).courses(), &added(app))
    }

    /// `search(entries, query)`: those whose players, course, note or a card played match.
    pub fn search(&mut self, app: &App, entries: &[Entry], query: &str) -> Vec<Entry> {
        let mut replays = HashMap::new();
        if !kotlin::is_blank(query) {
            for e in entries {
                replays.insert(e.id.clone(), self.replay(app, e));
            }
        }
        let cards = |e: &Entry| {
            let replay = replays.get(&e.id).and_then(Option::as_ref);
            replay.map(|r| library::cards(r).into_iter().map(String::from).collect()).unwrap_or_default()
        };
        library::search(entries, query, &cards)
    }

    /// `replay(e)`: as the site sent it, read once.
    pub fn replay(&mut self, app: &App, e: &Entry) -> Option<Arc<DbReplay>> {
        if let Some(had) = self.parsed.get(&e.id) {
            return Some(Arc::clone(had));
        }
        let read = Arc::new(db_replay::parse(&kept(app).raw(e)?)?);
        self.parsed.insert(e.id.clone(), Arc::clone(&read));
        Some(read)
    }

    /// `words(e)`: as the study reads it.
    pub fn words(app: &App, e: &Entry) -> Option<String> {
        kept(app).words(e)
    }

    /// `notes(e)`: the study's, when a course noted it.
    pub fn notes(app: &App, e: &Entry) -> Option<String> {
        kept(app).notes(e)
    }

    /// `adding`: the address of the one being added.
    pub fn adding(&self) -> Option<&str> {
        self.adding.as_ref().map(|a| a.url.as_str())
    }

    /// `add(url, note)`: opened once in the study's browser, and what the page receives kept.
    pub fn add(&mut self, app: &mut App, url: &str, note: &str) {
        if self.adding.is_some() {
            return;
        }
        app.waker.wake();
        let url = kotlin::trim(url);
        let Some(id) = db_replay::id(url) else {
            self.said = Some("That is not a DuelingBook replay's address.".into());
            return;
        };
        if let Some(have) = Self::entries(app).into_iter().find(|e| e.id == id) {
            self.said = Some(format!("Already in the library: {}.", have.label()));
            return;
        }
        match app.with(|studies: &mut Studies, app| studies.receive_replay(app, url)) {
            Err(why) => self.said = Some(why),
            Ok(came) => {
                self.said = Some(
                    "Opening the replay: if DuelingBook asks to check the browser, tick its box in the browser window."
                        .into(),
                );
                let note = kotlin::trim(note).to_string();
                self.adding = Some(Adding { url: url.to_string(), id, note, came });
            }
        }
    }

    /// What was received, put in the library: what is said of it.
    fn takes(&mut self, app: &App, of: &Adding, raw: &str) -> Result<String, String> {
        let replay = db_replay::parse(raw).ok_or("DuelingBook sent something that is not a replay.")?;
        let normal = db_replay::normal(&of.url).unwrap_or_else(|| of.url.clone());
        let words = db_replay::render(&replay, &format!("Replay {} ({normal})", of.id));
        let had = to_change(app)
            .ok_or("The replay was not kept: the list of the ones you added does not read, so it is left as it is.")?;
        let all = library::add(&had, &of.url, Some(&replay), crate::library::now(), &of.note);
        let index = library::write_index(&all).map_err(|why| why.what)?;
        for (path, text) in [(library::raw(&of.id), raw), (library::text(&of.id), &words), (library::index(), &index)] {
            writes(app, &path, text)?;
        }
        let games = replay.games.len();
        let said =
            format!("Added: {}, {games} game{}.", replay.players.join(" vs "), if games == 1 { "" } else { "s" });
        self.parsed.insert(of.id.clone(), Arc::new(replay));
        self.version += 1;
        Ok(said)
    }

    /// `remove(e)`: one the person added, out of the library; a course's stays with its course.
    ///
    /// # Errors
    ///
    /// It could not be written down.
    pub fn remove(&mut self, app: &App, e: &Entry) -> Result<(), String> {
        if !e.added() {
            return Ok(());
        }
        let not_out = |why: &str| format!("That replay could not be taken out: {why}");
        let had = to_change(app).ok_or(
            "That replay could not be taken out: the list of the ones you added does not read, so it is left as it is.",
        )?;
        let left = library::write_index(&library::remove(&had, &e.id)).map_err(|why| not_out(&why.what))?;
        writes(app, &library::index(), &left).map_err(|why| not_out(&why))?;
        if let Some(root) = &app.folder {
            for path in [library::raw(&e.id), library::text(&e.id)] {
                let _ = root.remove_file(&format!("ai/{path}"));
            }
        }
        self.parsed.remove(&e.id);
        self.version += 1;
        Ok(())
    }

    /// `playDbReplay(e, n)`: a game of it made one of ours, its cards named by the pool, and opened on the Duel page to step
    /// through: never kept unless the person keeps it.
    pub fn play(&mut self, app: &App, e: &Entry, n: i32) {
        let (from, e, cards) = (kept(app), e.clone(), Arc::clone(&app.builder.cards));
        let begun = Work::begin("a replay for the table", app.waker.clone(), move |_, tell| {
            let code = |name: &str| cards.by_name(name).map(|c| c.id.0);
            tell.say(ours(&from, &e, n, &code));
        });
        match begun {
            Ok(work) => self.playing = Some(work),
            Err(why) => self.said = Some(why),
        }
    }

    fn hear(&mut self, app: &mut App) -> bool {
        let mut any = false;
        if let Some(got) = self.adding.as_ref().and_then(|a| a.came.next())
            && let Some(of) = self.adding.take()
        {
            any = true;
            self.said = Some(got.and_then(|raw| self.takes(app, &of, &raw)).unwrap_or_else(|why| why));
        }
        if let Some(came) = self.playing.as_ref().and_then(Work::next) {
            any = true;
            self.playing = None;
            match came {
                Came::Found(Ok(found)) => {
                    let game = read_back(&found.log);
                    let opens = |duels: &mut Duels, game: &DuelGame| duels.open_game(&found.name, game);
                    if game.is_ok_and(|game| app.with(|duels: &mut Duels, _| opens(duels, &game))) {
                        app.go(PageId::Duel, None);
                        app.note(found.said);
                        // The page is turned on the next input, and this one is under way.
                        app.waker.wake();
                    }
                }
                Came::Found(Err(why)) => self.said = Some(why),
                Came::Died(why) => self.said = Some(format!("That replay could not be played: {why}.")),
                Came::Over => {}
            }
        }
        any
    }
}

fn writes(app: &App, path: &str, text: &str) -> Result<(), String> {
    let root = app.folder.as_ref().ok_or("There is no folder to keep it in.")?;
    let path = format!("ai/{path}");
    let folder = path.rsplit_once('/').map_or("ai", |(folder, _)| folder);
    let kept = root.create_dir(folder).and_then(|()| root.write(&path, text.as_bytes()));
    kept.map_err(|why| why.to_string())
}

/// Game `n` of a kept replay as one of ours, the first where it has none of that number.
fn ours(shelf: &Shelf, e: &Entry, n: i32, code: &dyn Fn(&str) -> Option<i32>) -> Result<Game, String> {
    let failed = |why: String| {
        let why = if why.is_empty() { "it did not read as a duel".to_string() } else { why };
        format!("That replay could not be played: {why}.")
    };
    let read = shelf.raw(e).map(|raw| db_convert::convert(&raw, &e.label(), code)).transpose();
    let mut games = read.map_err(|why| failed(why.to_string()))?.flatten().map(|r| r.games).unwrap_or_default();
    let at = usize::try_from(n - 1).ok().filter(|at| *at < games.len()).unwrap_or(0);
    if games.is_empty() {
        return Err("That replay holds no game to play on the table.".into());
    }
    let g = games.swap_remove(at);
    // Played through here, where nobody waits for it.
    DuelGame::of(&g.record).map_err(|why| failed(why.to_string()))?;
    let log = DuelCodec::encode(&g.record).map_err(|why| failed(why.what))?;
    let many = |n: usize| if n == 1 { "" } else { "s" };
    let mut said = format!("Playing {}: {} moves", g.record.name, g.moves);
    if g.notes > 0 {
        said += &format!(" \u{b7} {} play{} kept in words", g.notes, if g.notes == 1 { "" } else { "s" });
    }
    if g.unseen > 0 {
        said += &format!(" \u{b7} {} card{} never shown", g.unseen, many(g.unseen));
    }
    Ok(Game { name: g.record.name.clone(), log, said })
}
