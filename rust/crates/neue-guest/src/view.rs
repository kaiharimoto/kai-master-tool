//! The page's window in the browser: what the script says told to the page, what the page wants said to the script, and its
//! frame drawn when something changed. What is told is read leniently and never trusted to be there.

use std::collections::{BTreeMap, BTreeSet};

use neue_core::duel::lounge::lounge_auth::NOT_LET_IN;
use neue_core::layout::form_factor::FormFactor;
use neue_core::stored::generated::NeueTheme;
use neue_core::ydk::deck_file;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::Placed;
use neue_kit::reader::Said;
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::Form;
use neue_pages::cursor;
use neue_pages::desk::{Ask, Button, Holding, Input, Wheel, WheelSystem};
use neue_pages::faces;
use neue_pages::fingers::{Finger, FingerPhase, SLOP_DP};
use neue_pages::ground::WindowGround;
use neue_pages::lounge::guest::{self, Answer, Asks};
use neue_pages::shell::{App, Drawn, Shell};
use serde_json::{Value, json};
use skia_safe::{AlphaType, ColorType, ImageInfo, Surface, surfaces};

use crate::ear::{self, Asked};
use crate::keys;

/// The largest window drawn, in pixels either way: a size past it is a mistake.
const MOST: i64 = 8_192;

/// How long after a picture could not be had it is asked for again, the first time and each after it (LATER 47).
const AGAIN: [i64; 5] = [3_000, 5_000, 10_000, 20_000, 40_000];

/// The most seconds the door is believed.
const LONGEST: i64 = 600;

/// What a chosen file is given as (`FILE`, page.js): no passcode is less than one.
const FILE: i32 = -1;

/// The page in its window.
pub struct View {
    app: App,
    shell: Shell,
    fonts: Fonts,
    ground: WindowGround,
    /// Its size in pixels, and its pixels a dp.
    size: (i32, i32),
    density: f32,
    laid: Option<(Placed, Kit)>,
    /// Whether what is drawn is not what stands.
    stale: bool,
    surface: Option<Surface>,
    pixels: Vec<u8>,
    /// The pictures asked of the browser and not come yet.
    fetching: BTreeSet<i32>,
    /// Those that could not be had yet, how often each was asked for, and when they are asked for once more.
    late: BTreeMap<i32, usize>,
    again: Option<i64>,
    /// The name of the file a friend chose, until its bytes are given.
    chosen: String,
    wants: Vec<Value>,
    /// What the field that has the keys said when the browser was last told, if one did.
    field: Option<String>,
    /// The finger that went down on a field and has not travelled since: which, where and the field's name.
    on_field: Option<(i32, (f32, f32), String)>,
    /// Whether the field was tapped, which asks for the keyboard again: a phone opens it for a tap alone, and puts it away on
    /// its own while the field still has the keys.
    tapped: bool,
    /// Whether that was the passcode.
    hides: bool,
    now: i64,
    /// What a screen reader was last told of the page.
    heard: String,
}

/// When a frame is wanted, as the script is told: less than none for never, and at once for what is moving, whose moment is the
/// least there is.
pub fn when(at: Option<i64>) -> f64 {
    at.map_or(-1.0, |at| at.max(0) as f64)
}

fn number(v: &Value, key: &str) -> f32 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32
}

fn whole(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0) as i64
}

fn word<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn is(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

impl View {
    /// The page opened: what this browser kept by its names under `kept`, the day under `today`, and whether it asks for a dark
    /// page; with the window's size as [`View::told`] reads one.
    pub fn open(message: &Value) -> Option<Self> {
        let fonts = Fonts::new().ok()?;
        let kept = |key: &str| message.get("kept")?.get(key)?.as_str().map(str::to_string);
        let (mut app, shell) = guest::page(kept, word(message, "today"));
        if is(message, "dark") {
            app.update_settings(|settings| settings.theme = NeueTheme::Ink);
        }
        let mut view = View {
            app,
            shell,
            fonts,
            ground: WindowGround::default(),
            size: (0, 0),
            density: 1.0,
            laid: None,
            stale: true,
            surface: None,
            pixels: Vec::new(),
            fetching: BTreeSet::new(),
            late: BTreeMap::new(),
            again: None,
            wants: Vec::new(),
            field: None,
            on_field: None,
            chosen: String::new(),
            tapped: false,
            hides: false,
            now: 0,
            heard: String::new(),
        };
        // A browser tells no page whether somebody listens to it.
        view.app.listened = true;
        view.sized(message);
        Some(view)
    }

    /// The window's size, its pixels a dp, and whether it is touched.
    fn sized(&mut self, v: &Value) {
        let (width, height) = (whole(v, "width").clamp(1, MOST) as i32, whole(v, "height").clamp(1, MOST) as i32);
        self.density = number(v, "density").clamp(0.5, 8.0);
        self.size = (width, height);
        // How much of its foot the soft keyboard stands over: the page keeps its size, as the app's does on a phone.
        self.app.ime = whole(v, "ime").clamp(0, i64::from(height)) as i32;
        let (w, h) = (width as f32 / self.density, height as f32 / self.density);
        self.app.builder.form = match FormFactor::of(w, h, is(v, "touch")) {
            FormFactor::Desk => Form::Desk,
            FormFactor::Tablet => Form::Tablet,
            FormFactor::Phone => Form::Phone { tall: h > w },
        };
        // A page is one picture, which the size of words a friend chose for their browser or phone does not reach by itself.
        self.app.font_scale = v.get("text").and_then(Value::as_f64).map_or(1.0, |t| t.clamp(0.8, 1.3) as f32);
        self.surface = None;
        self.changed();
    }

    fn changed(&mut self) {
        (self.laid, self.stale) = (None, true);
    }

    /// Something the script says: `is` says what.
    pub fn told(&mut self, v: &Value) {
        self.now = self.now.max(whole(v, "at"));
        let at = (number(v, "x"), number(v, "y"));
        let button = if whole(v, "button") == 2 { Button::Secondary } else { Button::Primary };
        if v.get("shift").is_some() {
            let held = Holding { ctrl: is(v, "ctrl"), shift: is(v, "shift"), alt: is(v, "alt") };
            if held != self.app.holding {
                self.does(Input::Holding(held));
            }
        }
        match word(v, "is") {
            "size" => {
                self.sized(v);
                // The field that has the keys is brought out from under the keyboard.
                self.settles();
            }
            "me" => {
                self.answered(Answer::Known(is(v, "known")));
                self.answered(Answer::Me(whole(v, "status") as u16));
            }
            "entered" => self.answered(Answer::Entered(whole(v, "status") as u16, word(v, "words").to_string())),
            "opened" => self.answered(Answer::Opened),
            "heard" if guest::beats(&mut self.app, word(v, "text")) => {}
            "look" => {
                if guest::looks(&mut self.app) {
                    self.changed();
                }
            }
            "heard" => self.answered(Answer::Heard(word(v, "text").to_string())),
            "closed" if whole(v, "code") == i64::from(NOT_LET_IN) => self.answered(Answer::NotLetIn),
            "closed" => self.answered(Answer::Closed(whole(v, "ago").max(0))),
            "later" => self.comes_later(whole(v, "id") as i32, whole(v, "after")),
            "asked" => self.asked(v),
            // Its bytes are given next.
            "file" => self.chosen = word(v, "name").to_string(),
            "elsewhere" => self.answered(Answer::Elsewhere),
            "time" => self.answered(Answer::Time),
            "move" => self.does(Input::Moved(at.0, at.1)),
            "down" => self.does(Input::Pressed(at.0, at.1, button, is(v, "shift"))),
            "up" => self.does(Input::Released(at.0, at.1, button)),
            "left" => self.does(Input::Left),
            "lost" => self.does(Input::Lost),
            "wheel" => {
                // Its pixels, as notches of the Mac's 10 dp: a list goes as far as the browser would have scrolled it.
                let notches = number(v, "by") / 10.0;
                let shift = is(v, "shift");
                self.does(Input::Wheel(Wheel { notches, shift, system: WheelSystem::Mac, lines: 1.0 }));
            }
            "finger" => {
                let phase = match word(v, "phase") {
                    "down" => FingerPhase::Down,
                    "move" => FingerPhase::Moved,
                    "up" => FingerPhase::Up,
                    _ => FingerPhase::Cancelled,
                };
                let (id, time) = (whole(v, "id") as i32, self.now);
                let field = self.field_at(at);
                match phase {
                    FingerPhase::Down => self.on_field = field.map(|name| (id, at, name)),
                    FingerPhase::Moved => {
                        // One that strays drags the page: the keyboard is not asked for where it is let go of.
                        let slop = SLOP_DP * self.density;
                        let far =
                            |(_, from, _): &mut (i32, (f32, f32), String)| (at.0 - from.0).hypot(at.1 - from.1) > slop;
                        self.on_field.take_if(|down| down.0 != id || far(down));
                    }
                    FingerPhase::Up => {
                        let down = self.on_field.take().filter(|(finger, ..)| *finger == id);
                        self.tapped = down.is_some_and(|(_, _, name)| field.as_ref() == Some(&name));
                    }
                    FingerPhase::Cancelled => self.on_field = None,
                }
                self.does(Input::Finger(Finger { id, phase, x: at.0, y: at.1, time }));
            }
            "key" => self.key(v),
            "typed" => self.does(Input::Typed(word(v, "text"))),
            "says" => {
                // A soft keyboard keeps the field's whole text itself.
                self.field = Some(word(v, "text").to_string());
                self.does(Input::Query(word(v, "text")));
            }
            _ => {}
        }
    }

    /// Something a screen reader asked of the page.
    fn asked(&mut self, v: &Value) {
        match ear::asked(&self.told_of(), word(v, "id"), word(v, "ask"), word(v, "text")) {
            Some(Asked::Of(does, ask)) => self.does(Input::Asked(&does, ask)),
            Some(Asked::Write(does, words)) => {
                self.does(Input::Asked(&does, Ask::Focus));
                self.does(Input::Query(&words));
            }
            None => {}
        }
    }

    /// The page as it stands, in the kit's words for a reader.
    fn told_of(&mut self) -> Said {
        self.lay_out();
        let Some((placed, _)) = &self.laid else { return Said::default() };
        let mut page = placed.said();
        page.inside.extend(self.app.aloud.said());
        page
    }

    /// The page for a screen reader, where it is another than was last told.
    pub fn said(&mut self) -> Option<String> {
        let mut page = self.told_of();
        if let Some(words) = self.app.aloud.reads_step(&page) {
            let had = self.app.aloud.said().len();
            self.app.says(&words);
            page.inside.extend(self.app.aloud.said().into_iter().skip(had));
        }
        let (placed, _) = self.laid.as_ref()?;
        // As the app's own windows tell it (`Host::tell`).
        let on = self.shell.reads_on(&self.app, placed);
        let on = ear::focused(&page, on.as_deref().or(placed.caret_name().as_deref()));
        let among = self.shell.reads_among(&self.app).and_then(|name| ear::focused(&page, Some(&name)));
        let said = ear::written(&page, on, among.filter(|row| Some(*row) != on), guest::at_table(&self.app));
        (said != self.heard).then(|| {
            self.heard.clone_from(&said);
            said
        })
    }

    /// The name of the field at a point of the page.
    fn field_at(&self, at: (f32, f32)) -> Option<String> {
        let (placed, _) = self.laid.as_ref()?;
        placed.pressed(at.0, at.1).filter(|(press, _)| press.text).map(|(press, _)| press.name.clone())
    }

    /// A key, and what it types where nothing took it.
    fn key(&mut self, v: &Value) {
        let (ctrl, shift, alt) = (is(v, "ctrl"), is(v, "shift"), is(v, "alt"));
        let name = keys::name(word(v, "code"));
        let handled = name.is_some_and(|name| {
            let name = name.as_str();
            self.input(if is(v, "again") {
                Input::Again(name, ctrl, shift, alt)
            } else {
                Input::Key(name, ctrl, shift, alt)
            })
        });
        // A key's own text is one character; a key with a name ("Shift", "Dead") types nothing.
        let text = word(v, "key");
        if !handled && !ctrl && text.chars().count() == 1 {
            self.does(Input::Typed(text));
        }
    }

    fn does(&mut self, input: Input<'_>) {
        self.input(input);
    }

    fn input(&mut self, input: Input<'_>) -> bool {
        if !matches!(input, Input::Tick) {
            self.app.ambient.input(self.now);
        }
        self.lay_out();
        let Some((placed, kit)) = &self.laid else { return false };
        let drawn = Drawn { placed, size: self.size, density: kit.density };
        let outcome = self.shell.input(&mut self.app, &drawn, input, self.now);
        if outcome.redraw {
            self.changed();
            self.settles();
        }
        // The words by the pointer are painted over the page, which stands as it was laid out.
        self.stale |= outcome.repaint;
        outcome.handled
    }

    fn settles(&mut self) {
        self.lay_out();
        let Some((placed, kit)) = &self.laid else { return };
        let drawn = Drawn { placed, size: self.size, density: kit.density };
        if self.shell.settle(&mut self.app, &drawn) {
            self.changed();
        }
    }

    fn answered(&mut self, answer: Answer) {
        guest::answered(&mut self.app, answer);
        self.changed();
        // What the pointer rests on may have gone, and its words with it.
        self.settles();
        // A card that came to stand somewhere else begins to move there.
        self.does(Input::Tick);
    }

    /// The cards, for 0, a deck's file for [`FILE`], or a card's picture as its file; no bytes, and it could not be had.
    pub fn given(&mut self, passcode: i32, bytes: Vec<u8>) {
        if passcode == FILE {
            // Read as the apps read a deck's file: a Windows program may have written it in UTF-16.
            let name = std::mem::take(&mut self.chosen);
            self.answered(Answer::File(name, deck_file::text(&bytes)));
            return;
        }
        if passcode == 0 {
            self.answered(Answer::Cards((!bytes.is_empty()).then_some(bytes)));
            return;
        }
        self.fetching.remove(&passcode);
        self.late.remove(&passcode);
        match faces::decode(passcode, &bytes) {
            Ok(image) => self.app.faces.put(passcode, image),
            Err(_) => self.app.faces.fail(passcode),
        }
        self.changed();
    }

    /// A picture could not be had just now: its card is its name, and it is asked for again in a while, a few times:
    /// not before the `after` seconds the door says.
    fn comes_later(&mut self, passcode: i32, after: i64) {
        self.fetching.remove(&passcode);
        let tries = self.late.entry(passcode).or_default();
        if let Some(wait) = AGAIN.get(*tries) {
            *tries += 1;
            let at = self.now + (*wait).max(after.clamp(0, LONGEST) * 1_000);
            self.again = self.again.max(Some(at));
            self.app.faces.miss(passcode);
        } else {
            self.app.faces.fail(passcode);
        }
        self.changed();
    }

    fn lay_out(&mut self) {
        if self.laid.is_some() {
            return;
        }
        let (look, high): (Look, bool) = self.app.look();
        let kit = Kit::new(self.fonts.clone(), *tokens().colors(look, high), self.density);
        let placed = self.shell.lay_out(&kit, &self.app, self.size.0, self.size.1);
        for passcode in self.app.faces.settle() {
            let had = self.app.faces.has(passcode) || self.app.faces.given_up(passcode);
            if !had && self.fetching.insert(passcode) {
                // Asked of the door by its number alone, whatever a card's own record says.
                self.wants.push(json!({ "do": "picture", "id": passcode }));
            }
        }
        self.laid = Some((placed, kit));
    }

    /// What is wanted of the browser, as one JSON list, and the field that has the keys when that changed.
    pub fn asks(&mut self) -> String {
        for ask in guest::asks(&mut self.app) {
            self.wants.push(match ask {
                Asks::Me => json!({ "do": "me" }),
                Asks::Enter(body) => json!({ "do": "enter", "body": body }),
                Asks::Cards => json!({ "do": "cards" }),
                Asks::Open => json!({ "do": "open" }),
                Asks::Send(text) => json!({ "do": "send", "text": text }),
                Asks::Shut => json!({ "do": "shut" }),
                Asks::Reload => json!({ "do": "reload" }),
                Asks::Keep(name, kept) => json!({ "do": "keep", "name": name, "kept": kept }),
                Asks::Remember(token) => json!({ "do": "remember", "body": json!({ "token": token }).to_string() }),
                Asks::Choose => json!({ "do": "choose" }),
                Asks::Save { name, text } => json!({ "do": "save", "name": name, "text": text }),
                Asks::Wait(ms) => json!({ "do": "wait", "ms": ms }),
                Asks::HoldKeys(on) => json!({ "do": "keys", "on": on }),
            });
        }
        // What a page asks of the system that a browser has too; the rest is the app's alone.
        for ask in std::mem::take(&mut self.app.asked) {
            if let neue_pages::menus::Ask::Copy { text, .. } = ask {
                self.wants.push(json!({ "do": "copy", "text": text }));
            }
        }
        let field = self.shell.field(&self.app);
        let hides = guest::hides(&self.app);
        let tapped = std::mem::take(&mut self.tapped) && field.is_some();
        if field != self.field.as_deref() || hides != self.hides || tapped {
            self.field = field.map(str::to_string);
            self.hides = hides;
            self.wants.push(json!({ "do": "field", "says": self.field, "hides": hides }));
        }
        Value::Array(std::mem::take(&mut self.wants)).to_string()
    }

    /// When a frame is next wanted though nothing is done.
    pub fn wakes(&self, now: i64) -> Option<i64> {
        [self.shell.wakes(&self.app, now), self.again].into_iter().flatten().min()
    }

    /// The page at `now`, when it is not what was last drawn: red, green, blue and alpha, a byte each, row by row.
    pub fn frame(&mut self, now: i64) -> Option<&[u8]> {
        self.now = self.now.max(now);
        if self.app.introduce() {
            self.changed();
        }
        if self.again.take_if(|at| *at <= self.now).is_some() {
            self.app.faces.ask_again();
            self.changed();
        }
        if self.wakes(self.now).is_some_and(|at| at <= self.now) || self.app.waker.take() {
            self.does(Input::Tick);
        }
        if !std::mem::take(&mut self.stale) {
            return None;
        }
        self.lay_out();
        let (width, height) = self.size;
        let info = ImageInfo::new((width, height), ColorType::RGBA8888, AlphaType::Premul, None);
        if self.surface.is_none() {
            self.surface = surfaces::raster(&info, None, None);
        }
        let (Some(surface), Some((placed, kit))) = (&mut self.surface, &mut self.laid) else { return None };
        self.ground.paint(surface.canvas(), kit, None, self.size, placed);
        if let Some(caption) = self.shell.caption(&self.app) {
            cursor::draw_caption(surface.canvas(), kit, caption, self.size);
        }
        // The page's paper covers all of it, so nothing is see-through and the colours are whole.
        let row = width as usize * 4;
        self.pixels.resize(row * height as usize, 0);
        surface.read_pixels(&info, &mut self.pixels, row, (0, 0)).then_some(&self.pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::{View, when};
    use neue_core::duel::lounge::lounge_wire::{self, LoungeWire, Welcome};
    use neue_kit::layout::Placed;
    use serde_json::{Value, json};

    fn opened(v: &Value) -> View {
        let mut open = json!({ "width": 800, "height": 600, "density": 1, "today": "2026-12-15", "kept": {} });
        if let (Some(open), Some(more)) = (open.as_object_mut(), v.as_object()) {
            open.extend(more.clone());
        }
        View::open(&open).expect("a page")
    }

    fn does(asks: &str) -> Vec<String> {
        let all: Vec<Value> = serde_json::from_str(asks).expect("a list");
        all.iter().map(|ask| ask["do"].as_str().expect("what").to_string()).collect()
    }

    /// What a reader is told, laid flat, or nothing where it was told already.
    fn told(view: &mut View) -> Vec<Value> {
        fn flat(v: &Value, out: &mut Vec<Value>) {
            for one in v["in"].as_array().into_iter().flatten() {
                out.push(one.clone());
                flat(one, out);
            }
        }
        let mut out = Vec::new();
        if let Some(said) = view.said() {
            flat(&serde_json::from_str(&said).expect("a page"), &mut out);
        }
        out
    }

    fn named<'a>(all: &'a [Value], name: &str) -> &'a Value {
        all.iter().find(|said| said["name"] == name).unwrap_or_else(|| panic!("no {name}: {all:?}"))
    }

    #[test]
    fn a_reader_is_told_the_page_and_comes_in_by_it_alone() {
        let mut view = opened(&json!({}));
        view.asks();
        view.told(&json!({ "is": "me", "status": 401, "at": 3 }));
        let all = told(&mut view);
        assert!(told(&mut view).is_empty(), "told once");
        let (field, enter) =
            (all.iter().find(|said| said["what"] == "field").expect("a field"), named(&all, "Come in"));
        assert_eq!((&enter["what"], &enter["press"]), (&json!("button"), &Value::Null), "nothing is written yet");
        let at: Vec<i64> = field["at"].as_array().expect("a box").iter().map(|n| n.as_i64().expect("pixels")).collect();
        assert!(at[0] < at[2] && at[1] < at[3], "it stands where it is drawn: {at:?}");
        // One that cannot be pressed is not, whoever asks.
        view.told(&json!({ "is": "asked", "id": enter["id"], "ask": "press" }));
        assert!(!view.asks().contains("enter"));
        view.told(&json!({ "is": "asked", "id": field["id"], "ask": "write", "text": "made up" }));
        let after = view.said().expect("another page");
        assert!(!after.contains("made up"), "a passcode is not told");
        let whole: Value = serde_json::from_str(&after).expect("a page");
        assert_eq!((&whole["on"], &whole["held"]), (&field["id"], &json!(false)), "the keys are in the field");
        assert!(after.contains(r#""name":"Come in","press":true"#), "{after}");
        view.asks();
        view.told(&json!({ "is": "asked", "id": enter["id"], "ask": "press" }));
        assert!(view.asks().contains(r#"{\"passcode\":\"made up\"}"#));
        // What went wrong is said by itself, and only once.
        view.told(&json!({ "is": "entered", "status": 403, "words": "That is not the passcode" }));
        let notes = |all: &[Value]| all.iter().filter(|said| said["what"] == "note").count();
        assert_eq!(notes(&told(&mut view)), 1);
        view.told(&json!({ "is": "asked", "id": "1", "ask": "press" }));
        view.told(&json!({ "is": "asked", "id": "no number", "ask": "press" }));
        view.told(&json!({ "is": "asked", "id": enter["id"], "ask": "something" }));
        assert_eq!(notes(&told(&mut view)), 0, "told already");
    }

    #[test]
    fn the_page_asks_who_it_is_draws_and_types_the_passcode() {
        let mut view = opened(&json!({}));
        assert_eq!(does(&view.asks()), ["me"]);
        assert_eq!(view.frame(1).expect("a first frame").len(), 800 * 600 * 4);
        assert!(view.frame(2).is_none(), "nothing changed");
        view.told(&json!({ "is": "me", "status": 401, "at": 3 }));
        assert!(view.asks().contains(r#"{"do":"field","hides":true,"says":""}"#), "the passcode's field has the keys");
        for key in ["a", "B", " ", "1"] {
            view.told(&json!({ "is": "key", "code": "", "key": key }));
        }
        view.told(&json!({ "is": "key", "code": "ShiftLeft", "key": "Shift" }));
        view.told(&json!({ "is": "key", "code": "KeyV", "key": "v", "ctrl": true, "shift": false }));
        assert!(view.app.holding.ctrl, "what is held is known to the hands");
        view.told(&json!({ "is": "holding", "shift": false }));
        assert!(!view.app.holding.ctrl);
        assert!(view.asks().contains(r#""says":"aB 1""#));
        view.told(&json!({ "is": "says", "text": "from a phone" }));
        assert_eq!(view.asks(), "[]", "what the keyboard itself said is not said back to it");
        view.told(&json!({ "is": "key", "code": "Enter", "key": "Enter" }));
        assert!(view.asks().contains(r#"{\"passcode\":\"from a phone\"}"#));
        assert!(view.frame(4).is_some());
        // The name is a word like any other, though both fields begin empty.
        view.asks();
        view.told(&json!({ "is": "entered", "status": 204, "words": "" }));
        let asked = view.asks();
        assert!(!asked.contains(r#""hides":true"#) && asked.contains(r#""hides":false"#), "{asked}");
    }

    /// A phone's keyboard comes for a tap on a field, and for no finger that only passes over one or is let go of there.
    #[test]
    fn a_tap_on_a_field_asks_for_the_keyboard_and_a_drag_over_it_does_not() {
        let mut view = opened(&json!({ "touch": true, "width": 393, "height": 659 }));
        view.asks();
        view.told(&json!({ "is": "me", "status": 401, "at": 3 }));
        view.asks();
        view.frame(4);
        let (placed, _) = view.laid.as_ref().expect("laid out");
        let r = placed.press_at("guest:code").expect("the passcode's field");
        let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        let mut at = 10;
        let mut goes = |from: (f32, f32), to: (f32, f32)| {
            for (phase, (x, y)) in [("down", from), ("move", to), ("up", to)] {
                at += 40;
                view.told(&json!({ "is": "finger", "id": 1, "phase": phase, "x": x, "y": y, "at": at }));
            }
            does(&view.asks()).contains(&"field".to_string())
        };
        assert!(goes((x, y), (x + 3.0, y)), "a tap, though the field has the keys already");
        assert!(!goes((x, y - 150.0), (x, y)), "let go of over it");
        assert!(!goes((x - 100.0, y), (x + 100.0, y)), "dragged along it");
        assert!(goes((x, y), (x, y)));
    }

    /// What is pressed as `name` has words by the pointer: whether it is there.
    fn captions(placed: &mut Placed, name: &str) -> bool {
        if let Some(press) = placed.press.as_mut().filter(|press| press.name == name) {
            *press = press.clone().caption("Open it");
            return true;
        }
        placed.children.iter_mut().any(|child| captions(child, name))
    }

    /// The words by the pointer are drawn as they come and taken away as they go, though nothing of the page is laid out again.
    #[test]
    fn a_caption_that_comes_or_goes_is_drawn() {
        let mut view = opened(&json!({}));
        view.told(&json!({ "is": "me", "status": 401, "at": 3 }));
        view.frame(4);
        let placed = &mut view.laid.as_mut().expect("laid out").0;
        assert!(captions(placed, "guest:code"));
        let [left, top, ..] = placed.press_at("guest:code").expect("its place");
        view.told(&json!({ "is": "move", "x": 2, "y": 598, "at": 5 }));
        view.stale = true;
        // Never said pixel by pixel.
        let same = |a: &[u8], b: &[u8]| a == b;
        let bare = view.frame(6).expect("drawn").to_vec();
        view.told(&json!({ "is": "move", "x": left + 4.0, "y": top + 4.0, "at": 7 }));
        assert!(view.shell.caption(&view.app).is_some());
        let said = view.frame(8).expect("the caption is drawn").to_vec();
        assert!(!same(&said, &bare));
        assert!(view.frame(9).is_none(), "nothing changed since");
        view.told(&json!({ "is": "left", "at": 10 }));
        assert!(same(view.frame(11).expect("it is taken away"), &bare));
        assert!(view.frame(12).is_none());
    }

    /// B1149: words by the pointer go with what they were of, though the page changed by an answer and no hand moved.
    #[test]
    fn a_caption_goes_with_the_button_it_was_of() {
        let mut view = opened(&json!({}));
        view.told(&json!({ "is": "me", "status": 401, "at": 3 }));
        view.frame(4);
        // It says why it cannot be pressed yet.
        let [left, top, ..] = view.laid.as_ref().expect("laid out").0.press_at("guest:enter").expect("its place");
        view.told(&json!({ "is": "move", "x": left + 12.0, "y": top + 12.0, "at": 5 }));
        assert!(view.shell.caption(&view.app).is_some());
        view.told(&json!({ "is": "entered", "status": 204, "words": "", "at": 7 }));
        view.frame(8);
        let placed = &view.laid.as_ref().expect("laid out").0;
        assert!(placed.press_at("guest:enter").is_none(), "that button is gone");
        let under = placed.pressed(left + 12.0, top + 12.0).map(|(press, _)| press.name.clone());
        assert!(under.is_none() && view.shell.caption(&view.app).is_none(), "{under:?}");
    }

    #[test]
    fn what_moves_is_drawn_at_once_and_what_rests_never() {
        let told = [Some(i64::MIN), Some(70), None].map(|at| when(at).to_string());
        assert_eq!(told, ["0", "70", "-1"]);
    }

    /// B864: a friend's own size of text, within what the pages are laid out for; none said is the usual.
    #[test]
    fn words_are_as_large_as_the_friend_has_them() {
        let phone = |text: Value| json!({ "is": "size", "width": 1080, "height": 2400, "density": 2.625, "touch": true, "text": text });
        let mut view = opened(&phone(json!(null)));
        let usual = view.app.text_scale();
        for (text, scale) in [(json!(1.25), 1.25), (json!(3), 1.3), (json!(0.1), 0.8), (json!("large"), 1.0)] {
            view.told(&phone(text.clone()));
            assert!((view.app.text_scale() / usual - scale).abs() < 0.001, "{text}: {}", view.app.text_scale());
        }
    }

    /// B873: a deck's file is read as the apps read it, whichever way a Windows program wrote its letters.
    #[test]
    fn a_deck_written_in_utf_16_is_read() {
        let mut view = opened(&json!({ "kept": { "lounge.token": "made-up" } }));
        view.told(&json!({ "is": "me", "status": 204 }));
        view.given(0, b"[]".to_vec());
        view.told(&json!({ "is": "opened" }));
        let you = Welcome { you: "m1".into(), token: "made-up".into(), proto: lounge_wire::PROTO };
        view.told(
            &json!({ "is": "heard", "text": lounge_wire::encode(&LoungeWire::Welcome(you)).expect("a message") }),
        );
        view.asks();
        let deck = "#main\n900000001\n#extra\n!side\n";
        let wide = |of: fn(u16) -> [u8; 2]| deck.encode_utf16().flat_map(of).collect::<Vec<u8>>();
        let marked = [vec![0xFF, 0xFE], wide(u16::to_le_bytes)].concat();
        for (name, bytes) in [("plain", deck.as_bytes().to_vec()), ("marked", marked), ("bare", wide(u16::to_be_bytes))]
        {
            view.told(&json!({ "is": "file", "name": format!("{name}.ydk") }));
            view.given(super::FILE, bytes);
            let asks: Value = serde_json::from_str(&view.asks()).expect("asks");
            let sent = asks.as_array().expect("a list").iter().find(|a| a["do"] == "send").expect("the deck is sent");
            let sent = sent["text"].as_str().expect("words");
            assert!(sent.contains("#main\\n900000001\\n#extra") && sent.contains(name), "{sent}");
        }
    }

    /// A card whose picture the door could not have just then is its name, and the page asks for it again by itself, a few times and no more; one
    /// there is none of is asked for once (LATER 47).
    #[test]
    fn a_picture_that_comes_later_is_asked_for_again() {
        let mut view = opened(&json!({}));
        let drawn = |view: &mut View, at: i64| {
            // As a card on the table is, each time the page is laid out.
            view.app.faces.also(vec![900_000_001, 900_000_002]);
            view.changed();
            view.frame(at);
            let asks: Vec<Value> = serde_json::from_str(&view.asks()).expect("a list");
            asks.iter()
                .filter(|ask| ask["do"] == "picture")
                .map(|ask| ask["id"].as_i64().expect("one"))
                .collect::<Vec<_>>()
        };
        assert_eq!(drawn(&mut view, 1_000), [900_000_001, 900_000_002]);
        view.given(900_000_002, Vec::new());
        let mut at = 1_000;
        for wait in super::AGAIN {
            view.told(&json!({ "is": "later", "id": 900_000_001, "at": at }));
            assert!(drawn(&mut view, at + wait - 1).is_empty(), "not before {wait}");
            assert!(view.wakes(at).is_some_and(|when| when <= at + wait), "it wakes for it by itself");
            at += wait;
            assert_eq!(drawn(&mut view, at), [900_000_001]);
        }
        view.told(&json!({ "is": "later", "id": 900_000_001, "at": at }));
        assert!(drawn(&mut view, at + 600_000).is_empty(), "and then it stands as it is");
        // All that wait are asked for at once, so none sooner than it was told: that would cost it one of its times.
        let mut view = opened(&json!({}));
        let _ = drawn(&mut view, 1_000);
        view.told(&json!({ "is": "later", "id": 900_000_001, "after": 41, "at": 1_000 }));
        view.told(&json!({ "is": "later", "id": 900_000_002, "at": 1_000 }));
        assert!(drawn(&mut view, 41_999).is_empty());
        assert_eq!(drawn(&mut view, 42_000), [900_000_001, 900_000_002]);
        // Where the door says for how long, it is not asked before that, nor for ever later whatever it says.
        for (after, waits) in [(41, 41_000), (1, 3_000 + 2_000), (1_000_000, 600_000)] {
            let mut view = opened(&json!({}));
            let _ = drawn(&mut view, 1_000);
            view.given(900_000_002, Vec::new());
            let mut at = 1_000;
            if after == 1 {
                // The second time its own pause is the longer.
                view.told(&json!({ "is": "later", "id": 900_000_001, "at": at }));
                at += 3_000;
                assert_eq!(drawn(&mut view, at), [900_000_001]);
            }
            let waits = if after == 1 { 5_000 } else { waits };
            view.told(&json!({ "is": "later", "id": 900_000_001, "after": after, "at": at }));
            assert!(drawn(&mut view, at + waits - 1).is_empty(), "{after}");
            assert_eq!(drawn(&mut view, at + waits), [900_000_001], "{after}");
        }
    }

    #[test]
    fn whatever_the_script_says_is_lived_with() {
        let mut view = opened(&json!({ "width": -5, "height": 1e300, "density": "x", "dark": true }));
        for v in
            [json!(null), json!([]), json!({ "is": 7 }), json!({ "is": "size" }), json!({ "is": "finger", "x": "no" })]
        {
            view.told(&v);
        }
        view.told(&json!({ "is": "heard", "text": "{\"no\":" }));
        view.given(0, b"not cards".to_vec());
        view.given(12, Vec::new());
        assert!(view.frame(9).is_some());
    }
}
