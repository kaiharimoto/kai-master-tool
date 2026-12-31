//! What the app costs a frame on a machine with no graphics card, measured and never held to a number a machine might miss: every
//! state of every page the studio's lists have at a desk, and what a hand does most.
//! `taskset -c 0,1 cargo test --release -p neue-pages --test weak_machine -- --ignored --nocapture --test-threads=1`.
//! `NEUE_ONLY=<words>` measures the states with those words in their names.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::decks::shots_of;
use common::frame::Framed;
use common::hands::Hands;
use common::table::Table;
use common::window::Window;
use neue_core::duel::state::PileKind;
use neue_kit::kit::Kit;
use neue_kit::layout::Placed;
use neue_kit::tokens::Look;
use neue_pages::above::{self, Above};
use neue_pages::builder::Form;
use neue_pages::chessy::pictures::Pictures;
use neue_pages::chessy::stage;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::fingers::{Finger, FingerPhase};
use neue_pages::ground::WindowGround;
use neue_pages::shell::{App, Drawn, PageId, SETTLES, Shell};
use neue_pages::showcase;
use skia_safe::{Canvas, Color, Image, Paint, PaintStyle, Rect, Surface, surfaces};

const SIZE: (i32, i32) = (1920, 1080);
const PAGES: [&str; 14] = [
    "ai", "building", "decks", "duel", "effects", "foil", "mapper", "present", "reader", "settings", "setup", "ways",
    "world", "zen",
];

fn only(name: &str) -> bool {
    std::env::var("NEUE_ONLY").map_or(true, |only| only.split(',').any(|only| name.contains(only)))
}

fn ms(of: Duration) -> f64 {
    of.as_secs_f64() * 1_000.0
}

fn middle(mut of: Vec<f64>) -> f64 {
    of.sort_by(f64::total_cmp);
    of.get(of.len() / 2).copied().unwrap_or_default()
}

/// A page painted as the window paints it.
fn paint(app: &App, kit: &Kit, placed: &mut Placed, (ground, on): (&mut WindowGround, &Canvas)) {
    let material = (app.look().0 == Look::Material).then(|| &app.settings().material);
    app.faces.lights().paints(on);
    ground.paint(on, kit, material, SIZE, placed);
    app.faces.lights().settle();
}

/// Every state at a desk: its first frame, one laid out and painted again, one painted alone, and one after a turn of the wheel.
#[test]
#[ignore = "a measurement"]
fn every_page() {
    for page in PAGES {
        for shot in shots_of(page) {
            let name = format!("{page}/{}", shot.name);
            if !only(&name) || (shot.number("width", 1920.0), shot.number("height", 1080.0)) != (1920.0, 1080.0) {
                continue;
            }
            let mut scene = shot.scene();
            let framed = &mut scene.framed;
            if framed.size != SIZE {
                continue;
            }
            // The studio draws most without foil; a new profile has it.
            if page != "foil" && page != "zen" && std::env::var("NEUE_NO_FOIL").is_err() {
                framed.app.update_settings(|s| s.foil = "holo".into());
            }
            let kit = framed.kit();
            let mut surface = surfaces::raster_n32_premul(SIZE).expect("a surface");
            let mut ground = WindowGround::default();
            let mut turn = |shell: &Shell, app: &App| {
                let begun = Instant::now();
                let mut placed = shell.lay_out(&kit, app, SIZE.0, SIZE.1);
                let laid = begun.elapsed();
                paint(app, &kit, &mut placed, (&mut ground, surface.canvas()));
                (placed, ms(laid), ms(begun.elapsed()))
            };
            let first = turn(&framed.shell, &framed.app).2;
            let again: Vec<_> = (0..7).map(|_| turn(&framed.shell, &framed.app)).collect();
            let laid = middle(again.iter().map(|t| t.1).collect());
            let whole = middle(again.iter().map(|t| t.2).collect());
            // The wheel over whatever it turns, the worst of them.
            let mut wheel: Option<f64> = None;
            let mut time = 1_000_000;
            for at in [(0.12, 0.6), (0.3, 0.6), (0.5, 0.6), (0.7, 0.6), (0.88, 0.6)] {
                let at = (SIZE.0 as f32 * at.0, SIZE.1 as f32 * at.1);
                let mut placed = turn(&framed.shell, &framed.app).0;
                let mut took = Vec::new();
                for i in 0..8 {
                    time += 400;
                    let begun = Instant::now();
                    let was = framed.app.scrolls.clone();
                    let notches = if i % 4 < 2 { 1.0 } else { -1.0 };
                    let drawn = Drawn { placed: &placed, size: SIZE, density: 1.0 };
                    framed.shell.input(&mut framed.app, &drawn, Input::Moved(at.0, at.1), time);
                    let turned = Wheel { notches, shift: false, system: WheelSystem::Linux, lines: 3.0 };
                    framed.shell.input(&mut framed.app, &drawn, Input::Wheel(turned), time);
                    if framed.app.scrolls == was {
                        break;
                    }
                    placed = turn(&framed.shell, &framed.app).0;
                    took.push(ms(begun.elapsed()));
                }
                if took.len() > 2 {
                    wheel = Some(wheel.unwrap_or_default().max(middle(took)));
                }
            }
            let wheel = wheel.map_or("-".to_string(), |ms| format!("{ms:.1}"));
            println!("PAGE {name} first {first:.1} again {whole:.1} of it laid {laid:.1} wheel {wheel}");
        }
    }
}

/// Art with something on it: a flat picture costs less than a card's.
fn art((w, h): (i32, i32), id: i32) -> Image {
    let mut surface = surfaces::raster_n32_premul((w, h)).expect("a surface");
    let canvas = surface.canvas();
    let k = w as f32 / 813.0;
    canvas.scale((k, k)).clear(Color::from_rgb(200, 170, 110));
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_color(Color::from_rgb(40, 60, 110));
    canvas.draw_rect(Rect::new(90.0, 210.0, 723.0, 845.0), &paint);
    paint.set_style(PaintStyle::Stroke);
    for i in 0..90_u8 {
        let t = f32::from(i);
        paint.set_stroke_width(1.0 + t % 5.0);
        paint.set_color(Color::from_rgb(i.wrapping_mul(37), 255 - i, i.wrapping_mul(91).wrapping_add(id as u8)));
        canvas.draw_circle((400.0 + (t * 1.7).sin() * 200.0, 520.0 + (t * 2.3).cos() * 210.0), 20.0 + t * 0.9, &paint);
        canvas.draw_line((95.0, 215.0 + t * 7.0), (720.0, 840.0 - t * 7.0), &paint);
    }
    surface.image_snapshot()
}

/// The pictures of a deck and its pool, and the foil a new profile has.
fn arted(hands: &mut Hands) {
    dressed(&mut hands.app);
    hands.lay_out();
}

fn dressed(app: &mut App) {
    let ids: Vec<i32> = app.builder.cards.cards().iter().map(|card| card.id.0).collect();
    for id in ids {
        app.faces.put(id, art((168, 246), id % 251));
    }
    app.update_settings(|s| s.foil = "holo".into());
}

/// `turns` of what `does` does, each laid out and painted as the window would.
fn frames(name: &str, hands: &mut Hands, turns: i32, mut does: impl FnMut(&mut Hands, i32)) {
    if !only(name) {
        return;
    }
    let mut surface: Surface = surfaces::raster_n32_premul(hands.size).expect("a surface");
    let mut took = Vec::new();
    let mut inputs = Vec::new();
    for i in 0..turns {
        hands.clock += 17;
        hands.app.ambient.input(hands.clock);
        let begun = Instant::now();
        does(hands, i);
        hands.dispatch(Input::Tick);
        inputs.push(ms(begun.elapsed()));
        hands.app.faces.lights().paints(surface.canvas());
        hands.page.paint(surface.canvas());
        hands.app.faces.lights().settle();
        stage::painted(&hands.app, hands.clock);
        took.push(ms(begun.elapsed()));
    }
    let first = took.remove(0);
    let mut slow = took.clone();
    slow.sort_by(f64::total_cmp);
    let slow = slow[slow.len() * 9 / 10];
    println!(
        "HAND {name} first {first:.1} middle {:.1} slowest tenth {slow:.1} of it before painting {:.1}",
        middle(took),
        middle(inputs)
    );
}

fn moved(hands: &mut Hands, at: (f32, f32)) {
    hands.dispatch(Input::Moved(at.0, at.1));
}

#[test]
#[ignore = "a measurement"]
fn what_a_hand_does() {
    for (size, density, of) in [(SIZE, 1.0, "1080"), ((3840, 2160), 2.0, "4K")] {
        let named = |name: &str| format!("{name} {of}");
        let mut desk = Window::over(Form::Desk, size, density, PageId::Builder);
        arted(&mut desk.hands);
        frames(&named("builder at rest"), &mut desk.hands, 20, |_, _| {});
        let r = desk.hands.rect("card:main:13");
        let along = |i: i32| (r[0] + 6.0 + (r[2] - r[0] - 12.0) * (i % 30) as f32 / 30.0, r[1] + 30.0 * density);
        frames(&named("pointer over a card"), &mut desk.hands, 60, |h, i| moved(h, along(i)));
        let far = desk.hands.rect("card:main:0");
        let across = |i: i32| (far[0] + 20.0 + (r[2] - far[0]) * i as f32 / 60.0, far[1] + 30.0 * density);
        frames(&named("pointer across the deck"), &mut desk.hands, 60, |h, i| moved(h, across(i)));
        moved(&mut desk.hands, across(0));
        desk.hands.dispatch(Input::Pressed(across(0).0, across(0).1, Button::Primary, false));
        frames(&named("card carried"), &mut desk.hands, 60, |h, i| moved(h, (across(i).0, across(i).1 + i as f32)));
        desk.hands.dispatch(Input::Released(across(0).0, across(0).1, Button::Primary));
        desk.hands.wait(1_000);
        let pool = (110.0 * density, 700.0 * density);
        frames(&named("pool scrolled"), &mut desk.hands, 40, |h, i| {
            moved(h, pool);
            let notches = if i % 8 < 4 { 1.0 } else { -1.0 };
            h.dispatch(Input::Wheel(Wheel { notches, shift: false, system: WheelSystem::Linux, lines: 3.0 }));
        });
        // A card full screen, the pointer moving: whole, and its art alone.
        let id = desk.hands.app.builder.deck.main[0];
        let card = desk.hands.app.builder.cards.by_id(id).expect("in the pool").clone();
        showcase::open(&mut desk.hands.app, &card);
        desk.hands.app.faces.put_whole(id.0, art((813, 1185), 3));
        desk.hands.lay_out();
        desk.hands.wait(400);
        let about = |i: i32| (size.0 as f32 * (0.3 + i as f32 * 0.006), size.1 as f32 * (0.4 + i as f32 * 0.004));
        frames(&named("card full screen"), &mut desk.hands, 60, |h, i| moved(h, about(i)));
        desk.click("showcase:art");
        frames(&named("its art full screen"), &mut desk.hands, 60, |h, i| moved(h, about(i)));

        let mut table = Table::over(Window::bare(Form::Desk, size, density)).begun();
        arted(&mut table.window.hands);
        frames(&named("duel at rest"), &mut table.window.hands, 20, |_, _| {});
        let card = table.hand(table.bottom())[0];
        let from = table.card(card);
        frames(&named("duel, pointer along a hand"), &mut table.window.hands, 60, |h, i| {
            moved(h, (from.0 + i as f32 * 6.0 * density, from.1));
        });
        let pile = table.at_pile(table.bottom(), PileKind::Deck);
        table.lift(from, pile);
        frames(&named("duel, card carried"), &mut table.window.hands, 60, |h, i| {
            moved(h, (from.0 + i as f32 * 5.0 * density, from.1 - i as f32 * 5.0 * density));
        });

        let mut window = Window::over(Form::Desk, size, density, PageId::Builder);
        let hands = &mut window.hands;
        hands.app.update_settings(|s| s.ai.persona = "chessy".into());
        let drawn = Drawn { placed: &hands.page, size: hands.size, density };
        stage::open_petting(&mut hands.app, &drawn, hands.clock);
        hands.app.with(|pictures: &mut Pictures, _| {
            while pictures.here().is_none() {
                pictures.follow();
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        hands.app.ambient.input(hands.clock);
        window.settled();
        window.hands.wait(1_500);
        frames(&named("Chessy's room"), &mut window.hands, 90, |_, _| {});
    }
}

/// A state of a page, and what a hand does to it as the window answers: heard, laid out until nothing more is asked, painted.
struct Tried {
    framed: Framed,
    kit: Kit,
    placed: Placed,
    ground: WindowGround,
    above: Option<Above>,
    was: Option<(Placed, Above)>,
    surface: Surface,
    /// Where what changed is painted, before it is put in `surface`.
    sheet: Surface,
    time: i64,
    /// How many frames were painted in part, of how many.
    parted: (u32, u32),
}

impl Tried {
    /// How long a frame took in which `input` came, the clock's turn after it as a window has it (the cards near a hand lean by that, and
    /// a light goes on), and whether anything was drawn for it.
    fn does(&mut self, input: Input<'_>) -> Option<f64> {
        self.time += 17;
        self.framed.app.ambient.input(self.time);
        let begun = Instant::now();
        let heard = self.hears(input);
        let turned = self.hears(Input::Tick);
        let shone = self.framed.app.faces.lights().take_repaint();
        (heard || turned || shone).then(|| {
            self.paints();
            ms(begun.elapsed())
        })
    }

    /// `input` heard and the page laid out for it: whether it is to be drawn.
    fn hears(&mut self, input: Input<'_>) -> bool {
        let size = self.framed.size;
        let drawn = Drawn { placed: &self.placed, size, density: self.kit.density };
        let outcome = self.framed.shell.input(&mut self.framed.app, &drawn, input, self.time);
        for _ in 0..SETTLES {
            if !outcome.redraw {
                break;
            }
            let placed = self.framed.shell.lay_out(&self.kit, &self.framed.app, size.0, size.1);
            let before = std::mem::replace(&mut self.placed, placed);
            self.was = self.above.take().map(|above| (before, above)).or(self.was.take());
            let drawn = Drawn { placed: &self.placed, size, density: self.kit.density };
            if !self.framed.shell.settle(&mut self.framed.app, &drawn) {
                break;
            }
        }
        outcome.redraw || outcome.repaint
    }

    fn paints(&mut self) {
        let (app, size) = (&self.framed.app, self.framed.size);
        let (kit, lights) = (&self.kit, app.faces.lights());
        let material = (app.look().0 == Look::Material).then(|| &app.settings().material);
        let of = (&self.framed.shell, app);
        self.parted.1 += 1;
        let (begun, shaded) = (Instant::now(), lights.shaded_anew());
        // `WHOLE`: as it was before a part of a page could be painted.
        let mut was = self.was.take();
        let was = was.as_mut().map(|(page, above)| (&*page, std::mem::take(above)));
        let boxes = above::changed(&mut self.ground, &mut self.above, (kit, material), of, (&self.placed, was), size)
            .filter(|_| std::env::var("WHOLE").is_err());
        let asked = ms(begun.elapsed());
        let drew = boxes.clone();
        if let Some(boxes) = boxes {
            self.parted.0 += 1;
            lights.paints_in(&boxes);
            self.ground.paint_in(self.sheet.canvas(), kit, &mut self.placed, &boxes);
            lights.painted_in();
            above::draw(self.sheet.canvas(), kit, of, &self.placed, size);
            // Row by row, as the window's own buffer is given them.
            let wide = size.0 as usize * 4;
            let from = self.sheet.peek_pixels().expect("pixels");
            let mut to = self.surface.peek_pixels().expect("pixels");
            let (from, to) = (from.bytes().expect("bytes"), to.bytes_mut().expect("bytes"));
            for one in boxes {
                for y in one.top as usize..one.bottom as usize {
                    let row = y * wide + one.left as usize * 4..y * wide + one.right as usize * 4;
                    to[row.clone()].copy_from_slice(&from[row]);
                }
            }
        } else {
            lights.paints(self.surface.canvas());
            self.ground.paint_again(self.surface.canvas(), kit, &mut self.placed);
            above::draw(self.surface.canvas(), kit, of, &self.placed, size);
        }
        if std::env::var("SAY").is_ok() {
            let anew = lights.shaded_anew() - shaded;
            println!("  frame {:.1} asked {asked:.1} shaded {anew} {drew:?}", ms(begun.elapsed()));
        }
        lights.settle();
    }
}

/// Everything a hand does most, on every state of every page, at 3840 by 2160 or (`PHONE`) on a phone's 1080 by 2400: the page
/// opened, the pointer moved over it, and the wheel turned or a finger drawn along it. A line for each, for a table to be made of.
#[test]
#[ignore = "a measurement"]
fn what_is_slowest_on_each_page() {
    let phone = std::env::var("PHONE").is_ok();
    let pages = [
        "ai", "building", "decks", "duel", "effects", "foil", "format", "frame", "mapper", "prep", "present", "reader",
        "rules", "settings", "setup", "shootout", "siding", "takes", "ways", "world", "zen",
    ];
    for page in pages {
        for mut shot in shots_of(page) {
            let name = format!("{page}/{}", shot.name);
            let own = shot.number("width", 0.0) as i32;
            if !only(&name) || (if phone { own != 1080 } else { ![0, 1920].contains(&own) }) {
                continue;
            }
            if !phone {
                shot.args.retain(|arg| !["--width", "--height", "--density"].iter().any(|own| arg.starts_with(own)));
                shot.args.extend(["--width=3840", "--height=2160", "--density=2"].map(String::from));
            }
            let mut framed = shot.scene().framed;
            // Beside Kotlin's studio, which has no pictures: `PLAIN`.
            if std::env::var("PLAIN").is_ok() {
                framed.app.update_settings(|s| s.foil = "holo".into());
            } else {
                dressed(&mut framed.app);
            }
            let size = framed.size;
            let kit = framed.kit();
            let surface = surfaces::raster_n32_premul(size).expect("a surface");
            let begun = Instant::now();
            let placed = framed.shell.lay_out(&kit, &framed.app, size.0, size.1);
            let laid = ms(begun.elapsed());
            let sheet = surfaces::raster_n32_premul(size).expect("a sheet");
            let ground = WindowGround::default();
            let (above, was, parted) = (None, None, (0, 0));
            let mut tried = Tried { framed, kit, placed, ground, above, was, surface, sheet, time: 1_000_000, parted };
            tried.paints();
            let first = ms(begun.elapsed());
            let begun = Instant::now();
            tried.paints();
            let again = ms(begun.elapsed());
            let at = |x: f32, y: f32| (size.0 as f32 * x, size.1 as f32 * y);
            let turns = [0.1, 0.3, 0.5, 0.7, 0.9].map(|x| at(x, 0.55));
            let mut moves = Vec::new();
            let mut lists: Vec<f64> = Vec::new();
            if phone {
                for (id, x) in [0.2, 0.5, 0.8].into_iter().enumerate() {
                    let id = id as i32;
                    let mut took = Vec::new();
                    let finger = |tried: &mut Tried, phase, y: f32| {
                        let (x, y) = at(x, y);
                        let time = tried.time + 17;
                        tried.does(Input::Finger(Finger { id, phase, x, y, time }))
                    };
                    finger(&mut tried, FingerPhase::Down, 0.75);
                    for i in 1..14 {
                        took.extend(finger(&mut tried, FingerPhase::Moved, 0.75 - i as f32 * 0.02).filter(|_| i > 2));
                    }
                    finger(&mut tried, FingerPhase::Cancelled, 0.5);
                    if took.len() > 6 {
                        lists.push(middle(took));
                    }
                }
            } else {
                // `WHEEL`: the wheel alone, for a profile of it.
                for i in (0..40).filter(|_| std::env::var("WHEEL").is_err()) {
                    let (x, y) = at(0.05 + 0.0225 * i as f32, 0.25 + 0.012 * i as f32);
                    moves.extend(tried.does(Input::Moved(x, y)));
                }
                for (x, y) in turns {
                    tried.does(Input::Moved(x, y));
                    let mut took = Vec::new();
                    for i in 0..8 {
                        let notches = if i % 4 < 2 { 1.0 } else { -1.0 };
                        let turned = Wheel { notches, shift: false, system: WheelSystem::Linux, lines: 3.0 };
                        took.extend(tried.does(Input::Wheel(turned)));
                    }
                    if took.len() > 3 {
                        lists.push(middle(took));
                    }
                }
            }
            let parted = format!("{} of {} in part", tried.parted.0, tried.parted.1);
            moves.sort_by(f64::total_cmp);
            let slow = moves.get(moves.len() * 9 / 10).copied().unwrap_or_default();
            let list = lists.into_iter().fold(0.0, f64::max);
            println!(
                "TRIED {name} first {first:.1} laid {laid:.1} again {again:.1} moves {slow:.1} middle {:.1} lists {list:.1} {parted}",
                middle(moves)
            );
        }
    }
}
