//! What a study's own tools do (`CourseStudies.tool`): its chapters and replays read, its notes kept, its browser moved. They
//! answer a study's step alone, never the conversation on the panel, and each is judged by the same policy as every tool
//! before it comes here. What the browser does is done off the window's thread.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use neue_core::ai::chat::Image;
use neue_core::ai::course::browse_guard::{self, PageElement};
use neue_core::ai::course::chapters::{self, part};
use neue_core::ai::course::course::{self, Chapter, ChapterKind, ChapterState, Course};
use neue_core::ai::course::course_reading as reading;
use neue_core::ai::course::db_replay;
use neue_core::ai::course::page_snapshot;
use neue_core::ai::course::replay_stats;
use neue_core::ai::course::study_chunks;
use neue_core::ai::course::study_queue;
use neue_core::ai::course::transcript;
use neue_core::ai::course::web_surface::{Fault, Loaded, WebSurface};
use neue_core::ai::course_tools;
use neue_core::ai::tool_spec::{bool, int, ints, objects, string};
use neue_core::ai::vision::sight::{self, Sight};
use neue_core::ai::web::{html_text, one_line, untrusted};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::search::card_index::CardIndex;

use super::engine::{Engine, MOVED, Trouble, logged_out};
use super::pictures;
use super::run::PAGE_CAP;
use crate::tools::{Answer, Desk, Group, Reply, Study, away, units};

/// `NOTES_CAP`: one chapter's or replay's notes, all told.
const NOTES_CAP: usize = 300_000;
/// `NOTES_FULL`.
const NOTES_FULL: &str =
    "The notes have reached their limit for this part: write what is left into the playbook instead.";
/// `CARDS_AT_ONCE`.
const CARDS_AT_ONCE: usize = 40;
/// `FRAMES_AT_ONCE`.
const FRAMES_AT_ONCE: usize = 6;
/// `HELD_OUT`.
const HELD_OUT: &str = "That replay is held out for the exam: it is never opened in the study.";
/// How many of a page's things to press are listed.
const PRESSED: usize = 150;
/// How much is read at once.
const PART: i32 = chapters::PART;

/// The study's tools, answered by its engine.
pub(super) struct StudyTools(pub Arc<Engine>);

impl Group for StudyTools {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        if !course_tools::names().iter().any(|n| n == name) {
            return None;
        }
        let Some(study) = desk.caller.study.clone() else {
            return Some(Answer::fail(format!("{name} answers only while a course is studied.")).into());
        };
        let (engine, name, i) = (Arc::clone(&self.0), name.to_string(), i.clone());
        Some(away(desk.app, "a study's tool", move || engine.tool(&name, &i, &study)))
    }
}

/// `sections(i)`: the sections a read is limited to; none for the whole.
fn sections(i: &Object) -> Option<(i32, i32)> {
    let first = int(i, "section")?;
    Some((first, int(i, "through").unwrap_or(first).max(first)))
}

/// `shown(text, only)`.
fn shown(text: &str, only: Option<(i32, i32)>) -> String {
    let Some((first, last)) = only else { return reading::numbered(text) };
    let some = reading::only(text, first, last);
    if kotlin::is_blank(&some) {
        format!("(No sections {first}\u{2013}{last}: the text has {}.)", reading::sections(text).len())
    } else {
        some
    }
}

fn ranged(only: Option<(i32, i32)>) -> String {
    only.map(|(first, last)| format!(" \u{a7}{first}\u{2013}\u{a7}{last}")).unwrap_or_default()
}

/// `place(url)`: an address as a place to compare.
pub(super) fn place(url: &str) -> String {
    let after = url.split_once("://").map_or(url, |(_, after)| after);
    let lower = kotlin::lowercase(after);
    let bare = lower.strip_prefix("www.").unwrap_or(&lower);
    let bare = bare.split('?').next().unwrap_or_default().split('#').next().unwrap_or_default();
    bare.trim_end_matches('/').to_string()
}

/// An address as the one page it is, to say whether a page is still the one it was: whole up to the `#`, for two lessons may
/// differ in no more than what follows the `?`; less what a player writes there as it plays.
pub(super) fn page_at(url: &str) -> String {
    const PLAYS: [&str; 4] = ["t", "time", "position", "progress"];
    let url = url.split('#').next().unwrap_or_default();
    let asks = url.split_once('?').map_or("", |(_, asks)| asks);
    let plays = |one: &str| PLAYS.contains(&&*kotlin::lowercase(one.split('=').next().unwrap_or_default()));
    let kept = asks.split('&').filter(|one| !one.is_empty() && !plays(one));
    kept.fold(place(url), |at, one| format!("{at}?{one}"))
}

/// `notOurs(run, unit)`: why a step that notes one chapter or replay may not write another's.
fn not_ours(run: &Study, unit: &str) -> Option<String> {
    let mine = run.unit.as_ref().filter(|mine| *mine != unit)?;
    Some(format!("This step takes notes on {mine} alone; {unit}'s notes are not this step's to write."))
}

/// One page of the pictures there are, by their numbers or from one on.
fn page<T: Clone>(all: &[T], from: i32) -> Vec<T> {
    all.iter().skip(usize::try_from(from).unwrap_or(0)).take(FRAMES_AT_ONCE).cloned().collect()
}

type Said = Result<Answer, Trouble>;

#[allow(clippy::unnecessary_wraps)] // A tool's answer, as every other way out of it is.
fn fail(why: impl Into<String>) -> Said {
    Ok(Answer::fail(why))
}

#[allow(clippy::unnecessary_wraps)]
fn ok(content: impl Into<String>, summary: impl Into<String>) -> Said {
    Ok(Answer::ok(content, summary))
}

impl Engine {
    /// `tool(name, i, run)`.
    pub(super) fn tool(&self, name: &str, i: &Object, run: &Study) -> Answer {
        let Some(course) = self.load(&run.course) else { return Answer::fail("The course is gone.") };
        match self.answered(name, i, &course, run) {
            Ok(answer) => answer,
            Err(Trouble::Halted) => Answer::fail(format!("{name} failed: it was cut short")),
            Err(Trouble::Failed { message, auth: true, .. }) if message.starts_with(study_chunks::LOGGED_OUT) => {
                // The step is told to stop, and the study stops for the person after it.
                self.logged_out.store(true, Ordering::SeqCst);
                Answer::fail(format!("{name} failed: {message}. Stop here: the study waits for the person."))
            }
            Err(Trouble::Failed { message, .. }) => Answer::fail(format!("{name} failed: {message}")),
        }
    }

    fn answered(&self, name: &str, i: &Object, course: &Course, run: &Study) -> Said {
        let (chapter, replay) = (int(i, "chapter"), int(i, "replay"));
        let (ch, rp, from) = (chapter.unwrap_or(0), replay.unwrap_or(0), int(i, "from").unwrap_or(0));
        let notes = string(i, "what") == Some("notes");
        let append = bool(i, "append") == Some(true);
        let written = string(i, "notes").unwrap_or_default();
        match name {
            "course_state" => ok(untrusted::wrap(course.label(), &state(course)), "Read the course's contents"),
            "course_chapters" => self.chapters(course, i),
            "course_frames" => self.course_frames(course, ch, from),
            "course_pictures" => self.course_pictures(course, ch, &ints(i, "pictures"), from),
            "course_read" => self.course_read(course, ch, notes, (from, sections(i))),
            "course_notes" => self.course_notes(course, run, ch, (written, append)),
            "course_page_save" => self.page_save(course, ch),
            "replay_read" => self.replay_read(course, rp, notes, (from, sections(i))),
            "replay_notes" => self.replay_notes_write(course, run, rp, (written, append)),
            "course_cards" => self.course_cards(course, (chapter, replay), sections(i)),
            "notes_coverage" => self.notes_coverage(course, (chapter, replay), sections(i)),
            "course_replays" => self.course_replays(course, string(i, "player")),
            "browser_open" => self.browser_open(course, string(i, "url").unwrap_or_default()),
            "browser_read" => {
                let (here, html) = match self.looking(course, WebSurface::marked_html)? {
                    Ok(read) => read,
                    Err(no) => return Ok(no),
                };
                let said = part(&html_text::text(&html, PAGE_CAP), from, PART);
                let titled = if kotlin::is_blank(&here.title) { "the page" } else { &here.title };
                let words = untrusted::wrap(&here.url, &format!("{}\n{}\n\n{said}", here.title, here.url));
                ok(words, format!("Read {titled}"))
            }
            "browser_elements" => self.browser_elements(course, string(i, "near")),
            "browser_click" => self.browser_click(course, (int(i, "ref"), int(i, "x"), int(i, "y"))),
            "browser_scroll" => {
                self.on(|b| b.scroll(string(i, "direction") != Some("up")))?;
                ok("Scrolled.", "Scrolled the page")
            }
            "browser_screenshot" => {
                let png = match self.looking(course, WebSurface::screenshot)? {
                    Ok((_, png)) => png,
                    Err(no) => return Ok(no),
                };
                let one = self.picture(course, &png, "image/png")?;
                let words = format!(
                    "The page as the browser shows it is attached ({} \u{d7} {}); x and y for browser_click are in its pixels.",
                    one.width, one.height
                );
                Ok(Answer { pictures: vec![one], ..Answer::ok(words, "Looked at the page") })
            }
            _ => fail(format!("There is no tool called {name}.")),
        }
    }

    // ---- chapters ------------------------------------------------------------------------------------------------------

    fn chapters(&self, course: &Course, i: &Object) -> Said {
        if course.listed {
            return fail("The contents are recorded already.");
        }
        let words = |o: &Object, key: &str| one_line::joined(kotlin::trim(string(o, key).unwrap_or_default()));
        let mut list: Vec<Chapter> = Vec::new();
        // A chapter whose address is never opened is said, and not passed over in silence.
        let mut left: Vec<String> = Vec::new();
        for o in objects(i, "chapters") {
            let (title, url) = (words(o, "title"), words(o, "url"));
            let no = browse_guard::open_refusal(&url, course);
            if let Some(why) = no.as_ref().filter(|_| !title.is_empty()) {
                left.push(format!("\u{201c}{}\u{201d}: {why}", units(&title, 60)));
            }
            let refused =
                title.is_empty() || no.is_some() || db_replay::is_replay(&url) || list.iter().any(|c| c.url == url);
            if !refused {
                let n = i32::try_from(list.len()).unwrap_or(i32::MAX).saturating_add(1);
                list.push(Chapter::new(n, &units(&title, 160), &url));
            }
        }
        let more = if left.len() > 5 { format!(" And {} more.", left.len() - 5) } else { String::new() };
        let without =
            if left.is_empty() { more } else { format!(" Left out: {}{more}", left[..left.len().min(5)].join(" ")) };
        if list.is_empty() {
            return fail(format!("No chapter had a title and an address on the course's site.{without}"));
        }
        let many = list.len();
        let named = |key: &str, most, was: &str| {
            string(i, key).map_or_else(|| was.to_string(), |t| units(&one_line::joined(t), most))
        };
        let (title, author) = (named("title", 160, &course.title), named("author", 80, &course.author));
        self.save(&Course { chapters: list, listed: true, title, author, ..course.clone() })?;
        let less = if left.is_empty() { String::new() } else { format!(", {} left out", left.len()) };
        ok(format!("Recorded {many} chapters.{without}"), format!("Read the course's contents: {many} chapters{less}"))
    }

    fn course_read(&self, course: &Course, n: i32, notes: bool, (from, only): (i32, Option<(i32, i32)>)) -> Said {
        let Some(chapter) = course.chapter(n) else {
            return fail(format!("No chapter {n}: course_state lists them."));
        };
        let path = if notes { course::notes_path(&course.id, n) } else { course::page_path(&course.id, n) };
        let Some(text) = self.read(&path) else {
            return fail(if notes {
                format!("No notes on chapter {n} yet.")
            } else {
                format!("Chapter {n}'s text is not kept yet.")
            });
        };
        let of = if notes { " (notes)" } else { "" };
        let source = format!("{}, ch. {n} \u{201c}{}\u{201d}{of}", course.label(), chapter.title);
        // With its sections numbered, as its notes cite them.
        let text = if notes { text } else { shown(&text, only) };
        let summary = if notes {
            format!("Read the notes on chapter {n}")
        } else {
            format!("Read chapter {n}: {}{}", chapter.title, ranged(only))
        };
        ok(untrusted::wrap(&source, &part(&text, from, PART)), summary)
    }

    fn course_notes(&self, course: &Course, run: &Study, n: i32, (notes, append): (&str, bool)) -> Said {
        if let Some(why) = not_ours(run, &format!("ch. {n}")) {
            return fail(why);
        }
        let Some(chapter) = course.chapter(n) else { return fail(format!("No chapter {n}.")) };
        if kotlin::is_blank(notes) {
            return fail("The notes are empty.");
        }
        // A part that is going adds to the parts before, whatever it asks.
        let append = append || chapter.notes_mark >= 0;
        let Some(all) = self.keep_notes(&course::notes_path(&course.id, n), notes, append)? else {
            return fail(NOTES_FULL);
        };
        let text = self.read(&course::page_path(&course.id, n)).unwrap_or_default();
        let (cited, of) = reading::coverage(&text, &all, Some(&format!("ch. {n}")));
        let words = chapters::words(&all);
        ok(
            format!(
                "Notes on chapter {n} kept ({words} words); they cite {cited} of its {of} sections. notes_coverage lists the rest."
            ),
            format!("Took notes on chapter {n}"),
        )
    }

    /// `keepNotes(path, notes, append)`: the whole notes, or none past what is kept.
    fn keep_notes(&self, path: &str, notes: &str, append: bool) -> Result<Option<String>, Trouble> {
        let before = if append { self.known(path)?.unwrap_or_default() } else { String::new() };
        let mut all = if append { format!("{}\n\n", kotlin::trim_end(&before)) } else { String::new() };
        all += kotlin::trim(notes);
        if kotlin::length(&all) > NOTES_CAP {
            return Ok(None);
        }
        let kept = format!("{}\n", kotlin::trim(&all));
        if append { self.write(path, &kept) } else { self.overwrite(path, &kept) }?;
        Ok(Some(all))
    }

    fn page_save(&self, course: &Course, n: i32) -> Said {
        let Some(chapter) = course.chapter(n) else { return fail(format!("No chapter {n}.")) };
        // Only the chapter's own page is kept as the chapter.
        let here = self.on(WebSurface::here)?;
        if place(&here.url) != place(&chapter.url) {
            let (open, its) = (here.url, &chapter.url);
            return fail(format!("The page open is {open}, not chapter {n}'s ({its}): open it first."));
        }
        self.arrived(course, here, false)?;
        let snap = self.keep_page(course, n)?;
        let text = self.page_text(course, snap.as_ref())?;
        let words = chapters::words(&text);
        if words < 30 {
            return fail("The page shows almost no words yet.");
        }
        let now = self.load(&course.id).unwrap_or_else(|| course.clone());
        if let Some(ch) = now.chapter(n) {
            let pictures = snap.map_or(0, |s| i32::try_from(s.pictures.len()).unwrap_or(i32::MAX));
            self.save(&now.with_chapter(&Chapter { saved: true, pictures, ..ch.clone() }))?;
        }
        self.keep(&self.load(&course.id).unwrap_or(now), n, &text)?;
        ok(format!("Chapter {n}'s text is kept ({words} words)."), format!("Kept chapter {n}'s text"))
    }

    // ---- pictures ------------------------------------------------------------------------------------------------------

    fn picture(&self, course: &Course, bytes: &[u8], mime: &str) -> Result<Image, Trouble> {
        Ok(pictures::put(&self.root, &format!("course-{}", course.id), bytes, mime)?)
    }

    /// `ai.sight == NO`.
    fn blind(&self) -> bool {
        self.given().prefs.connection().is_some_and(|c| sight::of(&c.provider, &c.model) == Sight::No)
    }

    fn course_frames(&self, course: &Course, n: i32, from: i32) -> Said {
        let Some(chapter) = course.chapter(n) else { return fail(format!("No chapter {n}.")) };
        let folder = course::frames_path(&course.id, n);
        let files = self.listed(&folder);
        let at = |f: &String| f.strip_suffix(".jpg").and_then(kotlin::to_long_or_null);
        let mut all: Vec<i64> = files.iter().filter_map(at).collect();
        all.sort_unstable();
        if all.is_empty() {
            return fail(format!("No pictures were kept from chapter {n}."));
        }
        if self.blind() {
            return fail("This model cannot see pictures: the transcript is all there is.");
        }
        let some = page(&all, from);
        if some.is_empty() {
            return fail(format!("There are {} pictures; start below that.", all.len()));
        }
        let mut pictures = Vec::new();
        for at in &some {
            let bytes = self.bytes(&format!("{folder}/{at}.jpg")).ok_or("a picture could not be read")?;
            pictures.push(self.picture(course, &bytes, "image/jpeg")?);
        }
        let next = usize::try_from(from).unwrap_or(0) + some.len();
        let more = if next < all.len() { format!(" More: from {next}.") } else { String::new() };
        let when: Vec<String> = some.iter().map(|at| transcript::clock(*at)).collect();
        let words = format!(
            "Pictures from chapter {n} \u{201c}{}\u{201d}, in order, at {}.{more}",
            chapter.title,
            when.join(", ")
        );
        Ok(Answer { pictures, ..Answer::ok(words, format!("Looked at {} pictures from chapter {n}", some.len())) })
    }

    fn course_pictures(&self, course: &Course, n: i32, wanted: &[i32], from: i32) -> Said {
        let Some(chapter) = course.chapter(n) else { return fail(format!("No chapter {n}.")) };
        let snap = page_snapshot::read(self.read(&course::snapshot_path(&course.id, n)).as_deref());
        let all = snap.map(|s| s.pictures).unwrap_or_default();
        if all.is_empty() {
            return fail(format!("No pictures were kept from chapter {n}'s page."));
        }
        if self.blind() {
            return fail("This model cannot see pictures: what the page says of them is in its text.");
        }
        let some = if wanted.is_empty() {
            page(&all, from)
        } else {
            all.iter().filter(|p| wanted.contains(&p.n)).cloned().collect()
        };
        if some.is_empty() {
            let numbers: Vec<String> = all.iter().map(|p| p.n.to_string()).collect();
            return fail(format!("Chapter {n} kept pictures {}.", numbers.join(", ")));
        }
        let folder = course::pictures_path(&course.id, n);
        let mut pictures = Vec::new();
        for p in &some {
            if let Some(bytes) = self.picture_of(&folder, &p.file) {
                pictures.push(self.picture(course, &bytes, page_snapshot::media_type(&p.file))?);
            }
        }
        let said = |p: &page_snapshot::SavedPicture| {
            let alt = if kotlin::is_blank(&p.alt) { String::new() } else { format!(": {}", p.alt) };
            let near: Vec<u16> = p.near.encode_utf16().collect();
            let near = String::from_utf16_lossy(&near[near.len().saturating_sub(80)..]);
            let near = if kotlin::is_blank(&p.near) { near } else { format!(" (after \u{201c}{near}\u{201d})") };
            format!("Picture {}{alt}{near}", p.n)
        };
        let some_said: Vec<String> = some.iter().map(said).collect();
        let rest = wanted.is_empty() && some.len() < all.len();
        // Kotlin adds to what was asked, whether or not it is below nothing.
        let next = i64::from(from) + i64::try_from(some.len()).unwrap_or(0);
        let more = if rest { format!(" More: from {next}.") } else { String::new() };
        let words = format!(
            "From chapter {n} \u{201c}{}\u{201d}, in order \u{2014} {}.{more}",
            chapter.title,
            some_said.join("; ")
        );
        let source = format!("{}, ch. {n} (pictures)", course.label());
        let summary = format!("Looked at {} pictures from chapter {n}", pictures.len());
        Ok(Answer { pictures, ..Answer::ok(untrusted::wrap(&source, &words), summary) })
    }

    // ---- replays -------------------------------------------------------------------------------------------------------

    fn replay_read(&self, course: &Course, n: i32, notes: bool, (from, only): (i32, Option<(i32, i32)>)) -> Said {
        let Some(r) = course.replay(n) else { return fail(format!("No replay {n}: course_state lists them.")) };
        if r.exam {
            return fail(format!("Replay {n} is held out: it is the exam, never read in the study."));
        }
        let path =
            if notes { course::replay_notes_path(&course.id, n) } else { course::replay_text_path(&course.id, n) };
        let Some(text) = self.read(&path) else {
            return fail(if notes {
                format!("No notes on replay {n} yet.")
            } else {
                format!("Replay {n} is not read yet.")
            });
        };
        let of = if notes { " (notes)" } else { "" };
        let source = format!("{}, replay {n} ({}){of}", course.label(), r.url);
        let text = if notes { text } else { shown(&text, only) };
        let players = if kotlin::is_blank(&r.players) { "a duel" } else { &r.players };
        let summary =
            if notes { format!("Read the notes on replay {n}") } else { format!("Read replay {n}: {players}") };
        ok(untrusted::wrap(&source, &part(&text, from, PART)), summary + &ranged(only))
    }

    fn replay_notes_write(&self, course: &Course, run: &Study, n: i32, (notes, append): (&str, bool)) -> Said {
        if let Some(why) = not_ours(run, &format!("replay {n}")) {
            return fail(why);
        }
        let Some(r) = course.replay(n) else { return fail(format!("No replay {n}.")) };
        if r.exam {
            return fail(format!("Replay {n} is held out: it is the exam."));
        }
        if kotlin::is_blank(notes) {
            return fail("The notes are empty.");
        }
        let append = append || r.notes_mark >= 0;
        let Some(all) = self.keep_notes(&course::replay_notes_path(&course.id, n), notes, append)? else {
            return fail(NOTES_FULL);
        };
        let text = self.read(&course::replay_text_path(&course.id, n)).unwrap_or_default();
        let (cited, of) = reading::coverage(&text, &all, Some(&format!("replay {n}")));
        let words = chapters::words(&all);
        ok(
            format!("Notes on replay {n} kept ({words} words); they cite {cited} of its {of} sections."),
            format!("Took notes on replay {n}"),
        )
    }

    /// `courseReplays(course, player)`: never the exam's, whose openers and results would teach what it tests.
    fn course_replays(&self, course: &Course, player: Option<&str>) -> Said {
        let mut entries = Vec::new();
        for r in &course.replays {
            if r.exam || !matches!(r.state, ChapterState::Read | ChapterState::Noted) {
                continue;
            }
            let key = format!("{}/{}", course.id, r.n);
            let kept = super::halt::held(&self.parsed).get(&key).cloned();
            let parsed = kept.or_else(|| {
                let raw = self.read(&course::replay_raw_path(&course.id, r.n))?;
                let parsed = Arc::new(db_replay::parse(&raw)?);
                super::halt::held(&self.parsed).insert(key, Arc::clone(&parsed));
                Some(parsed)
            });
            if let Some(replay) = parsed {
                entries.push(replay_stats::Entry { n: r.n, chapter: r.chapter, replay: (*replay).clone() });
            }
        }
        if entries.is_empty() {
            return fail("No replay of this course has been read.");
        }
        let who = player.map(kotlin::trim).filter(|p| !p.is_empty());
        let words = replay_stats::words(&replay_stats::of(&entries, who, TOP), &entries);
        let source = format!("{}, its replays counted", course.label());
        ok(untrusted::wrap(&source, &words), format!("Counted {} replays", entries.len()))
    }

    // ---- both ----------------------------------------------------------------------------------------------------------

    /// `unit(course, chapter, replay)`: a chapter's or a replay's kept text and its name. The exam's is never shown.
    fn unit(&self, course: &Course, of: (Option<i32>, Option<i32>)) -> Option<(String, String)> {
        match of {
            (Some(n), _) => {
                Some((self.read(&course::page_path(&course.id, n)).unwrap_or_default(), format!("chapter {n}")))
            }
            (None, Some(n)) if course.replay(n).is_some_and(|r| r.exam) => {
                Some((String::new(), format!("replay {n} (held out)")))
            }
            (None, Some(n)) => {
                Some((self.read(&course::replay_text_path(&course.id, n)).unwrap_or_default(), format!("replay {n}")))
            }
            (None, None) => None,
        }
    }

    fn course_cards(&self, course: &Course, of: (Option<i32>, Option<i32>), only: Option<(i32, i32)>) -> Said {
        let Some((whole, named)) = self.unit(course, of) else { return fail("Name a chapter or a replay.") };
        let text = only.map_or_else(|| whole.clone(), |(first, last)| reading::only(&whole, first, last));
        let label = named + &ranged(only);
        if kotlin::is_blank(&text) {
            return fail(format!("Nothing is kept of {label} yet."));
        }
        let index = self.given().cards;
        let all: Vec<String> = index.cards().iter().map(|c| c.name.clone()).collect();
        let found = reading::mentions(&text, &all);
        if found.is_empty() {
            return ok(format!("{label} names no card the pool knows."), format!("Found no cards in {label}"));
        }
        let many = found.len();
        let (some, more) = found.split_at(many.min(CARDS_AT_ONCE));
        let body: Vec<String> = some.iter().map(|name| card(&index, name)).collect();
        let more = if more.is_empty() {
            String::new()
        } else {
            format!("\n\n({} more: {} \u{2014} card_info reads them.)", more.len(), more.join(", "))
        };
        ok(
            format!("{label} names {many} cards:\n\n{}{more}", body.join("\n\n")),
            format!("Read the {many} cards {label} names"),
        )
    }

    fn notes_coverage(&self, course: &Course, of: (Option<i32>, Option<i32>), only: Option<(i32, i32)>) -> Said {
        let Some((text, named)) = self.unit(course, of) else { return fail("Name a chapter or a replay.") };
        let (path, unit) = match of {
            (Some(n), _) => (course::notes_path(&course.id, n), format!("ch. {n}")),
            (_, n) => {
                let n = n.unwrap_or(0);
                (course::replay_notes_path(&course.id, n), format!("replay {n}"))
            }
        };
        let notes = self.read(&path).unwrap_or_default();
        let within = |n: i32| only.is_none_or(|(first, last)| (first..=last).contains(&n));
        let sections = reading::sections(&text);
        let worth = sections.iter().filter(|s| s.words() >= reading::MIN_WORDS && within(s.n)).count();
        let mut left = reading::uncovered(&text, &notes, Some(&unit));
        left.retain(|s| within(s.n));
        // Never below nothing: what is left out is of those worth it.
        let cited = worth.saturating_sub(left.len());
        let label = named + &ranged(only);
        let rest = if left.is_empty() {
            " Every section is covered.".to_string()
        } else {
            let one = |s: &reading::Section| format!("\u{a7}{} {} ({} words)", s.n, s.title, s.words());
            let all: Vec<String> = left.iter().map(one).collect();
            format!(" Not yet:\n{}", untrusted::wrap(&format!("{label}'s section headings"), &all.join("\n")))
        };
        ok(
            format!("{label}: the notes cite {cited} of {worth} sections.{rest}"),
            format!("Checked the notes on {label}: {cited} of {worth} sections"),
        )
    }

    // ---- the browser ---------------------------------------------------------------------------------------------------

    fn back(&self, course: &Course) -> Result<(), Trouble> {
        self.paced(|| self.on(|b| b.open(&course.start, None))).map(drop)
    }

    /// `read` of the page open now, which is one the study may read before it and after it, and the same one: else why not.
    fn looking<T>(
        &self,
        course: &Course,
        read: impl FnOnce(&mut (dyn WebSurface + 'static)) -> Result<T, Fault>,
    ) -> Result<Result<(Loaded, T), Answer>, Trouble> {
        let here = self.on(WebSurface::here)?;
        if let Some(no) = self.led(course, &here.url, db_replay::is_replay(&here.url))? {
            return Ok(Err(no));
        }
        let was = self.on(|b| Ok(read(b)))?;
        let after = self.on(WebSurface::here)?;
        if let Some(no) = self.led(course, &after.url, db_replay::is_replay(&after.url))? {
            return Ok(Err(no));
        }
        if page_at(&after.url) != page_at(&here.url) {
            return Ok(Err(Answer::fail(MOVED)));
        }
        Ok(Ok((here, was?)))
    }

    /// Why something that can be pressed never is by this study, or nothing.
    /// `heard`: it is what the thing pressed stands in.
    fn never(&self, course: &Course, e: &PageElement, heard: bool) -> Option<String> {
        let held = || (!kotlin::is_blank(&e.href) && self.held_out(course, &e.href)).then(|| HELD_OUT.to_string());
        browse_guard::click_refusal(e, course, heard).or_else(held)
    }

    /// Where a load or a press led, looked at: why it may not be there, having gone back to the course's start.
    fn led(&self, course: &Course, url: &str, replay: bool) -> Result<Option<Answer>, Trouble> {
        if self.held_out(course, url) {
            self.back(course)?;
            return Ok(Some(Answer::fail(format!("{HELD_OUT} Went back to the course's start."))));
        }
        if let Some(why) = browse_guard::landed_refusal(url, course, replay) {
            self.back(course)?;
            return Ok(Some(Answer::fail(format!("That led off the course ({why}); went back to its start."))));
        }
        let own = !db_replay::is_replay(url);
        if own && browse_guard::login_page(url, self.on(WebSurface::asks_login)?) {
            return Err(logged_out(None));
        }
        Ok(None)
    }

    fn browser_open(&self, course: &Course, url: &str) -> Said {
        if let Some(why) = browse_guard::open_refusal(url, course) {
            return fail(why);
        }
        if self.held_out(course, url) {
            return fail(HELD_OUT);
        }
        let page = self.paced(|| self.on(|b| b.open(url, None)))?;
        if let Some(no) = self.led(course, &page.url, db_replay::is_replay(url))? {
            return Ok(no);
        }
        let titled = if kotlin::is_blank(&page.title) { &page.url } else { &page.title };
        let words = format!("Open: {} \u{2014} {}. Read it with browser_read.", page.title, page.url);
        ok(untrusted::wrap(&page.url, &words), format!("Opened {titled}"))
    }

    fn browser_elements(&self, course: &Course, near: Option<&str>) -> Said {
        let (here, all) = match self.looking(course, WebSurface::elements)? {
            Ok(read) => read,
            Err(no) => return Ok(no),
        };
        super::halt::held(&self.hand).listed.clone_from(&all);
        let near = near.filter(|n| !kotlin::is_blank(n));
        let some = all.iter().filter(|e| near.is_none_or(|n| kotlin::contains_ignore_case(&e.text, n)));
        let one = |e: &PageElement| {
            let kind = if kotlin::is_blank(&e.kind) { String::new() } else { format!("({})", e.kind) };
            let to = if kotlin::is_blank(&e.href) { String::new() } else { format!(" \u{2192} {}", e.href) };
            let why = self.never(course, e, false);
            let why = why.map(|why| format!("  (never pressed: {why})")).unwrap_or_default();
            format!("[{}] {}{kind} \u{201c}{}\u{201d}{to}{why}", e.handle, e.tag, e.text)
        };
        let lines: Vec<String> = some.take(PRESSED).map(one).collect();
        let text = if lines.is_empty() {
            let with = near.map(|n| format!(" with \u{201c}{n}\u{201d}")).unwrap_or_default();
            format!("Nothing to press{with}.")
        } else {
            lines.join("\n")
        };
        ok(untrusted::wrap(&here.url, &text), "Looked at what can be pressed")
    }

    fn browser_click(&self, course: &Course, (handle, x, y): (Option<i32>, Option<i32>, Option<i32>)) -> Said {
        // Where the page is comes first: it may have left by itself since it was listed.
        let open = self.on(WebSurface::here)?;
        if let Some(no) = self.led(course, &open.url, db_replay::is_replay(&open.url))? {
            return Ok(no);
        }
        let e = match (handle, x, y) {
            (Some(n), ..) => {
                let listed = super::halt::held(&self.hand).listed.iter().find(|e| e.handle == n).cloned();
                match listed {
                    Some(e) => e,
                    None => return fail(format!("No element {n}: list them again with browser_elements.")),
                }
            }
            (None, Some(x), Some(y)) => match self.on(|b| b.element_at(x, y))? {
                Some(e) => e,
                None => return fail("Nothing to press there."),
            },
            _ => return fail("Name a ref, or an x and a y."),
        };
        if let Some(why) = self.never(course, &e, false) {
            return fail(why);
        }
        // A link is opened by its address and never pressed: no script of its own runs.
        if browse_guard::is_link(&e) {
            let to = chapters::absolute(&e.href, &course.start).unwrap_or_else(|| e.href.clone());
            let page = self.paced(|| self.on(|b| b.open(&to, None)))?;
            super::halt::held(&self.hand).listed = Vec::new();
            if let Some(no) = self.led(course, &page.url, db_replay::is_replay(&to))? {
                return Ok(no);
            }
            return pressed(&e, &page);
        }
        // Asked again with the pointer over it: what stands there then, all it is in, and the page itself.
        let judge = |all: &[PageElement], here: &Loaded| {
            let of = || browse_guard::landed_refusal(&here.url, course, db_replay::is_replay(&here.url));
            let held = || self.held_out(course, &here.url).then(|| HELD_OUT.to_string());
            all.iter().enumerate().find_map(|(at, e)| self.never(course, e, at > 0)).or_else(of).or_else(held)
        };
        if let Some(why) = self.paced(|| self.on(|b| b.press(e.handle, &judge)))? {
            return fail(why);
        }
        let here = self.on(WebSurface::here)?;
        super::halt::held(&self.hand).listed = Vec::new();
        // The study never stays where it may not be.
        if let Some(no) = self.led(course, &here.url, db_replay::is_replay(&here.url))? {
            return Ok(no);
        }
        pressed(&e, &here)
    }
}

fn pressed(e: &PageElement, here: &Loaded) -> Said {
    let words = format!("Pressed \u{201c}{}\u{201d}. Now: {} \u{2014} {}", units(&e.text, 60), here.title, here.url);
    ok(untrusted::wrap(&here.url, &words), format!("Pressed \u{201c}{}\u{201d}", units(&e.text, 40)))
}

/// How many cards a count of replays names (`ReplayStats.of`'s own).
const TOP: usize = 25;

fn card(index: &CardIndex, name: &str) -> String {
    index
        .by_name(name)
        .map_or_else(|| name.to_string(), |c| format!("{name} \u{2014} {}\n{}", c.type_name, c.description))
}

fn kind_said(kind: ChapterKind) -> &'static str {
    match kind {
        ChapterKind::Unknown => "unknown",
        ChapterKind::Text => "text",
        ChapterKind::Video => "video",
    }
}

fn state_said(state: ChapterState) -> &'static str {
    match state {
        ChapterState::Pending => "pending",
        ChapterState::Read => "read",
        ChapterState::Noted => "noted",
        ChapterState::Failed => "failed",
        ChapterState::Waiting => "waiting",
    }
}

/// `state(course)`: the course in words.
fn state(course: &Course) -> String {
    let by = if kotlin::is_blank(&course.author) { String::new() } else { format!(" by {}", course.author) };
    let mut out = format!("Course: {}{by}\nFor the deck: {}\n", course.label(), course.deck_or(""));
    let next = study_queue::next(course, false);
    out += &format!("Now: {}\n", study_queue::line(course, &next));
    for c in &course.chapters {
        let kind = if c.kind == ChapterKind::Unknown { String::new() } else { format!(", {}", kind_said(c.kind)) };
        let words = if c.words > 0 { format!(", {} words", c.words) } else { String::new() };
        out += &format!("{}. {} \u{2014} {}{kind}{words}\n", c.n, c.title, state_said(c.state));
    }
    if !course.listed {
        out += "(The contents are not read yet.)\n";
    }
    if !course.replays.is_empty() {
        out += "\nDuelingBook replays the chapters link to:\n";
        for r in &course.replays {
            if r.exam {
                out += &format!(
                    "Replay {} (ch. {}) \u{2014} held out for the exam: never read in the study\n",
                    r.n, r.chapter
                );
                continue;
            }
            let players = if kotlin::is_blank(&r.players) { String::new() } else { format!(", {}", r.players) };
            let many = if r.games == 1 { "" } else { "s" };
            let games = if r.games > 0 { format!(", {} game{many}", r.games) } else { String::new() };
            let state = state_said(r.state);
            out += &format!("Replay {} (ch. {}) \u{2014} {state}{players}{games}\n", r.n, r.chapter);
        }
    }
    kotlin::trim(&out).to_string()
}
