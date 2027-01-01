//! Layout as Compose lays out (`docs/rust/R3.md`, "The kit"): constraints in whole pixels, a modifier chain applied from
//! the outside in, Row and Column measuring their children as `RowColumnMeasurePolicy` does, Box aligning as `Alignment`
//! rounds, and text laid out at its intrinsic width rounded up and held to its constraints, as `BasicText` is. The
//! kit's pages are trees of [`Node`]s built for each frame; [`measure`] places them, and the placed tree is what is
//! painted, hit and read by a screen reader ([`Placed::readings`], what Compose's semantics tree says of it).

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use skia_safe::textlayout::Paragraph;
use skia_safe::{Canvas, ClipOp, Color, Picture, PictureRecorder};

use crate::choosing::Choosing;
use crate::grounds::{Ground, Tile};
use crate::part::Partly;
use crate::press::Press;
use crate::reader::Is;
use crate::set::{Ink, Key, Set};
use crate::text::Words;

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
        Constraints {
            min_width: self.constrain_width(other.min_width),
            max_width: self.constrain_width(other.max_width),
            min_height: self.constrain_height(other.min_height),
            max_height: self.constrain_height(other.max_height),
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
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
    /// The part of it inside `other`, or the empty rectangle at the origin when none is, as Compose clips a node's
    /// bounds to what holds it.
    #[must_use]
    pub fn within(&self, other: Rect) -> Rect {
        let left = self.x.max(other.x);
        let top = self.y.max(other.y);
        let right = (self.x + self.width).min(other.x + other.width);
        let bottom = (self.y + self.height).min(other.y + other.height);
        if right <= left || bottom <= top {
            Rect::default()
        } else {
            Rect { x: left, y: top, width: right - left, height: bottom - top }
        }
    }

    /// Whether the point is inside.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x as f32
            && y >= self.y as f32
            && x < (self.x + self.width) as f32
            && y < (self.y + self.height) as f32
    }
}

/// Where a child stands across a Row or a Column, or within a Box: a bias from -1 to 1, as Compose's `BiasAlignment`.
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

/// What a box draws of its own: a function of the canvas and the box's bounds in pixels of the page. It draws content,
/// such as a card's face, never chrome; Neue UI's law names the files that may make one.
#[derive(Clone)]
pub struct Painter {
    draws: Rc<DrawsFrom>,
    pub(crate) says: Says,
    /// What it was made from and what draws it, where that is known ([`Painter::made`]).
    made: Option<Rc<dyn Said>>,
    /// Told where it stands ([`Painter::stands`]).
    pub(crate) stands: Option<Rc<Hears>>,
}

/// Hears where a painter's box stands on the page, and how much of it can be seen there.
pub(crate) type Hears = dyn Fn(skia_safe::Rect, skia_safe::Rect);

/// The function a [`Painter`] calls.
pub type Draws = dyn Fn(&Canvas, Rect);

/// What a painter was drawn from, kept to be held to what it would be drawn from now, and handed to it as it draws: what was
/// compared is what is drawn, whatever has happened to a clock or a light meanwhile.
pub(crate) trait Said {
    fn is_as(&self, other: &dyn Said) -> bool;
    fn any(&self) -> &dyn Any;
}

impl<T: PartialEq + 'static> Said for T {
    fn is_as(&self, other: &dyn Said) -> bool {
        other.any().downcast_ref::<T>().is_some_and(|other| self == other)
    }

    fn any(&self) -> &dyn Any {
        self
    }
}

/// How far a painter reached, and what it said then.
pub(crate) type Reached = (Option<Rc<dyn Said>>, skia_safe::Rect);

/// Asks for it.
pub(crate) type Asks = Rc<dyn Fn() -> Rc<dyn Said>>;

/// What a [`Painter`] says of itself, by which a page painted again is painted only where it changed (`part.rs`).
#[derive(Clone)]
pub(crate) enum Says {
    /// Nothing: a page with it is painted whole.
    Nothing,
    /// It draws from what it was made with, and from nothing that changes while its page stands as it was laid out.
    Still,
    /// All it would be drawn from now that may have changed since; and whether it stays in its box.
    This(Asks, bool),
}

impl Painter {
    /// One nobody has looked at: whatever it draws from, its page is always painted whole, which is right and slow.
    pub fn unknown(draws: Rc<Draws>) -> Self {
        Painter {
            draws: Rc::new(move |canvas, bounds, _| draws(canvas, bounds)),
            says: Says::Nothing,
            made: None,
            stands: None,
        }
    }

    /// One that draws from what `draws` was made with alone. One that looks anything up as it draws, in a cell, a cache or a clock,
    /// [`tells`](Self::tells), or it is seen as it was. The law (`tests/law.rs`) names the files that may make one.
    pub fn still(draws: Rc<Draws>) -> Self {
        Painter {
            draws: Rc::new(move |canvas, bounds, _| draws(canvas, bounds)),
            says: Says::Still,
            made: None,
            stands: None,
        }
    }

    /// One that draws from `value` alone, which it is handed: the painter of a page laid out again that was made from the same is the
    /// same painter. `draws` is a function and no closure, so it has nothing else to draw from that could be left out.
    pub fn made<T: PartialEq + 'static>(value: T, draws: fn(&Canvas, Rect, &T)) -> Self {
        let value = Rc::new(value);
        let own = Rc::clone(&value);
        Painter {
            made: Some(Rc::new(Made { value, by: [draws as *const (); 2] })),
            ..Self::still(Rc::new(move |canvas: &Canvas, bounds: Rect| draws(canvas, bounds, &own)))
        }
    }

    /// The same of one that draws from what `says` answers too ([`Painter::tells`]).
    pub fn made_telling<T: PartialEq + 'static, S: PartialEq + 'static>(
        value: T,
        says: fn(&T) -> S,
        draws: fn(&Canvas, Rect, &T, &S),
    ) -> Self {
        let value = Rc::new(value);
        let (asked, own) = (Rc::clone(&value), Rc::clone(&value));
        Painter {
            made: Some(Rc::new(Made { value, by: [says as *const (), draws as *const ()] })),
            ..Self::tells(move || says(&asked), move |canvas, bounds, said| draws(canvas, bounds, &own, said))
        }
    }

    /// One that draws from something that may be another with nothing laid out: what `says` answers, which `draws` is given.
    pub fn tells<T: PartialEq + 'static>(
        says: impl Fn() -> T + 'static,
        draws: impl Fn(&Canvas, Rect, &T) + 'static,
    ) -> Self {
        let says = Rc::new(says);
        let asks = Rc::clone(&says);
        let draws = move |canvas: &Canvas, bounds: Rect, said: Option<&dyn Said>| match said
            .and_then(|said| said.any().downcast_ref::<T>())
        {
            Some(said) => draws(canvas, bounds, said),
            None => draws(canvas, bounds, &says()),
        };
        let says = Says::This(Rc::new(move || Rc::new(asks())), false);
        Painter { draws: Rc::new(draws), says, made: None, stands: None }
    }

    /// The same, where it never draws past its box.
    #[must_use]
    pub fn within(mut self) -> Self {
        if let Says::This(_, within) = &mut self.says {
            *within = true;
        }
        self
    }

    /// The same, told where its box stands and how much of it can be seen, in the page's pixels, whenever a page is asked how it stands:
    /// in the order things are painted.
    #[must_use]
    pub fn stands(mut self, hears: impl Fn(skia_safe::Rect, skia_safe::Rect) + 'static) -> Self {
        self.stands = Some(Rc::new(hears));
        self
    }

    /// Whether it draws as `other` does, but for what each of them says.
    pub(crate) fn is_as(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.draws, &other.draws) || made_alike(self.made.as_ref(), other.made.as_ref())
    }

    /// Draws the box `bounds`.
    pub fn draw(&self, canvas: &Canvas, bounds: Rect) {
        self.draw_from(canvas, bounds, None);
    }

    /// The same from what it `said`.
    pub(crate) fn draw_from(&self, canvas: &Canvas, bounds: Rect, said: Option<&dyn Said>) {
        (self.draws)(canvas, bounds, said);
    }
}

fn made_alike(one: Option<&Rc<dyn Said>>, other: Option<&Rc<dyn Said>>) -> bool {
    one.zip(other).is_some_and(|(one, other)| one.is_as(&**other))
}

/// What a painter was made from, and where the functions it is drawn by lie: the same value may be drawn in two ways. A function that
/// was compiled twice is another, and is only painted again; two that were made one do the same.
struct Made<T> {
    value: Rc<T>,
    by: [*const (); 2],
}

impl<T: PartialEq> PartialEq for Made<T> {
    fn eq(&self, other: &Self) -> bool {
        self.by == other.by && self.value == other.value
    }
}

/// Something shared, the same as another only where it is the very same: for what a painter is made from and reads as it draws.
pub struct Same<T: ?Sized>(pub Rc<T>);

impl<T: ?Sized> std::ops::Deref for Same<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: ?Sized> PartialEq for Same<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl PartialEq for Painter {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.draws, &other.draws)
    }
}

/// What a box does with its own picture: a function of the canvas, the box's bounds, and everything in the box as it would
/// have been drawn there. Content, as a [`Painter`]'s.
#[derive(Clone)]
pub struct Through {
    pub(crate) retells: Rc<RetellsFrom>,
    /// Asks for what it does with the picture now; none where it does not say.
    pub(crate) says: Option<Asks>,
    made: Option<Rc<dyn Said>>,
}

/// The function a [`Through`] calls.
pub type Retells = dyn Fn(&Canvas, Rect, &Picture);
pub(crate) type RetellsFrom = dyn Fn(&Canvas, Rect, &Picture, Option<&dyn Said>);
type DrawsFrom = dyn Fn(&Canvas, Rect, Option<&dyn Said>);

impl Through {
    /// One that does not say what it draws from: a page with it is painted whole.
    pub fn unknown(retells: Rc<Retells>) -> Self {
        Through {
            retells: Rc::new(move |canvas, bounds, picture, _| retells(canvas, bounds, picture)),
            says: None,
            made: None,
        }
    }

    /// One that draws nothing outside of what its box would have drawn, from what `says` answers, which `retells` is given.
    pub fn tells<T: PartialEq + 'static>(
        says: impl Fn() -> T + 'static,
        retells: impl Fn(&Canvas, Rect, &Picture, &T) + 'static,
    ) -> Self {
        let says = Rc::new(says);
        let asks = Rc::clone(&says);
        let retells = move |canvas: &Canvas, bounds: Rect, picture: &Picture, said: Option<&dyn Said>| match said
            .and_then(|said| said.any().downcast_ref::<T>())
        {
            Some(said) => retells(canvas, bounds, picture, said),
            None => retells(canvas, bounds, picture, &says()),
        };
        Through { retells: Rc::new(retells), says: Some(Rc::new(move || Rc::new(asks()))), made: None }
    }

    /// The same, made from `value` alone ([`Painter::made_telling`]).
    pub fn made_telling<T: PartialEq + 'static, S: PartialEq + 'static>(
        value: T,
        says: fn(&T) -> S,
        retells: fn(&Canvas, Rect, &Picture, (&T, &S)),
    ) -> Self {
        let value = Rc::new(value);
        let (asked, own) = (Rc::clone(&value), Rc::clone(&value));
        Through {
            made: Some(Rc::new(Made { value, by: [says as *const (), retells as *const ()] })),
            ..Self::tells(
                move || says(&asked),
                move |canvas, bounds, picture, said| retells(canvas, bounds, picture, (&own, said)),
            )
        }
    }

    /// Whether it draws as `other` does, but for what each of them says.
    pub(crate) fn is_as(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.retells, &other.retells) || made_alike(self.made.as_ref(), other.made.as_ref())
    }
}

impl PartialEq for Through {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.retells, &other.retells)
    }
}

/// One step of a modifier chain, from the outside in.
#[derive(Clone, PartialEq)]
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
    /// `aspectRatio(ratio)`: as big as comes in allows, this many times as wide as high; past what comes in, and centred on
    /// the room it has, when no such size fits.
    AspectRatio(f32),
    /// `fillMaxWidth()`.
    FillMaxWidth,
    /// `fillMaxHeight()`.
    FillMaxHeight,
    /// `fillMaxSize()`.
    FillMaxSize,
    /// A name for the box at this point of the chain, as a test or a screen reader finds it.
    Named(String),
    /// A ground behind the box at this point of the chain (`Grounds.kt`).
    Ground(Ground),
    /// `clipToBounds()`: what is inside is drawn, and read, only within this box.
    Clip,
    /// `alpha(…)`: what is inside drawn in a layer at this opacity.
    Alpha(f32),
    /// `clipScrollableContainer(Vertical)`, as a lazy list or grid clips: what is inside drawn, and read, only between
    /// the box's top and bottom, and within this many pixels either side of it (`MaxSupportedElevation`, 30 dp).
    ScrollClip(i32),
    /// What the box draws behind what is inside, at its bounds (`drawBehind`): content, such as a card's face.
    Draw(Painter),
    /// What is inside recorded, and drawn by this in its place, as often and wherever it likes
    /// (`drawWithContent { layer.record { drawContent() }; … }`); read and pressed where it was laid out.
    Through(Through),
    /// `clearAndSetSemantics {}`: nothing inside is read.
    Silent,
    /// `clearAndSetSemantics { contentDescription = … }`: read as these words, and nothing inside.
    Says(String),
    /// `semantics { contentDescription = … }`: read as these words, and what is inside as well.
    Describes(String),
    /// A `Text` with a padding or a press of its own: its words are read over the whole of this box.
    WordsOver,
    /// A text field's value, read as its `EditableText`.
    Editable(String),
    /// `Modifier.holdsKey(words)`: what is inside holds a key, a password or a pairing code, and these are its words now
    /// ([`Placed::keys_shown`]). Nobody sees or hears a difference.
    HoldsKey(String),
    /// `graphicsLayer(scaleX = s, scaleY = s)`: what is inside drawn this many times its size about the box's centre,
    /// and read where it is drawn; laid out at its own size, so nothing round it moves. -1 is half a turn
    /// (`rotate(180f)`).
    Scale(f32),
    /// `graphicsLayer(rotationZ, scaleX = s, scaleY = s, transformOrigin)`: what is inside drawn turned, and read where it is
    /// drawn, laid out as it was: a card lying across, a card shrinking to where it is held.
    Turned(Turned),
    /// What it is to a screen reader, where its words and its press do not say ([`crate::reader`]).
    Is(Box<Is>),
    /// Where a screen reader comes to it among what stands beside it, the least first and before whatever has no number; for
    /// what is painted in another order than it is read in.
    Read(i32),
    /// `zIndex`: over the ones beside it whose number is less, whatever order they stand in. The outermost of its modifiers.
    Above(i64),
    /// A `graphicsLayer(alpha)` read as it is painted, for what fades by itself; what it answers also says whether what is
    /// inside can be pressed and read ([`Seen`]).
    Fade(Fade),
    /// A `graphicsLayer` whose place is read as it is painted: what is inside is drawn through what it answers for the box,
    /// and read there; laid out as if it were not there. For what moves by itself, a card and nothing else.
    Layer(Layer),
    /// `graphicsLayer { … }` with what it says read as it is drawn: what is inside turned by the matrix it gives then, or as it
    /// is for none. It is laid out, read and pressed as if there were no layer.
    Layered(Layered),
    /// Of what is placed inside, the one it chooses as they are drawn is drawn over the others (`zIndex`), all but so many at
    /// the end, which stay over it.
    Over(Over),
    /// `verticalScroll(…)` at its top: what is inside laid out as tall as it asks, with no most height, the box no
    /// taller than what comes in allows, and clipped as [`Modifier::ScrollClip`] clips, this many pixels out either side.
    VerticalScroll(i32),
    /// The same scrolled down by this many pixels, held between its top and its end, as `ScrollState` holds itself: the
    /// pixels out either side, then the scroll asked for. How far it may go is [`Placed::scrolled`].
    VerticalScrolled(i32, i32),
    /// `horizontalScroll(…)`: what is inside laid out as wide as it asks, with no most width, the box no wider than what
    /// comes in allows, cut to it, and moved along by this many pixels, held between its start and its end.
    HorizontalScrolled(i32),
    /// `wrapContentWidth(Start, unbounded = true)`: as wide as it asks for, however little comes in, read as wide as that
    /// allows and standing past it.
    Unbounded,
    /// `flushStart()`: laid out this many pixels narrower than it is and placed that far to the start, so a word control's
    /// words stand at the edge and its own padding reaches past it.
    FlushStart(i32),
    /// `cursorPointer(…).muClickable(…)`: something to press, or in the way of a press. What shows no words of its own is
    /// read as its name.
    Press(Press),
    /// `SelectionContainer`: the words inside may be chosen, and some of them are.
    Chosen(Choosing),
}

/// How a box of a page is as the one in its place on the page before ([`Placed::likens`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Alike {
    /// It draws the same itself, and what is in it is drawn the same way.
    Yes,
    /// What is in it is drawn the same way, and what it draws itself is another.
    Around,
    /// All that is in it may be drawn otherwise.
    No,
}

/// How much of a box is seen, as it is painted ([`Modifier::Fade`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seen {
    /// This much of it, from 0 to 1.
    Drawn(f32),
    /// Nothing, and it is read where it stands all the same; nothing in it is pressed.
    Unseen,
    /// Nothing, and it is off the page: neither pressed nor read. What stands round it does not move.
    Gone,
}

/// What says how much of a box is seen ([`Modifier::Fade`]).
#[derive(Clone)]
pub struct Fade(pub Rc<dyn Fn() -> Seen>);

impl PartialEq for Fade {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Fade {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Fade")
    }
}

/// Where a layer stands on the page as it is painted, given the box it is round ([`Modifier::Layer`]); none for the box's own
/// place. In the page's own pixels, as a painter's bounds are.
#[derive(Clone)]
pub struct Layer(pub Rc<dyn Fn(Rect) -> Option<skia_safe::M44>>);

impl PartialEq for Layer {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Layer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Layer")
    }
}

/// How a layer turns what is inside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turned {
    /// Degrees with the clock.
    pub degrees: f32,
    /// How many times its size.
    pub scale: f32,
    /// The point that stays where it is, as shares of the box's width and height.
    pub about: (f32, f32),
}

impl Turned {
    /// Turned about the middle, at its own size.
    pub fn by(degrees: f32) -> Self {
        Turned { degrees, scale: 1.0, about: (0.5, 0.5) }
    }

    /// The point of `r` that stays, in pixels.
    pub(crate) fn stays(&self, r: Rect) -> (f32, f32) {
        (r.x as f32 + r.width as f32 * self.about.0, r.y as f32 + r.height as f32 * self.about.1)
    }
}

/// What a layer read as it is drawn draws a box laid out in the bounds it is given with.
#[derive(Clone)]
pub struct Layered(pub Rc<dyn Fn(Rect) -> Option<skia_safe::Matrix>>);

impl PartialEq for Layered {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Layered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Layered")
    }
}

/// Chooses one of the boxes it is given, by its place.
pub type Chooses = Rc<dyn Fn(&[Rect]) -> Option<usize>>;

/// Which of the boxes it is given is drawn over the others, and how many at the end stay over it.
#[derive(Clone)]
pub struct Over(pub Chooses, pub usize);

impl PartialEq for Over {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0) && self.1 == other.1
    }
}

impl std::fmt::Debug for Over {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Over")
    }
}

/// `graphicsLayer(rotationX, rotationY, rotationZ, scaleX = s, scaleY = s, translationX, translationY, cameraDistance)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Degrees about the axis across, which takes the top edge away, the one down, which takes the right edge away, and the one
    /// through, with the clock.
    pub degrees: (f32, f32, f32),
    /// How many times its size.
    pub scale: f32,
    /// How far it is moved, in pixels.
    pub by: (f32, f32),
    /// How far off the eye is, in pixels (`cameraDistance`, times 72).
    pub eye: f32,
}

/// The matrix a layer over `bounds` is drawn with, about its middle, as the system's render node makes it: scaled, turned about
/// each axis, and seen from the eye.
pub fn turned(bounds: Rect, view: &View) -> skia_safe::Matrix {
    let middle = (bounds.x as f32 + bounds.width as f32 / 2.0, bounds.y as f32 + bounds.height as f32 / 2.0);
    let ((sin_x, cos_x), (sin_y, cos_y)) =
        (view.degrees.0.to_radians().sin_cos(), view.degrees.1.to_radians().sin_cos());
    #[rustfmt::skip]
    let seen = skia_safe::Matrix::new_all(
        cos_y,                      0.0,              0.0,
        sin_y * sin_x,              cos_x,             0.0,
        sin_y * cos_x / view.eye,   -sin_x / view.eye, 1.0,
    );
    let mut out = skia_safe::Matrix::translate((middle.0 + view.by.0, middle.1 + view.by.1));
    out.pre_concat(&seen);
    out.pre_rotate(view.degrees.2, None);
    out.pre_scale((view.scale, view.scale), None);
    out.pre_translate((-middle.0, -middle.1));
    out
}

/// What a screen reader is told of a box, as Compose's semantics properties name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Property {
    /// Words drawn: `Text`.
    Text,
    /// Words that stand for the box: `ContentDescription`.
    ContentDescription,
    /// A text field's value: `EditableText`.
    EditableText,
}

impl Property {
    /// Compose's name for it.
    pub fn name(self) -> &'static str {
        match self {
            Property::Text => "Text",
            Property::ContentDescription => "ContentDescription",
            Property::EditableText => "EditableText",
        }
    }
}

/// One thing a screen reader is told: the property, its words, and the box it is told of, clipped to what is on show.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The property.
    pub property: Property,
    /// Its words.
    pub value: String,
    /// The box's bounds within every clip round it, in the whole pixels that cover it; the empty rectangle at the origin
    /// when none of it is on show.
    pub bounds: Rect,
    /// The same, left, top, right and bottom, where a layer's scale draws it a fraction of a pixel off the grid: as
    /// Compose's `boundsInRoot` says it.
    pub exact: [f32; 4],
}

/// How a Row or a Column places its children along itself when they leave room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Along {
    /// One after another from the start (`Arrangement.Start`, `Arrangement.spacedBy(space)`).
    Start,
    /// Together at an alignment of the room (`Arrangement.Center`, `Arrangement.spacedBy(space, alignment)`).
    At(Bias),
    /// The first at the start, the last at the end and the room shared between them (`Arrangement.SpaceBetween`).
    Between,
}

/// Where each of `sizes` starts along `total` pixels, `space` apart, as Compose's `Arrangement`s place them.
fn arranged(sizes: &[i32], space: i32, total: i32, along: Along) -> Vec<i32> {
    match along {
        Along::Between => {
            let taken = sizes.iter().sum::<i32>() + space * (sizes.len() as i32 - 1).max(0);
            let gap = (total - taken) as f32 / (sizes.len() as i32 - 1).max(1) as f32;
            let mut at = 0.0f32;
            let mut out = Vec::with_capacity(sizes.len());
            for size in sizes {
                out.push(kotlin_round(at));
                at += *size as f32 + gap;
            }
            out
        }
        Along::Start | Along::At(_) => {
            // The room after a child is cut where less is left, and none starts past where it would still fit.
            let (mut at, mut after) = (0, 0);
            let mut out = Vec::with_capacity(sizes.len());
            for size in sizes {
                let start = at.min(total - size);
                out.push(start);
                after = space.min(total - start - size);
                at = start + size + after;
            }
            let taken = at - after;
            if let Along::At(bias) = along
                && taken < total
            {
                let shift = bias.place(0, total - taken);
                for start in &mut out {
                    *start += shift;
                }
            }
            out
        }
    }
}

/// The function a [`Kind::Build`] calls with what it may be.
pub type Builds = dyn Fn(Constraints) -> Node;

/// What a node is.
pub enum Kind {
    /// Children side by side, `space` pixels apart, each placed across by `across`.
    Row {
        /// `Arrangement.spacedBy`, or 0 for `Arrangement.Start`.
        space: i32,
        /// `verticalAlignment`.
        across: Bias,
        /// Where they stand along it when they leave room.
        along: Along,
    },
    /// Children one under another, `space` pixels apart, each placed across by `across`.
    Column {
        /// `Arrangement.spacedBy`, or 0 for `Arrangement.Top`.
        space: i32,
        /// `horizontalAlignment`.
        across: Bias,
        /// Where they stand along it when they leave room.
        along: Along,
    },
    /// `FlowRow`: children side by side, `space` pixels apart, going on to another line, `lines` pixels under the last,
    /// where one does not fit, each placed across its line in the middle.
    Flow {
        /// The least room between two children.
        space: i32,
        /// Where a line's children stand along it.
        along: Along,
        /// The room between two lines.
        lines: i32,
        /// `itemVerticalAlignment`.
        across: Bias,
    },
    /// `BoxWithConstraints`: a child built from what the box may be, placed by `align` as a [`Kind::Stack`]'s is.
    Build {
        /// `contentAlignment`.
        align: (Bias, Bias),
        /// The child for the constraints that come in.
        build: Rc<Builds>,
    },
    /// Children over one another, each placed by `(x, y)`.
    Stack {
        /// `contentAlignment`.
        align: (Bias, Bias),
    },
    /// Words.
    Text(Box<Words>),
    /// Nothing but its modifiers' size.
    Space,
    /// Children each at its own place from the box's top left, as a `Layout` that places them by offset; the box is
    /// as big as its modifiers make it.
    Place {
        /// Where each child stands, in the order of the children.
        at: Vec<(i32, i32)>,
    },
}

/// A weight in a Row or Column, as `Modifier.weight(weight, fill)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weight {
    /// Its share.
    pub weight: f32,
    /// Whether it takes all its share, or only what it asks for within it.
    pub fill: bool,
}

/// A node of a page: what it is, its modifiers from the outside in, its weight in a Row or Column, and its children.
pub struct Node {
    /// What it is.
    pub kind: Kind,
    /// Its modifiers, from the outside in.
    pub modifiers: Vec<Modifier>,
    /// Its share of what a Row or Column has left.
    pub weight: Option<Weight>,
    /// Its children.
    pub children: Vec<Node>,
}

impl Node {
    fn of(kind: Kind) -> Self {
        Node { kind, modifiers: Vec::new(), weight: None, children: Vec::new() }
    }

    /// A Row.
    pub fn row(space: i32, across: Bias, children: Vec<Node>) -> Self {
        Node::row_along(space, Along::Start, across, children)
    }

    /// A Row whose children stand along it as `along` says.
    pub fn row_along(space: i32, along: Along, across: Bias, children: Vec<Node>) -> Self {
        Node { children, ..Node::of(Kind::Row { space, across, along }) }
    }

    /// A Column.
    pub fn column(space: i32, across: Bias, children: Vec<Node>) -> Self {
        Node::column_along(space, Along::Start, across, children)
    }

    /// A Column whose children stand along it as `along` says.
    pub fn column_along(space: i32, along: Along, across: Bias, children: Vec<Node>) -> Self {
        Node { children, ..Node::of(Kind::Column { space, across, along }) }
    }

    /// A `FlowRow`, its lines `lines` pixels apart and its children in the middle of their line.
    pub fn flow(space: i32, along: Along, lines: i32, children: Vec<Node>) -> Self {
        Node { children, ..Node::of(Kind::Flow { space, along, lines, across: Bias::CENTER }) }
    }

    /// [`Node::flow`], its children standing `across` their line.
    pub fn flow_across(space: i32, across: Bias, lines: i32, children: Vec<Node>) -> Self {
        Node { children, ..Node::of(Kind::Flow { space, along: Along::Start, lines, across }) }
    }

    /// A `FlowRow` left as it comes: from the start of its line, its children at the line's top.
    pub fn flow_plain(space: i32, lines: i32, children: Vec<Node>) -> Self {
        Node::flow_across(space, Bias::START, lines, children)
    }

    /// A `BoxWithConstraints`: `build` makes its child from what the box may be.
    pub fn build(align: (Bias, Bias), build: impl Fn(Constraints) -> Node + 'static) -> Self {
        Node::of(Kind::Build { align, build: Rc::new(build) })
    }

    /// A Box.
    pub fn stack(align: (Bias, Bias), children: Vec<Node>) -> Self {
        Node { children, ..Node::of(Kind::Stack { align }) }
    }

    /// Words.
    pub fn text(words: Words) -> Self {
        Node::of(Kind::Text(Box::new(words)))
    }

    /// Room and nothing else.
    pub fn space() -> Self {
        Node::of(Kind::Space)
    }

    /// Children each at its own place.
    pub fn place(at: Vec<(i32, i32)>, children: Vec<Node>) -> Self {
        Node { children, ..Node::of(Kind::Place { at }) }
    }

    /// With a modifier added inside the ones it has.
    #[must_use]
    pub fn with(mut self, modifier: Modifier) -> Self {
        self.modifiers.push(modifier);
        self
    }

    /// With modifiers added outside the ones it has, as a caller's `modifier` comes first in a component's chain.
    #[must_use]
    pub fn outside(mut self, modifiers: Vec<Modifier>) -> Self {
        let mut chain = modifiers;
        chain.append(&mut self.modifiers);
        self.modifiers = chain;
        self
    }

    /// With a weight.
    #[must_use]
    pub fn weighted(mut self, weight: f32, fill: bool) -> Self {
        self.weight = Some(Weight { weight, fill });
        self
    }

    /// What is written in the field in it is read as `words`, whatever is drawn.
    pub(crate) fn reads_as(&mut self, words: &str) {
        for modifier in &mut self.modifiers {
            if let Modifier::Editable(own) = modifier {
                *own = words.to_string();
            }
        }
        self.children.iter_mut().for_each(|node| node.reads_as(words));
    }

    /// The same node, that is `is` to a screen reader, outside everything it has.
    #[must_use]
    pub fn is(self, is: Is) -> Self {
        self.outside(vec![Modifier::Is(Box::new(is))])
    }

    /// The same node, pressed as `press` says, over all of it as it is so far.
    #[must_use]
    pub fn pressing(self, press: Press) -> Self {
        self.outside(vec![Modifier::Press(press)])
    }

    /// Named, outside everything it has.
    #[must_use]
    pub fn named(self, name: impl Into<String>) -> Self {
        self.outside(vec![Modifier::Named(name.into())])
    }
}

/// A node laid out: where it stands, in pixels of the page, and what it draws.
pub struct Placed {
    /// Its bounds.
    pub bounds: Rect,
    /// Its name, if this box of a chain was named.
    pub name: Option<String>,
    /// A ground drawn behind it.
    pub ground: Option<Ground>,
    /// Its words, laid out, with where they are drawn from.
    pub paragraph: Option<(Rc<Paragraph>, f32, f32)>,
    /// The caret in its words, from where they are drawn from: left, top, width and height, and its colour.
    pub caret: Option<([f32; 4], Color)>,
    /// What is chosen of its words, a box a line from where they are drawn from, and the colour behind it.
    pub chosen: Option<(Vec<[f32; 4]>, Color)>,
    /// The words of a text node, as they are read.
    pub text: Option<String>,
    /// Where they begin in what their field says, as a byte offset ([`Words::first`](crate::text::Words::first)).
    first: usize,
    /// Whether what is inside is drawn, and read, only within it.
    pub clip: bool,
    /// How far either side of the box a clip reaches, in pixels: a scrolling container's.
    pub clip_out: i32,
    /// The opacity of a layer what is inside is drawn in.
    pub alpha: Option<f32>,
    /// What it draws behind what is inside.
    pub drawn: Option<Painter>,
    /// What draws it all in its place.
    pub through: Option<Through>,
    /// Whether nothing inside is read.
    pub silent: bool,
    /// What is read of the box itself.
    pub reads: Vec<(Property, String)>,
    /// The key it holds.
    holds_key: Option<String>,
    /// How many times its size what is inside is drawn, about its centre.
    pub scale: Option<f32>,
    /// How what is inside is turned.
    pub turned: Option<Turned>,
    /// The layer it is painted through.
    pub layer: Option<Layer>,
    /// How much of it is seen, where that is read as it is painted.
    pub fade: Option<Fade>,
    /// How high it stands over what is beside it.
    pub above: i64,
    /// What it is to a screen reader.
    pub is: Option<Box<Is>>,
    /// Where a screen reader comes to it among what stands beside it ([`Modifier::Read`]).
    pub read: Option<i32>,
    /// The layer read as it is drawn.
    pub layered: Option<Layered>,
    /// Which of its children is drawn over the others.
    pub over: Option<Over>,
    /// How far a scrolling box is scrolled, and how far it may be, in pixels.
    pub scrolled: Option<(i32, i32)>,
    /// What a press on it is.
    pub press: Option<Press>,
    /// The words inside may be chosen.
    pub(crate) choosing: Option<Choosing>,
    /// How far its own drawing reaches from the page's corner, and what it said then, once it was asked (`part.rs`).
    pub(crate) reaches: RefCell<Option<Reached>>,
    /// How far its words reach from where they are drawn from, once that was asked: kept with the words, and none of a box without any.
    pub(crate) ink: Option<Ink>,
    /// What is inside it.
    pub children: Vec<Placed>,
}

/// Where the caret stands in a box that scrolls ([`Placed::caret_in`]), in pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaretIn {
    /// The box's name.
    pub name: String,
    /// The caret's top, down from the top of what the box holds.
    pub top: i32,
    /// Its foot.
    pub foot: i32,
    /// How much of what it holds the box shows.
    pub room: i32,
}

impl CaretIn {
    /// How far down the box is scrolled for the caret to be in sight, when it is scrolled by `at`.
    pub fn follows(&self, at: i32) -> i32 {
        at.clamp((self.foot - self.room).min(self.top), self.top)
    }
}

/// Where a box laid out at `x`, `y` stands on the page, by the layers round it: `x · a + y · e + b` across, `x · f + y · c + d`
/// down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Drawn {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    f: f32,
}

impl Drawn {
    pub(crate) const AS_LAID: Drawn = Drawn { a: 1.0, b: 0.0, c: 1.0, d: 0.0, e: 0.0, f: 0.0 };

    /// Inside a layer scaled `s` about the centre of `r`.
    fn scaled(self, s: f32, r: Rect) -> Drawn {
        let (cx, cy) = (r.x as f32 + r.width as f32 / 2.0, r.y as f32 + r.height as f32 / 2.0);
        self.after(s, 0.0, (cx, cy))
    }

    /// Inside a layer that turns `r`.
    fn turned(self, by: Turned, r: Rect) -> Drawn {
        let turn = by.degrees.to_radians();
        self.after(by.scale * turn.cos(), by.scale * turn.sin(), by.stays(r))
    }

    /// Inside a layer that draws `r` through `at`: what holds the four corners of it there, and all that is on it in its place
    /// in that box, which is near enough to say where a card that leans stands.
    fn within(self, at: &skia_safe::M44, r: Rect) -> Drawn {
        let mut held = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
        for (x, y) in [(r.x, r.y), (r.x + r.width, r.y), (r.x, r.y + r.height), (r.x + r.width, r.y + r.height)] {
            let to = at.map(x as f32, y as f32, 0.0, 1.0);
            let (x, y) = (to.x / to.w, to.y / to.w);
            held = [held[0].min(x), held[1].min(y), held[2].max(x), held[3].max(y)];
        }
        let across = (held[2] - held[0]) / r.width.max(1) as f32;
        let down = (held[3] - held[1]) / r.height.max(1) as f32;
        let (left, top) = (held[0] - r.x as f32 * across, held[1] - r.y as f32 * down);
        Drawn {
            a: self.a * across,
            e: self.e * down,
            b: self.a * left + self.e * top + self.b,
            f: self.f * across,
            c: self.c * down,
            d: self.f * left + self.c * top + self.d,
        }
    }

    /// Inside a layer that takes a point `x`, `y` from `about` to `x · cos - y · sin`, `x · sin + y · cos` from it.
    fn after(self, cos: f32, sin: f32, (cx, cy): (f32, f32)) -> Drawn {
        let (across, down) = (cx * (1.0 - cos) + cy * sin, cy * (1.0 - cos) - cx * sin);
        Drawn {
            a: self.a * cos + self.e * sin,
            e: self.e * cos - self.a * sin,
            b: self.a * across + self.e * down + self.b,
            f: self.f * cos + self.c * sin,
            c: self.c * cos - self.f * sin,
            d: self.f * across + self.c * down + self.d,
        }
    }

    /// `r` where it is drawn: left, top, right and bottom of the box that holds it, also in a layer turned over.
    pub(crate) fn rect(self, r: Rect) -> [f32; 4] {
        let (left, top) = (r.x as f32, r.y as f32);
        let (right, bottom) = ((r.x + r.width) as f32, (r.y + r.height) as f32);
        let mut out = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
        for (x, y) in [(left, top), (right, top), (left, bottom), (right, bottom)] {
            let (across, down) = (x * self.a + y * self.e + self.b, x * self.f + y * self.c + self.d);
            out = [out[0].min(across), out[1].min(down), out[2].max(across), out[3].max(down)];
        }
        out
    }

    /// How many of the page's pixels one of its own is.
    pub(crate) fn size(self) -> f32 {
        if self.f == 0.0 { self.a } else { self.a.hypot(self.f) }
    }
}

/// `r` within `clip`, or nothing on show at the origin.
pub(crate) fn clipped(r: [f32; 4], clip: Option<[f32; 4]>) -> [f32; 4] {
    let Some(c) = clip else { return r };
    let (left, top, right, bottom) = (r[0].max(c[0]), r[1].max(c[1]), r[2].min(c[2]), r[3].min(c[3]));
    if right <= left || bottom <= top { [0.0; 4] } else { [left, top, right, bottom] }
}

/// The whole pixels that cover `r`.
fn covering(r: [f32; 4]) -> Rect {
    let (left, top) = (r[0].floor() as i32, r[1].floor() as i32);
    Rect { x: left, y: top, width: r[2].ceil() as i32 - left, height: r[3].ceil() as i32 - top }
}

/// A box that scrolls round something: what it is called, where it stands, and where what is in it does.
pub type Standing = (String, [f32; 4], [f32; 4]);

impl Placed {
    fn leaf(width: i32, height: i32) -> Self {
        Placed {
            bounds: Rect { x: 0, y: 0, width, height },
            name: None,
            ground: None,
            paragraph: None,
            caret: None,
            chosen: None,
            text: None,
            first: 0,
            clip: false,
            clip_out: 0,
            alpha: None,
            drawn: None,
            through: None,
            silent: false,
            reads: Vec::new(),
            holds_key: None,
            scale: None,
            turned: None,
            layer: None,
            fade: None,
            above: 0,
            is: None,
            read: None,
            layered: None,
            over: None,
            scrolled: None,
            press: None,
            choosing: None,
            reaches: RefCell::new(None),
            ink: None,
            children: Vec::new(),
        }
    }

    fn around(inner: Placed, width: i32, height: i32) -> Self {
        Placed { children: vec![inner], ..Placed::leaf(width, height) }
    }

    /// How much of it is seen now.
    pub(crate) fn seen(&self) -> Seen {
        self.fade.as_ref().map_or(Seen::Drawn(1.0), |Fade(seen)| seen())
    }

    /// Whether it is off the page now: nothing in it is pressed, read or found.
    fn gone(&self) -> bool {
        self.fade.is_some() && self.seen() == Seen::Gone
    }

    /// `drawn` inside the layers of this box.
    pub(crate) fn layered(&self, drawn: Drawn) -> Drawn {
        let at = self.layer.as_ref().and_then(|Layer(place)| place(self.bounds));
        let drawn = at.map_or(drawn, |at| drawn.within(&at, self.bounds));
        let drawn = self.scale.map_or(drawn, |s| drawn.scaled(s, self.bounds));
        self.turned.map_or(drawn, |by| drawn.turned(by, self.bounds))
    }

    /// Every named box's bounds, in the order the tree holds them, each within the clips round it.
    pub fn named(&self, out: &mut Vec<(String, Rect)>) {
        self.named_within(None, Drawn::AS_LAID, out);
    }

    fn named_within(&self, clip: Option<[f32; 4]>, drawn: Drawn, out: &mut Vec<(String, Rect)>) {
        if self.gone() {
            return;
        }
        let drawn = self.layered(drawn);
        let own = drawn.rect(self.bounds);
        let shown = clipped(own, clip);
        if let Some(name) = &self.name {
            out.push((name.clone(), covering(shown)));
        }
        let inner = if self.clip { Some(clipped(self.reach(own, drawn.size()), clip)) } else { clip };
        for child in &self.children {
            child.named_within(inner, drawn, out);
        }
    }

    /// Every named box whose name starts with `prefix`, where it is drawn and within the clips round it (left, top,
    /// right and bottom, a fraction of a pixel off the grid inside a scaled layer), in the order they are painted: of
    /// two that hold a point, the later is on top.
    pub fn targets(&self, prefix: &str) -> Vec<(String, [f32; 4])> {
        let mut out = Vec::new();
        self.targets_within(prefix, None, Drawn::AS_LAID, &mut out);
        out
    }

    fn targets_within(&self, prefix: &str, clip: Option<[f32; 4]>, drawn: Drawn, out: &mut Vec<(String, [f32; 4])>) {
        if self.gone() {
            return;
        }
        let drawn = self.layered(drawn);
        let own = drawn.rect(self.bounds);
        let shown = clipped(own, clip);
        if let Some(name) = self.name.as_ref().filter(|n| n.starts_with(prefix)) {
            out.push((name.clone(), shown));
        }
        let inner = if self.clip { Some(clipped(self.reach(own, drawn.size()), clip)) } else { clip };
        for child in &self.children {
            child.targets_within(prefix, inner, drawn, out);
        }
    }

    /// Where the first box or press called `name` is drawn, all of it: past the clips round it too, so that a list can be
    /// scrolled to what it does not show.
    pub fn whole(&self, name: &str) -> Option<[f32; 4]> {
        self.whole_within(name, Drawn::AS_LAID)
    }

    /// The same of every box whose name begins with `prefix`, all in one walk: the first of each name.
    pub fn wholes(&self, prefix: &str) -> Vec<(String, [f32; 4])> {
        let mut out = Vec::new();
        self.wholes_within(prefix, Drawn::AS_LAID, &mut out);
        out
    }

    fn wholes_within(&self, prefix: &str, drawn: Drawn, out: &mut Vec<(String, [f32; 4])>) {
        let drawn = self.layered(drawn);
        if let Some(name) = self.name.as_ref().filter(|name| name.starts_with(prefix))
            && !out.iter().any(|(first, _)| first == name)
        {
            out.push((name.clone(), drawn.rect(self.bounds)));
        }
        for child in &self.children {
            child.wholes_within(prefix, drawn, out);
        }
    }

    fn whole_within(&self, name: &str, drawn: Drawn) -> Option<[f32; 4]> {
        let drawn = self.layered(drawn);
        if self.name.as_deref() == Some(name) || self.press.as_ref().is_some_and(|press| press.name == name) {
            return Some(drawn.rect(self.bounds));
        }
        self.children.iter().find_map(|child| child.whole_within(name, drawn))
    }

    /// The named box starting with `prefix` that a pointer at `x`, `y` is over: the one painted last of those that hold it, its
    /// left and top edges in and its right and bottom out, as Compose tests a pointer; in a layer that leans its box, that box
    /// as it is drawn, corner for corner. Nothing of what has faded away.
    pub fn hit(&self, prefix: &str, x: f32, y: f32) -> Option<String> {
        if !matches!(self.seen(), Seen::Drawn(_)) {
            return None;
        }
        let (x, y) = self.inside(x, y)?;
        let r = self.bounds;
        let holds = |out: f32| {
            let (left, top) = (r.x as f32, r.y as f32);
            x >= left - out && y >= top && x < left + r.width as f32 + out && y < top + r.height as f32
        };
        if self.clip && !holds(self.clip_out as f32) {
            return None;
        }
        self.children.iter().rev().find_map(|child| child.hit(prefix, x, y)).or_else(|| {
            let name = self.name.as_ref().filter(|name| name.starts_with(prefix) && holds(0.0));
            name.cloned()
        })
    }

    /// A place on the page as it is inside the layers of this box; none where a layer puts nothing there.
    fn inside(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let mut at = (x, y);
        if let Some(placed) = self.layer.as_ref().and_then(|Layer(place)| place(self.bounds)) {
            let back = placed.to_m33().invert()?;
            let to = back.map_point(at);
            at = (to.x, to.y);
        }
        let about = |(x, y): (f32, f32), (cx, cy): (f32, f32), degrees: f32, scale: f32| {
            let turn = degrees.to_radians();
            let (dx, dy) = ((x - cx) / scale, (y - cy) / scale);
            (cx + dx * turn.cos() + dy * turn.sin(), cy + dy * turn.cos() - dx * turn.sin())
        };
        if let Some(scale) = self.scale {
            let r = self.bounds;
            let middle = (r.x as f32 + r.width as f32 / 2.0, r.y as f32 + r.height as f32 / 2.0);
            at = about(at, middle, 0.0, scale);
        }
        if let Some(by) = self.turned {
            at = about(at, by.stays(self.bounds), by.degrees, by.scale);
        }
        Some(at)
    }

    /// Everything to press on the page, or in the way of a press, where it is drawn and within the clips round it (left,
    /// top, right and bottom), in the order they are painted: of two that hold a point, the later is on top.
    pub fn presses(&self) -> Vec<(&Press, [f32; 4])> {
        let mut out = Vec::new();
        self.presses_within(None, Drawn::AS_LAID, &mut out);
        out
    }

    fn presses_within<'a>(&'a self, clip: Option<[f32; 4]>, drawn: Drawn, out: &mut Vec<(&'a Press, [f32; 4])>) {
        if !matches!(self.seen(), Seen::Drawn(_)) {
            return;
        }
        let drawn = self.layered(drawn);
        let own = drawn.rect(self.bounds);
        if let Some(press) = &self.press {
            out.push((press, clipped(own, clip)));
        }
        let inner = if self.clip { Some(clipped(self.reach(own, drawn.size()), clip)) } else { clip };
        for child in &self.children {
            child.presses_within(inner, drawn, out);
        }
    }

    /// What a pointer at `x`, `y` would press, or what is in its way there, and where that is drawn.
    pub fn pressed(&self, x: f32, y: f32) -> Option<(&Press, [f32; 4])> {
        let over = |r: &[f32; 4]| x >= r[0] && y >= r[1] && x < r[2] && y < r[3];
        // What the page's own hands answer is no press, and hides those under it.
        self.presses().into_iter().rev().find(|(_, r)| over(r)).filter(|(press, _)| !press.hands)
    }

    /// The first box or press called `name`, with what it holds.
    pub fn part(&self, name: &str) -> Option<&Placed> {
        if self.called(name) { Some(self) } else { self.children.iter().find_map(|child| child.part(name)) }
    }

    /// Where the thing to press called `name` is drawn.
    pub fn press_at(&self, name: &str) -> Option<[f32; 4]> {
        self.presses().into_iter().find(|(press, _)| press.name == name).map(|(_, r)| r)
    }

    /// What a screen reader is told of the page, in the order the tree holds it: each text node's words, each box's
    /// description and each field's value, with nothing from inside a silent box or one that says its own words.
    pub fn readings(&self) -> Vec<Reading> {
        let mut out = Vec::new();
        self.read_within(None, Drawn::AS_LAID, &mut out);
        out
    }

    /// What on it holds a key, a password or a pairing code, shown or as dots (`KeysShown.spots`): where the whole of it stands,
    /// whatever cuts it off or lies over it, and what it holds. Whoever hands on a picture or the words of the page covers it.
    #[must_use]
    pub fn keys_shown(&self) -> Vec<([f32; 4], &str)> {
        fn within<'a>(p: &'a Placed, drawn: Drawn, out: &mut Vec<([f32; 4], &'a str)>) {
            let drawn = p.layered(drawn);
            out.extend(p.holds_key.as_deref().map(|words| (drawn.rect(p.bounds), words)));
            p.children.iter().for_each(|child| within(child, drawn, out));
        }
        let mut out = Vec::new();
        within(self, Drawn::AS_LAID, &mut out);
        out
    }

    /// Read as the words inside it, over the whole of it.
    fn read_over(&mut self) {
        fn words(p: &Placed) -> Option<&String> {
            p.text.as_ref().or_else(|| p.children.iter().find_map(words))
        }
        if let Some(words) = words(self).cloned() {
            self.reads.push((Property::Text, words));
            self.silent = true;
        }
    }

    fn read_within(&self, clip: Option<[f32; 4]>, drawn: Drawn, out: &mut Vec<Reading>) {
        if self.gone() {
            return;
        }
        let drawn = self.layered(drawn);
        let own = drawn.rect(self.bounds);
        let shown = clipped(own, clip);
        let bounds = covering(shown);
        for (property, value) in &self.reads {
            out.push(Reading { property: *property, value: value.clone(), bounds, exact: shown });
        }
        if self.silent {
            return;
        }
        if let Some(text) = &self.text {
            out.push(Reading { property: Property::Text, value: text.clone(), bounds, exact: shown });
        }
        let inner = if self.clip { Some(clipped(self.reach(own, drawn.size()), clip)) } else { clip };
        for child in &self.children {
            child.read_within(inner, drawn, out);
        }
    }

    /// How far the scrolling box inside the one named `name` is scrolled, and how far it may be, in pixels.
    pub fn scroll(&self, name: &str) -> Option<(i32, i32)> {
        if self.name.as_deref() == Some(name) {
            return self.first_scroll();
        }
        self.children.iter().find_map(|child| child.scroll(name))
    }

    /// Where the thing to press called `name` stands in every scrolling box round it whose name begins with `prefix`, from the
    /// outermost: that box's name, how it is drawn, and how the thing is, cut by neither (left, top, right and bottom). None
    /// where there is no such thing.
    pub fn standing(&self, prefix: &str, name: &str) -> Option<Vec<Standing>> {
        let mut round = Vec::new();
        self.standing_within(prefix, name, Drawn::AS_LAID, &mut round)
            .map(|own| round.into_iter().map(|(list, r)| (list, r, own)).collect())
    }

    fn standing_within(
        &self,
        prefix: &str,
        name: &str,
        drawn: Drawn,
        round: &mut Vec<(String, [f32; 4])>,
    ) -> Option<[f32; 4]> {
        let drawn = self.layered(drawn);
        if self.press.as_ref().is_some_and(|press| press.name == name) {
            return Some(drawn.rect(self.bounds));
        }
        let list = self.name.as_ref().filter(|own| own.starts_with(prefix) && self.first_scroll().is_some());
        round.extend(list.map(|own| (own.clone(), drawn.rect(self.bounds))));
        let found = self.children.iter().find_map(|child| child.standing_within(prefix, name, drawn, round));
        if found.is_none() && list.is_some() {
            round.pop();
        }
        found
    }

    /// The caret on the page in every box named `scroll:…` round it that scrolls down, the innermost first: where a field
    /// being written stands in what each holds. Of two carets, as with a dialog's field over one that keeps its own, the one in
    /// front.
    pub fn caret_in(&self) -> Vec<CaretIn> {
        self.caret_within(None).map(|(_, boxes)| boxes).unwrap_or_default()
    }

    /// The caret's top and foot on the page, and where it stands in the boxes inside this one and in this one.
    fn caret_within(&self, name: Option<&str>) -> Option<((i32, i32), Vec<CaretIn>)> {
        let name = self.name.as_deref().filter(|n| n.starts_with("scroll:")).or(name);
        let own = self.caret.zip(self.paragraph.as_ref()).map(|(([_, top, _, height], _), (_, _, from))| {
            // Down to a whole pixel, over the window's top as under it: towards nought it was another line up there, and a page read on
            // past its field sprang back to it.
            let top = (from + top).floor() as i32;
            ((top, top + height.ceil() as i32), Vec::new())
        });
        // A box's name is for the scroll it is round, not for one further in.
        let inner = if self.scrolled.is_some() { None } else { name };
        let (caret, mut boxes) =
            own.or_else(|| self.children.iter().rev().find_map(|child| child.caret_within(inner)))?;
        if let (Some(name), Some((at, most))) = (name, self.scrolled)
            // One that scrolls sideways holds nothing taller than itself.
            && most == self.children.first().map_or(0, |held| (held.bounds.height - self.bounds.height).max(0))
        {
            let down = at - self.bounds.y;
            let (name, room) = (name.to_string(), self.bounds.height);
            boxes.push(CaretIn { name, top: caret.0 + down, foot: caret.1 + down, room });
        }
        Some((caret, boxes))
    }

    /// Whether this is the box called `name`, or what is pressed by it.
    fn called(&self, name: &str) -> bool {
        self.name.as_deref() == Some(name) || self.press.as_ref().is_some_and(|press| press.name == name)
    }

    /// Where in the words of the box named `name` a finger at `x`, `y` puts the caret, as a byte offset: in its last
    /// words, which are the field's own over its placeholder.
    pub fn caret_at(&self, name: &str, x: f32, y: f32) -> Option<usize> {
        if self.called(name) {
            return self.last_words(x, y);
        }
        self.children.iter().rev().find_map(|child| child.caret_at(name, x, y))
    }

    /// The caret on the page, wherever it is drawn: its left, top, width and height.
    pub fn caret_place(&self) -> Option<[f32; 4]> {
        let own = self.caret.zip(self.paragraph.as_ref());
        let own = own.map(|(([left, top, width, height], _), (_, x, y))| [x + left, y + top, width, height]);
        own.or_else(|| self.children.iter().rev().find_map(Placed::caret_place))
    }

    /// Whether the caret is drawn in the box called `name`.
    pub fn caret_inside(&self, name: &str) -> bool {
        if self.called(name) {
            return self.caret_place().is_some();
        }
        self.children.iter().any(|child| child.caret_inside(name))
    }

    /// The name of the field the caret is in: the nearest box round it that can be pressed.
    pub fn caret_name(&self) -> Option<String> {
        self.children.iter().rev().find_map(Placed::caret_name).or_else(|| {
            let press = self.press.as_ref().filter(|press| press.text)?;
            self.caret_place().map(|_| press.name.clone())
        })
    }

    /// Where the words of the field called `name` stand, scrolled as they are: left, top, right and bottom.
    pub fn words_of(&self, name: &str) -> Option<[f32; 4]> {
        fn last(placed: &Placed) -> Option<[f32; 4]> {
            let own = |(p, x, y): &(Rc<Paragraph>, f32, f32)| [*x, *y, x + p.max_width(), y + p.height()];
            placed.children.iter().rev().find_map(last).or_else(|| placed.paragraph.as_ref().map(own))
        }
        if self.called(name) {
            return last(self);
        }
        self.children.iter().rev().find_map(|child| child.words_of(name))
    }

    fn last_words(&self, x: f32, y: f32) -> Option<usize> {
        if let Some(found) = self.children.iter().rev().find_map(|child| child.last_words(x, y)) {
            return Some(found);
        }
        let ((paragraph, left, top), text) = (self.paragraph.as_ref()?, self.text.as_ref()?);
        let at = paragraph.get_glyph_position_at_coordinate((x - left, y - top));
        Some(self.first + crate::text::byte_of_unit(text, usize::try_from(at.position).unwrap_or_default()))
    }

    /// Which part of what the field called `name` says is laid out, as byte offsets: all of it but for a very long one.
    pub fn part_of(&self, name: &str) -> Option<(usize, usize)> {
        fn last(placed: &Placed) -> Option<(usize, usize)> {
            let own = || placed.text.as_ref().map(|text| (placed.first, placed.first + text.len()));
            placed.children.iter().rev().find_map(last).or_else(own)
        }
        if self.called(name) {
            return last(self);
        }
        self.children.iter().rev().find_map(|child| child.part_of(name))
    }

    fn first_scroll(&self) -> Option<(i32, i32)> {
        self.scrolled.or_else(|| self.children.iter().find_map(Placed::first_scroll))
    }

    /// Draws every ground, every box's own drawing and every node's words, the outside first, on a flat look.
    pub fn paint(&mut self, canvas: &Canvas) {
        self.paint_on(canvas, None);
    }

    /// The boxes of the tree held over the page, and whether anything veils it: what Material's ground is drawn for.
    #[must_use]
    pub fn stands(&self) -> (Vec<Rect>, bool) {
        let mut held = Vec::new();
        let mut veiled = false;
        self.stand(&mut held, &mut veiled);
        (held, veiled)
    }

    fn stand(&self, held: &mut Vec<Rect>, veiled: &mut bool) {
        match self.ground {
            Some(Ground::Over(_)) => held.push(self.bounds),
            Some(Ground::Veil(_)) => *veiled = true,
            Some(Ground::Paper(_)) | None => {}
        }
        for child in &self.children {
            child.stand(held, veiled);
        }
    }

    /// Its words, with what is chosen of them and the caret.
    fn paint_words(&mut self, canvas: &Canvas) {
        if let Some((paragraph, x, y)) = &mut self.paragraph {
            if let Some((boxes, colour)) = &self.chosen {
                for [left, top, width, height] in boxes {
                    crate::grounds::caret(canvas, [*x + left, *y + top, *width, *height], *colour);
                }
            }
            paragraph.paint(canvas, (*x, *y));
            // While something is chosen the caret is not drawn (`BasicTextField`).
            if let Some(([left, top, width, height], colour)) = self.caret.filter(|_| self.chosen.is_none()) {
                crate::grounds::caret(canvas, [*x + left, *y + top, width, height], colour);
            }
        }
    }

    /// Recorded as it is painted, and handed to `through` to draw.
    fn paint_through(&mut self, through: &Through, canvas: &Canvas, tile: Option<&Tile>, part: Option<Partly<'_>>) {
        let r = self.bounds;
        let mut recorder = PictureRecorder::new();
        let own = skia_safe::Rect::from_xywh(r.x as f32, r.y as f32, r.width as f32, r.height as f32);
        // All of it, from what everything in it said.
        self.paint_with(recorder.begin_recording(own, false), tile, part.map(Partly::whole));
        if let Some(picture) = recorder.finish_recording_as_picture(None) {
            (through.retells)(canvas, r, &picture, part.and_then(|part| part.told()?.through.as_deref()));
        }
    }

    /// [`Self::paint`], over `tile` where the look is Material's.
    pub fn paint_on(&mut self, canvas: &Canvas, tile: Option<&Tile>) {
        self.paint_with(canvas, tile, None);
    }

    /// The same, all of it or, of `part`, whatever touches its boxes and nothing else.
    #[allow(clippy::too_many_lines)] // Every step of a chain, in the order Compose draws them.
    pub(crate) fn paint_with(&mut self, canvas: &Canvas, tile: Option<&Tile>, part: Option<Partly<'_>>) {
        if part.is_some_and(|part| !part.touched()) {
            return;
        }
        let told = part.and_then(|part| part.told());
        let Seen::Drawn(shown) = told.map_or_else(|| self.seen(), |told| told.seen) else { return };
        if shown <= 0.0 {
            return;
        }
        if let Some(through) = self.through.take() {
            self.paint_through(&through, canvas, tile, part);
            self.through = Some(through);
            return;
        }
        // Over the whole page: what is inside may be drawn past the box.
        let faded = (shown < 1.0).then(|| canvas.save_layer_alpha_f(None, shown));
        let layered = match told {
            Some(told) => told.layered,
            None => self.layered.as_ref().and_then(|Layered(layer)| layer(self.bounds)),
        };
        let layered = layered.map(|matrix| {
            let saved = canvas.save();
            canvas.concat(&matrix);
            saved
        });
        let scaled = self.scale.map(|s| {
            let saved = canvas.save();
            let r = self.bounds;
            let (cx, cy) = (r.x as f32 + r.width as f32 / 2.0, r.y as f32 + r.height as f32 / 2.0);
            canvas.translate((cx, cy));
            canvas.scale((s, s));
            canvas.translate((-cx, -cy));
            saved
        });
        let leaned = self.layer.as_ref().map(|Layer(place)| {
            let saved = canvas.save();
            if let Some(at) = told.map_or_else(|| place(self.bounds), |told| told.layer.clone()) {
                canvas.concat_44(&at);
            }
            saved
        });
        let turned = self.turned.map(|by| {
            let saved = canvas.save();
            let (cx, cy) = by.stays(self.bounds);
            canvas.translate((cx, cy));
            canvas.rotate(by.degrees, None);
            canvas.scale((by.scale, by.scale));
            canvas.translate((-cx, -cy));
            saved
        });
        let layer = self.alpha.map(|alpha| {
            let r = self.bounds;
            let bounds = skia_safe::Rect::from_xywh(r.x as f32, r.y as f32, r.width as f32, r.height as f32);
            canvas.save_layer_alpha_f(bounds, alpha)
        });
        let own = part.is_none_or(|part| part.own_touched());
        if let Some(ground) = self.ground.filter(|_| own) {
            match part {
                Some(part) => part.ground(canvas, self.bounds, ground, tile),
                None => crate::grounds::ground(canvas, self.bounds, ground, tile),
            }
        }
        if let Some(painter) = self.drawn.as_ref().filter(|_| own) {
            painter.draw_from(canvas, self.bounds, told.and_then(|told| told.said.as_deref()));
        }
        let clipped = self.clip.then(|| {
            let saved = canvas.save();
            let r = self.bounds;
            let out = self.clip_out as f32;
            let bounds =
                skia_safe::Rect::from_xywh(r.x as f32 - out, r.y as f32, r.width as f32 + 2.0 * out, r.height as f32);
            canvas.clip_rect(bounds, ClipOp::Intersect, false);
            saved
        });
        if own {
            self.paint_words(canvas);
        }
        let within = part.map(|part| part.children(self.children.len()));
        let child = |i: usize| within.as_ref().map(|within| within[i]);
        let last = self.children.len();
        // Where the chosen one is drawn instead: before those that stay over it.
        let over = self.over.as_ref().and_then(|Over(chosen, stay)| {
            let chosen = told.map_or_else(|| self.chosen_of(chosen), |told| told.over);
            chosen.map(|at| (at, last.saturating_sub(*stay))).filter(|(at, then)| at < then)
        });
        for i in 0..last {
            if let Some((at, then)) = over {
                if i == then {
                    self.children[at].paint_with(canvas, tile, child(at));
                }
                if i == at {
                    continue;
                }
            }
            self.children[i].paint_with(canvas, tile, child(i));
        }
        if let Some((at, _)) = over.filter(|(_, then)| *then == last) {
            self.children[at].paint_with(canvas, tile, child(at));
        }
        if let Some(saved) = clipped {
            canvas.restore_to_count(saved);
        }
        if let Some(saved) = layer {
            canvas.restore_to_count(saved);
        }
        if let Some(saved) = leaned.or(turned) {
            canvas.restore_to_count(saved);
        }
        if let Some(saved) = scaled {
            canvas.restore_to_count(saved);
        }
        if let Some(saved) = faded.or(layered) {
            canvas.restore_to_count(saved);
        }
    }

    /// The words that end before all of them are said: in three dots, or under the end of their box.
    pub fn cut_words(&self) -> Vec<String> {
        let own = self.paragraph.as_ref().zip(self.text.as_ref()).and_then(|((paragraph, ..), text)| {
            let under = paragraph.height() > self.bounds.height as f32 + 3.0;
            (paragraph.did_exceed_max_lines() || under).then(|| text.clone())
        });
        own.into_iter().chain(self.children.iter().flat_map(Placed::cut_words)).collect()
    }

    /// How it is as `other` is. Every field is named here, so that a new one is not forgotten: one that is drawn is compared, and one that
    /// is read, pressed or found alone is not.
    pub(crate) fn likens(&self, other: &Placed) -> Alike {
        let Placed {
            bounds,
            ground,
            paragraph,
            caret,
            chosen,
            clip,
            clip_out,
            alpha,
            drawn,
            through,
            scale,
            turned,
            layer,
            fade,
            layered,
            over,
            children,
            name: _,
            text: _,
            first: _,
            silent: _,
            reads: _,
            holds_key: _,
            // Its children stand in that order already.
            above: _,
            is: _,
            read: _,
            scrolled: _,
            press: _,
            choosing: _,
            reaches: _,
            ink: _,
        } = self;
        let bits = |v: &Option<f32>| v.map(f32::to_bits);
        // What everything in it is drawn through or cut by, each about its own box.
        let through_it = clip != &other.clip
            || clip_out != &other.clip_out
            || bits(alpha) != bits(&other.alpha)
            || bits(scale) != bits(&other.scale)
            || turned != &other.turned
            || layer.is_some() != other.layer.is_some()
            || layered.is_some() != other.layered.is_some()
            || fade.is_some() != other.fade.is_some()
            || over.as_ref().map(|over| over.1) != other.over.as_ref().map(|over| over.1)
            || children.len() != other.children.len()
            || match (through, &other.through) {
                (Some(one), Some(other)) => !one.is_as(other),
                (one, other) => one.is_some() || other.is_some(),
            };
        let holds = *clip || alpha.is_some() || scale.is_some() || turned.is_some() || through.is_some();
        if through_it || holds && bounds != &other.bounds {
            return Alike::No;
        }
        let words = match (paragraph, &other.paragraph) {
            (Some((one, x, y)), Some((other, z, w))) => {
                Rc::ptr_eq(one, other) && (x.to_bits(), y.to_bits()) == (z.to_bits(), w.to_bits())
            }
            (one, other) => one.is_none() && other.is_none(),
        };
        let paints = match (drawn, &other.drawn) {
            (Some(one), Some(other)) => one.is_as(other),
            (one, other) => one.is_none() && other.is_none(),
        };
        let own = bounds == &other.bounds
            && ground == &other.ground
            && words
            && caret == &other.caret
            && chosen == &other.chosen
            && paints;
        if own { Alike::Yes } else { Alike::Around }
    }

    /// Which of its children `chosen` says is drawn over the others.
    pub(crate) fn chosen_of(&self, chosen: &Chooses) -> Option<usize> {
        let bounds: Vec<Rect> = self.children.iter().map(|child| child.bounds).collect();
        chosen(&bounds)
    }

    /// Where its clip reaches, from `own` (its drawn bounds), `scale` pixels of the page to one of its own.
    pub(crate) fn reach(&self, own: [f32; 4], scale: f32) -> [f32; 4] {
        let out = self.clip_out as f32 * scale;
        [own[0] - out, own[1], own[2] + out, own[3]]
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
#[allow(clippy::too_many_lines)] // One arm a modifier.
fn chain(node: &Node, modifiers: &[Modifier], constraints: Constraints) -> Placed {
    let Some((first, rest)) = modifiers.split_first() else {
        return content(node, constraints);
    };
    match first {
        Modifier::Padding(start, top, end, bottom) => {
            let (start, top, end, bottom) = (*start, *top, *end, *bottom);
            let mut inner = chain(node, rest, constraints.shrunk(start + end, top + bottom));
            let width = constraints.constrain_width(inner.bounds.width + start + end);
            let height = constraints.constrain_height(inner.bounds.height + top + bottom);
            inner.moved(start, top);
            Placed::around(inner, width, height)
        }
        Modifier::Width(width) => sized(node, rest, constraints, Some((*width, *width)), None),
        Modifier::Height(height) => sized(node, rest, constraints, None, Some((*height, *height))),
        Modifier::WidthIn(min, max) => sized(node, rest, constraints, Some((*min, *max)), None),
        Modifier::HeightIn(min, max) => sized(node, rest, constraints, None, Some((*min, *max))),
        Modifier::AspectRatio(ratio) => in_ratio(node, rest, constraints, *ratio),
        Modifier::FillMaxWidth | Modifier::FillMaxHeight | Modifier::FillMaxSize => {
            filled(node, first, rest, constraints)
        }
        Modifier::Named(name) => wrapped(node, rest, constraints, |p| p.name = Some(name.clone())),
        Modifier::Ground(ground) => wrapped(node, rest, constraints, |p| p.ground = Some(*ground)),
        Modifier::Chosen(of) => {
            let mut inner = wrapped(node, rest, constraints, |p| p.choosing = Some(of.clone()));
            inner.mark_chosen(of);
            inner
        }
        Modifier::Clip => wrapped(node, rest, constraints, |p| p.clip = true),
        Modifier::ScrollClip(out) => wrapped(node, rest, constraints, |p| {
            p.clip = true;
            p.clip_out = *out;
        }),
        Modifier::Alpha(alpha) => wrapped(node, rest, constraints, |p| p.alpha = Some(*alpha)),
        Modifier::Draw(painter) => wrapped(node, rest, constraints, |p| p.drawn = Some(painter.clone())),
        Modifier::Through(through) => wrapped(node, rest, constraints, |p| p.through = Some(through.clone())),
        Modifier::Silent => wrapped(node, rest, constraints, |p| p.silent = true),
        Modifier::Says(words) => wrapped(node, rest, constraints, |p| {
            p.reads.push((Property::ContentDescription, words.clone()));
            p.silent = true;
        }),
        Modifier::Describes(words) => {
            wrapped(node, rest, constraints, |p| p.reads.push((Property::ContentDescription, words.clone())))
        }
        Modifier::WordsOver => wrapped(node, rest, constraints, Placed::read_over),
        Modifier::Editable(value) => {
            wrapped(node, rest, constraints, |p| p.reads.push((Property::EditableText, value.clone())))
        }
        Modifier::HoldsKey(words) if words.is_empty() => chain(node, rest, constraints),
        Modifier::HoldsKey(words) => wrapped(node, rest, constraints, |p| p.holds_key = Some(words.clone())),
        Modifier::Layered(layer) => wrapped(node, rest, constraints, |p| p.layered = Some(layer.clone())),
        Modifier::Over(over) => {
            let mut inner = chain(node, rest, constraints);
            inner.over = Some(over.clone());
            inner
        }
        Modifier::Scale(s) => wrapped(node, rest, constraints, |p| p.scale = Some(*s)),
        Modifier::Turned(by) => wrapped(node, rest, constraints, |p| p.turned = Some(*by)),
        Modifier::Read(at) => wrapped(node, rest, constraints, |p| p.read = Some(*at)),
        Modifier::Is(is) => wrapped(node, rest, constraints, |p| p.is = Some(is.clone())),
        Modifier::Above(above) => wrapped(node, rest, constraints, |p| p.above = *above),
        Modifier::Fade(fade) => wrapped(node, rest, constraints, |p| p.fade = Some(fade.clone())),
        Modifier::Layer(layer) => wrapped(node, rest, constraints, |p| p.layer = Some(layer.clone())),
        Modifier::Press(press) => wrapped(node, rest, constraints, |p| {
            if !press.shows_words
                && let Some(label) = &press.label
            {
                p.reads.push((Property::ContentDescription, label.clone()));
            }
            p.press = Some(press.clone());
        }),
        Modifier::VerticalScroll(out) => {
            // `ScrollingLayoutNode`: the child measured with no most height, the box held within what came in.
            let inner = chain(node, rest, Constraints { max_height: INFINITY, ..constraints });
            let width = constraints.constrain_width(inner.bounds.width);
            let height = constraints.constrain_height(inner.bounds.height);
            Placed { clip: true, clip_out: *out, ..Placed::around(inner, width, height) }
        }
        Modifier::VerticalScrolled(out, by) => {
            let mut inner = chain(node, rest, Constraints { max_height: INFINITY, ..constraints });
            let width = constraints.constrain_width(inner.bounds.width);
            let height = constraints.constrain_height(inner.bounds.height);
            let most = (inner.bounds.height - height).max(0);
            let by = (*by).clamp(0, most);
            inner.moved(0, -by);
            Placed { clip: true, clip_out: *out, scrolled: Some((by, most)), ..Placed::around(inner, width, height) }
        }
        Modifier::HorizontalScrolled(by) => {
            let mut inner = chain(node, rest, Constraints { max_width: INFINITY, ..constraints });
            let width = constraints.constrain_width(inner.bounds.width);
            let height = constraints.constrain_height(inner.bounds.height);
            let most = (inner.bounds.width - width).max(0);
            let by = (*by).clamp(0, most);
            inner.moved(-by, 0);
            Placed { clip: true, scrolled: Some((by, most)), ..Placed::around(inner, width, height) }
        }
        Modifier::Unbounded => {
            let inner = chain(node, rest, Constraints { min_width: 0, max_width: INFINITY, ..constraints });
            let width = constraints.constrain_width(inner.bounds.width);
            let height = constraints.constrain_height(inner.bounds.height);
            Placed::around(inner, width, height)
        }
        Modifier::FlushStart(pad) => {
            let max_width =
                if constraints.max_width == INFINITY { INFINITY } else { constraints.max_width.saturating_add(*pad) };
            let mut inner = chain(node, rest, Constraints { max_width, ..constraints });
            let (asked, height) = ((inner.bounds.width - pad).max(0), inner.bounds.height);
            // Narrower than it may be, it is read as wide as that and stands about the middle of it, as every `Placeable` does.
            let width = asked.max(constraints.min_width);
            inner.moved((width - asked) / 2 - pad, 0);
            Placed::around(inner, width, height)
        }
    }
}

/// What is inside as wide, as tall or as big as it may be, by which `fill` it is.
fn filled(node: &Node, fill: &Modifier, rest: &[Modifier], constraints: Constraints) -> Placed {
    let mut c = constraints;
    if *fill != Modifier::FillMaxHeight && c.max_width != INFINITY {
        c.min_width = c.max_width;
    }
    if *fill != Modifier::FillMaxWidth && c.max_height != INFINITY {
        c.min_height = c.max_height;
    }
    let inner = chain(node, rest, c);
    let (w, h) = (inner.bounds.width, inner.bounds.height);
    Placed::around(inner, w, h)
}

/// A box the size of what is inside it, with `then` setting what it adds.
fn wrapped(node: &Node, rest: &[Modifier], constraints: Constraints, then: impl FnOnce(&mut Placed)) -> Placed {
    let inner = chain(node, rest, constraints);
    let (w, h) = (inner.bounds.width, inner.bounds.height);
    let mut placed = Placed::around(inner, w, h);
    then(&mut placed);
    placed
}

/// `aspectRatio(ratio)`: what is inside at exactly the size found. As a `Placeable` it is read as big as it may be, and what
/// is bigger than that placed about its middle.
fn in_ratio(node: &Node, rest: &[Modifier], constraints: Constraints, ratio: f32) -> Placed {
    let Some((w, h)) = aspect(constraints, ratio) else { return chain(node, rest, constraints) };
    let mut inner = chain(node, rest, Constraints { min_width: w, max_width: w, min_height: h, max_height: h });
    let (width, height) = (constraints.constrain_width(w), constraints.constrain_height(h));
    inner.moved((width - w) / 2, (height - h) / 2);
    Placed::around(inner, width, height)
}

/// `AspectRatioNode.findSize`, its width asked first: the first of the four sides' sizes that fits what comes in, else the
/// first there is; none when every side is open or nothing.
fn aspect(c: Constraints, ratio: f32) -> Option<(i32, i32)> {
    let across = |w: i32| (w != INFINITY).then(|| (w, kotlin_round(w as f32 / ratio))).filter(|(_, h)| *h > 0);
    let down = |h: i32| (h != INFINITY).then(|| (kotlin_round(h as f32 * ratio), h)).filter(|(w, _)| *w > 0);
    let sizes = [across(c.max_width), down(c.max_height), across(c.min_width), down(c.min_height)];
    let fits = |(w, h): &(i32, i32)| c.constrain_width(*w) == *w && c.constrain_height(*h) == *h;
    sizes.iter().flatten().find(|size| fits(size)).or_else(|| sizes.iter().flatten().next()).copied()
}

/// `SizeNode` with `enforceIncoming`: the size asked for, held within what comes in; a side it does not size is left as
/// it came in.
fn sized(
    node: &Node,
    rest: &[Modifier],
    constraints: Constraints,
    width: Option<(i32, i32)>,
    height: Option<(i32, i32)>,
) -> Placed {
    let target = |asked: Option<(i32, i32)>, least: i32, most: i32| match asked {
        None => (least, most),
        Some((min, max)) => {
            let max = max.max(0);
            let min = min.min(max).max(0);
            let held = |v: i32| v.clamp(least, most.max(least));
            (held(min), held(max))
        }
    };
    let (min_width, max_width) = target(width, constraints.min_width, constraints.max_width);
    let (min_height, max_height) = target(height, constraints.min_height, constraints.max_height);
    let inner = chain(node, rest, Constraints { min_width, max_width, min_height, max_height });
    let (w, h) = (inner.bounds.width, inner.bounds.height);
    Placed::around(inner, w, h)
}

/// The node itself, inside its modifiers.
fn content(node: &Node, constraints: Constraints) -> Placed {
    let mut placed = laid(node, constraints);
    if placed.children.iter().any(|child| child.above != 0) {
        placed.children.sort_by_key(|child| child.above);
    }
    placed
}

fn laid(node: &Node, constraints: Constraints) -> Placed {
    match &node.kind {
        Kind::Space => Placed::leaf(constraints.min_width, constraints.min_height),
        Kind::Place { at } => {
            let loose = Constraints::up_to(INFINITY, INFINITY);
            let mut placed: Vec<Placed> = node.children.iter().map(|child| measure(child, loose)).collect();
            for (child, (x, y)) in placed.iter_mut().zip(at) {
                child.moved(*x, *y);
            }
            Placed { children: placed, ..Placed::leaf(constraints.min_width, constraints.min_height) }
        }
        Kind::Text(words) => text(words, &node.children, constraints),
        Kind::Stack { align } => stack(&node.children, *align, constraints),
        Kind::Row { space, across, along } => line(&node.children, (*space, *along), *across, constraints, true),
        Kind::Column { space, across, along } => line(&node.children, (*space, *along), *across, constraints, false),
        Kind::Flow { space, along, lines, across } => {
            flow(&node.children, (*space, *along), (*lines, *across), constraints)
        }
        Kind::Build { align, build } => stack(&[build(constraints)], *align, constraints),
    }
}

/// `FlowRow`: each child as big as it asks within the width, a new line begun where the next does not fit, and each line
/// arranged along the whole width.
fn flow(
    children: &[Node],
    (space, along): (i32, Along),
    (between, across): (i32, Bias),
    constraints: Constraints,
) -> Placed {
    let loose = constraints.loose();
    let mut rows: Vec<Vec<Placed>> = vec![Vec::new()];
    let mut used = 0i32;
    for child in children {
        let placed = measure(child, loose);
        let row = rows.last_mut().expect("a line");
        let wanted = if row.is_empty() { placed.bounds.width } else { used + space + placed.bounds.width };
        if !row.is_empty() && constraints.max_width != INFINITY && wanted > constraints.max_width {
            used = placed.bounds.width;
            rows.push(vec![placed]);
        } else {
            used = wanted;
            row.push(placed);
        }
    }
    rows.retain(|row| !row.is_empty());
    let taken =
        |row: &Vec<Placed>| row.iter().map(|p| p.bounds.width).sum::<i32>() + space * (row.len() as i32 - 1).max(0);
    let width = constraints.constrain_width(rows.iter().map(taken).max().unwrap_or(0));
    let mut top = 0;
    let mut out = Vec::new();
    for (i, mut row) in rows.into_iter().enumerate() {
        if i > 0 {
            top += between;
        }
        let tall = row.iter().map(|p| p.bounds.height).max().unwrap_or(0);
        let widths: Vec<i32> = row.iter().map(|p| p.bounds.width).collect();
        for (child, x) in row.iter_mut().zip(arranged(&widths, space, width, along)) {
            child.moved(x, top + across.place(child.bounds.height, tall));
        }
        top += tall;
        out.append(&mut row);
    }
    Placed { children: out, ..Placed::leaf(width, constraints.constrain_height(top)) }
}

/// Words set within what comes in, as wide as they ask; smaller, down to their least, where that keeps them whole.
fn set(words: &Words, constraints: Constraints) -> Set {
    let own = set_at(words, constraints);
    let cut = |set: &Set| set.paragraph.did_exceed_max_lines() || set.tall > constraints.max_height;
    let may = words.max_lines.is_some() && !words.field && words.spans.is_empty();
    let Some(least) = words.least.filter(|least| may && *least < words.density && cut(&own)) else { return own };
    let at = |density: f32| set_at(&Words { density, ..words.clone() }, constraints);
    let mut whole = at(least);
    if cut(&whole) {
        return own;
    }
    let (mut from, mut to) = (least, words.density);
    for _ in 0..4 {
        let half = f32::midpoint(from, to);
        let set = at(half);
        if cut(&set) {
            to = half;
        } else {
            (from, whole) = (half, set);
        }
    }
    whole
}

/// The same at their own size.
fn set_at(words: &Words, constraints: Constraints) -> Set {
    let mut paragraph = words.paragraph();
    paragraph.layout(f32::INFINITY);
    let width = if constraints.min_width == constraints.max_width {
        constraints.max_width
    } else {
        (crate::text::asked(&paragraph) as i32).clamp(constraints.min_width, constraints.max_width.max(0))
    };
    // A field of one line is as long as its words, and shows the part its caret is in (`BasicTextField`, `singleLine`).
    let line = words.field && words.max_lines == Some(1);
    let asked = crate::text::asked(&paragraph);
    let laid =
        if line && asked > width as f32 { asked + (crate::text::CARET * words.density).ceil() } else { width as f32 };
    paragraph.layout(laid);
    let mut tall = words.tall(&paragraph);
    // Words that may be cut end in an ellipsis on the last line there is height for, as they do on the last they may have.
    if words.max_lines.is_some_and(|most| most > 1) && tall > constraints.max_height {
        let mut below = 0.0;
        let lines = paragraph.get_line_metrics().iter().map(|line| line.height as f32).collect::<Vec<_>>();
        let fits = lines.iter().take_while(|line| {
            below += **line;
            below <= constraints.max_height as f32
        });
        paragraph = Words { max_lines: Some(fits.count().max(1)), ..words.clone() }.paragraph();
        paragraph.layout(width as f32);
        tall = words.tall(&paragraph);
    }
    Set { paragraph: Rc::new(paragraph), laid, width, tall, ink: Ink::default() }
}

/// `BasicText`: laid out at the words' intrinsic width rounded up and held within the constraints, or at the fixed
/// width they give; its size the paragraph's, rounded up and held within them, and cut there where there is no room for all
/// of it. Words that end in an ellipsis end at the last whole line there is room for.
fn text(words: &Words, held: &[Node], constraints: Constraints) -> Placed {
    let set = match Key::of(words, constraints) {
        Some(key) => words.fonts.sets().of(key, || set(words, constraints)),
        None => set(words, constraints),
    };
    let Set { paragraph, laid, width, tall, ink } = set;
    let line = words.field && words.max_lines == Some(1);
    let size_w = constraints.constrain_width(if line { width } else { paragraph.max_width().ceil() as i32 });
    let size_h = constraints.constrain_height(tall);
    // What stands in the lines, each in its room (`InlineTextContent`): no larger than that, and on whole pixels.
    let rooms = if held.is_empty() { Vec::new() } else { paragraph.get_rects_for_placeholders() };
    let held = held.iter().zip(rooms).map(|(node, room)| {
        let room = room.rect;
        let mut placed = measure(node, Constraints::up_to(room.width().floor() as i32, room.height().floor() as i32));
        placed.moved(kotlin_round(room.left), kotlin_round(room.top));
        placed
    });
    let children = words.links(&paragraph).into_iter().map(|(press, [left, top, right, bottom])| {
        let (x, y) = (left.floor() as i32, top.floor() as i32);
        let mut pressed = Placed::leaf(right.ceil() as i32 - x, bottom.ceil() as i32 - y);
        pressed.press = Some(press.clone());
        pressed.moved(x, y);
        pressed
    });
    let caret = crate::text::caret(words, &paragraph);
    let past = caret
        .filter(|_| laid > size_w as f32)
        .map_or(0.0, |([left, _, thick, _], _)| (left + thick - size_w as f32).max(0.0));
    Placed {
        children: children.chain(held).collect(),
        caret,
        chosen: crate::text::chosen(words, &paragraph),
        clip: tall > size_h || laid > size_w as f32,
        ink: Some(ink),
        paragraph: Some((paragraph, words.nudge() - past, 0.0)),
        text: Some(words.said()),
        first: words.first as usize,
        ..Placed::leaf(size_w, size_h)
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
    Placed { children: placed, ..Placed::leaf(width, height) }
}

/// `RowColumnMeasurePolicy`: the children without a weight measured first with what is left, then the weighted ones sharing
/// the rest, `space` apart and placed along the main axis as `along` says.
fn line(children: &[Node], (space, along): (i32, Along), across: Bias, constraints: Constraints, row: bool) -> Placed {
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
    // What the children without a weight take, each with the room after it, which is cut where there is less.
    let mut fixed = 0i32;
    let mut after = 0i32;
    let mut weights = 0.0f32;
    let mut weighted = 0i32;
    for (i, child) in children.iter().enumerate() {
        if let Some(w) = child.weight {
            weights += w.weight;
            weighted += 1;
            continue;
        }
        let left = if main_max == INFINITY { INFINITY } else { main_max - fixed };
        let p = measure(child, child_constraints(left.max(0), 0));
        after = if main_max == INFINITY { space } else { space.min((left - main_of(&p)).max(0)) };
        fixed += main_of(&p) + after;
        placed[i] = Some(p);
    }
    if weighted == 0 {
        fixed -= after;
    } else {
        let gaps = space * (weighted - 1);
        let target = if main_max == INFINITY { main_min } else { main_max };
        let room = (target - fixed - gaps).max(0);
        let unit = room as f32 / weights;
        let shares: i32 = children.iter().filter_map(|c| c.weight).map(|w| kotlin_round(w.weight * unit)).sum();
        let mut remainder = room - shares;
        let mut taken = gaps;
        for (i, child) in children.iter().enumerate() {
            let Some(w) = child.weight else { continue };
            // What rounding left over goes a pixel at a time to the first weighted children.
            let step = remainder.signum();
            remainder -= step;
            let share = (kotlin_round(w.weight * unit) + step).max(0);
            let p = measure(child, child_constraints(share, if w.fill { share } else { 0 }));
            taken += main_of(&p);
            placed[i] = Some(p);
        }
        fixed += if main_max == INFINITY { taken } else { taken.clamp(0, (main_max - fixed).max(0)) };
    }
    let mut placed: Vec<Placed> = placed.into_iter().map(|p| p.expect("every child measured")).collect();
    let main = fixed.max(main_min);
    let cross_content = placed.iter().map(cross_of).max().unwrap_or(0);
    let (width, height) = if row {
        (constraints.constrain_width(main), constraints.constrain_height(cross_content))
    } else {
        (constraints.constrain_width(cross_content), constraints.constrain_height(main))
    };
    let cross = if row { height } else { width };
    let sizes: Vec<i32> = placed.iter().map(main_of).collect();
    for (child, at) in placed.iter_mut().zip(arranged(&sizes, space, main, along)) {
        let across_at = across.place(cross_of(child), cross);
        if row {
            child.moved(at, across_at);
        } else {
            child.moved(across_at, at);
        }
    }
    Placed { children: placed, ..Placed::leaf(width, height) }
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
    fn a_row_with_no_room_left_cuts_the_room_between_and_what_comes_after() {
        // `RowColumnMeasurePolicy`: the first takes all there is, and the second stands at the end with nothing.
        let row = Node::row(8, Bias::START, vec![boxed(100, 5), boxed(20, 5)]);
        let placed = measure(&row, Constraints::up_to(60, 10));
        assert_eq!(placed.bounds.width, 60);
        assert_eq!(
            placed.children.iter().map(|c| (c.bounds.x, c.bounds.width)).collect::<Vec<_>>(),
            [(0, 60), (60, 0)]
        );
        // Room for four of the eight between them, and none for the second.
        let row = Node::row(8, Bias::START, vec![boxed(56, 5), boxed(20, 5)]);
        let placed = measure(&row, Constraints::up_to(60, 10));
        assert_eq!(
            placed.children.iter().map(|c| (c.bounds.x, c.bounds.width)).collect::<Vec<_>>(),
            [(0, 56), (60, 0)]
        );
        // A weighted child has what the others and the room after each leave it.
        let row = Node::row(8, Bias::START, vec![Node::space().weighted(1.0, true), boxed(20, 5), boxed(10, 5)]);
        let placed = measure(&row, Constraints::up_to(60, 10));
        assert_eq!(
            placed.children.iter().map(|c| (c.bounds.x, c.bounds.width)).collect::<Vec<_>>(),
            [(0, 14), (22, 20), (50, 10)]
        );
    }

    #[test]
    fn a_ratio_fits_what_comes_in_and_stands_past_it_when_it_cannot() {
        let sized = |width: i32, room: (i32, i32)| {
            let node = Node::space().with(Modifier::Width(width)).with(Modifier::AspectRatio(59.0 / 86.0));
            let node = node.with(Modifier::Named("box".to_string()));
            let placed = measure(&node, Constraints::up_to(room.0, room.1));
            let mut named = Vec::new();
            placed.named(&mut named);
            let Rect { x, y, width, height } = named[0].1;
            ((placed.bounds.width, placed.bounds.height), (x, y, width, height))
        };
        assert_eq!(sized(82, (500, 500)), ((82, 120), (0, 0, 82, 120)));
        // A pixel short, the height gives and its width is still the one asked for.
        assert_eq!(sized(82, (500, 119)), ((82, 119), (0, 0, 82, 119)));
        // Shorter, no height gives that width: it is as high as it wants, about the middle of what it has.
        assert_eq!(sized(82, (500, 118)), ((82, 118), (0, -1, 82, 120)));
        assert_eq!(sized(82, (500, 100)), ((82, 100), (0, -10, 82, 120)));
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
        let stack = Node::stack((Bias::CENTER, Bias::CENTER), vec![boxed(5, 5).named("child")])
            .with(Modifier::Width(10))
            .with(Modifier::Height(10));
        let mut named = Vec::new();
        measure(&stack, Constraints::up_to(100, 100)).named(&mut named);
        // (10 - 5) / 2 = 2.5 rounds up to 3.
        assert_eq!(named[0].1, Rect { x: 3, y: 3, width: 5, height: 5 });
    }

    #[test]
    fn weights_share_what_is_left() {
        let row = Node::row(
            0,
            Bias::START,
            vec![
                boxed(10, 1),
                Node::space().weighted(1.0, true).named("one"),
                Node::space().weighted(2.0, true).named("two"),
            ],
        );
        let mut named = Vec::new();
        measure(&row.with(Modifier::Width(100)), Constraints::up_to(100, 10)).named(&mut named);
        let widths: Vec<i32> = named.iter().map(|(_, r)| r.width).collect();
        assert_eq!(widths, [30, 60]);
    }

    #[test]
    fn a_place_puts_each_child_where_it_is_told_and_a_clip_cuts_what_is_read() {
        let cell = |name: &str| boxed(10, 10).with(Modifier::Describes(name.into()));
        let node = Node::place(vec![(0, 0), (15, 5), (40, 40)], vec![cell("a"), cell("b"), cell("c")])
            .with(Modifier::Width(20))
            .with(Modifier::Height(20))
            .outside(vec![Modifier::Clip]);
        let placed = measure(&node, Constraints::up_to(100, 100));
        assert_eq!((placed.bounds.width, placed.bounds.height), (20, 20));
        let read: Vec<(String, Rect)> = placed.readings().into_iter().map(|r| (r.value, r.bounds)).collect();
        assert_eq!(
            read,
            [
                ("a".to_string(), Rect { x: 0, y: 0, width: 10, height: 10 }),
                ("b".to_string(), Rect { x: 15, y: 5, width: 5, height: 10 }),
                // Wholly outside the clip: the empty rectangle at the origin, as Compose's semantics say it.
                ("c".to_string(), Rect::default()),
            ]
        );
    }

    #[test]
    fn a_silent_box_reads_nothing_inside_and_one_that_says_reads_its_own_words() {
        let inner = boxed(4, 4).with(Modifier::Describes("inside".into()));
        let silent = Node::stack((Bias::START, Bias::START), vec![inner]).with(Modifier::Silent);
        assert!(measure(&silent, Constraints::up_to(10, 10)).readings().is_empty());
        let inner = boxed(4, 4).with(Modifier::Describes("inside".into()));
        let says = Node::stack((Bias::START, Bias::START), vec![inner]).with(Modifier::Says("whole".into()));
        let read = measure(&says, Constraints::up_to(10, 10)).readings();
        assert_eq!(read.len(), 1);
        assert_eq!((read[0].property, read[0].value.as_str()), (Property::ContentDescription, "whole"));
    }

    fn lefts(placed: &Placed) -> Vec<(i32, i32)> {
        placed.children.iter().map(|c| (c.bounds.x, c.bounds.y)).collect()
    }

    #[test]
    fn a_row_or_a_column_stands_together_in_the_room_it_is_given() {
        let row = Node::row_along(4, Along::At(Bias::CENTER), Bias::START, vec![boxed(10, 1), boxed(10, 1)]);
        let wide = Constraints { min_width: 51, max_width: 51, min_height: 0, max_height: 9 };
        // 51 less 24 is 27 of room, half of it 13.5, which rounds up.
        assert_eq!(lefts(&measure(&row, wide)), [(14, 0), (28, 0)]);
        let column = Node::column_along(0, Along::Between, Bias::START, vec![boxed(1, 10), boxed(1, 10), boxed(1, 10)]);
        let tall = Constraints { min_width: 0, max_width: 9, min_height: 45, max_height: 45 };
        // 15 of room between three: 7.5 each, the second at 17.5 and the third at 35.
        assert_eq!(lefts(&measure(&column, tall)), [(0, 0), (0, 18), (0, 35)]);
        let full = Node::column_along(4, Along::At(Bias::CENTER), Bias::START, vec![boxed(1, 30), boxed(1, 30)]);
        assert_eq!(lefts(&measure(&full, tall)), [(0, 0), (0, 34)], "no room: from the top");
    }

    #[test]
    fn a_flow_goes_on_to_another_line_and_arranges_each() {
        let three = || vec![boxed(40, 10), boxed(40, 20), boxed(40, 10)];
        let wide = Constraints { min_width: 200, max_width: 200, min_height: 0, max_height: 500 };
        let between = measure(&Node::flow(0, Along::Between, 6, three()), wide);
        assert_eq!((lefts(&between), between.bounds.height), (vec![(0, 5), (80, 0), (160, 5)], 20));
        let narrow = Constraints { min_width: 100, max_width: 100, min_height: 0, max_height: 500 };
        let ended = measure(&Node::flow(8, Along::At(Bias::END), 6, three()), narrow);
        assert_eq!((lefts(&ended), ended.bounds.height), (vec![(12, 5), (60, 0), (60, 26)], 36));
    }

    #[test]
    fn a_built_box_is_told_what_it_may_be_and_a_flush_control_reaches_past_its_edge() {
        let node = Node::build((Bias::END, Bias::CENTER), |c| boxed(c.max_width / 4, c.max_height / 2).named("built"));
        let mut named = Vec::new();
        measure(&node.with(Modifier::FillMaxSize), Constraints::up_to(100, 40)).named(&mut named);
        assert_eq!(named[0].1, Rect { x: 75, y: 10, width: 25, height: 20 });
        let flush = Node::row(
            0,
            Bias::START,
            vec![boxed(30, 10).named("flush").outside(vec![Modifier::FlushStart(8)]), boxed(5, 5).named("next")],
        );
        let mut named = Vec::new();
        measure(&flush, Constraints::up_to(100, 100)).named(&mut named);
        assert_eq!((named[0].1.x, named[0].1.width, named[1].1.x), (-8, 30, 22));
    }

    #[test]
    fn a_scrolled_box_stops_at_its_ends_and_says_how_far_it_may_go() {
        let at = |by: i32| {
            let tall = Node::column(0, Bias::START, vec![boxed(10, 30).named("one"), boxed(10, 30).named("two")]);
            let node = tall
                .with(Modifier::VerticalScrolled(0, by))
                .outside(vec![Modifier::Named("list".into()), Modifier::Height(40)]);
            let placed = measure(&node, Constraints::up_to(100, 100));
            let mut named = Vec::new();
            placed.named(&mut named);
            (placed.scroll("list"), named[2].1.y)
        };
        assert_eq!(at(0), (Some((0, 20)), 30));
        assert_eq!(at(12), (Some((12, 20)), 18));
        assert_eq!(at(99), (Some((20, 20)), 10));
        assert_eq!(at(-5), (Some((0, 20)), 30));
    }

    #[test]
    fn a_line_wider_than_its_box_is_cut_to_it_and_moves_along_to_its_end() {
        let at = |by: i32| {
            let line = Node::row(0, Bias::START, vec![boxed(30, 10).named("one"), boxed(30, 10).named("two")]);
            let node = line.with(Modifier::HorizontalScrolled(by)).outside(vec![Modifier::Named("line".into())]);
            let placed = measure(&node, Constraints::up_to(40, 100));
            let mut named = Vec::new();
            placed.named(&mut named);
            (placed.bounds.width, placed.scroll("line"), named[2].1.x, placed.targets("two")[0].1[2] as i32)
        };
        assert_eq!(at(0), (40, Some((0, 20)), 30, 40));
        assert_eq!(at(12), (40, Some((12, 20)), 18, 40));
        assert_eq!(at(99), (40, Some((20, 20)), 10, 40));
    }

    #[test]
    fn a_name_is_the_box_where_it_stands_in_the_chain() {
        let node = boxed(10, 10).outside(vec![
            Modifier::Named("outer".into()),
            Modifier::Padding(4, 4, 4, 4),
            Modifier::Named("inner".into()),
        ]);
        let mut named = Vec::new();
        measure(&node, Constraints::up_to(100, 100)).named(&mut named);
        assert_eq!(named[0], ("outer".to_string(), Rect { x: 0, y: 0, width: 18, height: 18 }));
        assert_eq!(named[1], ("inner".to_string(), Rect { x: 4, y: 4, width: 10, height: 10 }));
    }

    #[test]
    fn a_vertical_scroll_lays_out_what_is_inside_whole_and_shows_its_top() {
        let tall = Node::column(0, Bias::START, vec![boxed(10, 30).named("one"), boxed(10, 30).named("two")]);
        let node = tall.with(Modifier::VerticalScroll(0)).outside(vec![Modifier::Height(40)]);
        let placed = measure(&node, Constraints::up_to(100, 100));
        assert_eq!(placed.bounds.height, 40);
        let mut named = Vec::new();
        placed.named(&mut named);
        // The second box laid out whole below the first, and shown only as far as the box reaches.
        assert_eq!(named[1].1, Rect { x: 0, y: 30, width: 10, height: 10 });
    }

    #[test]
    fn a_pointer_hits_the_box_painted_last_within_its_clip() {
        let cell = |name: &str| boxed(10, 10).named(name);
        // Two boxes overlapping at (5..10, 5..10); the second is painted over the first. A third outside the clip.
        let node = Node::place(vec![(0, 0), (5, 5), (30, 0)], vec![cell("t:a"), cell("t:b"), cell("t:c")])
            .with(Modifier::Width(20))
            .with(Modifier::Height(20))
            .outside(vec![Modifier::Clip, Modifier::Named("other".into())]);
        let placed = measure(&node, Constraints::up_to(100, 100));
        assert_eq!(placed.hit("t:", 2.0, 2.0).as_deref(), Some("t:a"));
        assert_eq!(placed.hit("t:", 7.0, 7.0).as_deref(), Some("t:b"));
        // The right edge is out; a box clipped away is never hit.
        assert_eq!(placed.hit("t:", 15.0, 7.0).as_deref(), None);
        assert_eq!(placed.hit("t:", 32.0, 2.0).as_deref(), None);
        assert_eq!(placed.hit("other", 32.0, 2.0).as_deref(), None);
        assert_eq!(placed.targets("t:").len(), 3);
    }

    #[test]
    fn a_scaled_layer_is_read_where_it_is_drawn_and_laid_out_at_its_own_size() {
        // A box 100 square at (10, 10), drawn 1.05 times its size about its middle: 2.5 out each way.
        let inner = Node::space().outside(vec![Modifier::FillMaxSize, Modifier::Describes("drawn".into())]);
        let layer = Node::stack((Bias::START, Bias::START), vec![inner]).outside(vec![
            Modifier::Width(100),
            Modifier::Height(100),
            Modifier::Describes("laid".into()),
            Modifier::Scale(1.05),
        ]);
        let node = Node::stack((Bias::START, Bias::START), vec![layer]).with(Modifier::Padding(10, 10, 0, 0));
        let placed = measure(&node, Constraints::up_to(200, 200));
        assert_eq!((placed.bounds.width, placed.bounds.height), (110, 110));
        let read = placed.readings();
        assert_eq!(read[0].bounds, Rect { x: 10, y: 10, width: 100, height: 100 });
        let drawn = read[1].exact;
        for (v, want) in drawn.iter().zip([7.5, 7.5, 112.5, 112.5]) {
            assert!((v - want).abs() < 1e-3, "{drawn:?}");
        }
        assert_eq!(read[1].bounds, Rect { x: 7, y: 7, width: 106, height: 106 });
    }

    #[test]
    fn a_turned_layer_is_read_pressed_and_named_where_it_is_drawn() {
        // A card 40 by 60 at (30, 20), lying across: 60 by 40 about the same middle, its top left corner at the top right.
        let corner =
            || Node::space().outside(vec![Modifier::Width(10), Modifier::Height(6), Modifier::Named("corner".into())]);
        let press = || {
            Node::space().outside(vec![Modifier::Width(40), Modifier::Height(6), Modifier::Press(Press::new("top"))])
        };
        let card = |by: Turned| {
            let inside = Node::stack((Bias::START, Bias::START), vec![press(), corner()]);
            let sides =
                vec![Modifier::Width(40), Modifier::Height(60), Modifier::Turned(by), Modifier::Named("card".into())];
            measure(&Node::place(vec![(30, 20)], vec![inside.outside(sides)]), Constraints::fixed(200, 200))
        };
        let near = |placed: &Placed, name: &str, want: [f32; 4]| {
            let at = placed.whole(name).expect("it is there");
            assert!(at.iter().zip(want).all(|(v, w)| (v - w).abs() < 1e-3), "{name}: {at:?}");
        };
        let across = card(Turned::by(90.0));
        near(&across, "card", [20.0, 30.0, 80.0, 70.0]);
        near(&across, "corner", [74.0, 30.0, 80.0, 40.0]);
        // Every one that begins so is found in one walk where each is by its own name.
        let named = |prefix: &str| across.wholes(prefix);
        assert_eq!(named("c").iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["card", "corner"]);
        assert!(named("c").iter().all(|(name, r)| across.whole(name) == Some(*r)) && named("corners").is_empty());
        assert_eq!(across.pressed(77.0, 65.0).map(|(press, _)| press.name.as_str()), Some("top"));
        assert!(across.pressed(35.0, 22.0).is_none(), "nothing is where it was laid");
        near(&card(Turned::by(180.0)), "corner", [60.0, 74.0, 70.0, 80.0]);
        // Half its size about its bottom right corner.
        let small = card(Turned { degrees: 0.0, scale: 0.5, about: (1.0, 1.0) });
        near(&small, "card", [50.0, 50.0, 70.0, 80.0]);
    }
}
