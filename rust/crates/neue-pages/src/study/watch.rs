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

use super::engine::{Engine, Trouble};
use super::pictures;
use super::run::ENOUGH_WORDS;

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
/// How long a line of the transcript is, about (`Transcript.of`'s own).
const LINE: usize = 240;
/// How different two scenes are (`KeyFrames.pick`'s own).
const SCENE: f64 = 0.08;

/// `Watched`: what became of a chapter's video.
pub(super) enum Watched {
    /// Its transcript and pictures, with the page's words: the chapter's text.
    Done(String),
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
}

impl Engine {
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
        // Its host, on https; empty when it is not.
        let site = |url: &str| {
            let secure = url.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://"));
            let host = if secure { browse_guard::host(url) } else { String::new() };
            host.strip_prefix("www.").unwrap_or(&host).to_string()
        };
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

    /// `watch(course, chapter, pageWords)`.
    pub(super) fn watch(&self, course: &Course, chapter: &Chapter, page_words: &str) -> Result<Watched, Trouble> {
        let n = chapter.n;
        let place = format!("ch. {n}");
        let Some(mut video) = self.on(WebSurface::video)? else {
            return Ok(Watched::Failed("The video would not load.".into()));
        };
        if !kotlin::is_blank(&video.frame) {
            match self.player(&video.frame, &chapter.url)? {
                Ok(own) => video = own,
                Err(why) => return Ok(Watched::Failed(why.into())),
            }
        }
        self.line(format!("Watching chapter {n}: {}", chapter.title));
        let watching = format!("Watching chapter {n}: {}", chapter.title);
        let how = format!(
            "Playing the video muted at {WATCH_RATE}\u{d7} \u{2014} its captions, or its sound for the voice model, and a picture at each new scene."
        );
        self.reads(&watching, &how, &place);
        let mut said = self.captions()?;
        if said.words() > 0 {
            self.reads(&watching, &said.render(&chapter.title), &place);
        }
        // Captions that stop early are a player loading them as it plays: listened to as well when the voice model is here.
        let deaf = self.ways.deaf(&self.given().prefs.voice_model);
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
        let mut played = Played { sound: Vec::new(), thumbs: Vec::new(), reached: 0.0, ended: false };
        if started == "ok" {
            self.play(&video, &shots, listen, &mut played)?;
            if !listen || partial {
                let again = self.captions()?;
                if again.words() > said.words() {
                    said = again;
                }
            }
        }
        if listen && !played.sound.is_empty() {
            self.line(format!("Listening to chapter {n}: {}", chapter.title));
            let title = format!("Listening to chapter {n}: {}", chapter.title);
            self.reads(&title, "Transcribing the video's sound on this computer\u{2026}", &place);
            let (kb, at) = (played.sound.len() / 1024, clock(ms(played.reached)));
            self.event(&format!("transcribing chapter {n}: {kb} KB of sound, {at} played"));
            let halt = self.halt();
            let model = self.given().prefs.voice_model;
            let lines = self.ways.transcribe(&played.sound, &model, WATCH_RATE, &halt);
            self.rest(0)?;
            let heard = Transcript::of(&lines?, LINE);
            self.event(&format!("transcribed chapter {n}: {} words", heard.words()));
            if heard.words() > said.words() {
                said = heard;
            }
        }
        let kept = self.keep_frames(&course.id, n, &shots, &played.thumbs)?;
        if said.words() == 0 && kept.is_empty() {
            return Ok(Watched::Failed(if started == "ok" {
                "Nothing could be heard or seen in the video.".into()
            } else {
                format!("The video would not play: {started}")
            }));
        }
        let short = video.duration > 0.0 && !played.ended && played.reached < video.duration * 0.95;
        let mut out = said.render(&chapter.title);
        self.reads(&format!("Chapter {n}'s video, heard: {}", chapter.title), &out, &place);
        // What could not be had is said, never passed off as the whole.
        let mut notes = Vec::new();
        if short {
            let (reached, whole) = (clock(ms(played.reached)), clock(ms(video.duration)));
            notes.push(format!("(Only the first {reached} of {whole} could be played.)"));
        }
        if listen && said.words() == 0 {
            notes.push("(No speech was heard in the video: its pictures are what it shows.)".into());
        }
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
        Ok(Watched::Done(out))
    }

    /// The video played whole, its pictures put on the disk as it goes, and its sound kept when it is `listen`ed to.
    fn play(&self, video: &Video, shots: &str, listen: bool, played: &mut Played) -> Result<(), Trouble> {
        // As long as it takes at its pace and a minute more, never past the longest video there is.
        let seconds = if video.duration > 0.0 { video.duration.min(MAX_VIDEO) } else { MAX_VIDEO };
        let limit = self.ways.now().saturating_add(ms(seconds / WATCH_RATE)).saturating_add(60_000);
        let (mut last, mut still) = (0, self.ways.now());
        while self.ways.now() < limit {
            let Some(now) = self.on(WebSurface::video)? else { break };
            if now.ended {
                played.ended = true;
                break;
            }
            if now.time > played.reached + 0.5 {
                (played.reached, still) = (now.time, self.ways.now());
            } else if self.ways.now() - still > STALL {
                break;
            }
            if self.ways.now() - last >= SHOT_EVERY {
                last = self.ways.now();
                if let Some(shot) = self.on(|b| b.video_frame(1.0))? {
                    let at = ms(now.time);
                    self.write_bytes(&format!("{shots}/{at}.jpg"), &shot)?;
                    played.thumbs.push((at, pictures::thumbnail(&shot)));
                    let caption = format!("{} of {}", clock(at), clock(ms(video.duration)));
                    self.monitored(|m| m.sees(shot, &caption));
                }
            }
            let sound = self.on(WebSurface::take_sound)?;
            if listen {
                played.sound.extend(sound.into_iter().flatten());
            }
            self.rest(1_000)?;
        }
        self.on(WebSurface::stop_listening)?;
        if listen {
            played.sound.extend(self.on(WebSurface::take_sound)?.into_iter().flatten());
        }
        Ok(())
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
            Watched::Done(text) => {
                self.overwrite(&path, &text)?;
                // Noted before without its video: noted again, and the playbook and guide made again after.
                let again = Course { distil_depth: now.distil_depth.min(DEPTH - 1), ..now.renoted() };
                self.save(&again.with_chapter(&Chapter {
                    kind: if words < VIDEO_WORDS { ChapterKind::Video } else { ChapterKind::Text },
                    state: ChapterState::Read,
                    words: many(chapters::words(&text)),
                    error: String::new(),
                    watched: true,
                    video_note: String::new(),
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
        self.visit(course, &chapter.url)?;
        if !self.on(WebSurface::has_video)? {
            let c = self.load(&course.id).unwrap_or_else(|| course.clone());
            let now = c.chapter(n).unwrap_or(chapter).clone();
            let none = Chapter { video_checked: true, has_video: false, watched: true, ..now };
            return self.save(&c.with_chapter(&none));
        }
        let snap = page_snapshot::read(self.read(&course::snapshot_path(&course.id, n)).as_deref());
        let page = self.page_text(course, snap.as_ref())?;
        let watched = self.watch(course, chapter, &page)?;
        self.settle_video(course, n, &page, watched, false)
    }
}
