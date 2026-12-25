//! The Mapper's puzzles (`mapper/MapperPuzzles.kt`, Phase M, M4): positions saved from the Duel page with a goal, each a file
//! under `duel/puzzles/`, solved on a thread of its own with the person's Stop, and opened back on the Duel page as unsaved
//! replays: the position, or the line that solves it. Never from a table with another player.
//!
//! A file that is there and cannot be read is counted, left as it is and never written over.

use std::cell::RefCell;
use std::collections::HashMap;

use neue_core::duel::ai::brief;
use neue_core::duel::log::DuelCodec;
use neue_core::duel::mapper::puzzle::board_goal::BoardGoal;
use neue_core::duel::mapper::puzzle::map_puzzle::{self, MapPuzzle, PuzzleAnswer};
use neue_core::duel::mapper::puzzle::puzzle_solve;
use neue_core::duel::provenance::Provenance;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::search::card_index::CardIndex;

use super::{Mappers, Tab};
use crate::effects::Effects;
use crate::library::now;
use crate::pages::duel::duels::Duels;
use crate::pages::duel::solve::read_back;
use crate::pages::duel::store::{Kept, Store};
use crate::shell::{App, Held, PageId};
use crate::work::{Came, Work};

/// A line that was found this time, as a duel is written.
struct Line {
    /// The position with the line made on it; none when nothing met the goal.
    game: Option<String>,
}

/// What the thread that solves one found.
struct Solved {
    answer: PuzzleAnswer,
    line: Line,
    problem: Option<String>,
}

/// The puzzles (`MapperPuzzles`).
pub struct Puzzles {
    store: Store,
    /// Every one kept, the newest first.
    kept: Vec<MapPuzzle>,
    /// The files another version wrote, left as they are.
    pub unreadable: usize,
    loaded: bool,
    /// The one chosen on the tab.
    pub selected: Option<String>,
    /// The one being renamed, and its name as typed.
    pub renaming: Option<(String, String)>,
    /// What went wrong last.
    pub problem: Option<String>,
    solving: Option<(String, Work<Option<Solved>>)>,
    /// Asked to stop and not over yet.
    stopping: bool,
    solved: HashMap<String, Line>,
    /// Which answers were found with other effects than are written now, by the library's revision.
    stale: RefCell<(u32, HashMap<String, bool>)>,
}

impl Held for Puzzles {
    fn make(app: &App) -> Self {
        Puzzles {
            store: Store::new(app.folder.clone()),
            kept: Vec::new(),
            unreadable: 0,
            loaded: false,
            selected: None,
            renaming: None,
            problem: None,
            solving: None,
            stopping: false,
            solved: HashMap::new(),
            stale: RefCell::default(),
        }
    }
}

/// A card as the puzzles say it (`name(code)`).
pub fn name(cards: &CardIndex, code: i32) -> String {
    cards.by_id(CardId(code)).map_or_else(|| format!("#{code}"), |card| card.name.clone())
}

fn sorted(puzzles: &mut [MapPuzzle]) {
    puzzles.sort_by_key(|p| std::cmp::Reverse(p.created));
}

/// What the person sees of the table on show: both seats, or the solving seat's own eyes (`knows`).
fn knows(app: &App, duels: &Duels) -> &'static str {
    let seen = duels.viewers(app);
    if seen.contains(&0) && seen.contains(&1) { brief::FULL } else { brief::SELF }
}

/// `saveRefusal()`: why the table on show cannot be saved as a puzzle now.
pub fn save_refusal(app: &App) -> Option<String> {
    let Some(duels) = app.held::<Duels>() else { return Some("No duel is on the table.".to_string()) };
    let Some(game) = duels.shown() else { return Some("No duel is on the table.".to_string()) };
    if duels.between_two() {
        return Some("A table with another player is theirs and yours: nothing is saved from it.".to_string());
    }
    if duels.spectating() {
        return Some("An Ai vs Ai match is on the table.".to_string());
    }
    let seat = game.state.active;
    if duels.replay.is_none() && duels.ai_engaged(app) == Some(seat) {
        return Some(format!("It is {}'s turn, and its hand is its own.", app.assistant()));
    }
    if knows(app, duels) == brief::SELF && !duels.viewers(app).contains(&seat) {
        return Some("It is the turn of a seat whose hand you cannot see.".to_string());
    }
    map_puzzle::refusal(game)
}

/// `save(goal, title)`: the table on show kept with a goal, and the Puzzles tab opened on it. Whether it was.
pub fn save(app: &mut App, goal: BoardGoal, title: &str) -> bool {
    if save_refusal(app).is_some() {
        return false;
    }
    let made = app.held::<Duels>().and_then(|duels| {
        let from = match &duels.replay {
            Some(replay) if !kotlin::is_blank(&replay.record.name) => format!("Replay: {}", replay.record.name),
            Some(_) => "A replay".to_string(),
            None => "The duel in play".to_string(),
        };
        let at = now();
        map_puzzle::of(duels.shown()?, knows(app, duels), goal, &format!("p{at}"), title, &from, at)
    });
    let Some(puzzle) = made else { return false };
    app.with(|z: &mut Puzzles, _| {
        z.load();
        z.selected = Some(puzzle.id.clone());
        z.put(puzzle);
    });
    app.with(|m: &mut Mappers, _| m.tab = Tab::Puzzles);
    app.go(PageId::Mapper, None);
    true
}

impl Puzzles {
    /// Every puzzle kept, the newest first.
    pub fn all(&self) -> &[MapPuzzle] {
        &self.kept
    }

    /// Whether the folder has been read.
    pub fn loaded(&self) -> bool {
        self.loaded
    }

    /// `byId(id)`.
    pub fn by_id(&self, id: &str) -> Option<&MapPuzzle> {
        self.kept.iter().find(|p| p.id == id)
    }

    /// The one on show: the one chosen, else the first.
    pub fn chosen(&self) -> Option<&MapPuzzle> {
        self.selected.as_deref().and_then(|id| self.by_id(id)).or(self.kept.first())
    }

    /// The one being solved.
    pub fn solving(&self) -> Option<&str> {
        self.solving.as_ref().map(|(id, _)| id.as_str())
    }

    /// Whether a solve was asked to stop and is not over yet.
    pub fn stopping(&self) -> bool {
        self.stopping
    }

    /// Whether the line that solves `id` was found since the app opened.
    pub fn plays(&self, id: &str) -> bool {
        self.solved.get(id).is_some_and(|line| line.game.is_some())
    }

    /// Whether it was solved since the app opened, met or not.
    pub fn solved_now(&self, id: &str) -> bool {
        self.solved.contains_key(id)
    }

    /// `load()`: the folder read, once.
    pub fn load(&mut self) {
        if !self.loaded {
            self.reload();
        }
    }

    /// `reload()`: read again, as after a sync.
    pub fn reload(&mut self) {
        self.loaded = true;
        self.kept = Vec::new();
        self.unreadable = 0;
        let mut names: Vec<String> =
            self.store.list(map_puzzle::FOLDER, ".json").into_iter().map(|file| file.name).collect();
        names.sort_unstable();
        for file in names.iter().filter(|name| !name.starts_with('.')) {
            match self.store.read(&format!("{}/{file}", map_puzzle::FOLDER), map_puzzle::decode) {
                Kept::Read(puzzle) => self.kept.push(puzzle),
                Kept::Unread => self.unreadable += 1,
                Kept::None => {}
            }
        }
        sorted(&mut self.kept);
        self.stale.borrow_mut().1 = HashMap::new();
    }

    /// `put(p)`: kept beside the rest, in place of the one with its id.
    fn put(&mut self, puzzle: MapPuzzle) {
        let path = map_puzzle::path(&puzzle.id);
        let written = if self.store.read(&path, map_puzzle::decode).unread() {
            Err(format!("{path} could not be read by this version, so nothing is written over it"))
        } else {
            map_puzzle::encode(&puzzle).map_err(|why| format!("{why}")).and_then(|text| self.store.write(&path, &text))
        };
        if let Err(why) = written {
            self.problem = Some(format!("It could not be kept: {why}."));
        }
        self.keep(puzzle);
    }

    /// One put beside the rest in memory alone, as a scene does.
    pub fn keep(&mut self, puzzle: MapPuzzle) {
        self.loaded = true;
        self.stale.borrow_mut().1.remove(&puzzle.id);
        self.kept.retain(|p| p.id != puzzle.id);
        self.kept.push(puzzle);
        sorted(&mut self.kept);
    }

    /// `rename(id, title)`.
    pub fn rename(&mut self, id: &str, title: &str) {
        let title = kotlin::trim(title);
        let Some(mut puzzle) = self.by_id(id).filter(|p| !title.is_empty() && p.title != title).cloned() else {
            return;
        };
        puzzle.title = title.to_string();
        puzzle.record.name = title.to_string();
        self.put(puzzle);
    }

    /// `delete(id)`: it and its file, a solve of it stopped.
    pub fn delete(&mut self, id: &str) {
        if self.solving() == Some(id) {
            self.stop();
        }
        self.kept.retain(|p| p.id != id);
        self.solved.remove(id);
        if self.selected.as_deref() == Some(id) {
            self.selected = None;
        }
        if let Err(why) = self.store.remove(&map_puzzle::path(id)) {
            self.problem = Some(format!("Its file could not be taken away: {why}"));
        }
    }

    /// `solve(id)`: solved on a thread; its answer is kept on the puzzle as it ends.
    pub fn solve(&mut self, app: &mut App, id: &str) {
        let Some(puzzle) = self.by_id(id) else { return };
        if let Some(why) = puzzle_solve::refusal(puzzle) {
            self.problem = Some(why);
            return;
        }
        let text = match map_puzzle::encode(puzzle) {
            Ok(text) => text,
            Err(why) => {
                self.problem = Some(format!("The search could not begin: {why}"));
                return;
            }
        };
        let recipe = app.with(|e: &mut Effects, app| e.recipe(app));
        let pool = app.builder.cards.clone();
        self.problem = None;
        self.stopping = false;
        let begun = Work::begin("a puzzle", app.waker.clone(), move |asked, tell| {
            let asked = asked.clone();
            let puzzle = map_puzzle::decode(&text).unwrap_or_else(|| panic!("the puzzle does not read"));
            let kit = recipe.kit();
            let by = Provenance { by: Provenance::TABLE.to_string(), ..Provenance::default() };
            let stop = std::rc::Rc::new(move || asked.stopped());
            let solved = puzzle_solve::solve(&puzzle, &kit, puzzle_solve::BUDGET, Some(&by), stop);
            tell.say(solved.map(|s| Solved {
                answer: puzzle_solve::answer(&s, &kit, &|code| name(&pool, code), now()),
                line: Line {
                    game:
                        s.met().then(|| DuelCodec::encode(&s.turn.game.record("", None, None, 0)).unwrap_or_default()),
                },
                problem: s.turn.problem,
            }));
        });
        // One begun again stops the one before it.
        match begun {
            Ok(work) => self.solving = Some((id.to_string(), work)),
            Err(why) => self.problem = Some(format!("The search failed: {why}")),
        }
    }

    /// `stop()`: what it found so far stands, and is kept.
    pub fn stop(&mut self) {
        if let Some((_, work)) = &self.solving {
            work.stop();
            self.stopping = true;
        }
    }

    /// `stale(p)`: whether its answer was found with other written effects than the library holds now.
    pub fn stale(&self, app: &App, puzzle: &MapPuzzle) -> bool {
        let (Some(answer), Some(effects)) = (&puzzle.answer, app.held::<Effects>().filter(|e| e.loaded)) else {
            return false;
        };
        let mut known = self.stale.borrow_mut();
        if known.0 != effects.revision {
            *known = (effects.revision, HashMap::new());
        }
        let found = || puzzle_solve::stale(puzzle, answer, &effects.kit(app));
        *known.1.entry(puzzle.id.clone()).or_insert_with(found)
    }

    fn took(&mut self, id: &str, solved: Option<Solved>) {
        let Some(mut puzzle) = self.by_id(id).cloned() else { return };
        let Some(solved) = solved else {
            let why = puzzle_solve::refusal(&puzzle);
            self.problem = Some(why.unwrap_or_else(|| "It could not be solved.".to_string()));
            return;
        };
        self.solved.insert(id.to_string(), solved.line);
        puzzle.answer = Some(solved.answer);
        self.put(puzzle);
        if let Some(why) = solved.problem {
            self.problem = Some(format!("The line could not be played out to the end: {why}"));
        }
    }

    /// What a solve told, taken in. Whether it told anything.
    fn take(&mut self) -> bool {
        let mut changed = false;
        while let Some((id, came)) = self.solving.as_ref().and_then(|(id, work)| Some((id.clone(), work.next()?))) {
            changed = true;
            match came {
                Came::Found(solved) => self.took(&id, solved),
                Came::Died(why) => self.problem = Some(format!("The search failed: {why}")),
                Came::Over => (self.solving, self.stopping) = (None, false),
            }
        }
        changed
    }
}

/// A sync or a restore put others in the folder: read again, where they were read at all.
pub(crate) fn read_again(app: &mut App) {
    if app.held::<Puzzles>().is_some_and(Puzzles::loaded) {
        app.with(|p: &mut Puzzles, _| p.reload());
    }
}

/// What a solve told, taken in. Whether anything drawn changed.
pub(super) fn follow(app: &mut App) -> bool {
    app.held::<Puzzles>().is_some() && app.with(|z: &mut Puzzles, _| z.take())
}

/// `openPosition(id)`: the position on the Duel page, as the solver sees it: an unsaved replay of a table of its own.
pub fn open_position(app: &mut App, id: &str) {
    let Some(puzzle) = app.held::<Puzzles>().and_then(|z| z.by_id(id)) else { return };
    let (title, position) = (format!("Puzzle: {}", puzzle.title), puzzle_solve::position(puzzle));
    let Some(game) = position else {
        app.with(|z: &mut Puzzles, _| z.problem = Some("The position could not be read.".to_string()));
        return;
    };
    app.with(|duels: &mut Duels, _| duels.open_game(&title, &game));
    app.go(PageId::Duel, None);
}

/// `playLine(id)`: the line that solves it, as an unsaved replay.
pub fn play_line(app: &mut App, id: &str) {
    let Some(z) = app.held::<Puzzles>() else { return };
    let (Some(puzzle), Some(line)) = (z.by_id(id), z.solved.get(id).and_then(|line| line.game.as_deref())) else {
        return;
    };
    let title = format!("Solved: {}", puzzle.title);
    match read_back(line) {
        Ok(game) => {
            app.with(|duels: &mut Duels, _| duels.open_game(&title, &game));
            app.go(PageId::Duel, None);
        }
        Err(why) => {
            app.with(|z: &mut Puzzles, _| z.problem = Some(format!("The line could not be opened: {why}")));
        }
    }
}
