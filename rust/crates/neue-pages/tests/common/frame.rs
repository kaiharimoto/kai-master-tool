//! The window's frame in each of the states the studio shot (`fixtures/ui/frame/shots.json`), over the builder's made-up
//! scene.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::stored::generated::NeueTheme;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::Placed;
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::Form;
use neue_pages::cursor;
use neue_pages::desk::Input;
use neue_pages::ground::WindowGround;
use neue_pages::menus;
use neue_pages::shell::{App, Confirm, Drawn, Shell};
use neue_specimen::picture::Picture;
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};

use super::Read;

/// The app in a window, in one state of its frame.
pub struct Framed {
    pub app: App,
    pub shell: Shell,
    pub size: (i32, i32),
    pub density: f32,
}

/// `[left, top, right, bottom]`, in pixels.
pub type Area = [i32; 4];

/// One of the studio's shots, and what of its picture is the window's own: everything on a desk, whose page is held to the
/// studio already; on a finger's screen the bar, the index and what stands over the page, its builder being R7.2's.
pub struct Shot {
    pub name: &'static str,
    pub size: (i32, i32),
    pub density: f32,
    pub touch: bool,
    pub judged: &'static [Area],
    /// The shot of what stands behind this one's menu or dialog, whose words are not this one's.
    pub behind: Option<&'static str>,
}

const DESK: &[Area] = &[[0, 0, 1920, 1080]];

const fn desk(name: &'static str) -> Shot {
    Shot { name, size: (1920, 1080), density: 1.0, touch: false, judged: DESK, behind: None }
}

const fn small(name: &'static str) -> Shot {
    Shot { size: (1280, 800), judged: &[[0, 0, 1280, 800]], ..desk(name) }
}

const fn finger(name: &'static str, size: (i32, i32), density: f32, judged: &'static [Area]) -> Shot {
    Shot { name, size, density, touch: true, judged, behind: None }
}

pub const SHOTS: &[Shot] = &[
    desk("pinned"),
    desk("rail"),
    desk("rail-dark"),
    desk("light-high"),
    desk("dark-high"),
    small("material"),
    small("material-high"),
    small("material-menu"),
    small("material-dialog"),
    desk("palette"),
    desk("help"),
    desk("menu"),
    desk("dialog"),
    desk("dialog-dark"),
    Shot { name: "narrow", size: (860, 720), density: 1.0, touch: false, judged: &[[0, 0, 860, 48]], behind: None },
    finger("phone", (1080, 2400), 2.625, &[[0, 0, 1080, 126], [0, 2253, 1080, 2400]]),
    Shot { behind: Some("phone"), ..finger("phone-menu", (1080, 2400), 2.625, &[[198, 0, 1080, 2400]]) },
    finger("phone-lying", (2400, 1080), 2.625, &[[0, 0, 2400, 126], [0, 126, 147, 1080]]),
    finger("phone-360", (720, 1560), 2.0, &[[0, 0, 720, 96], [0, 1448, 720, 1560]]),
    finger("tablet", (2560, 1600), 2.0, &[[0, 0, 2560, 96], [0, 96, 112, 1600]]),
    Shot { behind: Some("tablet"), ..finger("tablet-help", (2560, 1600), 2.0, &[[336, 145, 2224, 1456]]) },
];

pub fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/frame")
}

impl Shot {
    /// The studio's picture.
    pub fn studio(&self) -> Picture {
        let png = fs::read(folder().join(format!("{}.png", self.name))).expect("the studio's picture");
        Picture::decode(&png).expect("a picture")
    }

    /// What the studio says of the shot's own part of the window.
    pub fn theirs(&self) -> BTreeSet<Read> {
        let said = |name: &str| super::semantics_at(&folder().join(format!("{name}.semantics.jsonl")));
        self.own(said(self.name), self.behind.map(said))
    }

    /// What `framed`, the window here, says of it.
    pub fn ours(&self, framed: &Framed) -> BTreeSet<Read> {
        let said = |shot: &Shot, framed: &Framed| -> BTreeSet<Read> {
            // Kotlin's bounds are in the window: what stands past its edge is cut there.
            let edge = [super::milli([0, 0, 0, 0]), super::milli([shot.size.0, shot.size.1, 0, 0])];
            let within = |b: [i64; 4]| [0, 1, 2, 3].map(|i| b[i].clamp(edge[0][i % 2], edge[1][i % 2]));
            super::ours(&framed.lay_out()).into_iter().map(|(p, words, b)| (p, words, within(b))).collect()
        };
        let behind = self.behind.and_then(|name| SHOTS.iter().find(|shot| shot.name == name));
        self.own(said(self, framed), behind.map(|shot| said(shot, &shot.framed())))
    }

    /// Of `said`, what stands in the judged part and is none of `behind`. A list out of its view is no words of either's:
    /// Kotlin's make a few rows past it, and ours all of them, both with nothing of a box.
    fn own(&self, said: BTreeSet<Read>, behind: Option<BTreeSet<Read>>) -> BTreeSet<Read> {
        let judged: Vec<[i64; 4]> = self.judged.iter().map(|area| super::milli(*area)).collect();
        let inside = |b: [i64; 4]| {
            let shows = b[0] < b[2] && b[1] < b[3];
            shows && judged.iter().any(|a| b[0] >= a[0] && b[1] >= a[1] && b[2] <= a[2] && b[3] <= a[3])
        };
        let behind = behind.unwrap_or_default();
        said.into_iter().filter(|read| inside(read.2) && !behind.contains(read)).collect()
    }

    /// The window in the shot's state.
    pub fn framed(&self) -> Framed {
        let mut app = super::scene();
        let (width, height) = self.size;
        app.builder.form = Form::of(width as f32 / self.density, height as f32 / self.density, self.touch);
        let mut framed = Framed { app, shell: Shell::new(), size: self.size, density: self.density };
        framed.app.version = "studio".to_string();
        drop(framed.lay_out());
        framed.app.update_settings(|s| {
            if self.name.contains("dark") {
                s.theme = NeueTheme::Ink;
            }
            if self.name.contains("high") {
                s.contrast = "high".to_string();
            }
            if self.name.contains("material") {
                (s.theme, s.look, s.material_motion) = (NeueTheme::Ink, Some("material".to_string()), false);
            }
            if self.name == "pinned" {
                s.rail_pinned = true;
            }
        });
        match self.name {
            // The pointer at the window's edge.
            "rail" | "rail-dark" => framed.dispatch(Input::Moved(0.0, 700.0)),
            "palette" => framed.run(DeskAction::Palette),
            "help" | "tablet-help" => framed.run(DeskAction::Help),
            "menu" | "material-menu" => {
                framed.app.menu = Some(menus::play_menu(&framed.app, (width as f32, 48.0), true));
            }
            "dialog" | "dialog-dark" | "material-dialog" => {
                // The question before a deck is deleted, in `NeueApp.kt`'s words.
                framed.app.open_dialog(Confirm {
                    title: "Delete deck".to_string(),
                    words: format!(
                        "\u{201c}{}\u{201d} will be removed from this computer. This cannot be undone.",
                        framed.app.builder.name
                    ),
                    does: "Delete the deck".to_string(),
                    width: 384.0,
                    deed: Rc::new(|_| {}),
                });
            }
            "phone-menu" => {
                framed.press("action:more");
                framed.app.menu.as_mut().expect("More's menu").at = (width as f32, 48.0);
            }
            _ => {}
        }
        framed
    }
}

impl Framed {
    pub fn kit(&self) -> Kit {
        let (look, high) = self.app.look();
        Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(look, high), self.density)
    }

    pub fn lay_out(&self) -> Placed {
        self.shell.lay_out(&self.kit(), &self.app, self.size.0, self.size.1)
    }

    /// Now: a clock never goes back.
    pub fn dispatch(&mut self, input: Input<'_>) {
        self.dispatch_at(input, self.app.time.max(1_000));
    }

    /// The same at `time`, in milliseconds.
    pub fn dispatch_at(&mut self, input: Input<'_>, time: i64) {
        let placed = self.lay_out();
        let drawn = Drawn { placed: &placed, size: self.size, density: self.density };
        self.shell.input(&mut self.app, &drawn, input, time);
    }

    pub fn run(&mut self, action: DeskAction) {
        let placed = self.lay_out();
        let drawn = Drawn { placed: &placed, size: self.size, density: self.density };
        self.shell.run(&mut self.app, &drawn, action);
    }

    /// The control called `name` tapped.
    pub fn press(&mut self, name: &str) {
        use neue_pages::fingers::{Finger, FingerPhase};
        let r = self.lay_out().press_at(name).unwrap_or_else(|| panic!("nothing called {name} to press"));
        let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        for phase in [FingerPhase::Down, FingerPhase::Up] {
            self.dispatch(Input::Finger(Finger { id: 0, phase, x, y, time: 1_000 }));
        }
    }

    /// The window drawn, with no pointer over it, as the studio's shots have none.
    pub fn drawn(&self) -> Picture {
        self.pointed(None)
    }

    /// The window drawn with the pointer at `at`, as the studio's are where a mouse was played.
    pub fn pointed(&self, at: Option<(f32, f32)>) -> Picture {
        self.captioned(at, false)
    }

    /// The same, with what the pointer is told of what it rests on beside it.
    pub fn captioned(&self, at: Option<(f32, f32)>, says: bool) -> Picture {
        let kit = self.kit();
        let mut placed = self.lay_out();
        let info = ImageInfo::new(self.size, ColorType::N32, AlphaType::Premul, None);
        let mut surface = surfaces::raster(&info, None, None).expect("a surface");
        let material = (self.app.look().0 == Look::Material).then(|| &self.app.settings().material);
        WindowGround::default().paint(surface.canvas(), &kit, material, self.size, &mut placed);
        if let Some(caption) = self.shell.caption(&self.app).filter(|_| says) {
            cursor::draw_caption(surface.canvas(), &kit, caption, self.size);
        }
        if let Some(at) = at {
            cursor::draw_triangle(surface.canvas(), &kit, at, false);
        }
        let (width, height) = (self.size.0 as u32, self.size.1 as u32);
        let info = info.with_color_type(ColorType::RGBA8888);
        let mut pixels = vec![0; info.compute_min_byte_size()];
        assert!(surface.read_pixels(&info, &mut pixels, info.min_row_bytes(), (0, 0)), "its pixels");
        Picture::new(width, height, pixels).expect("a picture")
    }
}
