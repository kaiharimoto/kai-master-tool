//! The person's own art in a card (`art/ArtCropDialog.kt`): a picture chosen, dropped or pasted, a box the shape of the
//! card's art window laid over it, moved by a drag and resized by its corners, the wheel or a pinch, and the card beside it
//! as it will look. Replace the art draws the card's own original with the crop in its art box, and Whole card keeps the
//! picture as it is; either is one more picture of the person's own ([`own_art`]).

use std::cell::Cell;
use std::rc::Rc;

use neue_core::layout::art_crop::{self, ArtWindow, CropBox, CropCorner, ViewFit};
use neue_core::layout::art_frame::ArtFrame;
use neue_core::model::card::Card;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node, Painter, Rect, kotlin_round};
use neue_kit::press::Press;
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::{
    AlphaType, Canvas, ClipOp, ColorType, CubicResampler, EncodedImageFormat, FilterMode, IRect, Image, ImageInfo,
    MipmapMode, Paint, PathBuilder, SamplingOptions, surfaces,
};

use crate::brought::{self, For};
use crate::builder::CARD_RATIO;
use crate::faces::{self, whole};
use crate::menus::Ask;
use crate::own_art;
use crate::shell::{After, App, Dialog, Grip};
use crate::{crop_marks, library};

/// `YGOPRODeck`'s render, which every art window is measured against.
const RENDER: (f32, f32) = (813.0, 1185.0);

/// `ContentBounds.of`'s own: how far a margin's colours may be apart on a channel.
const TOLERANCE: i32 = 24;

/// The picture the box is moved over.
const EDITOR: &str = "grip:crop";
const CANCEL: &str = "crop:cancel";
const AUTO: &str = "crop:auto";
const WHOLE: &str = "crop:whole";
const REPLACE: &str = "crop:replace";
const CHOOSE: &str = "crop:choose";
const PASTE: &str = "crop:paste";

/// The dialog, on one card.
pub struct ArtCrop {
    card: Card,
    /// The number the printing whose frame and words are kept is pictured by.
    base: i32,
    /// Where the art goes; none for a card with no art box.
    window: Option<ArtWindow>,
    /// The picture, and its file.
    picture: Option<(Image, Vec<u8>)>,
    crop: Option<CropBox>,
    /// The corner held; none while the box itself is.
    corner: Option<CropCorner>,
    /// The fingers on the picture, or the pointer, and how far apart two of them were.
    down: Vec<(i32, (f32, f32))>,
    spread: Option<f32>,
    /// How large the picture's box was drawn, in pixels.
    view: Cell<(f32, f32)>,
}

impl ArtCrop {
    /// The dialog opened on `card`, with the `picture` that was dropped on it.
    pub fn open(app: &mut App, card: &Card, picture: Option<Vec<u8>>) {
        // The artwork chosen for the card, when the pool knows it.
        let worn = app.faces.worn(card.id.0);
        let base = if worn > 0 { worn } else { card.id.0 };
        app.faces.want_whole(Some(base));
        let window = ArtFrame::of(&card.frame_type).map(|frame| ArtWindow::of(&frame));
        let mut dialog = ArtCrop {
            card: card.clone(),
            base,
            window,
            picture: None,
            crop: None,
            corner: None,
            down: Vec::new(),
            spread: None,
            view: Cell::new((1.0, 1.0)),
        };
        if let Some(bytes) = picture {
            dialog.take(app, bytes);
        }
        app.open_dialog(dialog);
    }

    /// The picture `bytes` are, taken in place of any before it.
    fn take(&mut self, app: &mut App, bytes: Vec<u8>) {
        let Ok(image) = faces::decode(self.card.id.0, &bytes) else {
            app.note("That is not a picture Neue can read.");
            return;
        };
        self.crop = self.window.map(|window| art_crop::initial(size(&image), window.aspect(RENDER.0, RENDER.1)));
        self.picture = Some((image, bytes));
    }

    fn fit(&self) -> Option<ViewFit> {
        let (image, _) = self.picture.as_ref()?;
        let (w, h) = self.view.get();
        Some(art_crop::fit(size(image), (w.max(1.0), h.max(1.0))))
    }

    /// The crop where the art most likely is: plain margins taken off, and a whole card's own art box found.
    fn auto(&mut self) {
        let (Some((image, _)), Some(window)) = (&self.picture, &self.window) else { return };
        let (wide, high) = (image.width(), image.height());
        let info = ImageInfo::new((wide, high), ColorType::RGBA8888, AlphaType::Unpremul, None);
        let row = wide as usize * 4;
        let mut pixels = vec![0u8; row * high as usize];
        if !image.read_pixels(&info, &mut pixels, row, (0, 0), skia_safe::image::CachingHint::Disallow) {
            return;
        }
        let at = |x: i32, y: i32| {
            let at = y as usize * row + x as usize * 4;
            u32::from_be_bytes([pixels[at + 3], pixels[at], pixels[at + 1], pixels[at + 2]])
        };
        let step = (wide.max(high) / 600).max(1) as usize;
        let bounds = art_crop::content_bounds((wide, high), TOLERANCE, step, at);
        let aspect = window.aspect(RENDER.0, RENDER.1);
        self.crop = Some(art_crop::auto(size(image), aspect, Some(window), RENDER.0 / RENDER.1, bounds.as_ref()));
    }

    /// The picture `bytes` kept as one of the card's, and the card drawn with it.
    fn keep(&self, app: &mut App, bytes: Option<Vec<u8>>) -> After {
        let now = app.held::<library::Library>().map_or_else(library::now, |library| (library.clock)());
        let kept = bytes.map_or_else(|| Err(String::new()), |bytes| own_art::keep(app, self.card.id.0, &bytes, now));
        let choice = match kept {
            Ok(choice) => choice,
            Err(why) if why.is_empty() => {
                app.note("That picture could not be saved.");
                return After::Stays;
            }
            Err(why) if why == neue_profile::FULL => {
                app.note(
                    "There is no room left on this device, so the picture was not saved. Free some, and add it again.",
                );
                return After::Stays;
            }
            Err(why) => {
                app.note(format!("That picture could not be saved: {why}."));
                return After::Stays;
            }
        };
        app.faces.want_whole(None);
        own_art::choose(app, &self.card, choice);
        After::Closes
    }

    /// The picture with its box over it, `high` pixels high.
    fn editor(&self, kit: &Kit, app: &App, high: i32) -> Node {
        let touch = app.builder.form.touch();
        let Some((image, _)) = &self.picture else { return Self::empty(kit, app, high) };
        let (image, crop) = (image.clone(), self.crop);
        let (handle, density) = (kit.density * if touch { 14.0 } else { 9.0 }, kit.density);
        let colours = (kit.colors.ink, kit.colors.paper);
        let draw = Painter::still(Rc::new(move |canvas: &Canvas, bounds: Rect| {
            let r = faces::skia_rect(bounds);
            fitted(canvas, &image, r);
            if let Some(crop) = crop {
                let fit = art_crop::fit(size(&image), (r.width(), r.height()));
                let ((x0, y0), (x1, y1)) = (fit.to_view(crop.x, crop.y), fit.to_view(crop.right(), crop.bottom()));
                crop_marks::draw(canvas, r, [x0, y0, x1, y1], (handle, density), colours);
            }
        }));
        let mut chain = vec![Modifier::FillMaxWidth, Modifier::Height(high)];
        if crop.is_some() {
            chain.push(Modifier::Press(Press::new(EDITOR).caption("Move")));
        }
        chain.extend([Modifier::Clip, Modifier::Draw(draw)]);
        Node::space().outside(chain)
    }

    /// What stands there before there is a picture.
    fn empty(kit: &Kit, app: &App, high: i32) -> Node {
        let touch = app.builder.form.touch();
        let first = match (app.dropping, touch) {
            (true, _) => "Let go to use this picture",
            (false, true) => "Choose a picture, or paste one you copied",
            (false, false) => "Drop a picture here",
        };
        let then = if touch {
            "A photo, a screenshot, a picture from the web".to_string()
        } else {
            let keys = if cfg!(target_os = "macos") { "Cmd V" } else { "Ctrl V" };
            format!("from a folder or a browser, or paste one you copied \u{2014} {keys}")
        };
        let presses = Node::row(kit.px(8.0), Bias::START, Self::ways(kit, "Choose a picture"));
        let said = vec![kit.words(first, true, false), kit.words(&then, false, true), presses];
        let pad = kit.px(24.0);
        Node::stack((Bias::CENTER, Bias::CENTER), vec![Node::column(kit.px(12.0), Bias::CENTER, said)]).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(high),
            Modifier::Padding(pad, pad, pad, pad),
        ])
    }

    fn ways(kit: &Kit, choose: &str) -> Vec<Node> {
        let plain = ActionStyle::default();
        vec![
            kit.action(choose, plain).pressing(Press::new(CHOOSE)),
            kit.action("Paste", plain).pressing(Press::new(PASTE)),
        ]
    }

    /// The card as it will look, `wide` pixels wide.
    fn preview(&self, kit: &Kit, app: &App, wide: i32) -> Node {
        let high = kotlin_round(wide as f32 / CARD_RATIO);
        let face = match app.faces.whole(self.base) {
            Some(face) => {
                let (picture, crop, window) = (self.picture.as_ref().map(|p| p.0.clone()), self.crop, self.window);
                Node::space().with(Modifier::Draw(Painter::still(Rc::new(move |canvas: &Canvas, bounds: Rect| {
                    let r = faces::skia_rect(bounds);
                    match (&window, &picture) {
                        (Some(window), picture) => {
                            card_with_art(canvas, &face, picture.as_ref().zip(crop), window, r);
                        }
                        (None, Some(picture)) => fitted(canvas, picture, r),
                        (None, None) => {}
                    }
                }))))
            }
            None if app.faces.failed(whole(self.base)) => {
                let pad = kit.px(8.0);
                let words = "The card's own picture could not be loaded. Whole card still works.";
                Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.words(words, false, true)])
                    .outside(vec![Modifier::Padding(pad, pad, pad, pad)])
            }
            None => Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.words("Loading the card", false, true)]),
        };
        let face = face.outside(vec![Modifier::Width(wide), Modifier::Height(high)]);
        let under = kit.words("As it will look", false, true).outside(vec![Modifier::Width(wide)]);
        Node::column(kit.px(8.0), Bias::START, vec![face, under])
    }
}

/// A picture's size, in its pixels.
fn size(image: &Image) -> (f32, f32) {
    (image.width() as f32, image.height() as f32)
}

/// `image` whole in `r`, in its middle (`FilterQuality.Medium`).
fn fitted(canvas: &Canvas, image: &Image, r: skia_safe::Rect) {
    let fit = art_crop::fit(size(image), (r.width(), r.height()));
    let (x, y) = (kotlin_round(fit.dx) as f32, kotlin_round(fit.dy) as f32);
    let whole = |v: i32| kotlin_round(v as f32 * fit.scale).max(1) as f32;
    let into = skia_safe::Rect::from_xywh(r.left + x, r.top + y, whole(image.width()), whole(image.height()));
    let sampling = SamplingOptions::new(FilterMode::Linear, MipmapMode::Nearest);
    part(canvas, image, image.bounds(), into, sampling);
}

fn part(canvas: &Canvas, image: &Image, from: IRect, into: skia_safe::Rect, sampling: SamplingOptions) {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    let from = skia_safe::Rect::from(from);
    let from = Some((&from, SrcRectConstraint::Strict));
    canvas.draw_image_rect_with_sampling_options(image, from, into, sampling, &paint);
}

/// The card's own picture `face` filling `r`, with the crop of `art` in its art window, cut to the window's outline: a Link
/// Monster's corners stay printed over it.
fn card_with_art(
    canvas: &Canvas,
    face: &Image,
    art: Option<(&Image, CropBox)>,
    window: &ArtWindow,
    r: skia_safe::Rect,
) {
    let smooth = SamplingOptions::from(CubicResampler::mitchell());
    part(canvas, face, face.bounds(), r, smooth);
    let Some((art, crop)) = art else { return };
    let mut outline = PathBuilder::new();
    for (i, at) in window.outline(r.width(), r.height()).into_iter().enumerate() {
        let to = (r.left + at.0, r.top + at.1);
        if i == 0 {
            outline.move_to(to)
        } else {
            outline.line_to(to)
        };
    }
    outline.close();
    let x = (crop.x.floor() as i32).clamp(0, art.width() - 1);
    let y = (crop.y.floor() as i32).clamp(0, art.height() - 1);
    let from = IRect::from_xywh(
        x,
        y,
        kotlin_round(crop.width).clamp(1, art.width() - x),
        kotlin_round(crop.height).clamp(1, art.height() - y),
    );
    let (left, top) = ((window.left * r.width()).floor(), (window.top * r.height()).floor());
    let (right, bottom) = ((window.right * r.width()).ceil(), (window.bottom * r.height()).ceil());
    let into = skia_safe::Rect::from_xywh(r.left + left, r.top + top, (right - left).max(1.0), (bottom - top).max(1.0));
    let saved = canvas.save();
    canvas.clip_path(&outline.detach(), ClipOp::Intersect, true);
    part(canvas, art, from, into, smooth);
    canvas.restore_to_count(saved);
}

/// The card as it is kept: its own picture at its own size with the crop in its art box, as a PNG.
fn bake(face: &Image, art: &Image, crop: CropBox, window: &ArtWindow) -> Option<Vec<u8>> {
    let info = ImageInfo::new((face.width(), face.height()), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None)?;
    let r = skia_safe::Rect::from_iwh(face.width(), face.height());
    card_with_art(surface.canvas(), face, Some((art, crop)), window, r);
    let png = surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None)?;
    Some(png.as_bytes().to_vec())
}

impl Dialog for ArtCrop {
    fn title(&self, _: &App) -> String {
        "Your own art".into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let name = &self.card.name;
        Some(if self.window.is_some() {
            format!(
                "For \u{201c}{name}\u{201d}. The part of the picture in the box goes in the card's art box; the rest of \
                 the card stays as printed."
            )
        } else {
            format!("For \u{201c}{name}\u{201d}. This card has no art box, so your picture is used as the whole card.")
        })
    }

    fn width(&self) -> f32 {
        880.0
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let wide = room as f32 / kit.density >= 600.0;
        let (high, beside) = if wide { (kit.px(440.0), kit.px(220.0)) } else { (kit.px(300.0), kit.px(140.0)) };
        let across = if wide { room - beside - kit.px(24.0) } else { room };
        self.view.set((across as f32, high as f32));
        let mut editor = vec![self.editor(kit, app, high)];
        if self.picture.is_some() {
            let words = match (app.dropping, self.crop, app.builder.form.touch()) {
                (true, ..) => "Let go to use this picture instead.",
                (_, None, _) => "The picture is used as it is.",
                (_, _, true) => "Drag to move the box; pinch or drag a corner to resize it.",
                _ => "Drag to move the box; the wheel or a corner resizes it.",
            };
            let mut under = vec![kit.words(words, false, true).weighted(1.0, true)];
            under.extend(Self::ways(kit, "Another picture"));
            editor.push(Node::row(kit.px(16.0), Bias::CENTER, under).with(Modifier::FillMaxWidth));
        }
        let editor = Node::column(kit.px(8.0), Bias::START, editor);
        let preview = self.preview(kit, app, beside);
        Some(if wide {
            Node::row(kit.px(24.0), Bias::START, vec![editor.weighted(1.0, true), preview])
        } else {
            Node::column(kit.px(16.0), Bias::CENTER, vec![editor.with(Modifier::FillMaxWidth), preview])
        })
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let made = |words: &str, name: &str, primary: bool, off: Option<&str>| {
            let style = ActionStyle { primary, disabled: off.is_some(), ..ActionStyle::default() };
            kit.action(words, style).pressing(Press::new(name).unless(off.is_some(), off))
        };
        let none = self.picture.is_none().then_some("Add a picture first");
        let mut said = vec![made("Cancel", CANCEL, false, None)];
        if self.window.is_some() {
            said.push(made("Auto align", AUTO, false, none));
        }
        said.push(made("Whole card", WHOLE, self.window.is_none(), none));
        if self.window.is_some() {
            let face = match app.faces.whole(self.base) {
                Some(_) => None,
                None if app.faces.failed(whole(self.base)) => Some("The card's own picture could not be loaded"),
                None => Some("The card's own picture is still loading"),
            };
            said.push(made("Replace the art", REPLACE, true, none.or(face)));
        }
        said
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            CANCEL => {
                app.faces.want_whole(None);
                return After::Closes;
            }
            AUTO => self.auto(),
            WHOLE => return self.keep(app, self.picture.as_ref().map(|(_, bytes)| bytes.clone())),
            REPLACE => {
                let all = (app.faces.whole(self.base), &self.picture, self.crop, &self.window);
                let (Some(face), Some((art, _)), Some(crop), Some(window)) = all else { return After::Stays };
                return self.keep(app, bake(&face, art, crop, window));
            }
            CHOOSE => brought::ask(app, For::Dialog, Ask::ChoosePicture),
            PASTE => brought::ask(app, For::Dialog, Ask::PastePicture),
            _ => {}
        }
        After::Stays
    }

    fn pastes(&mut self, app: &mut App) -> bool {
        brought::ask(app, For::Dialog, Ask::PastePicture);
        true
    }

    fn given(&mut self, app: &mut App, picture: &[u8]) -> bool {
        self.take(app, picture.to_vec());
        true
    }

    fn gripped(&mut self, app: &mut App, _: &str, grip: Grip, density: f32) -> bool {
        let (Some(crop), Some(fit)) = (self.crop, self.fit()) else { return false };
        let image = self.picture.as_ref().map_or((1.0, 1.0), |(image, _)| size(image));
        let reach = density * if app.builder.form.touch() { 24.0 } else { 12.0 };
        let next = match grip {
            Grip::Down(id, at) => {
                if self.down.is_empty() {
                    self.corner = art_crop::corner_at(&crop, &fit, at, reach);
                    self.spread = None;
                }
                self.down.push((id, at));
                return true;
            }
            Grip::Up(id) => {
                self.down.retain(|(down, _)| *down != id);
                return true;
            }
            Grip::Wheel(at, notches) => {
                let anchor = fit.to_image(at.0, at.1);
                Some(art_crop::scaled(&crop, 1.1_f32.powf(notches), anchor, image))
            }
            Grip::Moved(id, at) => {
                let Some(down) = self.down.iter_mut().find(|(down, _)| *down == id) else { return false };
                let last = std::mem::replace(&mut down.1, at);
                if let [(_, a), (_, b), ..] = self.down[..] {
                    let apart = (a.0 - b.0).hypot(a.1 - b.1);
                    let was = self.spread.replace(apart);
                    let anchor = fit.to_image(f32::midpoint(a.0, b.0), f32::midpoint(a.1, b.1));
                    // Fingers apart is closer in: the box shrinks as the picture grows.
                    was.filter(|was| *was > 0.0 && apart > 0.0)
                        .map(|was| art_crop::scaled(&crop, was / apart, anchor, image))
                } else if self.spread.is_some() {
                    // One finger left of two holds nothing.
                    None
                } else if let Some(corner) = self.corner {
                    Some(art_crop::resized(&crop, corner, fit.to_image(at.0, at.1), image))
                } else {
                    let by = ((at.0 - last.0) / fit.scale, (at.1 - last.1) / fit.scale);
                    Some(art_crop::moved(&crop, by, image))
                }
            }
        };
        self.crop = next.or(self.crop);
        true
    }
}
