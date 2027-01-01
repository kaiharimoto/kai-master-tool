//! Pictures shown to Ai (`Attachments.kt`, `PictureViews.kt`): one chosen, pasted, dropped or photographed is made the size a
//! model reads, on a thread of its own, and waits beside the box; sent, it is a file of its conversation's, and is drawn with
//! the message; and any of them is opened large. A picture is content: it keeps its colours, and what is round it is the kit's.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::chat::Image as Sent;
use neue_core::ai::memory::ai_memory;
use neue_core::ai::vision::{picture_fit, sight};
use neue_core::sha1;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node, Painter};
use neue_kit::press::Press;
use neue_profile::DataRoot;
use skia_safe::{
    AlphaType, ColorType, CubicResampler, EncodedImageFormat, FilterMode, Image, ImageInfo, MipmapMode, Paint, Rect,
    SamplingOptions, surfaces,
};

use super::hands;
use super::queue::{Attached, PICTURES};
use super::state::{AiState, Writing};
use crate::faces;
use crate::shell::{After, App, Dialog};
use crate::work::{Came, Work};

/// What a picture's press begins with, then the message's row and its place there, or its number beside the box.
pub(super) const SHOWN: &str = "ai:shown:";
pub(super) const WAITS: &str = "ai:waits:";
pub(super) const OUT: &str = "ai:out:";
/// Why a message waits: without its picture it would say something else.
pub(super) const READING: &str = "A picture is still being read";
const CLOSE: &str = "ai:shown-close";

/// How high a picture is beside the box, in a message of one, and in one of several, in dp.
const BESIDE: f32 = 56.0;
const ALONE: f32 = 160.0;
const AMONG: f32 = 96.0;
/// The most a picture opened large is high, in dp.
const LARGE: f32 = 640.0;
/// The most of a conversation's pictures held as pixels; the ones longest unseen go first.
const HELD: usize = 24;

/// One picture made ready: its number, and what it became, or none where it is no picture.
type Ready = (u64, Option<Attached>);

/// A conversation's picture by its file, what it is, and how long its file was.
type Kept = (String, Option<Image>, Option<u64>);

/// What of the pictures is known, and what is under way.
#[derive(Default)]
pub(super) struct Pictures {
    /// Those being made ready, in the order they were given.
    preparing: Vec<Work<Ready>>,
    last: u64,
    /// The conversation's own as pixels, by their files; none for one that is gone or does not read.
    held: HashMap<String, Option<Image>>,
    /// How long the file of each that did not read was, none where there was none: another is read again (a sync brought it).
    unread: HashMap<String, Option<u64>>,
    /// Which of them were drawn last, the latest at the end.
    seen: Vec<String>,
    reading: Vec<Work<Kept>>,
}

impl Pictures {
    /// Whether one is being made ready.
    pub fn preparing(&self) -> bool {
        !self.preparing.is_empty()
    }

    /// `files` drawn now, and the ones longest unseen let go of, but for any of these: what is on screen is never read again
    /// and again.
    fn drew(&mut self, files: &[String]) {
        for file in files {
            self.seen.retain(|of| of != file);
            self.seen.push(file.clone());
        }
        let first = self.seen.iter().position(|of| files.contains(of)).unwrap_or(self.seen.len());
        let over = self.seen.len().saturating_sub(HELD).min(first);
        for gone in self.seen.drain(..over) {
            self.held.remove(&gone);
            self.unread.remove(&gone);
        }
    }

    fn image(&self, file: &str) -> Option<&Image> {
        self.held.get(file)?.as_ref()
    }
}

/// `scaled(image, w, h)`: `image` drawn again at that size, smoothly.
fn scaled(image: &Image, (width, height): (i32, i32)) -> Option<Image> {
    let info = ImageInfo::new((width, height), ColorType::N32, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None)?;
    let to = Rect::from_wh(width as f32, height as f32);
    // Compose's `FilterQuality.High`.
    let sampling = SamplingOptions::from(CubicResampler::mitchell());
    surface.canvas().draw_image_rect_with_sampling_options(image, None, to, sampling, &Paint::default());
    Some(surface.image_snapshot())
}

/// `Attachments.prepare(file)`: a picture as it is sent, no larger than a model reads: a small PNG stays one, so a
/// screenshot's words stay crisp, and anything else is a JPEG. None where it is no picture. `id` is its number.
pub fn prepare(id: u64, name: &str, file: &[u8]) -> Option<Attached> {
    let image = faces::decode(0, file).ok()?;
    let (w, h) = picture_fit::size(image.width(), image.height());
    let fitted = if (w, h) == (image.width(), image.height()) { image } else { scaled(&image, (w, h))? };
    let png = (picture_fit::mime(name, file) == "image/png")
        .then(|| fitted.encode(None, EncodedImageFormat::PNG, None))
        .flatten()
        .filter(|png| picture_fit::keeps_png(true, i32::try_from(png.len()).ok()));
    let (bytes, mime) = if let Some(png) = png {
        (png, "image/png")
    } else {
        let quality = u32::try_from(picture_fit::JPEG_QUALITY).unwrap_or(100);
        (fitted.encode(None, EncodedImageFormat::JPEG, quality)?, "image/jpeg")
    };
    let bytes = Arc::new(bytes.as_bytes().to_vec());
    Some(Attached { id, bytes, mime: mime.to_string(), size: (w, h), shown: Some(fitted) })
}

/// `putImage(sessionId, …)`: a picture kept for the conversation called `session`, by its own print, so the same one twice is
/// one file; and as its message names it.
pub fn keep(root: &DataRoot, session: &str, of: &Attached) -> Result<Sent, String> {
    let print = sha1::of(of.bytes.to_vec());
    let kind = if of.mime == "image/png" { "png" } else { "jpg" };
    let folder = format!("images/{}", ai_memory::safe_id(session));
    let file = format!("{folder}/{print}.{kind}");
    let there = root.read(&format!("ai/{file}")).is_ok_and(|kept| kept == *of.bytes);
    if !there {
        let wrote =
            root.create_dir(&format!("ai/{folder}")).and_then(|()| root.write(&format!("ai/{file}"), &of.bytes));
        wrote.map_err(|why| format!("The picture could not be kept: {why}"))?;
    }
    Ok(Sent { file, mime: of.mime.clone(), width: of.size.0, height: of.size.1, data: None })
}

/// Whether a picture given to the window now is Ai's: its panel is open on a conversation, and nothing stands over the page.
pub fn takes(app: &App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    hands::talking(app) && !app.dialog_open() && app.desk.viewing.is_none()
}

/// `attach(file)`: a picture made ready for the next message. One too many is said, and so is what is no picture.
pub fn attach(app: &mut App, name: &str, bytes: &[u8]) {
    if crate::GUESTS_ALONE {
        return;
    }
    let waker = app.waker.clone();
    let (name, bytes) = (name.to_string(), bytes.to_vec());
    let said = app.with(|ai: &mut AiState, _| {
        if ai.attached.len() + ai.pictures.preparing.len() >= PICTURES {
            return Some(format!("{PICTURES} pictures at most in one message"));
        }
        ai.pictures.last += 1;
        let id = ai.pictures.last;
        let work = Work::begin("ai-picture", waker, move |_, tell| tell.say((id, prepare(id, &name, &bytes))));
        work.map(|work| ai.pictures.preparing.push(work)).err()
    });
    if let Some(said) = said {
        app.note(said);
    }
}

/// What was made ready or read since the last tick. Whether any of it is drawn.
pub(super) fn hear(app: &mut App) -> bool {
    let busy = |ai: &AiState| !ai.pictures.preparing.is_empty() || !ai.pictures.reading.is_empty();
    if !app.held::<AiState>().is_some_and(busy) {
        return false;
    }
    let (any, no_picture) = app.with(|ai: &mut AiState, _| {
        let (mut any, mut no_picture) = (false, false);
        ai.pictures.preparing.retain(|work| {
            let Some(came) = work.next() else { return true };
            any = true;
            if let Came::Found((_, Some(ready))) = came {
                ai.attached.push(ready);
                ai.writing = Some(Writing::Box);
            } else {
                no_picture = true;
            }
            false
        });
        // In the order they were given, whichever was ready first.
        ai.attached.sort_by_key(|of| of.id);
        let Pictures { reading, held, unread, .. } = &mut ai.pictures;
        reading.retain(|work| {
            let Some(came) = work.next() else { return true };
            any = true;
            if let Came::Found((file, image, long)) = came {
                if image.is_none() {
                    unread.insert(file.clone(), long);
                }
                held.insert(file, image);
            }
            false
        });
        (any, no_picture)
    });
    if no_picture {
        app.note(format!("That is not a picture {} can read", app.assistant()));
    }
    any
}

/// The pictures of the messages on screen read, those not read yet, on a thread each; the ones longest unseen let go of; and
/// too many of them in the box said. Whether anything is to be drawn again.
pub(super) fn settle(app: &mut App) -> bool {
    let Some(ai) = app.held::<AiState>() else { return false };
    let (wanted, many) = (ai.wanted.take(), ai.crowded.take().then_some(ai.attached.len()));
    if let Some(many) = many.filter(|many| *many > PICTURES) {
        let over = many - PICTURES;
        app.note(format!("{many} pictures are in the box; a message takes {PICTURES}. Take {over} out before sending"));
    }
    if wanted.is_empty() {
        return many.is_some();
    }
    app.with(|ai: &mut AiState, app| {
        ai.pictures.drew(&wanted);
        let Pictures { held, reading, unread, .. } = &mut ai.pictures;
        for file in wanted {
            let Some(root) = app.folder.clone() else { continue };
            let another = unread.get(&file).is_some_and(|long| *long != length(&root, &file));
            if held.contains_key(&file) && !another {
                continue;
            }
            unread.remove(&file);
            held.insert(file.clone(), None);
            let work = Work::begin("ai-picture-kept", app.waker.clone(), move |_, tell| {
                let long = length(&root, &file);
                let image = read(&root, &file);
                tell.say((file, image, long));
            });
            reading.extend(work);
        }
    });
    many.is_some()
}

fn length(root: &DataRoot, file: &str) -> Option<u64> {
    root.size(&format!("ai/{file}")).ok()
}

/// A conversation's picture by its name in a message: a file inside the pictures' own folder, wherever a link leads.
fn read(root: &DataRoot, file: &str) -> Option<Image> {
    let relative = format!("ai/images/{}", file.strip_prefix("images/")?);
    let real = |of: &str| neue_profile::standing(&root.file_path(of).ok()?).ok();
    let inside = real(&relative)?.starts_with(real("ai/images")?);
    inside.then(|| root.read(&relative).ok()).flatten().and_then(|bytes| faces::decode(0, &bytes).ok())
}

/// What is said of the picture `at` from 0 of `many`, which is which of them where there are more.
fn which(says: &str, (at, many): (usize, usize)) -> String {
    if many > 1 { format!("{says}, {} of {many}", at + 1) } else { says.to_string() }
}

/// The press that opens a picture.
fn opens(name: String, place: (usize, usize)) -> Press {
    Press::labelled(name, "A picture").caption("Open").told(which("A picture", place))
}

/// `Thumb`: `image` filling a box `tall` high of its own shape, but for one very long or very high. A press opens it.
fn thumb(kit: &Kit, image: Option<&Image>, (wide, high): (i32, i32), tall: f32, press: Press) -> Node {
    let ratio = if wide > 0 && high > 0 { (wide as f32 / high as f32).clamp(0.4, 2.5) } else { 1.0 };
    let mut outside = vec![Modifier::Width(kit.px(tall * ratio)), Modifier::Height(kit.px(tall))];
    if let Some(image) = image.cloned() {
        outside.push(Modifier::Draw(Painter::still(Rc::new(move |canvas, at| {
            let (w, h) = (image.width().max(1) as f32, image.height().max(1) as f32);
            // `ContentScale.Crop`: the middle of it, as much as the box's shape shows.
            let times = (at.width as f32 / w).max(at.height as f32 / h);
            let (across, down) = (at.width as f32 / times, at.height as f32 / times);
            let from = Rect::from_xywh((w - across) / 2.0, (h - down) / 2.0, across, down);
            let to = Rect::from_xywh(at.x as f32, at.y as f32, at.width as f32, at.height as f32);
            let part = Some((&from, skia_safe::canvas::SrcRectConstraint::Fast));
            let sampling = SamplingOptions::new(FilterMode::Linear, MipmapMode::None);
            canvas.draw_image_rect_with_sampling_options(&image, part, to, sampling, &Paint::default());
        }))));
    }
    outside.push(Modifier::Press(press));
    Node::space().outside(outside)
}

/// `SentPictures`: the pictures of the message in row `row`, over its words.
pub(super) fn sent(kit: &Kit, ai: &AiState, row: usize, images: &[Sent]) -> Node {
    let tall = if images.len() == 1 { ALONE } else { AMONG };
    let one = |(at, image): (usize, &Sent)| {
        ai.wanted.borrow_mut().push(image.file.clone());
        thumb(
            kit,
            ai.pictures.image(&image.file),
            (image.width, image.height),
            tall,
            opens(format!("{SHOWN}{row}:{at}"), (at, images.len())),
        )
    };
    let between = kit.px(6.0);
    let all = images.iter().enumerate().map(one).collect();
    Node::flow(between, Along::At(Bias::END), between, all)
}

/// `AttachedRow`: the pictures that wait for the next message, each with a way to take it back out.
pub(super) fn waiting(kit: &Kit, app: &App, ai: &AiState) -> Option<Node> {
    if ai.attached.is_empty() && !ai.pictures.preparing() {
        return None;
    }
    let one = |(at, of): (usize, &Attached)| {
        let place = (at, ai.attached.len());
        let away = kit.glyph("\u{d7}", false, false);
        let away = away.pressing(
            Press::labelled(format!("{OUT}{}", of.id), "Remove the picture").told(which("Remove the picture", place)),
        );
        let picture = thumb(kit, of.shown.as_ref(), of.size, BESIDE, opens(format!("{WAITS}{}", of.id), place));
        Node::row(0, Bias::START, vec![picture, away])
    };
    let mut all: Vec<Node> = ai.attached.iter().enumerate().map(one).collect();
    if ai.pictures.preparing() {
        let size = kit.px(BESIDE);
        let words = Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.label("Reading", true)]);
        all.push(words.outside(vec![Modifier::Width(size), Modifier::Height(size)]));
    }
    let between = kit.px(6.0);
    let mut parts = vec![Node::flow(between, Along::Start, between, all).with(Modifier::FillMaxWidth)];
    let blind = app.settings().ai.connection().is_some_and(|c| sight::of(&c.provider, &c.model) == sight::Sight::No);
    if blind && !ai.attached.is_empty() {
        parts.push(kit.words("This model may not see pictures. Pick one that can in quick settings.", true, false));
    }
    Some(Node::column(between, Bias::START, parts).with(Modifier::FillMaxWidth))
}

/// A press on a picture: opened large, or taken back out. Whether it was one.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    let id = |lead: &str| name.strip_prefix(lead).and_then(|id| id.parse::<u64>().ok());
    let opened = if let Some(id) = id(OUT) {
        app.with(|ai: &mut AiState, _| ai.attached.retain(|of| of.id != id));
        None
    } else if let Some(id) = id(WAITS) {
        let ai = app.held::<AiState>();
        ai.and_then(|ai| ai.attached.iter().find(|of| of.id == id)?.shown.clone())
    } else if let Some((row, at)) = name.strip_prefix(SHOWN).and_then(|of| of.split_once(':')) {
        app.held::<AiState>().and_then(|ai| {
            let images = ai.rows().get(row.parse::<usize>().ok()?)?.pictures();
            ai.pictures.image(&images.get(at.parse::<usize>().ok()?)?.file).cloned()
        })
    } else {
        return false;
    };
    if let Some(image) = opened {
        app.open_dialog(Large(image));
    }
    true
}

/// `PictureDialog`: one opened large.
struct Large(Image);

impl Dialog for Large {
    fn title(&self, _: &App) -> String {
        "Picture".into()
    }

    fn width(&self) -> f32 {
        960.0
    }

    fn body(&self, kit: &Kit, _: &App, room: i32) -> Option<Node> {
        let ratio = self.0.width() as f32 / self.0.height().max(1) as f32;
        let high = kit.px(LARGE).min((room as f32 / ratio).round() as i32);
        Some(Node::space().outside(vec![Modifier::FillMaxWidth, Modifier::Height(high), faces::whole_in(&self.0)]))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        vec![kit.action("Close", primary).pressing(Press::new(CLOSE))]
    }

    fn chose(&mut self, _: &mut App, name: &str) -> After {
        if name == CLOSE { After::Closes } else { After::Stays }
    }
}

#[cfg(test)]
mod tests {
    use super::{HELD, Pictures};

    #[test]
    fn the_pictures_longest_unseen_are_let_go_of_and_none_that_is_on_screen() {
        let mut pictures = Pictures::default();
        let named = |n: usize| (0..n).map(|at| format!("images/a/{at}.png")).collect::<Vec<_>>();
        let read = |pictures: &mut Pictures, files: &[String]| {
            pictures.held.extend(files.iter().map(|file| (file.clone(), None)));
        };
        let all = named(HELD + 6);
        for file in &all {
            pictures.drew(std::slice::from_ref(file));
            read(&mut pictures, std::slice::from_ref(file));
        }
        assert_eq!(pictures.seen.len(), HELD);
        assert!(!pictures.held.contains_key(&all[5]) && pictures.held.contains_key(&all[6]));
        // One seen again is the last to go.
        pictures.drew(&all[6..7]);
        pictures.drew(&["images/a/new.png".to_string()]);
        assert!(pictures.held.contains_key(&all[6]) && !pictures.held.contains_key(&all[7]));
        // More of them on screen at once than are held otherwise stay, every one.
        pictures.drew(&all);
        assert!(all.iter().all(|file| pictures.seen.contains(file)));
        pictures.drew(&all[..1]);
        assert_eq!(pictures.seen.len(), HELD);
    }
}
