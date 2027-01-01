//! Ai's setup (`SetupWizard.kt`, `SetupScreen.kt`, `AiConnections.kt`): the only way a connection is made. Who the person is,
//! then that way's own steps, each checked as it is done, and ready (`way.rs`). What nobody new can choose is chosen for them and
//! said at the end: the model, what it may do on its own, its name.
//! With no connection yet it has the whole window; with one it stands in the panel.
//!
//! **A key is typed once and never shown again**: it is in its field only while it is typed there, is read by nothing as more
//! than dots, and waits in hand while the setup is put away, until the app closes. One saved before is used by name, and never put in a field.

use std::sync::Arc;

use neue_core::ai::cli::account::{self, Account, Pays};
use neue_core::ai::memory::persona;
use neue_core::ai::providers::providers::{self, COMPATIBLE, ConnectKind, Os, Provider, Wire};
use neue_core::ai::providers::saved_connections;
use neue_core::ai::providers::setup_steps::SetupStep;
use neue_core::ai::wire::own_server::{self, OwnServer};
use neue_core::ai::wire::unreachable::{self, NoList};
use neue_core::ai::withheld;
use neue_core::kotlin;
use neue_core::stored::generated::{AiConnection, TierCeiling};
use neue_store::secrets::Secrets;

use super::apart;
use super::demo;
use super::run::Problem;
use super::state::{AiState, Writing};
use crate::library::new_id;
use crate::menus::Ask;
use crate::shell::{App, Drawn, Field, Menu, Row, UNKEPT, UNREACHED, Waker};
use crate::work::{Came, Work};

mod draw;
mod helper;
mod way;

pub(super) use draw::panel;
pub(crate) use draw::whole;
use way::Way;
pub(super) use way::so_far;

/// What everything of the setup's to press begins with.
pub(super) const OWN: &str = "ai:setup:";
const BACK: &str = "ai:setup:back";
const NEXT: &str = "ai:setup:next";
const NOT_NOW: &str = "ai:setup:not-now";
const CLOSE: &str = "ai:setup:close";
const ADD: &str = "ai:setup:add";
const CHECK: &str = "ai:setup:check";
const MESSAGE: &str = "ai:setup:message";
const READS: &str = "ai:setup:reads";
const TERMINAL: &str = "ai:setup:terminal";
const GUIDE: &str = "ai:setup:guide";
const KEY_PAGE: &str = "ai:setup:key-page";
const FROM_ENV: &str = "ai:setup:env";
const SHOW: &str = "ai:setup:show";
const ANEW: &str = "ai:setup:anew";
const EFFORT: &str = "ai:setup:effort";
const TRY_TOOLS: &str = "ai:setup:tools";
const SHOW_ME: &str = "ai:setup:demo";
const START: &str = "ai:setup:start";
/// These with a place after them.
const STEP: &str = "ai:setup:step:";
const KIND: &str = "ai:setup:kind:";
const PROVIDER: &str = "ai:setup:provider:";
const USE: &str = "ai:setup:use:";
const MINE: &str = "ai:setup:mine:";
const PRESET: &str = "ai:setup:preset:";
const MODEL: &str = "ai:setup:model:";
const COPY: &str = "ai:setup:copy:";
/// A model of the person's own choosing.
const PICKS: &str = "ai:setup:picks";
const FIELD: &str = "ai:setup:field:";
/// The setup's own scrolling box, and its models'.
const SCROLL: &str = "scroll:setup";
const MODELS: &str = "scroll:setup-models";

/// The most characters of a name (`AiPrefs.MAX_NAME`).
const MOST: usize = 24;

/// A finished command (`ProcessResult`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ran {
    /// Its exit code.
    pub exit: i32,
    /// What it printed.
    pub out: String,
    /// What it said went wrong.
    pub err: String,
}

/// What the setup reaches of the machine and the network (`AiDesk`, `listModels`). Each may take its time: it is asked on a
/// thread of the setup's own.
pub trait Ways: Send + Sync {
    /// Whether the plans' command-line apps run here.
    fn runs_apps(&self) -> bool;
    /// The system this is.
    fn os(&self) -> Os;
    /// An environment variable that says something.
    fn env(&self, name: &str) -> Option<String>;
    /// Where `program` is: `hint` when that runs, else wherever it is found.
    fn which(&self, program: &str, hint: Option<&str>) -> Option<String>;
    /// A command run to its end, within so many seconds.
    fn run(&self, args: &[&str], seconds: u64) -> Ran;
    /// A terminal's window with `command` running in it. Whether one was opened.
    fn open_terminal(&self, command: &str) -> bool;
    /// What `provider` offers, by its own list.
    ///
    /// # Errors
    ///
    /// Why it could not be read, in the provider's words or the network's.
    fn models(&self, provider: &'static Provider, key: &str, base: Option<&str>) -> Result<Vec<String>, NoList>;
    /// Whether `model` calls a tool when it is asked to: one small request with one tool.
    ///
    /// # Errors
    ///
    /// It did not answer: why, as [`Ways::models`] says it.
    fn calls_tools(&self, provider: &'static Provider, key: &str, base: &str, model: &str) -> Result<bool, NoList>;
    /// Whether `key` opens Gemini: the model videos will be watched with.
    ///
    /// # Errors
    ///
    /// Why it does not, in Gemini's words or the network's.
    fn watches(&self, key: &str) -> Result<String, String>;
}

/// Which of the setup's fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Line {
    Program,
    Key,
    Label,
    Address,
    Model,
}

impl Line {
    const ALL: [Self; 5] = [Self::Program, Self::Key, Self::Label, Self::Address, Self::Model];

    fn name(self) -> String {
        let at = Self::ALL.iter().position(|own| *own == self).unwrap_or_default();
        format!("{FIELD}{}", at + 1)
    }
}

/// The key's field with nothing in it: what is typed there is never copied out.
fn no_key() -> Field {
    Field::default().hidden()
}

/// A key that is in no field: one that was typed and works, or one saved before. No `Debug`: nothing of it is ever printed.
#[derive(Clone)]
struct Key {
    value: String,
    /// The connection it was saved with, by its name; none for one given just now.
    from: Option<String>,
}

/// What a check found.
enum Found {
    Program { at: Option<String>, version: Option<String> },
    SignedIn(Account),
    Models(Result<Vec<String>, NoList>),
    Tools(Result<bool, NoList>),
}

/// Where the setup is (`WizardState`), kept while the panel closes and opens.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // What was answered and what is under way, each read alone.
pub(super) struct Wizard {
    step: Option<SetupStep>,
    way: Option<Way>,
    /// The person would rather choose the model.
    picks: bool,
    provider: Option<&'static Provider>,
    program: Option<String>,
    version: Option<String>,
    /// What the program says of its sign-in, asked for this setup alone.
    account: Option<Account>,
    typed_program: Field,
    key: Field,
    label: Field,
    address: Field,
    model: Field,
    /// The key being typed is shown as it is.
    shown: bool,
    held: Option<Key>,
    /// A key typed here was let go of as the setup was put away: said where it is asked for again.
    gone: bool,
    /// The host the key given here is for: the one the address said as it was given, or the one it was sent to. It is let go
    /// rather than sent to another.
    key_for: Option<String>,
    key_page: Option<String>,
    /// The page was opened from here: its address is said, for whoever has it open somewhere else or not at all.
    opened: bool,
    /// The last check of the key reached nobody.
    unreached: bool,
    models: Vec<String>,
    effort: String,
    message: Option<String>,
    /// What the service itself said, under what the app makes of it.
    aside: Option<String>,
    good: Option<String>,
    /// The keys' file can never be opened again, and the person may begin it anew.
    lost: bool,
    /// The connections already made stand first.
    saved: bool,
    prefer: Option<String>,
    /// The command last copied.
    copied: Option<usize>,
    /// The message for whoever looks after the computer is open to read.
    reads: bool,
    work: Option<Work<Found>>,
    /// The deck whose guide is to be written once there is somebody to write it.
    then_writes: Option<String>,
    /// The connection whose address is asked for anew (LATER 96): it is changed, and no second one made.
    changes: Option<String>,
}

/// What a service with no name is called, at the head of a sentence.
const NO_NAME: &str = "The provider";

/// The company answers come from, by the `label` the person gave it where the app has no name for it.
pub(super) fn who(p: &Provider, label: &str) -> String {
    let label = kotlin::trim(label);
    if p.id != COMPATIBLE.id {
        way::company(p).to_string()
    } else if kotlin::is_blank(label) {
        NO_NAME.to_string()
    } else {
        label.to_string()
    }
}

impl Wizard {
    pub(super) fn at(&self) -> SetupStep {
        self.step.unwrap_or(SetupStep::Connect)
    }

    /// The steps of the way chosen.
    fn steps(&self) -> Vec<SetupStep> {
        if self.changes.is_some() {
            return vec![SetupStep::Server, SetupStep::Model, SetupStep::Done];
        }
        way::steps(self.way, self.provider, self.picks)
    }

    /// The company a key is sent to, by the name the person gave it where the app has none.
    fn who(&self, p: &Provider) -> String {
        who(p, self.label.text())
    }

    /// The step before this one, if any.
    fn back(&self) -> Option<SetupStep> {
        let (steps, at) = (self.steps(), self.at());
        let here = steps.iter().position(|step| *step == at)?;
        here.checked_sub(1).map(|before| steps[before])
    }

    fn checking(&self) -> bool {
        self.work.is_some()
    }

    pub(super) fn field(&self, line: Line) -> &Field {
        match line {
            Line::Program => &self.typed_program,
            Line::Key => &self.key,
            Line::Label => &self.label,
            Line::Address => &self.address,
            Line::Model => &self.model,
        }
    }

    pub(super) fn field_mut(&mut self, line: Line) -> &mut Field {
        match line {
            Line::Program => &mut self.typed_program,
            Line::Key => &mut self.key,
            Line::Label => &mut self.label,
            Line::Address => &mut self.address,
            Line::Model => &mut self.model,
        }
    }

    /// The key as it would be used: the one being typed, else the one in hand.
    fn key(&self) -> &str {
        if self.key.text().is_empty() { self.held.as_ref().map_or("", |key| &key.value) } else { self.key.text() }
    }

    /// The host the address says, when it is one that may be asked.
    fn host(&self) -> Option<String> {
        self.provider.filter(|p| providers::typed_address(p))?;
        let address = self.address.text();
        if kotlin::is_blank(address) || providers::address_problem(address).is_some() {
            return None;
        }
        Some(kotlin::lowercase(&withheld::host(address))).filter(|host| !kotlin::is_blank(host))
    }

    /// The address says another host now: a key given here for the one before is let go. Why, when it was.
    ///
    /// Kotlin sends it on to the new one.
    fn moved(&mut self) -> Option<String> {
        let given = !self.key.text().is_empty() || self.held.as_ref().is_some_and(|key| key.from.is_none());
        let (now, was) = (self.host()?, self.key_for.clone()?);
        if !given || now == was {
            return None;
        }
        (self.key, self.held, self.key_for) = (no_key(), None, None);
        Some(format!("The key given was for {was}, so it is not sent to {now}. Paste the one for {now}."))
    }

    /// `choose(p)`: everything of the provider before it, gone.
    fn choose(&mut self, p: &'static Provider, on_device: bool) {
        let kept = std::mem::take(self);
        *self = Wizard {
            step: kept.step,
            way: Some(Way::of(p)),
            then_writes: kept.then_writes,
            provider: Some(p),
            address: Field::new(providers::starting_address(p, on_device)),
            label: Field::new(if p.id == COMPATIBLE.id { "" } else { p.label }),
            key_page: p.key_page.map(str::to_string),
            effort: p.default_effort.to_string(),
            ..Wizard::default()
        };
    }

    fn go(&mut self, step: SetupStep) {
        self.step = Some(step);
        self.message = None;
        self.aside = None;
        self.good = None;
        self.copied = None;
        self.unreached = false;
        self.shown = false;
        // What was being looked for was for the step left.
        self.work = None;
    }

    /// The key typed is a key in hand: it was tried and works, and stands in no field any more.
    fn hold(&mut self) {
        if !self.key.text().is_empty() {
            self.held = Some(Key { value: self.key.text().to_string(), from: None });
            self.key = no_key();
        }
        self.shown = false;
    }

    /// No key stays in the setup, and it is asked for again if it is needed.
    fn forget_key(&mut self) {
        let typed = self.held.as_ref().map_or(!self.key.text().is_empty(), |held| held.from.is_none());
        let had = self.held.take().is_some() || !self.key.text().is_empty();
        self.key = no_key();
        self.shown = false;
        self.gone |= typed;
        if had && self.steps().contains(&SetupStep::Key) {
            self.go(SetupStep::Key);
        }
    }
}

/// Ai's first setup has the whole window (`NeueState.aiSetup`): Ai is asked for and has no connection yet.
pub(super) fn first(app: &App) -> bool {
    let ai = &app.settings().ai;
    ai.enabled && ai.panel_open && ai.connection().is_none()
}

/// `openWizard(adding)`: the setup opened, from its start unless it is part-way through; with a connection made, on the
/// connections themselves, or `adding` one.
pub(super) fn open(app: &mut App, adding: bool) {
    let prefs = &app.settings().ai;
    if !prefs.enabled {
        return;
    }
    let configured = prefs.connection().is_some();
    app.update_settings(|s| s.ai.panel_open = true);
    app.with(|ai: &mut AiState, app| {
        let w = &mut ai.wizard;
        if w.at() == SetupStep::Connect || adding {
            w.saved = configured && !adding;
            if adding && configured {
                w.go(SetupStep::Connect);
            }
        }
        ai.wizard_open = true;
        ai.groups_shown = false;
        ai.history_open = false;
        ai.writing = None;
        entered(ai, app);
    });
}

/// The address of the connection in use asked for anew, with the one there was in its line: a computer's own changes by itself at
/// home, and the whole setup was gone through again for it, with a second connection left beside the first.
pub(super) fn readdress(app: &mut App) {
    let Some(c) = app.settings().ai.connection().cloned() else { return };
    let Some(p) = providers::by_id(Some(&c.provider)).filter(|p| providers::typed_address(p)) else { return };
    app.with(|ai: &mut AiState, app| {
        let held = secret(ai.secrets.as_ref(), &c).map(|value| Key { value, from: Some(c.label.clone()) });
        ai.wizard = Wizard {
            way: Some(Way::of(p)),
            provider: Some(p),
            address: Field::new(c.base_url.as_deref().or(p.base_url).unwrap_or_default()),
            label: Field::new(&c.label),
            model: Field::new(&c.model),
            effort: app.settings().ai.effort.clone(),
            held,
            changes: Some(c.id),
            ..Wizard::default()
        };
        ai.wizard.go(SetupStep::Server);
        ai.wizard_open = true;
        ai.writing = None;
    });
}

/// The connection being readdressed has answered at its new address, with the model it had: it is there from now on, and the
/// question that failed waits to be asked again.
fn readdressed(ai: &mut AiState, app: &mut App, id: &str) {
    let (at, who) = (ai.wizard.address.text().to_string(), ai.wizard.provider.map_or("The server", own_server::named));
    app.update_settings(|s| {
        if let Some(c) = s.ai.connections.iter_mut().find(|c| c.id == id) {
            c.base_url = Some(at.clone());
        }
    });
    let message = format!("{who} is there again, at {}.", unreachable::host(&at));
    if ai.problem.is_some() {
        ai.problem = Some(Problem { message, auth: false });
    } else {
        app.note(message);
    }
    (ai.wizard, ai.wizard_open, ai.writing) = (Wizard::default(), false, None);
}

/// The setup put away in the panel.
///
/// A first setup that has said Ai is ready is finished, not left: what was given is kept, and nothing is begun with it.
pub(super) fn close(app: &mut App) {
    if first(app) {
        let ready = app.with(|ai: &mut AiState, _| {
            let ready = ai.wizard.at() == SetupStep::Done && ai.wizard.message.is_none();
            ai.wizard.then_writes.take_if(|_| ready);
            ready
        });
        if ready && !connect(app) {
            // Why it could not be kept is said there, once: pressed again, it is left.
            return;
        }
        app.update_settings(|s| s.ai.panel_open = false);
    }
    put_away(app);
}

/// What the panel leaves of a setup it no longer shows.
pub(super) fn put_away(app: &mut App) {
    app.with(|ai: &mut AiState, _| {
        ai.wizard_open = false;
        ai.wizard.work = None;
        ai.wizard.then_writes = None;
        if ai.wizard.changes.is_some() {
            ai.wizard = Wizard::default();
        }
        ai.wizard.forget_key();
        // What went wrong with it is old news when the setup is opened again.
        (ai.wizard.message, ai.wizard.aside, ai.wizard.unreached) = (None, None, false);
        if matches!(ai.writing, Some(Writing::Setup(_))) {
            ai.writing = None;
        }
    });
}

/// Nothing of a key stays in the setup: Ai was turned off.
pub(super) fn forgets_key(app: &mut App) {
    app.with(|ai: &mut AiState, _| ai.wizard.forget_key());
}

/// Before the window is drawn again: the first setup is open whenever it has the window, and a check that has come is read.
pub(super) fn settle(app: &mut App) {
    if first(app) && !app.held::<AiState>().is_some_and(|ai| ai.wizard_open) {
        open(app, false);
    }
}

fn os(ai: &AiState, app: &App) -> Os {
    let here = if app.android { Os::Android } else { Os::Linux };
    ai.ways.as_ref().map_or(here, |ways| ways.os())
}

fn on_device(app: &App) -> bool {
    app.android
}

/// What a step does by itself as it is come to (`LaunchedEffect`): looks for the program, asks whether it is signed in, and
/// offers a key given before.
fn entered(ai: &mut AiState, app: &App) {
    match ai.wizard.at() {
        SetupStep::Install if ai.wizard.program.is_none() => look_for_program(ai, app),
        SetupStep::SignIn if ai.wizard.account.is_none() => ask_signed_in(ai, app),
        SetupStep::Key => offer_key(ai, app),
        _ => {}
    }
}

/// A key given before for this service is offered again, not asked for: used by the name it was saved with.
fn offer_key(ai: &mut AiState, app: &App) {
    let w = &mut ai.wizard;
    let Some(p) = w.provider else { return };
    if !w.key.text().is_empty() || w.held.as_ref().is_some_and(|key| key.from.is_none()) {
        return;
    }
    let connections = &app.settings().ai.connections;
    let base = providers::typed_address(p).then(|| w.address.text());
    let kept = |c: &AiConnection| secret(ai.secrets.as_ref(), c);
    let from = saved_connections::key_from(connections, p.id, base, |c| kept(c).is_some());
    w.held = from.and_then(|c| {
        let name = if kotlin::is_blank(&c.label) { p.label } else { &c.label };
        Some(Key { value: kept(c)?, from: Some(name.to_string()) })
    });
}

/// `secretKey(id)`.
#[must_use]
pub fn secret_name(connection: &str) -> String {
    format!("connection:{connection}")
}

/// The key `of` is kept with.
pub(super) fn secret(secrets: Option<&Secrets>, of: &AiConnection) -> Option<String> {
    secrets?.get(&secret_name(&of.id)).filter(|key| !kotlin::is_blank(key))
}

/// `does` done on a thread of its own, its answer read when it comes.
fn check(ai: &mut AiState, waker: &Waker, does: impl FnOnce(&dyn Ways) -> Found + Send + 'static) {
    ai.wizard.message = None;
    ai.wizard.aside = None;
    ai.wizard.good = None;
    let Some(ways) = ai.ways.clone() else {
        ai.wizard.message = Some(UNREACHED.to_string());
        return;
    };
    match Work::begin("ai-setup", waker.clone(), move |_, tell| tell.say(does(&*ways))) {
        Ok(work) => ai.wizard.work = Some(work),
        Err(why) => ai.wizard.message = Some(why),
    }
}

fn look_for_program(ai: &mut AiState, app: &App) {
    let Some(program) = ai.wizard.provider.and_then(|p| p.program) else { return };
    let typed = ai.wizard.typed_program.text().to_string();
    check(ai, &app.waker, move |ways| {
        let at = ways.which(program, Some(typed.as_str()).filter(|typed| !kotlin::is_blank(typed)));
        let version = at.as_deref().and_then(|at| {
            let ran = ways.run(&[at, "--version"], 15);
            let said = if kotlin::is_blank(&ran.out) { ran.err } else { ran.out };
            said.lines().find(|line| !kotlin::is_blank(line)).map(|line| kotlin::trim(line).to_string())
        });
        Found::Program { at, version }
    });
}

fn ask_signed_in(ai: &mut AiState, app: &App) {
    let (Some(p), Some(program)) = (ai.wizard.provider, ai.wizard.program.clone()) else { return };
    check(ai, &app.waker, move |ways| {
        Found::SignedIn(if p.wire == Wire::ClaudeCli {
            let ran = ways.run(&[&program, "auth", "status"], 20);
            let account = account::of_claude(&ran.out);
            Account { signed_in: Some(account.signed_in.unwrap_or(ran.exit == 0)), ..account }
        } else {
            let ran = ways.run(&[&program, "login", "status"], 20);
            account::of_codex(ran.exit, &format!("{}{}", ran.out, ran.err))
        })
    });
}

fn list_models(ai: &mut AiState, app: &App) {
    let Some(p) = ai.wizard.provider else { return };
    ai.wizard.key_for = ai.wizard.host();
    let (key, typed) = (ai.wizard.key().to_string(), ai.wizard.address.text().to_string());
    let base = if providers::typed_address(p) { Some(typed) } else { p.base_url.map(str::to_string) };
    let held = held(ai, &key);
    check(ai, &app.waker, move |ways| {
        Found::Models(ways.models(p, &key, base.as_deref()).map_err(|none| kept_back(none, &held)))
    });
}

/// Every key kept, and `key`: a provider may say one back, and this one is not the store's yet.
fn held(ai: &AiState, key: &str) -> Vec<String> {
    let mut held = ai.secrets.as_ref().map(Secrets::values).unwrap_or_default();
    held.push(key.to_string());
    held
}

fn kept_back(none: NoList, held: &[String]) -> NoList {
    NoList { message: withheld::from(&none.message, held), ..none }
}

fn try_tools(ai: &mut AiState, app: &App) {
    let Some(p) = ai.wizard.provider else { return };
    let w = &ai.wizard;
    let (key, base, model) = (w.key().to_string(), w.address.text().to_string(), w.model.text().to_string());
    let held = held(ai, &key);
    check(ai, &app.waker, move |ways| {
        Found::Tools(ways.calls_tools(p, &key, &base, &model).map_err(|none| kept_back(none, &held)))
    });
}

/// What a check has found since the last tick. Whether any of it is drawn.
pub(super) fn hear(ai: &mut AiState, app: &mut App) -> bool {
    let Some(came) = ai.wizard.work.as_ref().and_then(Work::next) else { return false };
    ai.wizard.work = None;
    match came {
        Came::Found(found) => {
            let was = ai.wizard.at();
            let model = ai.wizard.model.text().to_string();
            take(&mut ai.wizard, found, on_device(app));
            if let Some(id) = ai.wizard.changes.clone().filter(|_| was == SetupStep::Server && ai.wizard.at() != was) {
                if ai.wizard.models.contains(&model) {
                    readdressed(ai, app, &id);
                    return true;
                }
                // It is there, and the model is not: another is chosen, for the same connection.
                ai.wizard.message = Some(format!("{model} is not there any more. Choose another."));
            }
            if ai.wizard.at() != was {
                app.scrolls.remove(SCROLL);
                ai.writing = None;
                entered(ai, app);
            }
        }
        Came::Died(why) => ai.wizard.message = Some(format!("The check stopped: {why}")),
        Came::Over => {}
    }
    true
}

fn take(w: &mut Wizard, found: Found, on_device: bool) {
    let Some(p) = w.provider else { return };
    match found {
        Found::Program { at, version } => {
            w.program.clone_from(&at);
            w.version.clone_from(&version);
            match at {
                Some(at) => {
                    let version = version.map(|v| format!(" {v}")).unwrap_or_default();
                    w.good = Some(format!("Found {}{version} at {at}.", p.label));
                }
                None => w.message = Some(format!("{} is not installed, or not where the app can see it.", p.label)),
            }
        }
        Found::SignedIn(account) => {
            if account.signed_in != Some(true) {
                w.message = Some("Not signed in yet.".into());
            } else if account.pays == Pays::Key {
                w.message = Some(way::by_a_key(p.label));
            } else {
                w.good = Some(way::signed_in(&account));
            }
            w.account = Some(account);
        }
        Found::Models(listed) if w.at() == SetupStep::Server => match listed {
            Ok(models) => {
                let models = providers::chat_models(&models);
                w.model = Field::new(models.first().cloned().unwrap_or_default());
                let good = if models.is_empty() {
                    helper::no_model(p, on_device)
                } else {
                    format!("Found the server: {} models.", models.len())
                };
                w.hold();
                w.good = Some(good);
                w.models = models;
                if !w.models.is_empty() {
                    next(w);
                }
            }
            Err(why) => {
                w.message = Some(
                    own_words(w, p, &why, on_device, "press Find it")
                        .unwrap_or_else(|| unreachable::say(w.address.text(), Some(&why.message), None)),
                );
            }
        },
        Found::Models(Ok(models)) => {
            let models = if p.wire == Wire::Anthropic { models } else { providers::chat_models(&models) };
            let preferred = w.prefer.clone().filter(|model| models.contains(model));
            let model = preferred.or_else(|| way::chosen(p, &models)).or_else(|| models.first().cloned());
            // With none to choose from, its name is the person's to type.
            w.picks |= model.is_none();
            w.model = Field::new(model.unwrap_or_default());
            w.hold();
            w.models = models;
            next(w);
        }
        Found::Models(Err(none)) => {
            let who = w.who(p);
            let again = std::mem::replace(&mut w.unreached, none.status.is_none());
            w.message = Some(way::refused(&who, none.status, again));
            w.aside = Some(if none.status.is_some() {
                format!("What came back: {}", none.message)
            } else {
                let base = if providers::typed_address(p) { w.address.text() } else { p.base_url.unwrap_or_default() };
                unreachable::key_tried(base, &none)
            });
        }
        Found::Tools(called) => {
            let model = w.model.text();
            match called {
                Ok(true) => w.good = Some(format!("{model} can call tools.")),
                Ok(false) => {
                    w.message = Some(format!(
                        "{model} answered, and did not use the tool this time. You can go on and talk to it. If it does not \
                         change a deck when you ask, choose another model."
                    ));
                }
                Err(none) => {
                    let own = own_words(w, p, &none, on_device, "try again");
                    if own.is_none() {
                        w.aside = Some(format!("What came back: {}", none.message));
                    }
                    let other = || format!("{} did not answer as {model}, so it was not tried.", w.who(p));
                    w.message = Some(own.unwrap_or_else(other));
                }
            }
        }
    }
}

/// Why a server of the person's own gave no answer, and what to do; none for any other service, and for what nobody knows.
fn own_words(w: &Wizard, p: &Provider, none: &NoList, on_device: bool, again: &str) -> Option<String> {
    if p.kind != ConnectKind::Local {
        return None;
    }
    let of = OwnServer {
        provider: p,
        url: w.address.text(),
        message: on_device && w.changes.is_none(),
        known: w.changes.is_some(),
        again,
    };
    Some(own_server::words(&own_server::of_no_list(none)?, &of, w.model.text()))
}

fn next(w: &mut Wizard) {
    let (steps, at) = (w.steps(), w.at());
    let here = steps.iter().position(|step| *step == at);
    if let Some(step) = here.and_then(|here| steps.get(here + 1)) {
        w.go(*step);
    }
}

/// A field of the setup's changed (`onChange`).
pub(super) fn written(ai: &mut AiState, app: &App, line: Line) {
    let w = &mut ai.wizard;
    let field = w.field(line);
    let text = field.text().to_string();
    // A whole sentence may be typed with the address in it, and is read as it is asked ([`helper::address`]).
    let sentence = line == Line::Address && on_device(app) && w.at() == SetupStep::Server;
    let kept: String = match line {
        Line::Key | Line::Address | Line::Model if !sentence => kotlin::trim(&text).to_string(),
        _ => text.clone(),
    };
    if kept != text {
        w.field_mut(line).cut_to(kept);
    }
    if line != Line::Label {
        // What was being looked for was for what the field said before.
        w.work = None;
    }
    match line {
        Line::Key => (w.held, w.key_for, w.gone) = (None, w.host(), false),
        Line::Address => {
            let address = w.address.text().to_string();
            let known = providers::COMPATIBLE_PRESETS.iter().find(|p| p.base_url == address);
            w.key_page = known.and_then(|p| p.key_page).map(str::to_string);
            w.opened = false;
            let let_go = w.moved();
            if w.at() == SetupStep::Key {
                offer_key(ai, app);
            }
            say_let_go(ai, let_go);
        }
        _ => {}
    }
}

/// Why a key given was let go, said unless one kept for the address stands in for it.
fn say_let_go(ai: &mut AiState, why: Option<String>) {
    if why.is_some() && ai.wizard.held.is_none() {
        ai.wizard.message = why;
    }
}

/// Enter in one of the setup's fields (`onSubmit`).
pub(super) fn entered_key(app: &mut App, line: Line) {
    match line {
        Line::Program | Line::Key => press(app, CHECK),
        _ => {}
    }
}

/// `rename(to)`: the assistant called `to` from now on, in what it says of itself too.
pub(super) fn rename(app: &mut App, to: &str) {
    let old = app.settings().ai.name.clone();
    let clean: String = kotlin::trim(to).chars().take(MOST).collect();
    let clean = if kotlin::is_blank(&clean) { persona::DEFAULT_NAME.to_string() } else { clean };
    if clean == old {
        return;
    }
    if let Some(root) = &app.folder {
        let path = format!("ai/{}", persona::FILE);
        let soul = root.read(&path).ok().and_then(|bytes| String::from_utf8(bytes).ok());
        let kept = soul.map(|soul| root.write(&path, persona::rename(&soul, &old, &clean).as_bytes()));
        if let Some(Err(why)) = kept {
            app.note(format!("What {old} knows of itself could not be written again: {why}"));
        }
    }
    app.update_settings(|s| s.ai.name.clone_from(&clean));
    app.with(|ai: &mut AiState, _| {
        if ai.session().is_some_and(|s| !s.turns.is_empty()) {
            ai.renamed = Some(clean);
        }
    });
}

/// A press on something of the setup's, by its name.
pub(super) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) {
    if name == EFFORT {
        app.menu = efforts(app, drawn.under_choice(EFFORT));
        return;
    }
    press(app, name);
}

fn press(app: &mut App, name: &str) {
    let number = |lead: &str| name.strip_prefix(lead).and_then(|at| at.parse::<usize>().ok());
    if let Some(line) = number(FIELD).and_then(|at| Line::ALL.get(at.checked_sub(1)?)) {
        app.with(|ai: &mut AiState, _| {
            if *line == Line::Key {
                // However it came to be empty, what is typed in it is never copied out.
                ai.wizard.key = std::mem::take(&mut ai.wizard.key).hidden();
            }
            // The address there was is written over, and not gone through with a finger.
            if *line == Line::Address && ai.wizard.changes.is_some() && ai.writing != Some(Writing::Setup(*line)) {
                ai.wizard.address.open_whole();
            }
            ai.writing = Some(Writing::Setup(*line));
        });
        return;
    }
    let was = app.held::<AiState>().map(|ai| (ai.wizard.at(), ai.wizard.saved));
    app.with(|ai: &mut AiState, _| ai.writing = None);
    match name {
        NOT_NOW | CLOSE => close(app),
        NEXT => forward(app),
        BACK => goes_back(app),
        ADD => open(app, true),
        CHECK => app.with(|ai: &mut AiState, app| match ai.wizard.at() {
            SetupStep::Install => look_for_program(ai, app),
            SetupStep::SignIn => ask_signed_in(ai, app),
            SetupStep::Key | SetupStep::Server => {
                if let Some(p) = ai.wizard.provider.filter(|_| ai.wizard.at() == SetupStep::Server && on_device(app)) {
                    // What they sent is read, and stands in the field as it is asked.
                    let whole = helper::address(ai.wizard.address.text(), p);
                    if whole != ai.wizard.address.text() {
                        ai.wizard.address = Field::new(&whole);
                        written(ai, app, Line::Address);
                    }
                    if !providers::plain_http_allowed(&whole) {
                        ai.wizard.message = Some(helper::NO_ADDRESS.to_string());
                        ai.wizard.good = None;
                        return;
                    }
                }
                list_models(ai, app);
            }
            _ => {}
        }),
        MESSAGE => {
            let message = app.held::<AiState>().and_then(|ai| ai.wizard.provider).and_then(helper::message);
            let asks = message.map(|text| Ask::Copy { text: text.to_string(), said: "Copied".to_string() });
            app.asked.extend(asks);
        }
        READS => app.with(|ai: &mut AiState, _| ai.wizard.reads = !ai.wizard.reads),
        TRY_TOOLS => app.with(|ai: &mut AiState, app| try_tools(ai, app)),
        TERMINAL => {
            // Whoever signs in now may be another: it is asked again.
            app.with(|ai: &mut AiState, _| (ai.wizard.account, ai.wizard.good) = (None, None));
            terminal(app);
        }
        GUIDE => {
            let docs = app.held::<AiState>().and_then(|ai| ai.wizard.provider).and_then(|p| p.docs);
            app.asked.extend(docs.map(|page| Ask::Browse(page.to_string())));
        }
        KEY_PAGE => {
            let page = app.with(|ai: &mut AiState, _| {
                ai.wizard.opened = ai.wizard.key_page.is_some();
                ai.wizard.key_page.clone()
            });
            app.asked.extend(page.map(Ask::Browse));
        }
        FROM_ENV => app.with(|ai: &mut AiState, _| {
            if let Some((_, value)) = in_environment(ai) {
                ai.wizard.held = Some(Key { value, from: None });
                ai.wizard.key_for = ai.wizard.host();
                ai.wizard.work = None;
            }
        }),
        SHOW => app.with(|ai: &mut AiState, _| {
            let w = &mut ai.wizard;
            w.shown = !w.shown;
            w.key.show(w.shown);
        }),
        PICKS => app.with(|ai: &mut AiState, _| {
            ai.wizard.picks = true;
            ai.wizard.go(SetupStep::Model);
        }),
        ANEW => app.with(|ai: &mut AiState, _| begin_anew(ai)),
        START => {
            connect(app);
        }
        SHOW_ME => {
            if connect(app) {
                demo::show(app, None);
            }
        }
        _ => pick(app, name),
    }
    let now = app.held::<AiState>().map(|ai| (ai.wizard.at(), ai.wizard.saved));
    if now != was {
        app.scrolls.remove(SCROLL);
        app.scrolls.remove(MODELS);
    }
}

/// `Next`.
fn forward(app: &mut App) {
    app.with(|ai: &mut AiState, app| {
        next(&mut ai.wizard);
        entered(ai, app);
    });
}

/// One of several, by its place.
fn pick(app: &mut App, name: &str) {
    let number = |lead: &str| name.strip_prefix(lead).and_then(|at| at.parse::<usize>().ok());
    if let Some(at) = number(STEP) {
        app.with(|ai: &mut AiState, app| {
            if let Some(step) = ai.wizard.steps().get(at).copied() {
                ai.wizard.go(step);
                entered(ai, app);
            }
        });
    } else if let Some(way) = number(KIND).and_then(|at| Way::ALL.get(at).copied()) {
        app.with(|ai: &mut AiState, app| {
            let w = &mut ai.wizard;
            (w.way, w.provider, w.picks) = (Some(way), None, false);
            if let [only] = way.providers()[..] {
                w.choose(only, on_device(app));
            }
            next(w);
            entered(ai, app);
        });
    } else if let Some(at) = number(PROVIDER) {
        app.with(|ai: &mut AiState, app| {
            let Some(p) = ai.wizard.way.and_then(|way| way.providers().get(at).copied()) else { return };
            ai.wizard.choose(p, on_device(app));
            next(&mut ai.wizard);
            entered(ai, app);
        });
    } else if let Some(at) = number(USE) {
        let id = app.settings().ai.connections.get(at).map(|c| c.id.clone());
        if let Some(id) = id {
            use_connection(app, &id);
            put_away(app);
        }
    } else if let Some(at) = number(MINE) {
        app.with(|ai: &mut AiState, app| fill_mine(ai, app, at));
    } else if let Some(preset) = number(PRESET).and_then(|at| providers::COMPATIBLE_PRESETS.get(at)) {
        app.with(|ai: &mut AiState, app| {
            let w = &mut ai.wizard;
            w.key_for = w.key_for.take().or_else(|| w.host());
            w.address = Field::new(preset.base_url);
            w.label = Field::new(preset.name);
            w.key_page = preset.key_page.map(str::to_string);
            (w.prefer, w.message, w.work) = (None, None, None);
            let let_go = w.moved();
            offer_key(ai, app);
            say_let_go(ai, let_go);
        });
    } else if let Some(at) = number(MODEL) {
        app.with(|ai: &mut AiState, _| {
            if let Some(model) = ai.wizard.offered().get(at).cloned() {
                ai.wizard.model = Field::new(model);
                ai.wizard.work = None;
            }
        });
    } else if let Some(at) = number(COPY) {
        copy(app, at);
    }
}

/// The person's own service, saved before: its address, its name, its model and its key.
fn fill_mine(ai: &mut AiState, app: &App, at: usize) {
    let Some(c) = saved_connections::presets(&app.settings().ai.connections).into_iter().nth(at) else { return };
    let kept = secret(ai.secrets.as_ref(), &c);
    let w = &mut ai.wizard;
    let address = saved_connections::address(c.base_url.as_deref());
    let known = providers::COMPATIBLE_PRESETS.iter().find(|p| saved_connections::address(Some(p.base_url)) == address);
    w.key_for = w.key_for.take().or_else(|| w.host());
    w.address = Field::new(c.base_url.clone().unwrap_or_default());
    w.label = Field::new(c.label.clone());
    w.key_page = known.and_then(|p| p.key_page).map(str::to_string);
    w.prefer = Some(c.model.clone()).filter(|model| !kotlin::is_blank(model));
    (w.message, w.work) = (None, None);
    let let_go = w.moved();
    if let Some(value) = kept {
        let from = if kotlin::is_blank(&c.label) { "it".to_string() } else { c.label };
        w.key = no_key();
        w.held = Some(Key { value, from: Some(from) });
    } else {
        offer_key(ai, app);
    }
    say_let_go(ai, let_go);
}

impl Wizard {
    /// The models to choose from: the provider's own list, else the ones the app knows it by.
    fn offered(&self) -> Vec<String> {
        if !self.models.is_empty() {
            return self.models.clone();
        }
        self.provider.map(|p| p.preset_models.iter().map(ToString::to_string).collect()).unwrap_or_default()
    }
}

/// A key where the provider's own tools look for one, and the name it is under.
fn in_environment(ai: &AiState) -> Option<(&'static str, String)> {
    let ways = ai.ways.as_ref()?;
    ai.wizard.provider?.env_vars.iter().find_map(|name| Some((*name, ways.env(name)?)))
}

/// The commands a step shows, each with Copy beside it.
fn commands(ai: &AiState, app: &App) -> Vec<String> {
    let Some(p) = ai.wizard.provider else { return Vec::new() };
    match ai.wizard.at() {
        SetupStep::Install => providers::install(p, os(ai, app)).iter().map(ToString::to_string).collect(),
        SetupStep::SignIn => providers::login(p).into_iter().map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

fn copy(app: &mut App, at: usize) {
    let command = app.held::<AiState>().and_then(|ai| commands(ai, app).get(at).cloned());
    let Some(text) = command else { return };
    app.asked.push(Ask::Copy { text, said: "Copied".to_string() });
    app.with(|ai: &mut AiState, _| ai.wizard.copied = Some(at));
}

/// A path as a command names it; none for one a terminal could read as more than a path, which the person types.
fn quoted(path: &str) -> Option<String> {
    if path.contains(['"', '\'', '`', '$', '%', '&', '|', ';', '<', '>', '^', '!', '\n', '\r']) {
        return None;
    }
    Some(if path.contains(' ') { format!("\"{path}\"") } else { path.to_string() })
}

/// The step before this one; from the first, the connections there are, or the conversation an address is asked for anew in.
fn goes_back(app: &mut App) {
    let left = app.held::<AiState>().is_some_and(|ai| ai.wizard.changes.is_some() && ai.wizard.back().is_none());
    if left {
        return put_away(app);
    }
    app.with(|ai: &mut AiState, app| {
        let configured = app.settings().ai.connection().is_some();
        let w = &mut ai.wizard;
        if let Some(to) = w.back() {
            w.go(to);
            entered(ai, app);
        } else {
            // With connections made, the way back from the start is to them.
            w.saved = configured;
        }
    });
}

/// A terminal opened with the step's command: the install, or the sign-in by where the program was found.
fn terminal(app: &mut App) {
    app.with(|ai: &mut AiState, app| {
        let Some(command) = commands(ai, app).into_iter().next() else { return };
        let w = &ai.wizard;
        let command = match (w.at(), w.provider.and_then(|p| p.program), &w.program) {
            (SetupStep::SignIn, Some(own), Some(at)) => quoted(at).map(|at| command.replacen(own, &at, 1)),
            _ => Some(command),
        };
        let opened = command.is_some_and(|c| ai.ways.as_ref().is_some_and(|ways| ways.open_terminal(&c)));
        if !opened {
            ai.wizard.message = Some("No terminal could be opened. Copy the command and run it in one.".to_string());
        }
    });
}

fn efforts(app: &App, at: (f32, f32)) -> Option<Menu> {
    let w = &app.held::<AiState>()?.wizard;
    let now = w.effort.clone();
    let all = std::iter::once("").chain(w.provider?.efforts.iter().copied());
    let rows = all.map(|effort| {
        let chosen = effort == now;
        Row::new(effort, effort_said(effort), move |app: &mut App| {
            app.with(|ai: &mut AiState, _| ai.wizard.effort = effort.to_string());
        })
        .chosen(chosen)
    });
    Some(Menu::new("ai-setup-effort", at, rows.collect()))
}

fn effort_said(effort: &str) -> String {
    let mut letters = effort.chars();
    match letters.next() {
        None => "Default".to_string(),
        Some(first) => format!("{}{}", kotlin::uppercase(&first.to_string()), letters.as_str()),
    }
}

/// `use(connectionId)`: answers go through it from now on, in a conversation of its own.
pub(super) fn use_connection(app: &mut App, id: &str) {
    if app.settings().ai.connection().is_some_and(|c| c.id == id) {
        return;
    }
    app.update_settings(|s| s.ai.active = Some(id.to_string()));
    app.with(|ai: &mut AiState, app| ai.new_chat(app));
}

/// `forget(connectionId)`: its key first and then the connection, so that no key is left which nothing names. A key that will
/// not go keeps the connection, and why is said; one that can never be opened again is nobody's to use, and holds nothing.
pub(super) fn forget(app: &mut App, id: &str) {
    let gone = app.with(|ai: &mut AiState, _| {
        let Some(secrets) = &ai.secrets else { return Ok(()) };
        secrets.remove(&secret_name(id)).or_else(|why| if secrets.lost() { Ok(()) } else { Err(why) })
    });
    if let Err(why) = gone {
        app.note(format!("The connection was kept, since its key could not be taken out: {why}"));
        return;
    }
    let used = app.settings().ai.connection().is_some_and(|c| c.id == id);
    app.update_settings(|s| s.ai.connections.retain(|c| c.id != id));
    for conversation in apart::on(app, id) {
        super::hands::stops_on(app, &conversation);
    }
    if used {
        app.with(|ai: &mut AiState, _| ai.stop());
    }
}

/// `DoneStep`'s `connect`: the connection saved with its key, and made the one in use. Whether it was: a key that cannot be
/// kept is said, and nothing is made without it.
fn connect(app: &mut App) -> bool {
    let made = app.with(|ai: &mut AiState, app| {
        let w = &ai.wizard;
        let p = w.provider?;
        let label = kotlin::trim(w.label.text());
        let mut made = AiConnection {
            label: if kotlin::is_blank(label) { p.label } else { label }.to_string(),
            model: w.model.text().to_string(),
            base_url: Some(w.address.text().to_string())
                .filter(|base| providers::typed_address(p) && !kotlin::is_blank(base)),
            program: w.program.clone(),
            id: format!("{}-{}", p.id, &new_id()[..6]),
            provider: p.id.to_string(),
            window: None,
            ceiling: open_ceiling(),
            advisor: String::new(),
        };
        // The same service, name and model set up again replaces its connection, never a twin.
        let connections = &app.settings().ai.connections;
        let changes = w.changes.as_ref().and_then(|id| connections.iter().find(|c| c.id == *id));
        if let Some(old) = changes.or_else(|| saved_connections::replaced(connections, &made)) {
            made = AiConnection {
                id: old.id.clone(),
                window: old.window,
                ceiling: old.ceiling.clone(),
                advisor: old.advisor.clone(),
                ..made
            };
        }
        let key = kotlin::trim(w.key()).to_string();
        if !key.is_empty()
            && let Err(why) = keep(ai, &made.id, &key)
        {
            ai.wizard.message = Some(why);
            return None;
        }
        Some((made, ai.wizard.effort.clone()))
    });
    let Some((made, effort)) = made else { return false };
    let writes = app.with(|ai: &mut AiState, _| ai.wizard.then_writes.take());
    let id = made.id.clone();
    app.update_settings(|s| {
        s.ai.effort = effort;
        s.ai.connections.retain(|c| c.id != made.id);
        s.ai.connections.push(made);
        s.ai.active = Some(id.clone());
    });
    app.with(|ai: &mut AiState, app| {
        ai.wizard = Wizard::default();
        ai.wizard_open = false;
        if ai.session().and_then(|s| s.connection.as_deref()) != Some(&id) {
            ai.new_chat(app);
        }
        ai.writing = Some(Writing::Box);
    });
    if writes.is_some() && writes == app.builder.deck_id {
        super::hands::write_guide(app);
    }
    true
}

/// The guide of the deck on the builder is written once the setup is through: it was asked for before anybody could.
pub(super) fn then_writes(app: &mut App) {
    let deck = app.builder.deck_id.clone();
    app.with(|ai: &mut AiState, _| ai.wizard.then_writes = deck);
}

impl AiState {
    /// Whether the setup holds a key, typed or in hand.
    #[must_use]
    pub fn setup_has_key(&self) -> bool {
        !self.wizard.key().is_empty()
    }
}

/// `TierCeiling()`: no limit of the connection's own.
fn open_ceiling() -> TierCeiling {
    let allow = || "allow".to_string();
    TierCeiling { write: allow(), outward: allow(), destructive: allow() }
}

/// The key put in the store, or why not in words.
fn keep(ai: &mut AiState, id: &str, key: &str) -> Result<(), String> {
    let Some(secrets) = &ai.secrets else {
        return Err(UNKEPT.to_string());
    };
    let kept = secrets.put(&secret_name(id), key);
    ai.wizard.lost = kept.is_err() && secrets.lost();
    kept.map_err(|why| if ai.wizard.lost { LOST.to_string() } else { format!("The key could not be kept: {why}") })
}

/// Said when the keys' file can never be opened again.
const LOST: &str = "The keys saved on this device can no longer be opened, so none of them can be used again, and this one cannot be \
                    kept beside them. Nothing has been written over. You can start the keys anew: the old ones are kept aside, \
                    and each connection, sync and the rest ask for theirs again.";

/// The keys begun anew, on the person's own press and never otherwise.
fn begin_anew(ai: &mut AiState) {
    let Some(secrets) = ai.secrets.clone().filter(|_| ai.wizard.lost) else { return };
    ai.wizard.message = None;
    match secrets.begin_anew() {
        Ok(()) => {
            ai.wizard.lost = false;
            ai.wizard.good = Some("The keys are started anew. Go on, and this one is kept.".to_string());
        }
        Err(why) => ai.wizard.message = Some(why),
    }
}

impl AiState {
    /// What the setup reaches the machine and the network by, and where keys are kept.
    pub fn reaches(&mut self, ways: Arc<dyn Ways>, secrets: Option<Secrets>) {
        self.ways = Some(ways);
        self.secrets = secrets;
    }

    /// The setup stood on the step called `step`, on a way in of `provider`'s, for a picture of it: nothing is looked for.
    pub fn stand_at(&mut self, step: SetupStep, provider: Option<&str>) {
        let w = &mut self.wizard;
        w.saved = false;
        if let Some(p) = providers::by_id(provider) {
            w.choose(p, false);
            w.picks = step == SetupStep::Model;
        }
        w.go(step);
    }
}
