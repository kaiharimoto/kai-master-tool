//! A chapter's video watched (`CourseStudies.watch`): its captions when the player has them, else its sound as the page plays it,
//! muted, heard by the voice model on this computer; and a picture at each new scene. Nothing is downloaded.

use neue_core::ai::course::browse_guard;
use neue_core::ai::course::chapters;
use neue_core::ai::course::course::{self, Chapter, ChapterKind, ChapterState, Course, DEPTH};
use neue_core::ai::course::page_snapshot;
use neue_core::ai::course::study_queue;
use neue_core::ai::course::transcript::{self, Line, Transcript, clock};
use neue_core::ai::course::web_surface::{Video, WebSurface};
use neue_core::kotlin;

use super::engine::{Engine, MOVED, Trouble};
use super::pictures;
use super::run::ENOUGH_WORDS;
use super::tools::{page_at, place};

/// `VIDEO_WORDS`: fewer beside a player, and the chapter is the video.
const VIDEO_WORDS: usize = 400;
/// `WATCH_RATE`: how fast it is played: Whisper reads speech at this pace well.
const WATCH_RATE: f64 = 1.5;
/// `MAX_VIDEO_S`.
const MAX_VIDEO: f64 = 3.0 * 3600.0;
/// `CAPTION_WORDS`: captions with fewer are not enough.
const CAPTION_WORDS: usize = 60;
/// `SHOT_EVERY_MS`.
const SHOT_EVERY: i64 = 4_000;
/// `STALL_MS`: a video that stood this long is over as far as it got.
const STALL: i64 = 60_000;
/// The most a recording may weigh, in bytes: two hours of the best sound a browser records are half of it. A page may hand over anything.
const SOUND: usize = 256 * 1024 * 1024;
/// How long a line of the transcript is, about (`Transcript.of`'s own).
const LINE: usize = 240;
/// How different two scenes are (`KeyFrames.pick`'s own).
const SCENE: f64 = 0.08;

/// `Watched`: what became of a chapter's video.
pub(super) enum Watched {
    /// Its transcript and pictures, with the page's words: the chapter's text; and why its sound was not heard whole, or nothing.
    Done(String, String),
    /// It cannot be heard on this computer yet.
    Waiting(String),
    /// It cannot be watched at all.
    Failed(String),
}

/// `(seconds * 1000).toLong()`.
fn ms(seconds: f64) -> i64 {
    // A video's length: far from where the two part.
    let whole = (seconds * 1000.0).trunc();
    if whole.is_nan() { 0 } else { format!("{whole:.0}").parse().unwrap_or(i64::MAX) }
}

/// What was played: what it sounded like, its scenes, how far it got and whether that was its end.
struct Played {
    sound: Vec<u8>,
    thumbs: Vec<(i64, Vec<u8>)>,
    reached: f64,
    ended: bool,
    /// The page left while it played: what was taken as it did is let go of.
    left: bool,
}

impl Played {
    /// What the page gives of its sound, for as long as there is room: past that nothing more is held, and none of it is listened to.
    fn takes(&mut self, sound: Vec<Vec<u8>>) {
        for piece in sound {
            if self.sound.len() <= SOUND {
                self.sound.extend(piece);
            }
        }
    }
}

/// Where a video is watched, to say whether the browser is still there.
enum Stands {
    /// Another site's player, by itself: that site, and nothing more, for a player writes where it is in its own address under
    /// any name.
    Player(String),
    /// The course's own page, by its address and by how long its video is.
    Page(String, f64),
}

/// An address's site, on https; empty when it is not.
fn site(url: &str) -> String {
    let secure = url.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://"));
    let host = if secure { browse_guard::host(url) } else { String::new() };
    host.strip_prefix("www.").unwrap_or(&host).to_string()
}

/// What was had of a video whose sound did not read.
#[derive(Clone, Copy)]
enum Had {
    /// Not even a picture of it.
    Nothing,
    /// Pictures, and no word.
    Pictures,
    /// Some of what is said in it.
    Words,
}

/// What a person and Ai are told of a video whose sound did not read: of which chapters, and what was `had` of each. What went wrong exactly
/// is in the log.
fn not_heard(chapters: &[i32], had: Had) -> String {
    let (those, was, its, videos) = match chapters {
        [] => return String::new(),
        [n] => (format!("hapter {n}'s video"), "was", "its", "video"),
        [many @ .., last] => {
            let many: Vec<String> = many.iter().map(i32::to_string).collect();
            (format!("he videos of chapters {} and {last}", many.join(", ")), "were", "their", "videos")
        }
    };
    let one = chapters.len() == 1;
    let (small, great, whose) = if one { ("c", "C", "Its") } else { ("t", "T", "Their") };
    let said = match had {
        Had::Words => format!("Part of {small}{those} was not heard, so {its} notes may miss something."),
        Had::Pictures => format!(
            "{great}{those} {was} not heard, so {its} notes come from the page and the pictures of the {videos}."
        ),
        Had::Nothing => format!("{great}{those} {was} not heard, so {its} notes come from the page alone."),
    };
    format!("{said} {whose} sound could not be read.")
}

/// What the course's own strip says of its videos that were not heard, or not whole.
pub(crate) fn unheard(course: &Course) -> Vec<String> {
    let said = [Had::Nothing, Had::Pictures, Had::Words].map(|had| {
        let its = |c: &&Chapter| c.watched && c.video_note == not_heard(&[c.n], had);
        not_heard(&course.chapters.iter().filter(its).map(|c| c.n).collect::<Vec<_>>(), had)
    });
    said.into_iter().filter(|said| !said.is_empty()).collect()
}

/// What could not be had of a video, each in a sentence of its own: how far it was played, why it was not heard, and that nobody spoke.
fn missing(video: &Video, played: &Played, unheard: &str, silent: bool) -> Vec<String> {
    let mut notes = Vec::new();
    let reached = clock(ms(played.reached));
    if video.duration > 0.0 {
        if !played.ended && played.reached < video.duration * 0.95 {
            notes.push(format!("(Only the first {reached} of {} could be played.)", clock(ms(video.duration))));
        }
    } else if !played.ended {
        notes.push(format!("(Only the first {reached} was played: its player does not say how long the video is.)"));
    }
    if !unheard.is_empty() {
        notes.push(format!("({unheard})"));
    } else if silent {
        notes.push("(No speech was heard in the video: its pictures are what it shows.)".into());
    }
    notes
}

/// `read`, with where the browser is asked before and after it.
fn between<T>(
    there: impl Fn() -> Result<bool, Trouble>,
    read: impl FnOnce() -> Result<T, Trouble>,
) -> Result<T, Trouble> {
    let before = there()?;
    // A page that goes as it is asked makes the asking fail: where it stands is looked at first.
    let was = read();
    if before && there()? { was } else { Err(MOVED.into()) }
}

impl Engine {
    /// Where the browser stands, asked twice: a page that is just loading may not say.
    fn looks(&self) -> Result<String, Trouble> {
        let at = self.on(WebSurface::here).or_else(|_| {
            self.rest(1_000)?;
            self.on(WebSurface::here)
        });
        Ok(at?.url)
    }

    /// Whether the browser still stands at `stands`, a page: a course may go on to its next lesson by itself, and what is read
    /// there is not this chapter's.
    fn stays(&self, stands: &str) -> Result<bool, Trouble> {
        Ok(page_at(&self.looks()?) == stands)
    }

    /// Whether the video watched is still the one the browser is at. Two lessons may be at one address but for what follows the
    /// `?`, where a player may also write how far it is, under a name of its own: there the video's length says which it is.
    fn watches(&self, stands: &Stands) -> Result<bool, Trouble> {
        let now = self.looks()?;
        let (page, length) = match stands {
            Stands::Player(its) => return Ok(site(&now) == *its),
            Stands::Page(page, length) => (page, *length),
        };
        if page_at(&now) == *page {
            return Ok(true);
        }
        let path = page.split('?').next().unwrap_or_default();
        if place(&now) != path || length <= 0.0 {
            return Ok(false);
        }
        // One that cannot be asked is a page that has gone.
        let video = self.on(WebSurface::video).ok().flatten();
        self.rest(0)?;
        Ok(video.is_some_and(|video| (video.duration - length).abs() < 0.5))
    }

    /// `read` of the page that stands at `stands`, before and after it.
    pub(super) fn still<T>(&self, stands: &str, read: impl FnOnce() -> Result<T, Trouble>) -> Result<T, Trouble> {
        between(|| self.stays(stands), read)
    }

    /// `caption()`: the player's own captions.
    fn captions(&self) -> Result<Transcript, Trouble> {
        let cues = self.on(WebSurface::captions)?;
        let lines = match cues.iter().find(|(at, _)| *at < 0.0) {
            Some((_, whole)) => transcript::parse(whole)?,
            None => cues.into_iter().map(|(at, text)| Line { at_ms: ms(at), text }).collect(),
        };
        Ok(Transcript::of(&lines, LINE))
    }

    /// Another site's player at `frame`, embedded by the chapter at `from`: opened once, from there, for this video alone.
    fn player(&self, frame: &str, from: &str) -> Result<Result<Video, &'static str>, Trouble> {
        if kotlin::is_blank(&site(frame)) {
            return Ok(Err("The video's player is not on https."));
        }
        let landed = self.paced(|| self.on(|b| b.open(frame, Some(from))))?;
        if site(&landed.url) != site(frame) {
            return Ok(Err("The video's player led to another site."));
        }
        let own = self.on(WebSurface::video)?.filter(|v| kotlin::is_blank(&v.frame));
        Ok(own.ok_or("The video's player would not open by itself."))
    }

    /// `watch(course, chapter, pageWords)`, the chapter's page standing at `stands`.
    pub(super) fn watch(
        &self,
        course: &Course,
        chapter: &Chapter,
        page_words: &str,
        stands: &str,
    ) -> Result<Watched, Trouble> {
        let n = chapter.n;
        let spot = format!("ch. {n}");
        let Some(mut video) = self.still(stands, || self.on(WebSurface::video))? else {
            return Ok(Watched::Failed("The video would not load.".into()));
        };
        let mut stands = Stands::Page(stands.to_string(), video.duration);
        if !kotlin::is_blank(&video.frame) {
            match self.player(&video.frame, &chapter.url)? {
                Ok(own) => (stands, video) = (Stands::Player(site(&video.frame)), own),
                Err(why) => return Ok(Watched::Failed(why.into())),
            }
        }
        let watching = format!("Watching chapter {n}: {}", chapter.title);
        self.line(&watching);
        let how = format!(
            "Playing the video muted at {WATCH_RATE}\u{d7} \u{2014} its captions, or its sound for the speech model, and \
             a picture at each new scene."
        );
        self.reads(&watching, &how, &spot);
        let mut said = between(|| self.watches(&stands), || self.captions())?;
        if said.words() > 0 {
            self.reads(&watching, &said.render(&chapter.title), &spot);
        }
        // Captions that stop early are a player loading them as it plays: listened to as well when the voice model is here.
        let deaf = self.ways.deaf(&self.voice());
        let last = said.lines.iter().map(|l| l.at_ms).max().unwrap_or(0);
        let partial = video.duration > 120.0 && last < ms(video.duration * 0.5);
        let few = said.words() < CAPTION_WORDS;
        let listen = few || (partial && deaf.is_none());
        if few && let Some(why) = deaf {
            return Ok(Watched::Waiting(why));
        }
        if video.protected && few {
            let why = "The video is protected (DRM): its sound cannot be recorded, and it has no captions.";
            return Ok(Watched::Failed(why.into()));
        }
        let started = self.on(|b| b.listen(WATCH_RATE))?;
        let shots = format!("{}/.shots", course::frames_path(&course.id, n));
        self.emptied(&shots);
        let mut played = Played { sound: Vec::new(), thumbs: Vec::new(), reached: 0.0, ended: false, left: false };
        // `silent`: it has no sound at all; `unheard`: its site keeps its sound to itself. Either has its pictures.
        let kept_back = started.starts_with("unheard: ");
        if kept_back {
            self.event(&format!("chapter {n}'s sound was not recorded: {started}"));
        }
        if kept_back || matches!(started.as_str(), "ok" | "silent") {
            self.play((&video, &stands), &shots, listen, &mut played)?;
            if !played.left && (!listen || partial) {
                let again = self.captions();
                if self.watches(&stands)? {
                    let again = again?;
                    if again.words() > said.words() {
                        said = again;
                    }
                }
            }
        }
        let mut unheard = kept_back && listen;
        if listen && !played.sound.is_empty() {
            let (heard, why) = self.written_out(chapter, &spot, &played)?;
            // Sound that does not read is no reason to play it again: it is said, and the study goes on. A voice model gone is the person's.
            if why.is_some() {
                if heard.words() == 0
                    && let Some(deaf) = self.ways.deaf(&self.voice())
                {
                    return Ok(Watched::Waiting(deaf));
                }
                unheard = true;
            }
            if heard.words() > said.words() {
                said = heard;
            }
        }
        // Gone before anything was heard or seen: tried again, and not taken for watched.
        if played.left && said.words() == 0 && played.thumbs.is_empty() {
            return Err(MOVED.into());
        }
        let kept = self.keep_frames(&course.id, n, &shots, &played.thumbs)?;
        if said.words() == 0 && kept.is_empty() {
            return Ok(Watched::Failed(match started.as_str() {
                _ if unheard && chapters::words(page_words) > 0 => not_heard(&[n], Had::Nothing),
                _ if unheard => "Its video was not heard, and the page has no words.".into(),
                "ok" | "silent" => "Nothing could be heard or seen in the video.".into(),
                _ => format!("The video would not play: {started}"),
            }));
        }
        let had = if said.words() > 0 { Had::Words } else { Had::Pictures };
        let unheard = if unheard { not_heard(&[n], had) } else { String::new() };
        let mut out = said.render(&chapter.title);
        self.reads(&format!("Chapter {n}'s video, heard: {}", chapter.title), &out, &spot);
        // What could not be had is said, never passed off as the whole.
        let silent = listen && said.words() == 0;
        let notes = missing(&video, &played, &unheard, silent);
        if !notes.is_empty() {
            out += &format!("\n{}\n", notes.join("\n"));
        }
        if !kept.is_empty() {
            let at: Vec<String> = kept.iter().map(|at| clock(*at)).collect();
            out += &format!("\n({} pictures kept from the video, at {}: course_frames.)\n", kept.len(), at.join(", "));
        }
        if chapters::words(page_words) > 20 {
            out += &format!("\n## On the page\n\n{page_words}");
        }
        Ok(Watched::Done(out, unheard))
    }

    /// What was said in the sound that was played, and why that is not all of it, where it is not. One of which nothing was had is written
    /// out once more, for the sound is in hand and what went wrong may have been the computer's and soon over.
    fn written_out(
        &self,
        chapter: &Chapter,
        spot: &str,
        played: &Played,
    ) -> Result<(Transcript, Option<String>), Trouble> {
        let n = chapter.n;
        let title = format!("Listening to chapter {n}: {}", chapter.title);
        self.line(&title);
        self.reads(&title, "Writing out the video's sound on this computer\u{2026}", spot);
        let (kb, at) = (played.sound.len() / 1024, clock(ms(played.reached)));
        self.event(&format!("transcribing chapter {n}: {kb} KB of sound, {at} played"));
        if played.sound.len() > SOUND {
            let why = "the page gave more of its sound than any video has";
            self.event(&format!("chapter {n} was not transcribed: {why}"));
            return Ok((Transcript::of(&[], LINE), Some(why.into())));
        }
        let writes = || {
            let (lines, why) = self.ways.transcribe(&played.sound, &self.voice(), WATCH_RATE, &self.halt());
            self.rest(0)?;
            let heard = Transcript::of(&lines, LINE);
            let end = why.as_ref().map_or_else(String::new, |why| format!(", and then not: {why}"));
            self.event(&format!("transcribed chapter {n}: {} words{end}", heard.words()));
            Ok((heard, why))
        };
        let first = writes()?;
        if first.1.is_none() || first.0.words() > 0 || self.ways.deaf(&self.voice()).is_some() {
            return Ok(first);
        }
        self.rest(5_000)?;
        writes()
    }

    /// The video played whole, its pictures put on the disk as it goes, and its sound kept when it is `listen`ed to.
    fn play(
        &self,
        (video, stands): (&Video, &Stands),
        shots: &str,
        listen: bool,
        played: &mut Played,
    ) -> Result<(), Trouble> {
        // As long as it takes at its pace and a minute more, never past the longest video there is.
        let seconds = if video.duration > 0.0 { video.duration.min(MAX_VIDEO) } else { MAX_VIDEO };
        let limit = self.ways.now().saturating_add(ms(seconds / WATCH_RATE)).saturating_add(60_000);
        let (mut last, mut still, mut unsaid) = (0, self.ways.now(), false);
        while self.ways.now() < limit {
            let due = self.ways.now() - last >= SHOT_EVERY;
            let turn = self.turn(due);
            // Looked at after all of a turn is taken, and before any of it is kept. A page that goes as it is asked makes the
            // asking fail: that is its leaving, and no fault that loses what was heard.
            if !self.watches(stands)? {
                played.left = true;
                break;
            }
            // One turn a page does not answer, as it writes its address anew, is asked again, and never an hour's hearing lost.
            let (now, shot, sound) = match turn {
                Err(Trouble::Halted) => return Err(Trouble::Halted),
                Err(_) if !unsaid => {
                    unsaid = true;
                    self.rest(1_000)?;
                    continue;
                }
                turn => turn?,
            };
            unsaid = false;
            if listen {
                played.takes(sound);
            }
            let Some(now) = now else { break };
            if now.ended {
                played.ended = true;
                break;
            }
            if now.time > played.reached + 0.5 {
                (played.reached, still) = (now.time, self.ways.now());
            } else if self.ways.now() - still > STALL {
                break;
            }
            if due {
                last = self.ways.now();
            }
            if let Some(shot) = shot {
                let at = ms(now.time);
                self.write_bytes(&format!("{shots}/{at}.jpg"), &shot)?;
                played.thumbs.push((at, pictures::thumbnail(&shot)));
                let caption = format!("{} of {}", clock(at), clock(ms(video.duration)));
                self.monitored(|m| m.sees(shot, &caption));
            }
            self.rest(1_000)?;
        }
        let rest = self.on(WebSurface::stop_listening).and_then(|()| self.on(WebSurface::take_sound));
        // Heard to its end, a page that goes on now takes nothing with it.
        played.left |= !self.watches(stands)?;
        if !played.left {
            let rest = rest?;
            if listen {
                played.takes(rest);
            }
        }
        Ok(())
    }

    /// What one turn of a video's play gives: where it is, a picture of it when one is `due`, and its sound since the last. What
    /// an ended video still holds is taken once, after it.
    #[allow(clippy::type_complexity)] // A turn's three.
    fn turn(&self, due: bool) -> Result<(Option<Video>, Option<Vec<u8>>, Vec<Vec<u8>>), Trouble> {
        let now = self.on(WebSurface::video)?;
        if now.as_ref().is_none_or(|now| now.ended) {
            return Ok((now, None, Vec::new()));
        }
        let shot = if due { self.on(|b| b.video_frame(1.0))? } else { None };
        Ok((now, shot, self.on(WebSurface::take_sound)?))
    }

    /// `keepFrames(id, n, shots, thumbs)`: the shots of a new scene each, in the place of the chapter's frames from before; when.
    fn keep_frames(&self, id: &str, n: i32, shots: &str, thumbs: &[(i64, Vec<u8>)]) -> Result<Vec<i64>, Trouble> {
        let folder = course::frames_path(id, n);
        let picked: Vec<i64> = if thumbs.is_empty() {
            Vec::new()
        } else {
            let picks = transcript::pick(thumbs, SCENE, transcript::MIN_GAP_MS, transcript::MAX);
            picks.into_iter().filter_map(|i| thumbs.get(i)).map(|(at, _)| *at).collect()
        };
        for file in self.listed(&folder).iter().filter(|f| !f.contains('/')) {
            self.remove(&format!("{folder}/{file}"));
        }
        for at in &picked {
            if let Some(shot) = self.bytes(&format!("{shots}/{at}.jpg")) {
                self.write_bytes(&format!("{folder}/{at}.jpg"), &shot)?;
            }
        }
        self.emptied(shots);
        Ok(picked)
    }

    /// `settleVideo(course, n, pageWords, watched, fresh)`: the chapter with what became of its video. `fresh`: read now for the
    /// first time; else one read before, whose notes are taken again from the transcript.
    pub(super) fn settle_video(
        &self,
        course: &Course,
        n: i32,
        page_words: &str,
        watched: Watched,
        fresh: bool,
    ) -> Result<(), Trouble> {
        let now = self.load(&course.id).unwrap_or_else(|| course.clone());
        let Some(chapter) = now.chapter(n) else { return Ok(()) };
        let words = chapters::words(page_words);
        let many = |words: usize| i32::try_from(words).unwrap_or(i32::MAX);
        let seen = Chapter { video_checked: true, has_video: true, ..chapter.clone() };
        let path = course::page_path(&now.id, n);
        let text = |watched, video_note| Chapter {
            kind: ChapterKind::Text,
            state: ChapterState::Read,
            words: many(words),
            error: String::new(),
            watched,
            video_note,
            ..seen.clone()
        };
        match watched {
            Watched::Done(text, video_note) => {
                self.overwrite(&path, &text)?;
                // Noted before without its video: noted again, and the playbook and guide made again after.
                let again = Course { distil_depth: now.distil_depth.min(DEPTH - 1), ..now.renoted() };
                self.save(&again.with_chapter(&Chapter {
                    kind: if words < VIDEO_WORDS { ChapterKind::Video } else { ChapterKind::Text },
                    state: ChapterState::Read,
                    words: many(chapters::words(&text)),
                    error: String::new(),
                    watched: true,
                    video_note,
                    depth: 0,
                    noted_through: 0,
                    notes_mark: -1,
                    ..seen
                }))
            }
            Watched::Waiting(why) if !fresh => {
                self.save(&now.with_chapter(&Chapter { watched: false, video_note: why, ..seen }))
            }
            Watched::Waiting(why) => {
                self.overwrite(&path, page_words)?;
                let kept = if words >= ENOUGH_WORDS {
                    text(false, why)
                } else {
                    let (kind, state) = (ChapterKind::Video, ChapterState::Waiting);
                    Chapter { kind, state, error: why.clone(), watched: false, video_note: why, ..seen.clone() }
                };
                self.save(&now.with_chapter(&kept))
            }
            Watched::Failed(why) if !fresh => {
                self.save(&now.with_chapter(&Chapter { watched: true, video_note: why, ..seen }))
            }
            Watched::Failed(why) if words > 0 => {
                self.overwrite(&path, page_words)?;
                self.save(&now.with_chapter(&text(true, why)))
            }
            Watched::Failed(why) => self.save(&study_queue::failed(&now, n, &why)),
        }
    }

    /// `watchStep(course, n)`: a chapter read before, its page looked over for a video, and the video watched.
    pub(super) fn watch_step(&self, course: &Course, n: i32) -> Result<(), Trouble> {
        let Some(chapter) = course.chapter(n) else { return Ok(()) };
        if browse_guard::open_refusal(&chapter.url, course).is_some() {
            let done = Chapter { video_checked: true, watched: true, ..chapter.clone() };
            return self.save(&course.with_chapter(&done));
        }
        let stands = page_at(&self.visit(course, &chapter.url)?.url);
        if !self.still(&stands, || self.on(WebSurface::has_video))? {
            let c = self.load(&course.id).unwrap_or_else(|| course.clone());
            let now = c.chapter(n).unwrap_or(chapter).clone();
            let none = Chapter { video_checked: true, has_video: false, watched: true, ..now };
            return self.save(&c.with_chapter(&none));
        }
        let snap = page_snapshot::read(self.read(&course::snapshot_path(&course.id, n)).as_deref());
        let page = self.page_text(course, snap.as_ref())?;
        let watched = self.watch(course, chapter, &page, &stands)?;
        self.settle_video(course, n, &page, watched, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_not_heard_is_said_of_each_kind_once() {
        let chapter = |n: i32, note: String| Chapter { watched: true, video_note: note, ..Chapter::new(n, "Two", "") };
        let course: Course = neue_core::kotlinx::constant(r#"{"id":"c","start":"https://guides.example/x"}"#);
        let given = |chapters: Vec<Chapter>| unheard(&Course { chapters, ..course.clone() });
        for had in [Had::Nothing, Had::Pictures, Had::Words] {
            assert_eq!(given(vec![chapter(3, not_heard(&[3], had))]), [not_heard(&[3], had)]);
        }
        let all = [(2, Had::Nothing), (3, Had::Nothing), (5, Had::Nothing), (6, Had::Words), (7, Had::Words)];
        let more = [(10, Had::Pictures), (11, Had::Pictures)];
        let mut all: Vec<_> = all.into_iter().chain(more).map(|(n, had)| chapter(n, not_heard(&[n], had))).collect();
        all.push(chapter(8, "The video is protected (DRM).".into()));
        all.push(Chapter { watched: false, ..chapter(9, not_heard(&[9], Had::Nothing)) });
        assert_eq!(
            given(all),
            [
                "The videos of chapters 2, 3 and 5 were not heard, so their notes come from the page alone. Their sound could not be read.",
                "The videos of chapters 10 and 11 were not heard, so their notes come from the page and the pictures of the videos. Their sound could not be read.",
                "Part of the videos of chapters 6 and 7 was not heard, so their notes may miss something. Their sound could not be read.",
            ]
        );
    }

    #[test]
    fn a_page_that_never_stops_giving_sound_is_not_held_for_ever() {
        let mut played = Played { sound: Vec::new(), thumbs: Vec::new(), reached: 0.0, ended: false, left: false };
        for _ in 0..12 {
            played.takes(vec![vec![0; SOUND / 8]; 2]);
        }
        assert_eq!(played.sound.len(), SOUND / 8 * 9, "one piece past it, which says it was too much, and none after");
    }
}
