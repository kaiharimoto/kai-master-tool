//! The desk's voice over made-up devices: a microphone that plays samples of our own making, that is late, gives half, gives
//! nothing, never opens or is pulled out; and a transcriber that says what it was told to, late or never.

#[path = "common/quick.rs"]
mod quick;

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::seminar::seminar_listening::Raw;
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_profile::{DataRoot, Scratch};
use neue_sound::aloud::Aloud;
use neue_sound::desk::{Clip, DeskVoice, Transcriber};
use neue_sound::mic::{Asked, Hold, Mic, Owner};
use neue_sound::models::{Looks, Models, Unfetched};
use neue_sound::source::{Microphones, Sound, Source};
use neue_sound::{Ask, Heard, NOTHING_SAID, Voice};
use quick::quick;

/// A tenth of a second.
const SLICE: usize = 1_600;
/// A stop is answered within this: a tenth of a second, and what a busy machine takes to run a thread again.
const AT_ONCE: Duration = Duration::from_millis(250);

type Plays = Arc<dyn Fn(Sender<Sound>) + Send + Sync>;

/// A microphone that plays what `plays` sends.
struct MadeUp {
    plays: Plays,
    opened: Arc<AtomicUsize>,
}

impl Microphones for MadeUp {
    fn any(&self) -> bool {
        true
    }

    fn open(&self) -> Source {
        self.opened.fetch_add(1, Ordering::SeqCst);
        // Unbounded, so that what plays never waits; the channel's end tells it that nobody listens.
        let (to, from) = channel();
        let (tells, sound) = std::sync::mpsc::sync_channel(4096);
        let plays = Arc::clone(&self.plays);
        thread::spawn(move || plays(to));
        thread::spawn(move || {
            for sound in from {
                if tells.send(sound).is_err() {
                    return;
                }
            }
        });
        Source::made_up(sound)
    }
}

/// What a transcriber was handed.
#[derive(Debug, Clone, PartialEq)]
struct Handed {
    file: String,
    any_language: bool,
    samples: usize,
    hints: String,
    command: bool,
}

#[derive(Default)]
struct Writer {
    says: Mutex<Option<Result<String, String>>>,
    /// It never comes back by itself.
    hangs: bool,
    /// While this is held it writes, whoever still wants it.
    writes: Arc<Mutex<()>>,
    handed: Mutex<Vec<Handed>>,
}

impl Transcriber for Writer {
    fn write_out(&self, file: &Path, any_language: bool, clip: Clip<'_>, asked: &Asked) -> Result<String, String> {
        self.handed.lock().expect("a list").push(Handed {
            file: file.file_name().expect("a name").to_string_lossy().into_owned(),
            any_language,
            samples: clip.samples.len(),
            hints: clip.hints.to_string(),
            command: clip.command,
        });
        drop(self.writes.lock().expect("nobody fell"));
        while self.hangs && !asked.gone() {
            thread::sleep(Duration::from_millis(2));
        }
        self.says.lock().expect("words").clone().unwrap_or_else(|| Ok("some words".to_string()))
    }

    fn segments(&self, file: &Path, any: bool, clip: Clip<'_>, language: &str, _: &Asked) -> Result<Vec<Raw>, String> {
        self.handed.lock().expect("a list").push(Handed {
            file: format!("{} in '{language}'", file.file_name().expect("a name").to_string_lossy()),
            any_language: any,
            samples: clip.samples.len(),
            hints: clip.hints.to_string(),
            command: clip.command,
        });
        Ok(Vec::new())
    }
}

fn level(loud: i16) -> Vec<i16> {
    (0..SLICE).map(|i| if i % 2 == 0 { loud } else { -loud }).collect()
}

const ROOM: i16 = 100;
const VOICE: i16 = 4_000;

/// Runs of slices, as fast as they are read.
fn at_once(runs: &'static [(i16, usize)]) -> Plays {
    Arc::new(move |to| {
        let _ = to.send(Sound::Open);
        for (loud, slices) in runs {
            for _ in 0..*slices {
                let _ = to.send(Sound::Samples(level(*loud)));
            }
        }
        // Open, and silent from then on.
        thread::sleep(Duration::from_secs(20));
    })
}

struct Table {
    voice: Arc<DeskVoice>,
    writer: Arc<Writer>,
    opened: Arc<AtomicUsize>,
    mic: Mic,
    data: Scratch,
}

fn table(plays: Plays, writer: Writer) -> Table {
    looked_at(plays, writer, |_, _| Ok(true))
}

fn looked_at(plays: Plays, writer: Writer, looks: Looks) -> Table {
    let data = DataRoot::scratch().expect("a folder");
    let opened = Arc::new(AtomicUsize::new(0));
    let writer = Arc::new(writer);
    let microphones = Box::new(MadeUp { plays, opened: Arc::clone(&opened) });
    let transcriber: Arc<dyn Transcriber> = Arc::clone(&writer) as _;
    let refused = |_: &str, _: &mut dyn FnMut(&[u8]) -> bool| Err(Unfetched::Status(404));
    // As long as the real one, with nothing in it, and said to be whole.
    data.root().create_dir("voice").expect("a folder");
    let model = data.root().file_path("voice/ggml-base.en.bin").expect("a place");
    std::fs::File::create(model).expect("a file").set_len(VoiceModel::BaseEn.bytes()).expect("a length");
    let models = Models::looked_at(data.root().clone(), refused, looks);
    let voice = DeskVoice::new(models, microphones, transcriber, Aloud::by(None));
    Table { voice: Arc::new(voice), writer, opened, mic: Mic::default(), data }
}

fn ask(command: bool) -> Ask {
    Ask { model: VoiceModel::BaseEn, hints: "Paper Lantern & Moth, end turn".to_string(), command }
}

/// Someone listening on a thread of their own, as a page has them.
struct Listener {
    hold: Hold,
    heard: Arc<Mutex<Vec<Heard>>>,
    done: thread::JoinHandle<()>,
}

impl Table {
    fn listen(&self, owner: Owner, command: bool) -> Listener {
        let (hold, turn) = self.mic.take(owner).expect("the microphone");
        let heard = Arc::new(Mutex::new(Vec::new()));
        let (voice, to) = (Arc::clone(&self.voice), Arc::clone(&heard));
        let done = thread::spawn(move || {
            voice.listen(&ask(command), turn, &mut |some| to.lock().expect("a list").push(some));
        });
        Listener { hold, heard, done }
    }

    fn handed(&self) -> Vec<Handed> {
        self.writer.handed.lock().expect("a list").clone()
    }
}

impl Listener {
    /// All that was heard but how loud it was, once it is over.
    fn end(self) -> Vec<Heard> {
        self.done.join().expect("it ends");
        let all = self.heard.lock().expect("a list").clone();
        all.into_iter().filter(|heard| !matches!(heard, Heard::Level(_))).collect()
    }

    fn levels(&self) -> usize {
        self.heard.lock().expect("a list").iter().filter(|heard| matches!(heard, Heard::Level(_))).count()
    }

    fn until_levels(&self, n: usize) {
        until(|| self.levels() >= n);
    }
}

fn until(done: impl Fn() -> bool) {
    let begun = Instant::now();
    while !done() {
        assert!(begun.elapsed() < Duration::from_mins(1), "it never came");
        thread::sleep(Duration::from_millis(2));
    }
}

fn failed(why: &str) -> Vec<Heard> {
    vec![Heard::Failed(why.to_string())]
}

fn said(words: &str) -> Vec<Heard> {
    vec![Heard::Transcribing, Heard::Final(words.to_string())]
}

#[test]
fn a_turn_ends_at_a_pause_and_is_written_out() {
    let t = table(at_once(&[(ROOM, 5), (VOICE, 10), (ROOM, 40)]), Writer::default());
    let listener = t.listen(Owner::Ai, false);
    until(|| t.mic.owner().is_none());
    assert!(!listener.hold.active());
    // Five slices of the room, ten of a voice, and the twelve of quiet that end it: the rest is never read.
    assert_eq!(listener.levels(), 27);
    let first = listener.heard.lock().expect("a list")[5].clone();
    assert_eq!(first, Heard::Level(f32::from(VOICE) / 32_768.0));
    assert_eq!(listener.end(), said("some words"));
    let handed = t.handed();
    assert_eq!(handed.len(), 1);
    assert_eq!(
        (handed[0].file.as_str(), handed[0].any_language, handed[0].command),
        ("ggml-base.en.bin", false, false)
    );
    assert!(handed[0].samples >= 27 * SLICE && handed[0].hints == "Paper Lantern & Moth, end turn");
}

#[test]
fn a_command_ends_when_its_key_is_let_go_and_never_at_a_pause() {
    quick(AT_ONCE, a_key_let_go);
}

/// How long after its key a command was over.
fn a_key_let_go() -> Duration {
    // The room is heard first, as a message has it: by a message's rules this would be over at the pause.
    let t = table(at_once(&[(ROOM, 5), (VOICE, 10), (ROOM, 40)]), Writer::default());
    let listener = t.listen(Owner::Duel, true);
    listener.until_levels(55);
    thread::sleep(Duration::from_millis(30));
    assert_eq!(t.mic.owner(), Some(Owner::Duel), "a pause is no end");
    let let_go = Instant::now();
    listener.hold.stop();
    assert_eq!(listener.end(), said("some words"));
    let took = let_go.elapsed();
    // The key's clicks cut off at both ends.
    assert_eq!((t.handed()[0].samples, t.handed()[0].command), (55 * SLICE - 2_400 - 1_600, true));
    took
}

/// The key comes up in the middle of a slice, and the rest of it and one more are heard 20 ms later. How long after the key that
/// was, by the clock, comes back.
fn a_key_comes_up(t: &Table, more: &Sender<Vec<i16>>) -> (Duration, Listener) {
    let listener = t.listen(Owner::Duel, true);
    for _ in 0..5 {
        more.send(level(VOICE)).expect("heard");
    }
    more.send(level(VOICE)[..800].to_vec()).expect("heard");
    listener.until_levels(5);
    thread::sleep(Duration::from_millis(20));
    let up = Instant::now();
    listener.hold.stop();
    thread::sleep(Duration::from_millis(20));
    more.send(level(VOICE).repeat(2)[..2_400].to_vec()).expect("heard");
    (up.elapsed(), listener)
}

#[test]
fn the_slice_under_way_as_a_key_comes_up_is_heard_and_no_more() {
    // A computer that slept through the time the rest of a slice is waited for has tried nothing: it is asked again.
    for _ in 0..50 {
        let (more, plays) = channel::<Vec<i16>>();
        let plays = Mutex::new(Some(plays));
        let play: Plays = Arc::new(move |to| {
            let plays = plays.lock().expect("a list").take().expect("opened once");
            let _ = to.send(Sound::Open);
            for some in plays {
                let _ = to.send(Sound::Samples(some));
            }
        });
        let t = table(play, Writer::default());
        let (late, listener) = a_key_comes_up(&t, &more);
        if late > Duration::from_millis(60) {
            continue;
        }
        until(|| t.handed().len() == 1);
        assert_eq!(listener.levels(), 6);
        assert_eq!(t.handed()[0].samples, 7 * SLICE - 4_000);
        assert_eq!(listener.end(), said("some words"));
        return;
    }
    panic!("this computer is too busy to say");
}

#[test]
fn a_device_that_stalls_does_not_hold_a_stop() {
    quick(AT_ONCE, stopped_as_it_stalls);
}

fn stopped_as_it_stalls() -> Duration {
    let half: Plays = Arc::new(|to| {
        let _ = to.send(Sound::Open);
        let _ = to.send(Sound::Samples(level(VOICE).repeat(8)));
        let _ = to.send(Sound::Samples(vec![VOICE; 400]));
        thread::sleep(Duration::from_secs(20));
    });
    let t = table(half, Writer::default());
    let listener = t.listen(Owner::Duel, true);
    listener.until_levels(8);
    let stopped = Instant::now();
    listener.hold.stop();
    assert_eq!(listener.end(), said("some words"));
    let took = stopped.elapsed();
    assert_eq!(t.handed()[0].samples, 8 * SLICE + 400 - 4_000, "the half slice is kept");
    took
}

#[test]
fn silence_is_said_to_be_so_and_nothing_is_written_out() {
    let silent = table(at_once(&[(0, 100)]), Writer::default());
    let heard = silent.listen(Owner::Ai, false).end();
    let [Heard::Failed(why)] = &heard[..] else { panic!("{heard:?}") };
    assert!(why.starts_with("The microphone heard nothing at all. It may be muted"), "{why}");
    let room = table(at_once(&[(ROOM, 100)]), Writer::default());
    assert_eq!(room.listen(Owner::Ai, false).end(), failed(NOTHING_SAID));
    // A room that hums louder than a whisper: its hum is learnt, and is nobody.
    let hum = table(at_once(&[(1_000, 100)]), Writer::default());
    assert_eq!(hum.listen(Owner::Ai, false).end(), failed(NOTHING_SAID));
    // A key tapped: its click, and no voice.
    let click = table(at_once(&[(VOICE, 1), (ROOM, 3)]), Writer::default());
    let listener = click.listen(Owner::Duel, true);
    listener.until_levels(4);
    listener.hold.stop();
    assert_eq!(listener.end(), failed(NOTHING_SAID));
    for t in [silent, room, hum, click] {
        assert_eq!((t.handed().len(), t.mic.owner()), (0, None));
    }
}

#[test]
fn a_microphone_that_is_not_there_or_goes_is_said() {
    let none = table(Arc::new(|to| drop(to.send(Sound::Gone("none".into())))), Writer::default());
    let heard = none.listen(Owner::Ai, false).end();
    let [Heard::Failed(why)] = &heard[..] else { panic!("{heard:?}") };
    assert!(why.starts_with("No microphone could be opened."), "{why}");
    let died = table(Arc::new(drop), Writer::default());
    assert_eq!(died.listen(Owner::Ai, false).end(), heard, "a thread that dies as it opens");

    let pulled = |loud: i16| -> Plays {
        Arc::new(move |to| {
            let _ = to.send(Sound::Open);
            let _ = to.send(Sound::Samples(level(ROOM).repeat(5)));
            let _ = to.send(Sound::Samples(level(loud).repeat(9)));
            let _ = to.send(Sound::Samples(vec![loud; 100]));
            let _ = to.send(Sound::Gone("pulled out".into()));
        })
    };
    // Mid-word: a message keeps its words, and half a command is none.
    let message = table(pulled(VOICE), Writer::default());
    assert_eq!(message.listen(Owner::Ai, false).end(), said("some words"));
    assert_eq!(message.handed()[0].samples, 14 * SLICE + 100);
    for (loud, command) in [(VOICE, true), (ROOM, false)] {
        let t = table(pulled(loud), Writer::default());
        let heard = t.listen(Owner::Ai, command).end();
        let [Heard::Failed(why)] = &heard[..] else { panic!("{heard:?}") };
        assert!(why.starts_with("The microphone went away."), "{why}");
        assert!(t.handed().is_empty());
    }
}

/// How long a stop takes of one that listens to a microphone which never opens.
fn stopped_as_it_opens() -> Duration {
    let never: Plays = Arc::new(|to| {
        thread::sleep(Duration::from_secs(20));
        drop(to);
    });
    let t = table(never, Writer::default());
    let listener = t.listen(Owner::Duel, true);
    until(|| t.opened.load(Ordering::SeqCst) == 1);
    thread::sleep(Duration::from_millis(30));
    let stopped = Instant::now();
    listener.hold.stop();
    assert_eq!(listener.end(), failed(NOTHING_SAID));
    stopped.elapsed()
}

#[test]
fn a_microphone_slow_to_open_is_let_go_of_at_once() {
    quick(AT_ONCE, stopped_as_it_opens);
    // Late, and then as any other.
    let late: Plays = Arc::new(|to| {
        thread::sleep(Duration::from_millis(300));
        at_once(&[(ROOM, 5), (VOICE, 5), (ROOM, 15)])(to);
    });
    assert_eq!(table(late, Writer::default()).listen(Owner::Ai, false).end(), said("some words"));
}

#[test]
fn a_device_that_gives_nothing_for_ever_is_given_up_on() {
    let begun = Instant::now();
    let open: Plays = Arc::new(|to| {
        let _ = to.send(Sound::Open);
        thread::sleep(Duration::from_secs(20));
    });
    let never: Plays = Arc::new(|to| {
        thread::sleep(Duration::from_secs(20));
        drop(to);
    });
    let (one, other) = (table(open, Writer::default()), table(never, Writer::default()));
    let (one, other) = (one.listen(Owner::Ai, false), other.listen(Owner::Ai, false));
    let (one, other) = (one.end(), other.end());
    assert!(
        matches!(&one[..], [Heard::Failed(why)] if why.starts_with("The microphone heard nothing at all.")),
        "{one:?}"
    );
    assert!(
        matches!(&other[..], [Heard::Failed(why)] if why.starts_with("No microphone could be opened.")),
        "{other:?}"
    );
    assert!((8..12).contains(&begun.elapsed().as_secs()), "{:?}", begun.elapsed());
}

#[test]
fn a_command_a_device_stops_in_the_middle_of_is_none() {
    let t = table(at_once(&[(ROOM, 5), (VOICE, 9)]), Writer::default());
    let (command, silent) = (t.listen(Owner::Duel, true), table(at_once(&[(ROOM, 5)]), Writer::default()));
    let silent = silent.listen(Owner::Duel, true);
    let heard = command.end();
    let [Heard::Failed(why)] = &heard[..] else { panic!("{heard:?}") };
    assert!(why.starts_with("The microphone went away."), "{why}");
    assert!(t.handed().is_empty(), "half a command could be another one");
    assert_eq!(silent.end(), failed(NOTHING_SAID), "nothing was begun");
}

#[test]
fn empty_pieces_of_sound_hold_no_turn_open() {
    let empty: Plays = Arc::new(|to| {
        let _ = to.send(Sound::Open);
        while to.send(Sound::Samples(Vec::new())).is_ok() {
            thread::sleep(Duration::from_millis(5));
        }
    });
    let begun = Instant::now();
    let heard = table(empty, Writer::default()).listen(Owner::Ai, false).end();
    assert!(
        matches!(&heard[..], [Heard::Failed(why)] if why.starts_with("The microphone heard nothing at all.")),
        "{heard:?}"
    );
    assert!((8..12).contains(&begun.elapsed().as_secs()), "{:?}", begun.elapsed());
}

#[test]
fn a_model_that_is_not_whole_is_never_handed_over() {
    let why = "The speech model is damaged. Download it again.";
    let heard = |t: &Table| t.listen(Owner::Ai, false).end();
    let runs = || at_once(&[(ROOM, 5), (VOICE, 5), (ROOM, 20)]);
    // As long as it should be, and another sum.
    let t = looked_at(runs(), Writer::default(), |_, _| Ok(false));
    assert!(!t.voice.needs_model(VoiceModel::BaseEn), "nothing is known of it yet");
    assert_eq!(heard(&t).last(), Some(&Heard::Failed(why.into())));
    assert!(t.voice.needs_model(VoiceModel::BaseEn), "it is asked for again");
    t.voice.prewarm(VoiceModel::BaseEn);
    assert!(t.handed().is_empty());
    // Cut short, and gone.
    let t = table(runs(), Writer::default());
    let place = t.data.root().file_path("voice/ggml-base.en.bin").expect("a place");
    std::fs::File::options().write(true).open(&place).expect("it").set_len(5_000).expect("cut");
    assert_eq!(heard(&t).last(), Some(&Heard::Failed(why.into())));
    std::fs::remove_file(place).expect("gone");
    assert_eq!(heard(&t).last(), Some(&Heard::Failed(why.into())));
    assert!(t.handed().is_empty());
}

#[test]
fn a_model_is_looked_at_once_while_the_app_runs() {
    static LOOKED: AtomicUsize = AtomicUsize::new(0);
    let t = looked_at(at_once(&[(ROOM, 5), (VOICE, 5), (ROOM, 20)]), Writer::default(), |_, _| {
        LOOKED.fetch_add(1, Ordering::SeqCst);
        Ok(true)
    });
    t.voice.prewarm(VoiceModel::BaseEn);
    for _ in 0..2 {
        assert_eq!(t.listen(Owner::Ai, false).end(), said("some words"));
    }
    assert_eq!((LOOKED.load(Ordering::SeqCst), t.handed().len()), (1, 3));
}

#[test]
fn a_message_a_device_stops_in_the_middle_of_keeps_its_words() {
    let t = table(at_once(&[(ROOM, 5), (VOICE, 9)]), Writer::default());
    assert_eq!(t.listen(Owner::Ai, false).end(), said("some words"));
}

#[test]
fn a_third_listener_waits_for_the_first_too() {
    let t = table(at_once(&[(VOICE, 5)]), Writer::default());
    let (_had, first) = t.mic.take(Owner::Ai).expect("free");
    let second = t.listen(Owner::Duel, true);
    thread::sleep(Duration::from_millis(30));
    let third = t.listen(Owner::Ai, false);
    // The second was let go of as it waited: it ends, and has opened nothing.
    assert_eq!(second.end(), vec![]);
    thread::sleep(Duration::from_millis(100));
    assert_eq!(t.opened.load(Ordering::SeqCst), 0, "the first still has it");
    first.shut();
    third.until_levels(5);
    assert_eq!(t.opened.load(Ordering::SeqCst), 1);
}

#[test]
fn one_that_never_shuts_is_waited_for_once() {
    quick(AT_ONCE, the_third_beside_one_that_never_shuts);
}

fn the_third_beside_one_that_never_shuts() -> Duration {
    let t = table(at_once(&[(VOICE, 5)]), Writer::default());
    let (_had, _hangs) = t.mic.take(Owner::Ai).expect("free");
    let second = t.listen(Owner::Duel, true);
    second.until_levels(5);
    let (third, mut turn) = t.mic.take(Owner::Duel).expect("taken");
    let begun = Instant::now();
    turn.wait();
    let took = begun.elapsed();
    drop((third, turn));
    t.listen(Owner::Duel, true).until_levels(5);
    took
}

#[test]
fn what_is_let_go_of_hears_nothing_more_in_any_state() {
    quick(AT_ONCE, let_go_of_as_it_listens);
    quick(AT_ONCE, let_go_of_as_it_is_written_out);
}

fn let_go_of_as_it_listens() -> Duration {
    let t = table(at_once(&[(VOICE, 20)]), Writer::default());
    let listener = t.listen(Owner::Ai, false);
    listener.until_levels(20);
    let Listener { hold, heard, done } = listener;
    let gone = Instant::now();
    drop(hold);
    assert_eq!(t.mic.owner(), None);
    done.join().expect("it ends");
    let took = gone.elapsed();
    assert_eq!((heard.lock().expect("a list").len(), t.handed().len()), (20, 0));
    took
}

/// By a model that never comes back.
fn let_go_of_as_it_is_written_out() -> Duration {
    let hangs = Writer { hangs: true, ..Writer::default() };
    let t = table(at_once(&[(ROOM, 5), (VOICE, 5), (ROOM, 20)]), hangs);
    let Listener { hold, heard, done } = t.listen(Owner::Ai, false);
    until(|| t.handed().len() == 1);
    // A stop has nothing left to stop, and the words still come.
    hold.stop();
    assert!(hold.active());
    let gone = Instant::now();
    drop(hold);
    done.join().expect("it ends");
    let took = gone.elapsed();
    assert_eq!(heard.lock().expect("a list").last(), Some(&Heard::Transcribing));
    took
}

const LONG: &[(i16, usize)] = &[(VOICE, 10)];
const SHORT: &[(i16, usize)] = &[(ROOM, 3), (VOICE, 4), (ROOM, 3)];

#[test]
fn what_the_transcriber_makes_up_is_no_words() {
    let heard = |command: bool, runs: &'static [(i16, usize)], says: Result<&str, &str>| {
        let says = says.map(ToString::to_string).map_err(ToString::to_string);
        let t = table(at_once(runs), Writer { says: Mutex::new(Some(says)), ..Writer::default() });
        let listener = t.listen(Owner::Duel, command);
        listener.until_levels(runs.iter().map(|(_, n)| n).sum());
        listener.hold.stop();
        listener.end().pop().expect("an end")
    };
    let nothing = Heard::Failed(NOTHING_SAID.to_string());
    assert_eq!(heard(true, LONG, Ok("draw, draw, draw")), Heard::Final("draw".into()));
    assert_eq!(heard(false, LONG, Ok("draw, draw, draw")), Heard::Final("draw, draw, draw".into()));
    assert_eq!(heard(true, LONG, Ok("Subtitles by nobody")), nothing);
    assert_eq!(heard(false, LONG, Ok("Subtitles by nobody")), Heard::Final("Subtitles by nobody".into()));
    assert_eq!(heard(false, LONG, Ok(" [BLANK_AUDIO] ")), nothing);
    // A name from the priming, out of too little voice to have said it; the line's own words are said that quickly.
    assert_eq!(heard(true, SHORT, Ok("Paper Lantern & Moth.")), nothing);
    assert_eq!(heard(true, LONG, Ok("Paper Lantern & Moth.")), Heard::Final("Paper Lantern & Moth.".into()));
    assert_eq!(heard(true, SHORT, Ok("end turn")), Heard::Final("end turn".into()));
    assert_eq!(heard(true, LONG, Err("no file")), Heard::Failed("The speech model failed: no file".into()));
}

#[test]
fn whoever_listens_next_takes_the_microphone() {
    let t = table(at_once(&[(VOICE, 5)]), Writer::default());
    let ai = t.listen(Owner::Ai, false);
    ai.until_levels(5);
    let duel = t.listen(Owner::Duel, true);
    assert_eq!((t.mic.owner(), ai.hold.taken_by(), ai.hold.active()), (Some(Owner::Duel), Some(Owner::Duel), false));
    duel.until_levels(5);
    assert_eq!(t.opened.load(Ordering::SeqCst), 2);
    // The same owner again: the first stops, and is told of nobody.
    let again = t.listen(Owner::Duel, true);
    assert_eq!((duel.hold.taken_by(), duel.hold.active()), (None, false));
    again.until_levels(5);
    t.mic.stop();
    assert_eq!((ai.end(), duel.end(), again.end()), (vec![], vec![], said("some words")));
    assert_eq!(t.mic.owner(), None);
}

#[test]
fn a_microphone_is_opened_once_the_one_before_is_shut_and_not_its_words_waited_for() {
    // One who has it and does not shut it: waited for, a moment.
    let t = table(at_once(&[(VOICE, 5)]), Writer::default());
    let (_had, before) = t.mic.take(Owner::Ai).expect("free");
    let duel = t.listen(Owner::Duel, true);
    thread::sleep(Duration::from_millis(150));
    assert_eq!(t.opened.load(Ordering::SeqCst), 0, "two are never open at once");
    before.shut();
    duel.until_levels(5);
    drop(before);
    quick(Duration::from_millis(300), the_next_opens_as_words_are_written);
}

/// How long after it was asked for a microphone is open whose last listener has shut it, and has its words still written out by a
/// transcriber that cannot be hurried.
fn the_next_opens_as_words_are_written() -> Duration {
    let writes = Arc::new(Mutex::new(()));
    let held = writes.lock().expect("nobody fell");
    let slow = Writer { writes: Arc::clone(&writes), ..Writer::default() };
    let t = table(at_once(&[(ROOM, 5), (VOICE, 5), (ROOM, 20)]), slow);
    let ai = t.listen(Owner::Ai, false);
    until(|| t.handed().len() == 1);
    let asked = Instant::now();
    let _duel = t.listen(Owner::Duel, true);
    until(|| t.opened.load(Ordering::SeqCst) == 2);
    let took = asked.elapsed();
    assert!(!ai.done.is_finished(), "its words were waited for");
    drop(held);
    assert_eq!(ai.end(), [Heard::Transcribing]);
    took
}

#[test]
fn a_message_is_written_out_however_short_its_voice() {
    let t = table(at_once(&[(ROOM, 5), (VOICE, 1), (ROOM, 20)]), Writer::default());
    assert_eq!(t.listen(Owner::Ai, false).end(), said("some words"));
}

#[test]
fn a_seminar_keeps_the_microphone() {
    let mic = Mic::default();
    let (ai, listens) = mic.take(Owner::Ai).expect("free");
    let (seminar, mut records) = mic.take(Owner::Seminar).expect("a seminar takes it");
    assert_eq!(ai.taken_by(), Some(Owner::Seminar));
    for owner in [Owner::Ai, Owner::Duel] {
        assert_eq!(mic.take(owner).err(), Some(Owner::Seminar));
    }
    assert_eq!((mic.owner(), seminar.active(), seminar.taken_by()), (Some(Owner::Seminar), true, None));
    assert!(!records.asked().stopped());
    records.wait();
    drop(listens);
    // Whatever talk mode ends or a take begins with, it records on; it stops by its own hold.
    mic.stop();
    assert!(!records.asked().stopped());
    seminar.stop();
    assert!(records.asked().stopped() && !records.asked().gone());
    let (second, still) = mic.take(Owner::Seminar).expect("its own");
    assert!(records.asked().gone() && seminar.taken_by().is_none());
    seminar.stop();
    assert!(records.asked().gone(), "what is gone is not wanted again by a stop");
    drop(second);
    assert_eq!(mic.owner(), None);
    assert!(mic.take(Owner::Duel).is_ok(), "one let go of keeps nobody out");
    drop(still);
}

/// It waits for the one before to shut the microphone, and no longer than a moment for one that does not.
#[test]
fn a_microphone_nobody_shuts_is_waited_for_a_moment() {
    quick(Duration::from_millis(900), || {
        let mic = Mic::default();
        let (_ai, _listens) = mic.take(Owner::Ai).expect("free");
        let (_seminar, mut records) = mic.take(Owner::Seminar).expect("a seminar takes it");
        let begun = Instant::now();
        records.wait();
        let took = begun.elapsed();
        assert!(took >= Duration::from_millis(390), "{took:?}");
        took
    });
}

/// It waits for a microphone nobody shuts, and is let go of itself.
#[test]
fn one_let_go_of_as_it_waits_waits_no_more() {
    quick(AT_ONCE, let_go_of_as_it_waits);
}

fn let_go_of_as_it_waits() -> Duration {
    let mic = Mic::default();
    let (seminar, _still) = mic.take(Owner::Seminar).expect("free");
    drop(seminar);
    let (duel, mut next) = mic.take(Owner::Duel).expect("one let go of keeps nobody out");
    let goes = thread::spawn(move || {
        thread::sleep(Duration::from_millis(30));
        drop(duel);
        Instant::now()
    });
    next.wait();
    goes.join().expect("let go of").elapsed()
}

#[test]
fn a_microphone_shut_lets_the_next_one_in_before_its_words_are_written() {
    quick(Duration::from_millis(300), the_next_one_in);
}

fn the_next_one_in() -> Duration {
    let mic = Mic::default();
    let (_, before) = mic.take(Owner::Ai).expect("free");
    let (_hold, mut next) = mic.take(Owner::Duel).expect("taken");
    let (tells, told) = channel();
    thread::spawn(move || {
        tells.send(Instant::now()).expect("waited for");
        thread::sleep(Duration::from_millis(40));
        before.shut();
        thread::sleep(Duration::from_secs(2));
    });
    let begun = told.recv().expect("it begins");
    next.wait();
    let took = begun.elapsed();
    assert!(took >= Duration::from_millis(30), "{took:?}");
    took
}

#[test]
fn a_model_is_made_ready_only_where_it_is() {
    let t = table(at_once(&[]), Writer::default());
    t.voice.prewarm(VoiceModel::Base);
    assert!(t.handed().is_empty() && t.voice.needs_model(VoiceModel::Base));
    let file = t.data.root().file_path("voice/ggml-base.bin").expect("a place");
    std::fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
    std::fs::File::create(&file).expect("a file").set_len(VoiceModel::Base.bytes()).expect("a length");
    t.voice.prewarm(VoiceModel::Base);
    let ready = Handed {
        file: "ggml-base.bin".into(),
        any_language: true,
        samples: 8_000,
        hints: String::new(),
        command: true,
    };
    assert_eq!(t.handed(), [ready]);
    assert_eq!(t.voice.download(VoiceModel::Base, &mut |_| true), Err("The download was refused (404).".to_string()));
    assert_eq!(t.opened.load(Ordering::SeqCst), 0, "nothing listened");
}

/// A device that goes on giving pieces with nothing in them has stopped as much as one that gives none.
#[test]
fn a_command_that_ends_in_empty_pieces_is_none() {
    let runs_dry: Plays = Arc::new(|to| {
        let _ = to.send(Sound::Open);
        let _ = to.send(Sound::Samples(level(VOICE).repeat(9)));
        while to.send(Sound::Samples(Vec::new())).is_ok() {
            thread::sleep(Duration::from_millis(5));
        }
    });
    let t = table(runs_dry, Writer::default());
    let heard = t.listen(Owner::Duel, true).end();
    assert!(matches!(&heard[..], [Heard::Failed(why)] if why.starts_with("The microphone went away.")), "{heard:?}");
    assert!(t.handed().is_empty());
}

/// What is read aloud waits for a microphone let go of and still open, and never for one somebody holds.
#[test]
fn only_who_was_let_go_of_is_waited_for_before_words_are_read_aloud() {
    quick(Duration::from_millis(300), || {
        let mic = Mic::default();
        let (ai, listens) = mic.take(Owner::Ai).expect("free");
        let begun = Instant::now();
        mic.leaving().wait();
        let took = begun.elapsed();
        drop(ai);
        let (went, gone) = (Instant::now(), Arc::new(AtomicUsize::new(0)));
        let own = Arc::clone(&gone);
        let shuts = thread::spawn(move || {
            thread::sleep(Duration::from_millis(60));
            own.store(1, Ordering::SeqCst);
            drop(listens);
        });
        mic.leaving().wait();
        assert_eq!(gone.load(Ordering::SeqCst), 1, "it was not waited for: {:?}", went.elapsed());
        shuts.join().expect("shut");
        took
    });
}

#[test]
fn a_seminar_too_is_let_go_of_as_the_app_ends() {
    let mic = Mic::default();
    mic.shut();
    let (seminar, records) = mic.take(Owner::Seminar).expect("free");
    mic.shut();
    assert!(records.asked().gone() && !seminar.active() && mic.owner().is_none());
}

/// A window of a seminar goes to the model asked for, as it is, in the language asked for.
#[test]
fn a_seminars_window_is_written_out_by_the_model_asked_for() {
    let t = table(at_once(&[]), Writer::default());
    assert!(t.voice.writes_seminars());
    let writes = |model| t.voice.segments(model, &[0.5; 70], "a made-up name", "fr");
    assert_eq!(writes(VoiceModel::Base), Err("The speech model is damaged. Download it again.".to_string()));
    std::fs::File::create(t.data.root().file_path("voice/ggml-base.bin").expect("a place"))
        .expect("a file")
        .set_len(VoiceModel::Base.bytes())
        .expect("a length");
    let handed = |file: &str, any_language| Handed {
        file: format!("{file} in 'fr'"),
        any_language,
        samples: 70,
        hints: "a made-up name".into(),
        command: false,
    };
    assert!(writes(VoiceModel::Base).is_ok() && writes(VoiceModel::BaseEn).is_ok());
    assert_eq!(t.handed(), [handed("ggml-base.bin", true), handed("ggml-base.en.bin", false)]);
}

/// The desk's voice reads by its reader, and stops and ends with it.
#[cfg(unix)]
#[test]
fn a_desk_reads_aloud_by_its_reader() {
    let begun = Arc::new(AtomicUsize::new(0));
    let counts = Arc::clone(&begun);
    let aloud = Aloud::made_up(move |_, _| {
        counts.fetch_add(1, Ordering::SeqCst);
        neue_sound::aloud::Start { program: "sleep", arguments: vec!["30".into()], input: None, hush: None }
    });
    let data = DataRoot::scratch().expect("a folder");
    let refused = |_: &str, _: &mut dyn FnMut(&[u8]) -> bool| Err(Unfetched::Status(404));
    let models = Models::looked_at(data.root().clone(), refused, |_, _| Ok(true));
    let plays = at_once(&[]);
    let microphones = Box::new(MadeUp { plays, opened: Arc::default() });
    let voice = Arc::new(DeskVoice::new(models, microphones, Arc::<Writer>::default(), aloud));
    assert!(voice.can_listen() && voice.can_speak());
    for (n, ends) in [(1, DeskVoice::stop_speaking as fn(&DeskVoice)), (2, DeskVoice::close)] {
        let own = Arc::clone(&voice);
        let reads = thread::spawn(move || own.speak("some words", 1.0, &|| true));
        until(|| begun.load(Ordering::SeqCst) == n);
        thread::sleep(Duration::from_millis(100));
        assert!(!reads.is_finished(), "it is being read");
        let since = Instant::now();
        ends(&voice);
        reads.join().expect("read");
        assert!(since.elapsed() < Duration::from_secs(10), "{:?}", since.elapsed());
    }
    let since = Instant::now();
    voice.speak("more", 1.0, &|| true);
    assert!(since.elapsed() < Duration::from_secs(10), "nothing is read once the app ends");
}
