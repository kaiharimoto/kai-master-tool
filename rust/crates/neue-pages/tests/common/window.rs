//! A window over a library of its own in a folder of its own, pressed as a person presses it.

use std::time::{Duration, Instant};

use neue_core::json;
use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::stored::generated::{DeckWeb, PrepDoc};
use neue_kit::kit::Role;
use neue_kit::layout::{Constraints, INFINITY, Property, measure};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::menus::Ask;
use neue_pages::prep::Prep;
use neue_pages::shell::PageId;
use neue_pages::webs::{self, Webs};
use neue_profile::DataRoot;
use neue_store::decks::{self, StoredDeck};
use tempfile::TempDir;

use super::hands::Hands;

pub struct Window {
    pub hands: Hands,
    /// Kept while the test runs.
    pub dir: TempDir,
}

/// The made-up field of `fixtures/ui/format/`: a web of five decks, the first and the fourth the person's.
pub fn field() -> String {
    let file = super::decks::folder_of("format").join("field.ydkw");
    std::fs::read_to_string(file).expect("the web")
}

impl Window {
    /// The scene's window with an empty library.
    pub fn bare(form: Form, (width, height): (i32, i32), density: f32) -> Self {
        Self::on(tempfile::tempdir().expect("a folder"), form, (width, height), density)
    }

    /// The app out of sight on a phone, ended there with no word, and opened again on the same folder.
    #[must_use]
    pub fn ended(mut self) -> Self {
        let (form, size, density) = (self.hands.app.builder.form, self.hands.size, self.hands.kit.density);
        self.hands.app.out_of_sight();
        let Window { hands, dir } = self;
        drop(hands);
        Self::on(dir, form, size, density)
    }

    /// Another start of the app on what is on the disk this moment, as where the process was ended now: this one goes on and keeps nothing there.
    #[must_use]
    pub fn cut_off_now(&self) -> Self {
        fn copied(from: &std::path::Path, to: &std::path::Path) {
            std::fs::create_dir_all(to).expect("made");
            for entry in std::fs::read_dir(from).into_iter().flatten().flatten() {
                let (from, to) = (entry.path(), to.join(entry.file_name()));
                if from.is_dir() {
                    copied(&from, &to);
                } else if let Err(why) = std::fs::copy(&from, &to) {
                    // One that is written beside its place goes as it comes to it.
                    assert_eq!(why.kind(), std::io::ErrorKind::NotFound, "{}", from.display());
                }
            }
        }
        let dir = tempfile::tempdir().expect("a folder");
        copied(&self.dir.path().join("data"), &dir.path().join("data"));
        Self::on(dir, self.hands.app.builder.form, self.hands.size, self.hands.kit.density)
    }

    fn on(dir: TempDir, form: Form, (width, height): (i32, i32), density: f32) -> Self {
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let db = neue_store::open(&root).expect("the database");
        let mut hands = Hands::new(form, width, height, density);
        hands.app.library = Some(neue_store::shelf::Shelf::new(db));
        hands.app.folder = Some(root);
        hands.app.builder.dirty = false;
        webs::start(&mut hands.app);
        Window { hands, dir }
    }

    /// The same with the made-up field opened, on `page`.
    pub fn over(form: Form, size: (i32, i32), density: f32, page: PageId) -> Self {
        let mut window = Self::bare(form, size, density);
        window.hands.app.with(|webs: &mut Webs, app| webs.open(app, &field()).expect("kept").expect("a web"));
        window.go(page);
        window
    }

    pub fn desk(page: PageId) -> Self {
        Self::over(Form::Desk, (1920, 1080), 1.0, page)
    }

    pub fn phone(page: PageId) -> Self {
        Self::over(Form::Phone { tall: true }, (1080, 2400), 2.625, page)
    }

    pub fn go(&mut self, page: PageId) {
        self.hands.app.go(page, None);
        self.settled();
        assert_eq!(self.hands.shell.page(), page);
    }

    /// Ticks until `is`, however long the machine takes to come to what is done on a thread of its own.
    pub fn until(&mut self, what: &str, is: impl Fn(&Self) -> bool) {
        let given_up = Instant::now() + Duration::from_mins(3);
        loop {
            self.settled();
            if is(self) {
                return;
            }
            assert!(Instant::now() < given_up, "never: {what}: {:?}", self.said());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// What was asked for done, and the window laid out again.
    pub fn settled(&mut self) {
        self.hands.dispatch(Input::Tick);
        self.hands.lay_out();
    }

    /// The middle of what is called `name`.
    pub fn at(&self, name: &str) -> (f32, f32) {
        let r = self.hands.page.press_at(name).unwrap_or_else(|| panic!("nothing called {name} to press"));
        (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
    }

    pub fn has(&self, name: &str) -> bool {
        self.hands.page.press_at(name).is_some()
    }

    /// Why what is called `name` cannot be pressed now; none for one that can.
    pub fn why_not(&self, name: &str) -> Option<String> {
        let found = self.hands.page.presses().into_iter().find(|(press, _)| press.name == name);
        let press = found.unwrap_or_else(|| panic!("nothing called {name} to press")).0;
        press.off.then(|| press.reason.clone().unwrap_or_default())
    }

    /// Everything to press whose name begins with `of`: the rest of its name, then what it does, is called, says of itself and
    /// why it is off.
    pub fn does(&self, of: &str) -> Vec<String> {
        let one = |p: &neue_kit::press::Press| {
            let name = p.name.strip_prefix(of)?;
            let said = [("", &p.caption), ("called ", &p.label), ("tip ", &p.tip), ("why ", &p.reason)];
            let said = said.iter().filter_map(|(is, words)| Some(format!(" | {is}{}", words.as_ref()?)));
            Some(format!("{name}{}", said.collect::<Vec<_>>().concat()))
        };
        self.hands.page.presses().into_iter().filter_map(|(p, _)| one(p)).collect()
    }

    pub fn point(&mut self, at: (f32, f32)) {
        self.hands.dispatch(Input::Moved(at.0, at.1));
    }

    pub fn click_at(&mut self, at: (f32, f32), button: Button) {
        self.point(at);
        self.hands.dispatch(Input::Pressed(at.0, at.1, button, false));
        self.hands.clock += 40;
        self.hands.dispatch(Input::Released(at.0, at.1, button));
        // Two clicks a moment apart are a double-click.
        self.hands.clock += 1_000;
    }

    pub fn click(&mut self, name: &str) {
        self.click_at(self.at(name), Button::Primary);
    }

    pub fn right_click(&mut self, name: &str) {
        self.click_at(self.at(name), Button::Secondary);
    }

    pub fn tap(&mut self, name: &str) {
        self.hands.tap(self.at(name));
        self.hands.clock += 1_000;
    }

    /// Words typed a letter at a time, each its key first ([`Hands::typed`]).
    pub fn typed(&mut self, words: &str) {
        self.hands.typed(words);
    }

    /// Whether the field that has the keys holds a key or a password.
    pub fn hides(&mut self) -> bool {
        self.hands.shell.hides(&mut self.hands.app)
    }

    pub fn key(&mut self, key: &str) {
        self.hands.dispatch(Input::Key(key, false, false, false));
    }

    pub fn alt(&mut self, key: &str) {
        self.hands.dispatch(Input::Key(key, false, false, true));
    }

    /// The field called `name` worked as every field is: all of it chosen and typed over, taken back and done again, a click
    /// in it that keeps what may be taken back, a word cut, and one brought in. What it said before is said again after.
    pub fn works_as_a_field(&mut self, name: &str) {
        self.works_with(name, "reed pond");
    }

    /// The same with `words` typed: what a field for a number or a day takes.
    pub fn works_with(&mut self, name: &str, words: &str) {
        self.hands.works_with(name, words);
    }

    /// Every word in sight.
    pub fn said(&self) -> Vec<String> {
        let shows = |r: &neue_kit::layout::Reading| r.exact[0] < r.exact[2] && r.exact[1] < r.exact[3];
        self.hands.page.readings().into_iter().filter(shows).map(|r| r.value).collect()
    }

    pub fn says(&self, words: &str) -> bool {
        self.said().iter().any(|said| said == words)
    }

    /// The box called `name` says that it holds the key `words` and no other does, and all of the box is what holds it.
    pub fn holds_a_key(&self, name: &str, words: &str) {
        let at = self.hands.page.whole(name).unwrap_or_else(|| panic!("no {name}"));
        assert_eq!(self.hands.page.keys_shown(), [(at, words)]);
    }

    /// Whether something in sight holds `words`.
    pub fn mentions(&self, words: &str) -> bool {
        self.said().iter().any(|said| said.contains(words))
    }

    /// The menu open: its rows' words, a hint after a bar, and an off row in brackets.
    pub fn menu(&self) -> Vec<String> {
        let row = |row: &neue_pages::shell::Row| {
            let entry = &row.entry;
            let words = match &entry.hint {
                Some(hint) => format!("{} | {hint}", entry.label),
                None => entry.label.clone(),
            };
            if entry.disabled { format!("[{words}]") } else { words }
        };
        self.hands.app.menu.as_ref().map(|menu| menu.rows.iter().map(row).collect()).unwrap_or_default()
    }

    /// The menu row in medium ink.
    pub fn chosen(&self) -> Vec<String> {
        let rows = self.hands.app.menu.iter().flat_map(|menu| &menu.rows);
        rows.filter(|row| row.entry.chosen).map(|row| row.entry.label.clone()).collect()
    }

    /// What a drag over all of `words` chooses, as `Ctrl C` copies it; none where they are none to choose.
    pub fn drags(&mut self, words: &str) -> Option<String> {
        let read = self.hands.page.readings().into_iter().rev().find(|r| r.value == words);
        let [left, top, right, foot] = read.unwrap_or_else(|| panic!("{words}: {:?}", self.said())).exact;
        let (from, to) = ((left + 1.0, top + 3.0), (right + 30.0, foot - 3.0));
        self.hands.clock += 1_000;
        self.point(from);
        self.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
        self.hands.dispatch(Input::Moved(to.0, to.1));
        self.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
        self.copies()
    }

    /// What `Ctrl C` copies.
    pub fn copies(&mut self) -> Option<String> {
        self.asked();
        self.hands.dispatch(Input::Key("c", true, false, false));
        self.asked().into_iter().find_map(|ask| if let Ask::Copy { text, .. } = ask { Some(text) } else { None })
    }

    pub fn asked(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.hands.app.asked)
    }

    /// The web on the Format page.
    pub fn web(&self) -> DeckWeb {
        self.hands.app.held::<Webs>().and_then(|webs| webs.selected().cloned()).expect("a web")
    }

    /// The ids of its decks in its order.
    pub fn ids(&self) -> Vec<String> {
        self.web().entries.into_iter().map(|e| e.deck_id).collect()
    }

    /// The names of its decks in its order.
    pub fn names(&self) -> Vec<String> {
        self.ids().iter().map(|id| self.deck(id).entry.name).collect()
    }

    pub fn kept(&self) -> Vec<StoredDeck> {
        decks::all(self.hands.app.library.as_deref().expect("a library")).expect("the decks")
    }

    /// A deck as the library keeps it.
    pub fn deck(&self, id: &str) -> StoredDeck {
        self.kept().into_iter().find(|d| d.entry.id == id).unwrap_or_else(|| panic!("no deck {id}"))
    }

    /// Prep's document made `doc`, as the app keeps it.
    pub fn prepare(&mut self, doc: PrepDoc) {
        self.hands.app.with(|prep: &mut Prep, app| prep.commit(app, doc, false));
    }

    /// Puts a deck of the scene's cards, by their places in its pool, in the library.
    pub fn keep(&mut self, id: &str, name: &str, main: &[usize], extended: Option<&str>) {
        let cards = self.hands.app.builder.cards.cards();
        let main: Vec<CardId> = main.iter().map(|i| cards[*i].id).collect();
        let deck = Deck { main, ..Deck::default() };
        let (id, name, notes) = (id.to_string(), name.to_string(), String::new());
        let entry = DeckEntry { id, name, deck, created_at: 1, updated_at: 1, notes };
        let extended = extended.map(|text| json::parse_strict(text).expect("a payload"));
        let extended = extended.and_then(|value| value.as_object().cloned());
        let library = self.hands.app.library.as_deref().expect("a library");
        decks::put(library, &StoredDeck { entry, extended }).expect("a deck kept");
        webs::reread(&mut self.hands.app);
        self.settled();
    }
}

/// What `paint` draws on white, a byte a channel.
pub fn painted((width, height): (i32, i32), paint: impl FnOnce(&skia_safe::Canvas)) -> Vec<u8> {
    let (colour, alpha) = (skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul);
    let info = skia_safe::ImageInfo::new((width, height), colour, alpha, None);
    let mut surface = skia_safe::surfaces::raster(&info, None, None).expect("a surface");
    surface.canvas().clear(skia_safe::Color::WHITE);
    paint(surface.canvas());
    surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec()
}

/// How dark `area` is, all of it together.
fn ink(pixels: &[u8], width: i32, area: [i32; 4]) -> i64 {
    let rows = (area[1]..area[3]).flat_map(|y| (area[0]..area[2]).map(move |x| (x, y)));
    rows.filter_map(|(x, y)| pixels.get(((y * width + x) * 4) as usize)).map(|r| 255 - i64::from(*r)).sum()
}

/// How every word in sight is set, in the page's order, each once: its size (`T`itle, `t`ext or `l`abel), `m` where it is
/// medium, `q` where it is quiet, then the words.
impl Window {
    /// Each of `words` is in sight and set so.
    pub fn is_set(&self, words: &[(&str, &str)]) {
        let set = self.set();
        for (how, words) in words {
            let said = format!("{how} {words}");
            assert!(set.contains(&said), "{said:?} is not in {set:#?}");
        }
    }

    /// How dark `area` of the window is drawn, all of it together.
    pub fn dark(&self, area: [i32; 4]) -> i64 {
        let (width, height) = self.hands.size;
        let mut page = self.hands.shell.lay_out(&self.hands.kit, &self.hands.app, width, height);
        ink(&painted((width, height), |canvas| page.paint(canvas)), width, area)
    }

    /// Every pixel of the window as it is drawn, a byte a channel.
    pub fn picture(&self) -> Vec<u8> {
        let (width, height) = self.hands.size;
        let mut page = self.hands.shell.lay_out(&self.hands.kit, &self.hands.app, width, height);
        painted((width, height), |canvas| page.paint(canvas))
    }

    /// The pixels of `area` as it is drawn.
    pub fn cut(&self, area: [i32; 4]) -> Vec<u8> {
        let width = self.hands.size.0;
        let all = self.picture();
        let row =
            |y: i32| all[((y * width + area[0]) * 4) as usize..((y * width + area[2]) * 4) as usize].iter().copied();
        (area[1]..area[3]).flat_map(row).collect()
    }

    /// The darkest point of `area`, from ink at 0 to paper at 255.
    pub fn darkest_of(&self, area: [i32; 4]) -> u8 {
        let (width, height) = self.hands.size;
        let mut page = self.hands.shell.lay_out(&self.hands.kit, &self.hands.app, width, height);
        let pixels = painted((width, height), |canvas| page.paint(canvas));
        let points = (area[1]..area[3]).flat_map(|y| (area[0]..area[2]).map(move |x| (x, y)));
        points.map(|(x, y)| pixels[((y * width + x) * 4) as usize]).min().unwrap_or(255)
    }

    pub fn set(&self) -> Vec<String> {
        let kit = &self.hands.kit;
        let (width, height) = self.hands.size;
        let mut page = self.hands.shell.lay_out(kit, &self.hands.app, width, height);
        let pixels = painted((width, height), |canvas| page.paint(canvas));
        let darkest = |r: [i32; 4]| {
            let rows = r[1].max(0)..r[3].min(height);
            let at = |x: i32, y: i32| pixels[((y * width + x) * 4) as usize];
            rows.flat_map(|y| (r[0].max(0)..r[2].min(width)).map(move |x| (x, y))).map(|(x, y)| at(x, y)).min()
        };
        let mut out: Vec<String> = Vec::new();
        for r in self.hands.page.readings().into_iter().filter(|r| r.property == Property::Text) {
            let b = r.exact.map(|v| v.round() as i32);
            if b[0] >= b[2] || b[1] >= b[3] || r.value.is_empty() {
                continue;
            }
            let line = (r.exact[3] - r.exact[1]) / kit.density;
            let label = (15.0..17.5).contains(&line) || kit.width_of(&r.value, Role::Label) == b[2] - b[0];
            let own = |role, colour| {
                let node = kit.nu_text(&r.value, role, colour, None, skia_safe::textlayout::TextAlign::Left);
                let mut placed = measure(&node, Constraints::up_to(b[2] - b[0], INFINITY));
                let size = (placed.bounds.width.max(1), placed.bounds.height.max(1));
                (painted(size, |canvas| placed.paint(canvas)), size)
            };
            // Whichever colour's own darkest point is the nearer to the darkest there: a thin mark is never as dark as its
            // ink, and how dark it comes out is each system's own.
            let quiet = darkest(b).filter(|dark| *dark > 60).is_some_and(|dark| {
                let from = |colour| {
                    let pixels = own(if label { Role::Label } else { Role::Text }, colour).0;
                    pixels.chunks(4).map(|p| p[0]).min().unwrap_or(255).abs_diff(dark)
                };
                from(kit.colors.quiet) < from(kit.colors.ink)
            });
            let size = if (27.0..30.0).contains(&line) {
                "T"
            } else if label {
                "l"
            } else {
                // Whichever weight's own ink is the nearer to what is drawn there.
                let drawn = ink(&pixels, width, b);
                let colour = if quiet { kit.colors.quiet } else { kit.colors.ink };
                let all = |role| {
                    let (pixels, size) = own(role, colour);
                    ink(&pixels, size.0, [0, 0, size.0, size.1])
                };
                let (regular, medium) = (all(Role::Text), all(Role::TextMedium));
                if (drawn - medium).abs() < (drawn - regular).abs() { "tm" } else { "t" }
            };
            let quiet = if quiet { "q" } else { "" };
            let said = format!("{size}{quiet} {}", r.value);
            if !out.contains(&said) {
                out.push(said);
            }
        }
        out
    }
}
