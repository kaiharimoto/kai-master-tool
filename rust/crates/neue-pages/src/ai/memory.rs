//! Ai's brain (`MemoryDialog.kt`): every markdown file it thinks with, down the left by what it is, and the one chosen read as
//! a document or edited as words on the right.
//!
//! **What a person writes here is kept as it was written**, and made on what is in the file now, so nothing Ai wrote since it
//! was opened is lost ([`save_by_hand`]). A file that is there and cannot be read is said, and never written over.

mod brain;
mod read;
mod ruled;
mod sleep;
mod supported;
mod versions;

use std::cell::Cell;
use std::collections::HashMap;

use neue_core::ai::better::skill_versions::{self, Change};
use neue_core::ai::crew::schedules;
use neue_core::ai::deck_learning;
use neue_core::ai::drafts::{Draft, Word};
use neue_core::ai::lint::rule;
use neue_core::ai::memory::ai_memory::{self, MemoryDoc, MemoryKind};
use neue_core::ai::memory::{memory_review, persona};
use neue_core::ai::skills::skills;
use neue_core::ai::text::chat_markdown::Block;
use neue_core::ai::web::one_line;
use neue_core::duel::matches::series::nights;
use neue_core::kotlin;
use neue_core::shootout::store::shootout_paths;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use neue_profile::{DataRoot, halves};

use self::brain::Brain;
use self::read::File;
use self::versions::Versions;
use super::answer::{CARD, Sheet};
use super::apart;
use super::cards::Names;
use super::lazy::Lazy;
use super::marks::{self, Standing};
use super::review;
use super::skill_files;
use super::state::AiState;
use crate::ai::hands;
use crate::desk::Input;
use crate::drafts;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Field, Waker};
use crate::study;
use crate::webs::Webs;
use crate::work::{Came, Work};

/// The folder of the data folder's Ai keeps its files in.
const FOLDER: &str = "ai";
/// What a file reviewed with Ai's begins with when it is not in its folder: a rubric, kept with its trials.
pub(super) const OUT: &str = "../";
/// The folder there is none of: what is known of a deck, worked out as it is opened (`BRAIN`).
const KNOWN: &str = "brain/";
/// What a file's row begins with, then its place down the list; and what is done with the one open.
const FILE: &str = "ai:memory:file:";
const READ: &str = "ai:memory:read";
const EDIT: &str = "ai:memory:edit";
const TEXT: &str = "ai:memory:text";
const BEFORE: &str = "ai:memory:before";
const AFTER: &str = "ai:memory:after";
const SAVE: &str = "ai:memory:save";
const CLOSE: &str = "ai:memory:close";
/// What Ai wrote there by itself after a chat taken back: its place among those.
const UNMARK: &str = "ai:memory:unmark:";
/// The same let be.
const LET_BE: &str = "ai:memory:let-be:";
/// The file as the document it is: a deck's teaching notes, or the person's profile.
const DOCUMENT: &str = "ai:memory:document";
/// A skill's earlier texts in the place of the one in force.
const VERSIONS: &str = "ai:memory:versions";
/// The boxes that scroll: the files, the one read, and the one written in.
const FILES: &str = "scroll:dialog:memory:files";
const READING: &str = "scroll:dialog:memory:reading";
const WRITING: &str = "scroll:dialog:memory:writing";

/// How wide the files are beside the one read, and how tall that is at most, in dp.
const LIST_WIDE: f32 = 260.0;
/// The same on a phone lying down.
const LIST_LYING: f32 = 200.0;
const LIST_TALL: f32 = 520.0;
const LIST_OVER: f32 = 180.0;
const PANE: f32 = 460.0;
/// Under this many dp the files stand over the one read.
const BESIDE: f32 = 600.0;

/// A file of Ai's as it is on the disk; none where there is none.
///
/// # Errors
///
/// It is there and does not read.
pub(super) fn on_disk(root: &DataRoot, path: &str) -> Result<Option<String>, String> {
    let name = place(path);
    if root.is_none(&name) {
        return Ok(None);
    }
    let bytes = root.read(&name).map_err(|why| why.to_string())?;
    String::from_utf8(bytes).map(Some).map_err(|_| "it does not hold words".to_string())
}

/// [`on_disk`] as `parse` makes it, refused too where that makes nothing of it: what is written from nothing would take its place.
pub(super) fn on_disk_as<T>(
    root: &DataRoot,
    path: &str,
    parse: impl Fn(Option<&str>) -> Option<T>,
) -> Result<T, String> {
    parse(on_disk(root, path)?.as_deref()).ok_or_else(|| crate::tools::files::unknown(path))
}

/// Where a path of Ai's folder is, from the app's: one that begins with [`OUT`] is beside Ai's folder and not in it.
pub(super) fn place(path: &str) -> String {
    path.strip_prefix(OUT).map_or_else(|| format!("{FOLDER}/{path}"), String::from)
}

/// A file of Ai's written, its folder made where there is none yet.
pub(super) fn to_disk(root: &DataRoot, path: &str, text: &str) -> Result<(), String> {
    let name = place(path);
    if let Some((folder, _)) = name.rsplit_once('/') {
        root.create_dir(folder).map_err(|why| why.to_string())?;
    }
    root.write(&name, text.as_bytes()).map_err(|why| why.to_string())
}

/// Whether a file is a memory's: entries, each a line that starts with a dash.
pub(super) fn is_entries(path: &str) -> bool {
    path.strip_suffix(".md").is_some() && !skills::is_path(path)
}

/// `saveByHand(path, loaded, text)`: the person's change, `loaded` to `text`, made on what is in the file now;
/// refused (`ChangedMeanwhile`) where that cannot be.
///
/// # Errors
///
/// It could not be read or written, and why. Nothing has been written then.
pub(crate) fn save_by_hand(root: &DataRoot, path: &str, loaded: Option<&str>, text: &str) -> Result<(), String> {
    let now = on_disk(root, path)?;
    // A skill is one piece of writing: two changes to it are not laid together, so the later one is stopped and said (B1314).
    if !is_entries(path) && now.as_deref() != loaded {
        // One that was there and is not is taken away, and does not come back by the words it had.
        match now {
            Some(_) => return Err(CHANGED.into()),
            None => return Err(GONE.into()),
        }
    }
    // What stands above the entries, as most of the voice does, is one piece of writing too.
    let alone = |now: &str| {
        let (was, now, mine) = (above(loaded.unwrap_or_default()), above(now), above(text));
        was != now && now != mine && mine != was
    };
    if is_entries(path) && now.as_deref().is_some_and(alone) {
        return Err(CHANGED.into());
    }
    if let Some(name) = skill_files::named(path) {
        let text = if text.is_empty() { "\n" } else { text };
        let (by, how) = (skill_versions::PERSON, skill_versions::WROTE);
        let at = crate::library::now();
        return skill_files::change(root, name, &Change { at, by, how, text: Some(text), ..Change::default() });
    }
    let next = if is_entries(path) { merged(loaded, now.as_deref(), text) } else { text.to_string() };
    if now.is_none() && next.is_empty() {
        return Ok(());
    }
    // One the person cleared is a line break and not nothing: sync takes a file with nothing in it for one a power cut left (B1265).
    to_disk(root, path, if next.is_empty() { "\n" } else { &next })
}

/// What is typed in the file at `path` and cannot be saved is kept by it.
fn kept_by(path: &str) -> String {
    format!("memory|{path}")
}

/// What is said where the file was changed meanwhile and the two cannot be laid together.
const CHANGED: &str = "it was changed since you opened it. Copy your words, open it again and put them in";

/// The same of one that is there no more.
const GONE: &str = "it was deleted since you opened it. Copy your words if you want to keep them";

/// What a memory file says above its first entry.
fn above(text: &str) -> Vec<String> {
    ai_memory::parse(text).preamble
}

/// `laid(loaded, now, text)`: `MemoryReview.merge`, and what stands above the first entry as the person left it where they changed
/// that, and else as it is now.
pub(super) fn merged(loaded: Option<&str>, now: Option<&str>, text: &str) -> String {
    let next = memory_review::merge(loaded, now, text);
    if now == loaded {
        return next;
    }
    let same = above(loaded.unwrap_or_default()) == above(text);
    // Where the person only took lines out, and what is left of them was taken out meanwhile, none comes back (`merge` gives their text whole).
    let entries = |text: &str| ai_memory::parse(text).entries;
    let (was, mine) = (entries(loaded.unwrap_or_default()), entries(text));
    let stands = entries(now.unwrap_or_default()).into_iter().any(|e| mine.contains(&e) || !was.contains(&e));
    if !stands && mine.iter().all(|e| was.contains(e)) {
        let preamble = above(if same { now.unwrap_or_default() } else { text });
        return MemoryDoc { preamble, entries: Vec::new() }.render();
    }
    let preamble = above(now.filter(|_| same).unwrap_or(text));
    let doc = ai_memory::parse(&next);
    if doc.preamble == preamble { next } else { MemoryDoc { preamble, ..doc }.render() }
}

/// A deck's name, from the builder and the library's `names`.
fn deck(app: &App, names: &HashMap<String, String>, id: &str) -> String {
    if app.builder.deck_id.as_deref() == Some(id) {
        return app.builder.name.clone();
    }
    let gone = || format!("Deleted deck \u{b7} {}", id.chars().take(4).collect::<String>());
    names.get(id).cloned().unwrap_or_else(gone)
}

/// What a reader's guide ends in.
const BOOK: &str = ".book.json";

/// A file's name as a person reads it (`label`).
pub(super) fn called(app: &App, names: &HashMap<String, String>, path: &str) -> String {
    let deck = |id: &str| deck(app, names, id.strip_suffix(".md").unwrap_or(id));
    if path == persona::FILE {
        return "Voice".to_string();
    }
    if path == MemoryKind::User.file() {
        return "About you (your profile)".to_string();
    }
    if path == MemoryKind::Agent.file() {
        return "Its own notes".to_string();
    }
    match path.split_once('/') {
        Some(("webs", name)) => {
            let id = name.strip_suffix(".md").unwrap_or(name);
            let webs = app.held::<Webs>();
            let web = webs.and_then(|webs| webs.library().webs.iter().find(|web| web.id == id));
            format!("Web: {}", web.map_or(name, |web| &web.name))
        }
        // The guide a person reads, beside what Ai has noted of the same deck.
        Some(("guides", name)) if name.ends_with(BOOK) => {
            format!("{} \u{b7} the guide", deck(name.strip_suffix(BOOK).unwrap_or(name)))
        }
        Some(("playbooks", name)) if name.strip_suffix(".json").is_some() => {
            format!("{} \u{b7} its playbook", deck(name.strip_suffix(".json").unwrap_or(name)))
        }
        Some(("decks" | "guides" | "brain", name)) => deck(name),
        Some(("skills", name)) => name.split('/').next().unwrap_or(name).to_string(),
        _ if path.ends_with(shootout_paths::RUBRIC) => "Shootout rubric".to_string(),
        _ => path.to_string(),
    }
}

/// The dialog.
pub(super) struct Memory {
    /// The file open, by its path in Ai's folder.
    path: String,
    /// The files by what they are.
    groups: Vec<(&'static str, Vec<String>)>,
    names: HashMap<String, String>,
    file: Option<File>,
    /// What of it Ai wrote by itself after a chat, and stands.
    marks: Vec<Standing>,
    /// Why the file open does not read.
    unread: Option<String>,
    work: Option<Work<Result<File, String>>>,
    brain: Option<Brain>,
    /// What the skill open has been.
    versions: Option<Versions>,
    /// The skills that were taken away, by their paths.
    away: Vec<String>,
    waker: Waker,
    editing: bool,
    /// Which page of a very large file is edited.
    page: usize,
    /// What is typed, while it is not what was read.
    typed: Option<String>,
    /// Whether leaving words that could not be saved was stopped once already (`warned`).
    warned: bool,
    writing: Option<Writing>,
    cards: Names,
    list: Lazy,
    /// How far down the words written in stand, and how far they may.
    down: Cell<i32>,
    most: Cell<i32>,
    /// Whether the caret is to be brought into sight.
    follow: Cell<bool>,
}

impl Memory {
    /// The brain opened on the file at `path`.
    pub fn new(app: &App, path: &str) -> Self {
        let mut memory = Memory {
            path: String::new(),
            groups: Vec::new(),
            names: crate::library::names(app),
            file: None,
            marks: Vec::new(),
            unread: None,
            work: None,
            brain: None,
            versions: None,
            away: Vec::new(),
            waker: app.waker.clone(),
            editing: false,
            page: 0,
            typed: None,
            warned: false,
            writing: None,
            cards: Names::default(),
            list: Lazy::default(),
            down: Cell::new(0),
            most: Cell::new(0),
            follow: Cell::new(false),
        };
        memory.turn(app, path);
        memory
    }

    /// The brain opened on the rules of `deck`.
    pub fn rules(app: &App, deck: &str) -> Self {
        let mut memory = Memory::new(app, &format!("{KNOWN}{deck}"));
        if let Some(brain) = &mut memory.brain {
            brain.ruled.show();
        }
        memory
    }

    /// The file at `path` opened.
    fn turn(&mut self, app: &App, path: &str) {
        self.path = path.to_string();
        (self.editing, self.page, self.list, self.versions) = (false, 0, Lazy::default(), None);
        self.look(app);
    }

    /// Everything read again.
    fn look(&mut self, app: &App) {
        let away = app.folder.as_ref().map(skill_files::taken_away).unwrap_or_default();
        self.away = away.into_iter().map(|name| format!("skills/{name}/SKILL.md")).collect();
        self.groups = app.folder.as_ref().map(|root| self.grouped(app, root)).unwrap_or_default();
        (self.typed, self.writing, self.file, self.unread, self.brain) = (None, None, None, None, None);
        self.marks = if is_entries(&self.path) { marks::standing(app, &self.path) } else { Vec::new() };
        self.warned = false;
        self.down.set(0);
        self.work = None;
        let Some(root) = app.folder.clone() else { return };
        if let Some(deck) = self.path.strip_prefix(KNOWN) {
            self.brain = Some(Brain::of(app, deck));
            return;
        }
        if let Some(name) = skill_files::named(&self.path) {
            let shown = self.versions.as_ref().map_or(self.away.contains(&self.path), |of| of.showing);
            self.versions = Some(Versions::of(app, &root, name, shown));
        }
        let (path, name) = (self.path.clone(), app.assistant().to_string());
        // Off the frame thread: a guide has no cap.
        self.work = Work::begin("Ai's brain", self.waker.clone(), move |_, tell| {
            tell.say(File::read(&root, &path, &name));
        })
        .map_err(|why| self.unread = Some(why))
        .ok();
    }

    /// `brainGroups`: who it is, the person, its notes, then each deck's, each web's, and the skills it wrote.
    fn grouped(&self, app: &App, root: &DataRoot) -> Vec<(&'static str, Vec<String>)> {
        let all = |folder: &str, end: &str| -> Vec<String> {
            let mut names = root.list(&format!("{FOLDER}/{folder}")).unwrap_or_default();
            names.retain(|name| name.strip_suffix(end).is_some() && !name.contains(".writing-"));
            names.sort_by(|a, b| kotlin::compare(a, b));
            names.into_iter().map(|name| format!("{folder}/{name}")).collect()
        };
        let id = |path: &str| {
            let name = path.split_once('/').map_or(path, |(_, name)| name);
            name.split('.').next().unwrap_or(name).to_string()
        };
        let mut known: Vec<String> = Vec::new();
        // A deck may have rules before anything is known of it: a plan of Ai's was marked wrong.
        let mut rules = all(rule::FOLDER, ".json");
        rules.retain(|path| *path != rule::path(rule::EVERY));
        for path in all("playbooks", ".json").iter().chain(&all("guides", ".md")).chain(&rules) {
            let path = format!("{KNOWN}{}", id(path));
            if !known.contains(&path) {
                known.push(path);
            }
        }
        let decks = |mut paths: Vec<String>| {
            let key = |path: &String| {
                let id = path.split_once('/').map_or(path.as_str(), |(_, name)| name).trim_end_matches(".md");
                (!self.is_known(app, id), kotlin::lowercase(&self.deck(app, id)))
            };
            paths.sort_by(|a, b| {
                let (a, b) = (key(a), key(b));
                a.0.cmp(&b.0).then_with(|| kotlin::compare(&a.1, &b.1))
            });
            paths
        };
        let mut wrote: Vec<String> = root.list(&format!("{FOLDER}/skills")).unwrap_or_default();
        wrote.sort_by(|a, b| kotlin::compare(a, b));
        let wrote = wrote.into_iter().map(|name| format!("skills/{name}/SKILL.md"));
        let there = |path: &String| root.file_path(&format!("{FOLDER}/{path}")).is_ok_and(|at| at.is_file());
        let groups = vec![
            ("Who it is", vec![persona::FILE.to_string()]),
            ("You", vec![MemoryKind::User.file().to_string()]),
            ("Its own notes", vec![MemoryKind::Agent.file().to_string()]),
            ("What it knows, checked", decks(known)),
            ("Deck guides", decks(all("guides", ".md"))),
            ("Deck notes", decks(all("decks", ".md"))),
            ("Webs", all("webs", ".md")),
            ("Skills it wrote", wrote.filter(there).collect()),
            ("Skills taken away", self.away.clone()),
        ];
        groups.into_iter().filter(|(_, files)| !files.is_empty()).collect()
    }

    fn is_known(&self, app: &App, id: &str) -> bool {
        app.builder.deck_id.as_deref() == Some(id) || self.names.contains_key(id)
    }

    fn deck(&self, app: &App, id: &str) -> String {
        deck(app, &self.names, id)
    }

    fn called(&self, app: &App, path: &str) -> String {
        called(app, &self.names, path)
    }

    /// What the words being edited say.
    fn words(&self) -> String {
        let read = || self.file.as_ref().map(|file| file.edited(self.page)).unwrap_or_default();
        self.typed.clone().unwrap_or_else(read)
    }

    /// What was typed kept (`save`). Whether nothing typed is left unkept.
    fn save(&mut self, app: &mut App) -> bool {
        let (Some(file), Some(typed)) = (&self.file, &self.typed) else { return true };
        let Some(root) = app.folder.clone() else { return false };
        let next = file.with_page(self.page, typed);
        if let Err(why) = save_by_hand(&root, &self.path, file.raw.as_deref(), &next) {
            app.note_lasting(format!("{} was not saved: {why}", self.called(app, &self.path)), 10_000);
            return false;
        }
        review::by_hand(app, &self.path, file.raw.as_deref(), &next);
        let (page, editing) = (self.page, self.editing);
        self.look(app);
        (self.page, self.editing) = (page, editing);
        true
    }

    /// What was typed in this file and could not be saved as the app was ended, over what it was typed over: a save lays the two together
    /// as it would have then, or says why not.
    fn take_up(&mut self, app: &App) {
        let Some(word) = drafts::take(app, &kept_by(&self.path)).and_then(|mut had| had.words.remove(TEXT)) else {
            return;
        };
        let base = Some(word.base).filter(|base| !base.is_empty());
        let file = File::of(&self.path, base, app.assistant());
        self.page = word.about.parse().unwrap_or(0).min(file.pages() - 1);
        (self.file, self.typed, self.editing) = (Some(file), Some(word.text), true);
    }

    /// Whether what is typed may be left (`leaves`): once it is saved, or once it has been said that it cannot be. Words that
    /// could not be saved stop it the first time, and the same way pressed again lets them go.
    fn leaves(&mut self, app: &mut App) -> bool {
        if self.save(app) || std::mem::replace(&mut self.warned, true) {
            self.typed = None;
            return true;
        }
        false
    }

    fn shows_versions(&mut self, on: bool) {
        if let Some(of) = &mut self.versions {
            of.showing = on;
        }
    }

    /// The keys put in the words, the caret at their end.
    fn write(&mut self) {
        if self.file.is_some() && self.editing {
            self.writing = Some(Writing::new(TEXT, &self.words(), true));
            self.follow.set(true);
        }
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved | Wrote::Done => {}
            Wrote::Changed if writing.name == sleep::MINUTES => {
                let sleep = self.brain.as_mut().and_then(|brain| brain.sleep.as_mut());
                let kept = sleep.map(|sleep| sleep.typed(writing.field.text()).to_string());
                writing.field.cut_to(kept.unwrap_or_default());
                return true;
            }
            Wrote::Changed => (self.typed, self.warned) = (Some(writing.field.text().to_string()), false),
        }
        self.follow.set(true);
        true
    }

    /// The files down the left.
    fn files(&self, kit: &Kit, app: &App, (width, height): (i32, i32)) -> Node {
        let line = tokens().grid.line as f32;
        let mut rows = Vec::new();
        let mut at = 0;
        for (g, (group, files)) in self.groups.iter().enumerate() {
            let over = if g == 0 { 0 } else { kit.px(line) };
            rows.push(kit.label(group, true).outside(vec![Modifier::Padding(0, over, 0, 0)]));
            for file in files {
                let (name, on) = (self.called(app, file), *file == self.path);
                let press = Press::new(format!("{FILE}{at}"));
                let press = if on { press } else { press.caption("Open") };
                let words = kit.nu_text(
                    &name,
                    if on { neue_kit::kit::Role::TextMedium } else { neue_kit::kit::Role::Text },
                    kit.colors.ink,
                    Some(1),
                    skia_safe::textlayout::TextAlign::Left,
                );
                rows.push(
                    Node::row(0, Bias::CENTER, vec![words.weighted(1.0, true)]).is(Is::a(What::Choice).on(on)).outside(
                        vec![
                            Modifier::FillMaxWidth,
                            Modifier::HeightIn(kit.px(line), INFINITY),
                            Modifier::Press(press),
                        ],
                    ),
                );
                at += 1;
            }
        }
        let list = Node::column(0, Bias::START, rows).outside(vec![
            Modifier::Width(width),
            Modifier::HeightIn(0, height),
            Modifier::VerticalScrolled(0, app.scrolled(FILES)),
        ]);
        list.named(FILES)
    }

    /// The file's name, its path and how full it is, and whether it is read or edited.
    fn head(&self, kit: &Kit, app: &App) -> Node {
        let full = self.file.as_ref().and_then(File::fullness);
        let path = full.map_or_else(|| self.path.clone(), |full| format!("{} \u{b7} {full}", self.path));
        let names = vec![kit.title(&self.called(app, &self.path), false), kit.label(&path, true)];
        let mut head = vec![Node::column(0, Bias::START, names).weighted(1.0, true)];
        if self.brain.is_none() {
            let word = |words, name, on: bool| kit.chosen_word(words, on, on).pressing(Press::new(name));
            let shown = self.versions.as_ref().is_some_and(|of| of.showing);
            let mut ways = vec![word("Read", READ, !self.editing && !shown), word("Edit", EDIT, self.editing)];
            ways.extend(self.versions.as_ref().map(|_| word("Versions", VERSIONS, shown)));
            head.push(Node::row(0, Bias::CENTER, ways));
        }
        Node::row(kit.px(12.0), Bias::CENTER, head).with(Modifier::FillMaxWidth)
    }

    /// Which entries of a very large file are on the page edited, and the way to the next.
    fn paging(&self, kit: &Kit, file: &File) -> Node {
        let (from, to) = file.page_range(self.page);
        let turns = |words: &str, name: &str, off: bool, why: &str| {
            let style = ActionStyle { disabled: off, ..ActionStyle::default() };
            kit.action(words, style).pressing(Press::new(name).unless(off, Some(why)))
        };
        let said = kit.label(&format!("Entries {}\u{2013}{to} of {}", from + 1, file.entries()), false);
        let row = vec![
            said.weighted(1.0, true),
            turns("Previous", BEFORE, self.page == 0, "This is the first page"),
            turns("Next", AFTER, self.page + 1 >= file.pages(), "This is the last page"),
        ];
        Node::row(kit.px(8.0), Bias::CENTER, row).with(Modifier::FillMaxWidth)
    }

    /// The words as they are edited: no box, the caret their one mark, the line it is on kept in sight.
    fn written(&self, kit: &Kit, (width, height): (i32, i32)) -> Node {
        let kept;
        let (said, caret) = if let Some(writing) = &self.writing {
            (writing.field.text(), Some(writing.field.caret()))
        } else {
            kept = self.words();
            (kept.as_str(), None)
        };
        let within = Constraints { min_height: 0, max_height: INFINITY, ..Constraints::up_to(width, 0) };
        let tall = |words: &str| measure(&kit.typed_lines(words, None), within).bounds.height;
        self.most.set((tall(said) - height).max(0));
        let mut down = self.down.get();
        if let Some(caret) = caret.filter(|_| self.follow.take()) {
            let foot = tall(&said[..caret.at]);
            let line = (tokens().grid.line as f32 * kit.density).round() as i32;
            down = down.max(foot - height).min(foot - line);
        }
        let down = down.clamp(0, self.most.get());
        self.down.set(down);
        kit.typed_lines(said, caret).outside(vec![
            Modifier::Width(width),
            Modifier::Height(height),
            Modifier::Is(Box::new(Is::a(What::Field).called("The words of this file"))),
            Modifier::Press(Press::field(TEXT)),
            Modifier::Named(WRITING.into()),
            Modifier::Editable(said.to_string()),
            Modifier::Silent,
            Modifier::VerticalScrolled(0, down),
        ])
    }

    /// Which marks stand under which block, and those with none: what was taken out, and an entry that is not a block of its own.
    fn marked(&self, file: &File) -> (Vec<(usize, usize)>, Vec<usize>) {
        let blocks: Vec<usize> =
            file.blocks.iter().enumerate().filter(|(_, b)| matches!(b, Block::Bullets(_))).map(|(at, _)| at).collect();
        let places = if blocks.len() == file.entries() { blocks } else { Vec::new() };
        let (mut beside, mut apart) = (Vec::new(), Vec::new());
        for (at, (_, change)) in self.marks.iter().enumerate() {
            let first = change.added.first().and_then(|entry| places.get(file.place(entry)?));
            match first {
                Some(block) => beside.push((*block, at)),
                None => apart.push(at),
            }
        }
        (beside, apart)
    }

    /// What is said of a change of Ai's own, and the way back.
    fn mark(&self, kit: &Kit, app: &App, at: usize) -> Node {
        let (mark, change) = &self.marks[at];
        let day = super::directory::day(app, mark.at);
        let took = || change.removed.iter().map(|entry| one_line::quoted(entry, 300)).collect::<Vec<_>>().join(", ");
        let (words, back) = match (change.added.is_empty(), change.removed.is_empty()) {
            (true, _) => (format!("Taken out after a chat on {day}: {}", took()), "Put back"),
            (_, true) => (format!("From a chat on {day}"), "Undo"),
            _ => (format!("From a chat on {day}, in the place of {}", took()), "Undo"),
        };
        let press = |words: &str, name: &str| {
            kit.action(words, ActionStyle::default()).pressing(Press::new(format!("{name}{at}")))
        };
        let mut ways = vec![press(back, UNMARK)];
        // Nothing in the file shows that it went, so it is told of until the person says that it is well so.
        if change.added.is_empty() {
            ways.push(press("Leave it out", LET_BE));
        }
        let words = kit.words(&words, false, true).weighted(1.0, false);
        Node::row(kit.px(8.0), Bias::CENTER, std::iter::once(words).chain(ways).collect())
    }

    /// The change at `at` among the marks taken back, or let be, what is typed kept first.
    fn unmark(&mut self, app: &mut App, at: usize, back: bool) {
        let Some((mark, _)) = self.marks.get(at).cloned() else { return };
        if !self.save(app) {
            return;
        }
        let done = if back { marks::undo(app, &mark, &self.path) } else { marks::ends(app, &mark, &self.path) };
        if let Err(why) = done {
            app.note(format!("{} was left as it is: {why}", self.called(app, &self.path)));
        }
        self.look(app);
    }

    /// The file as a document, an entry a row of a list of which only what is in sight is made.
    fn document(&self, kit: &Kit, app: &App, file: &File, size: (i32, i32)) -> Node {
        if file.blocks.is_empty() && self.marks.is_empty() {
            let name = app.assistant();
            let words = format!("Empty: {name} writes here as it learns, or switch to Edit and write it yourself.");
            return kit.words(&words, false, true).with(Modifier::Padding(0, kit.px(8.0), 0, 0));
        }
        let (beside, apart) = self.marked(file);
        let (edge, blocks) = (kit.px(8.0), file.blocks.len());
        let last = blocks + apart.len() - 1;
        let row = |at: usize| {
            let (over, under) = (if at == 0 { edge } else { 0 }, if at == last { edge } else { 0 });
            let words = |at: &usize| self.mark(kit, app, *at);
            let of = if at < blocks {
                let marks = beside.iter().filter(|(block, _)| *block == at).map(|(_, mark)| words(mark));
                let entry = self.laid(kit, app, &file.blocks[at..=at], size.0);
                Node::column(0, Bias::START, std::iter::once(entry).chain(marks).collect())
            } else {
                words(&apart[at - blocks])
            };
            of.outside(vec![Modifier::Padding(0, over, 0, under)])
        };
        self.list.draw((kit, READING), size, (last + 1, edge), row)
    }

    /// Blocks as an answer's are drawn, `width` pixels wide.
    fn laid(&self, kit: &Kit, app: &App, blocks: &[Block], width: i32) -> Node {
        let sheet = Sheet {
            kit,
            pool: &app.builder.cards,
            names: &self.cards,
            faces: &app.faces,
            corner: &|card| app.builder.listed(card),
            phone: app.builder.form.phone(),
            pictured: false,
        };
        sheet.blocks(blocks, width)
    }

    /// The file open, in `width` × `height` pixels.
    fn pane(&self, kit: &Kit, app: &App, (width, height): (i32, i32)) -> Node {
        let mut parts = vec![self.head(kit, app)];
        let showing = self.versions.as_ref().filter(|of| of.showing);
        parts.extend(self.versions.as_ref().filter(|of| !of.showing).and_then(|of| of.moved(kit)));
        let paged = self.file.as_ref().filter(|file| self.editing && file.paged());
        parts.extend(paged.map(|file| self.paging(kit, file)));
        let within = Constraints { min_height: 0, max_height: INFINITY, ..Constraints::up_to(width, 0) };
        let gap = kit.px(10.0);
        let taken: i32 = parts.iter().map(|part| measure(part, within).bounds.height + gap).sum();
        // Kotlin's is never under 140 dp, and its foot, with the caret, is out of sight on a phone lying down.
        let tall = (height - taken).min(kit.px(PANE)).max(kit.px(tokens().grid.line as f32));
        let size = (width, tall);
        let own = || match (&self.brain, &self.file, &self.unread) {
            (Some(brain), ..) => brain.draw(kit, app, size, self.writing.as_ref()),
            (_, _, Some(why)) => {
                kit.words(&format!("This file cannot be read, and nothing is written over it: {why}"), false, false)
            }
            (_, None, None) => kit.words("Reading\u{2026}", false, true).with(Modifier::HeightIn(tall, INFINITY)),
            (_, Some(_), None) if self.editing => self.written(kit, size),
            (_, Some(file), None) => self.document(kit, app, file, size),
        };
        parts.push(
            showing.map_or_else(own, |of| of.draw(kit, app, size, &|blocks| self.laid(kit, app, blocks, size.0))),
        );
        Node::column(gap, Bias::START, parts).with(Modifier::Width(width))
    }
}

/// Whether something typed waits, the words as an action says it.
const fn save_said(waits: bool) -> &'static str {
    if waits { "Save" } else { "Saved" }
}

impl Dialog for Memory {
    fn title(&self, app: &App) -> String {
        format!("{}'s brain", app.assistant())
    }

    fn describes(&self, app: &App) -> Option<String> {
        let name = app.assistant();
        Some(format!(
            "The markdown {name} thinks with. Read it, or edit it: entries are the lines that start with a dash, and what \
             you save is what it reads next."
        ))
    }

    fn width(&self) -> f32 {
        1080.0
    }

    fn scrolls(&self) -> bool {
        false
    }

    fn shows_cards(&self) -> bool {
        true
    }

    /// The files, the head of the one read, and some lines of it; the files stand over it on a narrow window.
    fn least(&self, kit: &Kit, app: &App, room: i32) -> f32 {
        kit.text_scale * if parts::under(kit, room, BESIDE) && !parts::lying(app) { 300.0 } else { 180.0 }
    }

    fn fitted(&self) -> bool {
        true
    }

    fn body_in(&self, kit: &Kit, app: &App, (width, height): (i32, i32)) -> Node {
        // On a phone lying down the files stand beside the one read: under them one line of it was left (B1262).
        let lying = parts::lying(app);
        if !lying && parts::under(kit, width, BESIDE) {
            let gap = kit.px(12.0);
            let most = (height * 3 / 10).min(kit.px(LIST_OVER));
            let list = self.files(kit, app, (width, most));
            let within = Constraints { min_height: 0, max_height: INFINITY, ..Constraints::up_to(width, 0) };
            let taken = measure(&list, within).bounds.height + gap;
            let pane = self.pane(kit, app, (width, height - taken));
            return Node::column(gap, Bias::START, vec![list, pane]);
        }
        let (gap, wide) = (kit.px(20.0), kit.px(if lying { LIST_LYING } else { LIST_WIDE }));
        let list = self.files(kit, app, (wide, height.min(kit.px(LIST_TALL))));
        let pane = self.pane(kit, app, (width - wide - gap, height));
        Node::row(gap, Bias::START, vec![list, pane])
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let waits = self.typed.is_some();
        let save = ActionStyle { primary: true, disabled: !waits, ..ActionStyle::default() };
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        let document = match () {
            () if self.path.starts_with("guides/") => Some("View its notes"),
            () if self.path == MemoryKind::User.file() => Some("Open as your profile"),
            () => None,
        };
        let document = document.map(|words| kit.action(words, opens).pressing(Press::new(DOCUMENT)));
        let own = [
            kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE)),
            kit.action(save_said(waits), save).pressing(Press::new(SAVE).unless(!waits, Some("Nothing changed"))),
        ];
        document.into_iter().chain(own).collect()
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name != TEXT {
            self.writing = None;
        }
        if let Some(at) = name.strip_prefix(FILE).and_then(|at| at.parse::<usize>().ok()) {
            let path = self.groups.iter().flat_map(|(_, files)| files).nth(at).cloned();
            // Moving to another keeps what was typed: nothing is lost to a press.
            if let Some(path) = path.filter(|path| *path != self.path)
                && self.leaves(app)
            {
                self.turn(app, &path);
            }
            return After::Stays;
        }
        if let Some(at) = name.strip_prefix(UNMARK).and_then(|at| at.parse::<usize>().ok()) {
            self.unmark(app, at, true);
            return After::Stays;
        }
        if let Some(at) = name.strip_prefix(LET_BE).and_then(|at| at.parse::<usize>().ok()) {
            self.unmark(app, at, false);
            return After::Stays;
        }
        if name.starts_with(CARD) {
            if let Some(id) = hands::reads(app, name) {
                app.desk.viewing = Some(id);
            }
            return After::Stays;
        }
        if let Some((id, brain)) = name.strip_prefix(supported::ADD).zip(self.brain.as_mut()) {
            brain.adds(app, id);
            return After::Stays;
        }
        if let Some((id, brain)) = name.strip_prefix(brain::AGAIN).zip(self.brain.as_mut()) {
            brain.never_again(app, id);
            return After::Stays;
        }
        if name.starts_with(ruled::OWN) {
            if let Some(brain) = self.brain.as_mut() {
                brain.ruled.chose(app, name);
            }
            return After::Stays;
        }
        if name.starts_with(sleep::OWN) {
            if let Some(sleep) = self.brain.as_mut().and_then(|brain| brain.sleep.as_mut()) {
                if name == sleep::MINUTES {
                    self.writing = Some(sleep.write());
                } else {
                    sleep.chose(name);
                }
            }
            return After::Stays;
        }
        if name.starts_with(versions::OWN) {
            if self.leaves(app)
                && let Some(of) = &mut self.versions
                && of.chose(app, name)
            {
                self.look(app);
            }
            return After::Stays;
        }
        match name {
            READ if self.save(app) => {
                self.editing = false;
                self.shows_versions(false);
            }
            VERSIONS if self.save(app) => {
                self.editing = false;
                self.shows_versions(true);
            }
            EDIT => {
                self.editing = true;
                self.shows_versions(false);
                self.write();
            }
            TEXT => self.write(),
            BEFORE if self.leaves(app) => self.page = self.page.saturating_sub(1),
            AFTER if self.leaves(app) => self.page += 1,
            SAVE => _ = self.save(app),
            CLOSE if self.leaves(app) => return After::Closes,
            DOCUMENT if self.leaves(app) => {
                match self.path.strip_prefix("guides/").and_then(|name| name.strip_suffix(".md")) {
                    Some(deck) => hands::open_notes(app, Some(deck)),
                    None => hands::open_profile(app),
                }
                return After::Closes;
            }
            _ => {}
        }
        After::Stays
    }

    fn back(&mut self, app: &mut App) -> bool {
        !self.leaves(app)
    }

    fn put_away(&mut self, app: &mut App) {
        self.save(app);
    }

    fn out_of_sight(&mut self, app: &mut App) {
        // What the disk refuses, or what was changed meanwhile and is never written over, waits with what it was written over.
        if !self.save(app)
            && let (Some(file), Some(typed)) = (&self.file, &self.typed)
        {
            let of = self.path.split_once('/').and_then(|(_, name)| name.split('.').next()).unwrap_or_default().into();
            let (page, was) = (self.page.to_string(), file.raw.clone().unwrap_or_default());
            let word = Word { text: typed.clone(), base: was, about: page };
            let words = [(TEXT.to_string(), word)].into();
            drafts::put(app, &kept_by(&self.path), Draft { of, words });
        }
    }

    fn saves(&mut self, app: &mut App) -> Option<After> {
        self.save(app);
        Some(After::Stays)
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        self.follow.set(true);
        parts::edits(&mut self.writing, change)
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.takes(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Query(words))
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|writing| writing.field.text())
    }

    fn moves(&mut self, list: &str, pixels: f32) -> Option<bool> {
        match list {
            READING => Some(self.list.scrolled(pixels)),
            brain::ITEMS => self.brain.as_ref().map(|brain| brain.scrolled(pixels)),
            versions::ROWS => self.versions.as_ref().map(|of| of.scrolled(pixels)),
            WRITING => {
                let was = self.down.get();
                self.down.set((was + pixels.round() as i32).clamp(0, self.most.get()));
                Some(self.down.get() != was)
            }
            _ => None,
        }
    }

    fn lives(&mut self, app: &mut App, _: bool, _: i64) -> bool {
        let brain = self.brain.as_mut().is_some_and(|brain| brain.hears(app));
        let brain = self.versions.as_mut().is_some_and(Versions::hears) || brain;
        let Some(work) = &self.work else { return brain };
        match work.next() {
            None => return brain,
            Some(Came::Found(Ok(file))) => {
                self.file = Some(file);
                self.page = self.page.min(self.file.as_ref().map_or(1, File::pages) - 1);
                self.take_up(app);
            }
            Some(Came::Found(Err(why)) | Came::Died(why)) => self.unread = Some(why),
            Some(Came::Over) => self.unread = Some("the reading of it ended early".to_string()),
        }
        self.work = None;
        true
    }
}

/// Whether everything Ai remembers is to go (`Forget everything`): asked, and said what goes with it.
pub(super) struct Forgetting;

/// This desk's own id in Ai's folder (`CrewSchedules.DESK_FILE`).
const DESK: &str = "run/desk-id";
const KEEP: &str = "ai:forget:cancel";
const FORGET: &str = "ai:forget:everything";

impl Dialog for Forgetting {
    fn title(&self, _: &App) -> String {
        "Forget everything".to_string()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let name = app.assistant();
        Some(format!(
            "{name}'s memory, the skills it wrote and every conversation will be deleted. Its connections stay. This \
             cannot be undone."
        ))
    }

    fn width(&self) -> f32 {
        384.0
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(KEEP)),
            kit.action("Forget everything", primary).pressing(Press::new(FORGET)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            KEEP => After::Closes,
            FORGET => {
                let left = forget_everything(app);
                let name = app.assistant();
                // `forgotWords(name, left)`.
                let said = match left {
                    0 => format!("{name} forgot everything"),
                    1 => format!("{name} forgot everything but one file, which would not go"),
                    left => format!("{name} forgot everything but {left} files, which would not go"),
                };
                app.note(said);
                After::Closes
            }
            _ => After::Stays,
        }
    }
}

/// `forgetEverything`: what runs is stopped and what waits to be kept let go, this desk's schedules are taken out of the
/// synced list, and every file of its memory, its skills and its conversations is deleted. How many would not go.
fn forget_everything(app: &mut App) -> usize {
    app.with(|ai: &mut AiState, _| ai.forgets());
    apart::forgets(app);
    drafts::forget_all(app);
    // A study going, or waiting for a login, stops for good: it would write the forgotten guide again.
    let unsaid = app.with(|studies: &mut study::Studies, _| studies.let_go(true));
    // Every crew stopped and let go of before the folders are emptied: none writes itself down again.
    if let Some(engine) = super::crews::engine(app) {
        engine.forget();
    }
    super::review::forgotten(app);
    let no_nights = super::nights::forgotten(app);
    let Some(root) = app.folder.clone() else { return 0 };
    // Before `run/` is emptied, and with it this desk's id.
    let mut left = unsaid + usize::from(forget_schedules(&root).is_err());
    let own = [persona::FILE, MemoryKind::User.file(), MemoryKind::Agent.file()];
    let own = own.iter().map(|file| format!("{FOLDER}/{file}"));
    // Asked of each, there or not: one that is not may lie half written beside its place (B1375).
    let mut files: Vec<String> = own.collect();
    for folder in deck_learning::FORGOTTEN {
        left += below(&root, &format!("{FOLDER}/{folder}"), &mut files);
    }
    // The other versions sync put aside of Ai's own files hold what they held.
    left += below(&root, &format!("{}/{FOLDER}", crate::sync::ASIDE), &mut files);
    // One that is not there is no longer kept: it went with the file it was to be, or never was.
    let gone = |file: &String| root.is_none(file);
    left += files.iter().filter(|file| root.remove_file(file).is_err() && !gone(file)).count();
    // What the person said of this device is no memory of Ai's.
    left + usize::from(no_nights.is_some_and(|no| to_disk(&root, nights::SWITCH, &no.write()).is_err()))
}

/// The files below `at`, the half-written ones too (B1375), put to `files`, and how many places there would not be looked into. One of
/// them keeps no other from being found: a folder that does not list whole is gone through name by name.
fn below(root: &DataRoot, at: &str, files: &mut Vec<String>) -> usize {
    if let Ok(all) = root.files_and_halves(at) {
        files.extend(all);
        return 0;
    }
    let Ok(names) = root.list(at) else { return 1 };
    let mut left = 0;
    for name in names.iter().filter(|name| !name.starts_with('.') || halves::own(name) != **name) {
        let one = format!("{at}/{name}");
        match root.file_path(&one) {
            Ok(path) if path.is_dir() => left += below(root, &one, files),
            Ok(_) => files.push(one),
            Err(_) => left += 1,
        }
    }
    left
}

/// `CrewSchedules.forgetHere()`: the schedules made on this desk gone from the list every device keeps, and every other desk's
/// left in it, or a sync would delete them everywhere.
fn forget_schedules(root: &DataRoot) -> Result<(), String> {
    let desk = on_disk(root, DESK)?.unwrap_or_default();
    let all = schedules::read(on_disk(root, schedules::PATH)?.as_deref());
    let left = schedules::forget(&all, kotlin::trim(&desk));
    if left == all {
        return Ok(());
    }
    to_disk(root, schedules::PATH, &schedules::write(&left).map_err(|why| why.what)?)
}
