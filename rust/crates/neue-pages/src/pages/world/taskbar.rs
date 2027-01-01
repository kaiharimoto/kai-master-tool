//! The taskbar (`Taskbar.kt`, `docs/world/DESKTOP.md` §2.2), on the page's own ground: Apps, the pinned apps and every open one
//! by name, then the run under way with Stop, the notices, the clock, and Ai's cell with its line and, while it works, Follow
//! and Skip.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::world::desk::app_ref::AppRef;
use neue_core::world::desk::avatar_status::CAPTION_DESK;
use neue_core::world::world::AI;
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::view::{View, key_of, taskbar_height};
use super::{AI_CELL, APPS, CELL, FOLLOW, HOME, NOTICES, RAN, SKIP, STOP};
use crate::ai::face;
use crate::parts;
use crate::shell::{App, Row, keys};
use crate::world::{Worlds, on_worlds};

/// The widest an app's name stands, dp; a longer one ends in `…` and is whole in its tip.
const NAME_MOST: f32 = 160.0;

/// The taskbar's clock (`Clock`): the time, and while Ai works the turn's own, `07:48 · 0:42`.
pub fn clock_words(time: &str, turn: Option<i64>) -> String {
    let Some(turn) = turn else { return time.to_string() };
    let s = turn.max(0) / 1_000;
    format!("{time} \u{b7} {}:{:02}", s / 60, s % 60)
}

/// The box the apps' cells run in.
const CELLS: &str = "scroll:across:world:cells";
/// The taskbar's width, in dp, from which Ai's cell is as wide while it says little as while it says much.
const WHOLE: f32 = 1000.0;
/// How wide, dp, it is for Ai's line to have room in it at all.
const CROWDED: f32 = 480.0;

/// How long a run has been going, in tenths of a second.
pub fn run_words(ms: i64) -> String {
    format!("{}.{} s", ms / 1_000, ms % 1_000 / 100)
}

/// The apps on the taskbar: the pinned, then every open one that is not, in the order they opened.
pub fn cells(pinned: &[String], opening: &[String], open: &[String]) -> Vec<String> {
    let mut cells: Vec<String> = Vec::new();
    let opened = opening.iter().filter(|a| open.contains(a));
    for app in pinned.iter().chain(opened).chain(open.iter().filter(|a| !opening.contains(a))) {
        if !cells.contains(app) {
            cells.push(app.clone());
        }
    }
    cells
}

impl View<'_> {
    /// The taskbar, `width` pixels wide.
    pub(super) fn taskbar(&self, width: i32) -> Node {
        let (desk, prefs) = (&self.worlds.desk, &self.app.settings().world);
        let tall = self.px(taskbar_height(self.finger()));
        let caption = if desk.launcher_open { "Close the launcher" } else { "Open the launcher" };
        let apps = Press::new(APPS).caption(caption).tip("Apps and worlds", keys(DeskAction::WorldLauncher).as_deref());
        let mut row = vec![
            self.act("Apps", ActionStyle { opens: true, ..ActionStyle::default() }, apps),
            Node::space().with(Modifier::Width(self.px(16.0))),
        ];
        let open: Vec<String> = desk.desk.windows.iter().map(|w| w.app.clone()).collect();
        let cells = cells(&prefs.pinned, &desk.opening, &open);
        // The apps run on under what stands at the right end, which is never what is pushed off it: a run's Stop, the
        // notices and Ai's home.
        let cells = cells.iter().filter_map(|key| Some(self.cell(&AppRef::parse(key)?, key, tall))).collect();
        let runs =
            vec![Modifier::Clip, Modifier::Named(CELLS.into()), Modifier::HorizontalScrolled(self.app.scrolled(CELLS))];
        row.push(Node::row(0, Bias::CENTER, cells).outside(runs).weighted(1.0, true));
        row.extend(self.run_status());
        if !desk.notices.tray.is_empty() {
            row.push(self.notices_part());
        }
        let now = self.worlds.now();
        let turn = (desk.turn_since > 0).then(|| now - desk.turn_since);
        row.push(self.part(vec![self.kit.label(&clock_words(&self.app.clock(now), turn), true)]));
        row.extend(self.ai().then(|| self.ai_cell(width)));
        Node::row(0, Bias::CENTER, row).outside(vec![
            Modifier::Width(width),
            Modifier::Height(tall),
            Modifier::Padding(self.px(8.0), 0, 0, 0),
        ])
    }

    /// `AppCell`: an app by name, medium in front, quiet while it is only pinned.
    fn cell(&self, app: &AppRef, key: &str, tall: i32) -> Node {
        let desk = &self.worlds.desk;
        let window = desk.desk.window(key);
        let front = desk.desk.front.as_deref() == Some(key) && window.is_some_and(|w| !w.minimised);
        let title = desk.title(key);
        let tip = self.context(app).map_or_else(|| title.clone(), |context| format!("{title} \u{b7} {context}"));
        let hint = if let AppRef::BuiltIn(app) = app { keys(key_of(*app)) } else { None };
        let (role, most) = (if front { Role::TextMedium } else { Role::Text }, self.px(NAME_MOST));
        let colour = if window.is_none() { self.kit.colors.quiet } else { self.kit.colors.ink };
        let least = self.kit.width_of(&title, Role::TextMedium).min(most);
        let words = self.kit.nu_text(&title, role, colour, Some(1), TextAlign::Left);
        let press = Press { label: Some(title), ..Press::new(format!("{CELL}{key}")) }
            .caption(if front { "Minimise" } else { "Open" })
            .tip(&tip, hint.as_deref())
            .with_menu();
        let pad = self.px(8.0);
        Node::stack((Bias::CENTER, Bias::CENTER), vec![words.outside(vec![Modifier::WidthIn(least, most)])])
            .outside(vec![Modifier::Height(tall), Modifier::Press(press), Modifier::Padding(pad, 0, pad, 0)])
    }

    /// `Part`: a part of the taskbar's right end.
    fn part(&self, inside: Vec<Node>) -> Node {
        let pad = self.px(12.0);
        Node::row(self.px(8.0), Bias::CENTER, inside)
            .with(Modifier::FillMaxHeight)
            .with(Modifier::Padding(pad, 0, pad, 0))
    }

    /// `RunStatus`: what runs and for how long, with Stop.
    fn run_status(&self) -> Option<Node> {
        let (label, since) = self.worlds.runs()?;
        let name = label.rsplit_once('/').map_or(label, |(_, name)| name);
        let took = run_words((self.worlds.now() - since).max(0));
        let said = Node::row(
            self.px(8.0),
            Bias::CENTER,
            vec![
                self.kit.label(name, false).outside(vec![Modifier::WidthIn(0, self.px(180.0))]),
                self.kit.words_line(&took, false, TextAlign::Left),
            ],
        );
        let stop = Press::new(STOP).tip("Stop the run", keys(DeskAction::WorldStop).as_deref());
        Some(self.part(vec![
            said.pressing(Press::new(RAN).caption("Terminal")),
            self.act("Stop", ActionStyle::default(), stop),
        ]))
    }

    fn notices_part(&self) -> Node {
        let desk = &self.worlds.desk;
        let unread = desk.notices.unread();
        let mut said = vec![self.kit.words_line("Notices", unread == 0, TextAlign::Left)];
        if unread > 0 {
            said.push(self.kit.nu_text(
                &unread.to_string(),
                Role::TextMedium,
                self.kit.colors.ink,
                Some(1),
                TextAlign::Left,
            ));
        }
        let caption = if desk.tray_open { "Close the notices" } else { "Notices" };
        self.part(said).pressing(Press::new(NOTICES).caption(caption))
    }

    /// `AiCell`: its home, its line, and while it works Follow and Skip.
    fn ai_cell(&self, width: i32) -> Node {
        let (desk, prefs) = (&self.worlds.desk, &self.app.settings().world);
        // Awake, the line says what its plate says, in the same words.
        let status = self.avatar_status().filter(|_| !desk.avatar.asleep());
        let line = status.map_or_else(|| desk.avatar.status().to_string(), |s| s.words(CAPTION_DESK).text());
        // Asleep it is its still mark; kept at home it works there; out on the desktop its home is empty.
        let within = match (desk.avatar.asleep(), prefs.avatar) {
            (true, _) => Some(face::mark(self.kit, self.app, 28.0, self.app.assistant())),
            (false, false) => Some(face::in_the_world(self.kit, self.app, 28.0)),
            (false, true) => None,
        };
        let home = Node::stack((Bias::CENTER, Bias::CENTER), within.into_iter().collect()).outside(vec![
            Modifier::Width(self.px(28.0)),
            Modifier::Height(self.px(28.0)),
            Modifier::Named(HOME.into()),
        ]);
        let words = self.kit.words_line(&line, true, TextAlign::Left);
        let mut said = vec![home];
        // Its plate and Thoughts say it too, where the line would push Skip off the end.
        if !parts::under(self.kit, width, CROWDED) {
            said.push(words.outside(vec![Modifier::WidthIn(0, self.px(240.0))]));
        }
        if desk.desk.working {
            let tip = if prefs.follow {
                "Ai's window comes forward as it arrives"
            } else {
                "Windows Ai opens stay behind yours. Its place on the taskbar shows where it is"
            };
            let follow = Press::new(FOLLOW).tip(tip, keys(DeskAction::WorldFollow).as_deref());
            let style = ActionStyle { toggled: Some(prefs.follow), ..ActionStyle::default() };
            said.push(self.act("Follow", style, follow));
            let skip = Press::new(SKIP)
                .tip("Skip ahead: the typing and the hop finish at once", keys(DeskAction::WorldSkip).as_deref());
            said.push(self.act("Skip", ActionStyle::default(), skip));
        }
        let least = if parts::under(self.kit, width, WHOLE) { 0.0 } else { 236.0 };
        self.part(said).outside(vec![
            Modifier::WidthIn(self.px(least), neue_kit::layout::INFINITY),
            Modifier::Press(Press::new(AI_CELL).caption("Thoughts").with_menu()),
        ])
    }
}

/// `cellMenu`.
pub(super) fn cell_menu(on: &App, worlds: &Worlds, app: &AppRef) -> Vec<Row> {
    let desk = &worlds.desk.desk;
    let key = app.key();
    let pinned = on.settings().world.pinned.contains(&key);
    let of_ai: Vec<String> = desk.windows.iter().filter(|w| w.by == AI && !w.kept).map(|w| w.app.clone()).collect();
    let open = desk.is_open(&key);
    let (opens, pins, closes) = (app.clone(), key.clone(), key);
    let none = of_ai.is_empty();
    vec![
        Row::new("open", if open { "Bring forward" } else { "Open" }, move |app: &mut App| {
            on_worlds(app, |w, _| w.desk.open(&opens));
        }),
        Row::new("pin", if pinned { "Unpin" } else { "Pin" }, move |app: &mut App| super::pin(app, &pins, !pinned))
            .hint("To the taskbar"),
        Row::new("close", "Close", move |app: &mut App| on_worlds(app, |w, _| w.desk.close(&closes)))
            .unless(!open, "Not open")
            .apart(true),
        Row::new("ais", "Close Ai's windows", move |app: &mut App| {
            on_worlds(app, |w, _| of_ai.iter().for_each(|app| w.desk.close(app)));
        })
        .unless(none, "Ai has none open"),
    ]
}

/// `aiMenu`.
pub(super) fn ai_menu(on: &App, worlds: &Worlds) -> Vec<Row> {
    let prefs = &on.settings().world;
    let (follow, shown) = (prefs.follow, prefs.avatar);
    let idle = !worlds.desk.desk.working;
    vec![
        Row::new("thoughts", "Thoughts", super::thoughts).hint("What it did and said"),
        Row::new("follow", if follow { "Stop following" } else { "Follow" }, super::toggle_follow).hint("F"),
        Row::new("skip", "Skip ahead", |app: &mut App| on_worlds(app, Worlds::skip))
            .hint("Shift F")
            .unless(idle, "Ai is not working"),
        Row::new("stop", "Stop Ai", |app: &mut App| on_worlds(app, |w, _| w.stop())).unless(true, "Ai is not working"),
        Row::new("avatar", if shown { "Keep Ai at home" } else { "Show Ai on the desktop" }, move |app: &mut App| {
            app.update_settings(|s| s.world.avatar = !shown);
        })
        .apart(true),
    ]
}
