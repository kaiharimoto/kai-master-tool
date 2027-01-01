//! The window's dialogs and its drawer (`NuDialog`, `NuDrawer`; NEUE-UI §6.10): words on a field of paper over the veil,
//! with no edge and no close button. Any page opens one from its own file with [`App::open_dialog`]; Esc, Back and a press
//! on the veil close the newest.

use std::any::Any;

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::key_chord::KeyChord;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::VEIL;
use super::app::App;
use super::field::Field;
use super::page::Drawn;

/// Whether a dialog stands after it was pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// It stays open.
    Stays,
    /// It closes.
    Closes,
}

/// Where a dialog stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stands {
    /// In the middle, on paper (`NuDialog`).
    #[default]
    Middle,
    /// The same, in the middle of its page and not of the window: the bar and the index stand clear of its veil.
    Page,
    /// Down the window's right side, on the veil itself (`NuDrawer`).
    Right,
    /// Over the whole window, bars and all, under any that stands in its middle (`StartScreen`).
    Whole,
    /// By what opened it, its corner at a place in the window's pixels and kept inside it, with no title, no actions and no
    /// veil: what it changes is seen as it does (`Overlays.show`).
    By(i32, i32),
    /// Over the whole window and every other, on no ground of its own (`Showcase`).
    Over,
    /// At a point of the window, kept inside it, over nothing but what it covers (`AnchoredBox`): on paper with no title,
    /// and a press anywhere else closes it.
    At(i32, i32),
    /// In the middle of the window on the veil, in a shape of its own ([`Dialog::whole`]): a card opened large.
    Own,
}

/// What the names of the parts of a dialog that are held and dragged begin with, rather than pressed.
pub const GRIP: &str = "grip:";

/// A hand on such a part, in its own pixels: the pointer, which is finger 0, or a finger by its number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Grip {
    /// It took hold.
    Down(i32, (f32, f32)),
    /// It moved.
    Moved(i32, (f32, f32)),
    /// It let go.
    Up(i32),
    /// The wheel turned over it, so many notches, positive toward the person.
    Wheel((f32, f32), f32),
}

/// A dialog. What it shows is read from the app as it is drawn; what a press on it does is [`Dialog::chose`]'s.
pub trait Dialog: Any {
    /// Its title.
    fn title(&self, app: &App) -> String;

    /// A sentence or two under its title.
    fn describes(&self, _app: &App) -> Option<String> {
        None
    }

    /// How wide its words are, in dp, where the window has the room.
    fn width(&self) -> f32 {
        let grid = tokens().grid;
        (5 * grid.module + 4 * grid.gutter) as f32
    }

    /// The same in a window this wide and high, in dp, for one that is as wide as the window lets it be.
    fn width_in(&self, _window: (f32, f32)) -> f32 {
        self.width()
    }

    /// Where it stands.
    fn stands(&self) -> Stands {
        Stands::Middle
    }

    /// Whether it is the first start's own, which goes on until the person ends it.
    fn sets_up(&self) -> bool {
        false
    }

    /// Whether it stands in the place of the one it was opened from, which is out of sight until it closes.
    fn replaces(&self) -> bool {
        false
    }

    /// Whether the window scrolls its body when it is too tall; not for one that scrolls itself.
    fn scrolls(&self) -> bool {
        true
    }

    /// How many pixels more its body may come to have by a choice made on it, `room` pixels wide. It stands as high as if it had them, so
    /// that what is above them keeps its place as the choice changes.
    fn grows(&self, _kit: &Kit, _app: &App, _room: i32) -> i32 {
        0
    }

    /// What it holds, `room` pixels wide.
    fn body(&self, _kit: &Kit, _app: &App, _room: i32) -> Option<Node> {
        None
    }

    /// Where the keys go on after a press of its own that they made, by the name of what is pressed there; none for one that leaves them where they are.
    fn leads(&self, _app: &App) -> Option<String> {
        None
    }

    /// Whether it asks how high its room is ([`Dialog::body_in`]), for one that scrolls parts of itself.
    fn fitted(&self) -> bool {
        false
    }

    /// What it holds in a room `width` × `height` pixels, for one that asks (`BoxWithConstraints`).
    fn body_in(&self, _kit: &Kit, _app: &App, _room: (i32, i32)) -> Node {
        Node::space()
    }

    /// The least height, in dp, in which a body that scrolls parts of itself can be used, `room` pixels wide. Where the window
    /// leaves less, the whole dialog scrolls round a body a third as tall again.
    fn least(&self, _kit: &Kit, _app: &App, _room: i32) -> f32 {
        LEAST_BODY
    }

    /// Whether its cards hear the pointer though a dialog is open.
    fn shows_cards(&self) -> bool {
        false
    }

    /// The menu of something on it asked for, `at` a point of the window, as a page's is ([`super::Page::menu`]).
    fn opens_menu(&mut self, _app: &mut App, _drawn: &Drawn<'_>, _name: &str, _at: (f32, f32)) {}

    /// Its actions, the one to press last. Each says its name with a [`Press`]. One in the middle with none has *Done* on a phone.
    fn footer(&self, _kit: &Kit, _app: &App) -> Vec<Node> {
        Vec::new()
    }

    /// Something on it was pressed, by its name.
    fn chose(&mut self, _app: &mut App, _name: &str) -> After {
        After::Stays
    }

    /// The same against the window as it was last laid out, for one that opens a menu where the press was.
    fn chose_at(&mut self, app: &mut App, _drawn: &Drawn<'_>, name: &str) -> After {
        self.chose(app, name)
    }

    /// The one action whose key still works while it is the newest: the one that opened it, which closes it again.
    fn keeps(&self) -> Option<DeskAction> {
        None
    }

    /// Closed by Esc, by Back, by a press on the veil or by a page turned to, and not by anything on it.
    fn put_away(&mut self, _app: &mut App) {}

    /// The app is out of sight on a phone, which may end it there with no word: what closing it would save is saved, and it stays open.
    fn out_of_sight(&mut self, _app: &mut App) {}

    /// Words typed while it is the newest. Whether they were its.
    fn typed(&mut self, _app: &mut App, _words: &str) -> bool {
        false
    }

    /// A key pressed while it is the newest, before the window reads it. Whether it was its.
    fn key(&mut self, _app: &mut App, _key: &str) -> bool {
        false
    }

    /// Whether the key it just took ended it: Enter in the one field it asks for.
    fn over(&self) -> bool {
        false
    }

    /// A key with what is held down with it, while it is the newest, before [`Dialog::key`]. Whether it was its.
    fn chorded(&mut self, _app: &mut App, _chord: &KeyChord<'_>) -> bool {
        false
    }

    /// Ctrl S, or Command S, while it is the newest, and whether it stands after it; none where it was not its.
    fn saves(&mut self, _app: &mut App) -> Option<After> {
        None
    }

    /// Its field's whole text as an input method holds it now. Whether it took it.
    fn said(&mut self, _app: &mut App, _words: &str) -> bool {
        false
    }

    /// Ctrl V, or Command V, while it is the newest and has no field. Whether it was its.
    fn pastes(&mut self, _app: &mut App) -> bool {
        false
    }

    /// A picture dropped on the window, chosen or pasted while it is the newest, as its file's bytes. Whether it took it.
    fn given(&mut self, _app: &mut App, _picture: &[u8]) -> bool {
        false
    }

    /// A hand on the part of it whose name begins with [`GRIP`], from its press until it lifts, and the wheel over it. Whether it took it.
    fn gripped(&mut self, _app: &mut App, _name: &str, _grip: Grip, _density: f32) -> bool {
        false
    }

    /// The whole of it in a window `window` pixels, for one that stands over all of it.
    fn whole(&self, kit: &Kit, app: &App, window: (i32, i32)) -> Node {
        self.body(kit, app, window.0).unwrap_or_else(Node::space)
    }

    /// Esc or Back, before it is put away: whether there was something inside it to put away instead.
    fn back(&mut self, _app: &mut App) -> bool {
        false
    }

    /// The pointer at `at`, or gone, while it is the newest. Whether that changes what is drawn.
    fn pointed(&mut self, _app: &mut App, _drawn: &Drawn<'_>, _at: Option<(f32, f32)>, _time: i64) -> bool {
        false
    }

    /// Before the window is laid out at `size`: what it takes over from what the app holds, where that asks nothing of where
    /// things stand. [`Dialog::settle`] asks it again.
    fn prepare(&mut self, _app: &mut App, _size: (i32, i32)) {}

    /// After the window is laid out again. Whether that changes what is drawn.
    fn settle(&mut self, _app: &mut App, _drawn: &Drawn<'_>) -> bool {
        false
    }

    /// When it next wants [`Dialog::tick`], on the clock the inputs are on; none while nothing of it moves.
    fn wakes(&self) -> Option<i64> {
        None
    }

    /// The time it asked for has come. Whether that changes what is drawn.
    fn tick(&mut self, _app: &mut App, _time: i64) -> bool {
        false
    }

    /// When what moves by itself on it next wants a tick: given only while somebody is there, as a page's is
    /// ([`super::Page::ambient`]). None while nothing does.
    fn ambient(&self, _app: &App) -> Option<i64> {
        None
    }

    /// One of its own lists, of which only what is on show is laid out, moved `pixels` down. Whether it did; none for a list
    /// that is not its own, or that the window scrolls.
    fn moves(&mut self, _list: &str, _pixels: f32) -> Option<bool> {
        None
    }

    /// After every input and tick while it is the newest, `rested` whether the pointer is on it. Whether it is drawn anew.
    fn lives(&mut self, _app: &mut App, _rested: bool, _time: i64) -> bool {
        false
    }

    /// Hands its field that has the keys to `change`, which moves the caret in it or chooses some of its words, and never changes
    /// them: what does is typed, or a key. Whether one has them.
    fn edits(&mut self, _change: &mut dyn FnMut(&mut Field)) -> bool {
        false
    }

    /// What its field that has the keys says; none while none has them.
    fn field(&self) -> Option<&str> {
        None
    }
}

/// What the scrolling box of every dialog begins with.
pub(super) const SCROLLS: &str = "scroll:dialog:";

/// What the scrolling box of the dialog `at` from the first is called.
pub(super) fn scroll(at: usize) -> String {
    format!("scroll:dialog:{at}")
}

/// `dialog` over a window `width` × `height` pixels: the veil, and it on that.
pub(super) fn draw(kit: &Kit, app: &App, dialog: &dyn Dialog, at: usize, (width, height): (i32, i32)) -> Node {
    let (over, across) = match dialog.stands() {
        Stands::Middle | Stands::Page => (middle(kit, app, dialog, &scroll(at), (width, height)), Bias::CENTER),
        Stands::Right => (right(kit, app, dialog, &scroll(at), (width, height)), Bias::END),
        Stands::Over => {
            let whole = dialog.whole(kit, app, (width, height));
            return whole.outside(vec![Modifier::FillMaxSize]).is(is(app, dialog));
        }
        Stands::At(x, y) => return anchored(kit, app, dialog, (x, y), (width, height)),
        Stands::Own => (dialog.whole(kit, app, (width, height)), Bias::CENTER),
        Stands::Whole => {
            // Nothing under it hears a press, and there is no veil to press.
            let ground = [Modifier::FillMaxSize, Modifier::Press(Press::hold())];
            let paper = Modifier::Ground(Ground::Paper(kit.colors.paper));
            // It ends where a soft keyboard begins, and its paper is over all of the window.
            let whole = dialog.whole(kit, app, (width, height)).outside(vec![Modifier::Height(height)]);
            return Node::stack((Bias::START, Bias::START), vec![whole])
                .outside(ground.into_iter().chain([paper]).collect())
                .is(is(app, dialog));
        }
        Stands::By(x, y) => {
            let wide = kit.px(dialog.width()).min(width);
            let own = [
                Modifier::Width(wide),
                Modifier::HeightIn(0, height),
                Modifier::Press(Press::hold()),
                Modifier::Ground(Ground::Over(kit.colors.paper)),
                Modifier::VerticalScrolled(0, app.scrolled(&scroll(at))),
            ];
            let own = dialog.body(kit, app, wide).unwrap_or_else(Node::space).outside(own.into()).named(scroll(at));
            let size = neue_kit::layout::measure(&own, neue_kit::layout::Constraints::up_to(width, height)).bounds;
            let corner = (x.clamp(0, (width - size.width).max(0)), y.clamp(0, (height - size.height).max(0)));
            return Node::place(vec![corner], vec![own])
                .with(Modifier::FillMaxSize)
                .outside(vec![Modifier::Press(Press::new(VEIL))])
                .is(is(app, dialog));
        }
    };
    let over = over.is(is(app, dialog));
    // It is in the middle of its room, which a soft keyboard ends, and the veil is over all of the window (`imePadding`).
    let room = Node::stack((across, Bias::CENTER), vec![over])
        .with(Modifier::FillMaxWidth)
        .outside(vec![Modifier::Height(height)]);
    Node::stack((Bias::START, Bias::START), vec![room])
        .with(Modifier::FillMaxSize)
        .outside(vec![Modifier::Ground(Ground::Veil(kit.colors.veil)), Modifier::Press(Press::new(VEIL))])
}

/// What a screen reader is kept inside while it is open.
fn is(app: &App, dialog: &dyn Dialog) -> Is {
    Is::a(What::Dialog).called(dialog.title(app))
}

/// `AnchoredBox`: at `at`, kept inside the window, on a layer that shows what is under it and hears its presses.
fn anchored(kit: &Kit, app: &App, dialog: &dyn Dialog, at: (i32, i32), (width, height): (i32, i32)) -> Node {
    let pad = kit.px(tokens().grid.gutter as f32);
    let wide = kit.px(dialog.width());
    let content = dialog.body(kit, app, wide - 2 * pad).unwrap_or_else(Node::space);
    let held = Node::column(0, Bias::START, vec![content]).outside(vec![
        Modifier::Width(wide),
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
        Modifier::Padding(pad, pad, pad, pad),
    ]);
    let size = measure(&held, Constraints::up_to(width, height)).bounds;
    let x = at.0.clamp(0, (width - size.width).max(0));
    let y = if at.1 + size.height > height { (height - size.height).max(0) } else { at.1 };
    Node::place(vec![(x, y)], vec![held])
        .with(Modifier::FillMaxSize)
        .outside(vec![Modifier::Press(Press::new(VEIL))])
        .is(is(app, dialog))
}

/// The room, in dp, under which a dialog's words have none left between its title and its actions.
const LOW: f32 = 260.0;

/// What a body that scrolls itself is given there, in dp, about what a phone lying down gives it with no keyboard.
const LOW_BODY: f32 = 240.0;

/// The least such a body stands in unscrolled, in dp, unless it says another ([`Dialog::least`]).
const LEAST_BODY: f32 = 180.0;

/// `NuDialog`: its field a margin wider than its words, its body scrolling between its title and its actions.
fn middle(kit: &Kit, app: &App, dialog: &dyn Dialog, scroll: &str, (width, height): (i32, i32)) -> Node {
    let grid = tokens().grid;
    let (wide, tall) = (width as f32 / kit.density, height as f32 / kit.density);
    let margin = if wide < 600.0 { grid.phone_margin } else { grid.margin } as f32;
    let fitted = dialog.width_in((wide, tall)).min(wide - 2.0 * margin);
    let field = margin;
    let outer = kit.px(fitted + field * 2.0);
    let most = (tall - margin * 2.0 + field * 2.0).min(tall).max(120.0);
    let mut children = vec![title(kit, &dialog.title(app), 2)];
    let mut body = Vec::new();
    if let Some(words) = dialog.describes(app) {
        body.push(kit.nu_text(&words, Role::Text, kit.colors.ink, Some(6), TextAlign::Left).with(Modifier::Padding(
            0,
            kit.px(8.0),
            0,
            0,
        )));
    }
    let room = outer - 2 * kit.px(field);
    let mut footer = dialog.footer(kit, app);
    if footer.is_empty() && app.builder.form.phone() {
        // A phone has no Esc, and a tall one leaves no veil to press (LATER 49).
        footer.push(kit.action("Done", ActionStyle::default()).pressing(Press::new(super::DONE)));
    }
    let footer = (!footer.is_empty()).then(|| {
        Node::flow(kit.px(8.0), Along::At(Bias::END), kit.px(8.0), footer)
            .with(Modifier::FillMaxWidth)
            .with(Modifier::Padding(0, kit.px(24.0), 0, 0))
    });
    // Where a soft keyboard leaves too little of the window, the title and the actions go with what they stand round.
    // So they do where what is left would be no body: a phone on its side leaves one that scrolls itself a line or none.
    let within = Constraints { min_height: 0, max_height: INFINITY, ..Constraints::up_to(room, 0) };
    let taken = children.iter().chain(&body).chain(&footer).map(|part| measure(part, within).bounds.height);
    let left = kit.px(most) - 2 * kit.px(field) - kit.px(24.0) - taken.sum::<i32>();
    let least = dialog.least(kit, app, room);
    let low = tall < LOW || !dialog.scrolls() && left < kit.px(least);
    let low_body = kit.px(LOW_BODY.max(least * LOW_BODY / LEAST_BODY));
    let content = if dialog.fitted() {
        dialog.body_in(kit, app, (room, if low { low_body } else { left }))
    } else {
        dialog.body(kit, app, room).unwrap_or_else(Node::space)
    };
    let mut above = vec![Modifier::Padding(0, kit.px(24.0), 0, 0)];
    if low && !dialog.scrolls() {
        above.push(Modifier::HeightIn(0, low_body));
    }
    body.push(Node::column(0, Bias::START, vec![content]).outside(above));
    let mut body = Node::column(0, Bias::START, body);
    if dialog.scrolls() && !low {
        body = body.outside(vec![Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(scroll))]).named(scroll);
    }
    children.push(if low { body } else { body.weighted(1.0, false) });
    children.extend(footer);
    let pad = kit.px(field);
    let mut whole = Node::column(0, Bias::START, children).outside(vec![Modifier::Padding(pad, pad, pad, pad)]);
    if low {
        // By its margins it is scrolled past a list of its own, which has no end a finger soon comes to.
        let scrolled = Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(scroll));
        whole = whole.outside(vec![scrolled]).named(scroll);
    }
    let whole = whole.outside(vec![
        Modifier::Width(outer),
        Modifier::HeightIn(0, kit.px(most)),
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
    ]);
    let grows = dialog.grows(kit, app, room);
    if grows <= 0 {
        return whole;
    }
    let high = measure(&whole, Constraints::up_to(width, height)).bounds.height;
    whole.outside(vec![Modifier::Padding(0, 0, 0, grows.min(kit.px(most) - high).max(0))])
}

/// The least of a drawer's words, in dp, that scroll under what it is.
const LEAST_DRAWN: f32 = 96.0;

/// `NuDrawer`: 85 % of the window and at most 800 dp, from its right edge, its words on the veil.
fn right(kit: &Kit, app: &App, dialog: &dyn Dialog, scroll: &str, (width, height): (i32, i32)) -> Node {
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    let wide = neue_kit::layout::kotlin_round(width as f32 * 0.85).min(px(800));
    let mut said = vec![title(kit, &dialog.title(app), 1)];
    if let Some(words) = dialog.describes(app) {
        said.push(kit.words(&words, false, false).with(Modifier::Padding(0, px(grid.unit), 0, 0)));
    }
    let close = kit.glyph("\u{d7}", false, false).outside(vec![Modifier::Press(Press::labelled(VEIL, "Close"))]);
    let header = Node::row(0, Bias::START, vec![Node::column(0, Bias::START, said).weighted(1.0, true), close])
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Padding(px(grid.margin), px(grid.margin), px(grid.unit * 2), px(grid.line)));
    let content = dialog.body(kit, app, wide).unwrap_or_else(Node::space).with(Modifier::FillMaxWidth);
    let within = Constraints { min_height: 0, max_height: INFINITY, ..Constraints::up_to(wide, 0) };
    // What it is goes with its words where a keyboard, on a phone lying down, leaves them no line under it.
    let low = dialog.scrolls() && height - measure(&header, within).bounds.height < kit.px(LEAST_DRAWN);
    let (header, mut content) =
        if low { (None, Node::column(0, Bias::START, vec![header, content])) } else { (Some(header), content) };
    if dialog.scrolls() {
        content = content.outside(vec![
            Modifier::Named(scroll.into()),
            Modifier::FillMaxSize,
            Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(scroll)),
        ]);
    }
    let parts = header.into_iter().chain([content.weighted(1.0, true)]).collect();
    Node::column(0, Bias::START, parts).outside(vec![
        Modifier::Press(Press::hold()),
        Modifier::Width(wide),
        Modifier::FillMaxHeight,
    ])
}

/// A dialog's title, `lines` of it at most.
fn title(kit: &Kit, words: &str, lines: usize) -> Node {
    kit.nu_text(words, Role::Title, kit.colors.ink, Some(lines), TextAlign::Left).is(Is::a(What::Heading))
}

/// Something asked before it is done (`ConfirmDialog`'s shape): what, why, Cancel, and the one action.
pub struct Confirm {
    /// The question's title.
    pub title: String,
    /// What it will do.
    pub words: String,
    /// The action's words.
    pub does: String,
    /// How wide it is, in dp.
    pub width: f32,
    /// What it does.
    pub deed: super::menu::Deed,
}

impl Dialog for Confirm {
    fn title(&self, _: &App) -> String {
        self.title.clone()
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some(self.words.clone())
    }

    fn width(&self) -> f32 {
        self.width
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        vec![
            kit.action("Cancel", ActionStyle::default()).outside(vec![Modifier::Press(Press::new("confirm:cancel"))]),
            kit.action(&self.does, primary).outside(vec![Modifier::Press(Press::new("confirm:do"))]),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == "confirm:do" {
            let deed = std::rc::Rc::clone(&self.deed);
            deed(app);
        }
        After::Closes
    }
}
