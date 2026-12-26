//! The index: the rail that folds away (`Shell.kt`'s `Rail`), its strip for a finger (`IndexStrip`), and a phone's tabs
//! (`PhoneShell.kt`'s `TabBar`), upright along the bottom and lying down along the left.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::layout::pane_budget;
use neue_core::stored::generated::NeueTheme;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::app::App;
use super::page::{Page, PageId};
use super::palette::keys;
use super::{HELP, INDEX_OUT, PIN, SEARCH, THEME, turn};
use crate::art_library;

/// A page's name's own width there.
const NAME: i32 = 68;

/// How wide the index stands, in dp.
pub(super) fn width(app: &App) -> i32 {
    if app.index_stands() { tokens().grid.rail } else { INDEX_OUT }
}

/// `TouchMetrics.MIN_PITCH`: a finger's least row, in dp.
const LEAST_ROW: f32 = 44.0;
/// The least row of a phone lying down, in dp: seven of them stand in the smallest one's height.
const LEAST_TAB: f32 = 42.0;
/// How much of the next name shows at the foot of a phone's strip that scrolls, of a row.
const CUT: f32 = 0.55;
/// A phone's strip's rows, in dp (`Tab`'s height lying down).
const PHONE_ROW: f32 = 48.0;
/// The strip's own scrolling box.
const STRIP: &str = "scroll:strip";

/// The key that turns to `page`.
pub(super) fn turns(page: PageId) -> DeskAction {
    match page {
        PageId::Builder => DeskAction::GoBuilder,
        PageId::Decks => DeskAction::GoDecks,
        PageId::Siding => DeskAction::GoSiding,
        PageId::Format => DeskAction::GoFormat,
        PageId::Prep => DeskAction::GoPrep,
        PageId::Present => DeskAction::GoPresent,
        PageId::Duel => DeskAction::GoDuel,
        PageId::World => DeskAction::GoWorld,
        PageId::Shootout => DeskAction::GoShootout,
        PageId::Mapper => DeskAction::GoMapper,
        PageId::Settings => DeskAction::GoSettings,
    }
}

/// The page `action` turns to.
pub(super) fn turned_by(action: DeskAction) -> Option<PageId> {
    PageId::ALL.into_iter().find(|page| turns(*page) == action)
}

/// What a press on a page's place in the index is called, and what the pointer hears of it.
fn place(page: PageId, active: bool) -> Press {
    let press = Press::new(turn(page));
    if active { press } else { press.caption(format!("{} \u{2192}", page.title())) }
}

/// What a page's place in the index is to a screen reader: one of a few, of which the one on show is chosen.
fn here(active: bool) -> Modifier {
    Modifier::Is(Box::new(Is::a(What::Choice).on(active)))
}

/// The index on a ground of its own, out over the page or pinned beside it.
pub(super) fn rail(kit: &Kit, app: &App, pages: &[Box<dyn Page>], on: PageId) -> Node {
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    let says = !app.index_stands();
    let row = |page: PageId, count: Option<String>| {
        let active = page == on;
        let mut cells = Vec::new();
        if let Some(numeral) = page.numeral() {
            let held = vec![kit.label(numeral, !active)];
            cells
                .push(Node::stack((Bias::START, Bias::START), held).with(Modifier::Width(px(grid.gutter + grid.unit))));
        }
        let name = kit.words(page.title(), active, false);
        if says && !page.does().is_empty() {
            cells.push(name.outside(vec![Modifier::Width(px(NAME))]));
            cells.push(kit.label(page.does(), true).weighted(1.0, true));
        } else {
            cells.push(name.weighted(1.0, true));
        }
        cells.extend(count.map(|count| kit.label(&count, true)));
        Node::row(px(grid.unit * 3), Bias::CENTER, cells).outside(vec![
            here(active),
            Modifier::FillMaxWidth,
            Modifier::Height(px(grid.line + grid.unit * 2)),
            Modifier::Press(place(page, active).tip(page.title(), keys(turns(page)).as_deref())),
            Modifier::Padding(px(grid.margin), 0, px(grid.margin), 0),
        ])
    };
    let mut parts: Vec<Node> =
        pages.iter().filter(|p| p.id().numeral().is_some()).map(|p| row(p.id(), p.count(app))).collect();
    parts.push(Node::space().weighted(1.0, true));
    // What the app is fetching, when it is.
    let fetched = status(app).map(str::to_string).into_iter().chain(art_library::line(app));
    let fetched: Vec<Node> = fetched.map(|words| kit.working(&words, None)).collect();
    if !fetched.is_empty() {
        parts.push(Node::column(px(grid.unit), Bias::START, fetched).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Padding(px(grid.margin), px(grid.unit * 3), px(grid.margin), px(grid.unit * 3)),
        ]));
    }
    let side = px(grid.margin - grid.unit * 2);
    let end = |node: Node| node.with(Modifier::Padding(0, 0, px(grid.unit * 2), 0));
    let act = |words: &str, name: &str, tip: Option<(&str, DeskAction)>| {
        let mut press = Press::new(name);
        if let Some((words, action)) = tip {
            press = press.tip(words, keys(action).as_deref());
        }
        kit.action(words, ActionStyle::default()).pressing(press)
    };
    parts.push(
        Node::row(
            0,
            Bias::CENTER,
            vec![
                act("Search", SEARCH, Some(("Search cards, decks and every action", DeskAction::Palette))),
                Node::space().weighted(1.0, true),
            ]
            .into_iter()
            .chain(kit.has_keys().then(|| end(kit.keys(keys(DeskAction::Palette).as_deref().unwrap_or("Ctrl K")))))
            .collect(),
        )
        .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(side, 0, side, 0)]),
    );
    parts.push(row(PageId::Settings, None));
    let paper = app.settings().theme == NeueTheme::Paper;
    let (look, to) = if paper { ("Dark", "Switch to Dark") } else { ("Light", "Switch to Light") };
    let pinned = app.settings().rail_pinned;
    let pin = Press::new(PIN).tip(
        if pinned { "Fold the index away until the pointer reaches the left edge" } else { "Keep the index out" },
        None,
    );
    let mut foot = vec![act(look, THEME, Some((to, DeskAction::ToggleTheme))), act("Keys", HELP, None)];
    // Out over the page in immersive mode, there is nothing to pin it beside.
    if !app.immersive() {
        foot.push(kit.action(if pinned { "Unpin" } else { "Pin" }, ActionStyle::default()).pressing(pin));
    }
    foot.push(Node::space().weighted(1.0, true));
    foot.push(end(kit.label(&format!("v{}", app.version), true)));
    parts.push(
        Node::row(0, Bias::CENTER, foot)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(side, px(grid.unit * 2), side, px(grid.unit * 2))]),
    );
    let inset = px(grid.unit * 3);
    Node::column(0, Bias::START, parts).outside(vec![
        Modifier::Width(px(width(app))),
        Modifier::FillMaxHeight,
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
        Modifier::Padding(0, inset, 0, inset),
    ])
}

/// What the index says of the card pool, when there is something to say (`ShellStatus`).
fn status(app: &App) -> Option<&'static str> {
    if app.syncing {
        Some("Syncing card pool")
    } else if app.builder.cards.size() == 0 {
        Some("No card pool")
    } else {
        None
    }
}

/// The index for a finger, `height` pixels tall: the numerals, and the foot under them.
pub(super) fn strip(kit: &Kit, app: &App, pages: &[Box<dyn Page>], on: PageId, height: i32) -> Node {
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    // The strip is as wide as it was at every size of words the app has: its own words keep theirs, and grow with the
    // system's no further than it is wide.
    let small = kit.clone().with_text(app.font_scale);
    let word = |words: &str, active: bool| {
        let small = small.fitted(&[words], px(grid.strip) - 2 * px(grid.unit), 1.0);
        small.nu_text(words, Role::Label, tone(kit, active), Some(1), TextAlign::Left)
    };
    let cell = |name: &str, does: &str, words: &str, active: bool, tall: i32| {
        Node::stack((Bias::CENTER, Bias::CENTER), vec![word(words, active)]).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(tall),
            Modifier::Press(Press::labelled(does, name).caption(name)),
            Modifier::Padding(px(grid.unit), 0, px(grid.unit), 0),
        ])
    };
    let paper = app.settings().theme == NeueTheme::Paper;
    let (look, to) = if paper { ("Dark", "Switch to Dark") } else { ("Light", "Switch to Light") };
    let tall = px(grid.rail_row);
    let settings = PageId::Settings;
    let mut foot = Vec::new();
    if app.syncing {
        let inset = px(grid.unit * 3);
        foot.push(
            Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.label("Sync", true)])
                .with(Modifier::FillMaxWidth)
                .with(Modifier::Padding(0, inset, 0, inset)),
        );
    }
    let help = app.dialogs.last().is_some_and(|dialog| dialog.title(app) == super::help::TITLE_TOUCH);
    foot.push(cell("Gestures", HELP, "?", help, tall));
    foot.push(cell("Search", SEARCH, "Search", false, tall));
    foot.push(cell(settings.title(), &turn(settings), settings.title(), on == settings, tall));
    foot.push(cell(to, THEME, look, false, tall));
    let least = foot.len() as i32 * tall;
    let listed: Vec<PageId> = pages.iter().map(|p| p.id()).filter(|p| p.numeral().is_some()).collect();
    // The pages share what the foot leaves, and give way to a finger's least row before they scroll.
    let share = (height - least) as f32 / kit.density / listed.len() as f32;
    let each = kit.px(share.clamp(LEAST_ROW, grid.rail_row as f32));
    let cells = listed
        .into_iter()
        .map(|page| cell(page.title(), &turn(page), page.numeral().unwrap_or_default(), page == on, each))
        .collect();
    let scroll = vec![Modifier::FillMaxWidth, Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(STRIP))];
    let pages = Node::column(0, Bias::START, cells).outside(scroll).named(STRIP).weighted(1.0, true);
    Node::column(0, Bias::START, std::iter::once(pages).chain(foot).collect()).outside(vec![
        Modifier::Width(px(grid.strip)),
        Modifier::FillMaxHeight,
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
    ])
}

fn tone(kit: &Kit, active: bool) -> skia_safe::Color {
    if active { kit.colors.ink } else { kit.colors.quiet }
}

/// The pages a phone's tabs hold, in the index's order (`TABS`): Present, the World, Shootout and the Mapper are in More.
/// Apart from Kotlin on purpose: Duel has Shootout's place (kai, 23 December 2026; `docs/usability/first-deck.md`). Duel stays
/// in More as well, where what it is for is said beside it.
const TABS: [PageId; 7] =
    [PageId::Builder, PageId::Decks, PageId::Siding, PageId::Format, PageId::Prep, PageId::Duel, PageId::Settings];

/// How tall a phone's tabs are along its bottom, in dp.
pub(super) const TABS_DP: i32 = pane_budget::PHONE_TABS;

/// One tab: its numeral over its name, or lying down its name alone, since a numeral by itself said nothing to someone new
/// (`docs/usability/first-deck.md`).
fn tab(kit: &Kit, page: PageId, active: bool, compact: bool) -> Node {
    let mut said = Vec::new();
    match page.numeral().filter(|_| !compact) {
        Some(numeral) => said.push(kit.label(numeral, !active)),
        // An empty line in its place keeps every name on one line along the bottom.
        None if !compact => said.push(Node::space().with(Modifier::Height(kit.px(16.0)))),
        None => {}
    }
    said.push(kit.label(page.title(), !active));
    Node::column_along(0, Along::At(Bias::CENTER), Bias::CENTER, said)
}

/// What a press on a tab is; its name is said for it, over its own words.
fn tabbed(page: PageId, active: bool) -> Press {
    Press { label: Some(page.title().into()), shows_words: false, ..place(page, active) }
}

/// The least between two names of the tabs, and the tabs' two lines at the kit's own size with 4 dp over and under, in dp.
const TAB_GAP: f32 = 4.0;
const TAB_WORDS: f32 = 40.0;

/// A phone's index along the bottom, `width` pixels wide, under the thumbs: each tab as wide as its name and an even share of
/// what is left. The bar is as tall and as wide as it is, so its letters grow while every name is whole (B533).
pub(super) fn tabs(kit: &Kit, on: PageId, width: i32) -> Node {
    let grid = tokens().grid;
    let names = TABS.map(PageId::title);
    let room = width - 2 * kit.px((grid.unit * 2) as f32);
    let kit = &if kit.text_scale > 1.0 {
        let most = kit.fitted(&names, room - kit.px(TAB_GAP * names.len() as f32), 1.0).text_scale;
        kit.clone().with_text(most.min(TABS_DP as f32 / TAB_WORDS).max(1.0))
    } else {
        kit.clone()
    };
    let wide = |page: PageId| kit.width_of(page.title(), Role::Label) as f32 / kit.density;
    let gutter = grid.gutter as f32;
    let gap = if kit.text_scale > 1.0 {
        let left = room as f32 / kit.density - TABS.into_iter().map(wide).sum::<f32>();
        (left / names.len() as f32).clamp(0.0, gutter)
    } else {
        gutter
    };
    let cells = TABS
        .into_iter()
        .map(|page| {
            tab(kit, page, page == on, false)
                .outside(vec![here(page == on), Modifier::Press(tabbed(page, page == on)), Modifier::FillMaxHeight])
                .weighted(wide(page) + gap, true)
        })
        .collect();
    Node::row(0, Bias::START, cells).outside(vec![
        Modifier::FillMaxWidth,
        Modifier::Height(kit.px(TABS_DP as f32)),
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
        Modifier::Padding(kit.px((grid.unit * 2) as f32), 0, kit.px((grid.unit * 2) as f32), 0),
    ])
}

/// The same lying down, along the left: the names, which scroll, and Search, which stays put.
pub(super) fn side_tabs(kit: &Kit, app: &App, on: PageId, height: i32) -> Node {
    let grid = tokens().grid;
    // Its words no larger than it is wide, 2 dp either side.
    let room = kit.px(grid.strip as f32 - 4.0);
    let kit =
        &TABS.into_iter().fold(kit.fitted(&["Search"], room, 1.0), |kit, page| kit.fitted(&[page.title()], room, 1.0));
    // The pages share the height, and give way to a little under a finger's least row; Search, which More has as well, goes before any of them
    // is out of sight. Where they scroll all the same, a name is cut at the foot, which says that there are more.
    let (all, least, usual) = (TABS.len() as i32, kit.px(LEAST_TAB), kit.px(PHONE_ROW));
    let search_fits = height >= (all + 1) * least;
    let tall = if search_fits { height / (all + 1) } else { height / all };
    let tall = if tall >= least {
        tall.min(usual)
    } else {
        let whole = ((height as f32 / least as f32) - CUT).floor().max(1.0);
        (height as f32 / (whole + CUT)) as i32
    };
    let row = |node: Node, press: Press| {
        node.outside(vec![Modifier::FillMaxWidth, Modifier::Height(tall), Modifier::Press(press)])
    };
    let cells = TABS
        .into_iter()
        .map(|page| row(tab(kit, page, page == on, true), tabbed(page, page == on)).outside(vec![here(page == on)]))
        .collect();
    let pages = Node::column(0, Bias::START, cells)
        .outside(vec![Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(STRIP))])
        .named(STRIP)
        .weighted(1.0, true);
    let search = Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.label("Search", false)]);
    let search = row(search, Press::labelled(SEARCH, "Search").caption("Search"));
    let parts = std::iter::once(pages).chain(search_fits.then_some(search)).collect();
    Node::column(0, Bias::START, parts).outside(vec![
        Modifier::Width(kit.px(grid.strip as f32)),
        Modifier::FillMaxHeight,
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
    ])
}
