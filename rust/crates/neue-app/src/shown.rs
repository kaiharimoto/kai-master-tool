//! A window on screen and what draws into it: a frame drawn by Skia on the CPU, handed over by softbuffer.

use std::collections::VecDeque;
use std::num::NonZeroU32;
use std::sync::Arc;

use memmap2::MmapMut;
use neue_kit::part;
use skia_safe::{AlphaType, Borrows, Canvas, ColorType, IRect, ImageInfo, Surface, surfaces};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes};

/// The window and what draws into it.
pub struct Shown {
    /// The window.
    pub window: Arc<Window>,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    drawing: Drawing,
}

/// Whether the system hands out an empty buffer for every frame, as a Mac does: what stands in the window is kept here then.
const HANDS_OUT_EMPTY: bool = cfg!(target_os = "macos");

/// How much of a frame is another than in the one before it.
#[derive(Debug, PartialEq)]
enum Painted {
    Whole,
    Part(Vec<IRect>),
}

/// What is known of the frames before this one, and where a part of one is painted.
#[derive(Default)]
struct Drawing {
    past: Past,
    sheet: Sheet,
    /// The frame that stands in the window, where the system does not keep it and a part of one was painted since the last whole one.
    stood: Sheet,
}

/// Where a part of a frame is painted, with whatever that takes round it: of the window's size, and given its memory where it is written.
/// None while the last frame was painted whole.
///
/// It is the system's own memory and goes back to it. As a `Vec`, let go of and asked for again as a hand comes and rests, it taught Linux's
/// allocator to keep blocks of its size: 20 to 30 MB more were held for as long as the app ran.
#[derive(Default)]
struct Sheet(Option<MmapMut>);

impl Sheet {
    /// Whether there is one of `pixels`, made anew where it is of another size. A new one is clear.
    fn holds(&mut self, pixels: usize) -> bool {
        let bytes = pixels * size_of::<u32>();
        if self.0.as_ref().is_none_or(|own| own.len() != bytes) {
            self.lets_go();
            self.0 = MmapMut::map_anon(bytes).ok();
        }
        self.0.is_some()
    }

    fn lets_go(&mut self) {
        self.0 = None;
    }

    /// Its pixels; none of one that is not there.
    fn pixels(&mut self) -> &mut [u32] {
        // A map begins with a page, and is as long as it was asked for.
        self.0.as_mut().and_then(|own| bytemuck::try_cast_slice_mut(own).ok()).unwrap_or_default()
    }
}

/// The frames before this one, the last first: the window's size then, and which boxes of it each had painted, none for all of them. A
/// window has a buffer or several in turn, and what stands in one is the frame it was last given.
#[derive(Default)]
struct Past {
    size: (u32, u32),
    frames: VecDeque<Option<Vec<IRect>>>,
}

/// So many frames back is as far as a buffer is brought up to date.
const OLDEST: usize = 4;

impl Past {
    /// What has to be painted of a buffer that holds the frame `age` frames ago, for one of `size` in which `changed` is another than
    /// in the frame before: none for all of it. An `age` of nought is a buffer nothing is known of.
    fn owes(&self, age: u8, size: (u32, u32), changed: Option<&[IRect]>) -> Option<Vec<IRect>> {
        let older = usize::from(age).checked_sub(1).filter(|older| *older < OLDEST && *older < self.frames.len())?;
        let mut boxes = changed.filter(|_| self.size == size)?.to_vec();
        for frame in self.frames.iter().take(older) {
            for one in frame.as_ref()? {
                part::join(&mut boxes, *one);
            }
        }
        Some(boxes)
    }

    /// A frame of `size` was handed over in which `changed` was another than before.
    fn shows(&mut self, size: (u32, u32), changed: Option<Vec<IRect>>) {
        if self.size != size {
            (self.size, self.frames) = (size, VecDeque::new());
        }
        self.frames.push_front(changed);
        self.frames.truncate(OLDEST);
    }

    /// One was not, or was painted by somebody who does not say: what stands in the window is not known.
    fn forgets(&mut self) {
        self.frames.clear();
    }
}

impl Shown {
    /// The window `attributes` asks for, or none where the system gives none.
    pub fn open(event_loop: &ActiveEventLoop, attributes: WindowAttributes) -> Option<Self> {
        let window = Arc::new(event_loop.create_window(attributes).ok()?);
        let context = softbuffer::Context::new(window.clone()).ok()?;
        let surface = softbuffer::Surface::new(&context, window.clone()).ok()?;
        Some(Shown { window, surface, drawing: Drawing::default() })
    }

    /// What the window showed may be gone: nobody could see it for a while, or it has another size. The next frame is painted and handed
    /// over whole.
    pub fn loses(&mut self) {
        self.drawing.forgets();
    }

    /// One frame of `size` pixels, painted by `paint`.
    pub fn present(&mut self, size: (u32, u32), paint: impl FnOnce(&Canvas)) {
        let (width, height) = size;
        let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else { return };
        if self.surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buffer) = self.surface.buffer_mut() else { return };
        buffer.fill(0);
        if painted(&mut buffer, size, paint) {
            let _ = buffer.present();
        }
        self.drawing.forgets();
    }

    /// One frame of `size` pixels, of which `changed` is another than in the last that was given here; none where all of it may be.
    /// `paint` is given the boxes to paint, more than those where this window's own buffer holds an older frame, or none for all of it.
    pub fn present_changed(
        &mut self,
        size: (u32, u32),
        changed: Option<Vec<IRect>>,
        paint: impl FnOnce(&Canvas, Option<&[IRect]>),
    ) {
        let (Some(w), Some(h)) = (NonZeroU32::new(size.0), NonZeroU32::new(size.1)) else { return };
        if self.surface.resize(w, h).is_err() {
            self.drawing.forgets();
            return;
        }
        let Ok(mut buffer) = self.surface.buffer_mut() else {
            self.drawing.forgets();
            return;
        };
        let age = (!HANDS_OUT_EMPTY).then(|| buffer.age());
        let handed = self.drawing.draws((&mut buffer, age), size, changed.as_deref(), paint).map(|boxes| match boxes {
            // Windows keeps what a window shows, whatever goes over it. An X11 window that was covered has lost it, and one that the
            // system asks for with nothing changed is given all of it.
            Painted::Part(boxes) if cfg!(windows) && !boxes.is_empty() => buffer.present_with_damage(&damage(&boxes)),
            _ => buffer.present(),
        });
        if handed.is_some_and(|handed| handed.is_ok()) {
            self.drawing.past.shows(size, changed);
        } else {
            self.drawing.forgets();
        }
    }
}

impl Drawing {
    fn forgets(&mut self) {
        self.past.forgets();
        self.lets_go();
    }

    fn lets_go(&mut self) {
        self.sheet.lets_go();
        self.stood.lets_go();
    }

    /// A frame of `size` painted in `buffer`, which holds the one `age` frames ago, or nothing that is known. Where no age is given the system
    /// hands out an empty one every time. None where it could not be; else how much of it is another.
    fn draws(
        &mut self,
        (buffer, age): (&mut [u32], Option<u8>),
        size: (u32, u32),
        changed: Option<&[IRect]>,
        paint: impl FnOnce(&Canvas, Option<&[IRect]>),
    ) -> Option<Painted> {
        let Some(age) = age else { return self.draws_over_its_own(buffer, size, changed, paint) };
        let boxes = self.past.owes(age, size, changed);
        // With no sheet to be had all of it is painted, where it stands.
        let Some(boxes) = boxes.filter(|_| self.sheet.holds(buffer.len())) else {
            self.lets_go();
            return painted(buffer, size, |canvas| paint(canvas, None)).then_some(Painted::Whole);
        };
        painted_in(buffer, self.sheet.pixels(), size, &boxes, |canvas| paint(canvas, Some(&boxes)))
            .then_some(Painted::Part(boxes))
    }

    /// The same where every buffer is empty: a part is painted in the frame that stood, which is then copied. That one is kept from the
    /// first frame that needed no more than a part, which has to be painted all of it, until the next that needs all: a page that
    /// scrolls is painted straight into the window and copied nowhere, and one at rest holds nothing.
    fn draws_over_its_own(
        &mut self,
        buffer: &mut [u32],
        size: (u32, u32),
        changed: Option<&[IRect]>,
        paint: impl FnOnce(&Canvas, Option<&[IRect]>),
    ) -> Option<Painted> {
        let kept = self.stood.0.is_some();
        let boxes = self.past.owes(1, size, changed);
        let Some(boxes) = boxes.filter(|_| self.stood.holds(buffer.len()) && (!kept || self.sheet.holds(buffer.len())))
        else {
            self.lets_go();
            return painted(buffer, size, |canvas| paint(canvas, None)).then_some(Painted::Whole);
        };
        let done = if kept {
            painted_in(self.stood.pixels(), self.sheet.pixels(), size, &boxes, |canvas| paint(canvas, Some(&boxes)))
        } else {
            // Said to be a part all the same, whose page is painted whole once it is at rest and then lets go of this.
            let all = IRect::from_wh(size.0 as i32, size.1 as i32);
            painted(self.stood.pixels(), size, |canvas| paint(canvas, Some(&[all])))
        };
        buffer.copy_from_slice(self.stood.pixels());
        done.then_some(Painted::Part(boxes))
    }
}

fn damage(boxes: &[IRect]) -> Vec<softbuffer::Rect> {
    let side = |v: i32| u32::try_from(v).unwrap_or_default();
    let one = |r: &IRect| {
        let (width, height) = (NonZeroU32::new(side(r.width()))?, NonZeroU32::new(side(r.height()))?);
        Some(softbuffer::Rect { x: side(r.left), y: side(r.top), width, height })
    };
    boxes.iter().filter_map(one).collect()
}

/// `boxes` of a frame of `size` pixels, each inside it, painted in `pixels` over what stands there, by way of `sheet`: what is painted
/// outside them stays on that.
fn painted_in(
    pixels: &mut [u32],
    sheet: &mut [u32],
    size: (u32, u32),
    boxes: &[IRect],
    paint: impl FnOnce(&Canvas),
) -> bool {
    let Some(mut surface) = surface_on(sheet, size) else { return false };
    paint(surface.canvas());
    drop(surface);
    let wide = size.0 as usize;
    for one in boxes {
        let at = |v: i32| usize::try_from(v).unwrap_or_default();
        for row in at(one.top)..at(one.bottom) {
            let across = row * wide + at(one.left)..row * wide + at(one.right);
            let (Some(to), Some(from)) = (pixels.get_mut(across.clone()), sheet.get(across)) else { continue };
            for (to, from) in to.iter_mut().zip(from) {
                *to = from & 0x00ff_ffff;
            }
        }
    }
    true
}

fn surface_on(pixels: &mut [u32], (width, height): (u32, u32)) -> Option<Borrows<'_, Surface>> {
    let info = ImageInfo::new((width as i32, height as i32), ColorType::BGRA8888, AlphaType::Premul, None);
    surfaces::wrap_pixels(&info, bytemuck::cast_slice_mut(pixels), None, None)
}

/// A frame of `size` pixels painted where the window takes it from, over what is there. Painted anywhere else first,
/// it is as much memory again, asked for and copied out of for every frame.
fn painted(pixels: &mut [u32], size: (u32, u32), paint: impl FnOnce(&Canvas)) -> bool {
    let Some(mut surface) = surface_on(pixels, size) else { return false };
    paint(surface.canvas());
    drop(surface);
    // BGRA in memory is 0xAARRGGBB as a little-endian word; softbuffer takes 0x00RRGGBB.
    for pixel in pixels.iter_mut() {
        *pixel &= 0x00ff_ffff;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::{Color, Paint, Rect};

    #[test]
    fn a_frame_is_painted_in_the_windows_own_order_and_its_highest_bits_are_clear() {
        let mut pixels = vec![0; 12];
        let done = painted(&mut pixels, (4, 3), |canvas| {
            canvas.draw_rect(Rect::from_xywh(0.0, 0.0, 2.0, 1.0), Paint::default().set_color(Color::from_rgb(1, 2, 3)));
            canvas.draw_rect(
                Rect::from_xywh(3.0, 2.0, 1.0, 1.0),
                Paint::default().set_color(Color::from_argb(128, 255, 0, 0)),
            );
        });
        assert!(done);
        assert_eq!(pixels[..4], [0x0001_0203, 0x0001_0203, 0, 0]);
        assert_eq!(pixels[4..11], [0; 7]);
        assert_eq!(pixels[11], 0x0080_0000);
    }

    #[test]
    fn a_buffer_owes_what_changed_since_the_frame_it_holds_and_all_of_it_where_that_is_not_known() {
        let (size, other) = ((100, 80), (100, 81));
        let at = |x: i32| IRect::from_xywh(x, 5, 4, 4);
        let mut past = Past::default();
        assert_eq!(past.owes(1, size, Some(&[at(0)])), None, "nothing was shown yet");
        past.shows(size, None);
        past.shows(size, Some(vec![at(10)]));
        past.shows(size, Some(vec![at(20)]));
        assert_eq!(past.owes(0, size, Some(&[at(0)])), None);
        assert_eq!(past.owes(1, size, Some(&[at(0)])), Some(vec![at(0)]));
        assert_eq!(past.owes(2, size, Some(&[at(0)])), Some(vec![at(0), at(20)]));
        assert_eq!(past.owes(3, size, Some(&[at(0)])), Some(vec![at(0), at(20), at(10)]));
        assert_eq!(past.owes(4, size, Some(&[at(0)])), None, "it was painted whole since, and nothing is known before");
        assert_eq!(past.owes(1, size, None), None);
        assert_eq!(past.owes(1, other, Some(&[at(0)])), None);
        past.forgets();
        assert_eq!(past.owes(1, size, Some(&[at(0)])), None);
        for _ in 0..9 {
            past.shows(size, Some(Vec::new()));
        }
        assert_eq!(past.owes(4, size, Some(&[])), Some(Vec::new()));
        assert_eq!(past.owes(5, size, Some(&[])), None);
    }

    #[test]
    fn a_part_of_a_frame_leaves_the_rest_of_the_window_as_it_stands() {
        let (mut pixels, mut sheet) = (vec![0x0011_2233; 20], Sheet::default());
        assert!(sheet.holds(20));
        let boxes = [IRect::from_xywh(1, 1, 2, 1), IRect::from_xywh(4, 3, 1, 1)];
        assert!(painted_in(&mut pixels, sheet.pixels(), (5, 4), &boxes, |canvas| {
            canvas.clear(Color::from_rgb(1, 2, 3));
        }));
        let own: Vec<usize> = pixels.iter().enumerate().filter(|(_, p)| **p == 0x0001_0203).map(|(i, _)| i).collect();
        assert_eq!(own, [6, 7, 19]);
        assert!(pixels.iter().enumerate().all(|(i, p)| own.contains(&i) || *p == 0x0011_2233));
    }

    /// What `draws` answered, and whether the window then holds the frame numbered last: each frame paints its number in the boxes it is given.
    struct Empties {
        drawing: Drawing,
        frame: u8,
        whole: Vec<u32>,
        given: Option<Vec<IRect>>,
    }

    const OWN: (u32, u32) = (40, 30);

    impl Empties {
        /// The next frame, in which `changed` is another colour. Painted on a canvas that other things are drawn on besides, outside its boxes.
        fn draws(&mut self, changed: Option<&[IRect]>) -> Option<Painted> {
            self.frame += 1;
            let of = |r: &IRect, x: i32, y: i32| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
            let own = 0x0001_0101 * u32::from(self.frame);
            for (at, point) in self.whole.iter_mut().enumerate() {
                let (x, y) = ((at % 40) as i32, (at / 40) as i32);
                if changed.is_none_or(|all| all.iter().any(|one| of(one, x, y))) {
                    *point = own;
                }
            }
            let (whole, given) = (self.whole.clone(), &mut self.given);
            let mut buffer = vec![0; self.whole.len()];
            let answer = self.drawing.draws((&mut buffer, None), OWN, changed, |canvas, boxes| {
                *given = boxes.map(<[IRect]>::to_vec);
                // What is outside of its boxes is rubbish, and stays on the sheet.
                canvas.clear(Color::MAGENTA);
                for (at, point) in whole.iter().enumerate() {
                    let (x, y) = ((at % 40) as i32, (at / 40) as i32);
                    if boxes.is_none_or(|all| all.iter().any(|one| of(one, x, y))) {
                        let grey = (point & 0xff) as u8;
                        let paint = Paint::default().set_color(Color::from_rgb(grey, grey, grey)).clone();
                        canvas.draw_irect(IRect::from_xywh(x, y, 1, 1), &paint);
                    }
                }
            });
            assert!(buffer == self.whole, "frame {}", self.frame);
            self.drawing.past.shows(OWN, changed.map(<[IRect]>::to_vec));
            answer
        }
    }

    /// As on a Mac.
    #[test]
    fn where_every_buffer_is_empty_a_part_is_painted_in_the_frame_that_stood() {
        let one = [IRect::from_xywh(3, 4, 9, 5)];
        let other = [IRect::from_xywh(20, 4, 9, 5), IRect::from_xywh(0, 20, 40, 1)];
        let all = IRect::from_xywh(0, 0, 40, 30);
        let mut window = Empties { drawing: Drawing::default(), frame: 0, whole: vec![0; 40 * 30], given: None };
        assert_eq!(window.draws(Some(&one)), Some(Painted::Whole), "nothing stood before the first");
        assert!(window.given.is_none() && window.drawing.stood.0.is_none(), "and a whole one is copied nowhere");
        assert_eq!(window.draws(Some(&one)), Some(Painted::Part(one.to_vec())));
        assert_eq!(window.given, Some(vec![all]), "the first part is all of it, kept");
        assert_eq!(window.draws(Some(&other)), Some(Painted::Part(other.to_vec())));
        assert_eq!(window.given, Some(other.to_vec()), "and the next a part");
        assert_eq!(window.draws(Some(&[])), Some(Painted::Part(Vec::new())));
        assert_eq!(window.draws(None), Some(Painted::Whole));
        assert!(window.drawing.stood.0.is_none() && window.drawing.sheet.0.is_none(), "a whole one lets go of both");
        window.draws(Some(&one));
        window.draws(Some(&other));
        window.drawing.forgets();
        assert!(window.drawing.stood.0.is_none());
        assert_eq!(window.draws(Some(&one)), Some(Painted::Whole), "what was lost is painted whole");
    }

    #[test]
    fn a_sheet_is_clear_when_it_is_made_and_made_anew_for_another_size() {
        let mut sheet = Sheet::default();
        assert!(sheet.pixels().is_empty());
        assert!(sheet.holds(20) && sheet.pixels() == [0; 20]);
        sheet.pixels()[3] = 7;
        assert!(sheet.holds(20) && sheet.pixels()[3] == 7, "the same one");
        assert!(sheet.holds(21) && sheet.pixels() == [0; 21]);
        sheet.lets_go();
        assert!(sheet.pixels().is_empty());
        assert!(!sheet.holds(0) || sheet.pixels().is_empty());
    }

    /// Let go of, a sheet's memory is the system's again, however often one was made: the allocator would keep the second and all after it.
    /// Another test beside this one may be given a place just left, so most of them are asked for and not every one.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_sheet_let_go_of_is_the_systems_again() {
        let held = |at: usize| {
            let maps = std::fs::read_to_string("/proc/self/maps").expect("what this program has");
            maps.lines().any(|line| {
                let ends = line.split_once(' ').and_then(|(ends, _)| ends.split_once('-')).expect("where it lies");
                let [from, to] = [ends.0, ends.1].map(|end| usize::from_str_radix(end, 16).expect("a place"));
                (from..to).contains(&at)
            })
        };
        let gone = |_: &i32| {
            let mut sheet = Sheet::default();
            assert!(sheet.holds(1920 * 1080));
            let at = sheet.pixels().as_ptr().addr();
            sheet.pixels().fill(1);
            assert!(held(at));
            sheet.lets_go();
            !held(at)
        };
        assert!((0..9).filter(gone).count() > 5, "still this program's");
    }

    #[test]
    fn a_window_with_too_little_room_for_its_frame_paints_none() {
        assert!(!painted(&mut [0; 11], (4, 3), |_| panic!("painted")));
    }
}
