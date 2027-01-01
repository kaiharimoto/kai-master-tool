//! The World's Browser (`browser/BrowserApp.kt`, `docs/world/DESKTOP.md` §4): every board a page, one a tab. Its tabs, back and
//! forward, a line for `world://` addresses, Keep, and the page itself. On a phone the tabs fold into a count beside the
//! address. Nothing here reaches past the world: an address of anywhere else is a page that says so.

use std::cell::Cell;

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::browser_tabs::Tab;
use neue_core::world::desk::world_address::{HOME, WorldAddress};
use neue_core::world::instrument_form;
use neue_core::world::world::YOU;
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::view::View;
use super::{World, pages, tabs};
use crate::menus::Ask;
use crate::parts::{self, Writing};
use crate::shell::{App, Drawn, Field, Menu, Row, keys};
use crate::world::{Worlds, on_worlds};

/// What everything pressed in it begins with.
pub(super) const BROWSER: &str = "world:browser:";
const BACK: &str = "world:browser:back";
const FORWARD: &str = "world:browser:forward";
const RELOAD: &str = "world:browser:reload";
const KEEP: &str = "world:browser:keep";
const MORE: &str = "world:browser:more";
const TABS: &str = "world:browser:tabs";
/// The line its address is on.
pub(super) const ADDRESS: &str = "world:field:address";
/// A phone's list of tabs.
const LIST: &str = "scroll:world:tabs";

/// What the window holds of its own.
#[derive(Default)]
pub(super) struct Surf {
    /// A phone's list of tabs is over the page.
    listing: bool,
    /// The first tab the strip shows.
    pub first: Cell<i32>,
    /// The tab under the pointer, and when its page is to be shown.
    pub hot: Option<(String, Option<i64>)>,
    /// The files read for their pages.
    pub texts: pages::Texts,
    /// The page in view: its tab and its address.
    on: Option<(String, String)>,
    /// What home is filtered by, once somebody typed there, and what its address asks for.
    filter: Option<String>,
    asked: Option<String>,
}

/// The lists that scroll in it.
pub(super) const LISTS: &[&str] = &[pages::SCROLL, pages::HOME, LIST, tabs::OVERVIEW];

/// The address in view.
fn address(w: &Worlds) -> &str {
    w.tabs().current().map_or(HOME, |t| t.address.as_str())
}

fn on(w: &Worlds) -> Option<(String, String)> {
    w.tabs().current().map(|t| (t.id.clone(), t.address.clone()))
}

/// `DeskApps.context`'s: the page in view.
pub(super) fn context(w: &Worlds) -> Option<String> {
    w.tabs().current().map(|t| pages::page_title(w, &t.parsed()))
}

/// `DeskApps.summary`'s.
pub(super) fn summary(w: &Worlds) -> String {
    let title = context(w).map(|title| format!(" \u{b7} {title}")).unwrap_or_default();
    format!("{} tabs{title}", w.tabs().tabs.len())
}

impl World {
    /// What home is filtered by: as it was typed, else as its address says.
    pub(super) fn filter<'a>(&'a self, w: &'a Worlds) -> &'a str {
        if let Some(typed) = self.surf.filter.as_ref().filter(|_| self.surf.on == on(w)) {
            return typed;
        }
        // The address's own words, as the tab has them.
        self.surf.asked.as_deref().filter(|_| self.surf.on == on(w)).unwrap_or_default()
    }
}

impl View<'_> {
    /// `BrowserApp`.
    pub(super) fn browser(&self, (width, height): (i32, i32)) -> Node {
        let (w, phone) = (self.worlds, self.phone());
        let mut over = Vec::new();
        let mut taken = 0;
        if !phone {
            over.push(self.tab_strip(width));
            taken += self.px(tabs::TAB_H);
        }
        over.push(self.toolbar(width));
        taken += self.px(44.0);
        let room = (width, (height - taken).max(0));
        let tab = w.tabs().current();
        over.push(if phone && self.page.surf.listing {
            self.tab_list(room)
        } else if w.browser.overview && !phone {
            self.overview(room)
        } else {
            self.page_at(&tab.map_or(WorldAddress::Home(None), Tab::parsed), room)
        });
        let mut layers = vec![Node::column(0, Bias::START, over)];
        if !w.browser.overview {
            layers.extend(self.peek(width));
        } else if let Some(carried) = self.carried() {
            layers.push(carried);
        }
        Node::stack((Bias::START, Bias::START), layers).outside(vec![
            Modifier::Width(width),
            Modifier::Height(height),
            Modifier::Clip,
        ])
    }

    /// `BrowserToolbar`.
    fn toolbar(&self, width: i32) -> Node {
        let (kit, w, phone) = (self.kit, self.worlds, self.phone());
        let tab = w.tabs().current();
        let way = |glyph: &str, name: &str, (does, action): (&str, DeskAction), none: &'static str, off: bool| {
            let press = Press::labelled(name, does).tip(does, keys(action).as_deref()).unless(off, Some(none));
            kit.glyph(glyph, off, false).pressing(press)
        };
        let back = tab.is_none_or(|t| t.back.is_empty());
        let forward = tab.is_none_or(|t| t.forward.is_empty());
        let plain = ActionStyle::default();
        let mut row = vec![
            way("\u{2190}", BACK, ("Back", DeskAction::WorldTabBack), "Nowhere to go back to", back),
            way("\u{2192}", FORWARD, ("Forward", DeskAction::WorldTabForward), "Nowhere to go forward to", forward),
        ];
        if !phone {
            row.push(self.act("Reload", plain, Press::new(RELOAD).tip("Show it again", None)));
        }
        let (said, caret) = parts::written(self.page.writing.as_ref(), ADDRESS, address(w));
        let field = kit.dense_typed(said, HOME, caret).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Named(ADDRESS.into()),
            Modifier::Press(Press::field(ADDRESS)),
        ]);
        let pad = self.px(8.0);
        let field = Node::stack((Bias::START, Bias::START), vec![field]);
        row.push(field.outside(vec![Modifier::Padding(pad, 0, pad, 0)]).weighted(1.0, true));
        if phone {
            let count = kit.nu_text(
                &w.tabs().tabs.len().to_string(),
                Role::TextMedium,
                kit.colors.ink,
                Some(1),
                TextAlign::Left,
            );
            let said = vec![kit.words_line("Tabs", false, TextAlign::Left), count];
            row.push(Node::row(self.px(4.0), Bias::CENTER, said).outside(vec![
                Modifier::HeightIn(self.px(48.0), INFINITY),
                Modifier::Press(Press::new(TABS).caption("Tabs")),
                Modifier::Padding(pad, 0, pad, 0),
            ]));
        }
        if let Some(tab) = tab.filter(|_| !phone) {
            let words = if tab.kept {
                "Kept: never put away"
            } else {
                "Keep this tab: it is never put away at the end of Ai's turn"
            };
            let press = Press { label: Some("Keep".into()), ..Press::new(KEEP).tip(words, None) };
            row.push(kit.toggle(tab.kept, "Keep", true).pressing(press));
        }
        row.push(self.act("More", ActionStyle { opens: true, ..plain }, Press::new(MORE)));
        let pad = self.px(4.0);
        Node::row(self.px(4.0), Bias::CENTER, row).outside(vec![
            Modifier::Width(width),
            Modifier::Height(self.px(44.0)),
            Modifier::Padding(pad, 0, pad, 0),
        ])
    }

    /// `TabList`: a phone's tabs, a row each.
    fn tab_list(&self, (width, height): (i32, i32)) -> Node {
        let (kit, all) = (self.kit, self.worlds.tabs());
        let row = |(i, t): (usize, &Tab)| {
            let face = self.tab_face(t);
            let on = all.selected.as_deref() == Some(t.id.as_str());
            let role = if on { Role::TextMedium } else { Role::Text };
            let words = vec![
                kit.nu_text(&face.title, role, kit.colors.ink, Some(2), TextAlign::Left),
                kit.words_line(&face.source, true, TextAlign::Left),
            ];
            let mut said = Vec::new();
            if i < 9 {
                said.push(kit.label(&(i + 1).to_string(), true).outside(vec![Modifier::Width(self.px(12.0))]));
            }
            said.extend(self.lead(&face, 22.0, i));
            said.push(Node::column(0, Bias::START, words).weighted(1.0, true));
            if t.mark {
                said.push(kit.label("\u{2022}", false));
            }
            said.push(self.shut(t));
            Node::row(self.px(12.0), Bias::CENTER, said).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::HeightIn(self.px(64.0), INFINITY),
                Modifier::Press(Press::new(format!("{}{}", tabs::TAB, t.id)).caption("Show")),
                Modifier::Padding(self.px(16.0), 0, self.px(4.0), 0),
            ])
        };
        let mut rows: Vec<Node> = all.tabs.iter().enumerate().map(row).collect();
        let new = self.act("New tab", ActionStyle::default(), Press::new(tabs::NEW));
        let pad = self.px(8.0);
        let new = Node::row(0, Bias::START, vec![new]);
        rows.push(new.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(pad, pad, pad, pad)]));
        Node::column(0, Bias::START, rows).outside(vec![
            Modifier::Width(width),
            Modifier::Height(height),
            Modifier::Named(LIST.into()),
            Modifier::VerticalScrolled(0, self.app.scrolled(LIST)),
        ])
    }
}

/// `moreMenu`: what is done to the page in view.
fn more(w: &Worlds, phone: bool, at: (f32, f32)) -> Vec<Row> {
    let tab = w.tabs().current();
    let address = tab.map(Tab::parsed);
    let board = address.as_ref().and_then(|a| pages::board_of(w, a));
    let to = |raw: String| move |app: &mut App| on_worlds(app, |w, _| w.browse(&raw));
    let mut rows = Vec::new();
    if let Some(t) = tab.filter(|_| phone) {
        let (words, hint) =
            if t.kept { ("Don't keep this tab", "Ai may put it away") } else { ("Keep this tab", "Never put away") };
        rows.push(Row::new("keep", words, |app: &mut App| on_worlds(app, |w, _| keeps(w))).hint(hint));
    }
    let none = tab.is_none();
    let here = tab.map(|t| t.address.clone()).unwrap_or_default();
    let copied = here.clone();
    let source = board.and_then(|b| b.source.clone());
    let run = board.and_then(|b| pages::run_address(w, &b.id));
    let (no_source, no_run) = (source.is_none(), run.is_none());
    let file = source.map(|path| WorldAddress::File(path).format()).unwrap_or_default();
    let down = board.map(|b| (b.id.clone(), if kotlin::is_blank(&b.title) { b.id.clone() } else { b.title.clone() }));
    let no_board = down.is_none();
    rows.extend([
        Row::new("copy", "Copy address", move |app: &mut App| {
            app.asked.push(Ask::Copy { text: copied.clone(), said: "Copied".into() });
        })
        .unless(none, "No page open"),
        Row::new("source", "Open the source file", to(file)).unless(no_source, "No file made this page"),
        Row::new("run", "Show the run", to(run.unwrap_or_default())).unless(no_run, "No run made this page"),
        Row::new("beside", "Open in a new tab", move |app: &mut App| on_worlds(app, |w, _| w.new_tab(&here, true)))
            .unless(none, "No page open"),
        Row::new("home", "Home", to(HOME.into())).hint("Every page of this world"),
        Row::new("down", "Take the page down", move |app: &mut App| {
            if let Some((id, title)) = down.clone() {
                app.menu = Some(Menu::new("world", at, take_down(id, &title)));
            }
        })
        .apart(true)
        .unless(no_board, "Only a board's page can be taken down"),
    ]);
    rows
}

/// `confirmTakeDown`: a board is Ai's work, and the person's to take away.
fn take_down(id: String, title: &str) -> Vec<Row> {
    let down = move |app: &mut App| {
        on_worlds(app, |w, app| {
            // One that has gone meanwhile is down already.
            let _ = w.remove_board(app, &id, YOU);
            app.note("Took the page down");
        });
    };
    vec![
        Row::new("down", format!("Take down \u{201c}{title}\u{201d}"), down).hint(
            "The page is removed. A tab that shows \
                  it says so",
        ),
        Row::new("stay", "Keep it", |_: &mut App| {}),
    ]
}

/// The tab in view kept, or not.
fn keeps(w: &mut Worlds) {
    if let Some((id, kept)) = w.tabs().current().map(|t| (t.id.clone(), t.kept)) {
        let next = w.tabs().keep(&id, !kept);
        w.set_tabs(next);
    }
}

impl World {
    /// Something in the Browser was pressed.
    pub(super) fn pressed_browser(&mut self, app: &mut App, w: &mut Worlds, drawn: &Drawn<'_>, name: &str) {
        let of = |prefix: &str| name.strip_prefix(prefix);
        w.desk.touched();
        if let Some(to) = of(pages::ROW).or(of(pages::GO)) {
            return w.browse(to);
        }
        if let Some(slug) = of(pages::APP) {
            return w.desk.open(&AppRef::Made(slug.to_string()));
        }
        if let Some(study) = of(pages::STUDY) {
            if instrument_form::of(study).is_some() {
                self.choose_study(app, study);
                w.desk.open(&BuiltInApp::Instruments.app());
            }
            return;
        }
        if let Some(id) = of(tabs::SHUT) {
            let next = w.tabs().close(id);
            return w.set_tabs(next);
        }
        if let Some(id) = of(tabs::TAB).or(of(tabs::PICTURE)).or(of(tabs::PEEK)) {
            self.surf.listing = false;
            return w.show_tab(id);
        }
        let step = |w: &mut Worlds, back: bool| {
            if let Some(id) = w.tabs().selected.clone() {
                let next = if back { w.tabs().back(&id) } else { w.tabs().forward(&id) };
                w.set_tabs(next);
            }
        };
        match name {
            BACK => step(w, true),
            FORWARD => step(w, false),
            RELOAD => w.reload(app),
            KEEP => keeps(w),
            MORE => {
                let at = drawn.below(MORE);
                app.menu = Some(Menu::new("world", at, more(w, app.builder.form.phone(), at)));
            }
            TABS => self.surf.listing = !self.surf.listing,
            tabs::NEW => {
                self.surf.listing = false;
                w.new_tab(HOME, true);
            }
            tabs::ALL => {
                w.browser.peek = None;
                w.browser.overview = !w.browser.overview;
            }
            tabs::DONE => w.browser.overview = false,
            pages::EDIT | pages::RUN => {
                let Some(WorldAddress::File(path)) = w.tabs().current().map(Tab::parsed) else { return };
                w.save_editor(app);
                w.show_file(Some(path));
                if name == pages::RUN {
                    w.run_editor(app);
                } else {
                    w.desk.open(&pages::EDITOR.app());
                }
            }
            _ => {}
        }
    }

    /// A page in a list, or a tab, pressed with the middle button. Whether it was one.
    pub(super) fn middle_browser(w: &mut Worlds, name: &str) -> bool {
        if let Some(to) = name.strip_prefix(pages::ROW) {
            w.browse_beside(to);
        } else if let Some(id) = name.strip_prefix(tabs::TAB) {
            let next = w.tabs().close(id);
            w.set_tabs(next);
        } else {
            return false;
        }
        true
    }

    /// The keys put in one of its lines.
    pub(super) fn begin_browser(&self, w: &Worlds, name: &str) -> Option<Writing> {
        match name {
            ADDRESS => Some(Writing::new(name, address(w), false)),
            pages::FILTER => Some(Writing::new(name, self.filter(w), false)),
            _ => None,
        }
    }

    /// One of its lines says something else, or was `done`.
    pub(super) fn wrote_browser(&mut self, w: &mut Worlds, name: &str, done: bool) {
        let Some(words) = self.writing.as_ref().map(|writing| writing.field.text().to_string()) else { return };
        if name == pages::FILTER {
            self.surf.filter = Some(words);
        } else if done {
            let to = kotlin::trim(&words);
            w.browse(if to.is_empty() { HOME } else { to });
            // An app's address opened its window and left the page where it was.
            if let Some(writing) = self.writing.as_mut() {
                writing.field = Field::new(address(w));
            }
        }
    }

    /// What follows from another page in view: it is read from its top, with its own address on its line.
    pub(super) fn settles_browser(&mut self, app: &mut App, w: &mut Worlds) -> bool {
        let now = on(w);
        let mut changed = false;
        if self.surf.on != now {
            for list in [pages::SCROLL, pages::HOME] {
                app.scrolls.remove(list);
            }
            self.surf.filter = None;
            self.surf.asked = match w.tabs().current().map(Tab::parsed) {
                Some(WorldAddress::Home(q)) => q,
                _ => None,
            };
            self.surf.on = now;
            for name in [ADDRESS, pages::FILTER] {
                if self.writes(name) {
                    self.writing = self.begin_browser(w, name);
                }
            }
            changed = true;
        }
        if std::mem::take(&mut w.browser.address_asked) {
            self.write(app, w, Some(Writing::new(ADDRESS, address(w), false)));
            changed = true;
        }
        for list in [pages::SCROLL, pages::HOME] {
            let by = self.lazy.moved(list);
            if by != 0 {
                *app.scrolls.entry(list.into()).or_insert(0.0) += by as f32;
                changed = true;
            }
        }
        changed
    }

    /// Its window was put away: it opens as it does at first, but for what stood over the page.
    pub(super) fn forget_browser(&mut self) {
        self.surf.listing = false;
        self.surf.filter = None;
        self.surf.hot = None;
        self.drafts.remove(tabs::FIND);
    }
}
