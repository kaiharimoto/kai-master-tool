//! `DrawingView.kt`: a guide's picture painted in the app, the same [`Drawing`] the PDF places on its pages. Its marks are in
//! greys between the look's ink and paper, its cards are real cards in the artwork the person chose, and its tags are places
//! to touch. Content, so named in the law with what it draws.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::ai::report::book::book_visuals;
use neue_core::ai::report::book::guide_card_index::GuideNames;
use neue_core::ai::report::book::ink::{Area, Drawing, Op, Seg, Shape, Weight, Words};
use neue_core::ai::report::book::pen;
use neue_core::model::card::Card;
use neue_kit::fonts::{Fonts, MEDIUM, REGULAR};
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node, Painter, Rect, kotlin_round};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::text::{Raster, in_a_picture};
use skia_safe::textlayout::{Paragraph, RectHeightStyle, RectWidthStyle, TextAlign};
use skia_safe::{
    Canvas, ClipOp, Color, CubicResampler, Paint, PaintCap, PaintJoin, PaintStyle, Path, PathBuilder, PathEffect,
    SamplingOptions, dash_path_effect,
};

use crate::card_back;
use crate::faces::{self, Corner, Faces, Shown, Slot, skia_rect};

/// `GuideLinkMark`: a link's own mark, 24 by 17 in its own measure, 16 dp wide and 12 tall in ink.
pub fn link_mark(kit: &Kit, mark: &str) -> Node {
    let path = skia_safe::Path::from_svg(mark).map(|path| path.with_fill_type(skia_safe::PathFillType::EvenOdd));
    let ink = kit.colors.ink;
    let paint = Painter::still(Rc::new(move |canvas: &Canvas, bounds| {
        let Some(path) = &path else { return };
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(ink);
        canvas.save();
        canvas.translate((bounds.x as f32, bounds.y as f32));
        canvas.scale((bounds.width as f32 / 24.0, bounds.height as f32 / 17.0));
        canvas.draw_path(path, &paint);
        canvas.restore();
    }));
    let size = vec![Modifier::Width(kit.px(16.0)), Modifier::Height(kit.px(12.0)), Modifier::Draw(paint)];
    Node::space().outside(size)
}

/// What the name of a place to touch in a picture begins with: then the row's id, `|`, and the tag.
pub const TAG: &str = "reader:tag:";

/// A rectangle in points: left, top, right, bottom.
pub type Points = [f32; 4];

fn points(a: Area) -> Points {
    [a.x, a.top, a.x + a.w, a.top + a.h]
}

fn meet(a: Points, b: Points) -> Points {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}

/// One thing drawn, out of its groups: how much of it is seen, and what cuts it.
#[derive(Debug, Clone, PartialEq)]
struct Mark {
    op: Op,
    alpha: f32,
    clip: Option<Points>,
}

/// A run of marks, or a run of cards over them, so a set card's veil still lies over its art.
#[derive(Debug, PartialEq)]
enum Layer {
    Marks(Rc<Vec<Mark>>),
    /// Each with its name and which copy of it in the picture it is: what a play's cards are followed by.
    Tiles(Vec<(Mark, String)>),
}

/// `layers(d)`.
fn layers(d: &Drawing) -> Vec<Layer> {
    struct Walk {
        out: Vec<Layer>,
        marks: Vec<Mark>,
        tiles: Vec<(Mark, String)>,
        seen: HashMap<String, usize>,
    }
    impl Walk {
        fn flush_marks(&mut self) {
            if !self.marks.is_empty() {
                self.out.push(Layer::Marks(Rc::new(std::mem::take(&mut self.marks))));
            }
        }
        fn flush_tiles(&mut self) {
            if !self.tiles.is_empty() {
                self.out.push(Layer::Tiles(std::mem::take(&mut self.tiles)));
            }
        }
        fn go(&mut self, ops: &[Op], alpha: f32, clip: Option<Points>) {
            for op in ops {
                let mark = || Mark { op: op.clone(), alpha, clip };
                match op {
                    Op::Card { .. } | Op::Artwork { .. } | Op::Back(_) => {
                        self.flush_marks();
                        let name = match op {
                            Op::Card { name, .. } | Op::Artwork { name, .. } => name.clone(),
                            _ => "\0back".to_string(),
                        };
                        let n = self.seen.entry(name.clone()).or_insert(0);
                        self.tiles.push((mark(), format!("{name}#{n}")));
                        *n += 1;
                    }
                    Op::Faded { alpha: own, ops } => self.go(ops, alpha * own, clip),
                    Op::Clip { area, ops } => {
                        let own = points(*area);
                        self.go(ops, alpha, Some(clip.map_or(own, |c| meet(c, own))));
                    }
                    Op::Tag { .. } => {}
                    Op::Group { ops, .. } => self.go(ops, alpha, clip),
                    _ => {
                        self.flush_tiles();
                        self.marks.push(mark());
                    }
                }
            }
        }
    }
    let mut walk = Walk { out: Vec::new(), marks: Vec::new(), tiles: Vec::new(), seen: HashMap::new() };
    walk.go(&d.ops, 1.0, None);
    walk.flush_marks();
    walk.flush_tiles();
    walk.out
}

/// Where each card of `d` is, by its name and copy: what the next picture's cards slide from.
pub fn card_places(d: &Drawing) -> HashMap<String, (f32, f32)> {
    let mut out = HashMap::new();
    for layer in layers(d) {
        let Layer::Tiles(tiles) = layer else { continue };
        for (mark, id) in tiles {
            if let Op::Card { area, .. } = mark.op {
                out.insert(id, (area.x, area.top));
            }
        }
    }
    out
}

/// The cards of `d` at `zoom` dp a point, each with its copies, where one of them stands as a square with neither a picture nor a name; else
/// nothing.
pub fn nameless(look: Look<'_>, d: &Drawing, zoom: f32) -> Vec<(String, usize)> {
    fn cards(ops: &[Op], out: &mut Vec<(String, f32)>) {
        for op in ops {
            match op {
                Op::Card { name, area } => out.push((name.clone(), area.w)),
                Op::Faded { ops, .. } | Op::Clip { ops, .. } | Op::Group { ops, .. } => cards(ops, out),
                _ => {}
            }
        }
    }
    if !look.faces.misses() {
        return Vec::new();
    }
    let mut all = Vec::new();
    cards(&d.ops, &mut all);
    let lacks = |(name, wide): &&(String, f32)| {
        (look.cards)(name).is_some_and(|card| look.faces.nameless(Slot::Guide(0, 0), &card, wide * zoom))
    };
    // Each is asked, so that all are wanted.
    if all.iter().filter(lacks).count() == 0 {
        return Vec::new();
    }
    let mut out: Vec<(String, usize)> = Vec::new();
    for (name, _) in all {
        match out.iter_mut().find(|(other, _)| *other == name) {
            Some((_, n)) => *n += 1,
            None => out.push((name, 1)),
        }
    }
    out
}

/// Cards in words: each by its name, with its copies where there are several.
pub fn in_words(cards: &[(String, usize)]) -> String {
    let one = |(name, n): &(String, usize)| if *n > 1 { format!("{name} \u{d7}{n}") } else { name.clone() };
    cards.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// A place to touch in a picture, in points.
#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    /// What it is of: `card:`, `link:`, `check:`, `entry:` and on.
    pub tag: String,
    /// Where.
    pub at: Points,
}

/// The names in a picture's own words, each a place to touch where it stands; a wrapped name is one reference on each of its
/// lines. What a chapter, a reference or a card has already keeps its own (`guideWordTargets`). `bounds` says where units
/// `from..to` of some words stand.
fn word_targets(
    layers: &[Layer],
    placed: &[Tag],
    names: &GuideNames,
    bounds: &dyn Fn(&Words, usize, usize) -> Option<Points>,
) -> Vec<Tag> {
    let units = |s: &str| s.encode_utf16().count();
    let mut text = String::new();
    let mut length = 0;
    let mut runs: Vec<(usize, &Mark, &Words)> = Vec::new();
    let marks = layers.iter().filter_map(|layer| match layer {
        Layer::Marks(marks) => Some(marks.iter()),
        Layer::Tiles(_) => None,
    });
    for mark in marks.flatten() {
        let Op::Text(words) = &mark.op else { continue };
        if neue_core::kotlin::is_blank(&words.text) || mark.alpha <= 0.0 {
            continue;
        }
        if let Some((.., last)) = runs.last() {
            let down = words.baseline - last.baseline;
            let same = words.size.to_bits() == last.size.to_bits();
            let goes_on = same && (0.0..=words.size * 2.0).contains(&down) && (down > 0.0 || words.x > last.x);
            text.push(if goes_on { ' ' } else { '\n' });
            length += 1;
        }
        runs.push((length, mark, words));
        text.push_str(&words.text);
        length += units(&words.text);
    }
    let fixed = |t: &&Tag| ["chapter:", "link:", "card:"].iter().any(|kind| t.tag.starts_with(kind));
    let fixed: Vec<Points> = placed.iter().filter(fixed).map(|t| t.at).collect();
    let mut out = Vec::new();
    let mut i = 0;
    for found in names.matches(&text) {
        while i + 1 < runs.len() && runs[i + 1].0 <= found.start {
            i += 1;
        }
        for (offset, mark, words) in runs.iter().skip(i).take_while(|run| run.0 < found.end) {
            let from = found.start.saturating_sub(*offset);
            let to = found.end.saturating_sub(*offset).min(units(&words.text));
            if from >= to {
                continue;
            }
            let Some(area) = bounds(words, from, to) else { continue };
            let at = mark.clip.map_or(area, |clip| meet(clip, area));
            let (x, y) = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
            let within = |f: &Points| (f[0]..=f[2]).contains(&x) && (f[1]..=f[3]).contains(&y);
            if at[0] >= at[2] || at[1] >= at[3] || fixed.iter().any(within) {
                continue;
            }
            out.push(Tag { tag: format!("entry:{}", found.card_id), at });
        }
    }
    out
}

/// A place to touch by its row and its tag: its name to a listener, and whether it is ticked where it can be; none for one that
/// does nothing, of which a listener is not told.
pub type Called<'a> = dyn Fn(&str, &str) -> Option<(String, Option<bool>)> + 'a;

/// What a picture is drawn with that is the same for every picture of a guide.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    /// The kit, in the guide's own look.
    pub kit: &'a Kit,
    /// The card pictures.
    pub faces: &'a Faces,
    /// Which card a name is.
    pub cards: &'a dyn Fn(&str) -> Option<Card>,
    /// What a card wears in its corner.
    pub corner: &'a dyn Fn(&Card) -> Option<Corner>,
    /// The names its words are matched against, where they can be touched.
    pub names: Option<&'a GuideNames>,
    /// The name of the card or archetype a tag opens, where it opens one.
    pub opens: &'a dyn Fn(&str) -> Option<String>,
    /// While a screen reader listens, what a place to touch in a row is called and whether it is ticked: the words round it are then
    /// told apart from the picture ([`super::aloud`]), and the picture says nothing more.
    pub heard: Option<&'a Called<'a>>,
}

/// A play's cards on their way: where each was, and how far they have come.
#[derive(Clone, Copy)]
pub struct Moving<'a> {
    /// Where each card was, by [`card_places`].
    pub from: &'a HashMap<String, (f32, f32)>,
    /// From 0 to 1.
    pub done: f32,
}

/// A picture taken apart once: its layers, their words set, its places to touch.
struct Ready {
    drawing: Rc<Drawing>,
    key: u32,
    layers: Vec<Layer>,
    painters: Vec<Option<Painter>>,
    tags: Vec<Tag>,
}

/// The drawing, its scale, the look's ink and paper, and whether its words can be touched.
type Asked = (usize, u32, [u32; 2], bool);

/// The pictures taken apart, by the drawing, its scale, the look and whether its words can be touched: kept while they are in
/// sight or lately were.
#[derive(Default)]
pub struct Pictures {
    ready: RefCell<HashMap<Asked, Rc<Ready>>>,
    next: std::cell::Cell<u32>,
}

/// How many are kept before all but those asked for since are let go.
const KEPT: usize = 256;

fn argb(colour: Color) -> u32 {
    u32::from_be_bytes([colour.a(), colour.r(), colour.g(), colour.b()])
}

impl Pictures {
    fn ready(&self, look: Look<'_>, drawing: &Rc<Drawing>, scale: f32, touched: bool) -> Rc<Ready> {
        let colors = &look.kit.colors;
        // The drawing is held by what is kept under its address, so no other can come to stand there.
        let of: Asked =
            (Rc::as_ptr(drawing) as usize, scale.to_bits(), [argb(colors.ink), argb(colors.paper)], touched);
        if let Some(ready) = self.ready.borrow().get(&of) {
            return Rc::clone(ready);
        }
        let layers = layers(drawing);
        let painter = |layer: &Layer| match layer {
            Layer::Marks(marks) => Some(marks_painter(look.kit, marks, scale)),
            Layer::Tiles(_) => None,
        };
        let painters = layers.iter().map(painter).collect();
        let placed = drawing.tags().into_iter().map(|(tag, at)| Tag { tag: tag.to_string(), at: points(at) });
        let mut tags: Vec<Tag> = placed.collect();
        if let Some(names) = look.names.filter(|_| touched) {
            let bounds = |words: &Words, from: usize, to: usize| stands(look.kit, words, scale, from..to);
            let own = word_targets(&layers, &tags, names, &bounds);
            tags.extend(own);
        }
        // The larger under the smaller, so what is inside another is the one touched.
        let area = |t: &Tag| (t.at[2] - t.at[0]) * (t.at[3] - t.at[1]);
        tags.sort_by(|a, b| area(b).total_cmp(&area(a)));
        let key = self.next.get();
        self.next.set(key.wrapping_add(1));
        let ready = Rc::new(Ready { drawing: Rc::clone(drawing), key, layers, painters, tags });
        let mut all = self.ready.borrow_mut();
        if all.len() >= KEPT {
            // What a page still shows is held by the page's own nodes for no longer than a frame: it is made again.
            *all = HashMap::new();
        }
        all.insert(of, Rc::clone(&ready));
        ready
    }

    /// `DrawingView`: the picture at `zoom` dp a point. `row` names its places to touch, where it has any; `moving` is a play's
    /// cards on their way.
    pub fn view(
        &self,
        look: Look<'_>,
        drawing: &Rc<Drawing>,
        zoom: f32,
        row: Option<&str>,
        moving: Option<Moving<'_>>,
    ) -> Node {
        let kit = look.kit;
        let scale = zoom * kit.density;
        let ready = self.ready(look, drawing, scale, row.is_some());
        let drawing = &ready.drawing;
        let (mut at, mut children) = (Vec::new(), Vec::new());
        for (k, (layer, painter)) in ready.layers.iter().zip(&ready.painters).enumerate() {
            match (layer, painter) {
                (Layer::Marks(_), Some(painter)) => {
                    let mut marks = Node::space().with(Modifier::FillMaxSize).with(Modifier::Draw(painter.clone()));
                    // The marks after the first cards are what changed with them: they come as the cards land.
                    if let Some(m) = moving.filter(|m| k > 0 && m.done < 1.0) {
                        marks = marks.outside(vec![Modifier::Alpha(m.done)]);
                    }
                    at.push((0, 0));
                    children.push(marks);
                }
                (Layer::Tiles(tiles), _) => {
                    for (n, (mark, id)) in tiles.iter().enumerate() {
                        let slot = Slot::Guide(ready.key, k * 1_000 + n);
                        let (place, node) = tile(look, mark, id, slot, zoom, moving);
                        at.push(place);
                        children.push(if look.heard.is_some() { hushed(node) } else { node });
                    }
                }
                (Layer::Marks(_), None) => {}
            }
        }
        let mut told: Vec<String> = Vec::new();
        // The smaller lie over the larger; they are heard as they are read, from the top.
        let order = |tag: &Tag| ready.tags.iter().filter(|t| (t.at[1], t.at[0]) < (tag.at[1], tag.at[0])).count();
        for tag in row.iter().flat_map(|row| ready.tags.iter().map(move |tag| (row, tag))) {
            let (row, tag) = tag;
            let (at_tag, (w, h)) = tile_bounds(kit, tag.at, zoom);
            let kind = tag.tag.split(':').next();
            let topic = (look.opens)(&tag.tag);
            let caption = match kind {
                Some("card") => "Open",
                _ if topic.is_some() => "Open",
                Some("check") => "Tick",
                _ => "Show",
            };
            let name = format!("{TAG}{row}|{}", tag.tag);
            // What opens says its name to a screen reader; a step or a tick is told by what is drawn.
            let press = topic.map_or_else(|| Press::new(&name), |topic| Press::labelled(&name, topic)).caption(caption);
            at.push(at_tag);
            let mut chain = Vec::new();
            let (mut press, mut again) = (press, false);
            if let Some(heard) = look.heard {
                chain.push(Modifier::Read(i32::try_from(order(tag)).unwrap_or(i32::MAX)));
                if let Some((called, ticked)) = heard(row, &tag.tag) {
                    if let Some(on) = ticked {
                        chain.push(Modifier::Is(Box::new(Is::a(What::Switch).on(on))));
                    }
                    // A name on two lines is one thing to hear.
                    again = ticked.is_none() && told.contains(&called);
                    told.push(called.clone());
                    press.called = Some(called);
                } else {
                    again = true;
                }
            }
            let read = usize::from(chain.first().is_some_and(|first| matches!(first, Modifier::Read(_))));
            chain.insert(read, Modifier::Press(press));
            chain.extend([Modifier::Width(w), Modifier::Height(h)]);
            let place = Node::space().outside(chain);
            children.push(if again { hushed(place) } else { place });
        }
        Node::place(at, children).outside(vec![
            Modifier::Width(kit.px(drawing.width * zoom)),
            Modifier::Height(kit.px(drawing.height * zoom)),
        ])
    }
}

/// `node`, of which a listener is told nothing.
fn hushed(node: Node) -> Node {
    Node::stack((Bias::START, Bias::START), vec![node]).with(Modifier::Silent)
}

/// Neighbouring cards share a rounded edge: rounding their sizes apart leaves a seam between them (`tileBounds`).
fn tile_bounds(kit: &Kit, at: Points, zoom: f32) -> ((i32, i32), (i32, i32)) {
    let [left, top, right, bottom] = at.map(|v| kit.px(v * zoom));
    ((left, top), ((right - left).max(0), (bottom - top).max(0)))
}

/// A card, an artwork or the card back, where it stands.
fn tile(
    look: Look<'_>,
    mark: &Mark,
    id: &str,
    slot: Slot,
    zoom: f32,
    moving: Option<Moving<'_>>,
) -> ((i32, i32), Node) {
    let kit = look.kit;
    let sized = |node: Node, w: i32, h: i32| node.outside(vec![Modifier::Width(w), Modifier::Height(h)]);
    let faded = |node: Node, alpha: f32| if alpha < 1.0 { node.outside(vec![Modifier::Alpha(alpha)]) } else { node };
    let (area, node, mut place, mut alpha) = match &mark.op {
        Op::Card { name, area } => {
            let (at, (w, h)) = tile_bounds(kit, points(*area), zoom);
            let node = if let Some(card) = (look.cards)(name) {
                let shown = Shown { corner: (look.corner)(&card), ..Shown::default() };
                faces::face(kit, look.faces, slot, &card, w, h, shown)
            } else {
                // A card the pool does not know: its name in its place, quiet.
                let words = kit.nu_text(name, Role::Text, kit.colors.quiet, Some(5), TextAlign::Left);
                let two = kit.px(2.0);
                sized(words.outside(vec![Modifier::Padding(two, two, two, two)]), w, h)
            };
            (*area, node, at, mark.alpha)
        }
        Op::Artwork { name, area } => {
            let node = artwork(look, name, *area, slot, zoom);
            let place = (kit.px(area.x * zoom), kit.px(area.top * zoom));
            // Its own box cuts it, and no other.
            return (place, faded(node, mark.alpha));
        }
        Op::Back(area) => {
            let back = Node::space().with(Modifier::Draw(card_back::back(1.0)));
            let (at, (w, h)) = tile_bounds(kit, points(*area), zoom);
            (*area, sized(back, w, h), at, mark.alpha)
        }
        _ => return ((0, 0), Node::space()),
    };
    if let Some(m) = moving.filter(|m| m.done < 1.0 && matches!(mark.op, Op::Card { .. })) {
        let left = 1.0 - m.done;
        if let Some((x, y)) = m.from.get(id) {
            place.0 += kotlin_round((x - area.x) * zoom * kit.density * left);
            place.1 += kotlin_round((y - area.top) * zoom * kit.density * left);
        } else {
            place.1 += kotlin_round(10.0 * kit.density * left);
            alpha *= m.done;
        }
    }
    let node = faded(node, alpha);
    let Some(clip) = mark.clip else { return (place, node) };
    // It keeps its size and its place, and the cut shows a part of it (`Cut`).
    let (corner, (wide, high)) = tile_bounds(kit, clip, zoom);
    let inside = Node::place(vec![(place.0 - corner.0, place.1 - corner.1)], vec![node]);
    (corner, inside.outside(vec![Modifier::Width(wide), Modifier::Height(high), Modifier::Clip]))
}

/// A card's art alone, cut from its frame to cover its box (`Artwork`). Art the pool does not have keeps its room.
fn artwork(look: Look<'_>, name: &str, area: Area, slot: Slot, zoom: f32) -> Node {
    let kit = look.kit;
    let (w, h) = (kit.px(area.w * zoom), kit.px(area.h * zoom));
    let sized = vec![Modifier::Width(w), Modifier::Height(h)];
    let Some(card) = (look.cards)(name) else { return Node::space().outside(sized) };
    let whole = pen::cover_art(Area::new(0.0, 0.0, area.w * zoom, area.h * zoom));
    let at = [whole.x, whole.top, whole.w, whole.h].map(|v| kit.px(v));
    let worn = look.faces.worn(card.id.0);
    // Asked for as every card's picture is, and drawn from the best there is of it.
    let small = look.faces.decoded(slot, worn, at[2]);
    let picture = look.faces.best(worn).or(small);
    let draw = Painter::still(Rc::new(move |canvas: &Canvas, bounds: Rect| {
        let Some(picture) = &picture else { return };
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        let to = Rect { x: bounds.x + at[0], y: bounds.y + at[1], width: at[2], height: at[3] };
        let sampling = SamplingOptions::from(CubicResampler::mitchell());
        canvas.draw_image_rect_with_sampling_options(picture, None, skia_rect(to), sampling, &paint);
    }));
    let picture = Node::space().with(Modifier::FillMaxSize).with(Modifier::Draw(draw));
    let mut chain = sized;
    chain.extend([Modifier::Clip, Modifier::Describes(card.name.clone())]);
    Node::stack((Bias::START, Bias::START), vec![picture]).outside(chain)
}

/// `NuColors.gray`: ink, `level` of the way to paper; `alpha` of it seen.
fn gray(kit: &Kit, level: f32, alpha: f32) -> Color {
    let gray = between(kit.colors.ink, kit.colors.paper, level.clamp(0.0, 1.0));
    gray.with_a((alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Compose's `lerp(from, to, t)`, which goes by `Oklab`.
pub(crate) fn between(from: Color, to: Color, t: f32) -> Color {
    let (from, to) = (lab(from), lab(to));
    from_lab(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t))
}

/// A channel of sRGB as light.
pub(crate) fn linear(v: u8) -> f32 {
    let v = f32::from(v) / 255.0;
    if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

/// `row` · `of`, for each row.
fn times(rows: [[f32; 3]; 3], of: [f32; 3]) -> [f32; 3] {
    rows.map(|row| row[0] * of[0] + row[1] * of[1] + row[2] * of[2])
}

fn lab(c: Color) -> [f32; 3] {
    let cones = times(
        [
            [0.412_221_46, 0.536_332_55, 0.051_445_995],
            [0.211_903_5, 0.680_699_5, 0.107_396_96],
            [0.088_302_46, 0.281_718_85, 0.629_978_7],
        ],
        [c.r(), c.g(), c.b()].map(linear),
    );
    times(
        [
            [0.210_454_26, 0.793_617_8, -0.004_072_047],
            [1.977_998_5, -2.428_592_2, 0.450_593_7],
            [0.025_904_037, 0.782_771_77, -0.808_675_77],
        ],
        cones.map(f32::cbrt),
    )
}

fn from_lab(lab: [f32; 3]) -> Color {
    let cones = times(
        [[1.0, 0.396_337_78, 0.215_803_76], [1.0, -0.105_561_346, -0.063_854_17], [1.0, -0.089_484_18, -1.291_485_5]],
        lab,
    );
    let light = times(
        [
            [4.076_741_7, -3.307_711_6, 0.230_969_94],
            [-1.268_438, 2.609_757_4, -0.341_319_4],
            [-0.004_196_086_3, -0.703_418_6, 1.707_614_7],
        ],
        cones.map(|v| v.powi(3)),
    );
    let [r, g, b] = light.map(|v| {
        let v = v.clamp(0.0, 1.0);
        let v = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (v * 255.0).round() as u8
    });
    Color::from_rgb(r, g, b)
}

/// A thumbnail's band, or a visual's palette role, `alpha` of it seen (`GuideInk`).
fn band(rgb: i32, alpha: f32) -> Color {
    let part = |shift: i32| u8::try_from((rgb >> shift) & 0xFF).unwrap_or(0);
    Color::from_argb((alpha.clamp(0.0, 1.0) * 255.0).round() as u8, part(16), part(8), part(0))
}

fn set(fonts: &Fonts, raster: Raster, words: &Words, scale: f32, colour: Color) -> Paragraph {
    let file = if words.weight == Weight::Regular { REGULAR } else { MEDIUM };
    in_a_picture(fonts, (file, words.size * scale, words.tracking * scale), colour, raster, &words.text)
}

/// How far down its words stand (`firstBaseline`): a line is as tall as whole pixels, and Compose reads where its words
/// stand from its foot, which is not quite what the font asks above them.
fn baseline(paragraph: &Paragraph) -> f32 {
    paragraph.get_line_metrics_at(0).map_or_else(|| paragraph.alphabetic_baseline(), |line| line.baseline as f32)
}

/// Where units `range` of `words` stand, in points, by the same shaping as they are painted with.
fn stands(kit: &Kit, words: &Words, scale: f32, range: std::ops::Range<usize>) -> Option<Points> {
    let paragraph = set(&kit.fonts, kit.raster, words, scale, kit.colors.ink);
    let boxes = paragraph.get_rects_for_range(range, RectHeightStyle::Max, RectWidthStyle::Tight);
    let (first, last) = (boxes.first()?.rect, boxes.last()?.rect);
    let up = baseline(&paragraph);
    // As far along as the words are painted (`paint_mark`).
    let from = words.x - words.tracking / 2.0;
    Some([
        from + first.left.min(last.left) / scale,
        words.baseline + (first.top - up) / scale,
        from + first.right.max(last.right) / scale,
        words.baseline + (first.bottom - up) / scale,
    ])
}

/// A run of marks, its words set the first time it is drawn.
fn marks_painter(kit: &Kit, marks: &Rc<Vec<Mark>>, scale: f32) -> Painter {
    let (kit, marks) = (kit.clone(), Rc::clone(marks));
    let set: Vec<OnceCell<Paragraph>> = marks.iter().map(|_| OnceCell::new()).collect();
    Painter::still(Rc::new(move |canvas: &Canvas, bounds: Rect| {
        canvas.save();
        canvas.translate((bounds.x as f32, bounds.y as f32));
        for (mark, set) in marks.iter().zip(&set) {
            if let Some(clip) = mark.clip {
                let [l, t, r, b] = clip.map(|v| v * scale);
                canvas.save();
                canvas.clip_rect(skia_safe::Rect::new(l, t, r, b), ClipOp::Intersect, true);
                paint_mark(&kit, canvas, mark, set, scale);
                canvas.restore();
            } else {
                paint_mark(&kit, canvas, mark, set, scale);
            }
        }
        canvas.restore();
    }))
}

fn dashed(dash: Option<f32>, scale: f32) -> Option<PathEffect> {
    dash.and_then(|d| dash_path_effect::new(&[d * scale, d * scale], 0.0))
}

fn paint_mark(kit: &Kit, canvas: &Canvas, mark: &Mark, set_once: &OnceCell<Paragraph>, s: f32) {
    let alpha = mark.alpha;
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    let rect = |a: &Area| skia_safe::Rect::from_xywh(a.x * s, a.top * s, a.w * s, a.h * s);
    let mut stroked = |colour: Color, width: f32, dash: Option<f32>| {
        paint.set_color(colour);
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(width * s);
        paint.set_stroke_miter(4.0);
        paint.set_path_effect(dashed(dash, s));
        paint.clone()
    };
    match &mark.op {
        Op::FillRect { area, gray: level } => {
            paint.set_color(gray(kit, *level, alpha));
            canvas.draw_rect(rect(area), &paint);
        }
        Op::StrokeRect { area, gray: level, line, dash } => {
            canvas.draw_rect(rect(area), &stroked(gray(kit, *level, alpha), *line, *dash));
        }
        Op::Line { from, to, gray: level, width, dash } => {
            let paint = stroked(gray(kit, *level, alpha), *width, *dash);
            canvas.draw_line((from.0 * s, from.1 * s), (to.0 * s, to.1 * s), &paint);
        }
        Op::Fill { shape, gray: level } => {
            paint.set_color(gray(kit, *level, alpha));
            canvas.draw_path(&path(shape, s), &paint);
        }
        Op::Stroke { shape, gray: level, width, dash, round } => {
            let mut paint = stroked(gray(kit, *level, alpha), *width, *dash);
            if *round {
                paint.set_stroke_cap(PaintCap::Round);
                paint.set_stroke_join(PaintJoin::Round);
            }
            canvas.draw_path(&path(shape, s), &paint);
        }
        Op::Text(words) => {
            let paragraph =
                set_once.get_or_init(|| set(&kit.fonts, kit.raster, words, s, gray(kit, words.gray, alpha)));
            // This Skia puts half a letter's tracking before it, and Compose's puts it all after (`Words::nudge`).
            let x = words.x * s - words.tracking * s / 2.0;
            paragraph.paint(canvas, (x, words.baseline * s - baseline(paragraph)));
        }
        Op::FillRgb { area, rgb } => {
            paint.set_color(band(*rgb, alpha));
            canvas.draw_rect(rect(area), &paint);
        }
        Op::Paint { area, role } => {
            let rgb = if dark(kit) { book_visuals::dark(role) } else { book_visuals::light(role) };
            paint.set_color(band(rgb, alpha));
            canvas.draw_rect(rect(area), &paint);
        }
        Op::Card { .. }
        | Op::Artwork { .. }
        | Op::Back(_)
        | Op::Group { .. }
        | Op::Clip { .. }
        | Op::Faded { .. }
        | Op::Tag { .. } => {}
    }
}

/// `paper.luminance() < 0.5`.
fn dark(kit: &Kit) -> bool {
    let c = kit.colors.paper;
    0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b()) < 0.5
}

fn path(shape: &Shape, s: f32) -> Path {
    let mut path = PathBuilder::new();
    for seg in &shape.segs {
        match *seg {
            Seg::Move(x, y) => {
                path.move_to((x * s, y * s));
            }
            Seg::To(x, y) => {
                path.line_to((x * s, y * s));
            }
            Seg::Curve([x1, y1, x2, y2, x, y]) => {
                path.cubic_to((x1 * s, y1 * s), (x2 * s, y2 * s), (x * s, y * s));
            }
            Seg::Close => {
                path.close();
            }
        }
    }
    path.detach()
}

#[cfg(test)]
mod tests {
    use neue_core::ai::report::book::ink::Weight;

    use super::*;

    fn words(text: &str, x: f32, baseline: f32) -> Op {
        let (size, gray, tracking) = (10.0, 0.0, 0.0);
        Op::Text(Words { text: text.into(), x, baseline, size, weight: Weight::Regular, gray, tracking })
    }

    fn drawing(ops: Vec<Op>) -> Drawing {
        Drawing { width: 200.0, height: 100.0, ops }
    }

    fn card(name: &str, x: f32) -> Op {
        Op::Card { name: name.into(), area: Area::new(x, 5.0, 20.0, 30.0) }
    }

    #[test]
    fn a_picture_comes_apart_into_marks_and_the_cards_over_them() {
        let faded = Op::Faded { alpha: 0.5, ops: vec![words("one", 0.0, 10.0), card("Lamp Moth", 0.0)] };
        let clip = |x: f32, ops| Op::Clip { area: Area::new(x, 0.0, 50.0, 50.0), ops };
        let cut = clip(0.0, vec![clip(30.0, vec![card("Lamp Moth", 40.0)])]);
        let of = layers(&drawing(vec![faded, cut, words("two", 0.0, 60.0)]));
        let [Layer::Marks(under), Layer::Tiles(cards), Layer::Marks(over)] = &of[..] else { panic!("{of:?}") };
        assert_eq!((under[0].alpha, over[0].alpha), (0.5, 1.0));
        assert_eq!(cards.iter().map(|(_, id)| id.as_str()).collect::<Vec<_>>(), ["Lamp Moth#0", "Lamp Moth#1"]);
        assert_eq!(cards[1].0.clip, Some([30.0, 0.0, 50.0, 50.0]));
    }

    /// B641, as `CutCardTest`: a card in a cut box was made as small as the cut and stood outside it, so one set face down in a
    /// guide showed its front.
    #[test]
    fn a_back_cut_in_parts_is_the_back_whole() {
        let back = || Op::Back(Area::new(5.0, 5.0, 60.0, 87.0));
        let cut = |top: f32, h: f32| Op::Clip { area: Area::new(5.0, 5.0 + top, 60.0, h), ops: vec![back()] };
        // As a set card's back is drawn: bands of it one under another, and the rest.
        let bands: Vec<Op> = (0..40u8).map(|y| cut(f32::from(y), 1.0)).chain([cut(40.0, 47.0)]).collect();
        let colors = *neue_kit::tokens::tokens().colors(neue_kit::tokens::Look::Light, false);
        let kit = Kit::new(Fonts::new().expect("the fonts"), colors, 1.0);
        let faces = Faces::new();
        let (cards, corner, opens) = (|_: &str| None, |_: &Card| None, |_: &str| None);
        let look =
            Look { kit: &kit, faces: &faces, cards: &cards, corner: &corner, names: None, opens: &opens, heard: None };
        // At zooms whose points are no whole pixels, too: neighbouring cuts share an edge.
        for zoom in [1.0, 1.3, 2.625] {
            let pixels = |ops: Vec<Op>| {
                let node = Pictures::default().view(look, &Rc::new(drawing(ops)), zoom, None, None);
                let mut surface = skia_safe::surfaces::raster_n32_premul((600, 300)).expect("a surface");
                surface.canvas().clear(skia_safe::Color::WHITE);
                neue_kit::layout::measure(&node, neue_kit::layout::Constraints::up_to(600, 300))
                    .paint(surface.canvas());
                let shot = surface.image_snapshot();
                shot.peek_pixels().expect("its pixels").pixels::<u32>().expect("whole").to_vec()
            };
            let whole = pixels(vec![back()]);
            let inked = whole.iter().filter(|p| **p != u32::MAX).count();
            // Its picture has white in it too.
            assert!(inked as f32 > 60.0 * 87.0 * zoom * zoom * 0.75, "{inked} pixels of a back");
            let apart = pixels(bands.clone()).iter().zip(&whole).filter(|(a, b)| a != b).count();
            assert_eq!(apart, 0, "at {zoom}");
        }
    }

    #[test]
    fn a_grey_is_the_one_kotlin_draws() {
        let looks = [neue_kit::tokens::Look::Light, neue_kit::tokens::Look::Dark];
        for (look, dark) in looks.into_iter().zip([false, true]) {
            let colors = *neue_kit::tokens::tokens().colors(look, false);
            let kit = Kit::new(Fonts::new().expect("the fonts"), colors, 1.0);
            assert_eq!(gray(&kit, 0.0, 1.0), kit.colors.ink);
            assert_eq!(gray(&kit, 1.0, 1.0), kit.colors.paper);
            assert_eq!(super::dark(&kit), dark);
        }
    }

    fn targets(ops: Vec<Op>) -> Vec<Tag> {
        let book = crate::reader::passages::tests::named();
        let names = crate::reader::passages::tests::index(&book).into_names();
        let drawing = drawing(ops);
        let placed: Vec<Tag> =
            drawing.tags().into_iter().map(|(tag, at)| Tag { tag: tag.to_string(), at: points(at) }).collect();
        word_targets(&layers(&drawing), &placed, &names, &|w, from, to| {
            let [from, to] = [from, to].map(|n| n as f32 * 8.0);
            Some([w.x + from, w.baseline - 12.0, w.x + to, w.baseline + 4.0])
        })
    }

    fn tag(tag: &str, at: Points) -> Tag {
        Tag { tag: tag.into(), at }
    }

    #[test]
    fn a_wrapped_name_is_touched_on_each_of_its_lines() {
        let links =
            targets(vec![words("Set Kettle", 0.0, 16.0), words("Orchard now.", 0.0, 36.0), words("Moths", 24.0, 56.0)]);
        let want = [
            tag("entry:15", [32.0, 4.0, 80.0, 20.0]),
            tag("entry:15", [0.0, 24.0, 56.0, 40.0]),
            tag("entry:-1", [24.0, 44.0, 64.0, 60.0]),
        ];
        assert_eq!(links, want);
    }

    #[test]
    fn what_cuts_a_name_cuts_its_place_and_a_place_already_there_is_kept() {
        let placed = |name: &str, top: f32| {
            let area = Area::new(0.0, top, 104.0, 24.0);
            Op::Tag { area, tag: name.into() }
        };
        let links = targets(vec![
            words("Kettle", 0.0, 16.0),
            placed("chapter:plan", 0.0),
            words("Kettle", 0.0, 40.0),
            placed("card:Kettle Orchard", 24.0),
            Op::Clip { area: Area::new(16.0, 48.0, 80.0, 24.0), ops: vec![words("Kettle", 0.0, 64.0)] },
            Op::Faded { alpha: 0.0, ops: vec![words("Kettle", 0.0, 88.0)] },
        ]);
        assert_eq!(links, [tag("entry:15", [16.0, 52.0, 48.0, 68.0])]);
    }
}
