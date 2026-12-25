//! What the app costs a frame on a machine with no graphics card, measured and never held to a number a machine might miss: every
//! state of every page the studio's lists have at a desk, and what a hand does most.
//! `taskset -c 0,1 cargo test --release -p neue-pages --test weak_machine -- --ignored --nocapture --test-threads=1`.
//! `NEUE_ONLY=<words>` measures the states with those words in their names.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::decks::shots_of;
use common::hands::Hands;
use common::table::Table;
use common::window::Window;
use neue_core::duel::state::PileKind;
use neue_kit::kit::Kit;
use neue_kit::layout::Placed;
use neue_kit::tokens::Look;
use neue_pages::builder::Form;
use neue_pages::chessy::pictures::Pictures;
use neue_pages::chessy::stage;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::ground::WindowGround;
use neue_pages::shell::{App, Drawn, PageId, Shell};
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
    let ids: Vec<i32> = hands.app.builder.cards.cards().iter().map(|card| card.id.0).collect();
    for id in ids {
        hands.app.faces.put(id, art((168, 246), id % 251));
    }
    hands.app.update_settings(|s| s.foil = "holo".into());
    hands.lay_out();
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
