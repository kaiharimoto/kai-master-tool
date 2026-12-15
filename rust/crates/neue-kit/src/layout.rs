//! Layout as Compose lays out (`docs/rust/R3.md`, "The kit"): constraints in whole pixels, a modifier chain applied from
//! the outside in, Row and Column measuring their children as `RowColumnMeasurePolicy` does, Box aligning as `Alignment`
//! rounds, and text laid out at its intrinsic width rounded up and held to its constraints, as `BasicText` is. The
//! kit's pages are trees of [`Node`]s built for each frame; [`measure`] places them, and the placed tree is what is
//! painted, hit and read by a screen reader.

use skia_safe::Canvas;
use skia_safe::textlayout::{Paragraph, TextAlign};

/// Compose's unbounded length.
pub const INFINITY: i32 = i32::MAX;

/// What a node may be: a width and a height each between a least and a most, in pixels. [`INFINITY`] is unbounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Constraints {
    /// The least width.
    pub min_width: i32,
    /// The most width.
    pub max_width: i32,
    /// The least height.
    pub min_height: i32,
    /// The most height.
    pub max_height: i32,
}

impl Constraints {
    /// Exactly this size.
    pub fn fixed(width: i32, height: i32) -> Self {
        Constraints { min_width: width, max_width: width, min_height: height, max_height: height }
    }

    /// Anything from nothing up to these.
    pub fn up_to(width: i32, height: i32) -> Self {
        Constraints { min_width: 0, max_width: width, min_height: 0, max_height: height }
    }

    /// A width held within these, as `Constraints.constrainWidth`.
    pub fn constrain_width(&self, width: i32) -> i32 {
        width.clamp(self.min_width, self.max_width.max(self.min_width))
    }

    /// A height held within these, as `Constraints.constrainHeight`.
    pub fn constrain_height(&self, height: i32) -> i32 {
        height.clamp(self.min_height, self.max_height.max(self.min_height))
    }

    /// `other` held within these, as `Constraints.constrain(other)`.
    #[must_use]
    pub fn constrain(&self, other: Constraints) -> Constraints {
        let w = |v: i32| v.clamp(self.min_width, self.max_width.max(self.min_width));
        let h = |v: i32| v.clamp(self.min_height, self.max_height.max(self.min_height));
        Constraints {
            min_width: w(other.min_width),
            max_width: w(other.max_width),
            min_height: h(other.min_height),
            max_height: h(other.max_height),
        }
    }

    /// Smaller by `horizontal` and `vertical` pixels, never below nothing, as `Constraints.offset`.
    #[must_use]
    pub fn shrunk(&self, horizontal: i32, vertical: i32) -> Constraints {
        let less = |v: i32, by: i32| if v == INFINITY { INFINITY } else { (v - by).max(0) };
        Constraints {
            min_width: (self.min_width - horizontal).max(0),
            max_width: less(self.max_width, horizontal),
            min_height: (self.min_height - vertical).max(0),
            max_height: less(self.max_height, vertical),
        }
    }

    /// With no least width or height, as a Box gives its children.
    #[must_use]
    pub fn loose(&self) -> Constraints {
        Constraints { min_width: 0, min_height: 0, ..*self }
    }
}

/// A rectangle in whole pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    /// Its left edge.
    pub x: i32,
    /// Its top edge.
    pub y: i32,
    /// Its width.
    pub width: i32,
    /// Its height.
    pub height: i32,
}

impl Rect {
    /// Whether the point is inside.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x as f32
            && y >= self.y as f32
            && x < (self.x + self.width) as f32
            && y < (self.y + self.height) as f32
    }
}

/// Where a child stands across a Row (top, centre, bottom) or a Column (start, centre, end), or within a Box: a bias
/// from -1 to 1, as Compose's `BiasAlignment`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bias(pub f32);

impl Bias {
    /// At the start.
    pub const START: Bias = Bias(-1.0);
    /// In the middle.
    pub const CENTER: Bias = Bias(0.0);
    /// At the end.
    pub const END: Bias = Bias(1.0);

    /// Where something `size` long stands in `space`, as `BiasAlignment` rounds it.
    pub fn place(self, size: i32, space: i32) -> i32 {
        let center = (space - size) as f32 / 2.0;
        kotlin_round(center * (1.0 + self.0))
    }
}

/// `Float.roundToInt()`: half rounds up, towards positive infinity.
pub fn kotlin_round(value: f32) -> i32 {
    (value + 0.5).floor() as i32
}

/// One step of a modifier chain, from the outside in.
#[derive(Debug, Clone, PartialEq)]
pub enum Modifier {
    /// `padding(start, top, end, bottom)`, in pixels.
    Padding(i32, i32, i32, i32),
    /// `width(…)`: exactly this wide, within what comes in.
    Width(i32),
    /// `height(…)`: exactly this high, within what comes in.
    Height(i32),
    /// `widthIn(min, max)`; [`INFINITY`] for no most.
    WidthIn(i32, i32),
    /// `heightIn(min, max)`; [`INFINITY`] for no most.
    HeightIn(i32, i32),
    /// `fillMaxWidth()`.
    FillMaxWidth,
    /// `fillMaxSize()`.
    FillMaxSize,
}

/// What a node is.
pub enum Kind {
    /// Children side by side, `space` pixels apart, each placed across by `across`.
    Row {
        /// `Arrangement.spacedBy`, or 0 for `Arrangement.Start`.
        space: i32,
        /// `verticalAlignment`.
        across: Bias,
    },
    /// Children one under another, `space` pixels apart, each placed across by `across`.
    Column {
        /// `Arrangement.spacedBy`, or 0 for `Arrangement.Top`.
        space: i32,
        /// `horizontalAlignment`.
        across: Bias,
    },
    /// Children over one another, each placed by `(x, y)`.
    Stack {
        /// `contentAlignment`.
        align: (Bias, Bias),
    },
    /// Words: a paragraph built for each width it is laid out in.
    Text(Box<dyn Fn() -> Paragraph>, TextAlign),
    /// Nothing but its modifiers' size.
    Space,
}

/// A node of a page: what it is, its modifiers from the outside in, its weight in a Row or Column, its children, and a
/// name a test and a screen reader can find it by.
pub struct Node {
    /// What it is.
    pub kind: Kind,
    /// Its modifiers, from the outside in.
    pub modifiers: Vec<Modifier>,
    /// Its share of what a Row or Column has left, as `Modifier.weight`.
    pub weight: Option<f32>,
    /// Its children.
    pub children: Vec<Node>,
    /// Its name, if it has one.
    pub name: Option<String>,
}

impl Node {
    fn of(kind: Kind) -> Self {
        Node { kind, modifiers: Vec::new(), weight: None, children: Vec::new(), name: None }
    }

    /// A Row.
    pub fn row(space: i32, across: Bias, children: Vec<Node>) -> Self {
        Node { children, ..Node::of(Kind::Row { space, across }) }
    }

    /// A Column.
    pub fn column(space: i32, across: Bias, children: Vec<Node>) -> Self {
        Node { children, ..Node::of(Kind::Column { space, across }) }
    }

    /// A Box.
    pub fn stack(align: (Bias, Bias), children: Vec<Node>) -> Self {
        Node { children, ..Node::of(Kind::Stack { align }) }
    }

    /// Words.
    pub fn text(paragraph: impl Fn() -> Paragraph + 'static, align: TextAlign) -> Self {
        Node::of(Kind::Text(Box::new(paragraph), align))
    }

    /// Room and nothing else.
    pub fn space() -> Self {
        Node::of(Kind::Space)
    }

    /// With a modifier added inside the ones it has.
    #[must_use]
    pub fn with(mut self, modifier: Modifier) -> Self {
        self.modifiers.push(modifier);
        self
    }

    /// With a weight.
    #[must_use]
    pub fn weighted(mut self, weight: f32) -> Self {
        self.weight = Some(weight);
        self
    }

    /// With a name.
    #[must_use]
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

/// A node laid out: where it stands, in pixels of the page, its words, its children.
pub struct Placed {
    /// Its bounds, modifiers and all.
    pub bounds: Rect,
    /// Its name.
    pub name: Option<String>,
    /// Its words, laid out, with where they are drawn from.
    pub paragraph: Option<(Paragraph, f32, f32)>,
    /// Its children, laid out.
    pub children: Vec<Placed>,
}

impl Placed {
    /// Every named node's bounds, in the order the tree holds them.
    pub fn named(&self, out: &mut Vec<(String, Rect)>) {
        if let Some(name) = &self.name {
            out.push((name.clone(), self.bounds));
        }
        for child in &self.children {
            child.named(out);
        }
    }

    /// Draws every node's words.
    pub fn paint(&mut self, canvas: &Canvas) {
        if let Some((paragraph, x, y)) = &mut self.paragraph {
            paragraph.paint(canvas, (*x, *y));
        }
        for child in &mut self.children {
            child.paint(canvas);
        }
    }

    fn moved(&mut self, dx: i32, dy: i32) {
        self.bounds.x += dx;
        self.bounds.y += dy;
        if let Some((_, x, y)) = &mut self.paragraph {
            *x += dx as f32;
            *y += dy as f32;
        }
        for child in &mut self.children {
            child.moved(dx, dy);
        }
    }
}

/// Lays `node` out within `constraints`, at the page's top left.
pub fn measure(node: &Node, constraints: Constraints) -> Placed {
    chain(node, &node.modifiers, constraints)
}

/// The modifiers from `modifiers[0]` in, then the node itself.
fn chain(node: &Node, modifiers: &[Modifier], constraints: Constraints) -> Placed {
    let Some((first, rest)) = modifiers.split_first() else {
        return content(node, constraints);
    };
    match *first {
        Modifier::Padding(start, top, end, bottom) => {
            let mut inner = chain(node, rest, constraints.shrunk(start + end, top + bottom));
            let width = constraints.constrain_width(inner.bounds.width + start + end);
            let height = constraints.constrain_height(inner.bounds.height + top + bottom);
            inner.moved(start, top);
            wrap(node, inner, width, height)
        }
        Modifier::Width(width) => sized(node, rest, constraints, Some((width, width)), None),
        Modifier::Height(height) => sized(node, rest, constraints, None, Some((height, height))),
        Modifier::WidthIn(min, max) => sized(node, rest, constraints, Some((min, max)), None),
        Modifier::HeightIn(min, max) => sized(node, rest, constraints, None, Some((min, max))),
        Modifier::FillMaxWidth => {
            let mut c = constraints;
            if c.max_width != INFINITY {
                c.min_width = c.max_width;
            }
            let inner = chain(node, rest, c);
            let (w, h) = (inner.bounds.width, inner.bounds.height);
            wrap(node, inner, w, h)
        }
        Modifier::FillMaxSize => {
            let mut c = constraints;
            if c.max_width != INFINITY {
                c.min_width = c.max_width;
            }
            if c.max_height != INFINITY {
                c.min_height = c.max_height;
            }
            let inner = chain(node, rest, c);
            let (w, h) = (inner.bounds.width, inner.bounds.height);
            wrap(node, inner, w, h)
        }
    }
}

/// `SizeNode` with `enforceIncoming`: the size asked for, held within what comes in.
fn sized(
    node: &Node,
    rest: &[Modifier],
    constraints: Constraints,
    width: Option<(i32, i32)>,
    height: Option<(i32, i32)>,
) -> Placed {
    let (min_width, max_width) = width.map_or((0, INFINITY), |(min, max)| (min.min(max).max(0), max.max(0)));
    let (min_height, max_height) = height.map_or((0, INFINITY), |(min, max)| (min.min(max).max(0), max.max(0)));
    let target = Constraints { min_width, max_width, min_height, max_height };
    let mut wrapped = constraints.constrain(target);
    // A side the modifier does not size is left as it came in.
    if width.is_none() {
        wrapped.min_width = constraints.min_width;
        wrapped.max_width = constraints.max_width;
    }
    if height.is_none() {
        wrapped.min_height = constraints.min_height;
        wrapped.max_height = constraints.max_height;
    }
    let inner = chain(node, rest, wrapped);
    let (w, h) = (inner.bounds.width, inner.bounds.height);
    wrap(node, inner, w, h)
}

/// The modifier's own box round what is inside it. Only the outermost keeps the node's name; the inner boxes are the
/// same node.
fn wrap(_node: &Node, inner: Placed, width: i32, height: i32) -> Placed {
    let mut outer = inner;
    outer.bounds = Rect { x: 0, y: 0, width, height };
    outer
}

/// The node itself, inside its modifiers.
fn content(node: &Node, constraints: Constraints) -> Placed {
    let mut placed = match &node.kind {
        Kind::Space => Placed {
            bounds: Rect { x: 0, y: 0, width: constraints.min_width, height: constraints.min_height },
            name: None,
            paragraph: None,
            children: Vec::new(),
        },
        Kind::Text(build, align) => text(build, *align, constraints),
        Kind::Stack { align } => stack(&node.children, *align, constraints),
        Kind::Row { space, across } => line(&node.children, *space, *across, constraints, true),
        Kind::Column { space, across } => line(&node.children, *space, *across, constraints, false),
    };
    placed.name.clone_from(&node.name);
    placed
}

/// `BasicText`: laid out at the words' intrinsic width rounded up and held within the constraints, or at the fixed
/// width they give; its size the paragraph's, rounded up and held within them.
fn text(build: &dyn Fn() -> Paragraph, align: TextAlign, constraints: Constraints) -> Placed {
    let mut paragraph = build();
    paragraph.layout(f32::INFINITY);
    let width = if constraints.min_width == constraints.max_width {
        constraints.max_width
    } else {
        (paragraph.max_intrinsic_width().ceil() as i32).clamp(constraints.min_width, constraints.max_width.max(0))
    };
    let _ = align;
    paragraph.layout(width as f32);
    let size_w = constraints.constrain_width(paragraph.max_width().ceil() as i32);
    let size_h = constraints.constrain_height(paragraph.height().ceil() as i32);
    Placed {
        bounds: Rect { x: 0, y: 0, width: size_w, height: size_h },
        name: None,
        paragraph: Some((paragraph, 0.0, 0.0)),
        children: Vec::new(),
    }
}

/// `Box`: each child measured with no least size, the box as big as its biggest child within the constraints, and
/// each child placed by `align`.
fn stack(children: &[Node], align: (Bias, Bias), constraints: Constraints) -> Placed {
    let mut placed: Vec<Placed> = children.iter().map(|child| measure(child, constraints.loose())).collect();
    let width = constraints.constrain_width(placed.iter().map(|p| p.bounds.width).max().unwrap_or(0));
    let height = constraints.constrain_height(placed.iter().map(|p| p.bounds.height).max().unwrap_or(0));
    for child in &mut placed {
        let dx = align.0.place(child.bounds.width, width);
        let dy = align.1.place(child.bounds.height, height);
        child.moved(dx, dy);
    }
    Placed { bounds: Rect { x: 0, y: 0, width, height }, name: None, paragraph: None, children: placed }
}

/// `RowColumnMeasurePolicy` with `spacedBy` (or `Start`/`Top` at 0) and start alignment along the main axis: the
/// children without a weight measured first with what is left, then the weighted ones sharing the rest.
fn line(children: &[Node], space: i32, across: Bias, constraints: Constraints, row: bool) -> Placed {
    let (main_min, main_max, cross_max) = if row {
        (constraints.min_width, constraints.max_width, constraints.max_height)
    } else {
        (constraints.min_height, constraints.max_height, constraints.max_width)
    };
    let child_constraints = |main: i32, main_least: i32| {
        if row {
            Constraints { min_width: main_least, max_width: main, min_height: 0, max_height: cross_max }
        } else {
            Constraints { min_width: 0, max_width: cross_max, min_height: main_least, max_height: main }
        }
    };
    let main_of = |p: &Placed| if row { p.bounds.width } else { p.bounds.height };
    let cross_of = |p: &Placed| if row { p.bounds.height } else { p.bounds.width };

    let mut placed: Vec<Option<Placed>> = (0..children.len()).map(|_| None).collect();
    let mut fixed = 0i32;
    let mut weights = 0.0f32;
    let gaps = space * (children.len() as i32 - 1).max(0);
    for (i, child) in children.iter().enumerate() {
        if let Some(w) = child.weight {
            weights += w;
            continue;
        }
        let left = if main_max == INFINITY { INFINITY } else { (main_max - fixed - gaps).max(0) };
        let p = measure(child, child_constraints(left, 0));
        fixed += main_of(&p);
        placed[i] = Some(p);
    }
    if weights > 0.0 {
        let room = if main_max == INFINITY { 0 } else { (main_max - fixed - gaps).max(0) };
        let unit = room as f32 / weights;
        let mut remainder =
            room - children.iter().filter_map(|c| c.weight).map(|w| kotlin_round(w * unit)).sum::<i32>();
        for (i, child) in children.iter().enumerate() {
            let Some(w) = child.weight else { continue };
            let mut share = kotlin_round(w * unit);
            // What rounding left over goes one pixel at a time to the first weighted children.
            if remainder != 0 {
                let step = remainder.signum();
                share += step;
                remainder -= step;
            }
            let share = share.max(0);
            let p = measure(child, child_constraints(share, share));
            fixed += main_of(&p);
            placed[i] = Some(p);
        }
    }
    let mut placed: Vec<Placed> = placed.into_iter().map(|p| p.expect("every child measured")).collect();
    let content = fixed + gaps;
    let main = content.max(main_min);
    let cross_content = placed.iter().map(cross_of).max().unwrap_or(0);
    let (width, height) = if row {
        (constraints.constrain_width(main), constraints.constrain_height(cross_content))
    } else {
        (constraints.constrain_width(cross_content), constraints.constrain_height(main))
    };
    let cross = if row { height } else { width };
    let mut at = 0;
    for child in &mut placed {
        let across_at = across.place(cross_of(child), cross);
        if row {
            child.moved(at, across_at);
        } else {
            child.moved(across_at, at);
        }
        at += main_of(child) + space;
    }
    Placed { bounds: Rect { x: 0, y: 0, width, height }, name: None, paragraph: None, children: placed }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(width: i32, height: i32) -> Node {
        Node::space().with(Modifier::Width(width)).with(Modifier::Height(height))
    }

    #[test]
    fn a_row_spaces_its_children_and_centres_them_across() {
        let row = Node::row(8, Bias::CENTER, vec![boxed(10, 20), boxed(30, 7)]);
        let placed = measure(&row, Constraints::up_to(500, 500));
        assert_eq!((placed.bounds.width, placed.bounds.height), (48, 20));
        let (a, b) = (placed.children[0].bounds, placed.children[1].bounds);
        assert_eq!((a.x, a.y), (0, 0));
        // (20 - 7) / 2 = 6.5, which Kotlin rounds up.
        assert_eq!((b.x, b.y), (18, 7));
    }

    #[test]
    fn padding_and_a_least_height_wrap_their_content() {
        // From the outside in: at least 24 high, 8 either side, then a box 10 square, which the least height stretches.
        let node = Node {
            modifiers: vec![
                Modifier::HeightIn(24, INFINITY),
                Modifier::Padding(8, 0, 8, 0),
                Modifier::Width(10),
                Modifier::Height(10),
            ],
            ..Node::space()
        };
        let placed = measure(&node, Constraints::up_to(500, 500));
        assert_eq!((placed.bounds.width, placed.bounds.height), (26, 24));
    }

    #[test]
    fn a_box_centres_with_kotlin_s_rounding() {
        let stack = Node::stack((Bias::CENTER, Bias::CENTER), vec![boxed(5, 5)])
            .with(Modifier::Width(10))
            .with(Modifier::Height(10));
        let placed = measure(&stack, Constraints::up_to(100, 100));
        let child = placed.children[0].bounds;
        // (10 - 5) / 2 = 2.5 rounds up to 3.
        assert_eq!((child.x, child.y), (3, 3));
    }

    #[test]
    fn weights_share_what_is_left() {
        let row =
            Node::row(0, Bias::START, vec![boxed(10, 1), Node::space().weighted(1.0), Node::space().weighted(2.0)]);
        let placed = measure(&row.with(Modifier::Width(100)), Constraints::up_to(100, 10));
        let widths: Vec<i32> = placed.children.iter().map(|c| c.bounds.width).collect();
        assert_eq!(widths, [10, 30, 60]);
    }
}
