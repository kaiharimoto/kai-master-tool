//! `OperatorCenter`: the operator as the app holds it. Its token, its server and what keeps it open ([`Life`]), and what it
//! was asked, written down for the person.
//!
//! **Off until the person turns it on.** Nothing here changes a switch: [`Center::apply`] is given them as they are, and the
//! only thing that changes them is Settings' own rows. With the switch off no port is open, no token is made and no file of
//! the operator's is written.
//!
//! **The preview's own place.** The shipping app's operator may be running on this very computer, and what this one keeps may
//! have been brought from a backup of it. So its port is never taken ([`port_here`]), and the name a client keeps for this
//! server is another ([`command`]).
//!
//! What Ai and Claude say to each other is [`crate::channel`]'s.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::thread;
use std::time::Duration;

use neue_core::duel::lounge::lounge_probe::{Probe, Verdict};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::operator::decision_log::{self, Decision, SettingChange};
use neue_core::operator::desk_sight::{ShotBox, SightNode};
use neue_core::operator::held_questions;
use neue_core::operator::operator_codes;
use neue_core::operator::operator_digest::{self, HOUR_MS, Marks};
use neue_core::operator::operator_door::{self, Way};
use neue_core::operator::operator_inbox::{self, InboxMessage, READERS};
use neue_core::operator::operator_lock::{
    self, HANDOVER_CHARS, OperatorBecause, OperatorDeliveries, Reach, Reads, Refusal,
};
use neue_core::operator::operator_log::{self, FILE, FOLDER, LIMIT, OperatorAlive, OperatorCall, OperatorRefusal};
use neue_core::operator::operator_probe;
use neue_core::operator::paired_measures::MeasuredDeck;
use neue_core::stored::generated::OperatorPrefs;
use neue_net::tunnel::{self, Line, OPERATOR, Tunnel};
use neue_pages::lounge::center::TUNNEL;
use neue_pages::operator::{AtDesk, Ended, Said, View, Word};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

use neue_host::log::Zone;

use crate::decisions;
use crate::desk::{CrewRuns, CrewWrites, Desk, Launch, Releases};
use crate::files::Files;
use crate::inbox::{Inbox, to_change};
use crate::keys::Keys;
use crate::life::{Around, Handle, Life, Wait};
use crate::operate::Kept;
use crate::server;
use crate::sight::Shot;
use crate::window::{Runs, Window};
use crate::words::take;

/// `TOKEN`: what it is kept as, with the app's keys.
pub const TOKEN: &str = "operator:token";
/// `ALIVE`: `operator/alive.json`.
pub const ALIVE: &str = "alive.json";
/// The log before this one.
pub const BEFORE: &str = "log.1.jsonl";
/// `REFUSED_FILE`.
pub const REFUSED: &str = "refused.jsonl";
/// `KEEP`: the calls shown.
pub const KEEP: usize = 50;
/// The port the shipping app's operator stands on unless it is told another (`OperatorPrefs.DEFAULT_PORT`).
pub const SHIPPING_PORT: i32 = 47_617;
/// This preview's in its place.
pub const PREVIEW_PORT: i32 = 47_619;

/// `QUIET_MS`: no knock through the tunnel this long, with the door on, and it is tested from outside.
pub const QUIET_MS: i64 = 30 * 60_000;

/// How long an answer has to get out before the server that gave it closes.
const ANSWERED: Duration = Duration::from_secs(1);

/// `OperatorPrefs()`: every switch as it is until the person changes it.
#[must_use]
pub fn off() -> OperatorPrefs {
    OperatorPrefs {
        on: false,
        door: false,
        only_claude: true,
        port: SHIPPING_PORT,
        hostname: String::new(),
        keep_running: false,
    }
}

/// The port asked for, as this app may have it: the preview never has the one the shipping app's operator stands on.
#[must_use]
pub fn port_here(asked: i32) -> i32 {
    if asked == SHIPPING_PORT && !neue_core::edition::SWITCHED { PREVIEW_PORT } else { asked }
}

/// `address`.
#[must_use]
pub fn address(port: i32) -> String {
    operator_door::local_url(port_here(port))
}

/// `command`: how this server is added to Claude Code, under a name of its own.
#[must_use]
pub fn command(port: i32, token: &str) -> String {
    operator_door::add_command(port_here(port), token).replacen("neue-desk", server::NAME, 1)
}

/// What the center stands on.
pub struct Outside {
    /// The data folder.
    pub root: DataRoot,
    /// The app's keys.
    pub secrets: Secrets,
    /// The app's version.
    pub version: String,
    /// Now.
    pub now: fn() -> i64,
    /// How far this computer's clock is ahead of UTC.
    pub zone: Zone,
    /// A line of the app's log.
    pub says: Arc<dyn Fn(&str) + Send + Sync>,
    /// The window, asked.
    pub window: Window,
    /// The tunnel the Lounge's door has too; none on an app that runs none, whose operator's door stays shut.
    pub tunnel: Option<Tunnel>,
    /// Knocks on the person's own address, for Settings' Test: what answered, or why nothing did.
    pub knocks: fn(&str) -> Result<(u16, String), String>,
    /// The crews' writes; none on an app that keeps none.
    pub crews: Option<Arc<dyn CrewWrites>>,
    /// How this computer starts the app; none on an app that is never kept running.
    pub launch: Option<Arc<dyn Launch>>,
    /// The app's own releases; none on an app that does not update itself.
    pub releases: Option<Arc<dyn Releases>>,
    /// The crews themselves; none on an app that runs none.
    pub runs: Option<Arc<dyn CrewRuns>>,
    /// Told when [`Center::view`] is another.
    pub changed: Box<dyn Fn() + Send + Sync>,
}

/// `OperatorCenter`.
pub struct Center {
    outside: Outside,
    me: Weak<Center>,
    life: Mutex<Life<Standing>>,
    view: Mutex<View>,
    prefs: Mutex<OperatorPrefs>,
    token: Mutex<Option<String>>,
    /// Every key ever read from the store in this run: one that was changed since is withheld still, and so is every one
    /// after a store that can no longer be read.
    keys: Mutex<Vec<String>>,
    inbox: OnceLock<Inbox>,
    deliveries: Mutex<Option<OperatorDeliveries>>,
    writing: Mutex<()>,
    /// Claude's settings changes that could not be written down yet: the law reads them here, and they go with the next (B1102).
    unkept: Mutex<Vec<SettingChange>>,
    clients: Mutex<Vec<String>>,
    /// When this launch's first stamp was written; 0 before.
    launched: AtomicI64,
    /// Whether this launch's own news was said to Claude.
    told: AtomicBool,
    /// Which watch over the check-ins is the current one, and whether it runs.
    watch: Mutex<(u64, bool)>,
    /// What was read of the inbox since the last call that acted.
    because: Mutex<OperatorBecause>,
    /// The number Settings' Test is knocking with.
    nonce: Mutex<Option<String>>,
    /// When a call or a refusal last came through the tunnel, or it was last tested: either says whether the way in works.
    knocked: AtomicI64,
    /// Which watch over the tunnel is the current one, and whether it runs.
    tunnel_watch: Mutex<(u64, bool)>,
    /// The turns of Claude's that wait for Ai's answer, by their conversations.
    pub(crate) turns: Mutex<Vec<(String, i64)>>,
    /// What became of the held questions and the goals and is not in the inbox yet, by its kind and as it happened; and whoever puts it
    /// there, one at a time.
    pub(crate) untold: Mutex<VecDeque<(&'static str, held_questions::Told)>>,
    pub(crate) telling: Mutex<()>,
    /// Between two calls that act.
    pub(crate) operating: Kept,
    /// Whether the app is kept running, as it was last asked for and as it was last made; none before this run did either.
    keeping: Mutex<(Option<bool>, Option<bool>)>,
    /// Held by whoever makes it so, one at a time.
    registering: Mutex<()>,
    /// Claude is turning it off from inside a call, whose answer is to get out first.
    answering: AtomicBool,
}

impl std::fmt::Debug for Center {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Center").finish_non_exhaustive()
    }
}

pub(crate) fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().concat()
}

fn fail(words: &str) -> Probe {
    Probe { verdict: Verdict::Fail, words: words.to_string() }
}

fn path(name: &str) -> String {
    format!("{FOLDER}/{name}")
}

/// What the file `name` says that an update's script reads or writes beside the app: on this computer, also where the data folder `root` is on
/// a share.
pub(crate) fn of_the_scripts(root: &DataRoot, name: &str) -> Option<String> {
    root.of_this_computer().ok()?.read(&path(name)).ok().map(|bytes| kotlin::decode_to_string(&bytes))
}

/// What the tunnel said to this door.
enum Told {
    Line(String),
    Ended(i32),
}

/// What [`Life`] stands on in the app.
struct Standing(Weak<Center>);

impl Around for Standing {
    fn open(&mut self, port: u16) -> Result<Box<dyn Handle>, String> {
        let center = self.0.upgrade().ok_or("the app is closing")?;
        Ok(Box::new(server::start(center, port)?))
    }

    fn has_tunnel_token(&self) -> bool {
        let token = self.0.upgrade().and_then(|center| center.outside.secrets.get(TUNNEL));
        token.is_some_and(|token| !kotlin::is_blank(&token))
    }

    fn want_tunnel(&mut self, era: u64) -> Result<(), String> {
        let center = self.0.upgrade().ok_or("the app is closing")?;
        let tunnel = center.outside.tunnel.as_ref().ok_or("this window was given no tunnel")?;
        // The holder tells a door that joins what is up before it returns, and the life is held here until it has: what is
        // said waits its turn on a thread of its own, which ends with the claim it was begun for.
        let (says, told) = channel::<Told>();
        let me = self.0.clone();
        let hears = move || {
            for said in told {
                let Some(center) = me.upgrade() else { return };
                match said {
                    Told::Line(line) => held(&center.life).heard(era, &line),
                    Told::Ended(code) => held(&center.life).ended(era, code),
                }
                center.shown();
            }
        };
        thread::Builder::new().name("Claude's tunnel".to_string()).spawn(hears).map_err(|why| why.to_string())?;
        let ends = says.clone();
        let line: Line = Arc::new(move |line| _ = says.send(Told::Line(line.to_string())));
        let ended: tunnel::Ended = Arc::new(move |code| _ = ends.send(Told::Ended(code)));
        tunnel.want(OPERATOR, &line, &ended)
    }

    fn release_tunnel(&mut self) {
        if let Some(tunnel) = self.0.upgrade().as_ref().and_then(|center| center.outside.tunnel.as_ref()) {
            tunnel.release(OPERATOR);
        }
    }

    fn alive(&mut self, port: u16) {
        if let Some(center) = self.0.upgrade() {
            center.write_alive(i32::from(port), (center.outside.now)());
        }
    }

    fn note(&mut self, words: &str) {
        if let Some(center) = self.0.upgrade() {
            center.says(words);
        }
    }

    fn schedule(&mut self, ms: u64, wait: Wait) {
        let center = self.0.clone();
        let waits = move || {
            thread::sleep(Duration::from_millis(ms));
            if let Some(center) = center.upgrade() {
                held(&center.life).later(wait);
                center.shown();
            }
        };
        // One that cannot begin is said nowhere: the switch turned off and on tries again.
        let _ = thread::Builder::new().name("Claude at your desk".to_string()).spawn(waits);
    }
}

impl Center {
    /// The operator of the app that `outside` is. Nothing is opened, read or written until [`Center::apply`].
    #[must_use]
    pub fn new(outside: Outside) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            outside,
            me: me.clone(),
            life: Mutex::new(Life::new(Standing(me.clone()))),
            view: Mutex::default(),
            prefs: Mutex::new(off()),
            token: Mutex::default(),
            keys: Mutex::default(),
            inbox: OnceLock::new(),
            deliveries: Mutex::default(),
            writing: Mutex::default(),
            unkept: Mutex::default(),
            clients: Mutex::default(),
            launched: AtomicI64::new(0),
            told: AtomicBool::new(false),
            watch: Mutex::default(),
            because: Mutex::default(),
            nonce: Mutex::default(),
            knocked: AtomicI64::new(0),
            tunnel_watch: Mutex::default(),
            turns: Mutex::default(),
            untold: Mutex::default(),
            telling: Mutex::default(),
            operating: Kept::default(),
            keeping: Mutex::default(),
            registering: Mutex::default(),
            answering: AtomicBool::new(false),
        })
    }

    pub(crate) fn says(&self, words: &str) {
        (self.outside.says)(words);
    }

    /// What the app shows, now.
    pub fn view(&self) -> View {
        held(&self.view).clone()
    }

    fn change(&self, change: impl FnOnce(&mut View)) {
        let changed = {
            let mut view = held(&self.view);
            let before = view.clone();
            change(&mut view);
            *view != before
        };
        if changed {
            (self.outside.changed)();
        }
    }

    /// What the life says now, put on show.
    fn shown(&self) {
        let life = held(&self.life);
        let (running, problem) = (life.running(), life.problem().map(str::to_string));
        let tunnel = life.tunnel_words().map(str::to_string);
        drop(life);
        self.change(|view| (view.running, view.problem, view.tunnel) = (running, problem, tunnel));
    }

    /// `apply()`: the server made to match the switches, at every launch and after every change.
    pub fn apply(&self, prefs: &OperatorPrefs) {
        // With no tunnel here the door is shut whatever the settings say.
        let door = prefs.door && self.outside.tunnel.is_some();
        let prefs = &OperatorPrefs { port: port_here(prefs.port), door, ..prefs.clone() };
        *held(&self.prefs) = prefs.clone();
        self.apply_keep_running(prefs.keep_running);
        if !prefs.on && self.answering.swap(false, Ordering::SeqCst) {
            // Nobody more comes in from here on, and the server closes once the call that turned it off is answered.
            return self.apply_soon();
        }
        if prefs.on {
            // This launch is said to be alive before the keys are read or the port opened, and the server's own stamp beside
            // it when it has: an update that starts is never put back for a server that is slow to open.
            if self.launched.load(Ordering::SeqCst) == 0 {
                self.write_alive(0, 0);
            }
            if self.load_token().is_none() {
                held(&self.life).apply(&OperatorPrefs { on: false, ..prefs.clone() });
                let why =
                    "The keys file could not be read, so the operator stays shut and nothing was written over it.";
                self.shown();
                self.change(|view| view.problem = Some(why.to_string()));
                return;
            }
            self.load_calls();
        }
        held(&self.life).apply(prefs);
        self.shown();
        if prefs.on && !self.told.swap(true, Ordering::SeqCst) {
            self.tell_launch();
        }
        self.watch_check_ins(prefs.on);
        self.watch_tunnel(prefs.on && prefs.door);
    }

    /// Whether Keep Neue running can be registered here.
    #[must_use]
    pub fn can_keep_running(&self) -> bool {
        self.outside.launch.as_ref().is_some_and(|launch| launch.can_keep_running())
    }

    /// `applyKeepRunning()`: registered at every launch while its switch is on, so that it starts the build installed now, and
    /// taken away once when it is turned off; and so is what is left of one while the switch is off (settings from an older
    /// backup), or it would start the app for ever.
    fn apply_keep_running(&self, want: bool) {
        if held(&self.keeping).0.replace(want) == Some(want) {
            return;
        }
        let center = self.me.clone();
        let makes = move || {
            let Some(center) = center.upgrade() else { return };
            // One at a time, and each to what is asked for by then: pressed twice, the last press is what stands.
            let _registering = held(&center.registering);
            let (Some(want), made) = *held(&center.keeping) else { return };
            let Some(launch) = center.outside.launch.as_ref().filter(|_| made != Some(want)) else { return };
            let nothing = !want && made.is_none() && !launch.keep_running_left();
            held(&center.keeping).1 = Some(want);
            if nothing || (want && !launch.can_keep_running()) {
                return;
            }
            let came = launch.keep_running(want);
            let failed = came.as_ref().err().map(|why| format!(": failed, {why}")).unwrap_or_default();
            center.says(&format!("Keep Neue running {}{failed}", if want { "registered" } else { "removed" }));
            let problem =
                came.err().map(|why| format!("Could not {} it: {why}", if want { "register" } else { "remove" }));
            center.change(|view| view.keep_problem = problem);
        };
        if let Err(why) = thread::Builder::new().name("Keep Neue running".to_string()).spawn(makes) {
            self.change(|view| view.keep_problem = Some(format!("Could not change it: {why}")));
        }
    }

    /// `applySoon()`: made to match a second from now what the switches then are.
    fn apply_soon(&self) {
        let center = self.me.clone();
        let applies = move || {
            thread::sleep(ANSWERED);
            if let Some(center) = center.upgrade() {
                let prefs = held(&center.prefs).clone();
                center.apply(&prefs);
            }
        };
        if thread::Builder::new().name("Claude at your desk closes".to_string()).spawn(applies).is_err() {
            self.close();
        }
    }

    /// The switch is being turned off from inside a call.
    pub(crate) fn close_soon(&self) {
        self.answering.store(true, Ordering::SeqCst);
    }

    /// It was not.
    pub(crate) fn close_when_told(&self) {
        self.answering.store(false, Ordering::SeqCst);
    }

    /// The app is closing: the server with it.
    pub fn close(&self) {
        let prefs = OperatorPrefs { on: false, ..held(&self.prefs).clone() };
        held(&self.life).apply(&prefs);
        held(&self.watch).1 = false;
        held(&self.tunnel_watch).1 = false;
    }

    /// The port it is open on.
    pub fn port(&self) -> Option<u16> {
        held(&self.life).port()
    }

    // ---- the token ---------------------------------------------------------------------------------------------------

    /// `loadToken()`: read once and kept; made only over a store read whole that holds none, since [`Secrets::put`] writes
    /// nothing over one it could not read.
    pub fn load_token(&self) -> Option<String> {
        let mut token = held(&self.token);
        if token.is_none() {
            *token = self.outside.secrets.get(TOKEN).filter(|t| !kotlin::is_blank(t)).or_else(|| self.kept_fresh());
        }
        token.clone()
    }

    fn kept_fresh(&self) -> Option<String> {
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes).ok()?;
        let fresh = hex(&bytes);
        self.outside.secrets.put(TOKEN, &fresh).ok().map(|()| fresh)
    }

    /// `regenerate()`: a new one; whoever holds the old is refused from their next request. The old stays if the new could not
    /// be kept.
    ///
    /// # Errors
    ///
    /// In words to say.
    pub fn regenerate(&self) -> Result<(), String> {
        let fresh = self.kept_fresh();
        let fresh = fresh
            .ok_or("The keys file could not be written, so a new token was not saved: the old one still works.")?;
        // The one before is withheld still.
        held(&self.keys).extend(held(&self.token).replace(fresh));
        Ok(())
    }

    // ---- what is written ---------------------------------------------------------------------------------------------

    /// `writeAlive(port, serverAt)`.
    fn write_alive(&self, port: i32, server_at: i64) {
        let _ = self.launched.compare_exchange(0, (self.outside.now)(), Ordering::SeqCst, Ordering::SeqCst);
        let at = self.launched.load(Ordering::SeqCst);
        let alive = OperatorAlive { version: self.outside.version.clone(), at, port, server_at };
        self.writes(self.outside.root.of_this_computer(), ALIVE, &alive.encode());
    }

    pub(crate) fn write_whole(&self, name: &str, text: &str) -> bool {
        self.writes(Ok(self.outside.root.clone()), name, text)
    }

    fn writes(&self, root: Result<DataRoot, neue_profile::Refusal>, name: &str, text: &str) -> bool {
        let wrote =
            root.and_then(|root| root.create_dir(FOLDER).and_then(|()| root.write(&path(name), text.as_bytes())));
        if let Err(why) = &wrote {
            self.says(&format!("Claude at your desk: {name} could not be written ({why})"));
        }
        wrote.is_ok()
    }

    pub(crate) fn read_file(&self, name: &str) -> Option<String> {
        self.outside.root.read(&path(name)).ok().map(|bytes| kotlin::decode_to_string(&bytes))
    }

    /// [`to_change`], of a file of the operator's.
    fn to_change(&self, name: &str) -> Result<Option<String>, String> {
        to_change(&self.outside.root, name)
    }

    /// The same of the check-ins' marks, said where they are to be left.
    fn marks_to_change(&self) -> Option<Marks> {
        match self.to_change(operator_digest::FILE) {
            Ok(text) => Some(Marks::read(text.as_deref())),
            Err(why) => {
                self.says(&format!("Claude at your desk: {why}"));
                None
            }
        }
    }

    /// `text` added to the end of a file of the operator's, which is put aside as `before`, or let go, once it is large.
    pub(crate) fn append(&self, name: &str, text: &str, before: Option<&str>) {
        let _writing = held(&self.writing);
        let root = &self.outside.root;
        if root.create_dir(FOLDER).is_err() {
            return;
        }
        if root.size(&path(name)).is_ok_and(|size| i64::try_from(size).is_ok_and(|size| size > LIMIT)) {
            // One that is to be put aside goes only once it is: not read now, it grows until it is (B1423).
            let aside = before.is_none_or(|before| {
                root.read(&path(name)).is_ok_and(|bytes| root.write(&path(before), &bytes).is_ok())
            });
            if aside {
                let _ = root.remove_file(&path(name));
            }
        }
        if let Err(why) = root.append_entry(&path(name), text.as_bytes()) {
            // Kotlin says nothing of a call it could not write down.
            self.says(&format!("Claude at your desk: a line of {name} could not be written ({why})"));
        }
    }

    fn load_calls(&self) {
        let newest = operator_log::newest(&self.read_file(FILE).unwrap_or_default(), KEEP);
        self.change(|view| {
            if view.calls.is_empty() {
                view.calls = newest;
            }
        });
    }

    // ---- what acts -----------------------------------------------------------------------------------------------------

    pub(crate) fn at(&self) -> i64 {
        (self.outside.now)()
    }

    pub(crate) fn keys(&self) -> Vec<String> {
        Desk::secrets(self)
    }

    pub(crate) fn outside(&self) -> &Outside {
        &self.outside
    }

    pub(crate) fn window(&self) -> &Window {
        &self.outside.window
    }

    pub(crate) fn shared(&self) -> Option<Arc<Self>> {
        self.me.upgrade()
    }

    pub(crate) fn crews(&self) -> Option<Arc<dyn CrewWrites>> {
        self.outside.crews.clone()
    }

    pub(crate) fn runs(&self) -> Option<Arc<dyn CrewRuns>> {
        self.outside.runs.clone()
    }

    pub(crate) fn files(&self) -> Result<Files, String> {
        Files::new(&self.outside.root, Keys::new(&self.keys()))
    }

    /// Ai's messages that a reader has read, by id and time.
    fn reads(&self) -> Reads {
        // Whatever was kept of an earlier launch is read by the first who asks.
        self.delivered(&[]);
        held(&self.deliveries).as_ref().map(|d| d.all().clone()).unwrap_or_default()
    }

    /// `lockHandingOver(reach)`: why a call waits under the target lock, with what it waits on handed over and kept as read;
    /// none when nothing holds it. The call is not made either way.
    pub(crate) fn lock_handing_over(&self, reach: Reach) -> Option<Refusal> {
        if let Some(why) = self.letters().unread() {
            // Ai may have said something nobody has read: not known is held.
            let words = format!(
                "Whether a message of Ai's waits for you is not known: {why}. What acts waits until the inbox reads again; \
                 what only reads goes on."
            );
            return Some(Refusal { code: operator_codes::LOCK, words });
        }
        let messages = self.letters().from_ai(self.at());
        let before = self.reads();
        let held = operator_lock::refusal(reach, &messages, &before, self.at())?;
        let unread = operator_lock::unread(&messages, &before);
        let given = operator_lock::hand_over(&unread, HANDOVER_CHARS);
        if given.is_empty() {
            return Some(held);
        }
        self.delivered(given);
        let after = operator_lock::refusal(reach, &self.letters().from_ai(self.at()), &self.reads(), self.at());
        Some(operator_lock::handed_over(after.as_ref(), given, unread.len() - given.len()))
    }

    /// `keepNeedsRead(targets)`.
    pub(crate) fn keep_needs_read(&self, targets: &[String]) -> Option<Refusal> {
        let messages = self.letters().from_ai(self.at());
        operator_lock::keep_needs_read(targets, &messages, &self.reads(), &self.calls_kept())
    }

    /// `calls()`: every call in the operator's log.
    pub(crate) fn calls_kept(&self) -> Vec<OperatorCall> {
        operator_log::read(&self.read_file(FILE).unwrap_or_default())
    }

    /// `settingDecisions()`: what Claude set of the settings, as the 30-day law reads it; or, in words, that it is not known.
    /// Kotlin takes a store that does not read for one that holds nothing.
    pub(crate) fn setting_decisions(&self) -> Result<Vec<Decision>, String> {
        let mut all = self.files().and_then(|files| decisions::settings_deciding(&files))?;
        all.extend(decision_log::settings(&held(&self.unkept), &path(decision_log::FILE)));
        Ok(all)
    }

    /// `keepSettings(changes)`: what cannot be written goes on waiting, and is read with the rest while the app runs.
    pub(crate) fn keep_settings(&self, changes: &[SettingChange]) {
        if changes.is_empty() {
            return;
        }
        let _writing = held(&self.writing);
        let mut waiting = held(&self.unkept);
        waiting.extend_from_slice(changes);
        match self.write_settings(&waiting) {
            Ok(()) => waiting.clear(),
            Err(why) => self.says(&format!("Claude at your desk: Claude's settings changes were not kept: {why}")),
        }
    }

    /// The same, or none of them: whoever asks puts the settings back.
    pub(crate) fn keeps_settings(&self, changes: &[SettingChange]) -> Result<(), String> {
        let _writing = held(&self.writing);
        let mut waiting = held(&self.unkept);
        let all: Vec<SettingChange> = waiting.iter().chain(changes).cloned().collect();
        self.write_settings(&all)?;
        waiting.clear();
        Ok(())
    }

    fn write_settings(&self, added: &[SettingChange]) -> Result<(), String> {
        // One that says nothing this version reads holds what nobody could tell again, so it is left as it is too (B1102).
        let kept = match self.to_change(decision_log::FILE)? {
            Some(text) => decision_log::known_changes(&text).ok_or("the file does not read")?,
            None => Vec::new(),
        };
        let text = decision_log::write_changes(&kept, added, self.at());
        let wrote = self.write_whole(decision_log::FILE, &Keys::new(&self.keys()).withhold(&text));
        if wrote { Ok(()) } else { Err("the disk refused it".to_string()) }
    }

    // ---- check-ins ---------------------------------------------------------------------------------------------------

    /// `watchCheckIns()`: at opening and every hour while the switch is on, whoever said how often they check in and did not
    /// is said to the person, until they dismiss it.
    fn watch_check_ins(&self, on: bool) {
        let mine = {
            let mut watch = held(&self.watch);
            if on && !watch.1 {
                watch.0 += 1;
                watch.1 = true;
                Some(watch.0)
            } else {
                watch.1 &= on;
                None
            }
        };
        if !on {
            self.change(|view| view.missed.clear());
        }
        let Some(mine) = mine else { return };
        let center = self.me.clone();
        let watches = move || {
            loop {
                match center.upgrade() {
                    Some(center) if *held(&center.watch) == (mine, true) => center.look_for_missed(),
                    _ => return,
                }
                // An hour's wait on a thread of its own, that wakes nothing but a line where one is late.
                thread::sleep(Duration::from_millis(HOUR_MS.unsigned_abs()));
            }
        };
        let _ = thread::Builder::new().name("Claude's check-ins".to_string()).spawn(watches);
    }

    /// The check-ins that are late now, said once each in the log and shown until they are dismissed.
    pub fn look_for_missed(&self) {
        let readers = operator_inbox::read_readers(self.read_file(READERS).as_deref());
        let marks = Marks::read(self.read_file(operator_digest::FILE).as_deref());
        let mut kept = marks.clone();
        let mut shown = Vec::new();
        for m in operator_digest::missed(&readers, (self.outside.now)()) {
            let (key, words) = (m.key(), operator_digest::missed_words(&m, |at| self.weekday(at)));
            if !kept.said.contains(&key) {
                self.says(&format!("Claude at your desk: {words}"));
                kept = kept.say(&key);
            }
            if !kept.dismissed.contains(&key) {
                shown.push((key, words));
            }
        }
        if kept != marks && self.marks_to_change().is_some() {
            self.write_whole(operator_digest::FILE, &kept.write());
        }
        self.change(|view| {
            view.looked = view.looked.wrapping_add(u32::from(!shown.is_empty()));
            view.missed = shown;
        });
    }

    /// The person dismissed a missed check-in.
    pub fn dismiss(&self, key: &str) {
        if let Some(marks) = self.marks_to_change() {
            self.write_whole(operator_digest::FILE, &marks.dismiss(key).write());
        }
        self.change(|view| view.missed.retain(|(k, _)| k != key));
    }

    /// `EEE HH:mm`.
    fn weekday(&self, at: i64) -> String {
        const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
        let minutes = (at + (self.outside.zone)(at)).div_euclid(60_000);
        let day = DAYS[usize::try_from(minutes.div_euclid(1_440).rem_euclid(7)).unwrap_or(0)];
        let minute = minutes.rem_euclid(1_440);
        format!("{day} {:02}:{:02}", minute / 60, minute % 60)
    }

    // ---- the tunnel --------------------------------------------------------------------------------------------------

    /// `test()`: this computer knocks on its own address, out through the internet and back in through the tunnel, on a
    /// thread of its own.
    pub fn test(&self) {
        let center = self.me.clone();
        let tests = move || {
            if let Some(center) = center.upgrade() {
                center.tested();
            }
        };
        if thread::Builder::new().name("Claude's door, tested".to_string()).spawn(tests).is_err() {
            self.change(|view| view.check = Some(fail("The check could not begin. Try again in a moment.")));
        }
    }

    /// The same, waited for. What it found; none where one is under way already.
    fn tested(&self) -> Option<Probe> {
        let prefs = held(&self.prefs).clone();
        let mut bytes = [0; 12];
        let nonce = getrandom::fill(&mut bytes).ok().map(|()| hex(&bytes));
        let url = nonce.as_deref().and_then(|nonce| operator_probe::url(&prefs.hostname, nonce));
        let refused = if url.is_none() {
            Some("Type the hostname Cloudflare carries to this desk first, such as desk.example.com.")
        } else if !held(&self.life).running() {
            Some("Turn on Let Claude work in this app first: the check knocks on its door.")
        } else {
            None
        };
        if let Some(why) = refused {
            let probe = fail(why);
            self.change(|view| view.check = Some(probe.clone()));
            return Some(probe);
        }
        let (nonce, url) = nonce.zip(url)?;
        {
            let mut pending = held(&self.nonce);
            if pending.is_some() {
                return None;
            }
            *pending = Some(nonce.clone());
        }
        self.change(|view| (view.checking, view.check) = (true, None));
        let came = (self.outside.knocks)(&url);
        *held(&self.nonce) = None;
        let (status, body, error) = match &came {
            Ok((status, body)) => (Some(i32::from(*status)), Some(body.as_str()), None),
            Err(why) => (None, None, Some(why.as_str())),
        };
        let probe = operator_probe::read(status, body, error, &nonce, &prefs.hostname, prefs.port);
        self.change(|view| (view.checking, view.check) = (false, Some(probe.clone())));
        Some(probe)
    }

    /// `watchTunnel()`: every half hour while the door is on, the tunnel looked at beyond its process.
    fn watch_tunnel(&self, on: bool) {
        let mine = {
            let mut watch = held(&self.tunnel_watch);
            if on && !watch.1 {
                watch.0 += 1;
                watch.1 = true;
                Some(watch.0)
            } else {
                watch.1 &= on;
                None
            }
        };
        let Some(mine) = mine else { return };
        self.knocked.fetch_max((self.outside.now)(), Ordering::SeqCst);
        let center = self.me.clone();
        let watches = move || {
            loop {
                // Half an hour's wait on a thread of its own, that wakes nothing but a line of the log.
                thread::sleep(Duration::from_millis(QUIET_MS.unsigned_abs()));
                match center.upgrade() {
                    Some(center) if *held(&center.tunnel_watch) == (mine, true) => center.look_at_tunnel(),
                    _ => return,
                }
            }
        };
        let _ = thread::Builder::new().name("Claude's tunnel, watched".to_string()).spawn(watches);
    }

    /// Nobody having knocked through the tunnel for [`QUIET_MS`], it is tested from outside, and what that found written down.
    pub fn look_at_tunnel(&self) {
        let (on, now) = (held(&self.prefs).door && held(&self.life).running(), (self.outside.now)());
        if !on || now - self.knocked.load(Ordering::SeqCst) < QUIET_MS {
            return;
        }
        let Some(probe) = self.tested() else { return };
        self.says(&format!(
            "Claude at your desk: no knock through the tunnel for {} min; tested it: {}: {}",
            QUIET_MS / 60_000,
            probe.verdict.name(),
            take(&operator_probe::unnamed(&probe.words, &held(&self.prefs).hostname), 200)
        ));
        self.knocked.fetch_max((self.outside.now)(), Ordering::SeqCst);
    }

    // ---- the inbox ---------------------------------------------------------------------------------------------------

    pub(crate) fn letters(&self) -> &Inbox {
        self.inbox.get_or_init(|| {
            let says = Arc::clone(&self.outside.says);
            Inbox::new(&self.outside.root, self.outside.now, Box::new(move |words| says(words)))
        })
    }

    /// `tellLaunch()`: the turns that the app closed on, and a crash of the last week that this inbox has not told of yet.
    fn tell_launch(&self) {
        let center = self.me.clone();
        let tells = move || {
            let Some(center) = center.upgrade() else { return };
            center.end_left_turns();
            let now = (center.outside.now)();
            let told: Vec<String> = center.letters().everything(now).into_iter().flat_map(|m| m.about).collect();
            let mut crashes = neue_host::crash::crashes(&center.outside.root);
            crashes.retain(|c| c.at > now - 7 * 24 * HOUR_MS && !told.contains(&format!("crash:{}", c.at)));
            crashes.sort_by_key(|c| c.at);
            for c in &crashes[crashes.len().saturating_sub(5)..] {
                let headline = if kotlin::is_blank(&c.headline) { "(no headline)" } else { &c.headline };
                let words = format!("{} on {}: {headline}. desk_crashes has it.", c.kind, c.version);
                center.tell(operator_inbox::CRASH, &words, &[format!("crash:{}", c.at)]);
            }
            center.tells_update(&told);
        };
        let _ = thread::Builder::new().name("Claude's inbox at launch".to_string()).spawn(tells);
    }

    /// `tell(kind, words, about)`: said to Claude while the operator is on; off, nothing is kept, since nobody would read it.
    pub fn tell(&self, kind: &str, words: &str, about: &[String]) {
        // Kotlin takes a key out of it only as it is read.
        let words = Keys::new(&self.secrets()).withhold(words);
        if held(&self.prefs).on
            && let Err(why) = self.letters().post(kind, &words, about, (self.outside.now)())
        {
            self.says(&format!("Claude at your desk: {why}"));
        }
    }
}

impl AtDesk for Center {
    fn view(&self) -> View {
        Center::view(self)
    }

    fn address(&self, port: i32) -> String {
        address(port)
    }

    fn command(&self, port: i32, token: &str) -> String {
        command(port, token)
    }

    fn token(&self) -> Option<String> {
        self.load_token()
    }

    fn regenerate(&self) -> Result<(), String> {
        Center::regenerate(self)
    }

    fn dismiss(&self, key: &str) {
        Center::dismiss(self, key);
    }

    fn keeps_running(&self) -> bool {
        self.can_keep_running()
    }

    fn tunnels(&self) -> bool {
        self.outside.tunnel.is_some()
    }

    fn test(&self) {
        Center::test(self);
    }

    fn ai_says(&self, word: Word) -> Said {
        Center::ai_says(self, word)
    }

    fn ran(&self, conversation: &str, how: Ended) {
        Center::ran(self, conversation, how);
    }

    fn person_spoke(&self, conversation: &str) {
        Center::person_spoke(self, conversation);
    }

    fn tells(&self, kind: &'static str, told: Vec<held_questions::Told>) {
        Center::tells(self, kind, told);
    }
}

impl Desk for Center {
    fn data(&self) -> &DataRoot {
        &self.outside.root
    }

    fn version(&self) -> &str {
        &self.outside.version
    }

    fn now(&self) -> i64 {
        (self.outside.now)()
    }

    fn zone(&self) -> Zone {
        self.outside.zone
    }

    fn token(&self) -> Option<String> {
        held(&self.token).clone()
    }

    fn prefs(&self) -> OperatorPrefs {
        held(&self.prefs).clone()
    }

    fn probe_nonce(&self) -> Option<String> {
        held(&self.nonce).clone()
    }

    fn live(&self) -> Result<String, String> {
        let runs = self.runs();
        let crews = runs.as_ref().map(|runs| runs.running()).unwrap_or_default();
        self.outside.window.live(Runs { crews, swarms: runs.is_some_and(|runs| runs.swarms()) })
    }

    fn report(&self, back: usize) -> Result<String, String> {
        self.runs().ok_or("This desk makes no reports.")?.report(back)
    }

    fn live_crews(&self) -> Vec<String> {
        self.runs().map(|runs| runs.working()).unwrap_or_default()
    }

    fn prefs_json(&self) -> Result<String, String> {
        self.outside.window.prefs()
    }

    fn shot(&self, phone: bool, crop: Option<ShotBox>) -> Result<Shot, String> {
        self.outside.window.shot(phone, crop)
    }

    fn tree(&self, phone: bool) -> Result<SightNode, String> {
        self.outside.window.tree(phone)
    }

    fn secrets(&self) -> Vec<String> {
        let now = self.outside.secrets.values();
        let mut keys = held(&self.keys);
        for key in now.into_iter().chain(held(&self.token).clone()) {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        keys.clone()
    }

    fn operate(&self, name: &str, input: &Object) -> Option<Result<String, String>> {
        Some(self.operates(name, input))
    }

    fn closing(&self) {
        self.operating.let_go();
    }

    fn called(&self, mut call: OperatorCall) {
        // A call that acted carries what had been read since the one before it; one refused, or that only reads, takes nothing.
        let acted = Reach::ENTRIES.iter().any(|r| operator_lock::acts(*r) && kotlin::lowercase(r.name()) == call.reach);
        if call.ok && acted {
            call.because = held(&self.because).take();
        }
        self.append(FILE, &format!("{}\n", operator_log::line(&call)), Some(BEFORE));
        if call.door == Way::Tunnel.word() {
            self.knocked.fetch_max(call.at, Ordering::SeqCst);
        }
        let who = format!("{} {} {}", call.door, call.address, call.client);
        let first = {
            let mut clients = held(&self.clients);
            let first = !clients.contains(&who);
            // As many as a day's clients are; a stranger never reaches here, but a client's name is its own to change.
            if first && clients.len() < 256 {
                clients.push(who);
            }
            first && clients.len() < 256
        };
        if first {
            let client = if kotlin::is_blank(&call.client) { "unnamed" } else { &call.client };
            self.says(&format!("Claude at your desk: a new client, {client}, {} from {}", call.door, call.address));
        }
        self.change(|view| {
            view.last_at = view.last_at.max(call.at);
            view.calls.insert(0, call);
            view.calls.truncate(KEEP);
        });
    }

    fn refused(&self, rows: &[OperatorRefusal]) {
        self.append(REFUSED, &rows.iter().map(|r| r.line() + "\n").collect::<String>(), None);
        let n = rows.iter().fold(0i32, |n, r| n.saturating_add(r.count));
        self.change(|view| view.refused = view.refused.saturating_add(n));
    }

    fn inbox(&self) -> Option<&Inbox> {
        Some(self.letters())
    }

    /// Kept for Ai's messages alone, by id and time: each of them holds what operates until it is read, and what is read here
    /// is read.
    fn delivered(&self, messages: &[InboxMessage]) {
        let now = (self.outside.now)();
        let mut deliveries = held(&self.deliveries);
        // Read inside this lock: a list read before it could miss a message read meanwhile, and let its read go.
        if self.letters().unread().is_some() {
            // What was read is kept beside messages that are there and not known: none of it is let go of.
            return;
        }
        let kept = self.letters().from_ai(now);
        let known = deliveries.get_or_insert_with(|| {
            let (text, there) = match self.to_change(operator_lock::DELIVERED) {
                Ok(text) => (text.clone(), text.is_some()),
                Err(_) => (None, true),
            };
            let read = OperatorDeliveries::decode(text.as_deref(), &kept).unwrap_or_else(|| {
                if there {
                    self.says("Claude at your desk: delivered.json could not be read; Ai's messages count as unread");
                }
                operator_lock::Reads::default()
            });
            OperatorDeliveries::new(read)
        });
        held(&self.because).read(&messages.iter().map(|m| m.id).collect::<Vec<_>>());
        let of_ai: Vec<InboxMessage> = messages.iter().filter(|m| m.is_ai()).cloned().collect();
        let read = known.read(&of_ai, now);
        if known.retain(&kept) || read {
            let text = OperatorDeliveries::encode(known.all());
            self.write_whole(operator_lock::DELIVERED, &text);
        }
    }

    fn measure_decks(&self) -> Vec<MeasuredDeck> {
        self.outside.window.decks().unwrap_or_default()
    }
}
