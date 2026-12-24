//! What Chessy's room looks like (`ChessyAmieLayer.kt`'s drawing): a floor and a rug, paw prints wandering to it, her with her
//! aura, a box of toys along the bottom, what she says beside her, and her fondness in foil hearts. [`super::petting`] is what
//! happens in it; nothing here changes anything.

use std::rc::Rc;

use neue_core::ai::avatar::avatar_marks::MarkShape;
use neue_core::ai::avatar::avatar_rig::Mark;
use neue_core::ai::chessy::chessy::CHESSY_NAME;
use neue_core::ai::chessy::chessy_amie;
use neue_core::ai::chessy::gifts::gift_body::{GiftBody, chest_rest};
use neue_core::ai::chessy::gifts::gift_meshes::{Solid, model};
use neue_core::ai::chessy::gifts::gift_play::{FADE, LID_LIFE};
use neue_core::ai::chessy::toys::pet_toys::{PetToys, Rope, ToyKind};
use neue_core::duel::dice::math::Quat;
use neue_core::input::cursor_target::{CursorBox, CursorMode, CursorTarget};
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, Painter, Rect, measure};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;
use skia_safe::{Canvas, PathEffect, Point};

use super::drawer;
use super::gifts::{self, Pose};
use super::ink;
use super::pen::{Pen, at, filled, line, sized};
use super::petting::{Out, PRINT_LIFE, RIPPLE_LIFE};
use super::pictures::Assets;
use super::prints::Faces;
use super::say::{Said, say};
use super::toys::{self, Bag, Run};
use crate::shell::App;

/// What her room's own words are called.
pub(super) const SOUND: &str = "chessy:sound";
pub(super) const BYE: &str = "chessy:bye";

/// How far down her sheet her hair's tips touch the floor: where she sits.
const SIT: f32 = 1660.0 / chessy_amie::SHEET_H;

/// Where everything of her room stands in a window, in pixels: the head row; her room, with her words beside her, above her
/// on a phone; the floor; and the toy box along the bottom.
#[derive(Clone, PartialEq)]
pub(super) struct Place {
    pub size: (f32, f32),
    /// Pixels a dp.
    pub px: f32,
    pub compact: bool,
    /// Her square's side, its top while she sits, and pixels a pixel of her sheet.
    pub side: f32,
    pub top: f32,
    pub sheet: f32,
    pub floor: f32,
    /// The toy box's slots.
    slots: [Rect; 4],
    /// Her gifts' chest: its middle and its width.
    pub chest: (f32, f32),
}

impl Place {
    pub fn of((width, height): (i32, i32), px: f32) -> Self {
        let (w, h) = (width as f32, height as f32);
        let compact = w / px < 640.0;
        let pick = |small: f32, large: f32| if compact { small } else { large };
        let (slot_w, slot_h) = (pick(82.0, 150.0), pick(94.0, 136.0));
        let bar = h - (slot_h + pick(18.0, 26.0)) * px;
        let floor = bar - pick(24.0, 34.0) * px;
        let side = (w * pick(0.78, 0.42)).min((floor - pick(190.0, 80.0) * px) / SIT).max(1.0);
        let whole = |dp: f32| neue_kit::layout::kotlin_round(dp * px);
        let (across, down, gap) = (whole(slot_w), whole(slot_h), whole(pick(6.0, 16.0)));
        let left = Bias::CENTER.place(across * 4 + gap * 3, width);
        let y = height - whole(pick(12.0, 18.0)) - down;
        let slots = [0, 1, 2, 3].map(|i| Rect { x: left + i * (across + gap), y, width: across, height: down });
        let chest = pick(92.0, 150.0) * px;
        Place {
            size: (w, h),
            px,
            compact,
            side,
            top: floor - side * SIT,
            sheet: chessy_amie::fit(side, side, false)[0],
            floor,
            slots,
            chest: (w - 30.0 * px - chest * 0.6, chest),
        }
    }

    pub fn slot(&self, kind: ToyKind) -> Rect {
        let i = ToyKind::ENTRIES.iter().position(|k| *k == kind).unwrap_or_default();
        self.slots[i]
    }

    /// The slot at a point.
    pub fn slot_at(&self, (x, y): (f32, f32)) -> Option<ToyKind> {
        ToyKind::ENTRIES.into_iter().find(|kind| self.slot(*kind).contains(x, y))
    }

    /// Where a toy rests in its slot: a little above the slot's middle, clear of its words.
    pub fn rest(&self, kind: ToyKind) -> (f32, f32) {
        let r = self.slot(kind);
        let high = r.height as f32;
        (r.x as f32 + r.width as f32 / 2.0, r.y as f32 + high / 2.0 - high * 0.1)
    }
}

/// What the pointer is over in her room, as the cursor knows it: a slot by its verb, her by "Pet", and the paw anywhere else.
pub(super) fn target(out: &Out, (x, y): (f32, f32)) -> (String, CursorTarget) {
    if let Some(kind) = out.place.slot_at((x, y)) {
        let r = out.place.slot(kind);
        let bounds = CursorBox { x: r.x as f32, y: r.y as f32, w: r.width as f32, h: r.height as f32 };
        let words = if kind == ToyKind::Feather { "Drag to wave" } else { kind.words()[2] };
        let target = CursorTarget { caption: Some(words.to_string()), ..CursorTarget::new(CursorMode::Drag, bounds) };
        return (kind.words()[0].to_string(), target);
    }
    let [left, top, side] = out.at();
    let on_her = (left..=left + side).contains(&x) && (top..=top + side).contains(&y);
    let bounds = if on_her {
        CursorBox { x: left, y: top, w: side, h: side }
    } else {
        CursorBox { x: 0.0, y: 0.0, w: out.place.size.0, h: out.place.size.1 }
    };
    let caption = on_her.then(|| "Pet".to_string());
    ("chessy".to_string(), CursorTarget { caption, ..CursorTarget::new(CursorMode::Paw, bounds) })
}

/// Something drawn over the whole room.
fn over(kit: &Kit, draws: impl Fn(&Pen<'_>) + 'static) -> Node {
    let (colours, px) = (kit.colors, kit.density);
    let draws = move |canvas: &Canvas, _: Rect| draws(&Pen { canvas, colours, px });
    Node::space().with(Modifier::Draw(Painter(Rc::new(draws))))
}

/// Her room and everything in it, `name` whoever she says she is, the pointer at `pointer`.
pub(super) fn draw(
    kit: &Kit,
    app: &App,
    out: &Out,
    all: Option<&Rc<Assets>>,
    (name, sound): (&str, bool),
    pointer: Option<(f32, f32)>,
) -> Node {
    let (w, h) = out.place.size;
    let mut layers: Vec<((i32, i32), Node)> = Vec::new();
    let mut whole = |node: Node| layers.push(((0, 0), node));
    let toys = Rc::new(out.toys.clone());
    whole(ground(kit, out));
    whole(shadows(kit, &toys, out.place.side));
    whole(chest(kit, out, &toys));
    let have = format!("{}/{}", out.collected.have, out.collected.of);
    let under = ((out.place.chest.0 - 16.0 * kit.density) as i32, (out.place.floor + 6.0 * kit.density) as i32);
    layers.push((under, kit.label(&have, true)));
    layers.extend(all.map(|all| her(out, all)));
    layers.extend(ToyKind::ENTRIES.map(|kind| slot(kit, out, kind)));
    let (rests, refills) = (ToyKind::ENTRIES.map(|kind| out.place.rest(kind)), out.refill > 0);
    let playing = toys.clone();
    layers.push(((0, 0), over(kit, move |pen| play_things(pen, &playing, refills, rests))));
    layers.push(((0, 0), given(kit, app, out, all, &toys)));
    layers.extend(new_mark(kit, out));
    layers.extend(words(kit, out, name));
    layers.push(((0, 0), head_row(kit, out, sound, w as i32)));
    let (touch, now) = (out.touch.clone(), out.now());
    layers.push((
        (0, 0),
        over(kit, move |pen| {
            for (at, turned, born) in &touch.prints {
                let age = ((now - born) / PRINT_LIFE) as f32;
                ink::touch_print(pen.canvas, *at, (*turned, pen.px), age, &pen.colours);
            }
            for (at, born) in &touch.ripples {
                ink::touch_ripple(pen.canvas, *at, pen.px, ((now - born) / RIPPLE_LIFE) as f32);
            }
            if let Some((at, since)) = touch.at {
                ink::touch_ring(pen.canvas, at, pen.px, (((now - since) / 0.12) as f32).clamp(0.0, 1.0));
            }
        }),
    ));
    let hearts: Vec<Mark> = out
        .particles
        .live()
        .iter()
        .map(|p| Mark {
            shape: if p.heart { MarkShape::Heart } else { MarkShape::Star },
            x: p.x,
            y: p.y,
            rot: if p.heart { 0.0 } else { p.age * 120.0 },
            scale: p.size,
            alpha: p.alpha(),
        })
        .filter(|m| m.alpha >= 0.005 && m.scale > 0.0)
        .collect();
    let light = pointer.map_or((-0.4, -0.6), |(x, y)| (x / w * 2.0 - 1.0, y / h * 2.0 - 1.0));
    layers.push(((0, 0), over(kit, move |pen| ink::particles(pen.canvas, &hearts, light))));
    if out.drawer {
        layers.push(((0, 0), drawer::draw(kit, app, out, all, (w as i32, h as i32))));
    }
    let (places, nodes) = layers.into_iter().unzip();
    let paper = Modifier::Ground(Ground::Paper(kit.colors.paper));
    Node::place(places, nodes).outside(vec![Modifier::Press(Press::hold()), paper, Modifier::FillMaxSize])
}

/// The room behind her (`room`): paw prints, a hairline floor with a mark at either end, a woven rug under her.
fn ground(kit: &Kit, out: &Out) -> Node {
    let place = out.place.clone();
    over(kit, move |pen| {
        let (px, floor, look) = (pen.px, place.floor, &pen.colours);
        let w = place.size.0;
        let middle = (w - place.side) / 2.0 + place.side / 2.0;
        let half = (place.side * 0.4).min(w * 0.44);
        if !place.compact {
            let mut x = 40.0 * px;
            let mut low = false;
            while x < middle - half - 20.0 * px {
                print(pen, x, floor + if low { 24.0 } else { 12.0 } * px);
                x += 34.0 * px;
                low = !low;
            }
        }
        let edge = 24.0 * px;
        pen.line((edge, floor), (w - edge, floor), &line(look.ink25, px));
        for end in [edge, w - edge] {
            pen.line((end, floor - 6.0 * px), (end, floor + 6.0 * px), &line(look.ink, 1.5 * px));
        }
        // The rug: a flat oval seen across the floor, woven rings and a fringe.
        let high = 11.0 * px;
        let ring =
            |k: f32| sized(middle - half * k, floor - high * 0.5 + high * (1.0 - k), half * 2.0 * k, high * 2.0 * k);
        pen.oval(ring(1.0), &filled(look.paper));
        pen.oval(ring(1.0), &filled(look.ink06));
        for k in [0.8, 0.6, 0.4] {
            pen.oval(ring(k), &line(look.ink12, px));
        }
        pen.oval(ring(1.0), &line(look.quiet, 1.2 * px));
        for i in [-3.0f32, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0] {
            let (x, y) = (middle + i * half * 0.14, floor + high * 1.48);
            pen.line((x, y), (x, y + 4.0 * px), &line(look.ink25, px));
        }
    })
}

/// A paw print on the floor, faint: a pad and four toes.
fn print(pen: &Pen<'_>, x: f32, y: f32) {
    let (px, faint) = (pen.px, pen.colours.ink06);
    pen.oval(sized(x - 5.0 * px, y - 2.0 * px, 10.0 * px, 7.0 * px), &filled(faint));
    for (dx, dy) in [(-6.0, -6.0), (-2.0, -9.0), (2.0, -9.0), (6.0, -6.0)] {
        pen.dot((x + dx * px, y + dy * px), 2.2 * px, faint);
    }
}

/// A shadow on the floor under something `high` off it, 0 on it and 1 high up (`floorShadow`): a flat oval of ink `half` wide
/// each way, narrower and fainter as it rises. Kai's word, and the room's one shadow; it has no blur.
fn shadow(pen: &Pen<'_>, x: f32, floor: f32, half: f32, high: f32) {
    let k = high.clamp(0.0, 1.0);
    let wide = half * (1.0 - 0.45 * k);
    let tall = (4.0 * pen.px + half * 0.1) * (1.0 - 0.35 * k);
    let ink = at(pen.colours.ink, 0.16 * (1.0 - 0.7 * k));
    pen.oval(sized(x - wide, floor - tall * 0.55, wide * 2.0, tall * 2.0), &filled(ink));
}

/// The shadows under her, smaller and fainter the higher she leaps, and under her gifts and their chest.
fn shadows(kit: &Kit, toys: &Rc<PetToys>, side: f32) -> Node {
    let toys = toys.clone();
    over(kit, move |pen| {
        let (floor, gifts) = (toys.room.floor, &toys.gifts);
        shadow(pen, toys.room.her_x, floor, side * 0.26, toys.her.hop() / (side * 0.35));
        for g in gifts.out() {
            shadow(pen, g.x, floor, g.size * 0.42, (floor - g.y - g.lowest()) / (g.size * 3.0));
        }
        if let Some(b) = gifts.made_box() {
            shadow(pen, b.x, floor, b.size * 0.5 * gifts.made(), (floor - b.y - b.lowest()) / (b.size * 3.0));
        }
        shadow(pen, gifts.chest.x, floor, gifts.chest.w * 0.55, 0.0);
    })
}

/// The middle of the box a solid of this size is drawn in, whose corner and side are whole pixels.
fn boxed((x, y): (f32, f32), size: f32) -> (f32, f32) {
    let half = neue_kit::layout::kotlin_round(size * 2.0) as f32 / 2.0;
    ((x - size).trunc() + half, (y - size).trunc() + half)
}

/// Her gifts' chest at the right end of the floor, its drawer out as far as something goes in or comes out.
fn chest(kit: &Kit, out: &Out, toys: &Rc<PetToys>) -> Node {
    let (chest, floor, t) = (&toys.gifts.chest, out.place.floor, out.aura);
    let pose = Pose {
        at: boxed((chest.x, floor - chest.w * 0.53), chest.w),
        unit: chest.w,
        q: chest_rest(),
        t,
        alpha: 1.0,
        drawer: f64::from(chest.drawer()) * 0.42,
        within: out.place.size,
    };
    over(kit, move |pen| gifts::draw(pen, model(Solid::Chest), pose, &|_| None))
}

/// Her gifts in the room: the box she is making or has made, its lid and the opened box fading, and those out.
fn given(kit: &Kit, app: &App, out: &Out, all: Option<&Rc<Assets>>, toys: &Rc<PetToys>) -> Node {
    let faces: Vec<Faces> = toys
        .gifts
        .out()
        .iter()
        .map(|g| g.item.as_ref().map(|item| out.prints.of(kit, app, item, all.map(Rc::as_ref))).unwrap_or_default())
        .collect();
    let (toys, t) = (toys.clone(), out.aura);
    let within = out.place.size;
    let stands = move |g: &GiftBody, alpha: f32| Pose {
        at: boxed((g.x, g.y), g.size),
        unit: g.size,
        q: g.q,
        t,
        alpha,
        drawer: 0.0,
        within,
    };
    over(kit, move |pen| {
        let gifts = &toys.gifts;
        if let Some(b) = gifts.made_box() {
            // The glitch is the box's own square, twice its size.
            let (side, corner) = (b.size * 2.0, ((b.x - b.size).trunc(), (b.y - b.size).trunc()));
            let pose = Pose { at: (b.size, b.size), ..stands(b, 1.0) };
            let there = |canvas: &Canvas| {
                canvas.translate(corner);
            };
            let slot = (t * 24.0).floor() as i32;
            pen.with(there, |pen| {
                gifts::glitched(pen, (side, side), (gifts.made(), slot), &|pen| {
                    gifts::draw(pen, b.model(), pose, &|_| None);
                });
            });
        }
        for (body, life) in [(gifts.opened(), FADE), (gifts.lid(), LID_LIFE)] {
            if let Some(body) = body {
                let seen = (1.0 - body.age() / life).clamp(0.0, 1.0);
                gifts::draw(pen, body.model(), stands(body, seen), &|_| None);
            }
        }
        for (g, faces) in gifts.out().iter().zip(&faces) {
            gifts::draw(pen, g.model(), stands(g, 1.0), &|tex| faces.of(tex));
        }
    })
}

/// A gift you never had before: New, over it, a moment.
fn new_mark(kit: &Kit, out: &Out) -> Option<((i32, i32), Node)> {
    let (id, _) = out.new_gift.as_ref()?;
    let g = out.toys.gifts.out().iter().rfind(|g| g.item.as_ref().is_some_and(|item| item.id == *id))?;
    let px = kit.density;
    let ink = kit.colors.ink;
    let block = Painter(Rc::new(move |canvas: &Canvas, r: Rect| {
        canvas.draw_rect(sized(r.x as f32, r.y as f32, r.width as f32, r.height as f32), &filled(ink));
    }));
    let (across, down) = (kit.px(6.0), kit.px(2.0));
    let node = kit
        .nu_text("New", Role::Label, kit.colors.paper, Some(1), TextAlign::Left)
        .outside(vec![Modifier::Draw(block), Modifier::Padding(across, down, across, down)]);
    Some((((g.x - 24.0 * px) as i32, (g.y + g.highest() - 30.0 * px) as i32), node))
}

/// Her, where her body is: hopping, leaning, squashing and stretching about her base, swaying on catnip, her aura round her.
fn her(out: &Out, all: &Rc<Assets>) -> ((i32, i32), Node) {
    let play = &out.toys.her;
    let ([lean, sx, sy], (spin, _)) = (play.pose(), play.rolled());
    let turned = lean + out.sways() + spin;
    // Rolling in catnip she turns over about her middle, as a ball would.
    let about = if spin == 0.0 { SIT } else { 0.55 };
    let (draws, aura) = (out.her.paints(all), out.aura);
    let [left, top, side] = out.at();
    let long = neue_kit::layout::kotlin_round(side);
    let paint = move |canvas: &Canvas, r: Rect| {
        let saved = canvas.save();
        canvas.translate((r.x as f32, r.y as f32));
        let (w, h) = (r.width as f32, r.height as f32);
        let stays = Point::new(w / 2.0, h * about);
        canvas.translate(stays).rotate(turned, None).scale((sx, sy)).translate((-stays.x, -stays.y));
        let own = Rect { x: 0, y: 0, ..r };
        ink::aura(canvas, (w, h), aura, &|canvas: &Canvas| draws(canvas, own));
        canvas.restore_to_count(saved);
    };
    let node = Node::space().outside(vec![
        Modifier::Width(long),
        Modifier::Height(long),
        Modifier::Describes(CHESSY_NAME.to_string()),
        Modifier::Draw(Painter(Rc::new(paint))),
    ]);
    ((left as i32, top as i32), node)
}

/// A slot of the toy box: four marks at its corners, its toy's name and what it does.
fn slot(kit: &Kit, out: &Out, kind: ToyKind) -> ((i32, i32), Node) {
    let r = out.place.slot(kind);
    let [title, short, _, hint] = kind.words();
    let fills = kind == ToyKind::Catnip && out.refill > 0;
    let mut said = vec![kit.label(if out.place.compact { short } else { title }, false)];
    if fills {
        said.push(kit.label(&format!("Refills in {}s", out.refill), true));
    } else if !out.place.compact {
        said.push(kit.label(hint, true));
    }
    let (quiet, px) = (kit.colors.quiet, kit.density);
    let marks = Painter(Rc::new(move |canvas: &Canvas, r: Rect| {
        let (arm, paint) = (12.0 * px, line(quiet, 1.5 * px));
        let (left, top) = (r.x as f32, r.y as f32);
        let (right, bottom) = (left + r.width as f32, top + r.height as f32);
        for (x, y, dx, dy) in
            [(left, top, 1.0, 1.0), (right, top, -1.0, 1.0), (right, bottom, -1.0, -1.0), (left, bottom, 1.0, -1.0)]
        {
            canvas.draw_line((x, y), (x + dx * arm, y), &paint);
            canvas.draw_line((x, y), (x, y + dy * arm), &paint);
        }
    }));
    let column = Node::column(0, Bias::CENTER, said).with(Modifier::Padding(0, 0, 0, kit.px(8.0)));
    let node = Node::stack((Bias::CENTER, Bias::END), vec![column]).outside(vec![
        Modifier::Width(r.width),
        Modifier::Height(r.height),
        Modifier::Draw(marks),
    ]);
    ((r.x, r.y), node)
}

fn lies(rope: &Rope) -> Run<'_> {
    [rope.x(), rope.y()]
}

/// Every toy where it is (`drawToys`): in its slot, where `rests` says, while it is not out, else in the room, the one in the
/// hand last.
fn play_things(pen: &Pen<'_>, all: &PetToys, refills: bool, rests: [(f32, f32); 4]) {
    let (look, px, room) = (&pen.colours, pen.px, &all.room);
    let PetToys { yarn, mouse, wand, catnip, .. } = all;
    let [in_yarn, in_wand, in_mouse, in_nip] = rests;
    let stick = |(x, y): (f32, f32)| {
        let long = wand.stick;
        (Point::new(x - long * 0.22, y + long * 0.12), Point::new(x + long * 0.08, y - long * 0.1))
    };
    let turned = Quat::of(0.97, 0.0, 0.26, 0.0).normalized();
    // A toy out in the room leaves its place in the box drawn faintly, so the box shows what is missing.
    let mut ghost = line(look.ink25, 1.2 * px);
    ghost.set_path_effect(PathEffect::dash(&[4.0 * px, 4.0 * px], 0.0));
    if yarn.out {
        pen.canvas.draw_circle(in_yarn, yarn.radius, &ghost);
    } else {
        toys::yarn(pen, in_yarn, yarn.radius, yarn.q, None);
    }
    if mouse.out {
        let (long, high) = (mouse.length, mouse.height());
        pen.oval(sized(in_mouse.0 - long * 0.5, in_mouse.1 - high * 0.3, long, high * 0.9), &ghost);
    } else {
        let low = (in_mouse.0, in_mouse.1 + mouse.height() * 0.2);
        toys::mouse(pen, low, mouse.length, (turned, 0.8), None);
    }
    if wand.held {
        let (from, to) = stick(in_wand);
        pen.line(from, to, &ghost);
    } else {
        toys::wand(pen, stick(in_wand), None, 0.0, wand.stick * 0.26);
    }
    let bag = Bag { angle: catnip.angle(), fill: catnip.fill, faded: false };
    if catnip.held {
        let half = catnip.size / 2.0;
        pen.canvas.draw_rect(sized(in_nip.0 - half, in_nip.1 - half, catnip.size, catnip.size), &ghost);
    } else {
        toys::catnip(pen, in_nip, catnip.size, Bag { faded: refills, ..bag });
    }
    // Their shadows, fainter the higher they are; catnip on the floor and in the air; and the toys themselves.
    if mouse.out {
        let high = (room.floor - mouse.height() / 2.0 - mouse.y) / (mouse.length * 2.5);
        shadow(pen, mouse.x, room.floor, mouse.length * 0.42, high);
    }
    if yarn.out {
        let high = (room.floor - yarn.radius - yarn.y) / (yarn.radius * 6.0);
        shadow(pen, yarn.x, room.floor, yarn.radius * 0.95, high);
    }
    toys::flakes(pen, &catnip.flakes);
    if mouse.out {
        toys::mouse(pen, (mouse.x, mouse.y + mouse.hop), mouse.length, (mouse.q, mouse.key), Some(lies(&mouse.tail)));
    }
    if yarn.out {
        toys::yarn(pen, (yarn.x, yarn.y), yarn.radius, yarn.q, Some(lies(&yarn.strand)));
    }
    if wand.held {
        let ends = (Point::new(wand.hx, wand.hy), Point::from(wand.tip(room)));
        toys::wand(pen, ends, Some(lies(&wand.string)), wand.speed(), wand.stick * 0.3);
    }
    if catnip.held {
        toys::catnip(pen, (catnip.x, catnip.y), catnip.size, bag);
    }
}

/// What she says, in her box: beside her head as she moves, on her right where there is room, else on her left; above her on
/// a phone.
fn words(kit: &Kit, out: &Out, name: &str) -> Option<((i32, i32), Node)> {
    if out.line.is_empty() {
        return None;
    }
    let px = kit.density;
    let (w, _) = out.place.size;
    let compact = out.place.compact;
    let said = Said {
        line: out.line.clone(),
        typed: out.typed,
        name: name.to_string(),
        leans: (0.0, 0.0),
        caret: out.caret(),
        size: if compact { 18.0 } else { 20.0 },
    };
    if compact {
        let node = say(kit, said).outside(vec![Modifier::WidthIn(0, kit.px(380.0))]);
        let side = kit.px(16.0);
        let row = Node::stack((Bias::CENTER, Bias::START), vec![node])
            .outside(vec![Modifier::Width(w as i32), Modifier::Padding(side, kit.px(70.0), side, 0)]);
        return Some(((0, 0), row));
    }
    let node = say(kit, said).outside(vec![Modifier::WidthIn(0, (420.0 * px) as i32)]);
    let wide = measure(&node, Constraints::up_to(w as i32, INFINITY)).bounds.width as f32;
    let (room, gap, margin) = (&out.toys.room, 14.0 * px, 24.0 * px);
    let right = room.her_x + room.half_w * 0.92 + gap;
    let left = (room.her_x - room.half_w * 0.92 - gap - wide).max(margin);
    let x = if right + wide < w - margin { right } else { left };
    let y = ((room.head_y() - room.head_r * 0.85) as i32).max((64.0 * px) as i32);
    Some(((x as i32, y), node))
}

/// Her name and how fond of you she has grown, five hearts filled with foil; and sound, and Bye-bye.
fn head_row(kit: &Kit, out: &Out, sound: bool, width: i32) -> Node {
    let px = kit.density;
    let (step, high) = if out.place.compact { (20.0, 20.0) } else { (30.0, 26.0) };
    let full = (out.fondness() * 5.0 + 0.001) as usize;
    let hearts = Painter(Rc::new(move |canvas: &Canvas, r: Rect| {
        let own: Vec<Mark> = (0..5u8)
            .map(|i| Mark {
                shape: MarkShape::Heart,
                x: r.x as f32 + (step / 2.0 + f32::from(i) * step) * px,
                y: r.y as f32 + r.height as f32 / 2.0,
                rot: 0.0,
                scale: step * 0.37 * px,
                alpha: if usize::from(i) < full { 1.0 } else { 0.22 },
            })
            .collect();
        ink::particles(canvas, &own, (-0.3, -0.5));
    }));
    let pips = Node::space().outside(vec![
        Modifier::Width(kit.px(step * 5.0)),
        Modifier::Height(kit.px(high)),
        Modifier::Draw(hearts),
    ]);
    let fond = Node::row(kit.px(10.0), Bias::CENTER, vec![kit.label(CHESSY_NAME, false), pips]);
    let style = ActionStyle { toggled: Some(sound), ..ActionStyle::default() };
    let heard = kit.action(if sound { "Sound on" } else { "Sound off" }, style).pressing(Press::new(SOUND));
    let bye = kit.action("Bye-bye", ActionStyle::default()).pressing(Press::new(BYE));
    let actions = Node::row(kit.px(10.0), Bias::CENTER, vec![heard, bye]);
    let (side, above) = (kit.px(24.0), kit.px(18.0));
    Node::row_along(0, Along::Between, Bias::CENTER, vec![fond, actions]).outside(vec![
        Modifier::Width(width),
        Modifier::FillMaxWidth,
        Modifier::Padding(side, above, side, above),
    ])
}
