//! The app as kai leaves it (`tools/configs/kai.json`, `docs/harness/CONFIGS.md`): the builder over the whole of a 2,560 by 1,380
//! screen, Dark, a card selected, Chessy docked in her panel, and nobody there. Kotlin's 1.2.20 drew 235 frames a second in one
//! of these states and 63 in another, while every page had been measured in a state kai's computer is never in.
//!
//! Each state is held to no frame at all. What her face may ask for with somebody there is her rig's own test; `rest.rs` holds every
//! page in the states a test opens them in, `window-walk.py` minimises a real window, and memory is `rust-soak.yml`'s.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use neue_core::ai::chat::{AiSession, SESSION_JSON};
use neue_core::kotlinx;
use neue_core::model::deck::DeckSection;
use neue_core::stored::generated::{AiConnection, NeueTheme};
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::ai::run::{Answer, Begin, Run, Told};
use neue_pages::ai::{AiState, hands};
use neue_pages::builder::{Arrangement, Form, Selection};
use neue_pages::chessy::pictures::Pictures;
use neue_pages::desk::{Button, Input};
use neue_profile::DataRoot;
use skia_safe::Surface;

const SIZE: (u32, u32) = (2_560, 1_380);
const DENSITY: f32 = 1.25;
/// Whoever answers, and says nothing yet.
struct Silent;

impl Run for Silent {
    fn begin(&mut self, _: Begin) -> Result<(), String> {
        Ok(())
    }
    fn next(&mut self) -> Option<Told> {
        None
    }
    fn answer(&mut self, _: u64, _: Answer) {}
    fn stop(&mut self) -> Option<AiSession> {
        None
    }
    fn clear_results(&mut self, _: i32) -> bool {
        false
    }
    fn forget(&mut self) {}
    fn reads_queue(&self) -> bool {
        true
    }
}

struct Desk {
    host: Host,
    surface: Surface,
    _dir: tempfile::TempDir,
}

impl Desk {
    /// The window as `kai.json`'s `base` has it.
    fn open() -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
        seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
        host.app.builder.form = Form::of(SIZE.0 as f32 / DENSITY, SIZE.1 as f32 / DENSITY, false);
        host.set_window(SIZE.0, SIZE.1, DENSITY);
        let connection = r#"{"id":"one","provider":"local","model":"a-model"}"#;
        let connection: AiConnection = kotlinx::decode(connection, &SESSION_JSON).expect("a connection");
        host.app.update_settings(|s| {
            (s.theme, s.scale, s.foil) = (NeueTheme::Ink, 1.25, "off".to_string());
            (s.ai.enabled, s.ai.intro_seen) = (true, true);
            (s.ai.persona, s.ai.takeover) = ("chessy".to_string(), "seen".to_string());
            (s.ai.connections, s.ai.active) = (vec![connection], Some("one".to_string()));
        });
        host.app.with(|ai: &mut AiState, _| ai.runs_on(Box::new(Silent)));
        hands::set_open(&mut host.app, true);
        host.app.builder.arrange(Arrangement::Fitted);
        let card = host.app.builder.deck.main[3];
        host.app.builder.selection = Some(Selection::InDeck(card, DeckSection::Main, 3));
        let surface = skia_safe::surfaces::raster_n32_premul((64, 64)).expect("a canvas");
        let mut desk = Self { host, surface, _dir: dir };
        desk.draws_for(Duration::from_secs(4));
        // Her pictures are read on a thread, and the frame they come with is no one's fault: it is over before anybody leaves.
        let until = Instant::now() + Duration::from_mins(3);
        while desk.host.app.held::<Pictures>().is_none_or(|p| p.here().is_none()) {
            assert!(Instant::now() < until, "her pictures came");
            desk.draws_for(Duration::from_millis(100));
        }
        let laid = desk.host.laid().expect("a page");
        assert!(laid.placed.readings().iter().any(|r| r.value.starts_with("Chessy")), "she is docked");
        desk
    }

    /// The window's own loop for `long`: ticked when it asked to be, drawn when a frame is asked for. How many were.
    fn draws_for(&mut self, long: Duration) -> usize {
        self.draws(long).0
    }

    /// The same, and how much time went by in them as what moves counts it: of a frame no more than a tenth of a second
    /// (`lean.rs`), however long a machine at other work took over it.
    fn draws(&mut self, long: Duration) -> (usize, Duration) {
        let (until, mut frames, mut moved) = (Instant::now() + long, 0, Duration::ZERO);
        while Instant::now() < until {
            let began = Instant::now();
            let next = self.host.tick();
            let drew = self.host.take_redraw();
            if drew {
                self.host.lay_out().expect("a page");
                self.host.paint(self.surface.canvas());
                frames += 1;
            }
            let soon = Instant::now() + Duration::from_millis(16);
            let wait = next.map_or(soon, |at| at.min(soon));
            std::thread::sleep(wait.saturating_duration_since(Instant::now()));
            if drew {
                moved += began.elapsed().min(Duration::from_millis(100));
            }
        }
        (frames, moved)
    }

    /// What was under way ends: within two seconds as it counts them, of which the longest takes one here, and then a whole second goes
    /// by with no frame.
    fn comes_to_rest(&mut self, what: &str) {
        let mut moved = Duration::ZERO;
        while let (1.., more) = self.draws(Duration::from_secs(1)) {
            moved += more;
            assert!(moved < Duration::from_secs(2), "{what}: it goes on drawing");
        }
    }

    /// A card of the Main Deck, by its middle.
    fn card(&mut self) -> (f32, f32) {
        self.host.lay_out().expect("a page");
        let placed = &self.host.laid().expect("a page").placed;
        let r = placed.targets("card:main:").first().expect("a card of the deck").1;
        (r[0].midpoint(r[2]), r[1].midpoint(r[3]))
    }

    /// The last hand on it was `ago`, and what it had begun is over.
    fn left(&mut self, ago: Duration, what: &str) {
        self.draws_for(Duration::from_secs(1));
        self.host.app.ambient.input(self.host.now() - i64::try_from(ago.as_millis()).expect("a while"));
        self.comes_to_rest(what);
    }

    fn press(&mut self, name: &str) {
        self.host.dispatch(Input::Tick);
        self.host.lay_out().expect("a page");
        let at = self.host.laid().expect("a page").placed.press_at(name).unwrap_or_else(|| panic!("no {name}"));
        let (x, y) = (at[0].midpoint(at[2]), at[1].midpoint(at[3]));
        self.host.dispatch(Input::Pressed(x, y, Button::Primary, false));
        self.host.dispatch(Input::Released(x, y, Button::Primary));
    }
}

const MINUTE: Duration = Duration::from_secs(61);

#[test]
fn left_as_kai_leaves_it_it_draws_nothing() {
    let mut desk = Desk::open();
    let mut wrong = Vec::new();
    for working in [false, true] {
        if working {
            desk.press("ai:box");
            desk.host.dispatch(Input::Typed("Look."));
            desk.press("ai:send");
            assert!(desk.host.app.held::<AiState>().expect("Ai").running());
        }
        // Each entry of `kai.json`, by its name there.
        for state in ["idle", "parked", "pointer-left", "unfocused", "minimised", "overnight"] {
            desk.host.set_focused(true);
            let (x, y) = desk.card();
            desk.host.dispatch(Input::Moved(x, y));
            if state != "parked" {
                // While the pointer is still on its way to the card.
                desk.host.tick();
                desk.host.dispatch(Input::Left);
            }
            match state {
                "unfocused" => desk.host.set_focused(false),
                "minimised" => desk.host.set_hidden(true),
                "overnight" => desk.left(10 * MINUTE, state),
                _ => desk.left(MINUTE, state),
            }
            if state == "unfocused" {
                // What was under way as the window lost its focus ends.
                desk.comes_to_rest(state);
            }
            let drew = desk.draws_for(Duration::from_secs(2));
            if drew > 0 {
                wrong.push(format!("{state}, Ai at work {working}: {drew} frames in two seconds"));
            }
            desk.host.set_hidden(false);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
