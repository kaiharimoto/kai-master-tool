//! A picture framed (`PictureDetailDialog.kt`): a detail of it chosen in its own space, kept as a crop and never as another file;
//! and the whole of it shown first, its detail on a click.

use std::rc::Rc;
use std::sync::Arc;

use neue_core::present::edit::present_edits;
use neue_core::present::picture_detail;
use neue_core::present::present_model::{Element, Presentation, Slide};
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node, Painter, Rect as Bounds};
use neue_kit::press::Press;
use skia_safe::{Canvas, Image};

use crate::present::holder::Presentations;
use crate::present::marks;
use crate::shell::{After, App, Dialog, GRIP, Grip};

const WHOLE: &str = "present:frame:whole";
const REVEAL: &str = "present:frame:reveal";
const CANCEL: &str = "present:frame:cancel";
const APPLY: &str = "present:frame:apply";
const FULL: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
/// The most it stands high, and how near a corner a press takes it, in dp.
const HIGH: f32 = 355.0;
const REACH: f32 = 22.0;

struct Frame {
    p: Arc<Presentation>,
    slide: Slide,
    id: String,
    /// The picture's file.
    media: String,
    crop: [f32; 4],
    reveal: bool,
    /// Whether it may be shown whole first.
    may_reveal: bool,
    /// The corner that stays while another is dragged, the crop before it, and how large the picture stood.
    hold: Option<((f32, f32), [f32; 4])>,
    /// How large the picture is drawn, in pixels, as it was last laid out.
    size: std::cell::Cell<(f32, f32)>,
}

/// Opens it for the picture `id` of the slide in view.
pub(super) fn open(app: &mut App, id: &str) {
    let of = |present: &Presentations| {
        let (p, slide) = (present.open()?.clone(), present.slide()?.clone());
        let e = slide.element(id).filter(|e| e.kind == Element::IMAGE)?;
        let media = e.media.clone()?;
        let pair = picture_detail::pair(&slide, e);
        let shown = pair.as_ref().map_or(e, |pair| &pair.last);
        let crop = <[f32; 4]>::try_from(shown.crop.clone()).ok().filter(|crop| picture_detail::valid(crop));
        let may_reveal = pair.is_some() || e.animations.is_empty() && e.group.is_none();
        Some(Frame {
            id: id.to_string(),
            media,
            crop: crop.unwrap_or(FULL),
            reveal: pair.is_some(),
            may_reveal,
            hold: None,
            size: std::cell::Cell::default(),
            p,
            slide,
        })
    };
    if let Some(frame) = app.held::<Presentations>().and_then(of) {
        app.open_dialog(frame);
    }
}

impl Frame {
    /// Whether it is a detail and not the whole.
    fn chosen(&self) -> bool {
        picture_detail::valid(&self.crop) && self.crop.map(f32::to_bits) != FULL.map(f32::to_bits)
    }

    fn picture(&self, app: &App) -> Option<Image> {
        app.held::<Presentations>()?.picture(&self.media)
    }

    fn apply(&self, app: &mut App) {
        let crop = if self.chosen() { &self.crop[..] } else { &[] };
        let wrong = app.with(|present: &mut Presentations, _| {
            // Another slide may have changed meanwhile: Ai writes while this is open. This one is made whole again, and may not (B1315).
            if present.open().is_none_or(|open| open.id != self.p.id) || present.slide() != Some(&self.slide) {
                return Some("The slide changed meanwhile, so the picture was left as it was. Frame it again.".into());
            }
            let reveal = self.reveal && self.chosen();
            let made = picture_detail::reframe(&self.slide, &self.id, crop, reveal, present.random());
            let next = match made {
                Ok(next) => next,
                Err(why) => return Some(why),
            };
            present
                .edit("Frame picture", None, |p, _| present_edits::update_slide(p, &self.slide.id, |_| next.clone()));
            present.seal();
            present.selection = present.group_of(&self.id);
            None
        });
        if let Some(why) = wrong {
            app.note(why);
        }
    }
}

impl Dialog for Frame {
    fn title(&self, _: &App) -> String {
        "Frame picture".into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let line = "Drag over the detail to keep. Drag a corner to refine it. The original stays in the presentation.";
        Some(line.into())
    }

    fn width(&self) -> f32 {
        836.0
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let Some(image) = self.picture(app) else {
            let line = "Waiting for the picture. If it is missing, check sync or replace it.";
            return Some(kit.words(line, false, false));
        };
        let ratio = image.width() as f32 / image.height().max(1) as f32;
        let wide = room.min(kit.px(HIGH * ratio));
        let high = neue_kit::layout::kotlin_round(wide as f32 / ratio);
        self.size.set((wide as f32, high as f32));
        let [left, top, right, foot] = self.crop;
        let (kept_wide, kept_high) = ((right - left) * image.width() as f32, (foot - top) * image.height() as f32);
        let (crop, colours) = (self.crop, (kit.colors.ink, kit.colors.paper));
        let handle = kit.px(5.0) as f32;
        let draw = Painter::still(Rc::new(move |canvas: &Canvas, b: Bounds| {
            canvas.save();
            canvas.translate((b.x as f32, b.y as f32));
            marks::framed(canvas, &image, (b.width as f32, b.height as f32), crop, handle, colours);
            canvas.restore();
        }));
        let picture = Node::space().outside(vec![
            Modifier::Width(wide),
            Modifier::Height(high),
            Modifier::Draw(draw),
            Modifier::Press(Press::labelled(format!("{GRIP}frame"), "The detail kept")),
        ]);
        let picture = Node::stack((Bias::CENTER, Bias::START), vec![picture]).with(Modifier::Width(room));
        let whole = kit.action("Full picture", ActionStyle::default()).pressing(Press::new(WHOLE));
        let size = format!("{} \u{d7} {}", kept_wide.round() as i32, kept_high.round() as i32);
        let row = vec![whole.outside(vec![kit.flush_start()]), kit.words(&size, false, true).weighted(1.0, true)];
        let row = Node::row(0, Bias::CENTER, row).with(Modifier::Width(room));
        let mut parts = vec![picture, row.outside(vec![Modifier::Padding(0, kit.px(16.0), 0, 0)])];
        if self.may_reveal {
            let words = "Show the full picture first, then the detail on click";
            let switch = kit.toggle(self.reveal, "Close-up on click", false);
            let row = vec![
                kit.words(words, false, false).weighted(1.0, true),
                switch.pressing(Press::labelled(REVEAL, "Close-up on click")),
            ];
            let row = Node::row(0, Bias::CENTER, row).with(Modifier::Width(room));
            parts.push(row.outside(vec![Modifier::Padding(0, kit.px(12.0), 0, 0)]));
        }
        Some(Node::column(0, Bias::START, parts))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let off = self.picture(app).is_none() || !picture_detail::valid(&self.crop) || self.reveal && !self.chosen();
        let style = ActionStyle { primary: true, disabled: off, ..ActionStyle::default() };
        let why = Some("Select a detail or turn off the close-up.");
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
            kit.action("Apply", style).pressing(Press::new(APPLY).unless(off, why)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            WHOLE => (self.crop, self.reveal) = (FULL, false),
            REVEAL => self.reveal = !self.reveal,
            APPLY => {
                self.apply(app);
                return After::Closes;
            }
            _ => return After::Closes,
        }
        After::Stays
    }

    fn gripped(&mut self, _: &mut App, _: &str, grip: Grip, density: f32) -> bool {
        let (w, h) = self.size.get();
        if w <= 0.0 || h <= 0.0 {
            return false;
        }
        let of = |at: (f32, f32)| ((at.0 / w).clamp(0.0, 1.0), (at.1 / h).clamp(0.0, 1.0));
        match grip {
            Grip::Down(_, at) if self.hold.is_none() => {
                let (x, y) = of(at);
                let [left, top, right, foot] = self.crop;
                let near = |a: f32, b: f32, side: f32| (a - b).abs() * side <= REACH * density;
                // The corner across from the one taken stays; anywhere else a new box begins.
                let across = if near(x, left, w) { Some(right) } else { near(x, right, w).then_some(left) };
                let down = if near(y, top, h) { Some(foot) } else { near(y, foot, h).then_some(top) };
                self.hold = Some((across.zip(down).unwrap_or((x, y)), self.crop));
            }
            Grip::Moved(_, at) => {
                let Some((fixed, _)) = self.hold else { return false };
                let to = of(at);
                self.crop = [fixed.0.min(to.0), fixed.1.min(to.1), fixed.0.max(to.0), fixed.1.max(to.1)];
            }
            Grip::Up(_) => {
                // Too little to be a detail is none.
                if let Some((_, before)) = self.hold.take().filter(|_| !picture_detail::valid(&self.crop)) {
                    self.crop = before;
                }
            }
            Grip::Down(..) | Grip::Wheel(..) => return false,
        }
        true
    }
}
