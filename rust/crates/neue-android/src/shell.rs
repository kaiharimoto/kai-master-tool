//! The Android shell: `GameActivity` hands `android_main` its app; this opens the preview's own folder (seeding it with
//! the made-up scene when the walk asks), hosts the builder ([`neue_host::Host`]), and runs the activity's events into
//! it: fingers through `DeskTouch` ([`neue_pages::fingers`]), a mouse and a keyboard plugged into a tablet through the
//! desk's tables, the soft keyboard's text through `GameTextInput`'s state, and Back through `BackChain`. It draws a frame
//! with Skia on GLES when something drawn changed, and saves a changed deck as the activity leaves the screen, as
//! Kotlin's `MainActivity.onStop` does.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use android_activity::input::{
    Axis, ImeOptions, InputEvent, InputType, KeyAction, KeyEvent, KeyMapChar, MotionAction, MotionEvent,
    TextInputAction, ToolType,
};
use android_activity::ndk::configuration::{Keyboard, KeysHidden};
use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent};
use neue_core::companion::session::{RoundInstant, round_time};
use neue_core::motion::lean_pose::LeanPose;
use neue_devices::sound::SystemSpeaker;
use neue_host::companion::Matches;
use neue_host::waiting::{self, LOOKS, SHOWN_AFTER};
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::text::Caret;
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::{BuilderState, Form};
use neue_pages::companion::{Ask, Companion, Field, Page};
use neue_pages::desk::{self, Input};
use neue_pages::fingers::{Finger, FingerPhase};
use neue_pages::offline::{self, Job};
use neue_pages::pages::duel::net::Network;
use neue_pages::shell::Pointer;
use neue_pages::{backups, cursor, effects, start, updates};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;
use neue_store::start::Began;
use neue_store::watch::{Far, Watch};
use skia_safe::{AlphaType, Color, ColorType, ImageInfo};

/// What a mouse's pointer is made of: which it is, the look and whether its contrast is high, the screen's hundredths, and the paw's press.
type Worn = (Pointer, Look, bool, i32, Option<bool>);

/// A colour as the four bytes a pixel read back holds: red, green, blue and alpha.
fn bytes(colour: Color) -> [u8; 4] {
    [colour.r(), colour.g(), colour.b(), colour.a()]
}

use crate::asks::{self, Asks, what};
use crate::buttons::{self, Buttons};
use crate::fetch::{self, Found};
use crate::gl::{Gl, Target};
use crate::handed::{self, Screen};
use crate::keys::Waiting;
use crate::log::{
    self, AI, BACK, COMPANION, CRASH, FRAME, IME, KEY, LAYOUT, LIFE, NET, SAVE, SCREEN, START, SURFACE, TOUCH, say,
    say_walk,
};
use crate::panics::Provoked;
use crate::reader::{self, Reader};
use crate::remote::Follows;
use crate::stops::STOPS;
use crate::turns::Turns;
use crate::typing::{self, Became, Said, Typing};
use crate::work::{System, Work};
use crate::{crashes, keys, named, platform, remote_keys, takes, text, voice, ways};

/// The version it was packaged as (`build.gradle.kts`), which an update is held against; the workspace's own where it was not.
const VERSION: &str = match option_env!("NEUE_VERSION") {
    Some(version) if !version.is_empty() => version,
    _ => env!("CARGO_PKG_VERSION"),
};
/// The folder in the app's own files that the Java activity puts the made-up scene in when the walk asks
/// (`NeueActivity.seedScene`): outside the preview's data folder, read once and taken away.
const SEED: &str = "seed";
/// How the sensors are asked for the light on the cards alone (`Tilt.java`).
const LIGHT: &str = "light";

/// How long the loop sleeps at most with nothing owed. Whatever Java or a thread has to say wakes it, as it does a desk's.
const NAP: Duration = Duration::from_mins(1);

/// The same before there is a window, where a thread's end is asked after.
const IDLE: Duration = Duration::from_secs(1);

/// The most characters a layout's line holds: well under where the device's log cuts a line.
const LAYOUT_LINE: usize = 700;

/// The insets the page keeps clear of: the system bars and the cutout, left, top, right and bottom, in pixels.
fn insets() -> (i32, i32, i32, i32) {
    let i = &platform::INSETS;
    let get = |n: usize| i[n].load(Ordering::SeqCst).max(0);
    (get(0), get(1), get(2), get(3))
}

/// Now, in epoch milliseconds.
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// A key of a hardware keyboard as it was heard: its name in the shortcut table, whether it went down or came up, whether it is held,
/// the modifiers with it, and what it types.
#[derive(Clone, Copy)]
struct Heard {
    name: Option<&'static str>,
    down: bool,
    again: bool,
    meta: u32,
    types: Option<char>,
}

/// The field that has the keys: the page's search, the palette's or a dialog's over it, or one of the companion's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keys {
    Search,
    /// A page's own, of one line or of several.
    Page {
        lines: bool,
    },
    Palette,
    Dialog,
    /// A field that holds a key or a password, whoever's it is.
    Secret,
    Companion(Field),
}

/// A field by which it is of the app's, and by its name on the page.
type Named = (Keys, Option<String>);

/// The number of the last telling of all, whichever activity it was told to.
static TOLD: AtomicI64 = AtomicI64::new(0);

impl Keys {
    /// What the soft keyboard is told of the field (`KeyboardOptions`): what it holds, and its own key.
    fn editor(self) -> (InputType, TextInputAction, ImeOptions) {
        let text = InputType::TYPE_CLASS_TEXT;
        match self {
            Keys::Search | Keys::Companion(Field::Search) => {
                (text, TextInputAction::Search, ImeOptions::IME_FLAG_NO_FULLSCREEN)
            }
            Keys::Companion(Field::Minutes | Field::Amount) => {
                (InputType::TYPE_CLASS_NUMBER, TextInputAction::Done, ImeOptions::IME_FLAG_NO_FULLSCREEN)
            }
            // The palette is a command line: its key reads Go, and runs the row the keys are on (`Palette.kt`).
            Keys::Palette => (text, TextInputAction::Go, ImeOptions::IME_FLAG_NO_FULLSCREEN),
            Keys::Dialog | Keys::Companion(Field::FindDeck) => {
                (text, TextInputAction::Done, ImeOptions::IME_FLAG_NO_FULLSCREEN)
            }
            Keys::Page { lines: false } => (text, TextInputAction::Done, ImeOptions::IME_FLAG_NO_FULLSCREEN),
            // Dots here, and a key the keyboard learns nothing of, offers nowhere and sends to nobody (`KeyboardType.Password`).
            Keys::Secret => (
                text | InputType::TYPE_TEXT_VARIATION_PASSWORD | InputType::TYPE_TEXT_FLAG_NO_SUGGESTIONS,
                TextInputAction::Done,
                ImeOptions::IME_FLAG_NO_FULLSCREEN | ImeOptions::IME_FLAG_NO_PERSONALIZED_LEARNING,
            ),
            // Many lines: the keyboard's Enter is a new one.
            Keys::Page { lines: true } | Keys::Companion(Field::Notes) => (
                text | InputType::TYPE_TEXT_FLAG_MULTI_LINE | InputType::TYPE_TEXT_FLAG_CAP_SENTENCES,
                TextInputAction::None,
                ImeOptions::IME_FLAG_NO_FULLSCREEN | ImeOptions::IME_FLAG_NO_ENTER_ACTION,
            ),
        }
    }
}

#[allow(clippy::struct_excessive_bools)] // Four facts of the loop, each read alone.
struct Shell {
    /// Ai at work, as the system is told of it.
    work: Work,
    app: AndroidApp,
    host: Host,
    /// The preview's own folder.
    root: Option<Arc<DataRoot>>,
    /// What the builder asked of the platform, and the codes read so far.
    asks: Asks,
    gl: Option<Gl>,
    target: Option<Target>,
    /// Surfaces made so far, and frames drawn on this one.
    surfaces: u32,
    frames: u32,
    /// Whether the first card's picture has been read back from this surface.
    pictured: bool,
    /// Pixels a dp.
    density: f32,
    /// Whether a frame is owed.
    owed: bool,
    /// The layout last said, so it is said again only when it changed, and how many have been said.
    said: String,
    /// And what its passing note last said, for the walk.
    noted: String,
    layouts: u32,
    /// The field that had the keys at the last look, which the soft keyboard was asked for.
    typing: Option<Keys>,
    /// What the input method was told, and what it made of it.
    tellings: Typing<Named>,
    /// An accent typed on a keyboard, which goes on the letter after it.
    accent: Option<char>,
    /// What the screen was last asked for, and whether the sensors were.
    screen: Option<Screen>,
    /// What a mouse's pointer was last made of; none until a mouse has been over the page, which most phones never see.
    pointer: Option<Worn>,
    /// The faces its picture is made with.
    fonts: Fonts,
    /// Whether Back is the app's to take, as Java was last told.
    takes_back: bool,
    turns: Turns,
    tilting: &'static str,
    /// `TalkBack`, while it is on.
    reader: Reader,
    /// The soft keyboard as Java last said it.
    keyboard: i32,
    /// The mouse button held, while one is.
    buttons: Buttons,
    /// The deck's save last seen: changed and not yet saved.
    dirty: bool,
    /// The activity is gone: the loop ends.
    gone: bool,
}

/// What a person reads in the app's place when what it keeps did not open. A folder that was refused says why in whole
/// sentences; a library that did not open in a folder that `stands` has `SQLite`'s words.
fn unopened(why: Option<&str>, stands: bool) -> Option<String> {
    let why = why.filter(|_| neue_core::edition::SWITCHED)?;
    Some(if stands { format!("Your library could not be opened. It says: {why}.") } else { why.to_string() })
}

/// Where the last run and the start `began` left off, said: a deck it copied as it crashed among it, and this one's left for a crash to
/// copy.
fn picks_up(host: &mut Host, root: Option<&DataRoot>, began: &Began) {
    backups::began(&mut host.app, began);
    let Some(root) = root else { return };
    host.restarted(root);
    // A deck's name is the person's word: said where a walk reads the log, and nowhere else.
    if let Some(note) = host.app.notes.said().filter(|_| log::is_watched()) {
        say(CRASH, &format!("the last run left: {}", note.words()));
    }
    crashes::copies(host.standing());
}

/// What the builder opened with: counts and the deck's name, for a walk's log.
fn say_opened(state: &BuilderState) {
    say(
        START,
        &format!(
            "builder: pool {} cards; deck {:?} main {} extra {} side {}; saved as {}",
            state.cards.size(),
            state.name,
            state.deck.main.len(),
            state.deck.extra.len(),
            state.deck.side.len(),
            state.deck_id.as_deref().unwrap_or("nothing yet")
        ),
    );
    if state.cards.size() == 0 {
        say(START, "the pool is empty: it is fetched from YGOPRODeck (the walk seeds the made-up scene instead)");
    }
}

/// What is done beside the window wakes it.
fn woken(host: &mut Host) {
    host.app.waker.bind(platform::wake);
    neue_host::background::HERE.wakes(host.app.waker.clone());
    host.app.builder.away = Some(host.app.waker.clone());
}

/// The app's thread, from `android_main` to the activity's end.
pub fn run(app: &AndroidApp) {
    log::start();
    platform::set_waker(app.create_waker());
    say(START, &format!("android_main: GameActivity, Android API {}", AndroidApp::sdk_version()));
    // A crash waits to be shown (`StartActivity`): nothing of the builder's starts under it.
    if crashes::HOLD.load(Ordering::SeqCst) {
        say(START, "a crash from last time waits to be shown: the builder does not start");
        return;
    }
    let fonts = match Fonts::for_a_person() {
        Ok(fonts) => fonts,
        Err(why) => {
            say(START, &format!("the fonts did not load: {why}"));
            return;
        }
    };
    let Some(Opened { root, began, mut waited }) = opened(app, &fonts) else { return };
    let loaded = builder::own(root.as_deref());
    if let Some(said) = &loaded.said {
        say(START, said);
    }
    if let Some(why) = unopened(loaded.unkept.as_deref(), root.is_ok()) {
        return stopped(app, &why);
    }
    say_opened(&loaded.app.builder);
    let root = root.ok();
    // An empty pool is fetched whatever its record says (`DeckBuilderState.start`).
    let empty = loaded.app.builder.cards.size() == 0;
    // The pictures read from the preview's folder or fetched, and the pool brought up to date, off this thread.
    let pictures = root.as_ref().map(|root| {
        fetch::start_pool(Arc::clone(root), empty);
        Box::new(fetch::Pictures::start(Arc::clone(root))) as Box<dyn neue_host::Pictures>
    });
    let pointers = fonts.clone();
    let mut host = Host::new(fonts, loaded, pictures, Box::new(|words: &str| say(SAVE, words)));
    host.app.version = VERSION.to_string();
    woken(&mut host);
    host.app.android = true;
    host.app.zone = platform::zone_ahead;
    picks_up(&mut host, root.as_deref(), &began);
    if root.is_some() {
        neue_pages::offline::opens(&mut host.app);
    }
    given(&mut host, root.as_ref());
    // Every card's original, in the app's own folder, over a network that costs nothing.
    host.opens_art(Arc::new(ways::Originals));
    let asks = Asks::after(host.app.folder.as_ref());
    let mut shell = Shell {
        app: app.clone(),
        host,
        root,
        asks,
        gl: waited.gl.take(),
        target: None,
        surfaces: 0,
        frames: 0,
        pictured: false,
        density: 1.0,
        owed: false,
        said: String::new(),
        noted: String::new(),
        layouts: 0,
        typing: None,
        tellings: Typing::after(TOLD.load(Ordering::SeqCst)),
        accent: None,
        screen: None,
        pointer: None,
        fonts: pointers,
        takes_back: false,
        turns: Turns::default(),
        tilting: "off",
        reader: Reader::default(),
        keyboard: -1,
        buttons: Buttons::default(),
        dirty: false,
        gone: false,
        work: Work::over(TELLS),
    };
    // `GameActivity` hands on a pointer's place alone unless it is asked for more.
    app.enable_motion_axis(Axis::Vscroll);
    shell.caught_up(&waited);
    while !shell.gone {
        // What waits is heard before the time that went by is acted on, with no frame drawn between: after a slow one the second tap
        // of a double-tap is here already, and a tick first would open the card for the first alone.
        let mut heard = false;
        listens(app, Duration::ZERO, |event| {
            heard |= !matches!(event, PollEvent::Timeout);
            shell.event(event);
        });
        if shell.gone {
            break;
        }
        // What was heard is answered at once, and not after a sleep.
        let next = shell.next_look();
        let timeout = if heard { Duration::ZERO } else { next };
        listens(app, timeout, |event| shell.event(event));
        shell.after_events();
    }
    shell.ends();
    say(LIFE, "android_main ends");
}

/// What the system says, heard: every turn of this thread hears it here, so that a stop is said to be done with once what it keeps
/// is kept, which Android's own thread waits for ([`crate::stops`]).
fn listens(app: &AndroidApp, longest: Duration, mut hears: impl FnMut(PollEvent<'_>)) {
    app.poll_events(Some(longest), |event| {
        let stops = matches!(event, PollEvent::Main(MainEvent::Stop));
        hears(event);
        if stops {
            STOPS.one_more();
        }
    });
}

/// What the system said while the data was being kept, as it stood at the end.
#[derive(Default)]
struct Waited {
    /// There is a window to draw in.
    window: bool,
    /// It has the focus.
    focused: bool,
    /// The activity is in sight.
    in_sight: bool,
    /// What the page over a long copy was drawn with, which the app goes on with.
    gl: Option<Gl>,
}

/// The app does not open over data that could not be: with nothing in it, it would look like every deck lost. The person is told
/// why, by the system's own window, and closing that closes the app. The preview opens, and says that it keeps nothing.
fn stopped(app: &AndroidApp, why: &str) {
    crate::asks::ask(app, crate::asks::what::STOPPED, why, "");
    let mut gone = false;
    while !gone {
        listens(app, IDLE, |event| gone |= matches!(event, PollEvent::Main(MainEvent::Destroy)));
    }
    say(LIFE, "android_main ends: the data was not opened");
}

/// The app's data as the shell begins with it.
struct Opened {
    /// The folder, or why it is not opened.
    root: Result<Arc<DataRoot>, String>,
    /// What the first start did.
    began: Began,
    waited: Waited,
}

/// The app's own folder, opened, and what the Kotlin app left there kept before a byte of it is written. What cannot be kept is not
/// opened: the window says why, and that nothing done in it is kept. None where the activity went meanwhile.
fn opened(app: &AndroidApp, fonts: &Fonts) -> Option<Opened> {
    let files = app.internal_data_path();
    // Inside the app's own files: checked by the data wall's Android rules.
    let root = match &files {
        Some(files) => DataRoot::open_android(files).map_err(|why| why.to_string()),
        None => Err("Android named no folder of the app's own".to_owned()),
    };
    match &root {
        Ok(root) => say(START, &format!("data folder {}", root.describe())),
        Err(why) => say(START, &format!("data folder refused: {why}")),
    }
    // A library that will not open stops the app before anything of the first start is written.
    let root = root.and_then(|root| match neue_store::start::opens(&root) {
        Err(why) if neue_core::edition::SWITCHED => Err(neue_store::start::not_opened(&why)),
        _ => Ok(root),
    });
    let mut waited = Waited::default();
    let mut began = Began::AsEver;
    let root = match root {
        Ok(root) => kept_first(app, &root, fonts, &mut waited)?.map(|did| {
            began = did;
            Arc::new(root)
        }),
        Err(why) => Err(why),
    };
    if let Err(why) = &root {
        say(START, &format!("the data is not opened: {why}"));
    }
    if let (Some(files), Ok(root)) = (&files, &root) {
        seed_if_asked(files, root);
    }
    if let Ok(root) = &root {
        crashes::opened(root);
        say(CRASH, &crashes::journal_said());
    }
    Some(Opened { root, began, waited })
}

/// The first start's work on a folder taken over, done once in the life of a process and tried again until it is
/// ([`neue_store::start::begin_once`]): an activity made anew finds the data open, or is told again why it is not. The copy can take
/// longer than Android lets an app say nothing, so it is made on a thread of its own, and what the system says meanwhile is heard here
/// and kept in `waited`. One that takes longer than a moment has a page ([`Copying`]). None where the activity went, which is said once
/// the data is kept.
fn kept_first(app: &AndroidApp, root: &DataRoot, fonts: &Fonts, waited: &mut Waited) -> Option<Result<Began, String>> {
    static DONE: Mutex<bool> = Mutex::new(false);
    if !root.taken() {
        return Some(Ok(Began::AsEver));
    }
    let mut gone = false;
    let (tell, ended) = mpsc::channel();
    let (kept, watch) = (root.clone(), Watch::default());
    let mut page =
        Copying { fonts, watch: watch.clone(), since: Instant::now(), target: None, drawn: None, said: None };
    let run = move || {
        // The activity may be gone; the data is kept all the same.
        let _ = tell.send(neue_store::start::begin_once(&kept, VERSION, &DONE, &watch).map_err(|why| why.to_string()));
        platform::wake();
    };
    if let Err(why) = std::thread::Builder::new().name("the first start".into()).spawn(run) {
        return Some(Err(why.to_string()));
    }
    loop {
        let came = ended.try_recv();
        if !matches!(came, Err(mpsc::TryRecvError::Empty)) {
            page.ends(waited);
        }
        match came {
            Ok(began) => {
                say(START, &format!("the first start: {}", began.as_ref().map_or("stopped", |_| "done")));
                if let Some(began) = began.as_ref().ok().filter(|_| !gone) {
                    page.says_over(app, began);
                }
                return (!gone).then_some(began);
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                return (!gone).then(|| Err("the first start ended without a word".to_string()));
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
        page.shows(app, waited);
        listens(app, LOOKS, |event| {
            let PollEvent::Main(main) = event else { return };
            match main {
                MainEvent::InitWindow { .. } => waited.window = true,
                MainEvent::TerminateWindow { .. } => {
                    waited.window = false;
                    page.ends(waited);
                }
                // Answered by the first frame there is.
                MainEvent::RedrawNeeded { .. } => platform::REDRAW.store(true, Ordering::SeqCst),
                MainEvent::GainedFocus => waited.focused = true,
                MainEvent::LostFocus => waited.focused = false,
                MainEvent::Start => waited.in_sight = true,
                MainEvent::Stop => waited.in_sight = false,
                MainEvent::Destroy => gone = true,
                _ => {}
            }
        });
    }
}

/// What a frame's time went on, for the walk's log: said of one that takes longer than a person takes for at once.
struct Spent {
    since: Instant,
    on: Vec<(&'static str, Duration)>,
}

impl Spent {
    /// The longest a frame may take and nothing is said of it.
    const LONG: Duration = Duration::from_millis(100);

    fn begins() -> Self {
        Self { since: Instant::now(), on: Vec::new() }
    }

    /// The time since the last was spent on `what`.
    fn on(&mut self, what: &'static str) {
        let now = Instant::now();
        self.on.push((what, now - self.since));
        self.since = now;
    }

    fn said(&self, frame: u32) {
        let long: Duration = self.on.iter().map(|(_, took)| *took).sum();
        if long > Self::LONG {
            log::say_walk(SURFACE, || {
                let parts: Vec<String> =
                    self.on.iter().map(|(what, took)| format!("{what} {}", took.as_millis())).collect();
                format!("frame {frame} took {} ms: {}", long.as_millis(), parts.join(", "))
            });
        }
    }
}

/// Android told that a frame stands on the surface, where it waits for one. One that was not put there is not said.
fn tells_drawn(app: &AndroidApp) {
    if platform::REDRAW.swap(false, Ordering::SeqCst) {
        asks::ask(app, what::DRAWN, "", "");
    }
}

/// How far the copy was, the window's size and its insets, as its page was drawn.
type Drew = (Far, (i32, i32), (i32, i32, i32, i32));

/// The page over a copy that takes longer than a moment ([`neue_host::waiting`]), in the activity's own window.
struct Copying<'a> {
    fonts: &'a Fonts,
    watch: Watch,
    since: Instant,
    target: Option<Target>,
    drawn: Option<Drew>,
    /// When it was said aloud, to whoever has the screen read to them.
    said: Option<Instant>,
}

impl Copying<'_> {
    /// Said once the copy is over, where its beginning was said and it took a while: the app opens after it, and is told as ever.
    fn says_over(&self, app: &AndroidApp, began: &Began) {
        if reader::on()
            && self.said.is_some_and(|said| said.elapsed() >= waiting::SAID_OVER_AFTER)
            // As the page last had it: the watch says no more that a copy was looked at again once that is done.
            && let Some((far, ..)) = self.drawn
            && let Some(over) = waiting::over(began, far)
        {
            asks::ask(app, what::ANNOUNCE, over, "");
        }
    }

    /// Drawn where there is a window and it says something else than it did. What cannot be drawn is said in the log, and the copy
    /// goes on.
    fn shows(&mut self, app: &AndroidApp, waited: &mut Waited) {
        if !waited.window || self.since.elapsed() < SHOWN_AFTER {
            return;
        }
        if let Err(why) = self.draws(app, waited) {
            say(SURFACE, &format!("the page over the copy was not drawn: {why}"));
            self.ends(waited);
            // Tried again in a while, not at each look.
            self.since = Instant::now();
        }
    }

    fn draws(&mut self, app: &AndroidApp, waited: &mut Waited) -> Result<(), String> {
        if self.target.is_none() {
            let window = app.native_window().ok_or("there is no window")?;
            let target = if let Some(gl) = waited.gl.as_mut() {
                gl.target(window)?
            } else {
                let (gl, target) = Gl::new(window)?;
                waited.gl = Some(gl);
                target
            };
            say(START, "the copy takes a while: its page is shown");
            self.target = Some(target);
            self.drawn = None;
        }
        let (Some(gl), Some(target)) = (waited.gl.as_mut(), self.target.as_mut()) else { return Ok(()) };
        gl.resize(target)?;
        let now = (self.watch.far(), target.size, insets());
        if self.drawn == Some(now) {
            return Ok(());
        }
        let density = app.config().density().map_or(1.0, |dpi| dpi as f32 / 160.0);
        let words = waiting::words(now.0, false);
        waiting::paint(target.skia.canvas(), self.fonts, (target.size, density), now.2, &words);
        gl.present(target)?;
        tells_drawn(app);
        self.drawn = Some(now);
        // Its heading and what may be counted on, once: the page itself is no reader's, and the count would be said at every file.
        if self.said.is_none() && reader::on() {
            asks::ask(app, what::ANNOUNCE, &waiting::aloud(&words), "");
            self.said = Some(Instant::now());
        }
        Ok(())
    }

    /// Its surface let go, before the window goes or the app takes it.
    fn ends(&mut self, waited: &mut Waited) {
        if let (Some(gl), Some(target)) = (waited.gl.as_mut(), self.target.take())
            && let Err(why) = gl.end(target)
        {
            say(SURFACE, &format!("the page over the copy did not end: {why}"));
        }
    }
}

/// The system told of Ai at work.
const TELLS: System = System {
    holds: |words| {
        say(AI, if words.is_some() { "at work" } else { "at rest" });
        ways::AWAKE.hold("ai", words);
    },
    answered: |title, line| {
        say(AI, "answered out of sight");
        remote_keys::told(title, line);
    },
    seen: remote_keys::seen,
    off: || !remote_keys::notices(false),
    newly_off: || remote_keys::notices(true),
    // A Sleep's own thread lets go of its hold as it ends, which it may be long about.
    over: || ways::AWAKE.hold("sleep", None),
};

/// What the app is given to work with, and what it does as it opens (`NeueEffects`).
fn given(host: &mut Host, root: Option<&Arc<DataRoot>>) {
    host.app.memory = Some(Arc::new(crashes::health));
    host.app.unmetered = platform::unmetered;
    host.app.taken_out = crashes::taken_out();
    neue_pages::feel::played_by(crate::asks::feel);
    neue_runs::logs_to(|words| say(AI, words));
    // The banlists and where cards were printed, on threads of their own.
    neue_pages::banlists::fetched_by(&mut host.app, Arc::new(neue_net::text));
    // The field, when somebody asks for it.
    neue_pages::field::fetched_by(&mut host.app, Arc::new(neue_net::text));
    // The printed sets, for the newest one's name on a picture of the deck.
    neue_pages::shot::fetched_by(&mut host.app, Arc::new(neue_net::text));
    // A duel with somebody on the same network, once the person opens or joins a table.
    let (open, dial, talk) = (neue_net::table::open, neue_net::table::dial, neue_net::table::talk);
    neue_pages::pages::duel::net::table_over(&mut host.app, Network { open, dial, talk });
    // Speaking, by the phone's own recogniser and voice, and the sounds the app makes.
    let (phone, system) = voice::phone();
    phone.0.woken_by(platform::wake);
    neue_pages::sound::sound_over(&mut host.app, system.clone(), Arc::new(SystemSpeaker));
    // The camera, the microphone and the encoder a take is made with.
    takes::phone().woken_by(platform::wake);
    neue_pages::present::takes::recorded_with(&mut host.app, Arc::new(takes::device()));
    // The seminars recorded on a desk, to be read here: a phone records none.
    let here = neue_pages::seminars::here::Here::new(&mut host.app, |_| {});
    neue_pages::seminars::opened_by(&mut host.app, Arc::new(here));
    if let Some(root) = root {
        keep_match(host, root);
        // This phone as a remote of the person's desk, once they scan its code in Settings.
        let keys = Box::new(remote_keys::PhoneKeys);
        let follows = Follows { follow: |desk| ways::AWAKE.hold("desk", desk), notice: remote_keys::notice };
        crate::remote::joined(&mut host.app, DataRoot::clone(root), keys, follows);
        offline::worked_by(&mut host.app, Arc::new(|job| fetch::tell(Found::Asked(job))));
        // The place the person syncs with, if one was chosen, and their passwords, shut with the system's own key.
        let secrets = Secrets::new((**root).clone(), Some(Box::new(ways::Keystore)));
        if neue_pages::saved_keys::looked_at(&mut host.app, &secrets) {
            say(START, "the saved keys cannot be read: nothing is written over them");
        }
        if let Some(said) = neue_pages::sync::reached_by(&mut host.app, Arc::new(ways::Device), secrets.clone()) {
            say(START, &said);
        }
        // Nothing goes to the person's site but by their own click.
        neue_pages::site::reached_by(&mut host.app, Arc::new(ways::ToSite((**root).clone())), secrets.clone());
        // The models of two seats that play each other, their conversations kept in the preview's folder.
        neue_runs::seats::sit(&mut host.app, (**root).clone(), secrets.clone(), false);
        // Ai, in the panel and wherever else a page asks it, over the connections that need no program; its keys are shut away
        // as the others are.
        let awake: neue_runs::HoldsAwake = |name, words| ways::AWAKE.hold(name, words);
        let place = neue_runs::Place { ways: Arc::new(ways::Setup), awake: Some(awake), login: None };
        neue_runs::talk::answers(&mut host.app, (**root).clone(), secrets.clone(), &place);
        // The courses studied on the desk: read, copied and pointed at a deck here, and their exams sat; studied there.
        let apart = neue_runs::apart::Apart::new((**root).clone(), secrets.clone(), env!("CARGO_PKG_VERSION"), false);
        let says = |words: &str| crate::log::say(crate::log::ASK, words);
        neue_pages::study::opened_by(
            &mut host.app,
            Arc::new(neue_pages::study::ways::Phone { says, models: Box::new(move |wanted| apart.model(wanted)) }),
        );
        neue_pages::study::goes_with_ai(&mut host.app);
    }
    // Settings' own words of the preview's newer versions, the copies kept, and what this device has not been shown: read
    // once the device's own words for itself are, so a copy says whose it is.
    named(host);
    updates::fetched_by(
        &mut host.app,
        Arc::new(|| neue_net::releases::newest().map_err(|why| neue_net::releases::said(&why))),
    );
    if neue_core::edition::SWITCHED {
        // The app itself installs its own updates; no APK of the preview's is ever published.
        updates::installers_by(
            &mut host.app,
            Arc::new(|url, from, on_piece| {
                neue_net::releases::installer(url, from, on_piece).map_err(|why| neue_net::releases::said(&why))
            }),
        );
    }
    backups::opened(&mut host.app);
    effects::start(&mut host.app);
    start::offer(&mut host.app, false);
    updates::check(&mut host.app, false);
}

/// The system's text size and the device's name, and whether its animations were removed, once Java said them.
fn named(host: &mut Host) {
    if let Some(form) = handed::form() {
        host.set_device(form);
    }
    if handed::take_network() {
        host.network_back();
    }
    if let Some(still) = handed::take_still() {
        host.keep_still(still);
    }
    if let Some((font_scale, name)) = handed::take_device() {
        host.app.device = name;
        if host.app.font_scale.to_bits() != font_scale.to_bits() {
            host.app.font_scale = font_scale;
            host.invalidate();
        }
    }
}

/// The companion's match kept in the preview's folder, by the clock that counts sleep and the wall's, and what it holds
/// said.
fn keep_match(host: &mut Host, root: &Arc<DataRoot>) {
    let matches = Matches::open(root, platform::wake);
    let session = &matches.session;
    let totals = session.totals();
    say(
        COMPANION,
        &format!(
            "the match kept: you {} opponent {} game {}, {} changes, the clock {}{}",
            totals.you,
            totals.opponent,
            totals.game,
            session.history.len(),
            if session.timer.running() { "running" } else { "paused" },
            matches.problem.as_deref().map_or(String::new(), |why| format!("; {why}")),
        ),
    );
    let clocks = Box::new(|| RoundInstant { elapsed: platform::elapsed_realtime(), wall: now() });
    host.keep_matches(matches, clocks, handed::PINNABLE.load(Ordering::SeqCst), platform::zone_ahead);
}

/// The made-up scene put into the preview's own store, when the Java activity left it in the app's files. Never into somebody's
/// library: a folder taken over is no place for made-up cards, whatever lies in it.
fn seed_if_asked(files: &std::path::Path, root: &DataRoot) {
    let folder: PathBuf = files.join(SEED);
    if root.taken() || !folder.is_dir() {
        return;
    }
    match seed::seed(root, &folder, now()) {
        Ok(seeded) => say(
            START,
            &format!(
                "seeded the made-up scene: {} cards, a deck of {}, {} pictures",
                seeded.cards, seeded.deck, seeded.pictures
            ),
        ),
        Err(why) => say(START, &format!("the scene was not seeded: {why}")),
    }
    if let Err(why) = fs::remove_dir_all(&folder) {
        say(START, &format!("the scene's folder stays: {why}"));
    }
}

impl Shell {
    /// What outlives a page is put away with the window.
    fn ends(&mut self) {
        self.work.ends();
        neue_pages::present::holder::closing(&mut self.host.app);
        neue_pages::sound::closing(&mut self.host.app);
    }

    /// What works beside the window ends with it, as a desk's does as it closes: a study stops where it is, and an answer of Ai's keeps
    /// what it has said, with what waited behind it put back in the box. Before the host keeps what is half written there.
    fn shuts(&mut self) {
        neue_pages::study::shut(&mut self.host.app);
        neue_pages::lab::shut(&mut self.host.app);
        neue_pages::ai::hands::shut(&mut self.host.app);
    }

    /// How long the loop may sleep: until a hold or a save is owed, else a while.
    fn next_look(&mut self) -> Duration {
        let wake = self.host.tick();
        handed::MISSES.store(self.host.misses_pictures(), Ordering::SeqCst);
        if self.host.take_redraw() {
            self.owed = true;
        }
        if self.owed && self.target.is_some() {
            return Duration::ZERO;
        }
        wake.map_or(NAP, |at| at.saturating_duration_since(Instant::now()).min(NAP))
    }

    fn event(&mut self, event: PollEvent<'_>) {
        let PollEvent::Main(main) = event else { return };
        match main {
            MainEvent::InitWindow { .. } => self.begin(),
            MainEvent::TerminateWindow { .. } => self.end(),
            MainEvent::WindowResized { .. }
            | MainEvent::ContentRectChanged { .. }
            | MainEvent::ConfigChanged { .. } => {
                self.resize();
            }
            MainEvent::InsetsChanged { .. } => {
                say(SURFACE, &format!("insets now {:?}", insets()));
                self.owed = true;
            }
            MainEvent::RedrawNeeded { .. } => {
                platform::REDRAW.store(true, Ordering::SeqCst);
                self.owed = true;
            }
            MainEvent::InputAvailable => self.input(),
            MainEvent::GainedFocus => {
                self.host.set_focused(true);
                say(LIFE, "focus gained");
            }
            MainEvent::LostFocus => {
                self.host.set_focused(false);
                say(LIFE, "focus lost");
            }
            MainEvent::Start => {
                self.host.app.notes.seen(true);
                neue_pages::present::takes::in_sight(&mut self.host.app);
                self.work.sight(&mut self.host.app, true);
                // Its day's hours begin again as the app is looked at, and the service that used them up begins with them.
                ways::AWAKE.again();
                say(LIFE, "started");
            }
            MainEvent::Resume { .. } => say(LIFE, "resumed"),
            MainEvent::Pause => say(LIFE, "paused"),
            MainEvent::Stop => {
                // Leaving the screen puts the keyboard away, which lets go of the search (`releasesTypingOnFinger`);
                // what it says stays.
                self.let_go_of_keys();
                self.host.app.notes.seen(false);
                // Leaving the app saves the deck (`MainActivity.onStop`, touch swarm rec 5): a tablet is put down and
                // killed in the background, and nothing warns.
                self.save("the activity stopped");
                self.host.out_of_sight();
                self.work.sight(&mut self.host.app, false);
                say(LIFE, &format!("stopped; deck main {}", self.host.app.builder.deck.main.len()));
            }
            MainEvent::Destroy => {
                self.save("the activity is destroyed");
                self.shuts();
                self.host.closing();
                say(LIFE, "destroyed");
                self.gone = true;
            }
            // Among them that memory is low: how low is its level's to say ([`Shell::short_of_memory`]).
            _ => {}
        }
    }

    /// What came before there was a shell to hear it ([`Waited`]).
    fn caught_up(&mut self, waited: &Waited) {
        self.host.app.notes.seen(waited.in_sight);
        if waited.in_sight {
            // An answer told of by a process the system has ended since is seen now.
            self.work.sight(&mut self.host.app, true);
            neue_pages::present::takes::in_sight(&mut self.host.app);
        }
        if waited.focused {
            self.host.set_focused(true);
        }
        if waited.window {
            self.begin();
        }
    }

    /// Whatever field has the keys lets go of them; what it holds stays. The palette's, a dialog's and Ai's own keep the keys, and
    /// are asked about again by a finger on the field ([`Shell::pressed`]).
    fn let_go_of_keys(&mut self) {
        // A key's field is a dialog's or a page's: of the page's the keys are let go of below, as any other's.
        let over = self.typing == Some(Keys::Secret) && self.host.app.dialog_open();
        if over || self.typing.is_some_and(|keys| matches!(keys, Keys::Palette | Keys::Dialog)) {
            self.hushes();
            return;
        }
        if self.host.app.builder.search_focused {
            self.host.app.builder.let_go_of_search();
            self.host.invalidate();
        }
        if self.host.companion.is_none() && self.host.shell.let_go_of_field(&mut self.host.app) {
            self.host.invalidate();
        }
        if let Some(open) = &mut self.host.companion
            && open.field.is_some()
        {
            open.let_go();
            self.host.invalidate();
        }
    }

    /// A changed deck saved now, as Auto save would a moment later.
    fn save(&mut self, why: &str) {
        if self.host.app.builder.dirty {
            self.host.save();
        }
        self.saved(why);
    }

    /// Whether the deck went from changed to saved; said when it did.
    fn saved(&mut self, why: &str) {
        let dirty = self.host.app.builder.dirty;
        if self.dirty && !dirty {
            let s = &self.host.app.builder;
            say(
                SAVE,
                &format!(
                    "deck saved ({why}) as {}: main {} extra {} side {}",
                    s.deck_id.as_deref().unwrap_or("?"),
                    s.deck.main.len(),
                    s.deck.extra.len(),
                    s.deck.side.len()
                ),
            );
        }
        self.dirty = dirty;
    }

    /// A window: GL made once, a surface on it, and a frame owed.
    fn begin(&mut self) {
        let Some(window) = self.app.native_window() else {
            say(SURFACE, "no native window to draw on");
            return;
        };
        let made = match self.gl.as_mut() {
            Some(gl) => gl.target(window).map(|target| (None, target)),
            None => Gl::new(window).map(|(gl, target)| (Some(gl), target)),
        };
        match made {
            Ok((gl, target)) => {
                if let Some(gl) = gl {
                    say(SURFACE, &format!("GL made: {}", gl.said));
                    self.gl = Some(gl);
                }
                self.host.set_hidden(false);
                self.surfaces += 1;
                self.frames = 0;
                self.pictured = false;
                say(
                    SURFACE,
                    &format!(
                        "surface {} made: {}x{}; GL and Skia contexts {}",
                        self.surfaces,
                        target.size.0,
                        target.size.1,
                        if self.surfaces == 1 { "new" } else { "kept from before" }
                    ),
                );
                self.target = Some(target);
                self.host.invalidate();
                self.owed = true;
            }
            Err(why) => say(SURFACE, &format!("surface failed: {why}")),
        }
    }

    /// The window going: its surface let go, the contexts kept.
    fn end(&mut self) {
        let (Some(gl), Some(target)) = (self.gl.as_mut(), self.target.take()) else { return };
        if let Err(why) = gl.end(target) {
            say(SURFACE, &why);
        }
        say(SURFACE, &format!("surface {} let go after {} frames", self.surfaces, self.frames));
        self.host.set_hidden(true);
    }

    fn resize(&mut self) {
        if let (Some(gl), Some(target)) = (self.gl.as_mut(), self.target.as_mut()) {
            match gl.resize(target) {
                Ok(true) => say(SURFACE, &format!("resized to {}x{}", target.size.0, target.size.1)),
                Ok(false) => {}
                Err(why) => say(SURFACE, &format!("resize failed: {why}")),
            }
        }
        self.host.invalidate();
        self.owed = true;
    }

    /// The host told the page's room now: the window less the system bars, and the form that room is.
    fn measure(&mut self) -> Option<(i32, i32)> {
        let size = self.target.as_ref()?.size;
        self.density = self.app.config().density().map_or(1.0, |dpi| dpi as f32 / 160.0);
        // `hasHardwareKeyboard`: one with letters, and not folded away.
        let (kind, folded) = (self.app.config().keyboard(), self.app.config().keys_hidden());
        let keyboard = kind == Keyboard::Qwerty && folded == KeysHidden::No;
        if std::mem::replace(&mut self.host.app.keyboard, keyboard) != keyboard {
            self.host.invalidate();
        }
        let (left, top, right, bottom) = insets();
        let (width, height) = ((size.0 - left - right).max(1), (size.1 - top - bottom).max(1));
        // `FormFactor` from the window as Kotlin reads it, in dp: a touch screen.
        let form = Form::of(size.0 as f32 / self.density, size.1 as f32 / self.density, true);
        if form != self.host.app.builder.form {
            self.host.app.builder.form = form;
            self.host.invalidate();
        }
        self.host.set_window(width as u32, height as u32, self.density);
        // The soft keyboard over the page, less the bar the page already keeps clear of (`imePadding`).
        self.host.set_ime((platform::INSETS[4].load(Ordering::SeqCst) - bottom).max(0));
        Some((left, top))
    }

    fn input(&mut self) {
        let mut said = typing::take_said();
        let app = self.app.clone();
        let Ok(mut events) = app.input_events_iter() else {
            for said in &said {
                self.wrote(said);
            }
            return;
        };
        // The keys of the moment come first, and then its fingers. What the input method said was taken before both, so that every
        // finger it was said after is among them.
        let mut waiting = Waiting::default();
        loop {
            let read = events.next(|event| {
                match event {
                    InputEvent::KeyEvent(key) => {
                        let heard = self.heard(key);
                        waiting.waits(key.event_time(), heard);
                        return InputStatus::Handled;
                    }
                    InputEvent::MotionEvent(motion) => {
                        let time = motion.event_time();
                        while let Some(said) = said.pop_front_if(|said| said.after < time / 1_000_000) {
                            self.wrote(&said);
                        }
                        self.keys_before(&mut waiting, Some(time));
                    }
                    _ => {
                        // The soft keyboard's own key comes after what was written with it.
                        said.extend(typing::take_said());
                        said.drain(..).for_each(|said| self.wrote(&said));
                        self.keys_before(&mut waiting, None);
                    }
                }
                self.hears(event)
            });
            if !read {
                break;
            }
        }
        for said in &said {
            self.wrote(said);
        }
        self.keys_before(&mut waiting, None);
    }

    /// One event in its turn, but a key ([`Shell::key`]).
    fn hears(&mut self, event: &InputEvent<'_>) -> InputStatus {
        match event {
            InputEvent::MotionEvent(motion) => self.motion(motion),
            InputEvent::TextAction(TextInputAction::Go) if self.typing == Some(Keys::Palette) => {
                say(IME, "the keyboard's Go: the palette's row the keys are on");
                self.host.dispatch(Input::Key("enter", false, false, false));
                InputStatus::Handled
            }
            // A page's own field is ended as Enter ends it at a desk: the deck expected is added, and its share asked for.
            InputEvent::TextAction(action) if matches!(self.typing, Some(Keys::Page { .. } | Keys::Secret)) => {
                say(IME, &format!("the keyboard's own key: {action:?}; the page's field is done"));
                let done = self.measure().map(|_| self.host.dispatch(Input::Key("enter", false, false, false)));
                // A field Enter does nothing in, as the one that finds a deck, lets go (`ImeAction.Search`).
                if !done.is_some_and(|outcome| outcome.handled) {
                    self.let_go_of_keys();
                }
                InputStatus::Handled
            }
            InputEvent::TextAction(action) => {
                say(IME, &format!("the keyboard's own key: {action:?}; the field lets go"));
                self.let_go_of_keys();
                InputStatus::Handled
            }
            _ => InputStatus::Unhandled,
        }
    }

    /// The keys of `waiting` that came before `time`, or all that are left, each done.
    fn keys_before(&mut self, waiting: &mut Waiting<Heard>, time: Option<i64>) {
        while let Some(key) = waiting.before(time) {
            self.key(&key);
        }
    }

    /// A motion event: a finger (or a pen) through `DeskTouch`, a mouse through the desk's own hands.
    fn motion(&mut self, motion: &MotionEvent<'_>) -> InputStatus {
        let Some((left, top)) = self.measure() else { return InputStatus::Unhandled };
        let time = motion.event_time() / 1_000_000;
        let action = motion.action();
        let index = motion.pointer_index();
        let mouse = motion.pointers().next().is_some_and(|p| p.tool_type() == ToolType::Mouse);
        if mouse {
            return self.mouse(motion, (left, top));
        }
        // An accent waits for a letter of the field it was typed in.
        if action == MotionAction::Down {
            self.accent = None;
        }
        let mut fingers = Vec::new();
        for pointer in motion.pointers() {
            let at = (pointer.x() - left as f32, pointer.y() - top as f32);
            let phase = match action {
                MotionAction::Down | MotionAction::PointerDown if pointer.pointer_index() == index => FingerPhase::Down,
                MotionAction::Up | MotionAction::PointerUp if pointer.pointer_index() == index => FingerPhase::Up,
                MotionAction::Move => FingerPhase::Moved,
                MotionAction::Cancel => FingerPhase::Cancelled,
                _ => continue,
            };
            fingers.push(Finger { id: pointer.pointer_id(), phase, x: at.0, y: at.1, time });
        }
        for finger in fingers {
            let before = self.host.app.builder.deck.total_cards();
            let outcome = self.host.dispatch(Input::Finger(finger));
            if finger.phase != FingerPhase::Moved {
                let s = &self.host.app.builder;
                say(
                    TOUCH,
                    &format!(
                        "finger {} {:?} at {:.0},{:.0} (screen {:.0},{:.0}) t {}: {}; deck {} -> {}; carrying {}; viewing {}",
                        finger.id,
                        finger.phase,
                        finger.x,
                        finger.y,
                        finger.x + left as f32,
                        finger.y + top as f32,
                        finger.time % 100_000,
                        if outcome.handled { "handled" } else { "nothing" },
                        before,
                        s.deck.total_cards(),
                        s.carry.is_some(),
                        self.host.app.desk.viewing.map_or("nothing".into(), |c| c.0.to_string()),
                    ),
                );
            }
            if finger.phase == FingerPhase::Cancelled {
                break;
            }
        }
        self.pressed();
        InputStatus::Handled
    }

    /// What a finger, a mouse or a screen reader pressed on the companion or the window, said; a field pressed asks for the keyboard again.
    fn pressed(&mut self) {
        if let Some(name) = self.host.shell.take_chosen() {
            say_walk(TOUCH, || format!("pressed {name}"));
            let over = matches!(self.typing, Some(Keys::Palette | Keys::Dialog | Keys::Secret));
            // Not up, or never said to be: the first one of all is put away by Back before it has come, and nothing is said of it.
            if self.keyboard != 1 && (over || self.typing.is_some() && self.host.pressed_its_field(&name)) {
                self.typing = None;
            }
        }
        if let Some(name) = self.host.take_pressed() {
            say_walk(COMPANION, || format!("pressed {name}: {}", self.companion_said()));
        }
    }

    /// A mouse on a tablet keeps the desk's idioms (`NEUE.md` §1b): hover, the left and right buttons, as on the desk.
    fn mouse(&mut self, motion: &MotionEvent<'_>, (left, top): (i32, i32)) -> InputStatus {
        let Some(pointer) = motion.pointers().next() else { return InputStatus::Unhandled };
        let (x, y) = (pointer.x() - left as f32, pointer.y() - top as f32);
        let buttons = motion.button_state();
        let (ctrl, shift, alt) = keys::modifiers(motion.meta_state().0);
        self.host.dispatch(Input::Holding(desk::Holding { ctrl, shift, alt }));
        let input = match motion.action() {
            MotionAction::HoverMove | MotionAction::Move => Input::Moved(x, y),
            MotionAction::HoverExit => Input::Left,
            MotionAction::Down | MotionAction::ButtonPress => {
                let Some(button) = self.buttons.pressed(buttons.secondary()) else { return InputStatus::Handled };
                self.host.dispatch(Input::Moved(x, y));
                Input::Pressed(x, y, button, shift)
            }
            MotionAction::Up | MotionAction::ButtonRelease => {
                let Some(button) = self.buttons.released() else { return InputStatus::Handled };
                Input::Released(x, y, button)
            }
            MotionAction::Cancel => {
                // The button is let go of without a click: kept, it would swallow the next one whole.
                self.buttons.released();
                let app = &mut self.host.app;
                app.desk.cut_off(&mut app.builder);
                self.host.invalidate();
                Input::Left
            }
            MotionAction::Scroll => {
                let up = pointer.axis_value(Axis::Vscroll);
                let Some(wheel) = buttons::wheel(up, shift) else { return InputStatus::Unhandled };
                self.host.dispatch(Input::Moved(x, y));
                Input::Wheel(wheel)
            }
            _ => return InputStatus::Unhandled,
        };
        let outcome = self.host.dispatch(input);
        if self.pointer.is_none() {
            self.follow_pointer();
        }
        if !matches!(input, Input::Moved(..)) {
            say(TOUCH, &format!("mouse {input:?}: {outcome:?}"));
        }
        self.pressed();
        InputStatus::Handled
    }

    /// A key of a hardware keyboard, as the desk's window hears one: first the desk's shortcut table and the keys a field has, and
    /// what it types where it was none of those. Java hands them all over (`NeueActivity.createSurfaceView`), and each is heard in its
    /// turn among the fingers: one that follows a tap at once finds the field the tap chose. Back is none of them: Java tells of it
    /// (`backPressed`).
    fn key(&mut self, key: &Heard) {
        let Heard { name, down, again, meta, types } = *key;
        if !down {
            if let Some(name) = name {
                self.host.dispatch(Input::LetGo(Some(name)));
            }
            return;
        }
        if self.measure().is_none() {
            return;
        }
        let (ctrl, shift, alt) = keys::modifiers(meta);
        let types = types.filter(|_| !ctrl);
        if self.host.companion.as_ref().is_some_and(|open| open.field.is_some()) && !ctrl && name != Some("escape") {
            self.companion_key(name, types);
            return;
        }
        // Never what a key or a password is, which each of its letters would tell.
        let hides = self.host.companion.is_none() && self.host.shell.hides(&mut self.host.app);
        let written = keys::writes(meta) && types.is_some() && self.keys().is_some();
        let outcome = name.filter(|_| !written).map(|name| {
            let input = if again { Input::Again(name, ctrl, shift, alt) } else { Input::Key(name, ctrl, shift, alt) };
            self.host.dispatch(input)
        });
        say_walk(KEY, || match name.filter(|_| !hides) {
            Some(name) => format!("{name} ctrl {ctrl} shift {shift} alt {alt}: {outcome:?}"),
            None if hides => "one of a key or a password".to_owned(),
            None => "one with no name".to_owned(),
        });
        if outcome.is_none_or(|outcome| !outcome.handled)
            && let Some(letter) = types
            && self.keys().is_some()
        {
            self.host.dispatch(Input::Typed(letter.encode_utf8(&mut [0; 4])));
        }
    }

    /// `key` as it is kept until its turn.
    fn heard(&mut self, key: &KeyEvent<'_>) -> Heard {
        let down = key.action() == KeyAction::Down;
        Heard {
            name: keys::name(u32::from(key.key_code()) as i32),
            down,
            again: key.repeat_count() > 0,
            meta: key.meta_state().0,
            types: if down { self.types(key) } else { None },
        }
    }

    /// What `key` types on the keyboard it is on, with the accent before it; none for a key that types nothing.
    fn types(&mut self, key: &KeyEvent<'_>) -> Option<char> {
        let map = self.app.device_key_character_map(key.device_id()).ok()?;
        match map.get(key.key_code(), key.meta_state()) {
            Ok(KeyMapChar::Unicode(letter)) => {
                let accent = self.accent.take();
                let made = accent.and_then(|accent| map.get_dead_char(accent, letter).ok().flatten());
                Some(made.unwrap_or(letter)).filter(|letter| !letter.is_control())
            }
            // With Alt or Control it is a shortcut's key, and waits for no letter.
            Ok(KeyMapChar::CombiningAccent(accent)) => {
                let (ctrl, _, alt) = keys::modifiers(key.meta_state().0);
                self.accent = (!ctrl && (!alt || keys::writes(key.meta_state().0))).then_some(accent);
                None
            }
            _ => None,
        }
    }

    /// The companion's field takes its words whole, as the input method says them.
    fn companion_key(&mut self, name: Option<&str>, types: Option<char>) {
        let Some((keys, text, caret)) = self.keys() else { return };
        let held = (text.to_string(), caret);
        // Enter is a new line in the notes, and ends any other field, as the soft keyboard's own does.
        let types = match name {
            Some("enter") if keys == Keys::Companion(Field::Notes) => Some('\n'),
            Some("enter") => return self.let_go_of_keys(),
            _ => types,
        };
        if let Some((text, (_, caret))) = text::after_key(&held, name, types) {
            self.host.companion_typed(&text, caret, None);
        }
    }

    /// Back: the companion's while it is open, for it covers the window, else the window's own chain
    /// (`NeueHolders.back`). The Java activity hands Back over only while something is to close.
    fn back(&mut self) {
        say(BACK, self.host.back().unwrap_or("nothing to close: the system's own back"));
    }

    /// The field with the keys, and what it holds.
    fn stands(&mut self) -> Option<(Named, text::Held)> {
        let (keys, held) = self.keys().map(|(keys, text, chosen)| (keys, (text.to_string(), chosen)))?;
        let name = if self.host.companion.is_some() { None } else { self.host.field_name() };
        // One drawn out of sight has no name on the page, and is the one it was: told anew, its keyboard would begin anew too.
        let was = || self.tellings.field().filter(|field| field.0 == keys).and_then(|field| field.1.clone());
        let name = name.or_else(was);
        Some(((keys, name), held))
    }

    /// What the input method said, written in the field it is of. The log has what became of it, and how long it is; of a key's or a
    /// password's field, or of a word that may be one's, nothing.
    fn wrote(&mut self, said: &Said) {
        let Some((field, stands)) = self.measure().and_then(|_| self.stands()) else {
            self.tellings.passes(said);
            return;
        };
        let open = |of: &Named| of.0 != Keys::Secret;
        let tells = open(&field) && self.tellings.field_of(said.telling).is_some_and(open);
        let became = self.tellings.hears(said, &field, &stands);
        if tells {
            let (letters, caret) = (said.held.0.chars().count(), said.held.0[..said.held.1.1].chars().count());
            let making = said.composing.map_or(0, |(from, to)| said.held.0[from..to].chars().count());
            let became = match &became {
                Became::Heard => "as it holds what it was told".to_string(),
                Became::Nothing => "nothing new".to_string(),
                Became::Written((text, _), _) => format!("written, now {} letters", text.chars().count()),
                Became::Gone => "of a field before".to_string(),
            };
            say(
                IME,
                &format!("said after {}: {letters} letters, caret {caret}, making {making}: {became}", said.telling),
            );
        }
        let Became::Written((text, (from, at)), composing) = became else { return };
        if self.host.companion.is_some() {
            if !self.host.companion_typed(&text, at, composing) {
                say(IME, "the field keeps what it held");
            }
            return;
        }
        self.host.written(&text, Caret { at, from });
        if self.host.app.builder.search_focused && self.host.app.builder.composing != composing {
            self.host.app.builder.composing = composing;
            self.host.invalidate();
        }
    }

    /// The soft keyboard put away.
    fn hushes(&self) {
        if let Err(why) = platform::ask(&self.app, what::HUSHED, "", "") {
            say(IME, &format!("the keyboard is not put away: {why}"));
        }
    }

    /// The field with the keys, its text and what is chosen of it, in bytes: from the caret to itself where nothing is.
    fn keys(&mut self) -> Option<(Keys, &str, (usize, usize))> {
        let caret = self.host.caret();
        if let Some(open) = &self.host.companion {
            return open.field.map(|field| (Keys::Companion(field), open.text(), (open.caret, open.caret)));
        }
        let hides = self.host.shell.hides(&mut self.host.app);
        let app = &self.host.app;
        let text = self.host.shell.field_in_sight(app)?;
        let keys = match () {
            () if hides => Keys::Secret,
            () if app.palette.is_some() => Keys::Palette,
            () if app.dialog_open() => Keys::Dialog,
            () if !app.builder.search_focused => Keys::Page { lines: self.host.shell.many_lines() },
            () => Keys::Search,
        };
        let caret = caret.map_or((text.len(), text.len()), |c| (c.at.min(c.from), c.at.max(c.from)));
        Some((keys, text, caret))
    }

    /// The soft keyboard asked for as a field takes the keys, and put away as it lets go; and the input method told what
    /// the field holds where that is not what it said itself: a pad's key, a tap in the text, or words the field refused.
    fn follow_keys(&mut self) {
        let Some((field, held)) = self.stands() else {
            if self.typing.take().is_some() {
                self.hushes();
                say(IME, "keyboard put away: the field let go");
            }
            return;
        };
        let keys = field.0;
        let fresh = self.typing != Some(keys);
        if !fresh && !self.tellings.owes(&field, &held) {
            return;
        }
        let telling = self.tellings.tells(&field, &held);
        TOLD.store(telling, Ordering::SeqCst);
        let (text, (from, to)) = &held;
        let unit = |byte: usize| text::units(&text[..byte.min(text.len())]);
        let mut of = format!("{telling} {} {}", unit(*from), unit(*to));
        if fresh {
            // The field's editor and its text, then the keyboard asked for outright: winit's way asks only implicitly,
            // which Android may decline (the trial).
            let (kind, action, mut options) = keys.editor();
            // The keyboard reads its own key's work from the options alone (`EditorInfo.imeOptions`): the action by itself is
            // for a key with words of the app's. Without it the key is a new line, which a field of one line drops (B322).
            options.set_action(action);
            of.push_str(&format!(" {} {} {}", kind.bits(), i32::from(action), options.bits()));
            self.typing = Some(keys);
        }
        if let Err(why) = platform::ask(&self.app, what::TELLS, text, &of) {
            say(IME, &format!("the input method is not told: {why}"));
        }
        if keys != Keys::Secret {
            let letters = |to: usize| text[..to.min(text.len())].chars().count();
            say(IME, &format!("told {telling}: {} letters, caret {}", letters(text.len()), letters(*to)));
        }
        if fresh {
            say(IME, &format!("keyboard asked for: {keys:?} has the keys"));
        }
    }

    /// The pointer a mouse has over the page (`CursorImages`): the app's triangle, a paw over Chessy, none while a presentation is
    /// shown and nobody moves it, or the system's arrow under a mark of the page's own and wherever a picture is refused.
    fn follow_pointer(&mut self) {
        let (look, high) = self.host.app.look();
        let paw = self.host.shell.paw(&self.host.app);
        // Whole hundredths: the same screen is the same pointer.
        let worn = (self.host.pointer(), look, high, (self.density * 100.0) as i32, paw);
        if self.pointer.replace(worn) == Some(worn) {
            return;
        }
        let kit = Kit::new(self.fonts.clone(), *tokens().colors(look, high), self.density);
        let image = match (worn.0, paw) {
            (Pointer::Triangle, Some(pressed)) => cursor::paw_image(&kit, pressed),
            (Pointer::Triangle, None) => cursor::triangle_image(&kit),
            _ => None,
        };
        match image {
            Some((pixels, side, _, (tip, _))) => {
                if let Err(why) = platform::give(&self.app, what::POINTER, (&format!("{side} {tip}"), ""), &pixels) {
                    say(SCREEN, &format!("the pointer: {why}"));
                }
            }
            None => asks::ask(&self.app, what::POINTER, if worn.0 == Pointer::Hidden { "none" } else { "arrow" }, ""),
        }
    }

    /// What the launcher, another app and the sensors handed over, and what the companion asked of the window; then the
    /// screen's way, its bars and the sensors, each asked for when it changed.
    fn follow_companion(&mut self) {
        named(&mut self.host);
        if handed::take_companion() {
            self.host.open_companion();
            say_walk(COMPANION, || format!("opened by its shortcut: {}", self.companion_said()));
        }
        if let Some(held) = handed::take_lean() {
            self.host.leaned(held.pose);
            self.host.tipped(held.tilt.filter(|_| self.tilting == LIGHT));
        }
        for asked in self.host.take_asked() {
            match asked {
                Ask::Pin => asks::ask(&self.app, what::PIN, "", ""),
                Ask::Pool => {
                    if let Some(root) = &self.root {
                        fetch::start_pool(Arc::clone(root), true);
                    }
                }
                // The host reads the library itself.
                Ask::Decks => {}
            }
        }
        let tilts = if self.host.companion.as_ref().is_some_and(Companion::wants_tilt) {
            "on"
        } else if self.host.lit_by_tilt() {
            LIGHT
        } else {
            "off"
        };
        if tilts != self.tilting {
            self.tilting = tilts;
            self.host.leaned(LeanPose::REST);
            self.host.tipped(None);
            asks::ask(&self.app, what::TILT, tilts, "");
        }
        // What a listening or a reading asked of Java from its own thread, which only this one may ask.
        for asked in voice::phone().0.0.take() {
            asks::ask(&self.app, asked.what, &asked.first, &asked.second);
        }
        for (first, second) in takes::phone().take() {
            asks::ask(&self.app, what::TAKES, &first, &second);
        }
        // Nothing is asked of the screen before the form is known.
        if self.target.is_some() && self.host.window().is_some() {
            let (look, _) = self.host.app.look();
            let look = self.host.companion.as_ref().map_or(look, |open| open.look(look));
            let screen = Screen {
                way: self.turns.way(self.host.turn_asked(), self.host.orientation()),
                paper: look == Look::Light,
                calm: self.host.is_calm(),
                on: self.host.keeps_screen_on(),
            };
            if self.screen != Some(screen) {
                self.screen = Some(screen);
                say(SCREEN, &format!("asked for: {}", screen.words()));
                asks::ask(&self.app, what::SCREEN, &screen.words(), "");
            }
        }
        if self.pointer.is_some() {
            self.follow_pointer();
        }
    }

    /// The companion as it stands, for the log: its page and what is open on it, the clock, both totals, and how a face
    /// leans.
    fn companion_said(&self) -> String {
        let Some(open) = &self.host.companion else { return "companion closed".to_string() };
        let Some(session) = &open.session else { return "companion opening".to_string() };
        let totals = session.totals();
        let dialog = match open.panel {
            Some(panel) => format!("{panel:?}"),
            None if open.choosing => "Deck".to_string(),
            None if open.clearing => "Clear".to_string(),
            None => "none".to_string(),
        };
        let cards = match open.reading {
            Some(id) => format!(
                "; reading {} {}{}",
                id.0,
                if open.words { "words" } else { "face" },
                if open.unavailable { " unavailable" } else { "" }
            ),
            // Counted only where they are on show: a whole pool is thirteen thousand cards, and this is said every frame.
            None if open.page == Page::Cards => open
                .shown(&self.host.app.builder)
                .0
                .map_or(String::new(), |cards| format!("; {} cards for {:?}", cards.len(), open.needle())),
            None => String::new(),
        };
        format!(
            "companion {} clock {} {} you {} opponent {} game {} changes {}; dialog {dialog}{cards}; leaning {:.2},{:.2}",
            open.page.name(),
            round_time(session.timer.seconds_at(open.now)),
            if session.timer.running() { "running" } else { "paused" },
            totals.you,
            totals.opponent,
            totals.game,
            session.history.len(),
            open.pose.rotation_x,
            open.pose.rotation_y,
        )
    }

    /// After each batch of events: the soft keyboard asked for or put away with the search's keys, what Java said of
    /// the keyboard, Back's say for Java, pictures read, and a frame when one is owed.
    fn after_events(&mut self) {
        if typing::has_said() {
            self.input();
        }
        let keyboard = platform::KEYBOARD.load(Ordering::SeqCst);
        if keyboard != self.keyboard {
            say(IME, &format!("the soft keyboard is {}", if keyboard == 1 { "shown" } else { "hidden" }));
            // The keyboard put away lets go of the field (`releasesTypingOnFinger`), unless a card opened large put it away.
            if self.keyboard == 1 && keyboard == 0 && self.host.app.desk.viewing.is_none() {
                self.let_go_of_keys();
            }
            self.keyboard = keyboard;
        }
        for _ in 0..platform::BACK_PRESSED.swap(0, Ordering::SeqCst) {
            self.back();
        }
        self.short_of_memory();
        self.follow_companion();
        self.work.follow(&mut self.host.app);
        self.follow_keys();
        self.follow_reader();
        self.provoked();
        if self.asks.after_events(&self.app, &mut self.host) {
            self.owed = true;
        }
        self.found();
        self.follow_back();
        self.saved("auto save");
        if self.host.take_redraw() {
            self.owed = true;
        }
        // The first page ahead of its frame, which takes a second or more on a slow phone: a reader takes its place on what it finds as the
        // window shows, and loses it where the page comes after.
        if self.reader.waits() {
            self.tell_page();
        }
        if self.owed && self.target.is_some() {
            self.draw();
        }
        crashes::at(self.host.shell.page().title());
        // Told once it is on the screen, so what is heard is what stands there.
        self.tell_page();
    }

    /// The page told to what reads the screen, if it was not yet.
    fn tell_page(&mut self) {
        if let Some((left, top)) = self.measure()
            && let Some(page) = self.host.telling()
            && let Err(why) = self.reader.tell(&self.app, neue_host::reader::standing(page, (left, top)))
        {
            say(LIFE, &format!("the page cannot be read aloud: {why}"));
        }
    }

    /// Whether Back has something to close, told to Java as it changes, which asks Android for it only while it has.
    fn follow_back(&mut self) {
        let takes = self.host.may_go_back();
        platform::WANTS_BACK.store(takes, Ordering::SeqCst);
        if takes != self.takes_back {
            self.takes_back = takes;
            asks::ask(&self.app, what::BACK, if takes { "on" } else { "off" }, "");
        }
    }

    /// Android wants memory back: what is kept only to be quicker is let go of.
    fn short_of_memory(&mut self) {
        let Some(short) = handed::take_short() else { return };
        let resident = || neue_host::health::Memory::read_proc().resident.unwrap_or_default();
        let before = resident();
        self.host.short_of_memory(short == crate::short::Short::Some);
        // The context is current while there is a surface; without one it holds nothing by now ([`Gl::end`]).
        if let (Some(gl), Some(_)) = (self.gl.as_mut(), self.target.as_ref()) {
            gl.skia.free_gpu_resources();
        }
        say(LIFE, &format!("memory is low: {short:?} let go of, {before} MB, now {} MB", resident()));
    }

    /// `TalkBack` come or gone, and what it asked done.
    fn follow_reader(&mut self) {
        // Before it is known whether it is still there: one that looked once and left is told of too.
        if let Some(things) = self.reader.first_asked() {
            say(LIFE, &format!("a screen reader asked for the page and was handed {things} things"));
        }
        if let Some(listens) = self.reader.follow() {
            say(LIFE, if listens { "a screen reader listens" } else { "no screen reader listens" });
            self.host.tells(listens);
            // Not after a frame, which a slow phone draws for a second: a reader has looked by then.
            self.tell_page();
        }
        if self.host.app.listened != reader::speaks() {
            self.host.app.listened = reader::speaks();
            say(LIFE, if reader::speaks() { "a person listens to it" } else { "nobody listens to it" });
            self.host.invalidate();
        }
        for asked in reader::asked() {
            let outcome = self.host.asked_by_reader(&asked);
            say(TOUCH, &format!("a screen reader's {:?}: {outcome:?}", asked.action));
            // A field pressed so wants its keyboard as under a finger, though nothing on the page changes by it (B1447).
            self.pressed();
            self.follow_keys();
        }
    }

    /// What the network's threads found: pictures for the page, and the pool brought up to date, read again.
    fn found(&mut self) {
        for found in fetch::take() {
            match found {
                Found::Picture(passcode, image) => self.host.picture(passcode, image),
                Found::Missed(passcode) => self.host.picture_missed(passcode),
                Found::Step(step) => self.host.pool_step(&step),
                Found::Checked(check) => self.host.pool_checked(check),
                Found::Asked(job) => {
                    if let Some(root) = &self.root {
                        match job {
                            Job::Check => fetch::check_pool(Arc::clone(root)),
                            Job::Update => fetch::start_pool(Arc::clone(root), true),
                        }
                    }
                }
                Found::Pool(ended, fresh) => {
                    say(NET, &format!("the card pool: {}", ended.said));
                    self.host.pool_ended(&ended, fresh);
                }
            }
        }
    }

    /// What a debug build's walk provoked (`Rust.provoke`): a crash, an export, a share or a request.
    fn provoked(&mut self) {
        let Some(provoked) = Provoked::of(crashes::PROVOKED.swap(0, Ordering::SeqCst)) else { return };
        say(CRASH, &format!("the walk provoked {provoked:?}"));
        match provoked {
            Provoked::Panic => panic!("a made-up panic the walk asked for (neue.crash=rust)"),
            Provoked::PanicUnsaved => {
                let builder = &mut self.host.app.builder;
                builder.prefs.auto_save = false;
                builder.name = "Lantern Parade".into();
                builder.dirty = true;
                // As any input leaves it, and then one that breaks with the deck half changed.
                self.host.tick();
                self.host.app.builder.deck.main.clear();
                panic!("a made-up panic the walk asked for (neue.crash=unsaved)")
            }
            Provoked::Abort => std::process::abort(),
            Provoked::Export => asks::export(&mut self.host),
            Provoked::ShareText => asks::share(&self.app, &self.host, false),
            Provoked::ShareFile => asks::share(&self.app, &self.host, true),
            Provoked::NetCheck => fetch::check(),
        }
    }

    /// One frame: the paper over the whole window, the page inside the system bars, then put on the screen.
    fn draw(&mut self) {
        self.owed = false;
        let mut spent = Spent::begins();
        let Some((left, top)) = self.measure() else { return };
        if self.host.lay_out().is_none() {
            return;
        }
        spent.on("laid out");
        self.say_layout(left, top);
        self.say_note();
        let Some(paper) = self.host.laid().map(|laid| laid.kit.colors.paper) else { return };
        let (Some(gl), Some(target)) = (self.gl.as_mut(), self.target.as_mut()) else { return };
        spent.on("told the log");
        let canvas = target.skia.canvas();
        neue_kit::grounds::page(canvas, paper, None);
        canvas.save();
        canvas.translate((left as f32, top as f32));
        self.host.paint(canvas);
        target.skia.canvas().restore();
        spent.on("painted");
        // Where Skia makes the programs of whatever is drawn for the first time, and hands the pictures over.
        gl.skia.flush_and_submit();
        spent.on("handed over");
        self.frames += 1;
        crashes::drew();
        // Read back twice a surface: the paper of its first frame, and the first card's picture in the first frame
        // that has it, since pictures come from the preview's folder or the network after the page is up. For the walk alone: whoever reads
        // waits until all of the frame is drawn, which took an emulator up to 0.86 seconds, and a person would wait for nothing.
        let reads = log::is_watched();
        let mut read = if reads && self.frames == 1 {
            format!("; {}", self.read_paper(paper, (left, top)))
        } else {
            String::new()
        };
        let first = self.host.app.builder.deck.main.first().copied();
        let builder = self.host.companion.is_none();
        if reads && builder && !self.pictured && first.is_some_and(|card| self.host.app.faces.has(card.0)) {
            self.pictured = true;
            read.push_str(&format!("; {}", self.read_picture((left, top))));
        }
        spent.on("read back");
        let (Some(gl), Some(target)) = (self.gl.as_mut(), self.target.as_ref()) else { return };
        match gl.present(target) {
            Ok(()) => tells_drawn(&self.app),
            Err(why) => say(FRAME, &why),
        }
        spent.on("shown");
        spent.said(self.frames);
        // The walk's alone: it says what is searched for, and counting the results is work for every frame.
        if !reads {
            return;
        }
        let s = &self.host.app.builder;
        let (shown, matched) = s.results();
        say(
            FRAME,
            &format!(
                "surface {} frame {} drawn: {}x{} {} density {:.3} insets {:?}; deck main {} extra {} side {}; pool {} of {} query {:?}{}; selection {:?}; viewing {}; dock {}; menu {}; named {:?}; {}{read}",
                self.surfaces,
                self.frames,
                target.size.0,
                target.size.1,
                s.form.name(),
                self.density,
                insets(),
                s.deck.main.len(),
                s.deck.extra.len(),
                s.deck.side.len(),
                shown.len(),
                matched,
                s.query,
                if s.search_focused { " (typing)" } else { "" },
                s.selection,
                self.host.app.desk.viewing.map_or("nothing".into(), |c| c.0.to_string()),
                self.host.app.builder.frame().and_then(|f| f.dock).map_or("none".into(), |d| d.stop.name().to_owned()),
                self.host.app.menu.as_ref().map_or("none", |menu| menu.name.as_str()),
                s.name,
                self.companion_said(),
            ),
        );
    }

    /// The app's passing note said when it is another: it is gone again before a walk can read it off the screen.
    fn say_note(&mut self) {
        let says = self.host.app.notes.said().map_or("", |note| note.words());
        if says != self.noted {
            self.noted = says.to_owned();
            if !says.is_empty() {
                log::say_walk(log::ASK, || format!("the note says: {says}"));
            }
        }
    }

    /// The page's layout said when it changed: where its controls and every card drawn stand, in pixels of the screen,
    /// for the walk to touch. The device's log cuts a line near 1,100 characters (the first walk lost the tail of its
    /// one line), so a layout is said in numbered lines of [`LAYOUT_LINE`] characters at most, and closed by a line
    /// with its form and the pool's cards a finger can still add, which the walk reads first.
    fn say_layout(&mut self, left: i32, top: i32) {
        if !log::is_watched() {
            return;
        }
        let Some(laid) = self.host.laid() else { return };
        let size = laid.size;
        let parts: Vec<String> = named::on(&self.host)
            .into_iter()
            .map(|(name, [l, t, r, b])| format!("{name}={},{},{},{}", l + left, t + top, r + left, b + top))
            .collect();
        let state = &self.host.app.builder;
        let addable: Vec<String> = named::addable(&self.host).iter().map(ToString::to_string).collect();
        let ends = format!(
            "form {} page {}x{} at {},{}; keyboard {}; addable={}",
            state.form.name(),
            size.0,
            size.1,
            left,
            top,
            self.host.app.ime,
            addable.join(",")
        );
        let whole = format!("{ends} {}", parts.join(" "));
        if whole == self.said {
            return;
        }
        self.said = whole;
        self.layouts += 1;
        let n = self.layouts;
        let mut line = String::new();
        for part in parts {
            if !line.is_empty() && line.len() + part.len() + 1 > LAYOUT_LINE {
                say(LAYOUT, &format!("layout {n}: {line}"));
                line = String::new();
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&part);
        }
        if !line.is_empty() {
            say(LAYOUT, &format!("layout {n}: {line}"));
        }
        say(LAYOUT, &format!("layout {n} ends: {ends}"));
    }

    /// One pixel read back from the GPU.
    fn read_pixel(&mut self, at: (i32, i32)) -> Option<[u8; 4]> {
        let info = ImageInfo::new((1, 1), ColorType::RGBA8888, AlphaType::Unpremul, None);
        let mut pixel = [0u8; 4];
        self.target.as_mut()?.skia.read_pixels(&info, &mut pixel, 4, at).then_some(pixel)
    }

    /// The page's corner read back, which is the paper.
    fn read_paper(&mut self, paper: Color, (left, top): (i32, i32)) -> String {
        let corner = self.read_pixel((left + 2, top + 2));
        let paper = bytes(paper);
        let verdict = if corner == Some(paper) { "right" } else { "wrong" };
        format!("paper read back {verdict}: {} want {}", hex(corner), hex(Some(paper)))
    }

    /// The middle of the deck's first card read back once its picture is here. The made-up scene's pictures are coloured
    /// there, and nothing a card shows without its picture is: its name is ink on paper and grey, and a pixel of a
    /// letter passed for a picture when this asked only that it was not paper.
    fn read_picture(&mut self, (left, top): (i32, i32)) -> String {
        let card = self.host.laid().and_then(|laid| {
            let r = laid.placed.targets("card:main:0").into_iter().next()?.1;
            Some((f32::midpoint(r[0], r[2]) as i32 + left, f32::midpoint(r[1], r[3]) as i32 + top))
        });
        let middle = card.and_then(|at| self.read_pixel(at));
        let coloured = middle.is_some_and(|[r, g, b, _]| r.max(g).max(b) - r.min(g).min(b) >= 16);
        let verdict = if coloured { "right" } else { "wrong" };
        format!("picture read back {verdict}: the first card's middle {}", hex(middle))
    }
}

/// A colour read back, as the log says it.
fn hex(c: Option<[u8; 4]>) -> String {
    c.map_or("unread".into(), |c| format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]))
}
