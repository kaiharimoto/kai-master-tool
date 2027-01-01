//! The reader's window (`ReaderPage`, `GuideContents`, `PassagePreview`): its bar, the guide's list with only the rows in
//! sight made, the contents beside it or over it, and the sheet a reference opens.

use std::rc::Rc;

use neue_core::ai::report::book::book_grid;
use neue_core::kotlin;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::card;
use super::contents::{Title, rail_opacity};
use super::item::{Page, WRITE};
use super::list::{List, first_at};
use super::page::{
    BEGIN, CLEAR, CLOSE, CONTENTS, COVER, DRAWER, EDIT, FIND, GO, HEAD_ROOM, HEADING, INDEX, LIST, OTHER, RETURN,
    Reader, SHARE, SHEET, SHEET_BACK, SHEET_CLOSE, SHEET_GO, STILL, STYLE, SUGGEST, TOOLS, UPDATE,
};
use super::tools;
use crate::parts;
use crate::shell::{App, WALL};
use crate::sync;

/// The bar's height, in dp.
const BAR: f32 = 48.0;

/// The reader over a window `size` pixels.
pub fn window(reader: &Reader, kit: &Kit, app: &App, size: (i32, i32)) -> Node {
    let strip = strip(reader, kit, size);
    let bar = kit.px(BAR);
    let tall = list_tall(reader, kit, size);
    let mut layers = Vec::new();
    let list = reader.has_pages().then(|| reader.list(kit, app, size.0)).flatten();
    let view = list.as_ref().map(|list| View::of(reader, kit, app, list, (size.0, tall)));
    layers.push(((0, 0), top(reader, kit, (size.0, &app.builder.name), view.as_ref())));
    match &view {
        Some(view) => layers.push(((0, size.1 - tall), view.page())),
        None => layers.push(((0, bar), empty(reader, kit, app, (size.0, tall)))),
    }
    layers.extend(strip.map(|strip| ((0, bar), strip)));
    if let Some(view) = &view {
        layers.extend(view.sheet(size));
        layers.extend(view.drawer(size));
    }
    layers.extend(rested(reader, kit, size));
    let (at, nodes) = layers.into_iter().unzip();
    Node::place(at, nodes).with(Modifier::FillMaxSize)
}

/// How tall the list is in a window `width` by `height` pixels.
pub fn list_tall(reader: &Reader, kit: &Kit, (width, height): (i32, i32)) -> i32 {
    let strip = strip(reader, kit, (width, height))
        .map_or(0, |strip| measure(&strip, Constraints::up_to(width, INFINITY)).bounds.height);
    (height - kit.px(BAR) - strip).max(0)
}

/// What stands under the bar while the guide is written in by hand, or marked up.
fn strip(reader: &Reader, kit: &Kit, (width, height): (i32, i32)) -> Option<Node> {
    // Where a soft keyboard leaves too little room for both it goes, unless it is what is being written in.
    if height < kit.px(BAR + HEAD_ROOM) && !reader.suggestions.names_pass() {
        return None;
    }
    if let Some(marks) = reader.marking(kit) {
        return Some(marks.strip(&reader.writer).outside(vec![Modifier::Width(width)]));
    }
    if !reader.authoring() {
        return None;
    }
    let opens = ActionStyle { opens: true, ..ActionStyle::default() };
    let mut row = vec![
        kit.words("Choose a heading or passage to edit.", false, true).weighted(1.0, true),
        kit.action("Edit title", opens).pressing(Press::new(HEADING)),
    ];
    if !reader.bar(kit, width).compact {
        row.push(kit.action("Writing style", opens).pressing(Press::new(STYLE)));
    }
    let side = kit.px(16.0);
    let row = Node::row(0, Bias::CENTER, row);
    Some(row.outside(vec![Modifier::Width(width), Modifier::Padding(side, 0, side, 0)]))
}

fn two(n: usize) -> String {
    format!("{n:02}")
}

/// The words of the bar, by how much room there is for them.
fn top(reader: &Reader, kit: &Kit, (width, deck): (i32, &str), view: Option<&View<'_>>) -> Node {
    let room = reader.bar(kit, width);
    let (compact, short) = (room.compact, room.short);
    let pages = reader.has_pages();
    let (authoring, suggesting) = (reader.authoring(), reader.suggesting);
    let plain = ActionStyle::default();
    let on = |on: bool| ActionStyle { toggled: Some(on), ..plain };
    // What is not on is something to press, and in ink: quiet, it read as switched off for good.
    let turns = |on: bool| ActionStyle { toggled: on.then_some(true), ..plain };
    let opens = ActionStyle { opens: true, ..plain };
    let act = |words: &str, style: ActionStyle, press: Press| kit.action(words, style).pressing(press);
    let mut row = vec![kit.glyph("\u{d7}", false, false).pressing(Press::labelled(CLOSE, "Close"))];
    if pages && room.contents {
        row.push(act("Contents", on(reader.contents), Press::new(INDEX)));
    }
    let mut named = Vec::new();
    if !compact || !pages {
        named.push(kit.label("Player's guide", true));
        let title = reader.book.as_ref().map_or(deck, |book| book.title.as_str());
        named.push(kit.nu_text(title, Role::TextMedium, kit.colors.ink, Some(1), TextAlign::Left));
    }
    row.push(Node::column(0, Bias::START, named).weighted(1.0, true));
    let stale = reader.stale();
    if let (true, Some(book)) = (pages, &reader.book) {
        match (reader.trail.previous(), view.and_then(|v| v.here.0)) {
            (Some(before), _) if room.back => {
                let press = Press::new(RETURN).caption(format!("Back to {}", before.title));
                row.push(act("Back", plain, press));
            }
            (None, Some(chapter)) if room.count => {
                let count = format!("{}/{}", two(chapter + 1), two(book.chapters.len()));
                row.push(kit.words_line(&count, true, TextAlign::Left));
            }
            _ => {}
        }
        if !suggesting && room.edit {
            let (words, caption) = if authoring { ("Done", "Finish editing") } else { ("Edit", "Edit the guide") };
            row.push(act(words, turns(authoring), Press::new(EDIT).caption(caption)));
        }
        if !authoring && !compact {
            let words = if suggesting { "Suggesting" } else { "Suggest" };
            row.push(act(words, turns(suggesting), Press::new(SUGGEST)));
        }
        if !compact {
            row.push(act("Share", opens, Press::new(SHARE)));
        }
        if room.update {
            row.push(act(if stale { "Update (!)" } else { "Update" }, plain, Press::new(UPDATE)));
        }
    }
    let more = if !room.update && stale { "More (!)" } else { "More" };
    row.push(act(more, opens, Press::new(TOOLS)));
    let side = kit.px(if short { 4.0 } else { 12.0 });
    Node::row(kit.px(if compact { 0.0 } else { 8.0 }), Bias::CENTER, row).outside(vec![
        Modifier::Width(width),
        Modifier::Height(kit.px(BAR)),
        Modifier::Padding(side, 0, side, 0),
    ])
}

/// The guide as it stands in the window: where its list is, and what is in sight.
struct View<'a> {
    reader: &'a Reader,
    kit: &'a Kit,
    app: &'a App,
    list: &'a Rc<List>,
    tops: Rc<Vec<i32>>,
    /// How far down it is.
    by: i32,
    /// The list's room, in pixels.
    room: (i32, i32),
    /// The chapter and section at its top.
    here: (Option<usize>, Option<String>),
    /// Whether the wheel is the reader's: nothing else is open over it.
    first: bool,
}

impl<'a> View<'a> {
    fn of(reader: &'a Reader, kit: &'a Kit, app: &'a App, list: &'a Rc<List>, room: (i32, i32)) -> Self {
        let tops = reader.tops(kit, app, list, room.0);
        let by = reader.down(app, &tops, room.1);
        let here = reader.here(list, &tops, (by, room.1, reader.head(kit, list)), reader.end_room());
        let first = app.top_dialog().is_some_and(|d| (d as &dyn std::any::Any).is::<Reader>());
        View { reader, kit, app, list, tops, by, room, here, first }
    }

    fn px(&self, dp: f32) -> i32 {
        self.kit.px(dp)
    }

    /// The bar's own words are drawn over; what is under it here is the guide, its head and the contents beside it.
    fn page(&self) -> Node {
        let mut layers = vec![((0, 0), self.rows(self.reader.previewing()))];
        layers.extend(self.head());
        layers.extend(self.rail());
        let (at, nodes) = layers.into_iter().unzip();
        Node::place(at, nodes).outside(vec![
            Modifier::Width(self.room.0),
            Modifier::Height(self.room.1),
            Modifier::Clip,
        ])
    }

    /// The rows in sight, on a sheet of paper as tall as them all.
    fn rows(&self, still: bool) -> Node {
        let (tops, by) = (&self.tops, self.by);
        let made = self.reader.drawing(self.kit, self.app, self.list, (false, false), |page| {
            in_sight(page, tops, (by, self.room.1), self.room.0)
        });
        let (at, nodes) = made.unwrap_or_default();
        let end = tops.last().copied().unwrap_or(0);
        let whole = end + self.reader.end_room();
        let (mut at, mut nodes) = (at, nodes);
        if let Some(orphans) = self.reader.marking(self.kit).and_then(|marks| marks.orphans()) {
            let lay = &self.list.shape.lay;
            let wide = self.px(lay.column * lay.scale);
            at.push((Bias::CENTER.place(wide, self.room.0) + self.px(self.reader.shift(lay)), end));
            nodes.push(orphans.outside(vec![Modifier::Width(wide)]));
        }
        let name = if still || !self.first { STILL } else { LIST };
        scrolled(self.kit, Node::place(at, nodes), (self.room.0, whole), by, name)
            .outside(vec![Modifier::Width(self.room.0), Modifier::Height(self.room.1)])
    }

    /// The running head, once the chapter's own opener has gone under it.
    fn head(&self) -> Option<((i32, i32), Node)> {
        if self.room.1 < self.px(HEAD_ROOM) {
            return None;
        }
        let book = self.reader.book.as_ref()?;
        let row = self.list.rows.get(first_at(&self.tops, self.by)).filter(|r| !r.opener)?;
        let at = usize::try_from(row.chapter).ok()?;
        let chapter = book.chapters.get(at)?;
        let lay = &self.list.shape.lay;
        let head = self.reader.drawing(self.kit, self.app, self.list, (false, false), |page| {
            let made = self.list.made(format!("head/{at}"), || {
                let flow = page.flows.chapters()?;
                Some(flow.running_head(i32::try_from(at + 1).ok(), &chapter.title, "").drawing)
            })?;
            Some(self.reader.pictures.view(page.look, &made, lay.scale, None, None))
        })??;
        let wide = self.px(lay.column * lay.scale);
        let left = Bias::CENTER.place(wide, self.room.0) + self.px(self.reader.shift(lay));
        let node = head.outside(vec![
            Modifier::Width(wide),
            // What has gone under it is out of sight, and out of reach.
            Modifier::Press(Press::hold()),
            Modifier::Ground(Ground::Paper(self.kit.colors.paper)),
            Modifier::Padding(0, self.px(lay.grid.head_line * lay.scale), 0, self.px(lay.grid.line() * lay.scale)),
        ]);
        Some(((left, 0), node))
    }

    /// The contents beside the page, which come with the first chapter and stand still from then on.
    fn rail(&self) -> Option<((i32, i32), Node)> {
        let lay = &self.list.shape.lay;
        if !self.reader.contents || self.reader.drawer() || self.reader.previewing() {
            return None;
        }
        let top =
            if self.reader.suggesting { 0 } else { self.reader.rail_top(self.list, &self.tops, self.by, self.room.1) };
        let seen = if self.reader.suggesting { 1.0 } else { rail_opacity(top, self.room.1) };
        // The first chapter opens out as they come, before it is under the running head.
        let before = first_at(&self.tops, self.by) < self.list.first_chapter.unwrap_or(0);
        let chapter = if self.here.0.is_none() && before { Some(0) } else { self.here.0 };
        let pad = self.px(12.0);
        let contents = self.outline(0, self.px(24.0), true).unwrap_or_else(|| self.contents(chapter));
        let node = contents.outside(vec![
            Modifier::Alpha(seen),
            Modifier::Width(self.px(lay.rail)),
            Modifier::Height(self.room.1),
            Modifier::Padding(0, pad, pad, 0),
        ]);
        Some(((self.px(lay.edge), top), node))
    }

    /// The outline in the contents' place, while the guide is marked up.
    fn outline(&self, around: i32, below: i32, wide: bool) -> Option<Node> {
        let outline = self.reader.marking(self.kit)?.outline(wide);
        let name = if self.first { CONTENTS } else { "still:reader-contents" };
        let list = outline.outside(vec![
            Modifier::FillMaxWidth,
            Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(CONTENTS)),
            Modifier::Padding(around, around, around, around + below),
        ]);
        Some(list.outside(vec![Modifier::FillMaxSize]).named(name))
    }

    /// `GuideContents`: the search, and the chapters with the sections of the one open, or what the search finds.
    fn contents(&self, chapter: Option<usize>) -> Node {
        let (kit, reader) = (self.kit, self.reader);
        let query = reader.query.field.text();
        let writing = reader.finding.then_some(&reader.query);
        let (said, caret) = parts::written(writing, FIND, query);
        let field = kit.field_typed(said, None, "Search guide", caret, None);
        let field = field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(FIND))]).named(FIND);
        let field = field.outside(vec![Modifier::Describes("Search guide text, titles and cards".into())]);
        let beside = if query.is_empty() {
            kit.action("Cover", ActionStyle { goes: true, ..ActionStyle::default() }).pressing(Press::new(COVER))
        } else {
            kit.action("Clear", ActionStyle::default()).pressing(Press::new(CLEAR))
        };
        let search = Node::row(0, Bias::CENTER, vec![field.weighted(1.0, true), beside]).with(Modifier::FillMaxWidth);
        let titles = reader.titles(chapter);
        let open = chapter.and_then(|i| reader.book.as_ref()?.chapters.get(i)).map(|c| c.id.clone());
        let here = self.here.1.clone().or_else(|| open.clone());
        let mut column = Vec::new();
        if titles.is_empty() {
            column.push(kit.words("No matches", false, true));
        }
        for (i, title) in titles.iter().enumerate() {
            if !title.part.is_empty() {
                let above = if i == 0 { 0 } else { self.px(24.0) };
                let part = kit.words(&title.part, true, false);
                column.push(part.with(Modifier::Padding(0, above, 0, self.px(8.0))));
            }
            let current = [&open, &here].iter().any(|id| id.as_ref() == Some(&title.id));
            column.push(self.title(title, current));
        }
        let status = Modifier::Padding(0, self.px(32.0), 0, 0);
        if crate::sync::on(self.app) {
            column.push(sync_status(kit, self.app, &self.reader.deck).outside(vec![Modifier::FillMaxWidth, status]));
        }
        let name = if self.first { CONTENTS } else { "still:reader-contents" };
        let list = Node::column(0, Bias::START, column).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(CONTENTS)),
            Modifier::Padding(0, 0, self.px(12.0), self.px(24.0)),
        ]);
        let list = list.outside(vec![Modifier::FillMaxSize]).named(name);
        let list = list.outside(vec![Modifier::Padding(0, self.px(12.0), 0, 0)]).weighted(1.0, true);
        Node::column(0, Bias::START, vec![search, list]).with(Modifier::FillMaxSize)
    }

    /// A row of the contents.
    fn title(&self, title: &Title, current: bool) -> Node {
        let kit = self.kit;
        let quiet = !current && (title.section || !title.matched);
        let words = |text: &str, quiet: bool, lines: Option<usize>| {
            let role = if current { Role::TextMedium } else { Role::Text };
            let ink = if quiet { kit.colors.quiet } else { kit.colors.ink };
            kit.nu_text(text, role, ink, lines, TextAlign::Left)
        };
        let number = title.number.map(two).unwrap_or_default();
        let mut said = vec![words(&title.text, quiet && title.excerpt.is_empty(), None)];
        if !title.excerpt.is_empty() {
            said.push(kit.nu_text(&title.excerpt, Role::Text, kit.colors.quiet, Some(2), TextAlign::Left));
        }
        let number = words(&number, quiet, None)
            .outside(vec![Modifier::Width(self.px(32.0 * kit.letters(14.0).max(14.0) / 14.0))]);
        let said = Node::column(0, Bias::START, said).weighted(1.0, true);
        let least = if kit.touch {
            48.0
        } else if title.section {
            32.0
        } else {
            40.0
        };
        Node::row(0, Bias::CENTER, vec![number, said]).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Press(Press::new(format!("{GO}{}", title.id))),
            Modifier::HeightIn(self.px(least), INFINITY),
            Modifier::Padding(0, self.px(4.0), 0, self.px(4.0)),
        ])
    }

    /// The contents over the page, on the cover and in a narrow window.
    fn drawer(&self, (width, height): (i32, i32)) -> Vec<((i32, i32), Node)> {
        if !self.reader.drawer() {
            return Vec::new();
        }
        let bar = self.px(BAR);
        let wide = (width - self.px(24.0)).min(self.px(book_grid::PHONE.width));
        let veil = Node::space().outside(vec![
            Modifier::Width(width),
            Modifier::Height(height - bar),
            Modifier::Press(Press::new(DRAWER)),
            // A finger along contents that all fit scrolls nothing, the page under them least of all.
            Modifier::Named(format!("{WALL}contents")),
            Modifier::Ground(Ground::Veil(self.kit.colors.veil)),
        ]);
        let (outline, strip) = (self.outline(self.px(24.0), 0, false), strip(self.reader, self.kit, (wide, height)));
        let contents = outline.unwrap_or_else(|| {
            let pad = Modifier::Padding(self.px(24.0), self.px(16.0), self.px(12.0), 0);
            self.contents(self.here.0).outside(vec![pad])
        });
        // It stands over the strip, so it carries the strip itself, while the guide is marked up.
        let mut column: Vec<Node> = strip.filter(|_| self.reader.suggesting).into_iter().collect();
        column.push(contents.weighted(1.0, true));
        let contents = Node::column(0, Bias::START, column).outside(vec![
            Modifier::Width(wide),
            Modifier::Height(height - bar),
            Modifier::Press(Press::hold()),
            Modifier::Ground(Ground::Paper(self.kit.colors.paper)),
        ]);
        vec![((0, bar), veil), ((0, bar), contents)]
    }

    /// `PassagePreview`: what a reference goes to, on a sheet over the page it was followed from.
    fn sheet(&self, (width, height): (i32, i32)) -> Vec<((i32, i32), Node)> {
        let wide = self.reader.sheet_wide(self.kit);
        let Some(list) = self.reader.sheet(self.kit, self.app, wide) else { return Vec::new() };
        let kit = self.kit;
        let bar = self.px(BAR);
        let plain = ActionStyle::default();
        let close = Press::new(SHEET_CLOSE).caption("Return to your place");
        let mut row = vec![kit.action("Close", plain).pressing(close)];
        if self.reader.trail.nested() {
            row.push(kit.action("Back", plain).pressing(Press::new(SHEET_BACK).caption("Previous preview")));
        }
        let title = kit.label(&self.reader.sheet_title(), true);
        row.push(title.with(Modifier::Padding(self.px(8.0), 0, self.px(8.0), 0)).weighted(1.0, true));
        let go = ActionStyle { goes: true, ..plain };
        row.push(kit.action("Continue here", go).pressing(Press::new(SHEET_GO)));
        let head = Node::row(0, Bias::CENTER, row).outside(vec![
            Modifier::Width(wide),
            Modifier::Height(bar),
            Modifier::Padding(self.px(8.0), 0, self.px(8.0), 0),
        ]);
        let tops = self.reader.sheet_tops(kit, self.app, &list, wide);
        let whole = tops.last().copied().unwrap_or(0) + self.px(64.0);
        let tall = (height - bar).max(0);
        let by = self.app.scrolled(SHEET).min(whole - tall).max(0);
        let made =
            self.reader.drawing(kit, self.app, &list, (false, true), |page| in_sight(page, &tops, (by, tall), wide));
        let (at, nodes) = made.unwrap_or_default();
        let name = if self.first { SHEET } else { "still:reader-sheet" };
        let rows = scrolled(kit, Node::place(at, nodes), (wide, whole), by, name)
            .outside(vec![Modifier::Width(wide), Modifier::Height(tall)]);
        let sheet = Node::column(0, Bias::START, vec![head, rows]).outside(vec![
            Modifier::Width(wide),
            Modifier::Height(height),
            Modifier::Press(Press::hold()),
            Modifier::Ground(Ground::Paper(kit.colors.paper)),
            Modifier::Clip,
        ]);
        let mut layers = Vec::new();
        if self.list.shape.lay.desktop {
            let veil = kit.colors.veil;
            let veil = veil.with_a((f32::from(veil.a()) * 0.4).round() as u8);
            layers.push((
                (0, 0),
                Node::space().outside(vec![
                    Modifier::Width(width),
                    Modifier::Height(height),
                    Modifier::Press(Press::labelled(SHEET_CLOSE, "Return to your place")),
                    Modifier::Ground(Ground::Veil(veil)),
                ]),
            ));
        }
        layers.push(((width - wide, 0), sheet));
        layers
    }
}

/// The rows of a list whose tops are `tops` that show `by` pixels down it, `tall` in sight.
fn in_sight(page: &Page<'_, '_>, tops: &[i32], (by, tall): (i32, i32), room: i32) -> (Vec<(i32, i32)>, Vec<Node>) {
    let first = first_at(tops, by);
    let shown = (first..page.list.rows.len()).take_while(|i| tops[*i] < by + tall).filter(|i| tops[i + 1] > tops[*i]);
    let drawn = |i: usize| {
        let ((x, _), node) = page.row(i, room);
        ((x, tops[i]), node)
    };
    if page.app.listened {
        return super::aloud::told(page, tops, &shown.collect::<Vec<_>>(), room, &drawn);
    }
    shown.map(drawn).unzip()
}

/// `inside`, `size` pixels whole, in the box called `name`, `by` pixels down.
fn scrolled(kit: &Kit, inside: Node, size: (i32, i32), by: i32, name: &str) -> Node {
    inside
        .outside(vec![Modifier::Width(size.0), Modifier::Height(size.1)])
        .outside(vec![Modifier::VerticalScrolled(kit.px(30.0), by)])
        .named(name)
}

/// `GuideSync`: whether another device has `deck`'s guide as it is here, as wide as there is room, and Sync now beside it, or
/// under it where that is too little; and Review copies where a sync kept the originals of two edits that met.
pub(super) fn sync_status(kit: &Kit, app: &App, deck: &str) -> Node {
    let (own, said) = (kit.clone(), sync::guide_status(app, deck));
    let (on, running) = (sync::on(app), sync::running(app));
    let words = move |room: Constraints| {
        let words = own.words(&said, false, true);
        let now = on.then(|| {
            let press = Press::new(tools::SYNC_NOW).unless(running, Some("Sync in progress"));
            own.action("Sync now", ActionStyle { disabled: running, ..ActionStyle::default() }).pressing(press)
        });
        match (room.max_width < own.px(264.0), now) {
            (true, None) => words,
            (true, Some(now)) => {
                Node::column(own.px(8.0), Bias::START, vec![words, now.outside(vec![own.flush_start()])])
            }
            (false, None) => words.outside(vec![Modifier::FillMaxWidth]),
            (false, Some(now)) => {
                Node::row(own.px(12.0), Bias::CENTER, vec![words.weighted(1.0, true), now]).with(Modifier::FillMaxWidth)
            }
        }
    };
    let status = Node::build((Bias::START, Bias::START), words).with(Modifier::FillMaxWidth);
    if sync::guide_recoveries(app, deck).is_empty() {
        return status;
    }
    let review = kit.action("Review copies", ActionStyle { opens: true, ..ActionStyle::default() });
    let review = review.pressing(Press::new(tools::COPIES)).outside(vec![kit.flush_start()]);
    Node::column(kit.px(8.0), Bias::START, vec![status, review]).with(Modifier::FillMaxWidth)
}

/// What a name rested on is, at the side of the window it is not on.
fn rested(reader: &Reader, kit: &Kit, (width, height): (i32, i32)) -> Option<((i32, i32), Node)> {
    let shown = reader.preview.as_ref()?;
    let grid = tokens().grid;
    let span = (4 * grid.module + 3 * grid.gutter) as f32;
    let wide = kit.px(span.min(width as f32 / kit.density * 0.46));
    let mut column = vec![match &shown.topic.card {
        Some(of) => card::heading(kit, of, None),
        None => kit.nu_text(&shown.topic.name, Role::Title, kit.colors.ink, Some(3), TextAlign::Left),
    }];
    if !kotlin::is_blank(&shown.topic.description) {
        column.push(kit.words(&shown.topic.description, false, false));
    }
    let pad = kit.px(24.0);
    let box_of = Node::column(kit.px(16.0), Bias::START, column).outside(vec![
        Modifier::Width(wide),
        Modifier::Ground(Ground::Over(kit.colors.paper)),
        Modifier::Padding(pad, pad, pad, pad),
    ]);
    let across = if shown.on_left { Bias::START } else { Bias::END };
    let whole = Node::stack((across, Bias::CENTER), vec![box_of])
        .outside(vec![Modifier::Width(width), Modifier::Height(height)]);
    Some(((0, 0), whole))
}

/// `Empty`: no guide yet, and what there is instead.
fn empty(reader: &Reader, kit: &Kit, app: &App, (width, height): (i32, i32)) -> Node {
    let ai = reader.assistant(app);
    let mut column = vec![kit.label("Player's guide", true), kit.title("No guide yet", false)];
    if reader.unreadable {
        column.push(kit.words(
            "The guide\u{2019}s file is there but this version cannot read it. It is left as it is.",
            false,
            false,
        ));
    }
    if crate::sync::on(app) {
        column.push(sync_status(kit, app, &reader.deck));
    }
    if let Some((id, title)) = reader.others.first() {
        let more = if reader.others.len() > 1 { ". See Decks for all guides." } else { "." };
        column.push(kit.words(&format!("Guides belong to a saved deck. Another deck has a guide{more}"), false, true));
        let go = ActionStyle { goes: true, ..ActionStyle::default() };
        let open = kit.action(&format!("Open {title}"), go).pressing(Press::new(format!("{OTHER}{id}")));
        column.push(open.outside(vec![kit.flush_start()]));
    }
    column.push(kit.words(
        "A guide is a small book about this deck, to read before an event or to give to a friend.",
        false,
        false,
    ));
    // A file this version cannot read is never begun again over.
    if !reader.unreadable {
        let goes = ActionStyle { goes: true, ..ActionStyle::default() };
        let mine = kit.action("Write it myself", goes).pressing(Press::new(BEGIN));
        column.push(mine.outside(vec![kit.flush_start()]));
        column.push(kit.words("Begin with one paragraph. Add more whenever you like.", false, true));
    }
    let off = !reader.on_builder(app);
    let style = ActionStyle { primary: true, goes: true, disabled: off, ..ActionStyle::default() };
    let press = Press::new(WRITE).unless(off, Some("Open the deck in the builder first"));
    if app.settings().ai.enabled {
        let write = kit.action(&format!("Have {ai} write it"), style).pressing(press);
        column.push(write.outside(vec![kit.flush_start()]));
        let does = "It reads the deck and writes a chapter at a time: ten minutes or so. You can change every word.";
        column.push(kit.words(does, false, true));
    }
    let pad = kit.px(24.0);
    let words = Node::column(kit.px(14.0), Bias::START, column).outside(vec![Modifier::WidthIn(0, kit.px(480.0))]);
    Node::stack((Bias::CENTER, Bias::CENTER), vec![words])
        .outside(vec![
            Modifier::Width(width),
            Modifier::Height(height),
            Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(LIST)),
            Modifier::Padding(pad, pad, pad, pad),
        ])
        .named(LIST)
}
