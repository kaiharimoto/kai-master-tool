//! Zen played as the studio plays it (`--zen=`, `--zen-groups=`, `--zen-gap=`, `--zen-moves=`, `--zen-drags=`): a frame clock
//! advanced by hand, a sixtieth of a second at a time, and a hand that presses the window itself.

use neue_core::motion::zen::ZenPhase;
use neue_kit::layout::Placed;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::shell::Drawn;

use super::decks::Shot;
use super::frame::Framed;

/// A window with its frames counted.
struct Film<'a> {
    framed: &'a mut Framed,
    placed: Placed,
    frame: i32,
    /// Where the Main Deck's cards stand with nothing afloat, which is where the studio reads its own from.
    rests: Vec<[f32; 4]>,
}

impl Film<'_> {
    fn time(&self) -> i64 {
        1_000 + (f64::from(self.frame) * 1_000.0 / 60.0).round() as i64
    }

    fn hears(&mut self, input: Input<'_>) {
        let time = self.time();
        let drawn = Drawn { placed: &self.placed, size: self.framed.size, density: self.framed.density };
        if self.framed.shell.input(&mut self.framed.app, &drawn, input, time).redraw {
            self.placed = self.framed.lay_out();
        }
    }

    fn run(&mut self, frames: i32) {
        for _ in 0..frames {
            self.frame += 1;
            self.hears(Input::Tick);
        }
    }

    /// Where a point of a gesture is: a part of the window, or `k12` the middle of the card called 12, and so much from there.
    fn point(&self, at: &str) -> (f32, f32) {
        let (width, height) = (self.framed.size.0 as f32, self.framed.size.1 as f32);
        let parts = |of: &str| {
            let (x, y) = of.split_once(',').expect("x,y");
            (x.parse::<f32>().expect("a part") * width, y.parse::<f32>().expect("a part") * height)
        };
        let Some(card) = at.strip_prefix('k') else { return parts(at) };
        let (key, by) = card.split_once('+').map_or((card, (0.0, 0.0)), |(key, by)| (key, parts(by)));
        let key: i32 = key.parse().expect("a card");
        let zen = &self.framed.app.zen.layer;
        let (about, stage) = zen.stage();
        let (r, put) = (self.rests[key as usize], zen.put(key));
        let middle = (f32::midpoint(r[0], r[2]) + put.0, f32::midpoint(r[1], r[3]) + put.1);
        let (x, y) = stage.apply(middle, about, 1.0);
        (x + by.0, y + by.1)
    }

    fn log(&self, i: usize, kind: &str) -> String {
        let zen = &self.framed.app.zen.layer;
        let mut keys: Vec<i32> = zen.homes().iter().map(|(key, _)| key).collect();
        keys.sort_unstable();
        let moved: Vec<i32> = keys.into_iter().filter(|key| zen.is_moved(*key)).collect();
        let mut picked = zen.selection();
        picked.sort_unstable();
        let stand = |key: &i32| {
            let (x, y) = zen.put(*key);
            format!("{key}@({x:?}, {y:?})/g{}", zen.block(*key).expect("a block"))
        };
        let stand = moved.iter().map(stand).collect::<Vec<_>>().join(", ");
        format!("{i} {kind}: picked {picked:?}; moved {moved:?}; {stand}")
    }
}

/// The window in zen as `shot` asks for it. What each of its gestures picked and moved, as the studio's log says it.
pub fn float(shot: &Shot, framed: &mut Framed) -> Vec<String> {
    let mut said = Vec::new();
    let placed = framed.lay_out();
    let mut film = Film { framed, placed, frame: 0, rests: Vec::new() };
    film.hears(Input::Key("f11", false, false, false));
    assert!(film.framed.app.immersive(), "F11 fills the screen");
    film.framed.app.update_settings(|s| s.auto_zen = true);
    // Painted once, as a window is before anybody waits.
    drop(film.framed.drawn());
    film.rests = film.placed.targets("card:main:").into_iter().map(|(_, r)| r).collect();
    if shot.arg("zen") == Some("quiet") {
        film.run(60 * 6);
        assert_eq!(film.framed.app.zen.phase(), ZenPhase::Quiet);
        return said;
    }
    film.hears(Input::Key("z", false, false, false));
    let long = (shot.number("zen-seconds", 4.0) * 60.0) as i32;
    let groups = shot.arg("zen-groups").is_some();
    film.run(if groups { long - 30 } else { long });
    assert!(film.framed.app.zen.deep());
    if groups {
        // The corner reached for, and its Groups pressed as the studio sets it.
        let (width, height) = (film.framed.size.0 as f32, film.framed.size.1 as f32);
        film.hears(Input::Moved(width - 4.0, height - 4.0));
        film.run(30);
        let at = film.placed.press_at("zen:groups").expect("Groups in the corner");
        let (x, y) = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
        film.hears(Input::Moved(x, y));
        film.hears(Input::Pressed(x, y, Button::Primary, false));
        film.hears(Input::Released(x, y, Button::Primary));
        if let Some(gap) = shot.arg("zen-gap") {
            let notches = -(gap.parse::<f32>().expect("a gap") - 1.0) / 0.15;
            film.hears(Input::Wheel(Wheel { notches, shift: false, system: WheelSystem::Linux, lines: 1.0 }));
        }
        film.hears(Input::Left);
        film.run(90);
    }
    if let Some(moves) = shot.arg("zen-moves") {
        for step in moves.split(';') {
            let (n, by) = step.split_once(':').expect("n:x,y");
            let (x, y) = by.split_once(',').expect("x,y");
            let scale = film.framed.app.zen.layer.stage().1.scale;
            let from = film.point(&format!("k{n}"));
            let to = (from.0 + x.parse::<f32>().expect("x") * scale, from.1 + y.parse::<f32>().expect("y") * scale);
            film.hears(Input::Pressed(from.0, from.1, Button::Primary, false));
            film.hears(Input::Moved(to.0, to.1));
            film.hears(Input::Released(to.0, to.1, Button::Primary));
            film.hears(Input::Left);
        }
        film.run(4);
    }
    for (i, gesture) in shot.arg("zen-drags").into_iter().flat_map(|all| all.split(';')).enumerate() {
        let (kind, at) = gesture.split_once('@').expect("kind@place");
        let ends: Vec<(f32, f32)> = at.split('>').map(|at| film.point(at)).collect();
        let (from, to) = (ends[0], ends[ends.len() - 1]);
        let shift = kind.starts_with("shift");
        film.hears(Input::Moved(from.0, from.1));
        film.run(2);
        for _ in 0..if kind == "dbl" { 2 } else { 1 } {
            film.hears(Input::Pressed(from.0, from.1, Button::Primary, shift));
            film.run(1);
            if kind.ends_with("drag") {
                for k in 1..=16 {
                    let t = k as f32 / 16.0;
                    film.hears(Input::Moved(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
                    film.run(1);
                }
            }
            film.hears(Input::Released(to.0, to.1, Button::Primary));
            film.run(2);
        }
        film.run(20);
        said.push(film.log(i, kind));
    }
    said
}
