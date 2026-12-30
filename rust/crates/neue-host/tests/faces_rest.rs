//! Ai's face and Chessy's, on a desk and on a phone, through their moods and then left alone: nothing is drawn while nothing of them
//! moves (`docs/PERFORMANCE.md` §1). `rest.rs` holds every page with the faces held still; here they live.
//!
//! `NEUE_REST_MINUTES=10` goes through all twenty moods and leaves each of the four windows alone for ten minutes, a quarter of an
//! hour in all. Else it is three moods and three seconds.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chat::SESSION_JSON;
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::ai::face::worn;
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::chessy::pictures::Pictures;
use neue_pages::desk::Input;
use neue_pages::tools;
use neue_profile::DataRoot;
use skia_safe::Surface;

const WINDOWS: [(&str, u32, u32, f32, bool); 2] = [("desk", 1600, 900, 1.0, false), ("phone", 1080, 2400, 2.625, true)];

/// Such a window with the assistant's panel open on an empty conversation: the face at the box and the one that greets.
struct Left {
    host: Host,
    surface: Surface,
    what: String,
    picture: Vec<u8>,
    _dir: tempfile::TempDir,
}

impl Left {
    fn open(persona: &str, (form, width, height, density, android): (&str, u32, u32, f32, bool)) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
        seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
        host.app.android = android;
        host.app.builder.form = Form::of(width as f32 / density, height as f32 / density, android);
        host.set_window(width, height, density);
        let connection = r#"{"id":"one","provider":"local","model":"a-model"}"#;
        let connection: AiConnection = kotlinx::decode(connection, &SESSION_JSON).expect("a connection");
        host.app.update_settings(|s| {
            s.touch_intro_seen = true;
            (s.ai.enabled, s.ai.intro_seen) = (true, true);
            (s.ai.persona, s.ai.takeover) = (persona.to_string(), "seen".to_string());
            (s.ai.connections, s.ai.active) = (vec![connection], Some("one".to_string()));
        });
        hands::set_open(&mut host.app, true);
        let (width, height) = (i32::try_from(width).expect("small"), i32::try_from(height).expect("small"));
        let surface = skia_safe::surfaces::raster_n32_premul((width, height)).expect("a canvas");
        let what = format!("{persona} on a {form}");
        Left { host, surface, what, picture: Vec::new(), _dir: dir }
    }

    /// One look, as the window's: whether it drew, and whether anything in the picture is another than before.
    fn look(&mut self) -> (bool, bool, Option<Instant>) {
        let next = self.host.tick();
        if !self.host.take_redraw() {
            return (false, false, next);
        }
        self.host.lay_out().expect("a page");
        self.host.paint(self.surface.canvas());
        let pixels = self.surface.peek_pixels().expect("in memory");
        let now = pixels.bytes().expect("its bytes");
        let other = now != self.picture.as_slice();
        if other {
            self.picture = now.to_vec();
        }
        (true, other, next)
    }

    /// Looked at for `long`: the frames drawn, and those of them that drew what was there already.
    fn frames(&mut self, long: Duration) -> (usize, usize) {
        let (until, mut drawn, mut same) = (Instant::now() + long, 0, 0);
        while Instant::now() < until {
            let (drew, other, next) = self.look();
            drawn += usize::from(drew);
            same += usize::from(drew && !other);
            let soon = Instant::now() + Duration::from_millis(16);
            let wait = next.map_or(soon, |at| at.min(soon)).min(until);
            std::thread::sleep(wait.saturating_duration_since(Instant::now()));
        }
        (drawn, same)
    }

    /// Her pictures here, however long this machine takes to read them: until then nothing of her can be drawn, nor seen to move.
    fn pictured(&mut self) {
        let until = Instant::now() + Duration::from_mins(3);
        while matches!(self.host.app.held::<Pictures>(), None | Some(Pictures::Asleep | Pictures::Coming(_))) {
            assert!(Instant::now() < until, "{}: her pictures never came", self.what);
            self.frames(Duration::from_millis(100));
        }
        assert!(
            self.host.app.held::<Pictures>().is_some_and(|p| p.here().is_some()),
            "{}: they did not read",
            self.what
        );
    }

    /// Nobody there any more: until nothing has been drawn for a second.
    fn rests(&mut self, wears: &str) {
        self.host.app.ambient.input(self.host.now() - 60_000);
        let until = Instant::now() + Duration::from_secs(30);
        while self.frames(Duration::from_secs(1)).0 > 0 {
            assert!(Instant::now() < until, "{}, {wears}: it goes on drawing with nobody there", self.what);
        }
    }

    /// The face worn as Ai chooses one.
    fn chooses(&mut self, face: Expression) {
        let title = face.title().to_lowercase();
        self.host.app.with(|host: &mut tools::Host, _| host.talk.face = Some((title, 600)));
    }
}

/// The moods gone through where nobody asked for all: a calm one, a busy one, and the one with the most drawn round it.
const FEW: [Expression; 3] = [Expression::Idle, Expression::Thinking, Expression::Crying];

/// Each mood with somebody there and then with nobody, and then nobody for good.
fn draws_nothing_at_rest(persona: &str, window: (&str, u32, u32, f32, bool)) {
    let mut left = Left::open(persona, window);
    let minutes = std::env::var("NEUE_REST_MINUTES").ok().and_then(|m| m.parse::<u64>().ok());
    let alone = minutes.map_or(Duration::from_secs(3), Duration::from_mins);
    let moods = if minutes.is_some() { Expression::ENTRIES.to_vec() } else { FEW.to_vec() };
    if persona == "chessy" {
        left.pictured();
    }
    left.frames(Duration::from_secs(4));
    for face in moods {
        let mood = face.title();
        left.host.dispatch(Input::Moved(4.0, 4.0));
        left.host.app.ambient.input(left.host.now());
        left.chooses(face);
        left.frames(Duration::from_millis(1_500));
        assert_eq!(worn(&left.host.app), face, "{}", left.what);
        let (drawn, same) = left.frames(Duration::from_secs(1));
        println!("{}, {mood}: {drawn} frames a second, {same} of them as the one before", left.what);
        assert!(drawn > 0, "{}, {mood}: it is alive while somebody is there", left.what);
        // A slow sway stands still for a frame or two where it turns.
        assert!(same * 4 <= drawn, "{}, {mood}: {same} of {drawn} frames showed nothing new", left.what);
        left.rests(mood);
    }
    let (drawn, _) = left.frames(alone);
    println!("{}: {drawn} frames in {} s alone", left.what, alone.as_secs());
    assert_eq!(drawn, 0, "{} left alone for {} s", left.what, alone.as_secs());
}

#[test]
fn ai_on_a_desk() {
    draws_nothing_at_rest("ai", WINDOWS[0]);
}

#[test]
fn ai_on_a_phone() {
    draws_nothing_at_rest("ai", WINDOWS[1]);
}

#[test]
fn chessy_on_a_desk() {
    draws_nothing_at_rest("chessy", WINDOWS[0]);
}

#[test]
fn chessy_on_a_phone() {
    draws_nothing_at_rest("chessy", WINDOWS[1]);
}
