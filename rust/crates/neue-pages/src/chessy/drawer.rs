//! The chest's drawer (`GiftDrawer.kt`; kai: "once received, they're collected and the user can open them in a chest drawer
//! anytime"): every gift she can give, in depth, by kind. What is yours is drawn as it is, and what is not yet a grey
//! silhouette with a "?". Looking at one turns it slowly and says what it is and what she said giving it; Take out puts it
//! back in the room to play with.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::ai::chessy::chessy::CHESSY_NAME;
use neue_core::ai::chessy::chessy_type;
use neue_core::ai::chessy::gifts::gift_body::rest_of;
use neue_core::ai::chessy::gifts::gift_catalog::{GiftItem, GiftKind};
use neue_core::ai::chessy::gifts::gift_meshes::{GiftModel, Solid, model};
use neue_core::duel::dice::math::Quat;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node, Painter, Rect};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;
use skia_safe::{AlphaType, Canvas, Color, ColorType, Image, ImageInfo, surfaces};

use super::gifts::{self, Pose};
use super::pen::{Pen, at, filled, line, sized};
use super::petting::Out;
use super::pictures::Assets;
use super::prints::{Faces, argb};
use super::say::{Said, say};
use crate::shell::App;

/// What its own words and its tiles are called.
pub(super) const CLOSE: &str = "chessy:drawer:close";
pub(super) const TAKE: &str = "chessy:drawer:take";
pub(super) const GIFT: &str = "chessy:gift:";
const TILES: &str = "scroll:chessy:gifts";
const DETAIL: &str = "scroll:chessy:gift";

/// What a still tile depends on: its gift, whether it is yours, its look, its side, and whether its picture is here.
type Key = (String, bool, [u32; 2], i32, bool);

/// The tiles that hold still, drawn once: there are scores of them, and only the one looked at turns.
#[derive(Default)]
pub(super) struct Tiles(RefCell<HashMap<Key, Image>>);

/// The biggest unit a solid may have to fill this much of a box `side` pixels (`GiftSolid`).
fn unit(model: &GiftModel, side: f32, fill: f32) -> f32 {
    let [lo, .., hi] = *model.corners();
    side * fill / (hi.y - lo.y).max(hi.x - lo.x) as f32
}

/// A slow turn about the upright, from how it rests (`turning`): the gift looked at shows every side.
fn turning(t: f32, rest: Quat) -> Quat {
    let a = f64::from(t) * 0.7 / 2.0;
    Quat::of(a.cos(), 0.0, a.sin(), 0.0).times(rest)
}

/// The drawer over a window `size` pixels.
pub(super) fn draw(kit: &Kit, app: &App, out: &Out, all: Option<&Rc<Assets>>, (w, h): (i32, i32)) -> Node {
    let compact = w as f32 / kit.density < 640.0;
    let pick = |small: f32, large: f32| kit.px(if compact { small } else { large });
    let (around, inside) = (pick(10.0, 32.0), pick(14.0, 22.0));
    let wide = (w - around * 2).min(kit.px(1040.0));
    let high = neue_kit::layout::kotlin_round((h - around * 2) as f32 * if compact { 0.96 } else { 0.9 });
    let room = wide - inside * 2;
    let gap = kit.px(12.0);
    let looked = out.looked();
    let (tiles, detail) = if compact {
        let tiles = grid(kit, app, out, all, (&looked, room)).weighted(1.0, true);
        let detail = detail(kit, app, out, &looked, compact)
            .outside(vec![Modifier::FillMaxWidth, Modifier::HeightIn(0, kit.px(260.0))]);
        (tiles, Some(detail))
    } else {
        let (side, between) = (kit.px(320.0), kit.px(22.0));
        let tiles = grid(kit, app, out, all, (&looked, room - side - between)).weighted(1.0, true);
        let detail =
            detail(kit, app, out, &looked, compact).outside(vec![Modifier::Width(side), Modifier::FillMaxHeight]);
        let row = Node::row(between, Bias::START, vec![tiles, detail]).with(Modifier::FillMaxWidth);
        (row.weighted(1.0, true), None)
    };
    let mut column = vec![head(kit, out, compact), counts(kit, out, compact), tiles];
    column.extend(detail);
    let edge = border(kit.colors.ink, kit.px(2.0));
    let panel = Node::column(gap, Bias::START, column).outside(vec![
        Modifier::Width(wide),
        Modifier::Height(high),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
        Modifier::Draw(edge),
        Modifier::Padding(inside, inside, inside, inside),
    ]);
    let veil = at(kit.colors.paper, 0.86);
    let veil = Painter::unknown(Rc::new(move |canvas: &Canvas, r: Rect| {
        canvas.draw_rect(sized(r.x as f32, r.y as f32, r.width as f32, r.height as f32), &filled(veil));
    }));
    // Nothing under the drawer hears a press while it is open.
    Node::stack((Bias::CENTER, Bias::CENTER), vec![panel]).outside(vec![
        Modifier::Width(w),
        Modifier::Height(h),
        Modifier::Press(Press::hold()),
        Modifier::Draw(veil),
    ])
}

/// A border `width` pixels wide, inside its box.
fn border(colour: Color, width: i32) -> Painter {
    let width = width as f32;
    Painter::unknown(Rc::new(move |canvas: &Canvas, r: Rect| {
        let half = width / 2.0;
        let own = sized(r.x as f32 + half, r.y as f32 + half, r.width as f32 - width, r.height as f32 - width);
        canvas.draw_rect(own, &line(colour, width));
    }))
}

/// What it is, how much is yours, and Close.
fn head(kit: &Kit, out: &Out, compact: bool) -> Node {
    let have = &out.collected;
    let named = Node::column(
        0,
        Bias::START,
        vec![kit.label("Keepsakes", true), kit.title(&format!("{CHESSY_NAME}'s gifts"), false)],
    )
    .weighted(1.0, true);
    let (ink, share, edge) = (kit.colors.ink, have.share(), kit.density.ceil());
    let bar = Painter::unknown(Rc::new(move |canvas: &Canvas, r: Rect| {
        let (x, y, w, h) = (r.x as f32, r.y as f32, r.width as f32, r.height as f32);
        canvas.draw_rect(sized(x, y, w * share, h), &filled(ink));
        canvas.draw_rect(sized(x + edge / 2.0, y + edge / 2.0, w - edge, h - edge), &line(ink, edge));
    }));
    let far = Node::space().outside(vec![
        Modifier::Width(kit.px(if compact { 96.0 } else { 160.0 })),
        Modifier::Height(kit.px(6.0)),
        Modifier::Draw(bar),
    ]);
    let count = kit.nu_text(&format!("{} / {}", have.have, have.of), Role::TextMedium, ink, Some(1), TextAlign::Left);
    let progress = Node::column(kit.px(4.0), Bias::END, vec![count, far]);
    let close = kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE));
    Node::row(kit.px(16.0), Bias::CENTER, vec![named, progress, close]).with(Modifier::FillMaxWidth)
}

/// How many of each kind are yours.
fn counts(kit: &Kit, out: &Out, compact: bool) -> Node {
    let mut said = Vec::new();
    for kind in [GiftKind::Heart, GiftKind::Photo, GiftKind::Cupcake, GiftKind::Card, GiftKind::Note] {
        let (have, of) = out.collected.per_kind.iter().find(|(k, _)| *k == kind).map_or((0, 0), |(_, n)| *n);
        if of > 0 && (!compact || matches!(kind, GiftKind::Card | GiftKind::Note)) {
            said.push(kit.label(&format!("{} {have}/{of}", kind.title()), false));
        }
    }
    if !compact {
        said.push(Node::space().weighted(1.0, true));
        said.push(kit.label(&format!("{} given", out.collected.received), true));
    }
    Node::row(kit.px(14.0), Bias::START, said).with(Modifier::FillMaxWidth)
}

/// Every gift, by kind, in as many columns as fit.
fn grid(kit: &Kit, app: &App, out: &Out, all: Option<&Rc<Assets>>, (looked, wide): (&GiftItem, i32)) -> Node {
    let compact = out.place.compact;
    let (side, gap) = (kit.px(if compact { 92.0 } else { 104.0 }), kit.px(8.0));
    let across = usize::try_from((wide + gap) / (side + gap)).unwrap_or(1).max(1);
    let keeps = |item: &&GiftItem| !matches!(item.kind, GiftKind::Card | GiftKind::Note);
    let parts = [
        ("Keepsakes", out.catalog().all().iter().filter(keeps).collect::<Vec<_>>()),
        (GiftKind::Card.title(), out.catalog().of_kind(GiftKind::Card)),
        (GiftKind::Note.title(), out.catalog().of_kind(GiftKind::Note)),
    ];
    let mut rows = Vec::new();
    for (title, items) in parts.iter().filter(|(_, items)| !items.is_empty()) {
        rows.push(kit.label(title, false));
        for row in items.chunks(across) {
            let tiles = row.iter().map(|item| tile(kit, app, out, all, (item, item.id == looked.id, side))).collect();
            rows.push(Node::row(gap, Bias::START, tiles));
        }
    }
    Node::column(kit.px(14.0), Bias::START, rows)
        .outside(vec![Modifier::FillMaxSize, Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(TILES))])
        .named(TILES)
}

/// One gift: in depth, turning while it is looked at; a grey silhouette and a "?" while it is not yet yours; how many.
fn tile(
    kit: &Kit,
    app: &App,
    out: &Out,
    all: Option<&Rc<Assets>>,
    (item, looked, side): (&GiftItem, bool, i32),
) -> Node {
    let times = out.times(&item.id);
    let owned = times > 0;
    let ink = kit.colors.ink;
    let edge = if looked { border(ink, kit.px(2.0)) } else { border(kit.colors.ink12, kit.density.ceil() as i32) };
    let inner = side - kit.px(8.0) * 2;
    let faces = if owned { out.prints.of(kit, app, item, all) } else { Faces::default() };
    let (model, rest) = (model(Solid::Gift(item.kind)), rest_of(item.kind));
    let pose = Pose {
        at: (inner as f32 / 2.0, inner as f32 / 2.0),
        unit: unit(model, inner as f32, 0.78),
        q: if looked { turning(out.turns, rest) } else { rest },
        t: if looked { out.turns } else { 0.0 },
        alpha: 1.0,
        drawer: 0.0,
        within: (inner as f32, inner as f32),
    };
    let (colours, px) = (kit.colors, kit.density);
    let draws = move |canvas: &Canvas| {
        let pen = Pen { canvas, colours, px };
        if owned {
            gifts::draw(&pen, model, pose, &|tex| faces.of(tex));
        } else {
            gifts::silhouette(&pen, model, pose);
        }
    };
    let art = item.kind != GiftKind::Card || app.faces.has(item.passcode) || app.faces.has_whole(item.passcode);
    let key: Key = (item.id.clone(), owned, [argb(colours.ink), argb(colours.paper)], inner, art && all.is_some());
    let still = if looked { None } else { out.tiles.of(key, inner, &draws) };
    let shows = Painter::unknown(Rc::new(move |canvas: &Canvas, r: Rect| {
        let saved = canvas.save();
        canvas.translate((r.x as f32, r.y as f32));
        match &still {
            Some(image) => {
                canvas.draw_image(image, (0.0, 0.0), None);
            }
            None => draws(canvas),
        }
        canvas.restore_to_count(saved);
    }));
    let gift = Node::space().outside(vec![Modifier::Width(inner), Modifier::Height(inner), Modifier::Draw(shows)]);
    let mut parts = vec![gift];
    if !owned {
        parts.push(kit.nu_text("?", Role::Title, kit.colors.quiet, None, TextAlign::Left));
    } else if times > 1 {
        let many = kit.label(&format!("\u{d7}{times}"), false).with(Modifier::Padding(0, 0, kit.px(4.0), kit.px(4.0)));
        parts.push(Node::stack((Bias::END, Bias::END), vec![many]).with(Modifier::FillMaxSize));
    }
    let press = Press::labelled(format!("{GIFT}{}", item.id), if owned { &item.name } else { "Not yet received" })
        .caption(if owned { "Look" } else { "Not yet" });
    Node::stack((Bias::CENTER, Bias::CENTER), parts).outside(vec![
        Modifier::Width(side),
        Modifier::Height(side),
        Modifier::Draw(edge),
        Modifier::Press(press),
    ])
}

impl Tiles {
    /// A still tile's picture, drawn now if it was not; none where there is no surface to draw it on.
    fn of(&self, key: Key, side: i32, draws: &dyn Fn(&Canvas)) -> Option<Image> {
        if let Some(kept) = self.0.borrow().get(&key) {
            return Some(kept.clone());
        }
        let info = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Premul, None);
        let mut surface = surfaces::raster(&info, None, None)?;
        draws(surface.canvas());
        let image = surface.image_snapshot();
        let mut kept = self.0.borrow_mut();
        // The same gift as it was before, and every tile of a look or a size that is gone, are let go of.
        kept.retain(|other, _| other.0 != key.0 && other.2 == key.2 && other.3 == key.3);
        kept.insert(key, image.clone());
        Some(image)
    }

    /// All of them let go of: the drawer is shut.
    pub fn forget(&self) {
        *self.0.borrow_mut() = HashMap::new();
    }
}

/// What the gift looked at is: its name, what it is, how often she has given it, and what she said, in her box.
fn detail(kit: &Kit, app: &App, out: &Out, item: &GiftItem, compact: bool) -> Node {
    let times = out.times(&item.id);
    let mut said = vec![kit.label(item.kind.title(), true)];
    let wrapped = |words: &str, role: Role| kit.nu_text(words, role, kit.colors.ink, None, TextAlign::Left);
    if times > 0 {
        said.push(wrapped(&item.name, Role::Title));
        said.push(wrapped(&item.description, Role::Text));
        let often = if times == 1 { "Received once".to_string() } else { format!("Received \u{d7}{times}") };
        said.push(kit.label(&often, true));
        let typed = i32::try_from(chessy_type::layout(&item.give).units()).unwrap_or(i32::MAX);
        let own = Said {
            line: item.give.clone(),
            typed,
            name: CHESSY_NAME.to_string(),
            leans: (0.0, 0.0),
            caret: false,
            size: if compact { 15.0 } else { 16.0 },
        };
        said.push(say(kit, own));
        let take = ActionStyle { primary: true, ..ActionStyle::default() };
        said.push(kit.action("Take out", take).pressing(Press::new(TAKE)).outside(vec![kit.flush_start()]));
    } else {
        said.push(wrapped("Not yet received", Role::Title));
        let how = "Fill her hearts and she might make you this one. Every gift is a surprise.";
        said.push(wrapped(how, Role::Text));
    }
    Node::column(kit.px(10.0), Bias::START, said)
        .outside(vec![Modifier::FillMaxWidth, Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(DETAIL))])
        .named(DETAIL)
}
