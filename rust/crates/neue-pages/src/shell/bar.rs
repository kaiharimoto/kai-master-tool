//! The window's one bar (`Shell.kt`'s `TitleBar`) and a phone's (`PhoneShell.kt`'s `PhoneBar`): where you are, what the page
//! puts there, what the window is doing, and its own switches.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::layout::pane_budget;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Constraints, INFINITY, Kind, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::app::App;
use super::page::{Bar, Claim, Page, PageId, Room};
use super::palette::keys;
use super::{FULL, MORE, PLACE, UPDATE, WORK};
use crate::ai::{apart, face, hands};
use crate::art_library;
use crate::operator;
use crate::pages::world;
use crate::{nights, tray};

/// The window's widths, in dp, under which the bar says less (`narrow`), and stands closer (`tight`).
const NARROW: f32 = 1500.0;
const TIGHT: f32 = 900.0;
/// The builder's actions at their full words, for which the deck's edge gives way (`edgeLimit`).
const ACTIONS: f32 = 1136.0;

/// How the index stands: opened by hand, or beside the page now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Index {
    pub held: bool,
    pub stands: bool,
}

/// Where you are (`Place`): the page's numeral and name, which open the index.
fn place(kit: &Kit, page: PageId, index: Index) -> Node {
    let grid = tokens().grid;
    let mut said = Vec::new();
    said.extend(page.numeral().map(|numeral| kit.label(numeral, false)));
    said.push(kit.words_line(page.title(), false, TextAlign::Left));
    let (caption, does) = match index {
        Index { stands: true, .. } => ("Builder \u{2192}", "Go to the Builder"),
        Index { held: true, .. } => ("Fold the index", "Fold the index"),
        Index { .. } => ("The index", "Open the index"),
    };
    let label = format!("{}: {does}", page.title());
    Node::row(kit.px((grid.unit * 3) as f32), Bias::CENTER, said)
        .pressing(Press::labelled(PLACE, label).caption(caption))
}

/// The window's bar over `page`, `width` pixels wide.
pub(super) fn title_bar(kit: &Kit, app: &App, page: &dyn Page, room: Room, width: i32, index: Index) -> Node {
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    let window = width as f32 / kit.density;
    let bar = page.bar(kit, app, room);
    let own = matches!(bar, Bar::Own { .. });
    let narrow = window < NARROW;
    let (edge, switches) = match &bar {
        Bar::Own { edge, switches, .. } => (*edge, *switches),
        // The deck's pane is where the page's own would be (`toEdge`'s fallback): the margin, three modules and a gap, and
        // what of the index stands beside the page: the rail, or a finger's strip (B75).
        Bar::Claim(claim) => {
            let fallback = kit.px((grid.margin + 3 * grid.module + 2 * grid.gutter + grid.pane) as f32);
            let rail = match (index.stands, app.builder.form.touch()) {
                (false, _) => 0,
                (true, true) => px(grid.strip),
                (true, false) => px(grid.rail),
            };
            (claim.subject.as_ref().map(|_| rail + fallback), true)
        }
    };
    // The page's own items start with a subject that stands on the page's edge (`edged`): the builder's deck name.
    let edged = own && edge.is_some();
    let tight = edged && window < TIGHT;
    let (margin, between) = if tight { (grid.phone_margin, grid.phone_gutter) } else { (grid.margin, grid.gutter) };
    // `toEdge`: widened so the page's subject starts on the page's edge, capped to keep the actions in view.
    let limit = if edged { (window / 3.0).min(window - ACTIONS) } else { window / 3.0 };
    let place = place(kit, page.id(), index);
    let place = match edge.map(|edge| (edge - px(grid.margin) - px(grid.gutter)).min(kit.px(limit)).max(0)) {
        Some(want) => Node::stack((Bias::START, Bias::START), vec![place]).with(Modifier::WidthIn(want, INFINITY)),
        None => place,
    };
    // What comes while the window is looked at, and goes: no press that stands is moved by it ([`beside_what_gives`], B1738).
    let comes = |short: bool| comes_late(kit, app, page.id(), (narrow || short, edged && narrow || short));
    // `BarGap`: the bar's own switches are two gutters from the page's actions.
    let mut after = Vec::new();
    if !tight {
        after.push(Node::space());
    }
    if hands::enabled(app) && !matches!(page.id(), PageId::Duel | PageId::World) {
        after.push(badge(kit, app, BADGE));
    }
    if switches {
        // The arrow points out of the window, and back into it once it fills the screen.
        let (words, turn) = if app.immersive() { ("Leave full screen", -1.0) } else { ("Full screen", 1.0) };
        let press = Press::labelled(FULL, words).tip(words, keys(DeskAction::Immersive).as_deref());
        after.push(kit.glyph("\u{2197}", false, false).with(Modifier::Scale(turn)).pressing(press));
    }
    let mut row = vec![place];
    // What is left for the page's own items, once the rest of the bar has what it takes.
    let most = Constraints::up_to(width, px(grid.bar));
    let wide = |nodes: &[Node]| -> i32 {
        nodes.iter().map(|node| measure(node, most).bounds.width + px(between)).sum::<i32>()
    };
    let room = width - 2 * px(margin) - wide(&row) - wide(&after);
    let (own, late) = match bar {
        Bar::Own { items, .. } => {
            let items = |room: i32| items(room.max(0) as f32 / kit.density);
            let beside = |short: bool| beside_what_gives(kit, items(room), comes(short), (room, px(NAME_KEEPS)));
            match beside(false).or_else(|_| beside(true)) {
                Ok(own) => (own, Vec::new()),
                Err((_, late)) => (items(room - wide(&late)), late),
            }
        }
        Bar::Claim(claim) => {
            let own = Node::row(px(between), Bias::CENTER, claimed(kit, claim));
            let beside = |own: Node, short: bool| beside_what_gives(kit, own, comes(short), (room, 0));
            match beside(own, false).or_else(|(own, _)| beside(own, true)) {
                Ok(own) => (own, Vec::new()),
                Err(as_before) => as_before,
            }
        }
    };
    row.push(own.weighted(1.0, true));
    row.extend(late);
    row.extend(after);
    Node::row(px(between), Bias::CENTER, row)
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Height(px(grid.bar)))
        .with(Modifier::Padding(px(margin), 0, px(margin), 0))
}

/// What comes into a desk's bar while it is looked at: a download's figure, its name left out where `figure` stands alone, a newer version,
/// its number left out where `update` does, Claude at the desk, and what of Ai's waits.
fn comes_late(kit: &Kit, app: &App, page: PageId, (figure, update): (bool, bool)) -> Vec<Node> {
    let mut late = Vec::new();
    // The pool's update over the pictures': it is the one that changes what a search finds.
    if let Some(work) = app.work.clone().or_else(|| art_library::work(app)) {
        let press = Press::new(WORK).caption("Settings \u{2192}").tip(&work.detail, None);
        // Said whole in a narrow bar, where its figure stands alone.
        let press = press.told(format!("{}, {}", work.label, work.figure));
        late.push(kit.working(if figure { "" } else { &work.label }, Some(&work.figure)).pressing(press));
    }
    if let Some(version) = &app.update {
        let words = if update { "Update".to_string() } else { format!("Update {version}") };
        let press = Press::new(UPDATE).caption(format!("Update to {version}"));
        late.push(kit.action(&words, UPDATES).pressing(press));
    }
    late.extend(operator::badge(kit, app));
    late.extend(waits(kit, app, page, false));
    late
}

/// The least that a name is given beside what came late, in dp, and on a phone at the letters' own size.
const NAME_KEEPS: i32 = 96;
const NAME_KEEPS_PHONE: f32 = 56.0;

/// `own`, a page's items in `room` pixels, with `late` after the one of them that gives way: a name, a field at rest, or the space between two
/// groups. So whatever came late takes its room there, and everything that can be pressed after it stands where it stood. `least` of a name is
/// kept; where there is not that much, `late` comes back.
fn beside_what_gives(
    kit: &Kit,
    mut own: Node,
    late: Vec<Node>,
    (room, least): (i32, i32),
) -> Result<Node, (Node, Vec<Node>)> {
    if late.is_empty() {
        return Ok(own);
    }
    let Kind::Row { space, .. } = own.kind else { return Err((own, late)) };
    let gives = |fills: bool| own.children.iter().position(|n| n.weight.as_ref().is_some_and(|w| w.fill || !fills));
    let Some(at) = gives(true).or_else(|| gives(false)) else { return Err((own, late)) };
    let wide = |node: &Node| measure(node, Constraints::up_to(INFINITY, INFINITY)).bounds.width;
    // Close to what stands on either side, as Undo and Redo stand: each is a press with room of its own round its words.
    let close = kit.px(tokens().grid.unit as f32);
    let needs: i32 = late.iter().map(|node| close + wide(node)).sum();
    let next = if at + 1 < own.children.len() { space } else { 0 };
    if asks(&own, least) - next + needs > room {
        return Err((own, late));
    }
    let gives = own.children.remove(at);
    let named = std::iter::once(gives.weighted(1.0, true)).chain(late).collect();
    let mut row = vec![Node::row(close, Bias::CENTER, named).weighted(1.0, true)];
    if next > 0 {
        row.push(own.children.remove(at));
    }
    own.children.insert(at, Node::row(0, Bias::CENTER, row).weighted(1.0, true));
    Ok(own)
}

/// The least a row can be read in: everything in it as wide as it is, and what gives way no wider than `least`.
fn asks(node: &Node, least: i32) -> i32 {
    let wide = |node: &Node| measure(node, Constraints::up_to(INFINITY, INFINITY)).bounds.width;
    let Kind::Row { space, .. } = node.kind else { return wide(node) };
    let of = |child: &Node| match (&child.weight, &child.kind) {
        (None, _) => wide(child),
        // A name gives way, and what stands after it does not.
        (Some(_), Kind::Row { .. }) if child.children.iter().any(|n| n.weight.is_some()) => asks(child, least),
        (Some(_), _) => wide(child).min(least),
    };
    node.children.iter().map(of).sum::<i32>() + space * (node.children.len().max(1) - 1) as i32
}

/// How high the assistant's face stands in the bar, in dp (`AiBadge`).
const BADGE: f32 = 32.0;
const BADGE_PHONE: f32 = 40.0;

fn badge(kit: &Kit, app: &App, size: f32) -> Node {
    face::badge(kit, app, face::At::Bar, size, hands::BADGE)
}

/// What of Ai's waits for the person while its panel is closed, in a word or two beside its face: the report of a night first, which leads to
/// the rest, then what was asked. Nothing stands there on any other day, nor on the pages where a duel or the World has the window.
fn waits(kit: &Kit, app: &App, page: PageId, phone: bool) -> Option<Node> {
    if !hands::enabled(app) || hands::open(app) || matches!(page, PageId::Duel | PageId::World) {
        return None;
    }
    let asked = tray::dialog::count(app);
    // What a swarm asks as it works is gone on without after a while: it stands before a report, which does not go.
    let (words, press) = if nights::waits(app) && apart::asks(app).is_empty() {
        (if phone { "Report" } else { nights::dialog::TITLE }.to_string(), nights::dialog::OPEN)
    } else if asked > 0 {
        let words = if phone { format!("{asked} asked") } else { tray::dialog::line(app)? };
        (words, tray::dialog::OPEN)
    } else {
        return None;
    };
    let full = if press == tray::dialog::OPEN { tray::dialog::TITLE } else { nights::dialog::TITLE };
    let opens = ActionStyle { opens: true, ..ActionStyle::default() };
    Some(kit.action(&words, opens).pressing(Press::new(press).caption(full)))
}

/// The most of a phone's bar where you are asks what stands after it for, at the letters' own size, in dp.
const PLACE_WANTS: f32 = 84.0;

/// How the newer version is offered: the one action in medium, and it asks first.
const UPDATES: ActionStyle = ActionStyle { primary: true, toggled: None, opens: true, goes: false, disabled: false };

/// A page's claim on the bar: its subject, its detail and what stands after them, taking what its actions leave.
fn claimed(kit: &Kit, claim: Claim) -> Vec<Node> {
    let grid = tokens().grid;
    let mut said = Vec::new();
    // What stands after a long name has its room first (B301).
    let short = !claim.after.is_empty();
    let subject = claim.subject.map(|subject| kit.title(&subject, false));
    said.extend(subject.map(|title| if short { title.weighted(1.0, false) } else { title }));
    said.extend(claim.detail.map(|detail| kit.label(&detail, true)));
    said.extend(claim.after);
    let mut row = vec![Node::row(kit.px((grid.unit * 3) as f32), Bias::CENTER, said).weighted(1.0, true)];
    if !claim.actions.is_empty() {
        row.push(Node::row(kit.px(grid.gutter as f32), Bias::CENTER, claim.actions));
    }
    row
}

/// A phone's bar over `page`, `width` pixels wide: one line of where you are, or the page's own items; then what is never
/// in the overflow, and the overflow.
pub(super) fn phone_bar(kit: &Kit, app: &App, page: &dyn Page, width: i32) -> Node {
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    let (start, end, between) = (px(grid.phone_margin), px(grid.phone_margin - grid.unit * 2), px(grid.phone_gutter));
    let own = page.id() == PageId::Builder;
    let comes = |kit: &Kit| {
        let mut late = Vec::new();
        if app.syncing && !own {
            late.push(kit.label("Sync", true));
        }
        if app.update.is_some() {
            let tip = "A newer build is ready: read what changed and install it";
            let press = Press::new(UPDATE).tip(tip, None).caption("Update");
            late.push(kit.action("Update", UPDATES).pressing(press));
        }
        late.extend(waits(kit, app, page.id(), true));
        late
    };
    let stays = |kit: &Kit| {
        let mut after = Vec::new();
        // Down in the World's app on screen, the face is not here too.
        if hands::enabled(app) && (page.id() != PageId::World || world::face_home(app)) {
            after.push(badge(kit, app, BADGE_PHONE));
        }
        let tip = "Everything else: import, export, save, search, rotate, updates";
        let more = kit.action("More", ActionStyle { opens: true, ..ActionStyle::default() });
        after.push(more.pressing(Press::new(MORE).tip(tip, None)));
        after
    };
    let stands = |kit: &Kit| comes(kit).into_iter().chain(stays(kit)).collect::<Vec<_>>();
    let where_you_are = |room: i32, numeral_at: f32| {
        page.phone_bar(kit, app, room as f32 / kit.density).unwrap_or_else(|| {
            let mut place = Vec::new();
            let small = kit.clone().with_text(numeral_at);
            place.extend(page.id().numeral().map(|numeral| small.label(numeral, true)));
            place.push(kit.title(page.id().title(), false));
            Node::row(px(grid.unit * 2), Bias::CENTER, place)
        })
    };
    let most = Constraints::up_to(width, INFINITY);
    let wide = |after: &[Node]| -> i32 { after.iter().map(|node| measure(node, most).bounds.width).sum() };
    let left = |after: &[Node]| (width - start - end - wide(after) - between * after.len() as i32).max(0);
    // What came late stands before the page's own words, and moves none of them (B1738).
    let (after, late) = (stays(kit), comes(kit));
    let keeps = kit.px(NAME_KEEPS_PHONE * kit.text_scale);
    let beside = (own && !late.is_empty())
        .then(|| beside_what_gives(kit, where_you_are(left(&after), kit.text_scale), late, (left(&after), keeps)));
    if let Some(Ok(said)) = beside {
        return phone_row(kit, (start, end, between), said, after);
    }
    let (mut after, mut set) = (stands(kit), kit.text_scale);
    if kit.text_scale > 1.0 {
        // What stands after it is read as well a little smaller; where you are, or which deck it is, was cut to nothing.
        let wants = measure(&where_you_are(0, set), most).bounds.width.min(kit.px(PLACE_WANTS * kit.text_scale));
        let small = stands(&kit.clone().with_text(1.0));
        let (now, least) = (left(&after), left(&small));
        if now < wants && least > now {
            let share = ((least - wants) as f32 / (least - now) as f32).clamp(0.0, 1.0);
            set = 1.0 + (kit.text_scale - 1.0) * share;
            after = stands(&kit.clone().with_text(set));
        }
    }
    phone_row(kit, (start, end, between), where_you_are(left(&after), set), after)
}

/// A phone's bar: where you are, in what `after` leaves of it.
fn phone_row(kit: &Kit, (start, end, between): (i32, i32, i32), said: Node, after: Vec<Node>) -> Node {
    let unit = kit.px(tokens().grid.unit as f32);
    let row = std::iter::once(said.weighted(1.0, true)).chain(after).collect();
    Node::row(between, Bias::CENTER, row).outside(vec![
        Modifier::FillMaxWidth,
        Modifier::HeightIn(kit.px(pane_budget::PHONE_BAR as f32), INFINITY),
        Modifier::Padding(start, unit, end, unit),
    ])
}
