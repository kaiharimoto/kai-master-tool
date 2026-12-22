//! The frame every page stands in (`shell/Shell.kt`, `shell/PhoneShell.kt`, `NeueApp.kt`): the window's bar, the page under
//! it, and what stands over both. A page is a [`Page`]; the pages are listed once, in [`crate::pages::all`], and nothing here
//! names one of them but home.

mod app;
mod page;

use neue_core::layout::pane_budget;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, Placed, measure};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

pub use app::{App, Held};
pub use page::{Bar, Claim, Drawn, Items, Page, PageId, Room};

use crate::desk::{Input, Outcome};
use crate::{pages, phone};

/// The window's own state (`NeueState`): the page on show and every page there is.
pub struct Shell {
    pages: Vec<Box<dyn Page>>,
    on: PageId,
}

impl Default for Shell {
    fn default() -> Self {
        Shell::new()
    }
}

impl Shell {
    /// Every page, open on the builder.
    pub fn new() -> Self {
        Shell { pages: pages::all(), on: PageId::Builder }
    }

    /// The page on show.
    pub fn page(&self) -> PageId {
        self.on
    }

    /// The page called `id`; every one is in the list, which a test holds.
    fn at(&self, id: PageId) -> usize {
        self.pages.iter().position(|p| p.id() == id).unwrap_or(0)
    }

    fn shown(&self) -> &dyn Page {
        self.pages[self.at(self.on)].as_ref()
    }

    /// Turns to `page`, `about` what it is to open: the page on show closes, and the other opens.
    pub fn go(&mut self, app: &mut App, page: PageId, about: Option<&str>) {
        let (from, to) = (self.at(self.on), self.at(page));
        if from != to {
            self.pages[from].close(app);
        }
        self.on = page;
        if from != to || about.is_some() {
            self.pages[to].open(app, about);
        }
    }

    /// The whole window, `width` × `height` pixels at the kit's density.
    pub fn draw(&self, kit: &Kit, app: &App, width: i32, height: i32) -> Node {
        // A frame: the pictures' requests made in the frames before are in Coil's memory cache now.
        app.faces.frame();
        let form = app.builder.form;
        let page = self.shown();
        let top = kit.px(if form.phone() { pane_budget::PHONE_BAR } else { tokens().grid.bar } as f32);
        let room = Room { left: 0, top, width, height: height - top };
        let body = page.body(kit, app, room);
        let bar = if form.phone() { phone_bar(kit, app, page) } else { title_bar(kit, app, page, room, width) };
        let under = Node::column(0, Bias::START, vec![bar, body.weighted(1.0, true)]).with(Modifier::FillMaxSize);
        let over = page.over(kit, app, (width, height));
        if over.is_empty() {
            return under;
        }
        Node::stack((Bias::START, Bias::START), std::iter::once(under).chain(over).collect())
            .with(Modifier::FillMaxSize)
    }

    /// The window laid out.
    pub fn lay_out(&self, kit: &Kit, app: &App, width: i32, height: i32) -> Placed {
        measure(&self.draw(kit, app, width, height), Constraints::fixed(width, height))
    }

    /// One input at `time` (milliseconds on any steady clock), against the window as it was last laid out.
    pub fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        let at = self.at(self.on);
        let mut outcome = self.pages[at].input(app, drawn, input, time);
        if let Some((page, about)) = app.take_going() {
            self.go(app, page, about.as_deref());
            outcome.redraw = true;
        }
        outcome
    }

    /// After the window is laid out again: what is under a pointer that did not move. Whether that changes what is drawn.
    pub fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let at = self.at(self.on);
        self.pages[at].settle(app, drawn)
    }

    /// Whether the page on show needs ticks now.
    pub fn waits(&self, app: &App) -> bool {
        self.shown().waits(app)
    }
}

/// The window's one bar (`TitleBar`): where you are, the page's subject from its own edge, its actions, and Full screen.
fn title_bar(kit: &Kit, app: &App, page: &dyn Page, room: Room, width: i32) -> Node {
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    let window = width as f32 / kit.density;
    // Where you are (`Place`): the page's numeral and name, which open the index.
    let mut place = Vec::new();
    if let Some(numeral) = page.id().numeral() {
        place.push(kit.label(numeral, false));
    }
    place.push(kit.words_line(page.id().title(), false, TextAlign::Left));
    let place = Node::row(px(grid.unit * 3), Bias::CENTER, place)
        .with(Modifier::Describes(format!("{}: Open the index", page.id().title())));
    let bar = page.bar(kit, app, room);
    // `toEdge`: widened so the page's subject starts on the page's edge, capped to keep the actions in view.
    let (edge, limit, switches) = match &bar {
        Bar::Own { edge, switches, .. } => (*edge, (window / 3.0).min(window - 1136.0), *switches),
        Bar::Claim(claim) => {
            let fallback = kit.px((grid.margin + 3 * grid.module + 2 * grid.gutter + grid.pane) as f32);
            (claim.subject.as_ref().map(|_| room.left + fallback), window / 3.0, true)
        }
    };
    let want = edge.map(|edge| (edge - px(grid.margin) - px(grid.gutter)).min(kit.px(limit)));
    let place = match want {
        Some(want) => Node::stack((Bias::START, Bias::START), vec![place]).with(Modifier::WidthIn(want, INFINITY)),
        None => place,
    };
    let mut row = vec![place];
    match bar {
        Bar::Own { items, .. } => {
            let room = width - 2 * px(grid.margin) - want.unwrap_or(0).max(0) - 3 * px(grid.gutter) - px(grid.line);
            row.push(items(room as f32 / kit.density).weighted(1.0, true));
        }
        Bar::Claim(claim) => row.extend(claimed(kit, claim)),
    }
    // `BarGap`: the bar's own switches are two gutters from the page's actions.
    row.push(Node::space());
    if switches {
        row.push(kit.glyph("\u{2197}", false, false).with(Modifier::Describes("Full screen".into())));
    }
    Node::row(px(grid.gutter), Bias::CENTER, row)
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Height(px(grid.bar)))
        .with(Modifier::Padding(px(grid.margin), 0, px(grid.margin), 0))
}

/// A page's claim on the bar: its subject, its detail and what stands after them, taking what its actions leave.
fn claimed(kit: &Kit, claim: Claim) -> Vec<Node> {
    let grid = tokens().grid;
    let mut said = Vec::new();
    said.extend(claim.subject.map(|subject| kit.title(&subject, false)));
    said.extend(claim.detail.map(|detail| kit.label(&detail, true)));
    said.extend(claim.after);
    let mut row = vec![Node::row(kit.px((grid.unit * 3) as f32), Bias::CENTER, said).weighted(1.0, true)];
    if !claim.actions.is_empty() {
        row.push(Node::row(kit.px(grid.gutter as f32), Bias::CENTER, claim.actions));
    }
    row
}

/// A phone's bar (`PhoneBar`): one line of where you are, or the page's own items.
fn phone_bar(kit: &Kit, app: &App, page: &dyn Page) -> Node {
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    let items = page.phone_bar(kit, app).unwrap_or_else(|| {
        let mut place = Vec::new();
        if let Some(numeral) = page.id().numeral() {
            place.push(kit.label(numeral, true));
        }
        place.push(kit.nu_text(page.id().title(), Role::Title, kit.colors.ink, Some(1), TextAlign::Left));
        vec![Node::row(px(grid.unit * 2), Bias::CENTER, place).weighted(1.0, true)]
    });
    Node::row(px(grid.unit * 3), Bias::CENTER, items)
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Height(px(pane_budget::PHONE_BAR)))
        .with(Modifier::Padding(px(phone::MARGIN_DP), 0, px(phone::MARGIN_DP), 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::{BuilderState, Form};
    use crate::faces::Faces;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;
    use neue_kit::fonts::Fonts;
    use neue_kit::tokens::Look;

    fn app() -> App {
        let builder = BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default(), "2026-12-15");
        App::new(builder, Faces::new())
    }

    fn kit(density: f32) -> Kit {
        Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), density)
    }

    /// What the window says of itself, in order.
    fn said(shell: &Shell, app: &App, (width, height): (i32, i32), density: f32) -> Vec<String> {
        shell.lay_out(&kit(density), app, width, height).readings().into_iter().map(|r| r.value).collect()
    }

    #[test]
    fn a_page_that_is_not_here_yet_says_so_under_its_own_name() {
        let (mut shell, mut app) = (Shell::new(), app());
        for page in PageId::ALL {
            shell.go(&mut app, page, None);
            assert_eq!(shell.page(), page);
            let words = said(&shell, &app, (1280, 800), 1.0);
            assert!(words.contains(&page.title().to_string()), "{page:?}: {words:?}");
            assert_eq!(page.numeral().is_none(), page == PageId::Settings);
            let missing = format!("{} is not in this version yet. The app you have now has it.", page.title());
            assert_eq!(words.contains(&missing), page != PageId::Builder, "{page:?}: {words:?}");
        }
        app.builder.form = Form::Phone { tall: true };
        shell.go(&mut app, PageId::Decks, None);
        let words = said(&shell, &app, (1080, 2340), 3.0);
        assert!(words.iter().any(|w| w == "02") && words.iter().any(|w| w == "Decks"), "{words:?}");
    }

    /// A page that writes down what it was asked, and turns to Prep when it is ticked.
    struct Diary;

    #[derive(Default)]
    struct Lines(Vec<String>);

    impl Held for Lines {
        fn make(_: &App) -> Self {
            Lines::default()
        }
    }

    impl Page for Diary {
        fn id(&self) -> PageId {
            PageId::Decks
        }
        fn body(&self, kit: &Kit, _: &App, room: Room) -> Node {
            kit.words(&format!("{room:?}"), false, false)
        }
        fn open(&mut self, app: &mut App, about: Option<&str>) {
            app.with(|lines: &mut Lines, _| lines.0.push(format!("open {about:?}")));
        }
        fn close(&mut self, app: &mut App) {
            app.with(|lines: &mut Lines, _| lines.0.push("close".into()));
        }
        fn input(&mut self, app: &mut App, _: &Drawn<'_>, _: Input<'_>, _: i64) -> Outcome {
            app.go(PageId::Prep, Some("an event".into()));
            Outcome::default()
        }
        fn bar<'a>(&'a self, _: &'a Kit, _: &'a App, _: Room) -> Bar<'a> {
            Bar::Claim(Claim { subject: Some("Subject".into()), detail: Some("Detail".into()), ..Claim::default() })
        }
    }

    #[test]
    fn a_page_opens_when_it_is_turned_to_and_closes_when_it_is_left() {
        let (mut shell, mut app) = (Shell::new(), app());
        let at = shell.at(PageId::Decks);
        shell.pages[at] = Box::new(Diary);
        app.go(PageId::Decks, Some("a deck".into()));
        let placed = shell.lay_out(&kit(1.0), &app, 1920, 1080);
        let drawn = Drawn { placed: &placed, size: (1920, 1080), density: 1.0 };
        assert!(shell.input(&mut app, &drawn, Input::Left, 0).redraw, "the page asked for is drawn");
        // Its room is the window less the bar, and its subject stands three modules in.
        let placed = shell.lay_out(&kit(1.0), &app, 1920, 1080);
        let read = |words: &str| placed.readings().into_iter().find(|r| r.value == words).map(|r| r.bounds);
        assert!(read("Room { left: 0, top: 48, width: 1920, height: 1032 }").is_some());
        assert_eq!(read("Subject").map(|b| b.x), Some(400));
        assert!(read("Detail").is_some());
        shell.go(&mut app, PageId::Decks, None);
        let drawn = Drawn { placed: &placed, size: (1920, 1080), density: 1.0 };
        shell.input(&mut app, &drawn, Input::Tick, 0);
        assert_eq!(shell.page(), PageId::Prep);
        let lines = &app.held::<Lines>().expect("the diary").0;
        assert_eq!(lines, &["open Some(\"a deck\")", "close"], "turning to the page on show opens nothing again");
    }
}
