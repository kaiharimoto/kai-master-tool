//! A page painted again only where it changed (LATER 24, `docs/rust/handoff/painted-in-part.md`).
//!
//! Skia works out a curve by whether it lies whole within the clip, and rounds a row of pixels otherwise where it is cut in two. So
//! nothing is painted under a clip of its own: **whatever touches a changed box is drawn whole**, by the very calls that draw a whole
//! page, on a sheet apart from the window, and the boxes alone are taken from there.
//!
//! What changed is never what somebody thinks changed. Every part that may be drawn otherwise while the page stands as it was laid
//! out says what it is drawn from now: a painter ([`Painter::tells`]), and what a layer, a fade or a choice comes to.
//! [`Placed::stands_drawn`] asks each of them once, [`Stands::changed`] holds them to the painting before, and the page is painted
//! from those very answers. A painter that says nothing leaves its page painted whole.

use std::cell::Cell;
use std::rc::Rc;

use skia_safe::{Canvas, IRect, M44, Matrix, PictureRecorder, Rect as SkRect, RoundOut};

use crate::grounds::{Ground, Tile};
use crate::layout::{Alike, Hears, Layer, Layered, Over, Painter, Placed, Rect, Said, Says, Seen};

/// The most boxes painted apart: past them they are one.
const MOST: usize = 12;
/// Further than anything on a page is drawn.
const FAR: f32 = 200_000.0;

/// One box of the page's tree as it stands on the window, in whole pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Part {
    /// What it draws itself.
    own: IRect,
    /// That and all that is inside it.
    all: IRect,
    /// How many boxes it is, with those inside it.
    size: usize,
}

/// A page as it is drawn now: where each of its boxes is, and what those that may change say.
#[derive(Default)]
pub struct Stands {
    parts: Vec<Part>,
    /// What those boxes say that may be drawn otherwise, in the tree's order.
    says: Vec<Told>,
    /// How far past its box what is held over Material's ground fades into it.
    fades: f32,
    /// Those that hear where they stand, in the order they are painted.
    hears: Vec<Standing>,
}

/// One that hears where it stands, its box there, and how much of it can be seen.
type Standing = (Rc<Hears>, SkRect, SkRect);

/// What one box of the tree said.
pub(crate) struct Told {
    /// Its place in the tree.
    at: usize,
    pub(crate) seen: Seen,
    pub(crate) through: Option<Rc<dyn Said>>,
    pub(crate) layered: Option<Matrix>,
    pub(crate) layer: Option<M44>,
    pub(crate) said: Option<Rc<dyn Said>>,
    /// Which of its children is over the others.
    pub(crate) over: Option<usize>,
    /// How far it and all in it reach, and how far the child that is over the others does.
    reach: IRect,
    over_reach: IRect,
}

impl Told {
    /// Whether it is drawn as `other` was, but for the child that is over the others.
    fn is_as(&self, other: &Told) -> bool {
        self.holds_as(other) && alike(self.said.as_ref(), other.said.as_ref()) && self.reach == other.reach
    }

    /// Whether what is in it is seen through the same as `other`'s was.
    fn holds_as(&self, other: &Told) -> bool {
        let nine =
            |matrix: Option<Matrix>| matrix.map(|matrix| std::array::from_fn::<_, 9, _>(|i| matrix[i].to_bits()));
        let all = |matrix: &Option<M44>| {
            matrix.as_ref().map(|matrix| {
                let mut all = [0.0; 16];
                matrix.get_col_major(&mut all);
                all.map(f32::to_bits)
            })
        };
        self.seen == other.seen
            && alike(self.through.as_ref(), other.through.as_ref())
            && nine(self.layered) == nine(other.layered)
            && all(&self.layer) == all(&other.layer)
    }
}

fn alike(one: Option<&Rc<dyn Said>>, other: Option<&Rc<dyn Said>>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => one.is_as(&**other),
        (one, other) => one.is_none() && other.is_none(),
    }
}

/// The boxes to be painted, none for all there are, and where in the tree one is.
#[derive(Clone, Copy)]
pub(crate) struct Partly<'a> {
    stands: &'a Stands,
    boxes: Option<&'a [IRect]>,
    at: usize,
}

impl<'a> Partly<'a> {
    /// The same box, all of it to be painted.
    pub(crate) fn whole(self) -> Self {
        Partly { boxes: None, ..self }
    }

    /// What it said, where it may be drawn otherwise.
    pub(crate) fn told(&self) -> Option<&'a Told> {
        self.stands.told(self.at)
    }

    fn touches(&self, reach: IRect) -> bool {
        self.boxes.is_none_or(|boxes| boxes.iter().any(|one| IRect::intersects(one, &reach)))
    }

    /// Whether it, or anything inside it, is drawn in one of the boxes.
    pub(crate) fn touched(&self) -> bool {
        self.stands.parts.get(self.at).is_none_or(|part| self.touches(part.all))
    }

    /// Whether what it draws itself is.
    pub(crate) fn own_touched(&self) -> bool {
        self.stands.parts.get(self.at).is_none_or(|part| self.touches(part.own))
    }

    /// Its `ground`. One of a single colour with nothing to be seen through it, on whole pixels, is the same however much of it is
    /// filled, so only the boxes are.
    pub(crate) fn ground(&self, canvas: &Canvas, bounds: Rect, ground: Ground, tile: Option<&Tile>) {
        let solid = match (ground, tile) {
            (Ground::Paper(colour), _) | (Ground::Over(colour) | Ground::Veil(colour), None) => Some(colour),
            _ => None,
        };
        let on = canvas.local_to_device_as_3x3();
        let (x, y) = (on.translate_x(), on.translate_y());
        let whole = on.is_translate() && x.fract() == 0.0 && y.fract() == 0.0 && x.abs() < FAR && y.abs() < FAR;
        let Some(boxes) = self.boxes.filter(|_| whole && solid.is_some_and(|colour| colour.a() == 255)) else {
            crate::grounds::ground(canvas, bounds, ground, tile);
            return;
        };
        let own = IRect::from_xywh(bounds.x, bounds.y, bounds.width, bounds.height);
        for one in boxes {
            let r = common(own, one.with_offset((-x as i32, -y as i32)));
            if !r.is_empty() {
                let part = Rect { x: r.left, y: r.top, width: r.width(), height: r.height() };
                crate::grounds::ground(canvas, part, ground, tile);
            }
        }
    }

    /// Each of the `count` boxes right inside it.
    pub(crate) fn children(self, count: usize) -> Vec<Self> {
        let mut at = self.at + 1;
        (0..count)
            .map(|_| {
                let own = Partly { at, ..self };
                at += self.stands.parts.get(at).map_or(1, |part| part.size);
                own
            })
            .collect()
    }
}

/// `boxes` with `one` among them, those that touch made one.
pub fn join(boxes: &mut Vec<IRect>, mut one: IRect) {
    if one.is_empty() {
        return;
    }
    while let Some(at) = boxes.iter().position(|other| IRect::intersects(other, &one)) {
        one = joined(boxes.swap_remove(at), one);
    }
    boxes.push(one);
    if boxes.len() > MOST {
        let all = boxes.iter().copied().fold(IRect::default(), joined);
        *boxes = vec![all];
    }
}

fn joined(one: IRect, other: IRect) -> IRect {
    match (one.is_empty(), other.is_empty()) {
        (true, _) => other,
        (_, true) => one,
        _ => IRect::new(
            one.left.min(other.left),
            one.top.min(other.top),
            one.right.max(other.right),
            one.bottom.max(other.bottom),
        ),
    }
}

fn common(one: IRect, other: IRect) -> IRect {
    IRect::intersect(&one, &other).unwrap_or_default()
}

impl Stands {
    /// What the box `at` in the tree said, where it may be drawn otherwise.
    fn told(&self, at: usize) -> Option<&Told> {
        let at = self.says.binary_search_by_key(&at, |told| told.at).ok()?;
        self.says.get(at)
    }

    /// Where `page`, which stands so, is another than the page `was` that stood as `before`, though it was laid out again.
    pub fn changed_from(&self, page: &Placed, (was, before): (&Placed, &Stands)) -> Vec<IRect> {
        let mut boxes = Vec::new();
        self.differs((page, 0), (was, before, 0), &mut boxes);
        boxes
    }

    fn differs(
        &self,
        (page, at): (&Placed, usize),
        (was, before, then): (&Placed, &Stands, usize),
        out: &mut Vec<IRect>,
    ) {
        let (Some(now), Some(old)) = (self.parts.get(at), before.parts.get(then)) else { return };
        let (told, said) = (self.told(at), before.told(then));
        let through = match (told, said) {
            (Some(one), Some(other)) => one.holds_as(other),
            (one, other) => one.is_none() && other.is_none(),
        };
        let likeness = if through { page.likens(was) } else { Alike::No };
        if likeness == Alike::No {
            join(out, now.all);
            join(out, old.all);
            return;
        }
        let same = alike(told.and_then(|told| told.said.as_ref()), said.and_then(|said| said.said.as_ref()));
        if likeness == Alike::Around || !same || now.own != old.own {
            join(out, now.own);
            join(out, old.own);
        }
        if let (Some(one), Some(other)) = (told, said)
            && one.over != other.over
        {
            join(out, one.over_reach);
            join(out, other.over_reach);
        }
        if told.is_some_and(|told| !matches!(told.seen, Seen::Drawn(shown) if shown > 0.0)) {
            return;
        }
        let (mut at, mut then) = (at + 1, then + 1);
        for (child, other) in page.children.iter().zip(&was.children) {
            self.differs((child, at), (other, before, then), out);
            at += self.parts.get(at).map_or(1, |part| part.size);
            then += before.parts.get(then).map_or(1, |part| part.size);
        }
    }

    /// Where the page is another than it was `before`; none where that cannot be said, and all of it may be.
    pub fn changed(&self, before: &Stands) -> Option<Vec<IRect>> {
        if self.parts.len() != before.parts.len() {
            return None;
        }
        let mut boxes = Vec::new();
        let (mut now, mut was) = (self.says.iter().peekable(), before.says.iter().peekable());
        loop {
            // The one that comes first in the tree, or the same of both.
            let (one, other) = match (now.peek(), was.peek()) {
                (None, None) => return Some(boxes),
                (Some(a), Some(b)) if a.at == b.at => (now.next(), was.next()),
                (Some(a), Some(b)) if a.at > b.at => (None, was.next()),
                (Some(_), _) => (now.next(), None),
                (None, Some(_)) => (None, was.next()),
            };
            match (one, other) {
                (Some(one), Some(other)) if one.is_as(other) => {
                    if one.over != other.over {
                        join(&mut boxes, one.over_reach);
                        join(&mut boxes, other.over_reach);
                    }
                }
                _ => one.into_iter().chain(other).for_each(|told| join(&mut boxes, told.reach)),
            }
        }
    }
}

/// A number no other is: for what is drawn otherwise every time.
pub fn another() -> u64 {
    thread_local! {
        static SAID: Cell<u64> = const { Cell::new(0) };
    }
    SAID.set(SAID.get() + 1);
    SAID.get()
}

/// How far `draws` draws, as Skia says of the calls it is.
pub fn reach(draws: impl FnOnce(&Canvas)) -> SkRect {
    let mut recorder = PictureRecorder::new();
    draws(recorder.begin_recording(SkRect::new(-FAR, -FAR, FAR, FAR), true));
    recorder.finish_recording_as_picture(None).map_or(SkRect::new(-FAR, -FAR, FAR, FAR), |picture| picture.cull_rect())
}

/// The whole pixels something that reaches `r` is drawn on, drawn through `at`, and one past them where they are not its very own.
fn pixels(r: SkRect, at: &Matrix) -> IRect {
    let held = |r: SkRect| {
        let side = |v: f32| v.clamp(-FAR, FAR);
        SkRect::new(side(r.left), side(r.top), side(r.right), side(r.bottom)).round_out()
    };
    if r.is_empty() {
        return IRect::default();
    }
    if at.is_identity() {
        return held(r);
    }
    held(at.map_rect(r).0).with_outset((1, 1))
}

/// The whole pixels that hold `r`, and one past them.
pub fn whole_pixels(r: SkRect) -> IRect {
    if r.is_empty() { IRect::default() } else { pixels(r, &Matrix::default()).with_outset((1, 1)) }
}

/// Where the box `r` drawn through `at` stands on the page, and how much of it `clip` leaves, as a canvas says of its clip while it is
/// drawn: a pixel more on every side, for what is soft at its edge.
fn seen_within(r: SkRect, at: &Matrix, clip: IRect) -> (SkRect, SkRect) {
    let on = |r: SkRect| if at.is_identity() { r } else { at.map_rect(r).0 };
    let mut seen = match at.invert() {
        Some(back) if !clip.is_empty() => back.map_rect(SkRect::from(clip.with_outset((1, 1)))).0,
        _ => SkRect::default(),
    };
    if !seen.intersect(r) {
        return (on(r), SkRect::default());
    }
    (on(r), on(seen))
}

fn skia(r: Rect) -> SkRect {
    SkRect::from_xywh(r.x as f32, r.y as f32, r.width as f32, r.height as f32)
}

impl Placed {
    /// Whether everything on the page says what it is drawn from.
    pub fn is_told(&self) -> bool {
        let own = self.drawn.as_ref().is_none_or(|painter| !matches!(painter.says, Says::Nothing));
        own && self.through.as_ref().is_none_or(|through| through.says.is_some())
            && self.children.iter().all(Placed::is_told)
    }

    /// The page as it is drawn now, in a window of `size` pixels, over `tile` where the look is Material's; none where something on it
    /// does not say.
    pub fn stands_drawn(&self, size: (i32, i32), tile: Option<&Tile>) -> Option<Stands> {
        if !self.is_told() {
            return None;
        }
        let mut out = Stands { fades: tile.map_or(0.0, Tile::fades), ..Stands::default() };
        self.stand_drawn(&Matrix::default(), IRect::from_size(size), &mut out);
        for (hears, stands, seen) in std::mem::take(&mut out.hears) {
            hears(stands, seen);
        }
        Some(out)
    }

    /// Paints what touches `boxes` of a page that stands as `stands` says. Outside them it paints whatever that takes.
    pub fn paint_in(&mut self, canvas: &Canvas, tile: Option<&Tile>, (stands, boxes): (&Stands, &[IRect])) {
        self.paint_with(canvas, tile, Some(Partly { stands, boxes: Some(boxes), at: 0 }));
    }

    /// Paints all of it from what it said as `stands` was asked for.
    pub fn paint_as(&mut self, canvas: &Canvas, tile: Option<&Tile>, stands: &Stands) {
        self.paint_with(canvas, tile, Some(Partly { stands, boxes: None, at: 0 }));
    }

    fn count(&self) -> usize {
        1 + self.children.iter().map(Placed::count).sum::<usize>()
    }

    /// The same steps as [`Placed::paint_with`] takes, in their order: a layer is asked before what is inside it, which may be lit by it.
    fn stand_drawn(&self, at: &Matrix, clip: IRect, out: &mut Stands) -> IRect {
        let index = out.parts.len();
        out.parts.push(Part { size: 1, ..Part::default() });
        let mut told = Told {
            at: index,
            seen: self.seen(),
            through: None,
            layered: None,
            layer: None,
            said: None,
            over: None,
            reach: IRect::default(),
            over_reach: IRect::default(),
        };
        let mut says = self.fade.is_some();
        // Kept where it comes in the tree, before what is inside it.
        let place = out.says.len();
        if !matches!(told.seen, Seen::Drawn(shown) if shown > 0.0) {
            let size = self.count();
            out.parts.resize(index + size, Part { size: 1, ..Part::default() });
            out.parts[index].size = size;
            out.says.push(told);
            return IRect::default();
        }
        if let Some(asks) = self.through.as_ref().and_then(|through| through.says.as_ref()) {
            told.through = Some(asks());
            says = true;
        }
        let at = self.drawn_through(at, &mut told);
        says |= self.layered.is_some() || self.layer.is_some();
        let mut own = IRect::default();
        if self.ground.is_some() {
            // Material's, held, fades into what is round it; its veil is as large as its ground.
            own = match self.ground {
                Some(Ground::Veil(_)) if out.fades > 0.0 => clip,
                Some(Ground::Over(_)) => pixels(skia(self.bounds).with_outset((out.fades, out.fades)), &at),
                _ => pixels(skia(self.bounds), &at),
            };
        }
        if let Some(painter) = &self.drawn {
            if let Says::This(asks, _) = &painter.says {
                told.said = Some(asks());
                says = true;
            }
            own = joined(own, self.painter_reaches(painter, &at, told.said.as_ref()));
            if let Some(hears) = &painter.stands {
                let (stands, seen) = seen_within(skia(self.bounds), &at, clip);
                out.hears.push((Rc::clone(hears), stands, seen));
            }
        }
        own = common(own, clip);
        let mut inside = clip;
        if self.clip {
            let r = self.bounds;
            let held = Rect { x: r.x - self.clip_out, width: r.width + 2 * self.clip_out, ..r };
            inside = common(clip, pixels(skia(held), &at));
        }
        own = joined(own, common(pixels(self.words_reach(), &at), inside));
        if let Some(Over(chosen, _)) = &self.over {
            told.over = self.chosen_of(chosen);
            says = true;
        }
        let over = told.over;
        if says {
            out.says.push(told);
        }
        let (mut all, mut over_reach) = (own, IRect::default());
        // Where each child's hearers begin: the one that is over the others is painted after them, but for those that stay over it.
        let mut from = Vec::new();
        for (i, child) in self.children.iter().enumerate() {
            from.push(out.hears.len());
            let reach = child.stand_drawn(&at, inside, out);
            all = joined(all, reach);
            if over == Some(i) {
                over_reach = reach;
            }
        }
        if let (Some(at), Some(Over(_, stay))) = (over, &self.over) {
            let last = self.children.len().saturating_sub(*stay);
            from.push(out.hears.len());
            if at < last {
                out.hears[from[at]..from[last]].rotate_left(from[at + 1] - from[at]);
            }
        }
        let size = out.parts.len() - index;
        out.parts[index] = Part { own, all, size };
        if says {
            (out.says[place].reach, out.says[place].over_reach) = (all, over_reach);
        }
        all
    }

    /// What it is drawn through, with what the layers that are read as it is painted come to.
    fn drawn_through(&self, at: &Matrix, told: &mut Told) -> Matrix {
        let mut at = *at;
        let r = self.bounds;
        if let Some(Layered(layer)) = &self.layered {
            told.layered = layer(r);
            if let Some(own) = &told.layered {
                at = Matrix::concat(&at, own);
            }
        }
        if let Some(s) = self.scale {
            let about = (r.x as f32 + r.width as f32 / 2.0, r.y as f32 + r.height as f32 / 2.0);
            at.pre_scale((s, s), Some(about.into()));
        }
        if let Some(Layer(place)) = &self.layer {
            told.layer = place(r);
            if let Some(own) = &told.layer {
                at = Matrix::concat(&at, &own.to_m33());
            }
        }
        if let Some(by) = self.turned {
            let (x, y) = by.stays(r);
            at.pre_translate((x, y));
            at.pre_rotate(by.degrees, None);
            at.pre_scale((by.scale, by.scale), None);
            at.pre_translate((-x, -y));
        }
        at
    }

    fn painter_reaches(&self, painter: &Painter, at: &Matrix, said: Option<&Rc<dyn Said>>) -> IRect {
        if matches!(painter.says, Says::This(_, true)) {
            return pixels(skia(self.bounds), at);
        }
        let mut kept = self.reaches.borrow_mut();
        let as_kept = kept.as_ref().filter(|(was, _)| match (was, said) {
            (Some(was), Some(said)) => was.is_as(&**said),
            (was, said) => was.is_none() && said.is_none(),
        });
        let reaches = if let Some((_, reaches)) = as_kept {
            *reaches
        } else {
            let reaches = reach(|canvas| painter.draw_from(canvas, self.bounds, said.map(|said| &**said)));
            *kept = Some((said.cloned(), reaches));
            reaches
        };
        // Past its box, by Skia's word: a pixel more, for what a word of its is rounded by.
        pixels(reaches, at).with_outset((1, 1))
    }

    /// How far its words reach, with what is chosen of them and the caret.
    fn words_reach(&self) -> SkRect {
        let Some((paragraph, x, y)) = &self.paragraph else { return SkRect::default() };
        let asks = || reach(|canvas| paragraph.paint(canvas, (0.0, 0.0)));
        let ink = self.ink.as_ref().map_or_else(asks, |ink| *ink.get_or_init(asks));
        // Where it is drawn is a part of a pixel off, and hinting may take a letter over the next.
        let mut all = if ink.is_empty() { ink } else { ink.with_offset((*x, *y)).with_outset((2.0, 2.0)) };
        let chosen = self.chosen.iter().flat_map(|(boxes, _)| boxes.iter().copied());
        for [left, top, width, height] in chosen.chain(self.caret.map(|(place, _)| place)) {
            let one = SkRect::from_xywh(x + left, y + top, width, height).with_outset((1.0, 1.0));
            all = if all.is_empty() { one } else { SkRect::join2(all, one) };
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use skia_safe::{Color, surfaces};

    use super::*;
    use crate::layout::{Bias, Constraints, Modifier, Node, measure};

    const SIZE: (i32, i32) = (120, 80);

    /// A square of `colour`, `side` pixels.
    fn square(side: i32, painter: Painter) -> Node {
        Node::space().outside(vec![Modifier::Width(side), Modifier::Height(side), Modifier::Draw(painter)])
    }

    fn filled(colour: Color) -> Painter {
        Painter::still(Rc::new(move |canvas, r| {
            crate::grounds::ground(canvas, r, Ground::Paper(colour), None);
        }))
    }

    /// The same, which says what it is made from.
    fn made(colour: Color) -> Painter {
        Painter::made(colour, |canvas, r, colour| crate::grounds::ground(canvas, r, Ground::Paper(*colour), None))
    }

    /// Two of it are the same whatever they hold, as a clock is that both pages read.
    struct Alike(bool);

    impl PartialEq for Alike {
        fn eq(&self, _: &Self) -> bool {
            true
        }
    }

    /// `node` painted whole, `does` done, and then what of it changed painted over that: whether it is as
    /// all of it painted afresh.
    fn after(node: &Node, tile: Option<&Tile>, does: impl FnOnce()) -> (Option<Vec<IRect>>, bool) {
        let mut placed = measure(node, Constraints::fixed(SIZE.0, SIZE.1));
        let bytes =
            |surface: &mut skia_safe::Surface| surface.peek_pixels().expect("pixels").bytes().expect("bytes").to_vec();
        let mut window = surfaces::raster_n32_premul(SIZE).expect("a window");
        let paper = |canvas: &Canvas| crate::grounds::page(canvas, Color::WHITE, tile);
        let before = placed.stands_drawn(SIZE, tile).expect("all of it says");
        paper(window.canvas());
        placed.paint_as(window.canvas(), tile, &before);
        does();
        let now = placed.stands_drawn(SIZE, tile).expect("all of it says");
        let boxes = now.changed(&before);
        if let Some(boxes) = &boxes {
            let mut sheet = surfaces::raster_n32_premul(SIZE).expect("a sheet");
            sheet.canvas().clear(Color::MAGENTA);
            for one in boxes {
                let saved = sheet.canvas().save();
                sheet.canvas().clip_rect(SkRect::from(*one), None, false);
                paper(sheet.canvas());
                sheet.canvas().restore_to_count(saved);
            }
            placed.paint_in(sheet.canvas(), tile, (&now, boxes));
            let image = sheet.image_snapshot();
            for one in boxes {
                window.canvas().save();
                window.canvas().clip_rect(SkRect::from(*one), None, false);
                window.canvas().draw_image(&image, (0, 0), None);
                window.canvas().restore();
            }
        }
        let mut whole = surfaces::raster_n32_premul(SIZE).expect("a window");
        paper(whole.canvas());
        placed.paint_on(whole.canvas(), tile);
        (boxes, bytes(&mut window) == bytes(&mut whole))
    }

    /// How far words reach is kept with the words, for every page they are on. Most boxes have none, and there are thousands to a page:
    /// one that held a place for it all the same made each page a tenth dearer to lay out.
    #[test]
    fn only_words_keep_how_far_they_reach_and_a_page_laid_out_again_has_it_still() {
        let node = Node::column(0, Bias::START, vec![Node::text(words("Lantern")), square(9, made(Color::RED))]);
        let [one, again] = [(); 2].map(|()| measure(&node, Constraints::fixed(SIZE.0, SIZE.1)));
        let ink = |placed: &Placed| placed.children[0].ink.clone().expect("words");
        assert!(Rc::ptr_eq(&ink(&one), &ink(&again)));
        assert!(one.children[1].ink.is_none() && one.ink.is_none());
    }

    #[test]
    fn a_child_put_over_another_is_painted_again_and_the_one_that_was() {
        let over = Rc::new(Cell::new(Some(0)));
        let chosen = Rc::clone(&over);
        let node = Node::place(
            vec![(10, 10), (30, 10), (90, 50)],
            vec![square(30, filled(Color::RED)), square(30, filled(Color::BLUE)), square(20, filled(Color::GREEN))],
        )
        .with(Modifier::Over(Over(Rc::new(move |_| chosen.get()), 0)));
        let (boxes, same) = after(&node, None, || over.set(Some(1)));
        assert!(same);
        assert!(boxes.expect("in part").iter().all(|one| one.right < 80), "the third never moved");
    }

    /// Each of the two lies over a child of its own, so that neither one's place is painted for the other's sake; and the pointer finds
    /// the one that is over, which is told last of where it stands.
    #[test]
    fn one_child_over_another_and_then_a_second_over_a_third_are_both_painted_and_told_last() {
        let over = Rc::new(Cell::new(Some(0)));
        let chosen = Rc::clone(&over);
        let heard = Rc::new(std::cell::RefCell::new(Vec::new()));
        let one = |n: i32, colour: Color| {
            let heard = Rc::clone(&heard);
            square(30, filled(colour).stands(move |_, _| heard.borrow_mut().push(n)))
        };
        let node = Node::place(
            vec![(0, 0), (15, 15), (70, 0), (85, 15)],
            vec![one(0, Color::RED), one(1, Color::BLUE), one(2, Color::GREEN), one(3, Color::YELLOW)],
        )
        .with(Modifier::Over(Over(Rc::new(move |_| chosen.get()), 0)));
        let (boxes, same) = after(&node, None, || over.set(Some(2)));
        assert!(same && boxes.is_some());
        assert_eq!(*heard.borrow(), [1, 2, 3, 0, 0, 1, 3, 2]);
    }

    #[test]
    fn a_layer_that_moves_is_painted_where_it_was_and_where_it_is() {
        let by = Rc::new(Cell::new(0.0));
        let now = Rc::clone(&by);
        let layer = Layer(Rc::new(move |_| Some(M44::translate(now.get(), 0.0, 0.0))));
        let node =
            Node::place(vec![(5, 20)], vec![square(20, filled(Color::RED)).outside(vec![Modifier::Layer(layer)])]);
        let (boxes, same) = after(&node, None, || by.set(80.0));
        assert!(same);
        assert_eq!(boxes.expect("in part").len(), 2);
    }

    #[test]
    fn a_layer_turned_over_where_it_stands_is_painted_again() {
        let over = Rc::new(Cell::new(false));
        let now = Rc::clone(&over);
        let layer = Layer(Rc::new(move |r| {
            // Left for right, or its head for its foot: the same box is drawn on either way.
            let middle = |at: i32, side: i32| 2.0 * (at as f32 + side as f32 / 2.0);
            Some(if now.get() {
                M44::concat(&M44::translate(middle(r.x, r.width), 0.0, 0.0), &M44::scale(-1.0, 1.0, 1.0))
            } else {
                M44::concat(&M44::translate(0.0, middle(r.y, r.height), 0.0), &M44::scale(1.0, -1.0, 1.0))
            })
        }));
        let half =
            Node::place(vec![(0, 0), (20, 0)], vec![square(20, filled(Color::RED)), square(20, filled(Color::BLUE))]);
        let node = Node::place(
            vec![(30, 20)],
            vec![half.outside(vec![Modifier::Layer(layer), Modifier::Width(40), Modifier::Height(20)])],
        );
        let (boxes, same) = after(&node, None, || over.set(true));
        assert!(same && boxes.is_some_and(|boxes| !boxes.is_empty()));
    }

    /// The same of a layer that is read as the page is painted, as a card's lean is.
    #[test]
    fn a_layer_read_as_it_is_painted_and_turned_over_where_it_stands_is_painted_again() {
        let over = Rc::new(Cell::new(false));
        let now = Rc::clone(&over);
        let layer = Layered(Rc::new(move |r| {
            let middle = |at: i32, side: i32| 2.0 * (at as f32 + side as f32 / 2.0);
            Some(if now.get() {
                Matrix::concat(&Matrix::translate((middle(r.x, r.width), 0.0)), &Matrix::scale((-1.0, 1.0)))
            } else {
                Matrix::concat(&Matrix::translate((0.0, middle(r.y, r.height))), &Matrix::scale((1.0, -1.0)))
            })
        }));
        let half =
            Node::place(vec![(0, 0), (20, 0)], vec![square(20, filled(Color::RED)), square(20, filled(Color::BLUE))]);
        let turned = half.outside(vec![Modifier::Layered(layer), Modifier::Width(40), Modifier::Height(20)]);
        let (boxes, same) = after(&Node::place(vec![(30, 20)], vec![turned]), None, || over.set(true));
        assert!(same && boxes.is_some_and(|boxes| !boxes.is_empty()));
    }

    #[test]
    fn what_is_held_over_materials_ground_is_painted_as_far_as_it_fades() {
        let mut surface = surfaces::raster_n32_premul((60, 40)).expect("a surface");
        surface.canvas().clear(Color::from_rgb(20, 60, 90));
        let info = surface.image_info().with_alpha_type(skia_safe::AlphaType::Opaque);
        let pixels = skia_safe::Data::new_copy(surface.peek_pixels().expect("pixels").bytes().expect("bytes"));
        let image = skia_safe::images::raster_from_data(&info, pixels, info.min_row_bytes()).expect("a picture");
        let tile = Tile { image, pixel: 2, density: 1.0 };
        let shown = Rc::new(Cell::new(false));
        let now = Rc::clone(&shown);
        let fade = crate::layout::Fade(Rc::new(move || if now.get() { Seen::Drawn(1.0) } else { Seen::Unseen }));
        let menu = square(20, filled(Color::RED))
            .outside(vec![Modifier::Fade(fade), Modifier::Ground(Ground::Over(Color::WHITE))]);
        let page = Node::stack(
            (Bias::START, Bias::START),
            vec![square(120, filled(Color::GREEN)), Node::place(vec![(50, 30)], vec![menu])],
        );
        let (boxes, same) = after(&page, Some(&tile), || shown.set(true));
        assert!(boxes.is_some() && same);
    }

    #[test]
    fn a_page_with_something_nobody_looked_at_is_never_painted_in_part() {
        let quiet = Painter::unknown(Rc::new(|_, _| ()));
        let node = Node::place(vec![(0, 0), (40, 0)], vec![square(20, filled(Color::RED)), square(20, quiet)]);
        let placed = measure(&node, Constraints::fixed(SIZE.0, SIZE.1));
        assert!(!placed.is_told() && placed.stands_drawn(SIZE, None).is_none());
    }

    #[test]
    fn a_painter_draws_what_it_said_whatever_has_become_of_it_since() {
        let colour = Rc::new(Cell::new(Color::RED));
        let now = Rc::clone(&colour);
        let painter = Painter::tells(
            move || now.get(),
            |canvas, r, colour| crate::grounds::ground(canvas, r, Ground::Paper(*colour), None),
        );
        let mut placed = measure(&square(20, painter), Constraints::fixed(20, 20));
        let stands = placed.stands_drawn(SIZE, None).expect("it says");
        colour.set(Color::BLUE);
        let mut surface = surfaces::raster_n32_premul((20, 20)).expect("a surface");
        placed.paint_as(surface.canvas(), None, &stands);
        assert_eq!(surface.peek_pixels().expect("pixels").get_color((5, 5)), Color::RED);
        let boxes = placed.stands_drawn(SIZE, None).expect("it says").changed(&stands).expect("in part");
        assert_eq!(boxes.len(), 1);
    }

    fn words(text: &str) -> crate::text::Words {
        thread_local! {
            static FONTS: crate::fonts::Fonts = crate::fonts::Fonts::new().expect("the fonts");
        }
        crate::text::Words {
            fonts: FONTS.with(Clone::clone),
            role: crate::tokens::tokens().types.text.clone(),
            colour: Color::BLACK,
            density: 1.0,
            raster: crate::text::Raster::compose(),
            text: text.to_string(),
            align: skia_safe::textlayout::TextAlign::Left,
            max_lines: None,
            composing: None,
            caret: None,
            chosen: None,
            struck: false,
            spans: Vec::new(),
            first: 0,
            field: false,
            least: None,
        }
    }

    /// One thing of a page made another.
    type Change = fn(Node, bool) -> Node;

    /// Everything a box is drawn by, each of them alone another on the page that is laid out again.
    const CHANGES: [(&str, Change); 27] = [
        ("nothing", |node, _| node),
        ("where it stands", |node, now| {
            Node::place(vec![(if now { 30 } else { 5 }, 0)], vec![node]).with(Modifier::FillMaxSize)
        }),
        ("a ground", |node, now| {
            node.outside(vec![Modifier::Ground(Ground::Paper(if now { Color::RED } else { Color::GREEN }))])
        }),
        ("a painter that does not say", |node, now| {
            node.outside(vec![Modifier::Draw(filled(if now { Color::RED } else { Color::GREEN }))])
        }),
        ("what a painter is made from", |node, now| {
            let colour = if now { Color::RED } else { Color::GREEN };
            node.outside(vec![Modifier::Draw(made(colour))])
        }),
        ("what a painter says", |node, now| {
            let says = Painter::made_telling(
                Alike(now),
                |now| now.0,
                |canvas, r, _, now| {
                    let colour = if *now { Color::RED } else { Color::GREEN };
                    crate::grounds::ground(canvas, r, Ground::Paper(colour), None);
                },
            );
            node.outside(vec![Modifier::Draw(says)])
        }),
        ("a clip", |node, now| node.outside(if now { vec![Modifier::Clip] } else { vec![Modifier::WidthIn(0, 500)] })),
        ("how far it cuts", |node, now| node.outside(vec![Modifier::ScrollClip(if now { 6 } else { 0 })])),
        ("how strong it is", |node, now| node.outside(vec![Modifier::Alpha(if now { 0.4 } else { 0.9 })])),
        ("how large", |node, now| node.outside(vec![Modifier::Scale(if now { 1.2 } else { 0.9 })])),
        ("how it is turned", |node, now| {
            node.outside(vec![Modifier::Turned(crate::layout::Turned::by(if now { 30.0 } else { 0.0 }))])
        }),
        ("a layer", |node, now| {
            let layer = Layer(Rc::new(move |_| now.then(|| M44::translate(9.0, 4.0, 0.0))));
            node.outside(vec![Modifier::Layer(layer)])
        }),
        ("a layer read as it is drawn", |node, now| {
            let layer = Layered(Rc::new(move |_| now.then(|| Matrix::translate((9.0, 4.0)))));
            node.outside(vec![Modifier::Layered(layer)])
        }),
        ("a layer there or not", |node, now| {
            let layer = Layered(Rc::new(|_| Some(Matrix::translate((9.0, 4.0)))));
            node.outside(if now { vec![Modifier::Layered(layer)] } else { vec![Modifier::WidthIn(0, 500)] })
        }),
        ("how much is seen", |node, now| {
            let fade = crate::layout::Fade(Rc::new(move || Seen::Drawn(if now { 0.3 } else { 1.0 })));
            node.outside(vec![Modifier::Fade(fade)])
        }),
        ("whether it is there", |node, now| {
            let fade = crate::layout::Fade(Rc::new(move || if now { Seen::Gone } else { Seen::Drawn(1.0) }));
            node.outside(vec![Modifier::Fade(fade)])
        }),
        ("what is done with its picture", |node, now| {
            let by = if now { 12.0 } else { 0.0 };
            let through = crate::layout::Through::made_telling(
                by,
                |_| (),
                |canvas, r, picture, (by, ())| {
                    canvas.save();
                    canvas.clip_rect(SkRect::from_xywh(r.x as f32 + by, r.y as f32, 40.0, 40.0), None, false);
                    canvas.draw_picture(picture, None, None);
                    canvas.restore();
                },
            );
            node.outside(vec![Modifier::Through(through)])
        }),
        ("which is over", |node, now| {
            let two = vec![square(30, made(Color::RED)), square(30, made(Color::BLUE)), node];
            let over = Over(Rc::new(move |_| Some(usize::from(now))), 1);
            Node::place(vec![(40, 10), (55, 20), (0, 0)], two).with(Modifier::Over(over))
        }),
        ("one more in it", |node, now| {
            let mut all = vec![node];
            all.extend(now.then(|| square(15, made(Color::BLUE))));
            Node::row(4, Bias::START, all)
        }),
        ("words", |node, now| {
            Node::column(2, Bias::START, vec![node, Node::text(words(if now { "Lantern" } else { "Willow" }))])
        }),
        ("words of another colour", |node, now| {
            let own = crate::text::Words { colour: if now { Color::RED } else { Color::BLACK }, ..words("Lantern") };
            Node::column(2, Bias::START, vec![node, Node::text(own)])
        }),
        ("a caret of another colour", |node, now| {
            let own =
                crate::text::Words { caret: Some((3, if now { Color::RED } else { Color::BLUE })), ..words("Lantern") };
            Node::column(2, Bias::START, vec![node, Node::text(own)])
        }),
        ("what is chosen in another colour", |node, now| {
            let own = crate::text::Words {
                chosen: Some(((1, 4), if now { Color::RED } else { Color::GREEN })),
                ..words("Lantern")
            };
            Node::column(2, Bias::START, vec![node, Node::text(own)])
        }),
        ("a half turn", |node, now| {
            // Turned a little either way, so that it reaches as far.
            node.outside(vec![Modifier::Turned(crate::layout::Turned::by(if now { 190.0 } else { 10.0 }))])
        }),
        ("how many stay over it", |node, now| {
            let made = [Color::RED, Color::BLUE, Color::GREEN].map(|colour| square(30, made(colour)));
            let over = Over(Rc::new(|_| Some(0)), usize::from(now));
            let all = Node::place(vec![(0, 0), (10, 5), (20, 10)], made.into()).with(Modifier::Over(over));
            Node::stack((Bias::START, Bias::START), vec![node, all])
        }),
        ("where it stands under what cuts it", |node, now| {
            // Bands of its own, longer than the box that shows it, either way.
            let bands = Painter::made((), |canvas, r, ()| {
                for i in 0..r.height / 6 {
                    let band = Rect { y: r.y + i * 6, height: 3, ..r };
                    crate::grounds::ground(canvas, band, Ground::Paper(Color::BLUE), None);
                }
            });
            let long = Node::space().outside(vec![
                Modifier::VerticalScrolled(0, if now { 31 } else { 28 }),
                Modifier::Width(20),
                Modifier::Height(300),
                Modifier::Draw(bands),
            ]);
            let shown = Node::stack((Bias::START, Bias::START), vec![long]);
            Node::row(4, Bias::START, vec![node, shown.outside(vec![Modifier::Width(20), Modifier::Height(40)])])
        }),
        ("a caret and what is chosen", |node, now| {
            let mut own = words("Lantern");
            own.caret = Some((if now { 7 } else { 1 }, Color::RED));
            own.chosen = now.then_some(((1, 4), Color::BLUE));
            Node::column(2, Bias::START, vec![node, Node::text(own)])
        }),
    ];

    /// Each of them alone, painted from the page before it and over that, is the page painted afresh; and what is the same is not
    /// painted at all.
    #[test]
    fn a_page_laid_out_again_with_one_thing_another_is_painted_as_it_is() {
        for (what, change) in CHANGES {
            let page = |now: bool| {
                let own = Node::stack(
                    (Bias::START, Bias::START),
                    vec![square(24, made(Color::YELLOW)), square(9, made(Color::MAGENTA))],
                );
                let node = Node::place(vec![(20, 20)], vec![change(own, now)]).with(Modifier::FillMaxSize);
                measure(&node, Constraints::fixed(SIZE.0, SIZE.1))
            };
            for (from, to) in [(false, true), (true, false), (true, true)] {
                let (mut was, mut now) = (page(from), page(to));
                let bytes =
                    |s: &mut skia_safe::Surface| s.peek_pixels().expect("pixels").bytes().expect("bytes").to_vec();
                let paper = |canvas: &Canvas| crate::grounds::page(canvas, Color::WHITE, None);
                let mut window = surfaces::raster_n32_premul(SIZE).expect("a window");
                let before = was.stands_drawn(SIZE, None).expect("all of it says");
                paper(window.canvas());
                was.paint_as(window.canvas(), None, &before);
                let stands = now.stands_drawn(SIZE, None).expect("all of it says");
                let boxes = stands.changed_from(&now, (&was, &before));
                let mut sheet = surfaces::raster_n32_premul(SIZE).expect("a sheet");
                sheet.canvas().clear(Color::CYAN);
                for one in &boxes {
                    let saved = sheet.canvas().save();
                    sheet.canvas().clip_rect(SkRect::from(*one), None, false);
                    paper(sheet.canvas());
                    sheet.canvas().restore_to_count(saved);
                }
                now.paint_in(sheet.canvas(), None, (&stands, &boxes));
                let image = sheet.image_snapshot();
                for one in &boxes {
                    let saved = window.canvas().save();
                    window.canvas().clip_rect(SkRect::from(*one), None, false);
                    window.canvas().draw_image(&image, (0, 0), None);
                    window.canvas().restore_to_count(saved);
                }
                let mut whole = surfaces::raster_n32_premul(SIZE).expect("a window");
                paper(whole.canvas());
                now.paint_on(whole.canvas(), None);
                let same = bytes(&mut window) == bytes(&mut whole);
                assert!(same, "{what}, from {from} to {to}: {boxes:?}");
                if from == to && what != "a painter that does not say" {
                    assert!(boxes.is_empty(), "{what} is the same: {boxes:?}");
                } else if from != to && what != "nothing" {
                    assert!(!boxes.is_empty(), "{what}");
                }
            }
        }
    }

    #[test]
    fn boxes_that_touch_are_one_and_many_are_one() {
        let mut boxes = Vec::new();
        for x in [0, 40, 80] {
            join(&mut boxes, IRect::from_xywh(x, 0, 10, 10));
        }
        assert_eq!(boxes.len(), 3);
        join(&mut boxes, IRect::from_xywh(5, 5, 40, 4));
        assert_eq!(boxes.len(), 2);
        assert!(boxes.contains(&IRect::from_ltrb(0, 0, 50, 10)));
        join(&mut boxes, IRect::default());
        assert_eq!(boxes.len(), 2);
        (0..20).for_each(|i| join(&mut boxes, IRect::from_xywh(i * 20, 100 + i * 20, 5, 5)));
        assert!(boxes.len() <= MOST && boxes.iter().any(|one| one.bottom >= 480));
    }
}
