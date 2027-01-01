//! The World on a phone (`WorldPhone.kt`, `docs/world/DESKTOP.md` §2.5): no windows. One app fills the page over a dock of
//! three words: Apps, the launcher; Switch, what is open, in words; and Stop while something runs, or the notices. A swipe up
//! on the dock opens the launcher, one across it steps through what is open.

use neue_core::kotlin;
use neue_core::world::desk::app_ref::AppRef;
use neue_core::world::desk::world_notices::Notice;
use neue_kit::grounds::Ground;
use neue_kit::kit::Role;
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::launcher::corner;
use super::view::View;
use super::{DOCK, LEAVE, NAMED, ROW, WINDOW};
use crate::shell::{App, Menu, Room, Row, WALL};
use crate::world::{Worlds, on_worlds};

/// The dock, dp.
pub(super) const DOCK_DP: f32 = 48.0;

/// `phoneApp`: the app on screen; none where the launcher stands in.
pub fn on_screen(worlds: &Worlds) -> Option<AppRef> {
    let desk = &worlds.desk.desk;
    desk.window(desk.front.as_deref()?).filter(|w| !w.minimised)?.app_ref()
}

/// `worldFaceHome`: whether the bar's face is home, and not down in the app on screen.
pub(crate) fn face_home(app: &App) -> bool {
    let Some(worlds) = app.held::<Worlds>() else { return true };
    let avatar = &worlds.desk.avatar;
    let on_screen = on_screen(worlds).map(|app| app.key());
    avatar.asleep() || !app.settings().world.avatar || avatar.at().is_none_or(|at| on_screen.as_deref() != Some(at))
}

/// Whether the launcher is the phone's page: asked for, or with nothing else to show.
pub(super) fn launching(worlds: &Worlds) -> bool {
    !worlds.desk.phone_switcher && (worlds.desk.launcher_open || on_screen(worlds).is_none())
}

/// Whether Ai works in another app than the one on screen, and in which.
fn elsewhere(worlds: &Worlds) -> Option<String> {
    let (desk, app) = (&worlds.desk, on_screen(worlds).map(|app| app.key()));
    let at = desk.avatar.at().filter(|_| desk.desk.working && !desk.avatar.asleep())?;
    (app.as_deref() != Some(at)).then(|| at.to_string())
}

impl View<'_> {
    /// `WorldPhone`.
    pub(super) fn phone_page(&self, room: Room) -> Node {
        let (desk, size) = (&self.worlds.desk, (room.width, room.height));
        let typed = self.page.typed_low(self.app);
        let dock = if typed { 0 } else { self.px(DOCK_DP) };
        let inside = (size.0, (size.1 - dock).max(0));
        let page = if desk.phone_switcher {
            self.switcher(size.0)
        } else if let Some(app) = on_screen(self.worlds).filter(|_| !desk.launcher_open) {
            let key = app.key();
            self.content(&app, inside).outside(vec![
                Modifier::Named(format!("world:body:{key}")),
                Modifier::Width(inside.0),
                Modifier::Height(inside.1),
                Modifier::Press(Press::new(format!("{WINDOW}{key}")).dragged()),
            ])
        } else {
            self.launcher("scroll:world:launcher")
        };
        let page =
            page.outside(vec![Modifier::Width(inside.0), Modifier::HeightIn(inside.1, inside.1), Modifier::Clip]);
        let foot = (!typed).then(|| self.dock(size.0));
        let mut layers = vec![Node::column(0, Bias::START, std::iter::once(page).chain(foot).collect())];
        layers.extend(desk.notices.toast.as_ref().map(|n| self.phone_toast(n, size)));
        layers.extend(desk.tray_open.then(|| self.tray(size, dock)));
        layers.extend(self.avatar(size));
        Node::stack((Bias::START, Bias::START), layers).outside(vec![Modifier::Width(size.0), Modifier::Height(size.1)])
    }

    /// `WorldPhoneTitle`: the app's name where the page's stood.
    pub(super) fn phone_title(&self) -> Node {
        let desk = &self.worlds.desk;
        let app = on_screen(self.worlds).filter(|_| !desk.launcher_open && !desk.phone_switcher);
        let title = |words: &str| self.kit.nu_text(words, Role::Title, self.kit.colors.ink, Some(1), TextAlign::Left);
        let said = match (app, &self.worlds.open) {
            (Some(app), _) => vec![title(&desk.title(&app.key()))],
            (None, _) if desk.phone_switcher => vec![self.kit.label("08", true), title("Open apps")],
            (None, open) => {
                let name = open.as_ref().map_or("World", |w| w.title.as_str());
                vec![self.kit.label("08", true), title(name)]
            }
        };
        Node::row(self.px((tokens().grid.unit * 2) as f32), Bias::CENTER, said)
    }

    /// `Dock`.
    fn dock(&self, width: i32) -> Node {
        let desk = &self.worlds.desk;
        let words = |words: &str, medium: bool| {
            let role = if medium { Role::TextMedium } else { Role::Text };
            self.kit.nu_text(words, role, self.kit.colors.ink, Some(1), TextAlign::Left)
        };
        let switch = if let Some(at) = elsewhere(self.worlds) {
            vec![words(&format!("Ai \u{b7} {}", desk.title(&at)), desk.phone_switcher)]
        } else {
            vec![words("Switch", desk.phone_switcher), words(&desk.desk.windows.len().to_string(), true)]
        };
        let (last, says) = if self.worlds.running().is_some() {
            ("Stop", vec![words("Stop", false)])
        } else {
            let unread = desk.notices.unread();
            let said = vec![words("Notices", desk.tray_open), words(&unread.to_string(), true)];
            ("Notices", if unread > 0 { said } else { Vec::new() })
        };
        let open = match self.worlds.desk.desk.windows.len() {
            1 => "Switch, 1 window open".to_string(),
            n => format!("Switch, {n} windows open"),
        };
        // With large letters a third of the phone was too little for the last and its figure, and more than the first needs.
        let wide = |said: &str| if self.kit.large() { self.kit.width_of(said, Role::TextMedium) as f32 } else { 1.0 };
        let windows = format!("Switch {}", desk.desk.windows.len());
        let switches = if elsewhere(self.worlds).is_some() { "Notices" } else { &windows };
        let notices = format!("Notices {}", desk.notices.unread());
        let cell = |name: &str, caption: &str, share: f32, said: Vec<Node>| {
            let press = Press::new(format!("{DOCK}{name}")).caption(caption);
            let press = if name == "switch" { press.told(open.as_str()) } else { press };
            Node::row_along(self.px(8.0), Along::At(Bias::CENTER), Bias::CENTER, said)
                .outside(vec![Modifier::FillMaxHeight, Modifier::Press(press)])
                .weighted(share, true)
        };
        let cells = vec![
            cell("apps", "Apps", wide("Apps"), vec![words("Apps", desk.launcher_open)]),
            cell("switch", "Switch", wide(switches), switch),
            cell("status", last, wide(&notices), says),
        ];
        Node::row(0, Bias::START, cells).outside(vec![
            Modifier::Named(format!("{}world:dock", crate::shell::SWIPE)),
            Modifier::Width(width),
            Modifier::Height(self.px(DOCK_DP)),
        ])
    }

    /// `PhoneSwitcher`: what is open, a row each, the last used first.
    fn switcher(&self, width: i32) -> Node {
        let rows = self.worlds.desk.desk.recent();
        let pad = self.px(16.0);
        let quiet = |words: &str| self.kit.words(words, false, true).with(Modifier::Padding(pad, pad, pad, pad));
        if rows.is_empty() {
            return Node::column(0, Bias::START, vec![quiet("Nothing is open. Apps opens one.")]);
        }
        let mut said: Vec<Node> = rows.iter().filter_map(|w| Some(self.switch_row(&w.app_ref()?, width))).collect();
        said.push(quiet("Swipe a row left to close it."));
        let scroll = "scroll:world:switcher";
        Node::column(0, Bias::START, said)
            .outside(vec![Modifier::FillMaxSize, Modifier::VerticalScrolled(0, self.app.scrolled(scroll))])
            .named(scroll)
    }

    fn switch_row(&self, app: &AppRef, width: i32) -> Node {
        let (key, pad) = (app.key(), self.px(16.0));
        let one = |words: &str, quiet| self.kit.words_line(words, quiet, TextAlign::Left);
        let said = vec![one(&self.worlds.desk.title(&key), false), one(&self.summary(app), true)];
        let close = Press::labelled(format!("{LEAVE}{key}"), "Close");
        let row = vec![
            Node::column(0, Bias::START, said).weighted(1.0, true),
            self.kit.glyph("\u{d7}", false, false).pressing(close),
        ];
        let row = Node::row(self.px(12.0), Bias::CENTER, row).outside(vec![
            Modifier::Width(width),
            Modifier::HeightIn(self.px(72.0), INFINITY),
            Modifier::Press(Press::new(format!("{ROW}{key}")).caption("Show")),
            Modifier::Padding(pad, 0, pad, 0),
        ]);
        // It follows the finger as it is swiped away.
        let by = self.page.hands.row_drag(&key).min(0.0).round() as i32;
        let tall = measure(&row, Constraints::up_to(width, INFINITY)).bounds.height;
        let row = Node::place(vec![(by, 0)], vec![row]);
        row.outside(vec![Modifier::Width(width), Modifier::Height(tall)])
            .named(format!("{}world:row:{key}", crate::shell::SWIPE))
    }

    /// `PhoneToast`: a notice over the dock.
    fn phone_toast(&self, n: &Notice, size: (i32, i32)) -> Node {
        let grid = tokens().grid;
        let (edge, gutter) = (self.px(12.0), self.px(grid.gutter as f32));
        let words = |words: &str| self.kit.nu_text(words, Role::Text, self.kit.colors.ink, Some(2), TextAlign::Left);
        let said = if kotlin::is_blank(&n.text) {
            vec![words(&n.title)]
        } else {
            vec![self.kit.label(&n.title, false), words(&n.text)]
        };
        let does = n.kind.action();
        let act = self.kit.nu_text(does, Role::TextMedium, self.kit.colors.ink, Some(1), TextAlign::Left);
        let row = vec![Node::column(0, Bias::START, said).weighted(1.0, true), act];
        let toast = Node::row(self.px(12.0), Bias::CENTER, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Ground(Ground::Over(self.kit.colors.paper)),
            Modifier::Named(format!("{WALL}toast")),
            Modifier::Press(Press::new(format!("{NAMED}toast:{}", n.id)).caption(does)),
            Modifier::Padding(gutter, edge, gutter, edge),
        ]);
        corner(toast, size, (Bias::CENTER, Bias::END), (edge, 0, edge, self.px(DOCK_DP + 12.0)))
    }
}

/// `worldPhoneMenu`: the World's own rows in a phone's More, which stands `at`.
pub(super) fn more(app: &App, worlds: &Worlds, at: (f32, f32)) -> Vec<Row> {
    let on = on_screen(worlds).map(|app| app.key());
    let follow = app.settings().world.follow;
    let hint = worlds.open.as_ref().map(|w| w.title.clone());
    let picks = Row::new("worlds", "Worlds\u{2026}", move |app: &mut App| {
        app.menu = on_worlds(app, |w, _| Some(Menu::new("worlds", at, super::world_menu(w))));
    });
    let none = on.is_none();
    vec![
        if let Some(hint) = hint { picks.hint(hint) } else { picks },
        Row::new("newworld", "New world", super::new_world),
        Row::new("follow", if follow { "Stop following Ai" } else { "Follow Ai" }, super::toggle_follow),
        Row::new("skip", "Skip ahead", |app: &mut App| on_worlds(app, Worlds::skip))
            .unless(!worlds.desk.desk.working, "Ai is not working"),
        Row::new("closeapp", "Close this app", move |app: &mut App| {
            on_worlds(app, |w, _| on.iter().for_each(|app| w.desk.close(app)));
        })
        .unless(none, "No app is open"),
    ]
}

/// What is pressed on the dock.
pub(super) fn dock(w: &mut Worlds, cell: &str) {
    match cell {
        "apps" => {
            w.desk.touched();
            w.desk.phone_switcher = false;
            w.desk.launcher_open = !w.desk.launcher_open;
        }
        "switch" => {
            w.desk.touched();
            w.desk.launcher_open = false;
            match elsewhere(w).as_deref().and_then(AppRef::parse) {
                Some(to) => w.desk.open(&to),
                None => w.desk.phone_switcher = !w.desk.phone_switcher,
            }
        }
        _ if w.running().is_some() => w.stop(),
        _ => w.desk.tray_open = !w.desk.tray_open,
    }
}

/// `dockSwipes`: a finger let go `by` from where it came down on the dock, in dp.
pub(super) fn swiped(w: &mut Worlds, (x, y): (f32, f32)) {
    const FAR: f32 = 48.0;
    if -y > FAR && y.abs() > x.abs() {
        w.desk.phone_switcher = false;
        w.desk.launcher_open = true;
    } else if x.abs() > FAR {
        let order: Vec<&str> = w.desk.desk.windows.iter().map(|w| w.app.as_str()).collect();
        let Some(last) = order.len().checked_sub(1) else { return };
        let now = order.iter().position(|a| w.desk.desk.front.as_deref() == Some(a)).unwrap_or(0);
        let next = if x < 0.0 { if now == last { 0 } else { now + 1 } } else { now.checked_sub(1).unwrap_or(last) };
        if let Some(to) = AppRef::parse(order[next]) {
            w.desk.open(&to);
        }
        w.desk.launcher_open = false;
        w.desk.phone_switcher = false;
    }
}
