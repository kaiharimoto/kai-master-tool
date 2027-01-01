//! The guides' files, `ai/guides/…` in the data folder, and what of reading them outlives the reader (`AiFiles`,
//! `GuideShelf.kt`, `saveGuideMarks`). Every write reads its file again first, keeps what it does not know, and never puts
//! anything in the place of a file it cannot read.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use neue_core::ai::deck_learning;
use neue_core::ai::drafts::{Draft, Word};
use neue_core::ai::exam::author_exam;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::playbook::playbook::{self, Playbook};
use neue_core::ai::report::book::book_notes::{self, BookNotes, Kept};
use neue_core::ai::report::book::guide_book;
use neue_core::ai::report::book::own_words::{self, OwnWords};
use neue_core::ai::report::{reader_guide, session_report};
use neue_core::ai::seminar::seminar;
use neue_core::json::Element;
use neue_core::kotlin;
use neue_profile::DataRoot;

use super::suggestions::Asking;
use crate::drafts;
use crate::library;
use crate::shell::{App, Held};
use crate::sync;
use crate::work::{Asked, Came, Tell, Work};

/// A note's words, and a suggestion's, among what is kept of a guide.
const NOTED: &str = "note|";
const ASKED: &str = "ask|";

/// What reading keeps while the app is open: where each guide was left, and the step each line and stepper shows.
#[derive(Debug, Default)]
pub struct Books {
    /// Moved on whenever a file of a guide is written (`bookVersion`).
    pub version: u64,
    /// The row each deck's guide was left at (`bookPlaces`).
    pub places: HashMap<String, (String, i32)>,
    /// What was half written in each deck's guide when it was left (`guideDrafts`).
    pub left: HashMap<String, Left>,
    /// Where a deck's guide is to open, once (`bookLanding`).
    pub landing: HashMap<String, String>,
    /// The step a line's board shows, by the line's id (`LineSteps`).
    pub steps: HashMap<String, usize>,
    /// The frame a stepper shows, by its id (`StepperFrames`).
    pub frames: HashMap<String, usize>,
    /// Where a dialog over the reader asked it to go.
    pub jump: Option<String>,
    /// Something asked of the reader by a dialog over it, by the name of the reader's own control for it.
    pub asked: Option<String>,
    /// A file chosen as artwork for a guide's home: its name, and what it holds.
    pub picked: Option<(String, Vec<u8>)>,
    /// The passage a card's own page asked it to go to: the block, its section, and the card.
    pub passage: Option<(String, String, i32)>,
}

/// What is neither kept nor cancelled as a guide is left, to be there again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Left {
    /// The notes.
    pub notes: Vec<Begun>,
    /// The words for suggestions, and the pass they were being written in.
    pub asking: (String, Vec<Asking>),
}

/// A note begun on a block, neither kept nor cancelled (`NoteDraft`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Begun {
    /// The block.
    pub block: String,
    /// What is written so far.
    pub text: String,
    /// What the note said when it was begun.
    pub base: String,
}

impl Held for Books {
    fn make(_: &App) -> Self {
        Self::default()
    }
}

/// What is half written in each guide that was left, as the app goes out of sight; the one that is open says its own after it.
pub(crate) fn out_of_sight(app: &App) {
    if crate::GUESTS_ALONE {
        return;
    }
    for (deck, left) in app.held::<Books>().into_iter().flat_map(|books| &books.left) {
        drafts::put(app, &left_key(deck), left.draft(deck));
    }
}

/// What was half written in the guide of `deck` when the app was last there, left where the reader takes it up.
pub(super) fn take_up(app: &mut App, deck: &str) {
    let Some(draft) = drafts::take(app, &left_key(deck)) else { return };
    let (mut left, marks) = (Left::of(&draft), marks(app, deck));
    // One that was kept before the app ended some other way is half written no more.
    left.notes.retain(|begun| marks.of(&begun.block).is_none_or(|mark| mark.note != begun.text));
    app.with(|books: &mut Books, _| {
        books.left.entry(deck.to_string()).or_insert(left);
    });
}

pub(super) fn left_key(deck: &str) -> String {
    format!("reader|{deck}")
}

impl Left {
    /// The same, to be kept: a note by its block, and the words for a suggestion by what they are for, with the run they are about.
    pub(super) fn draft(&self, deck: &str) -> Draft {
        let mut draft = Draft::of(deck);
        for note in &self.notes {
            draft = draft.with(&format!("{NOTED}{}", note.block), &note.text, &note.base);
        }
        let (pass, asking) = &self.asking;
        for ask in asking {
            let quote = ask.quote.map(|(from, to)| format!("{from} {to} {}", ask.quoted)).unwrap_or_default();
            let word = Word { text: ask.text.clone(), base: ask.base.clone(), about: format!("{pass}\n{quote}") };
            draft.words.insert(format!("{ASKED}{}", ask.key), word);
        }
        draft
    }

    fn of(draft: &Draft) -> Self {
        let mut left = Left::default();
        for (name, word) in &draft.words {
            let (text, base) = (word.text.clone(), word.base.clone());
            if let Some(block) = name.strip_prefix(NOTED) {
                left.notes.push(Begun { block: block.to_string(), text, base });
            } else if let Some(key) = name.strip_prefix(ASKED) {
                let (pass, quote) = word.about.split_once('\n').unwrap_or_default();
                let mut quote = quote.splitn(3, ' ');
                let run = quote.next().and_then(|n| n.parse().ok()).zip(quote.next().and_then(|n| n.parse().ok()));
                let quoted = quote.next().unwrap_or_default().to_string();
                left.asking.0 = pass.to_string();
                left.asking.1.push(Asking { key: key.to_string(), text, base, quote: run, quoted });
            }
        }
        left
    }
}

/// `bookChanged()`: a guide's file was written here, so whoever shows it reads it again, and it goes out with the next sync.
pub fn changed(app: &mut App) {
    came(app);
    sync::book_changed(app);
}

/// A sync or a restore wrote one.
pub fn came(app: &mut App) {
    app.with(|books: &mut Books, _| books.version += 1);
}

/// Now, in milliseconds.
pub(super) fn now() -> i64 {
    library::now()
}

/// Where a file of Ai's folder is in the app's.
fn placed(path: &str) -> String {
    format!("ai/{path}")
}

/// `AiFiles.read(path)`: what the file says; none where it is not there or is no text.
pub fn read(app: &App, path: &str) -> Option<String> {
    String::from_utf8(app.folder.as_ref()?.read(&placed(path)).ok()?).ok()
}

/// Which words of `deck`'s guide are the person's own; none where that cannot be read, or a later app wrote it.
pub fn own_words(app: &App, deck: &str) -> Option<OwnWords> {
    let path = own_words::path(deck);
    let text = read(app, &path);
    if text.is_none() && there(app, &path) { None } else { own_words::read(text.as_deref()) }
}

/// The same changed by the person's press.
///
/// # Errors
///
/// It does not read, or the folder would not take it: in the words said to the person.
pub fn change_own(app: &App, deck: &str, change: impl FnOnce(OwnWords) -> OwnWords) -> Result<(), String> {
    app.books.with(|| {
        let was =
            own_words(app, deck).ok_or("Which words of this guide are yours cannot be read. Nothing was changed.")?;
        let text = own_words::write(&change(was)).map_err(|why| why.what)?;
        write(app, &own_words::path(deck), &text)
    })
}

/// Where this device keeps that the reader shows whose the words are.
const SHOWN: &str = "run/own-words.txt";

/// Whether the reader shows which words are the person's: off until they ask for it, on this device alone.
pub fn shows_own(app: &App) -> bool {
    read(app, SHOWN).as_deref() == Some("on")
}

/// The same turned on or off.
///
/// # Errors
///
/// The folder would not take it.
pub fn show_own(app: &App, on: bool) -> Result<(), String> {
    write(app, SHOWN, if on { "on" } else { "off" })
}

/// Whether the file is there at all, readable or not.
pub fn there(app: &App, path: &str) -> bool {
    let path = placed(path);
    let Some((folder, name)) = path.rsplit_once('/') else { return false };
    let listed = app.folder.as_ref().and_then(|root| root.list(folder).ok());
    listed.is_some_and(|names| names.iter().any(|n| n == name))
}

/// `AiFiles.write(path, text)`: the whole file in one step.
///
/// # Errors
///
/// The window keeps nothing, or the folder would not take it: in the words said to the person.
pub fn write(app: &App, path: &str, text: &str) -> Result<(), String> {
    let Some(root) = &app.folder else { return Err("This window keeps nothing, so nothing was saved.".to_string()) };
    write_in(root, path, text)
}

fn write_in(root: &DataRoot, path: &str, text: &str) -> Result<(), String> {
    let path = placed(path);
    let folder = path.rsplit_once('/').map_or("ai", |(folder, _)| folder);
    let kept = root.create_dir(folder).and_then(|()| root.write(&path, text.as_bytes()));
    kept.map_err(|why| why.to_string())
}

/// The hash of what Ai keeps on a deck, as a chapter says which notes it was written from.
pub fn notes_hash(app: &App, deck: &str) -> Option<String> {
    let text = read(app, &ai_memory::path(MemoryKind::Guide, Some(deck)))?;
    (!kotlin::is_blank(&text)).then(|| reader_guide::hash_of(&text))
}

/// `guideChapters`: how many chapters each of `ids`' guides has, for those with any. Titles are no identities: a copy can
/// share a name with a deck that has a guide.
pub fn chapters<'a>(app: &App, ids: impl Iterator<Item = &'a str>) -> HashMap<String, usize> {
    app.folder.as_ref().map(|root| chapters_in(root, ids)).unwrap_or_default()
}

fn chapters_in<'a>(root: &DataRoot, ids: impl Iterator<Item = &'a str>) -> HashMap<String, usize> {
    with_guides(root, ids)
        .into_iter()
        .map(|id| (id.to_string(), count(root, id)))
        .filter(|(_, count)| *count > 0)
        .collect()
}

/// Those of `ids` that have a guide. Most decks have none: the folder is asked once what is in it, and not once for every deck.
fn with_guides<'a>(root: &DataRoot, ids: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let books: HashSet<String> = root.list(&placed("guides")).unwrap_or_default().into_iter().collect();
    ids.filter(|id| guide_book::path(id).strip_prefix("guides/").is_some_and(|name| books.contains(name))).collect()
}

/// How many chapters each guide has, by its file as long and as old as this: a book is read whole for it, once until it changes.
static COUNTED: Mutex<Option<HashMap<PathBuf, (Aged, usize)>>> = Mutex::new(None);

/// How long a file is, and when it was written.
type Aged = (u64, SystemTime);

/// More guides than this are counted away from the window: a long one takes ten milliseconds, and many times that from a slow disk.
const MANY: usize = 4;

/// The guide of the deck called `id`, and how it is now; none where there is none.
fn aged(root: &DataRoot, id: &str) -> Option<(PathBuf, Aged)> {
    let path = root.file_path(&placed(&guide_book::path(id))).ok()?;
    let there = path.metadata().ok()?;
    Some((path, (there.len(), there.modified().ok()?)))
}

/// The chapters of a guide as it is now, where they were counted.
fn counted(path: &PathBuf, now: Aged) -> Option<usize> {
    let kept = COUNTED.lock().unwrap_or_else(PoisonError::into_inner);
    kept.as_ref()?.get(path).filter(|(was, _)| *was == now).map(|(_, count)| *count)
}

/// The chapters of the guide of the deck called `id`, counted where they were not.
fn count(root: &DataRoot, id: &str) -> usize {
    let Some((path, now)) = aged(root, id) else { return 0 };
    if let Some(count) = counted(&path, now) {
        return count;
    }
    let text = root.read(&placed(&guide_book::path(id))).ok().and_then(|bytes| String::from_utf8(bytes).ok());
    let count = guide_book::read(text.as_deref()).map_or(0, |b| b.chapters.len());
    let mut kept = COUNTED.lock().unwrap_or_else(PoisonError::into_inner);
    kept.get_or_insert_default().insert(path, (now, count));
    count
}

/// `produceState(guideChapters)`: [`chapters`] as far as they are known, and the counting of the rest, begun away from the window
/// where they are many. Once that is over, [`chapters`] knows them all.
pub(crate) fn chapters_so_far<'a>(
    app: &App,
    ids: impl Iterator<Item = &'a str>,
) -> (HashMap<String, usize>, Option<Work<()>>) {
    let Some(root) = &app.folder else { return (HashMap::new(), None) };
    let ids = with_guides(root, ids);
    let fresh = |id: &&str| aged(root, id).is_none_or(|(path, now)| counted(&path, now).is_some());
    let (known, rest): (Vec<&str>, Vec<&str>) = ids.iter().copied().partition(fresh);
    if rest.len() > MANY {
        let (root, rest) = (root.clone(), rest.into_iter().map(String::from).collect::<Vec<_>>());
        let counts = move |asked: &Asked, _: &_| {
            for id in rest.iter().take_while(|_| !asked.stopped()) {
                count(&root, id);
            }
        };
        if let Ok(work) = Work::begin("the guides", app.waker.clone(), counts) {
            return (chapters(app, known.into_iter()), Some(work));
        }
    }
    (chapters(app, ids.into_iter()), None)
}

/// [`chapters`] of a library's decks, counted away from the window: all of them where they come within `patience`, and else the
/// counting that goes on, which tells them all at its end.
pub(crate) fn chapters_within(
    app: &App,
    ids: &[String],
    patience: Duration,
) -> Result<HashMap<String, usize>, Work<HashMap<String, usize>>> {
    let Some(root) = app.folder.clone() else { return Ok(HashMap::new()) };
    let (own, theirs) = (root.clone(), ids.to_vec());
    let counts = move |_: &Asked, tell: &Tell<_>| tell.say(chapters_in(&own, theirs.iter().map(String::as_str)));
    match Work::begin("the guides", app.waker.clone(), counts) {
        Ok(work) => match work.within(patience) {
            Some(Came::Found(all)) => Ok(all),
            Some(_) => Ok(HashMap::new()),
            None => Err(work),
        },
        Err(_) => Ok(chapters_in(&root, ids.iter().map(String::as_str))),
    }
}

/// Whether the counting that [`chapters_so_far`] began has come to its end now. One that died says nothing: its guides go unlisted.
pub(crate) fn counted_all(counting: &mut Option<Work<()>>) -> bool {
    let came = counting.as_ref().and_then(Work::next);
    if matches!(came, Some(Came::Over | Came::Died(_))) {
        *counting = None;
    }
    matches!(came, Some(Came::Over))
}

/// The person's marks on `deck`'s guide.
pub fn marks(app: &App, deck: &str) -> BookNotes {
    book_notes::read(read(app, &book_notes::path(deck)).as_deref())
}

/// `saveGuideMarks`: what changed from `base` to `next`, put into the file as it is now.
///
/// # Errors
///
/// The file cannot be read, a mark changed elsewhere since, or it would not be written: in the words said to the person.
pub fn save_marks(app: &App, deck: &str, base: &BookNotes, next: &BookNotes) -> Result<(), String> {
    app.books.with(|| save_marks_held(app, deck, base, next))
}

fn save_marks_held(app: &App, deck: &str, base: &BookNotes, next: &BookNotes) -> Result<(), String> {
    let path = book_notes::path(deck);
    let text = read(app, &path);
    if text.is_none() && there(app, &path) {
        return Err("Your notes could not be read. Try again.".to_string());
    }
    let latest = book_notes::read(text.as_deref());
    if latest.unread.iter().any(|e| !matches!(e, Element::Object(_) | Element::Array(_))) {
        return Err("Your saved notes could not be read. Check your original copies before editing.".to_string());
    }
    let of = |notes: &BookNotes, block: &str| notes.marks.iter().rfind(|m| m.mark.block == block).cloned();
    let blocks = base.marks.iter().chain(&next.marks).map(|m| m.mark.block.clone());
    let changed: HashSet<String> = blocks.filter(|b| of(base, b) != of(next, b)).collect();
    if changed.is_empty() {
        return Ok(());
    }
    // The file's own first mark on a passage is the one it is known by (`latest.of`).
    let first = |block: &str| latest.marks.iter().find(|m| m.mark.block == block).cloned();
    if !changed.iter().map(|b| (b, first(b))).all(|(b, now)| now == of(base, b) || now == of(next, b)) {
        return Err("A mark on this passage changed. Check the latest note and try again.".to_string());
    }
    let apart = |notes: &BookNotes, mine: bool| {
        notes.marks.iter().filter(|m| changed.contains(&m.mark.block) == mine).cloned().collect::<Vec<Kept>>()
    };
    let marks = apart(&latest, false).into_iter().chain(apart(next, true)).collect();
    let mut out = latest.clone();
    out.marks = marks;
    let out = book_notes::write(&out).map_err(|_| "Your note could not be saved. Try again.")?;
    write(app, &path, &out)
}

/// `forgetDeckLearning`: everything Ai learned of a deck that is deleted goes with it, its guide and the person's marks on
/// it among them (`DeckLearning`, the one list).
pub fn forget(app: &App, deck: &str) {
    drafts::forget(app, deck);
    let Some(root) = &app.folder else { return };
    let sittings = root.list(&placed(author_exam::DIR)).unwrap_or_default();
    let mut files: Vec<String> = deck_learning::paths(deck, &sittings).iter().map(|path| placed(path)).collect();
    files.extend(deck_learning::outside(deck));
    for folder in deck_learning::folders(deck).iter().map(|dir| placed(dir)).chain([seminar::audio_dir(deck)]) {
        files.extend(root.files_and_halves(&folder).unwrap_or_default());
    }
    for file in files {
        // One that is not there, or will not go, keeps none of the others.
        let _ = root.remove_file(&file);
    }
}

/// `carryLearning`: a copy of a deck takes what was learned of it, and never in the place of something it has.
///
/// # Errors
///
/// The first file the folder would not take, in words: the rest are written all the same.
pub fn carry(root: &DataRoot, from: &str, to: &str) -> Result<(), String> {
    let mut all_kept = Ok(());
    if from == to {
        return all_kept;
    }
    let read = |path: &str| String::from_utf8(root.read(&placed(path)).ok()?).ok();
    for (source, copy) in deck_learning::carried(from, to) {
        let Some(text) = read(&source).filter(|_| read(&copy).is_none()) else { continue };
        // What names its deck is made to name the copy.
        let text = if source == session_report::path(from) {
            let mut all = session_report::read(Some(&text));
            for report in &mut all {
                report.deck_id = to.to_string();
            }
            session_report::write(&all).unwrap_or(text)
        } else if source == playbook::path(from) {
            let own = playbook::read(Some(&text), to);
            own.and_then(|b| playbook::write(&Playbook { deck_id: to.to_string(), ..b }).ok()).unwrap_or(text)
        } else {
            text
        };
        all_kept = all_kept.and(write_in(root, &copy, &text));
    }
    all_kept
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words for a suggestion come back in their pass and on the run they are about, whatever is in it.
    #[test]
    fn what_was_left_half_written_is_read_again_as_it_was() {
        let ask = |key: &str, quote: Option<(usize, usize)>, quoted: &str| Asking {
            key: key.into(),
            text: "Plainer".into(),
            base: String::new(),
            quote,
            quoted: quoted.into(),
        };
        let note = Begun { block: "a|b".into(), text: "Say it".into(), base: "Said".into() };
        let asks = vec![ask("change|ch|s|a", Some((2, 9)), "two  \nwords"), ask("rename|ch", None, "")];
        let left = Left { notes: vec![note], asking: ("p-1".into(), asks) };
        assert_eq!(Left::of(&left.draft("deck")), left);
        assert_eq!(Left::default().draft("deck").words.len(), 0);
    }
}
