//! A phone that is none: the app over a folder of its own on this computer, told what a hand and the system do by lines on its
//! input, and answering each with one line on its output. `day.py --here` tries the long day on it before an emulator does.
//!
//!     cargo run -p neue-android --example stand_in -- <folder> <width> <height> <density>
//!
//! `at down|move|up <x> <y>`, `key <name>`, `ctrl <name>`, `type <words>`, `back`, `home`, `front`, `held lying|upright`,
//! `letters <how large>`, `keyboard <pixels it stands high>`, `wait <ms>`, `picture <file>`, `say`: what stands on the page. Its folder is read and written as the phone's is. Killed, it
//! writes nothing more, as an app Android ends does not.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use neue_android::{keys, named};
use neue_core::layout::form_factor::ScreenOrientation;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::fingers::{Finger, FingerPhase};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;
use skia_safe::{Data, EncodedImageFormat, Image, Surface, surfaces};

struct Phone {
    host: Host,
    surface: Surface,
    size: (u32, u32),
    density: f32,
    frames: u32,
    in_sight: bool,
    /// Whether it is held lying down, which it follows while it is let (`ScreenOrientation::Auto`).
    lying: bool,
}

impl Phone {
    fn stands(&mut self, size: (u32, u32)) -> Result<(), String> {
        self.size = size;
        self.surface = surfaces::raster_n32_premul((size.0 as i32, size.1 as i32)).ok_or("a surface")?;
        self.host.app.builder.form = Form::of(size.0 as f32 / self.density, size.1 as f32 / self.density, true);
        self.host.set_window(size.0, size.1, self.density);
        self.host.invalidate();
        Ok(())
    }

    /// The page as the app asks the screen to stand.
    fn turns(&mut self) -> Result<(), String> {
        let lying = match self.host.orientation() {
            ScreenOrientation::Portrait => false,
            ScreenOrientation::Landscape => true,
            ScreenOrientation::Auto => self.lying,
        };
        let (short, long) = (self.size.0.min(self.size.1), self.size.0.max(self.size.1));
        let size = if lying { (long, short) } else { (short, long) };
        if size == self.size { Ok(()) } else { self.stands(size) }
    }

    /// The app's loop for so long: a tick, and a frame where one is asked for.
    fn runs(&mut self, long: Duration) {
        let until = Instant::now() + long;
        loop {
            let next = self.host.tick();
            for ask in self.host.take_asked() {
                eprintln!("asked: {ask:?}");
            }
            if self.host.take_redraw() && self.in_sight {
                self.host.lay_out();
                self.host.paint(self.surface.canvas());
                self.frames += 1;
            }
            let now = Instant::now();
            if now >= until {
                return;
            }
            let wait = next.map_or(long, |at| at.saturating_duration_since(now));
            std::thread::sleep(wait.min(until - now).min(Duration::from_millis(8)));
        }
    }

    fn finger(&mut self, phase: FingerPhase, x: f32, y: f32) {
        let time = self.host.now();
        self.host.dispatch(Input::Finger(Finger { id: 0, phase, x, y, time }));
        self.runs(Duration::from_millis(8));
    }

    /// Back, which a soft keyboard takes first: it goes, and the field lets go of the keys (`Shell::let_go_of_keys`).
    fn goes_back(&mut self) -> String {
        if self.host.app.builder.search_focused {
            self.host.app.builder.let_go_of_search();
        } else if self.host.app.palette.is_some()
            || self.host.app.dialog_open()
            || !self.host.shell.let_go_of_field(&mut self.host.app)
        {
            return self.host.back().unwrap_or("nothing to close").to_string();
        }
        self.host.invalidate();
        "the keyboard put away".to_string()
    }

    fn sight(&mut self, seen: bool) {
        if !seen {
            self.host.app.builder.let_go_of_search();
            if self.host.app.builder.dirty {
                self.host.save();
            }
            self.host.set_focused(false);
            self.host.out_of_sight();
        }
        self.host.set_hidden(!seen);
        self.in_sight = seen;
        if seen {
            self.host.set_focused(true);
            self.host.invalidate();
        }
    }

    fn says(&self) -> String {
        let s = &self.host.app.builder;
        let boxes: Vec<String> =
            named::on(&self.host).iter().map(|(name, [l, t, r, b])| format!("{name}={l},{t},{r},{b}")).collect();
        format!(
            "form {}; page {}x{}; frames {}; main {} extra {} side {}; viewing {}; addable={:?}; {}",
            s.form.name(),
            self.size.0,
            self.size.1,
            self.frames,
            s.deck.main.len(),
            s.deck.extra.len(),
            s.deck.side.len(),
            self.host.app.desk.viewing.map_or("nothing".to_string(), |card| card.0.to_string()),
            named::addable(&self.host),
            boxes.join(" "),
        )
    }

    fn does(&mut self, line: &str) -> Result<String, String> {
        let mut words = line.splitn(2, ' ');
        let (what, rest) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
        let mut numbers = rest.split(' ').filter_map(|word| word.parse::<f32>().ok());
        let mut number = || numbers.next().ok_or_else(|| format!("no number in {line:?}"));
        match what {
            "at" => {
                let (x, y) = (number()?, number()?);
                let phase = match rest.split(' ').next() {
                    Some("down") => FingerPhase::Down,
                    Some("move") => FingerPhase::Moved,
                    _ => FingerPhase::Up,
                };
                self.finger(phase, x, y);
            }
            "key" | "ctrl" => {
                let code = (0..300).find(|code| keys::name(*code) == Some(rest)).ok_or(format!("no key {rest}"))?;
                self.host.dispatch(Input::Key(keys::name(code).unwrap_or_default(), what == "ctrl", false, false));
            }
            "type" => _ = self.host.dispatch(Input::Typed(rest)),
            "back" => return Ok(self.goes_back()),
            "home" => self.sight(false),
            "front" => self.sight(true),
            "held" => self.lying = rest == "lying",
            "letters" => {
                self.host.app.font_scale = number()?;
                self.host.invalidate();
            }
            "keyboard" => self.host.set_ime(number()? as i32),
            "wait" => {
                let long = Duration::from_millis(number()? as u64);
                self.runs(long);
            }
            "picture" => {
                let data = self.surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None).ok_or("a PNG")?;
                std::fs::write(rest, data.as_bytes()).map_err(|why| why.to_string())?;
            }
            "say" => return Ok(self.says()),
            "met" => {
                return Ok(self.host.shell.take_chosen().map_or_else(|| "nothing".to_string(), |name| name.clone()));
            }
            _ => return Err(format!("what is {line:?}?")),
        }
        self.turns()?;
        Ok("done".to_string())
    }
}

fn main() -> Result<(), String> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let [folder, width, height, density] = &given[..] else { return Err("folder, width, height, density".into()) };
    let number = |text: &String| text.parse::<f32>().map_err(|why| format!("{text}: {why}"));
    let folder = PathBuf::from(folder);
    let root = DataRoot::open_at(&folder).map_err(|why| why.to_string())?;
    let scene = folder.with_file_name("scene");
    if scene.is_dir() {
        seed::seed(&root, &scene, 1_797_893_759_000)?;
        std::fs::remove_dir_all(&scene).map_err(|why| why.to_string())?;
    }
    let mut host = Host::new(Fonts::new()?, builder::own(Ok(&root)), None, Box::new(|words| eprintln!("{words}")));
    host.app.android = true;
    // The scene's pictures, which the emulator's app has among its files.
    let art = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/ui/builder/art");
    for file in std::fs::read_dir(art).into_iter().flatten().flatten() {
        let passcode = file.path().file_stem().and_then(|stem| stem.to_string_lossy().parse().ok());
        let image = std::fs::read(file.path()).ok().and_then(|bytes| Image::from_encoded(Data::new_copy(&bytes)));
        if let (Some(passcode), Some(image)) = (passcode, image) {
            host.picture(passcode, Some(image));
        }
    }
    let secrets = Secrets::new(root.clone(), None);
    neue_runs::talk::answers(&mut host.app, root, secrets, &neue_runs::Place::desk());
    let surface = surfaces::raster_n32_premul((1, 1)).ok_or("a surface")?;
    let mut phone =
        Phone { host, surface, size: (1, 1), density: number(density)?, frames: 0, in_sight: true, lying: false };
    phone.stands((number(width)? as u32, number(height)? as u32))?;
    phone.host.set_focused(true);
    phone.runs(Duration::from_millis(500));
    println!("ready");
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|why| why.to_string())?;
        let said = phone.does(&line).unwrap_or_else(|why| format!("error: {why}"));
        println!("{said}");
        std::io::stdout().flush().map_err(|why| why.to_string())?;
    }
    // As Android ends it: nothing of it runs again.
    std::process::exit(0);
}
