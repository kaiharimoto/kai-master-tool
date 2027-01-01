//! Setup on opening (`start/StartScreen.kt`): the steps [`neue_core::start::start_steps`] says are due, everything to
//! someone new and only what arrived since to someone updating, one at a time over the whole window, each with its choice
//! made there and then. Skip never asks again; Later, and Esc and Back, puts the whole of it away until Settings shows it
//! again.
//!
//! The preview's versions are its own, so its steps arrive in versions of its own ([`arrived`]). The app itself goes on from the
//! Kotlin app's, and somebody who comes from an older one of those is offered what it brought since.

use neue_core::deck::play_choice::PlayChoice;
use neue_core::edition::SWITCHED;
use neue_core::kotlin;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::start::start_steps::{self as steps, StartState, StartStep};
use neue_core::stored::generated::{NeueTheme, StartPrefs};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::ai::{hands, hearing, voice};
use crate::art_library;
use crate::desk::Input;
use crate::legality;
use crate::lounge::center;
use crate::menus::Ask;
use crate::pages::{LoungeStep, SyncStep, devices};
use crate::parts::{self, Writing, Wrote};
use crate::rules;
use crate::shell::{After, App, Dialog, Drawn, Field, Held, PageId, Stands};
use crate::sound::Sound;
use crate::updates;

/// What it is told apart by among the dialogs; it is never drawn.
const TITLE: &str = "Setup";
/// The step's own box.
const BODY: &str = "scroll:dialog:start";
/// What is pressed on it.
const LATER: &str = "start:later";
const BACK: &str = "start:back";
const SKIP: &str = "start:skip";
const NEXT: &str = "start:next";
const PRIVACY: &str = "start:privacy";
const LOUNGE_STEPS: &str = "start:lounge:steps";
const PAST: &str = "start:past";
const FETCH: &str = "start:fetch";
const TYPES: &str = "start:types";
const IMPORT: &str = "start:import";
const PASTE: &str = "start:paste";
const BACKUP: &str = "start:backup";
const THEME: &str = "start:theme:";
const FOIL: &str = "start:foil:";
const PLAY: &str = "start:play:";
/// Ai set up, or turned off; Python allowed; the camera and the microphone as they are chosen.
const AI_ON: &str = "start:ai:on";
const AI_OFF: &str = "start:ai:off";
const PYTHON: &str = "start:python";
const RECORDS: &str = "start:record";
/// The same as Next, in a step's own words.
const NEXT_TOO: &str = "start:enough";
const ART_ALL: &str = "start:art:all";
const ART_NONE: &str = "start:art:none";
/// The Lounge's passcode kept as it is typed.
const KEEPS: &str = "start:lounge:keep";

/// How wide a window is that lists the steps beside the one in hand, in dp.
const WIDE: f32 = 840.0;
/// A card's foils (`Foils.all`), as each is kept and as it is called.
const FOILS: [(&str, &str); 3] = [("holo", "Holographic"), ("classic", "Classic"), ("off", "Off")];

/// The version that brought a step: the Kotlin app's in the app itself, `switched`, which its person last opened; the preview's own in
/// the preview.
fn arrived(step: StartStep, switched: bool, android: bool) -> &'static str {
    match step {
        step if switched && android => step.apk(),
        step if switched => step.desk(),
        StartStep::Look | StartStep::Play | StartStep::Decks => "0.0.0",
        StartStep::Sync
        | StartStep::Ai
        | StartStep::Voice
        | StartStep::World
        | StartStep::Record
        | StartStep::Lounge
        | StartStep::Seminar => "0.4.0",
        StartStep::Art => "0.5.0",
    }
}

/// What is set up here already (`startState`). A step whose part this kind of device never has is ready there, as Kotlin
/// says it: only a desk downloads a speech model, runs Python, opens a Lounge or records a seminar.
fn state(app: &App) -> StartState {
    let (settings, hand_held) = (app.settings(), app.android);
    let writes_out = hand_held || app.held::<Sound>().is_some_and(|sound| sound.writes_out(hearing::model(app)));
    StartState {
        has_decks: app.library.as_deref().is_some_and(|library| neue_store::decks::has_any(library).unwrap_or(false)),
        sync_on: settings.sync.service != "off",
        ai_enabled: settings.ai.enabled,
        ai_connected: settings.ai.connection().is_some(),
        art_settled: !settings.hd_art || art_library::told(app).is_some_and(|art| art.count.complete()),
        voice_ready: writes_out,
        world_ready: hand_held || settings.world.python,
        rules_chosen: settings.genesys || !kotlin::is_blank(&settings.legal_as_of),
        record_ready: !devices::can(app) || settings.record.chosen,
        lounge_ready: !center::available(app) || center::has_passcode(app),
        seminar_ready: writes_out,
    }
}

/// `StartPrefs()`.
fn nothing_seen() -> StartPrefs {
    neue_core::kotlinx::constant("{}")
}

/// `artUnanswered`: whether the step about every card's picture is still to be answered on this device. The setting is on from the
/// start, as it always was, so what tells a yes from a question nobody has answered is the step itself: while it is still to be
/// offered nothing is fetched, and leaving it in any way but by its yes turns the setting off. Whoever updates past it goes on.
pub fn art_unanswered(app: &App) -> bool {
    let settings = app.settings();
    if !settings.hd_art || settings.start.done.iter().any(|done| done == StartStep::Art.id()) {
        return false;
    }
    // Of the other steps nothing matters here, so nothing is asked of what they are about.
    let state = StartState {
        has_decks: false,
        sync_on: true,
        ai_enabled: false,
        ai_connected: false,
        art_settled: art_library::told(app).is_some_and(|art| art.count.complete()),
        voice_ready: true,
        world_ready: true,
        rules_chosen: true,
        record_ready: true,
        lounge_ready: true,
        seminar_ready: true,
    };
    let due =
        steps::pending_in(&app.version, &settings.start, &state, |step| Some(arrived(step, SWITCHED, app.android)));
    due.contains(&StartStep::Art)
}

/// `artPutOff`: the step left with no yes to it. One already agreed to goes on.
fn art_put_off(app: &mut App) {
    if art_unanswered(app) {
        app.update_settings(|s| s.hd_art = false);
    }
}

/// `offerStart(again)`: the steps that are due shown over the window; with none, this version is simply seen. `again`: every
/// step not settled, whatever was skipped before.
pub fn offer(app: &mut App, again: bool) {
    let (state, kept) = (state(app), if again { nothing_seen() } else { app.settings().start.clone() });
    // A version nobody could have written is no reason not to open.
    let due = steps::pending_in(&app.version, &kept, &state, |step| Some(arrived(step, SWITCHED, app.android)));
    if due.is_empty() {
        seen(app);
    } else {
        show(app, due, 0);
    }
}

/// `steps` shown, the one at `at` in hand, whatever is settled: as a picture and a test ask for it.
pub fn show(app: &mut App, steps: Vec<StartStep>, at: usize) {
    if open(app) || steps.is_empty() {
        return;
    }
    let fresh = steps::is_new(&app.settings().start, &state(app));
    let cap = app.settings().genesys_cap.to_string();
    let at = at.min(steps.len() - 1);
    let mut setup = Setup {
        steps,
        at,
        fresh,
        past: false,
        cap,
        writing: None,
        sync: SyncStep::default(),
        lounge: LoungeStep::default(),
        camera: None,
    };
    setup.meets(app);
    app.open_dialog(setup);
}

/// Whether it is up, or waits under Ai's own setup.
pub fn open(app: &App) -> bool {
    app.dialog_is::<Setup>() || app.held::<Waits>().is_some_and(|waits| waits.0.is_some())
}

/// A backup was put back while the setup is open: what it answered is asked no more, and the next step that is still due is in hand (B1893).
pub(crate) fn brought(app: &mut App) {
    let now = state(app);
    if !now.has_decks || !app.dialog_is::<Setup>() {
        return;
    }
    for step in [StartStep::Look, StartStep::Play, StartStep::Decks] {
        mark_done(app, step);
    }
    let due = steps::pending_in(
        &app.version,
        &StartPrefs { seen: String::new(), ..app.settings().start.clone() },
        &now,
        |step| Some(arrived(step, SWITCHED, app.android)),
    );
    app.with_top(|setup: &mut Setup, app| {
        let (at, here) = (setup.at, setup.step());
        let mut place = 0;
        setup.steps.retain(|step| {
            place += 1;
            place <= at || *step == here || due.contains(step)
        });
        if [StartStep::Look, StartStep::Play, StartStep::Decks].contains(&here) && setup.at + 1 < setup.steps.len() {
            setup.at += 1;
            setup.meets(app);
            app.turned_a_step();
        }
    });
}

/// The setup while Ai's own, which was begun from it, has the window: the next of its steps is there once that is done.
#[derive(Default)]
struct Waits(Option<Setup>);

impl Held for Waits {
    fn make(_: &App) -> Self {
        Waits::default()
    }
}

/// After an input: the setup back, once Ai's has the window no more. Whether it came.
pub(crate) fn follow(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    if hands::setting_up(app) || app.held::<Waits>().is_none_or(|waits| waits.0.is_none()) {
        return false;
    }
    if let Some(setup) = app.with(|waits: &mut Waits, _| waits.0.take()) {
        app.scrolls.remove(BODY);
        app.open_dialog(setup);
    }
    true
}

/// This version counts as seen from now on, unless a newer one was here.
fn seen(app: &mut App) {
    let version = steps::seen(&app.settings().start.seen, &app.version);
    if app.settings().start.seen != version {
        app.update_settings(|s| s.start.seen = version);
    }
}

/// `step` is never offered again.
fn mark_done(app: &mut App, step: StartStep) {
    if !app.settings().start.done.iter().any(|done| done == step.id()) {
        app.update_settings(|s| s.start.done.push(step.id().to_string()));
    }
}

/// The setup.
struct Setup {
    /// The steps offered, and the one in hand.
    steps: Vec<StartStep>,
    at: usize,
    /// Whether this is someone new.
    fresh: bool,
    /// Whether Legality is to open once it is over (`afterStart`).
    past: bool,
    /// The Genesys cap as it is typed.
    cap: String,
    writing: Option<Writing>,
    /// What is written in Device sync's settings.
    sync: SyncStep,
    /// What is written in the Lounge's step.
    lounge: LoungeStep,
    /// The camera's step, while it is in hand.
    camera: Option<devices::Step>,
}

/// A step's words in the list beside it, and over it.
fn said(step: StartStep, name: &str) -> (String, String) {
    let (short, title) = match step {
        StartStep::Look => ("Light or dark", "Light or dark"),
        StartStep::Play => ("What you play", "What do you play?"),
        StartStep::Decks => ("Your decks", "Bring your decks"),
        StartStep::Sync => ("Every device", "Your decks on every device"),
        StartStep::Ai => return (name.to_string(), format!("Meet {name}")),
        StartStep::Art => ("Offline art", "Every card's picture, offline"),
        StartStep::Voice => ("Keys and voice", "Duel by keys and voice"),
        StartStep::World => return ("Ai World".into(), format!("{name}'s own computer")),
        StartStep::Record => ("Camera", "Record deck profiles with your camera"),
        StartStep::Lounge => ("The Lounge", "Duel friends from their browsers"),
        StartStep::Seminar => return ("Seminars".into(), format!("Teach {name} in a seminar")),
    };
    (short.into(), title.into())
}

impl Setup {
    /// What is left of it where it was.
    fn nothing() -> Self {
        Setup {
            steps: vec![StartStep::Look],
            at: 0,
            fresh: false,
            past: false,
            cap: String::new(),
            writing: None,
            sync: SyncStep::default(),
            lounge: LoungeStep::default(),
            camera: None,
        }
    }

    fn step(&self) -> StartStep {
        self.steps[self.at]
    }

    /// The step in hand met, with nothing written in it yet: only the camera's has anything to look for.
    fn meets(&mut self, app: &mut App) {
        // Each step is met from its top, whatever the one before was scrolled to.
        app.scrolls.remove(BODY);
        (self.sync, self.lounge) = (SyncStep::default(), LoungeStep::default());
        self.camera = (self.step() == StartStep::Record).then(|| devices::Step::new(app));
    }

    /// `next(done)`: the step marked done and the next taken up; after the last, the
    /// setup is over.
    fn next(&mut self, app: &mut App) -> After {
        self.writing = None;
        let step = self.step();
        if step == StartStep::Art {
            art_put_off(app);
        }
        mark_done(app, step);
        if self.at + 1 < self.steps.len() {
            self.at += 1;
            self.meets(app);
            app.turned_a_step();
            return After::Stays;
        }
        self.over(app);
        After::Closes
    }

    /// `startEnded()`: what was asked for from inside it opens on the builder.
    fn over(&self, app: &mut App) {
        art_put_off(app);
        seen(app);
        if self.past {
            app.go(PageId::Builder, Some(legality::TITLE.to_string()));
        }
    }

    /// The cap's field, once the keys did something to it.
    fn took(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else {
            return match self.step() {
                StartStep::Sync => self.sync.takes(app, input),
                StartStep::Lounge => self.lounge.takes(app, input),
                _ => false,
            };
        };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => self.cap = legality::cap_typed(app, writing),
        }
        true
    }
}

/// How it is drawn: the kit, the app and the setup.
struct Sheet<'a> {
    kit: &'a Kit,
    app: &'a App,
    setup: &'a Setup,
    wide: bool,
    /// How wide the step's own column is, in pixels.
    column: i32,
}

impl Sheet<'_> {
    fn px(&self, dp: f32) -> i32 {
        self.kit.px(dp)
    }

    fn ink(&self, words: &str) -> Node {
        self.kit.words(words, false, false)
    }

    fn quiet(&self, words: &str) -> Node {
        self.kit.words(words, false, true)
    }

    fn column(&self, apart: f32, children: Vec<Node>) -> Node {
        Node::column(self.px(apart), Bias::START, children)
    }

    /// Actions side by side from the edge the words stand on.
    fn actions(&self, actions: Vec<Node>) -> Node {
        Node::row(self.px(8.0), Bias::START, actions).outside(vec![self.kit.flush_start()])
    }

    fn action(&self, name: &str, words: &str, goes: bool) -> Node {
        self.kit.action(words, ActionStyle { goes, ..ActionStyle::default() }).pressing(Press::new(name))
    }

    /// One of several words under what they are for (`Labelled` over `Choice.row`), each called `prefix` and its place.
    fn choice(&self, label: &str, prefix: &str, words: &[&str], chosen: Option<usize>) -> Node {
        let one = |(at, word): (usize, &&str)| {
            let on = chosen == Some(at);
            let press = Press::new(format!("{prefix}{at}"));
            self.kit.chosen_word(word, on, on).pressing(press)
        };
        let row = Node::row(0, Bias::CENTER, words.iter().enumerate().map(one).collect());
        let name = format!("scroll:dialog:across:{prefix}");
        let row = row.outside(vec![Modifier::HorizontalScrolled(self.app.scrolled(&name))]).named(name);
        self.column(6.0, vec![self.kit.label(label, false), row])
    }

    /// The whole of it, over the window.
    fn whole(&self) -> Node {
        let (kit, setup, grid) = (self.kit, self.setup, tokens().grid);
        let head = if setup.fresh {
            "Welcome to Neue Master Tool".to_string()
        } else {
            format!("New since you last opened it \u{b7} {}", self.app.version)
        };
        let start = if self.wide { 24.0 } else { 16.0 };
        // Weighted, so Later always has its width.
        let head = Node::row(
            self.px(12.0),
            Bias::CENTER,
            vec![kit.label(&head, false).weighted(1.0, true), self.action(LATER, "Later", false)],
        );
        let head = head.outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(self.px(48.0)),
            Modifier::Padding(self.px(start), 0, self.px(12.0), 0),
        ]);
        let mut across = Vec::new();
        if self.wide {
            across.push(self.list());
            across.push(Node::space().outside(vec![Modifier::Width(self.px(grid.gutter as f32))]));
        }
        let step = Node::stack((Bias::CENTER, Bias::START), vec![self.in_hand()])
            .outside(vec![Modifier::FillMaxHeight, Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(BODY))]);
        across.push(step.named(BODY).weighted(1.0, true));
        let across = Node::row(0, Bias::START, across).with(Modifier::FillMaxWidth);
        Node::column(0, Bias::START, vec![head, across.weighted(1.0, true)]).with(Modifier::FillMaxSize)
    }

    /// The steps, the one in hand in medium, those done in ink and those to come quiet.
    fn list(&self) -> Node {
        let (kit, setup) = (self.kit, self.setup);
        let heading = kit.label(if setup.fresh { "Setting up" } else { "To set up" }, true);
        let mut rows = vec![heading.outside(vec![Modifier::Padding(0, 0, 0, self.px(8.0))])];
        for (i, step) in setup.steps.iter().enumerate() {
            let (current, quiet) = (i == setup.at, i > setup.at);
            let words = said(*step, &self.app.settings().ai.name).0;
            let row = vec![kit.label(&format!("{:02}", i + 1), quiet), kit.words(&words, current, quiet)];
            let unit = self.px(tokens().grid.unit as f32);
            rows.push(
                Node::row(self.px(12.0), Bias::CENTER, row)
                    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, unit, 0, unit)]),
            );
        }
        let pad = self.px(24.0);
        // A list to be gone into: what the step in hand asks is said first, and not all there are.
        self.column(2.0, rows).is(Is::a(What::List).called("The steps")).outside(vec![
            Modifier::Width(self.px(300.0)),
            Modifier::FillMaxHeight,
            Modifier::Padding(pad, pad, pad, pad),
        ])
    }

    /// The step in hand: which of how many, what it asks, its choice, and the way on.
    fn in_hand(&self) -> Node {
        let (kit, setup, grid) = (self.kit, self.setup, tokens().grid);
        let title =
            |words: &str, lines: usize| kit.nu_text(words, Role::Title, kit.colors.ink, Some(lines), TextAlign::Left);
        let heading = Is::a(What::Heading);
        let mut parts = vec![kit.label(&format!("{} of {}", setup.at + 1, setup.steps.len()), true)];
        if setup.fresh && setup.at == 0 {
            parts.push(kit.title("Welcome.", false));
            parts.push(self.ink("A few choices before you start. Each one can be changed later in Settings."));
            parts.push(self.quiet(
                "Neue gets its cards and their pictures from YGOPRODeck, card dates and banlists from Yugipedia, and news of \
                 updates from GitHub. These requests don't include your name or your deck lists, but YGOPRODeck can tell which \
                 cards you looked at.",
            ));
            parts.push(self.actions(vec![self.action(PRIVACY, "Privacy", true)]));
        }
        parts.push(title(&said(setup.step(), &self.app.settings().ai.name).1, 3).is(heading));
        parts.push(self.body(setup.step()));
        let mut ways = Vec::new();
        if setup.at > 0 {
            ways.push(self.action(BACK, "Back", false).outside(vec![kit.flush_start()]));
        }
        ways.push(Node::space().weighted(1.0, true));
        if setup.step() != StartStep::Look {
            ways.push(self.action(SKIP, "Skip", false));
        }
        let last = setup.at + 1 == setup.steps.len();
        let on = ActionStyle { primary: true, goes: !last, ..ActionStyle::default() };
        ways.push(kit.action(if last { "Done" } else { "Next" }, on).pressing(Press::new(NEXT)));
        let ways = Node::row(self.px(8.0), Bias::CENTER, ways);
        parts.push(ways.outside(vec![Modifier::Padding(0, self.px(grid.line as f32 / 2.0), 0, 0)]));
        let (across, down) = if self.wide { (48.0, 48.0) } else { (16.0, 24.0) };
        self.column(20.0, parts).outside(vec![
            Modifier::WidthIn(0, self.px(600.0)),
            Modifier::FillMaxWidth,
            Modifier::Padding(self.px(across), self.px(down), self.px(across), self.px(down)),
        ])
    }

    /// What a step says and what is chosen in it (`Body`).
    fn body(&self, step: StartStep) -> Node {
        match step {
            StartStep::Look => self.look(),
            StartStep::Play => self.play(),
            StartStep::Decks => {
                let scans = if self.app.android { ", or scan a deck's QR code from Import." } else { "." };
                self.column(
                    16.0,
                    vec![
                        self.ink(
                            "Had Neue on another device? There: Settings, Backups & restore, Export. Here, open that file, and \
                             everything is as it was.",
                        ),
                        self.actions(vec![self.action(BACKUP, "Open a backup", false)]),
                        self.ink(&format!(
                            "Open a .ydk or .ydkx file from EDOPro, Master Duel exporters or YGOPRODeck{scans}"
                        )),
                        self.ink("Does your other device sync? Set up sync next, and your decks arrive by themselves."),
                        self.ink("Or copy a deck's ydke code or its list of cards anywhere, and paste it here."),
                        self.actions(vec![
                            self.action(IMPORT, "Import a deck file", false),
                            self.action(PASTE, "Paste a deck", false),
                        ]),
                    ],
                )
            }
            // As wide as the step's own column.
            StartStep::Sync => self.setup.sync.draw(self.kit, self.app, self.px(600.0)),
            StartStep::Ai => self.assistant(),
            StartStep::World => self.world(),
            StartStep::Record => self.record(),
            StartStep::Voice | StartStep::Seminar => self.speech(step),
            StartStep::Art => {
                let mut said = self.told(step);
                said.push(self.actions(vec![
                    self.action(ART_ALL, "Download them", false),
                    self.action(ART_NONE, "Not on this device", false),
                ]));
                self.column(16.0, said)
            }
            StartStep::Lounge => self.lounge(),
        }
    }

    /// Command mode, by typing and by voice, or a seminar: each with the speech model it is spoken with.
    fn speech(&self, step: StartStep) -> Node {
        let seminar = step == StartStep::Seminar;
        let mut parts = self.told(step);
        let what = if seminar { "Your voice is" } else { "Your words are" };
        parts.push(self.ink(&format!(
            "{what} written out on this computer, never sent anywhere. That needs a speech model, downloaded once."
        )));
        parts.push(voice::choice(self.kit, self.app));
        parts.push(self.actions(vec![
            self.action(FETCH, &voice::download(self.app), false),
            self.action(TYPES, if seminar { "Later" } else { "Typing is enough" }, false),
        ]));
        let then = if seminar {
            let name = &self.app.settings().ai.name;
            format!(
                "Record one from the palette or {name}'s panel; {} has the rest.",
                crate::places::to(SettingsTopic::Teaching, Some("Seminars"), "Assistant \u{203a} Seminars")
            )
        } else {
            "Fast is best for short commands. If you skip this, the app asks again when you first hold M.".to_string()
        };
        parts.push(self.quiet(&then));
        self.column(16.0, parts)
    }

    fn look(&self) -> Node {
        let settings = self.app.settings();
        let theme = usize::from(settings.theme != NeueTheme::Paper);
        let foil = FOILS.iter().position(|(id, _)| *id == settings.foil);
        self.column(
            16.0,
            vec![
                self.ink("Neue is drawn in two colours, black on white. Dark turns it over for a dark room."),
                self.choice("Theme", THEME, &["Light", "Dark"], Some(theme)),
                self.choice("Foil", FOIL, &FOILS.map(|(_, said)| said), foil),
                self.quiet("The foil is the light on a card's face; it follows the pointer, or the tilt of a phone."),
            ],
        )
    }

    fn play(&self) -> Node {
        let (app, kit) = (self.app, self.kit);
        let play = rules::played(app);
        let chosen = PlayChoice::ENTRIES.iter().position(|choice| *choice == play);
        let words = match play {
            PlayChoice::Tcg => "The TCG's Forbidden & Limited List, and the cards released in the TCG.",
            PlayChoice::Ocg => "The OCG's Forbidden & Limited List, and the cards released in the OCG.",
            PlayChoice::Genesys => {
                "Konami's points format: no Forbidden & Limited List, TCG cards, no Link or Pendulum monsters, and the \
                 whole deck's points under a cap. Each card's points stand in its corner."
            }
        };
        let mut parts = vec![
            self.ink(
                "The deck is checked against it as you build: which cards are out, and how many of each you may play.",
            ),
            self.choice("Play", PLAY, &PlayChoice::ENTRIES.map(PlayChoice::label), chosen),
            self.quiet(words),
        ];
        if play == PlayChoice::Genesys {
            let (said, caret) = parts::written(self.setup.writing.as_ref(), legality::CAP, &self.setup.cap);
            parts.push(self.column(6.0, vec![legality::cap_head(kit), legality::cap_field(kit, said, caret)]));
        }
        let legality = if app.builder.form.phone() {
            "the line under the deck's name, or More \u{203a} Legality."
        } else {
            "\u{201c}Legal in \u{2026}\u{201d} beside the deck's name, or press I."
        };
        parts.push(self.column(
            6.0,
            vec![
                self.action(PAST, "Check against a past list", true).outside(vec![kit.flush_start()]),
                self.quiet(&format!(
                    "Any day's list since 2002 is in Legality: {legality} It opens when you finish here."
                )),
            ],
        ));
        self.column(16.0, parts)
    }

    fn assistant(&self) -> Node {
        self.column(
            16.0,
            vec![
                self.ink(
                    "An assistant in the app that can do what you can: build and tune decks, read the latest tournament \
                     results, plan your siding, write a guide to your deck. It thinks with a model you connect: your Claude \
                     or ChatGPT plan, an API key, or one on your own computer.",
                ),
                self.actions(vec![
                    self.action(AI_ON, "Set it up", true),
                    self.action(AI_OFF, "Turn it off", false),
                ]),
                self.quiet(&format!("Off hides every trace of it. {} turns it back on.", crate::places::to(SettingsTopic::Connections, None, "Assistant"))),
            ],
        )
    }

    fn world(&self) -> Node {
        let name = &self.app.settings().ai.name;
        self.column(
            16.0,
            vec![
                self.ink(&format!(
                    "Ai World (Ctrl 8) is a small computer of {name}'s own: it writes code, runs it and pins what it finds \
                     \u{2014} odds, simulations, card webs, charts \u{2014} and you watch every keystroke, run and thought as \
                     it works."
                )),
                self.ink(&format!(
                    "JavaScript always runs there, shut away from your files and the network. Python runs too if you allow \
                     it, with numpy and matplotlib if you have them \u{2014} but Python runs as you, with your permissions, \
                     so only allow it if you are happy for {name}'s code to run on this computer."
                )),
                self.actions(vec![
                    self.action(PYTHON, "Allow Python", false),
                    self.action(NEXT_TOO, "JavaScript is enough", false),
                ]),
                self.quiet(&format!("Change it any time in {}.", crate::places::to(SettingsTopic::Runs, Some("Python in Ai World"), "Runs & usage"))),
            ],
        )
    }

    fn record(&self) -> Node {
        let here = if self.app.android { "device" } else { "computer" };
        self.column(
            16.0,
            vec![
                self.ink(
                    "Present (Ctrl 6) records deck profiles for YouTube: present your slides, and your camera, your voice \
                     and every click are recorded; then the video is made from them, the slides drawn to the pixel with you \
                     in the camera's zone.",
                ),
                devices::Step::draw(self.kit, self.app, self.column),
                self.actions(vec![
                    self.action(RECORDS, "These are the ones", false),
                    self.action(NEXT_TOO, "Later", false),
                ]),
                self.quiet(&format!(
                    "Change them any time: Ways to present\u{2026} \u{203a} Camera and microphone. Takes stay on this {here}."
                )),
            ],
        )
    }

    /// The Lounge: a passcode is all it needs to open; the address and the tunnel are Settings'.
    fn lounge(&self) -> Node {
        let step = &self.setup.lounge;
        let mut parts = self.told(StartStep::Lounge);
        parts.extend(step.draw(self.kit, self.app));
        let empty = !step.typed(self.app);
        let keep = ActionStyle { disabled: empty, ..ActionStyle::default() };
        let press = Press::new(KEEPS).unless(empty, Some("Type a passcode first"));
        parts.push(self.actions(vec![
            self.kit.action("Keep this passcode", keep).pressing(press),
            self.action(NEXT_TOO, "Later", false),
        ]));
        let place = crate::places::to(SettingsTopic::Lounge, None, "Lounge hosting");
        parts.push(self.quiet(&format!(
            "The address friends open and Cloudflare's tunnel are in {place}. Open the Lounge from Duel \u{203a} New duel \
             \u{203a} The Lounge.",
        )));
        parts.push(self.actions(vec![self.action(LOUNGE_STEPS, "The steps, one by one", true)]));
        self.column(16.0, parts)
    }

    /// What some of the steps begin with.
    fn told(&self, step: StartStep) -> Vec<Node> {
        let name = &self.app.settings().ai.name;
        let words: Vec<String> = match step {
            StartStep::Look
            | StartStep::Play
            | StartStep::Decks
            | StartStep::Sync
            | StartStep::Ai
            | StartStep::World
            | StartStep::Record => Vec::new(),
            StartStep::Art => vec![format!(
                "Every card's full-size picture, about 2 GB, downloaded in the background while you work \u{2014} so cards \
                 stay sharp at an event with no signal.{}",
                if self.app.android { " On a phone or tablet it waits for Wi-Fi." } else { "" }
            )],
            StartStep::Voice => vec![
                "Play a whole duel without the mouse. Type a move on the command line \u{2014} \"summon h2 to m3\" \u{2014} \
                 or hold M and say it, and let go: the move is shown on the table, and Enter (or saying \"yes\") makes it."
                    .into(),
            ],
            StartStep::Lounge => vec![
                "Friends open an address in their browser, type a passcode you give them, and sit down at your tables: \
                 rooms to play or watch in, their decks kept here, Neue's own duel table. Everything runs on this \
                 computer."
                    .into(),
            ],
            StartStep::Seminar => vec![format!(
                "Teach {name} a deck the way you would teach a friend: talk through your card choices in the builder, \
                 then play test hands on the Duel page. The app writes down everything you do and say on one clock, so \
                 {name} can learn what the deck is trying to do from your own words."
            )],
        };
        words.iter().map(|words| self.ink(words)).collect()
    }
}

/// The place of the choice `name` is, among those called `prefix` and their place.
fn at(name: &str, prefix: &str) -> Option<usize> {
    name.strip_prefix(prefix).and_then(|at| at.parse().ok())
}

impl Dialog for Setup {
    fn title(&self, _app: &App) -> String {
        TITLE.into()
    }

    fn stands(&self) -> Stands {
        Stands::Whole
    }

    fn sets_up(&self) -> bool {
        true
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let wide = room as f32 / kit.density >= WIDE;
        let beside = if wide { kit.px(300.0) + kit.px(tokens().grid.gutter as f32) } else { 0 };
        let around = 2 * kit.px(if wide { 48.0 } else { 16.0 });
        let column = (room - beside).min(kit.px(600.0)) - around;
        Some(Sheet { kit, app, setup: self, wide, column }.whole())
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        if self.camera.is_some() && devices::Step::chose(app, drawn, name) {
            return After::Stays;
        }
        self.chose(app, name)
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        if self.step() == StartStep::Sync && self.sync.chose(app, name) {
            return After::Stays;
        }
        if self.step() == StartStep::Lounge && self.lounge.chose(app, name) {
            return After::Stays;
        }
        if let Some(theme) = at(name, THEME) {
            let theme = if theme == 0 { NeueTheme::Paper } else { NeueTheme::Ink };
            if app.settings().theme != theme {
                app.update_settings(|s| s.theme = theme);
            }
        } else if let Some((id, _)) = at(name, FOIL).and_then(|at| FOILS.get(at)) {
            if app.settings().foil != *id {
                app.update_settings(|s| s.foil = (*id).to_string());
            }
        } else if let Some(choice) = at(name, PLAY).and_then(|at| PlayChoice::ENTRIES.get(at)) {
            if rules::played(app) != *choice {
                rules::play(app, *choice);
            }
        } else {
            match name {
                LATER => {
                    self.over(app);
                    return After::Closes;
                }
                BACK => {
                    self.at = self.at.saturating_sub(1);
                    self.meets(app);
                    app.turned_a_step();
                }
                // A passcode typed is kept by Next as by its own word, and never let go of unsaid (B756).
                NEXT if self.lounge.typed(app) && !self.lounge.keeps(app) => {}
                SKIP | NEXT | NEXT_TOO | TYPES => return self.next(app),
                AI_ON => {
                    let then = self.next(app);
                    hands::set_open(app, true);
                    if matches!(then, After::Closes) || !hands::setting_up(app) {
                        return then;
                    }
                    // Its next step waits under Ai's own setup, which has the window and the keys.
                    let waits = std::mem::replace(self, Setup::nothing());
                    app.with(|own: &mut Waits, _| own.0 = Some(waits));
                    return After::Closes;
                }
                PRIVACY => updates::privacy(app),
                LOUNGE_STEPS => updates::lounge_steps(app),
                AI_OFF => {
                    hands::enable(app, false);
                    return self.next(app);
                }
                PYTHON => {
                    app.update_settings(|s| s.world.python = true);
                    return self.next(app);
                }
                RECORDS => {
                    devices::Step::keeps(app);
                    return self.next(app);
                }
                PAST => {
                    self.past = true;
                    return self.next(app);
                }
                IMPORT => app.asked.push(Ask::ImportFile),
                PASTE => app.asked.push(Ask::PasteDeck),
                BACKUP => app.asked.push(Ask::ChooseBackup),
                FETCH => {
                    hearing::fetch(app, true);
                    return self.next(app);
                }
                KEEPS => {
                    if self.lounge.keeps(app) {
                        return self.next(app);
                    }
                }
                ART_ALL => {
                    // The yes first: nothing is fetched while the step is not answered (`artAgreed`).
                    mark_done(app, StartStep::Art);
                    art_library::download_all(app);
                    return self.next(app);
                }
                ART_NONE => {
                    app.update_settings(|s| s.hd_art = false);
                    return self.next(app);
                }
                legality::CAP => self.writing = Some(Writing::new(legality::CAP, &self.cap, false)),
                _ => _ = voice::chose(app, name),
            }
        }
        After::Stays
    }

    /// Esc, Back, or a page turned to: Later.
    fn put_away(&mut self, app: &mut App) {
        self.over(app);
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.took(app, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.took(app, &Input::Key(key, false, false, false))
    }

    /// A deck pasted is brought in from any step with no field of its own in hand.
    fn pastes(&mut self, app: &mut App) -> bool {
        app.asked.push(Ask::PasteDeck);
        true
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.took(app, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change) || self.sync.edits(change) || self.lounge.edits(change)
    }

    fn field(&self) -> Option<&str> {
        self.writing
            .as_ref()
            .map(|writing| writing.field.text())
            .or_else(|| self.sync.field())
            .or_else(|| self.lounge.field())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody who comes from the Kotlin app is offered what it brought after the version they had, by their kind of device; whoever
    /// had its last one, nothing.
    #[test]
    fn whoever_comes_from_an_older_app_is_offered_what_it_brought_since() {
        let waits =
            StartState { record_ready: false, lounge_ready: false, seminar_ready: false, ..StartState::default() };
        let state = StartState { has_decks: true, ..waits };
        let due = |seen: &str, switched: bool, android: bool| {
            let kept = StartPrefs { seen: seen.into(), ..nothing_seen() };
            steps::pending_in("2.0.0", &kept, &state, |step| Some(arrived(step, switched, android)))
        };
        assert!(due("1.3.9", true, false).is_empty());
        assert_eq!(due("1.2.13", true, false), [StartStep::Seminar]);
        assert_eq!(due("1.1.44", true, false), [StartStep::Lounge, StartStep::Seminar]);
        assert!(due("1.4.99", true, true).is_empty());
        assert_eq!(due("1.4.75", true, true), [StartStep::Record, StartStep::Seminar]);
        assert_eq!(due("0.4.0", false, false), [StartStep::Art], "the preview goes by its own");
    }
}
