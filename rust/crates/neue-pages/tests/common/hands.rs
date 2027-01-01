//! The builder in a window, its clock kept by hand, touched by fingers as a touch screen hands them over.

use std::rc::Rc;
use std::time::Duration;

use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::Placed;
use neue_kit::tokens::{Look, tokens};
use neue_pages::ai::face;
use neue_pages::builder::{Form, Frame};
use neue_pages::desk::{Button, Input, Outcome};
use neue_pages::fingers::{Finger, FingerPhase};
use neue_pages::first_look;
use neue_pages::menus::Ask;
use neue_pages::shell::{App, Drawn, SETTLES, Shell};

use super::plainly;

/// The builder in a window, with a clock kept by hand and touched by fingers.
pub struct Hands {
    pub app: App,
    pub shell: Shell,
    pub kit: Kit,
    pub size: (i32, i32),
    pub page: Placed,
    pub clock: i64,
}

/// The key that does again what was taken back, as this system has it: a Mac has no Command Y.
pub const AGAIN: Input<'static> =
    if cfg!(target_os = "macos") { Input::Key("z", true, true, false) } else { Input::Key("y", true, false, false) };

/// `key` with what goes a word at a time held on this system (Option on a Mac, whose Command goes to a line's ends), and Shift.
pub fn by_words(key: &str, shift: bool) -> Input<'_> {
    if cfg!(target_os = "macos") { Input::Key(key, false, shift, true) } else { Input::Key(key, true, shift, false) }
}

impl Hands {
    /// The scene at `width` × `height` pixels and `density`, as `form`.
    pub fn new(form: Form, width: i32, height: i32, density: f32) -> Self {
        Self::on(super::scene(), form, (width, height), density)
    }

    /// The same with `app` in the window.
    pub fn on(mut app: App, form: Form, (width, height): (i32, i32), density: f32) -> Self {
        app.builder.form = form;
        // The assistant's faces move by themselves on nearly every page: `ai_presence.rs` lets them, and the others look at what
        // else does.
        face::hold_still(&mut app, true);
        // However long the machine takes, a page opens with what its files hold: what it says meanwhile has tests of its own.
        first_look::held_for(&mut app, Duration::from_mins(3));
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), density);
        let shell = Shell::new();
        let page = shell.lay_out(&kit, &app, width, height);
        Hands { app, shell, kit, size: (width, height), page, clock: 1_000 }.laid()
    }

    #[must_use]
    pub fn laid(mut self) -> Self {
        self.lay_out();
        self
    }

    pub fn lay_out(&mut self) {
        let (width, height) = self.size;
        self.shell.prepare(&mut self.app, self.size);
        self.page = self.shell.lay_out(&self.kit, &self.app, width, height);
        for _ in 0..SETTLES {
            let drawn = Drawn { placed: &self.page, size: self.size, density: self.kit.density };
            // A box that is gone forgets where it was, and nothing in sight moves.
            let seen = |app: &App| {
                let mut all = app.scrolls.clone();
                all.retain(|name, _| drawn.placed.scroll(name).is_some());
                all
            };
            let scrolls = seen(&self.app);
            if !self.shell.settle(&mut self.app, &drawn) {
                let mut now = seen(&self.app);
                now.retain(|name, by| {
                    let stands = drawn.placed.scroll(name).map(|(at, _)| at as f32);
                    scrolls.get(name) != Some(by) && stands != Some(*by)
                });
                assert!(now.is_empty(), "a page scrolled is drawn again, unless it stood there: {now:?}");
                break;
            }
            self.page = self.shell.lay_out(&self.kit, &self.app, width, height);
        }
        self.caption_stands_by_what_is_there();
        plainly::asks(&self.page);
    }

    /// The caption at a target's foot is at the foot of the one under the pointer as the page is now (B186), but for one a press
    /// is carrying off.
    fn caption_stands_by_what_is_there(&self) {
        if self.shell.pressing() {
            return;
        }
        let Some(foot) = self.shell.caption(&self.app).and_then(|caption| caption.foot) else { return };
        let Some(at) = self.shell.pointer() else { panic!("a caption with no pointer") };
        let Some((_, under)) = self.page.pressed(at.0, at.1) else {
            // A die is no node of the page: the table finds it under the pointer itself, and places its caption.
            assert!(self.app.desk.caption.is_some(), "a caption over nothing");
            return;
        };
        assert_eq!(foot.map(f32::to_bits), under.map(f32::to_bits), "the caption stands where its target was");
    }

    pub fn dispatch(&mut self, input: Input<'_>) -> Outcome {
        let drawn = Drawn { placed: &self.page, size: self.size, density: self.kit.density };
        let outcome = self.shell.input(&mut self.app, &drawn, input, self.clock);
        if matches!(input, Input::Key(..)) {
            // A finger is off one key and on the next no sooner than this, and a press arriving twice in one moment is one.
            self.clock += 40;
        }
        if outcome.redraw {
            self.lay_out();
        }
        outcome
    }

    pub fn finger(&mut self, id: i32, phase: FingerPhase, (x, y): (f32, f32)) -> Outcome {
        let time = self.clock;
        self.dispatch(Input::Finger(Finger { id, phase, x, y, time }))
    }

    /// Time passing, ticked only when the page said, as a window sleeps; what is on its way is ticked a frame at a time.
    pub fn wait(&mut self, ms: i64) {
        let end = self.clock + ms;
        while let Some(at) = self.shell.wakes(&self.app, self.clock).filter(|at| *at <= end && self.clock < end) {
            self.clock = if at == i64::MIN { self.clock + 16 } else { self.clock.max(at) };
            let was = self.clock;
            self.dispatch(Input::Tick);
            let next = self.shell.wakes(&self.app, self.clock);
            assert!(
                next.is_none_or(|next| next == i64::MIN || next > was),
                "a tick at {was} leaves one wanted at {next:?}"
            );
        }
        self.clock = self.clock.max(end);
    }

    pub fn tap(&mut self, at: (f32, f32)) {
        self.finger(0, FingerPhase::Down, at);
        self.clock += 40;
        self.finger(0, FingerPhase::Up, at);
    }

    /// [`Window::works_as_a_field`](super::window::Window::works_as_a_field), with `words` typed.
    pub fn works_with(&mut self, name: &str, words: &str) {
        let says = |w: &Self| w.shell.field(&w.app).map(str::to_string);
        let press = |w: &mut Self| {
            let r = w.page.press_at(name).unwrap_or_else(|| panic!("nothing called {name} to press"));
            let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
            w.dispatch(Input::Moved(x, y));
            w.dispatch(Input::Pressed(x, y, Button::Primary, false));
            w.clock += 40;
            w.dispatch(Input::Released(x, y, Button::Primary));
            // Two clicks a moment apart are a double-click.
            w.clock += 1_000;
        };
        let ctrl = |w: &mut Self, key: &str| w.dispatch(Input::Key(key, true, false, false));
        press(self);
        let was = says(self).unwrap_or_else(|| panic!("{name} has not the keys"));
        ctrl(self, "a");
        self.typed(words);
        assert_eq!(says(self).as_deref(), Some(words), "{name}: typed over what was chosen");
        press(self);
        // Each word typed is a step.
        let steps = words.split(' ').count();
        for _ in 0..steps {
            ctrl(self, "z");
        }
        assert_eq!(says(self).as_deref(), Some(was.as_str()), "{name}: taken back, after a click in it");
        for _ in 0..steps {
            self.dispatch(AGAIN);
        }
        assert_eq!(says(self).as_deref(), Some(words), "{name}: done again");
        self.dispatch(Input::Key("home", false, false, false));
        self.dispatch(Input::Key("right", true, true, false));
        std::mem::take(&mut self.app.asked);
        ctrl(self, "x");
        let cut = std::mem::take(&mut self.app.asked).into_iter().find_map(|ask| match ask {
            Ask::Copy { text, .. } => Some(text),
            _ => None,
        });
        let cut = cut.unwrap_or_else(|| panic!("{name}: nothing was cut"));
        let left = says(self).expect("it has the keys still");
        assert!(!cut.is_empty() && format!("{cut}{left}") == words, "{name}: {cut:?} and {left:?}");
        ctrl(self, "v");
        // The Builder's search takes a deck as well.
        let asked = std::mem::take(&mut self.app.asked);
        let paste = |ask: &Ask| matches!(ask, Ask::PasteWords | Ask::PasteDeck);
        assert!(asked.iter().any(paste), "{name}: the clipboard is asked for");
        self.dispatch(Input::Typed(&cut));
        assert_eq!(says(self).as_deref(), Some(words), "{name}: brought in at the caret");
        ctrl(self, "a");
        if was.is_empty() {
            self.dispatch(Input::Key("delete", false, false, false));
        } else {
            for part in neue_pages::shell::pasting(&was, self.shell.many_lines()) {
                self.dispatch(part.input());
            }
            if was.ends_with('\n') {
                self.dispatch(Input::Key("enter", false, false, false));
            }
        }
        assert_eq!(says(self), Some(was), "{name}");
    }

    /// The dialog that is open, on a phone lying down: `field` taken up, and 140 dp left over the soft keyboard that comes. The
    /// line written is in sight, and `action` is reached by a finger in the dialog's margin.
    pub fn low(&mut self, field: &str, action: Option<&str>) {
        self.app.builder.form = Form::Phone { tall: false };
        (self.size, self.app.ime) = ((780, 360), 0);
        self.lay_out();
        let at = self.page.press_at(field).filter(|r| r[3] - r[1] >= 8.0);
        let at = at.unwrap_or_else(|| panic!("{field}: {:?}", self.page.whole(field)));
        self.tap((f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3])));
        self.app.ime = 220;
        self.lay_out();
        for said in ["as the keyboard comes", "as it is written"] {
            let caret = self.page.caret_place().expect("a caret");
            let shown = self.page.press_at(field).expect("the field");
            assert!(self.page.caret_inside(field) && caret[3] >= 12.0, "{field}: the keys are not its");
            let whole = shown[1] - 1.0 <= caret[1] && caret[1] + caret[3] <= shown[3].min(140.0) + 1.0;
            assert!(whole, "{field}, {said}: {caret:?} in {shown:?}");
            self.dispatch(Input::Typed("a"));
            self.lay_out();
        }
        // A list of its own is given little more than it can be used in, so all of the dialog is a short way.
        let whole = (0..3).find_map(|at| self.page.scroll(&format!("scroll:dialog:{at}")));
        let (_, most) = whole.expect("it scrolls whole");
        assert!(most <= 360, "{most} dp to its foot");
        let Some(action) = action else { return };
        for _ in 0..8 {
            let r = self.page.press_at(action).filter(|r| r[3] <= 140.0 && r[3] - r[1] >= 20.0);
            if r.is_some() && r == self.page.whole(action) {
                return;
            }
            self.drag((12.0, 110.0), (12.0, 30.0), 8);
            self.wait(1_500);
        }
        panic!("{action}: {:?} of {:?}", self.page.press_at(action), self.page.whole(action));
    }

    /// The dialog that is open, in the letters and window given: `name` is brought into sight, all its width and most of its
    /// height, by a finger in the dialog's margin and then in what it is over.
    pub fn brings(&mut self, form: Form, size: (i32, i32), letters: f32, name: &str) {
        (self.app.builder.form, self.app.font_scale, self.size) = (form, letters, size);
        self.lay_out();
        let near = |r: Option<[f32; 4]>, whole: Option<[f32; 4]>| {
            r.zip(whole).is_some_and(|(r, whole)| r[2] >= whole[2] && r[3] - r[1] >= (whole[3] - whole[1]) * 0.8)
        };
        let (down, up) = (size.1 as f32 * 0.6, size.1 as f32 * 0.4);
        for at in 0..30 {
            let r = self.page.press_at(name).filter(|r| r[3] - r[1] >= 16.0 && r[2] - r[0] >= 24.0);
            if r.is_some_and(|r| r[3] <= size.1 as f32 && r[2] <= size.0 as f32) && near(r, self.page.whole(name)) {
                return;
            }
            let x = if at < 6 { 10.0 } else { size.0 as f32 * 0.55 };
            // What it is over is read from its top.
            let (from, to) = if (6..12).contains(&at) { (up, down) } else { (down, up) };
            self.drag((x, from), (x, to), 40);
            self.wait(1_500);
        }
        panic!("{name}, {size:?} at {letters}: {:?} of {:?}", self.page.press_at(name), self.page.whole(name));
    }

    /// A double-tap: two taps, the second 120 ms after the first lifts.
    pub fn double_tap(&mut self, first: (f32, f32), second: (f32, f32)) {
        self.tap(first);
        self.clock += 120;
        self.tap(second);
    }

    /// A finger from `from` to `to` in `steps` moves 16 ms apart, then lifted.
    pub fn drag(&mut self, from: (f32, f32), to: (f32, f32), steps: i32) {
        self.finger(0, FingerPhase::Down, from);
        for i in 1..=steps {
            self.clock += 16;
            let t = i as f32 / steps as f32;
            self.finger(0, FingerPhase::Moved, (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
        }
        self.clock += 16;
        self.finger(0, FingerPhase::Up, to);
    }

    /// Typed a key at a time, as a keyboard is: what no page or dialog has a use for as a key is a letter in the field.
    pub fn typed(&mut self, words: &str) {
        for letter in words.chars() {
            let (low, mut own) = (letter.to_ascii_lowercase(), [0; 4]);
            let key = match low {
                'a'..='z' | '0'..='9' => &*low.encode_utf8(&mut own),
                ' ' => "space",
                '/' | '?' => "slash",
                ',' | '<' => "comma",
                '.' | '>' => "period",
                '=' | '+' => "equals",
                '-' | '_' => "minus",
                '[' | '{' => "bracketleft",
                ']' | '}' => "bracketright",
                '`' | '~' => "backquote",
                _ => "",
            };
            let shift = letter.is_ascii_uppercase() || "?<>+_{}~".contains(letter);
            if key.is_empty() || !self.dispatch(Input::Key(key, false, shift, false)).handled {
                self.dispatch(Input::Typed(letter.encode_utf8(&mut [0; 4])));
            }
        }
    }

    /// The field that has the keys, whose words are all chosen, copied, taken out and put back by the keys alone (`B327`).
    pub fn chooses(&mut self, what: &str) {
        let said = |hands: &Hands| hands.shell.field(&hands.app).map(str::to_string);
        self.typed("12");
        self.lay_out();
        let whole = said(self).unwrap_or_else(|| panic!("{what} has no keys"));
        self.app.asked.clear();
        self.dispatch(Input::Key("a", true, false, false));
        self.dispatch(Input::Key("c", true, false, false));
        let copied = self.app.asked.iter().find_map(|ask| match ask {
            Ask::Copy { text, .. } => Some(text.clone()),
            _ => None,
        });
        assert_eq!(copied.as_ref(), Some(&whole), "{what} is chosen and copied whole");
        self.dispatch(Input::Key("delete", false, false, false));
        assert_eq!(said(self).as_deref(), Some(""), "{what} lets go of what was chosen");
        self.dispatch(Input::Key("z", true, false, false));
        assert_eq!(said(self), Some(whole), "{what} goes back");
        self.app.asked.clear();
        self.lay_out();
    }

    /// Where the builder's panes and cards stand.
    pub fn frame(&self) -> Rc<Frame> {
        self.app.builder.frame().expect("the builder drawn")
    }

    /// The middle of the box named `name`.
    pub fn middle(&self, name: &str) -> (f32, f32) {
        let r = self.rect(name);
        (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
    }

    pub fn rect(&self, name: &str) -> [f32; 4] {
        self.page
            .targets(name)
            .into_iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("{name} is not on the page"))
            .1
    }

    pub fn main(&self) -> usize {
        self.app.builder.deck.main.len()
    }

    pub fn total(&self) -> usize {
        self.app.builder.deck.total_cards()
    }
}
