//! A page painted again only where it changed (`neue_kit::part`) is the page painted whole, to the last point: every state the
//! studio's lists have, painted in boxes of all sizes over a colour no page has; and two of the same page played by one hand at random,
//! the one painted as a window paints it and the other whole.
//!
//! What runs by itself is a little of each page: a state or so in a few boxes, and a short play whose seed caught something. The long
//! plays, every state in boxes and six states of each page under sixty turns, are the module `long`'s, some four minutes of four cores:
//! `cargo test --release -p neue-pages --test partly -- --ignored long`, and with `NEUE_ALL=1` every state is played.

use neue_pages_common as common;

use std::ops::Range;

use common::decks::{Shot, shots_of};
use common::frame::Framed;
use neue_kit::kit::Kit;
use neue_kit::layout::Placed;
use neue_kit::tokens::Look;
use neue_pages::above::{self, Above};
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::ground::WindowGround;
use neue_pages::shell::{Drawn, SETTLES};
use skia_safe::{Color, IRect, Image, Surface, surfaces};

/// What is on a surface, four bytes a pixel and a row after another: kept as bytes, since a debug build takes its time over each number.
type Pixels = Vec<u8>;

fn pixels(surface: &mut Surface) -> Pixels {
    surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec()
}

/// Where the row `y` of `one` lies in the pixels of a window `wide` across.
fn row(one: &IRect, y: i32, wide: i32) -> Range<usize> {
    (y * wide + one.left) as usize * 4..(y * wide + one.right) as usize * 4
}

/// The first pixel two of them part in, and what each has there.
fn parts(one: &[u8], other: &[u8]) -> Option<(usize, String)> {
    let at = one.iter().zip(other).position(|(one, other)| one != other)? / 4;
    Some((at, format!("{:02x?} for {:02x?}", &one[at * 4..at * 4 + 4], &other[at * 4..at * 4 + 4])))
}

struct Page {
    framed: Framed,
    kit: Kit,
    placed: Placed,
    ground: WindowGround,
}

impl Page {
    fn of(mut framed: Framed, foiled: bool) -> Self {
        if foiled {
            framed.app.update_settings(|s| s.foil = "holo".into());
        }
        let kit = framed.kit();
        let placed = framed.shell.lay_out(&kit, &framed.app, framed.size.0, framed.size.1);
        Page { framed, kit, placed, ground: WindowGround::default() }
    }

    /// Where it changed since it was last painted; none for all of it.
    fn changed(&mut self) -> Option<Vec<IRect>> {
        let app = &self.framed.app;
        let material = (app.look().0 == Look::Material).then(|| &app.settings().material);
        self.framed.app.faces.lights().asks();
        self.ground.changed(&self.kit, material, self.framed.size, (&self.placed, Some(&self.placed)))
    }

    fn whole(&mut self) -> Pixels {
        let mut surface = surfaces::raster_n32_premul(self.framed.size).expect("a surface");
        self.framed.app.faces.lights().paints(surface.canvas());
        self.ground.paint_again(surface.canvas(), &self.kit, &mut self.placed);
        self.framed.app.faces.lights().settle();
        pixels(&mut surface)
    }

    fn partly(&mut self, boxes: &[IRect]) -> Pixels {
        let mut surface = surfaces::raster_n32_premul(self.framed.size).expect("a surface");
        surface.canvas().clear(Color::MAGENTA);
        let lights = self.framed.app.faces.lights();
        lights.paints_in(boxes);
        assert!(self.ground.paint_in(surface.canvas(), &self.kit, &mut self.placed, boxes));
        lights.painted_in();
        lights.settle();
        pixels(&mut surface)
    }
}

/// Which of `all` states are looked at, `most` of them and spread over the list; all of them where there is no most.
fn some_of(all: usize, most: Option<usize>) -> impl Fn(usize) -> bool {
    let every = most.map_or(1, |most| all.div_ceil(most).max(1));
    move |at| at % every == 0
}

/// `tries` boxes of `states` states of `page`, or of each, of its own size, and with foil on its cards too.
fn painted_in_boxes(page: &str, states: Option<usize>, tries: i32) {
    let only = std::env::var("NEUE_ONLY").unwrap_or_default();
    let mut seed = 0x2545_f491_u32;
    let mut roll = |to: i32| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed % to.max(1).unsigned_abs()) as i32
    };
    let (mut told, mut silent, mut floats) = (0, Vec::new(), Vec::new());
    let all = shots_of(page);
    let looked = some_of(all.len(), states);
    for (_, shot) in all.iter().enumerate().filter(|(at, _)| looked(*at)) {
        let name = format!("{page}/{}", shot.name);
        if !name.contains(&only) {
            continue;
        }
        for foiled in [false, true] {
            let mut own = Page::of(shot.scene().framed, foiled);
            let size = own.framed.size;
            // Painted once for the faces that are kept, and for the pictures that are asked for as it is.
            own.changed();
            own.whole();
            let first = own.changed();
            if !own.placed.is_told() {
                assert_eq!(first, None);
                silent.push(shot.name.clone());
                continue;
            }
            let whole = own.whole();
            // One whose cards float is drawn otherwise in every painting: there is nothing to hold it to but its twin, below.
            if own.changed() != Some(Vec::new()) {
                floats.push(shot.name.clone());
                continue;
            }
            told += 1;
            for i in 0..tries {
                let mut boxes = Vec::new();
                for _ in 0..=roll(3) {
                    let most = if i % 4 == 3 { size.0 / 2 } else { 220 };
                    let (w, h) = (1 + roll(most), 1 + roll(most.min(size.1 - 1)));
                    neue_kit::part::join(&mut boxes, IRect::from_xywh(roll(size.0 - w), roll(size.1 - h), w, h));
                }
                own.changed();
                let partly = own.partly(&boxes);
                for one in &boxes {
                    for y in one.top..one.bottom {
                        let row = row(one, y, size.0);
                        if partly[row.clone()] != whole[row.clone()] {
                            let (at, what) = parts(&partly[row.clone()], &whole[row]).expect("they part");
                            panic!("{name}, foil {foiled}: {what} at {}, {y} of {one:?}", at as i32 + one.left);
                        }
                    }
                }
            }
        }
    }
    silent.dedup();
    floats.dedup();
    println!("{page}: {told} painted in part; whole: {silent:?}; afloat: {floats:?}");
}

/// A page in its window: what the window shows, painted as it is asked for, in part where that will do.
struct Window {
    page: Page,
    above: Option<Above>,
    /// The page that was painted before this one was laid out, and what stood over it.
    was: Option<(Placed, Above)>,
    shows: Pixels,
    /// Whether it is painted whole every time.
    whole: bool,
    /// How many frames were painted whole and how many in part, and how much of the window those were.
    frames: (u32, u32, f64),
}

impl Window {
    fn of(framed: Framed, whole: bool) -> Self {
        let (page, shows) = (Page::of(framed, true), Vec::new());
        Window { page, above: None, was: None, shows, whole, frames: (0, 0, 0.0) }
    }

    /// Laid out again, until nothing more is asked.
    fn lays_out(&mut self) {
        let Page { framed, kit, placed, .. } = &mut self.page;
        let size = framed.size;
        for _ in 0..SETTLES {
            let before = std::mem::replace(placed, framed.shell.lay_out(kit, &framed.app, size.0, size.1));
            self.was = self.above.take().map(|above| (before, above)).or(self.was.take());
            framed.app.faces.settle();
            let drawn = Drawn { placed, size, density: kit.density };
            if !framed.shell.settle(&mut framed.app, &drawn) {
                break;
            }
        }
    }

    /// One input, and the frame it leads to.
    fn does(&mut self, input: Input<'_>, time: i64) {
        let Page { framed, kit, placed, .. } = &mut self.page;
        let drawn = Drawn { placed, size: framed.size, density: kit.density };
        let outcome = framed.shell.input(&mut framed.app, &drawn, input, time);
        if outcome.redraw {
            self.lays_out();
        }
        let shone = self.page.framed.app.faces.lights().take_repaint();
        let Page { framed, placed, .. } = &self.page;
        let stands = self.above.as_ref().is_some_and(|above| above.is_as((&framed.shell, &framed.app), placed));
        if outcome.redraw || outcome.repaint || shone || !stands {
            self.paints();
        }
    }

    fn paints(&mut self) {
        let Page { framed, kit, placed, ground } = &mut self.page;
        let (size, app) = (framed.size, &framed.app);
        let material = (app.look().0 == Look::Material).then(|| &app.settings().material);
        let of = (&framed.shell, app);
        let mut surface = surfaces::raster_n32_premul(size).expect("a surface");
        let lights = app.faces.lights();
        let boxes = if self.whole {
            lights.paints(surface.canvas());
            ground.paint(surface.canvas(), kit, material, size, placed);
            self.above = Some(Above::of(kit, of, placed, size));
            None
        } else {
            let mut was = self.was.take();
            let was = was.as_mut().map(|(page, above)| (&*page, std::mem::take(above)));
            let boxes = above::changed(ground, &mut self.above, (kit, material), of, (placed, was), size);
            if let Some(boxes) = &boxes {
                surface.canvas().clear(Color::MAGENTA);
                lights.paints_in(boxes);
                assert!(ground.paint_in(surface.canvas(), kit, placed, boxes));
                lights.painted_in();
            } else {
                lights.paints(surface.canvas());
                ground.paint_again(surface.canvas(), kit, placed);
            }
            boxes
        };
        above::draw(surface.canvas(), kit, of, placed, size);
        lights.settle();
        let sheet = pixels(&mut surface);
        let Some(boxes) = boxes else {
            self.frames.0 += 1;
            self.shows = sheet;
            return;
        };
        self.frames.1 += 1;
        for one in &boxes {
            self.frames.2 += f64::from(one.width()) * f64::from(one.height()) / f64::from(size.0) / f64::from(size.1);
            for y in one.top..one.bottom {
                let row = row(one, y, size.0);
                self.shows[row.clone()].copy_from_slice(&sheet[row]);
            }
        }
    }

    /// It painted whole from what it is now, and nothing remembered.
    fn afresh(&mut self) -> Pixels {
        (self.whole, self.above, self.was) = (true, None, None);
        self.page.framed.app.faces.lights().is_not_told();
        self.paints();
        self.whole = false;
        self.shows.clone()
    }
}

/// What a hand does next, the same to both of the twins.
enum Next {
    Moves(f32, f32),
    Turns(f32),
    Presses(Button),
    Key(&'static str),
    Types,
    Leaves,
    Waits(i64),
    /// A card's picture comes, or another in place of the one there.
    Picture(usize),
    /// What is kept is let go of.
    Forgets,
}

/// [`play`] of six states of `page`, or with `NEUE_ALL` of each, sixty turns.
fn twins(page: &str) {
    let only = std::env::var("NEUE_ONLY").unwrap_or_default();
    let all = shots_of(page);
    let looked = some_of(all.len(), std::env::var("NEUE_ALL").is_err().then_some(6));
    for (at, shot) in all.iter().enumerate().filter(|(at, _)| looked(*at)) {
        if format!("{page}/{}", shot.name).contains(&only) {
            play(page, shot, (0x9e37_79b9_u32.wrapping_mul(at as u32 + 1) | 1, 60));
        }
    }
}

/// Two of the same page, `turns` of a hand at random over them, `seed` its own: held to each other after every one.
#[allow(clippy::too_many_lines)] // One hand's doings, and what is held after each.
fn play(page: &str, shot: &Shot, (mut seed, turns): (u32, i32)) {
    let (mut whole, mut partly, mut parted) = (0, 0, Vec::new());
    let mut painted = 0.0;
    {
        let name = format!("{page}/{}", shot.name);
        let mut roll = |to: i32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % to.max(1).unsigned_abs()) as i32
        };
        let mut pair = [false, true].map(|whole| {
            let mut one = Window::of(shot.scene().framed, whole);
            neue_pages::ai::face::hold_still(&mut one.page.framed.app, true);
            one.lays_out();
            one.paints();
            one
        });
        let size = pair[0].page.framed.size;
        let ids: Vec<i32> = pair[0].page.framed.app.builder.cards.cards().iter().map(|card| card.id.0).collect();
        let (mut time, mut stands) = (1_000_000, (size.0 as f32 / 3.0, size.1 as f32 / 2.0));
        for turn in 0..turns {
            time += 17;
            let next = match roll(100) {
                // Mostly a little way on, as a hand goes; now and then across the window.
                n @ 0..64 => {
                    let far = if n < 8 { size.0 } else { 60 };
                    let on = |v: f32, by: i32, most: i32| (v + by as f32).clamp(0.0, most as f32 - 1.0);
                    let (across, down) = (roll(2 * far + 1) - far, roll(2 * far + 1) - far);
                    stands = (on(stands.0, across, size.0), on(stands.1, down, size.1));
                    Next::Moves(stands.0, stands.1)
                }
                64..72 => Next::Turns(if roll(2) == 0 { 1.0 } else { -1.0 }),
                72..78 => Next::Presses(if roll(4) == 0 { Button::Secondary } else { Button::Primary }),
                78..82 => Next::Key(["tab", "down", "up", "escape", "right", "left"][roll(6) as usize]),
                82..84 => Next::Types,
                84..85 => Next::Leaves,
                85..88 if !ids.is_empty() => Next::Picture(roll(ids.len() as i32) as usize),
                88..89 => Next::Forgets,
                _ => Next::Waits([17, 65, 180, 900][roll(4) as usize]),
            };
            if let Next::Waits(ms) = next {
                time += ms;
            }
            for one in &mut pair {
                match &next {
                    Next::Moves(x, y) => one.does(Input::Moved(*x, *y), time),
                    Next::Turns(notches) => {
                        let system = WheelSystem::Linux;
                        one.does(Input::Wheel(Wheel { notches: *notches, shift: false, system, lines: 3.0 }), time);
                    }
                    Next::Presses(button) => {
                        one.does(Input::Pressed(stands.0, stands.1, *button, false), time);
                        one.does(Input::Released(stands.0, stands.1, *button), time + 40);
                    }
                    Next::Key(key) => one.does(Input::Key(key, false, false, false), time),
                    Next::Types => one.does(Input::Typed("a"), time),
                    Next::Leaves => one.does(Input::Left, time),
                    Next::Waits(_) => {}
                    Next::Picture(at) => {
                        let wide = if turn % 2 == 0 { 168 } else { 200 };
                        one.page.framed.app.faces.put(ids[*at], picture(wide, turn));
                        one.lays_out();
                        one.paints();
                    }
                    Next::Forgets => one.page.framed.app.faces.let_go(false),
                }
                one.does(Input::Tick, time + 41);
            }
            time += 41;
            if pair[0].shows == pair[1].shows {
                continue;
            }
            // A light still on its way would be drawn a moment further on.
            for _ in 0..200 {
                time += 17;
                let before = pair[0].frames;
                pair[0].does(Input::Tick, time);
                if pair[0].frames == before {
                    break;
                }
            }
            // Whether it is the page that is another, by a clock or a chance of its own, or what the window shows of it.
            let shown = pair[0].shows.clone();
            let own = pair[0].afresh();
            if shown != own {
                let ((at, what), wide) = (parts(&shown, &own).expect("they part"), size.0 as usize);
                panic!("{name}, turn {turn}: a stale point at {}, {}: {what}", at % wide, at / wide);
            }
            // From here on it is held to itself alone.
            if parted.last().is_none_or(|last: &String| !last.starts_with(&format!("{} ", shot.name))) {
                parted.push(format!("{} at {turn}", shot.name));
            }
        }
        (whole, partly) = (whole + pair[0].frames.0, partly + pair[0].frames.1);
        painted += pair[0].frames.2;
    }
    let share = painted / f64::from(partly.max(1)) * 100.0;
    println!(
        "{page}: {partly} frames in part, {share:.1} % of the window each, {whole} whole; went their own ways: {parted:?}"
    );
}

/// A made-up card's picture, of its own.
fn picture(wide: i32, of: i32) -> Image {
    let mut surface = surfaces::raster_n32_premul((wide, wide * 246 / 168)).expect("a surface");
    surface.canvas().clear(Color::from_rgb((of * 37 % 256) as u8, 90, (of * 91 % 256) as u8));
    surface.image_snapshot()
}

/// A page painted in part before it was ever painted whole: what a face is kept from is never what lies outside the boxes.
#[test]
fn no_face_is_kept_out_of_what_was_not_painted() {
    for page in ["building", "duel", "foil"] {
        let shots = shots_of(page);
        let shot = shots.iter().find(|shot| !shot.name.starts_with("shown")).expect("a state");
        // Square pictures: beside one, the page shows through the faint ink behind it.
        let page_of = || {
            let mut framed = shot.scene().framed;
            let ids: Vec<i32> = framed.app.builder.cards.cards().iter().map(|card| card.id.0).collect();
            for id in ids {
                let mut surface = surfaces::raster_n32_premul((150, 150)).expect("a surface");
                surface.canvas().clear(Color::from_rgb(90, 140, 60));
                framed.app.faces.put(id, surface.image_snapshot());
            }
            Page::of(framed, true)
        };
        let mut fresh = page_of();
        fresh.changed();
        let whole = fresh.whole();
        let mut own = page_of();
        let size = own.framed.size;
        // Boxes that cut through nearly every card there is.
        for at in (0..size.0 - 40).step_by(97) {
            own.changed();
            own.partly(&[IRect::from_xywh(at, 0, 31, size.1)]);
        }
        own.changed();
        assert!(own.whole() == whole, "{page}/{}", shot.name);
    }
}

/// A press takes the mark of what has the keys away and lays nothing out: what stands over the page is another by that alone.
#[test]
fn a_press_that_takes_the_keys_mark_away_is_seen() {
    let shots = shots_of("settings");
    let mut own = Window::of(shots.first().expect("a state").scene().framed, false);
    own.lays_out();
    own.does(Input::Key("tab", false, false, false), 1_000_000);
    let mark = |own: &Window| own.page.framed.shell.focus_mark(&own.page.placed);
    let stands = |own: &Window| {
        let Page { framed, placed, .. } = &own.page;
        own.above.as_ref().expect("it was painted").is_as((&framed.shell, &framed.app), placed)
    };
    assert!(mark(&own).is_some() && stands(&own));
    let Page { framed, kit, placed, .. } = &mut own.page;
    let drawn = Drawn { placed, size: framed.size, density: kit.density };
    let nowhere = (framed.size.0 as f32 - 2.0, framed.size.1 as f32 - 2.0);
    framed.shell.input(
        &mut framed.app,
        &drawn,
        Input::Pressed(nowhere.0, nowhere.1, Button::Primary, false),
        1_000_020,
    );
    assert!(mark(&own).is_none() && !stands(&own));
}

/// A step of Material's ground is all of the window, though the page on it stands still.
#[test]
fn another_picture_of_materials_ground_paints_all_of_the_window() {
    let shots = shots_of("frame");
    let shot = shots.iter().find(|shot| shot.name == "material").expect("Material's");
    let mut own = Page::of(shot.scene().framed, false);
    own.changed();
    own.whole();
    assert_eq!(own.changed(), Some(Vec::new()));
    let mut wall = 0;
    while !own.ground.tick(wall, true) {
        wall += 20_000_000;
        assert!(wall < 10_000_000_000, "it never moved");
    }
    assert_eq!(own.changed(), None);
}

macro_rules! pages {
    ($($name:ident)*) => {
        $(#[test]
        fn $name() {
            painted_in_boxes(stringify!($name), Some(1), 4);
        })*

        /// The long ones, at length: see the head of this file.
        mod long {
            $(#[test]
            #[ignore = "long: --release -- --ignored long"]
            fn $name() {
                super::painted_in_boxes(stringify!($name), None, 6);
                super::twins(stringify!($name));
            })*

            #[test]
            #[ignore = "long: its scenes are games judged one after another"]
            fn shootout() {
                super::painted_in_boxes("shootout", None, 6);
                super::twins("shootout");
            }
        }
    };
}

pages! {
    ai building decks duel effects foil format frame mapper prep present reader rules settings setup siding takes ways world zen
}

macro_rules! plays {
    ($($name:ident $page:literal $state:literal $seed:literal $turns:literal)*) => {
        /// Short plays, each by the state and the seed it is of.
        mod played {
            $(#[test]
            fn $name() {
                super::played($page, $state, ($seed, $turns));
            })*
        }
    };
}

fn played(page: &str, state: &str, hand: (u32, i32)) {
    let own = |name: &str| std::env::var(name).ok().and_then(|own| own.parse().ok());
    let shots = shots_of(page);
    let shot = shots.iter().find(|shot| shot.name == state).expect("a state");
    play(page, shot, (own("SEED").unwrap_or(hand.0), own("TURNS").map_or(hand.1, |turns| turns as i32)));
}

plays! {
    ai "ai" "words" 1 60
    building "building" "panes-away" 1 60
    decks "decks" "decks" 1 60
    duel "duel" "field" 1 60
    format "format" "switch" 1 60
    reader "reader" "at-text" 1 60
    siding "siding" "siding" 1 60
    takes "takes" "takes-dark" 1 60
    effects "effects" "pane" 1 60
    foil "foil" "deck" 1 60
    frame "frame" "pinned" 1 60
    mapper "mapper" "library" 1 60
    prep "prep" "plan" 1 60
    present "present" "editor" 1 60
    rules "rules" "legality" 1 60
    settings "settings" "display" 1 60
    setup "setup" "name" 1 60
    ways "ways" "narrow" 1 60
    world "world" "fresh" 1 60
    zen "zen" "quiet" 1 60
}

/// What it costs to ask a page how it stands, where it was just laid out and once more.
#[test]
#[ignore = "a measurement"]
fn what_asking_costs() {
    let only = std::env::var("NEUE_ONLY").unwrap_or_default();
    for page in ["ai", "building", "decks", "duel", "frame", "reader", "settings", "shootout", "siding", "world"] {
        for shot in shots_of(page).into_iter().filter(|shot| format!("{page}/{}", shot.name).contains(&only)).take(3) {
            let own = Page::of(shot.scene().framed, true);
            let (app, size) = (&own.framed.app, own.framed.size);
            let ask = |placed: &Placed| {
                let begun = std::time::Instant::now();
                assert!(placed.stands_drawn(size, None).is_some());
                begun.elapsed().as_secs_f64() * 1e3
            };
            let first = ask(&own.placed);
            let again = ask(&own.placed);
            let placed = own.framed.shell.lay_out(&own.kit, app, size.0, size.1);
            println!("ASKED {page}/{} first {first:.2} again {again:.2} laid out again {:.2}", shot.name, ask(&placed));
        }
    }
}
