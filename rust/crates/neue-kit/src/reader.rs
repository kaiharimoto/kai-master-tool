//! The page as a screen reader is told it: a tree of what stands on it, each with its name, what it is and what state it is
//! in, read off the page as it is laid out ([`Placed::said`]) and off nothing else, so what is seen, what can be pressed and
//! what is heard never part. What of it is told by which system is the window's (`neue-host`).
//!
//! A control is one thing, its words in it; words on their own are read where they stand; what is open over the page alone is
//! read while it is; and what has faded away is not.

use crate::layout::{Drawn, Placed, Property, Seen, clipped};
use crate::press::Press;

/// What a thing on the page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum What {
    /// It is only words.
    #[default]
    Words,
    /// A page's subject, a dialog's title: a stop of its own to a reader that goes by headings.
    Heading,
    /// A picture, by the words that stand for it.
    Picture,
    /// Something to press.
    Button,
    /// Something to press that opens something: a menu, a question.
    Opens,
    /// A switch, on or off.
    Switch,
    /// One of a few words of which one is chosen.
    Choice,
    /// A line of a menu.
    MenuItem,
    /// A field to write in.
    Field,
    /// A card, or a line of a list, which stands somewhere in it.
    Item,
    /// Things one after another, which may be scrolled.
    List,
    /// What stands over the page and keeps the reader inside it: a dialog, a menu, the palette.
    Dialog,
    /// The same of a menu.
    Menu,
    /// Words that come by themselves and are said as they come.
    Note,
}

/// What a box is to a screen reader, where that is not plain from its words and its press
/// ([`crate::layout::Modifier::Is`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Is {
    /// What it is.
    pub what: What,
    /// Its name, where its own words are not it.
    pub name: Option<String>,
    /// Whether it is on, chosen or picked out; none for what is neither.
    pub on: Option<bool>,
    /// Which of how many it is, from 0.
    pub place: Option<(usize, usize)>,
    /// What the page's own hands know it by: it is pressed where it stands, as a pointer presses it.
    pub hands: Option<String>,
    /// What a right-click on it does, in words.
    pub also: Option<String>,
    /// How far it is scrolled and how far it may be, in pixels, and what its scrolling is called, for a list that keeps that
    /// itself.
    pub scrolled: Option<(String, i32, i32)>,
    /// What it is known by from one frame to the next, where its place among the others is not that.
    pub known: Option<String>,
    /// How deep a heading is, 1 for the title of the whole; none where the page has only one kind.
    pub level: Option<u8>,
    /// Whether it can be brought into view where it stands in its list, by what it is known as: words nobody presses.
    pub stands: bool,
    /// Whether what it holds is told only where it shows it, though it is a list: one of a thousand words, which a reader would walk
    /// from end to end before it said the first.
    pub in_view: bool,
}

impl Is {
    /// It is `what`.
    pub fn a(what: What) -> Self {
        Is { what, ..Is::default() }
    }

    /// What something to press is that has it in it: a title on a button is the button's words.
    fn pressed(&self) -> What {
        match self.what {
            What::Words | What::Heading | What::Picture | What::Note => What::Button,
            what => what,
        }
    }

    /// Whether it is what other things stand in.
    fn holds(&self) -> bool {
        matches!(self.what, What::List | What::Dialog | What::Menu | What::Note)
    }

    /// The same, on or off.
    #[must_use]
    pub fn on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    /// The same, called `name`.
    #[must_use]
    pub fn called(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The same, known as `name` wherever it comes to stand.
    #[must_use]
    pub fn known(mut self, name: &str) -> Self {
        self.known = Some(name.to_string());
        self
    }

    /// The same, words to read known as `name`, which a reader may have brought into view.
    #[must_use]
    pub fn stands(self, name: &str) -> Self {
        Is { stands: true, ..self.known(name) }
    }

    /// The same list, told of only what it shows.
    #[must_use]
    pub fn in_view(self) -> Self {
        Is { in_view: true, ..self }
    }

    /// The same, a heading `level` deep.
    #[must_use]
    pub fn level(self, level: u8) -> Self {
        Is { level: Some(level), ..self }
    }

    /// The same, `at` from 0 of so many.
    #[must_use]
    pub fn place(mut self, at: usize, of: usize) -> Self {
        self.place = Some((at, of));
        self
    }

    /// The same, pressed where it stands by the page's hands, which know it as `name`; a right-click on it does what `also`
    /// says.
    #[must_use]
    pub fn hands(mut self, name: impl Into<String>, also: &str) -> Self {
        (self.hands, self.also) = (Some(name.into()), Some(also.to_string()));
        self
    }
}

/// What a reader may ask of a thing: nothing, a press the window answers by its name, one the page's hands answer where it
/// stands, or a list to be moved along.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum Does {
    /// Nothing.
    #[default]
    Nothing,
    /// The press called this.
    Press(String),
    /// A press on the thing the page's hands know by this name.
    Hands(String),
    /// The list called this scrolled.
    Scrolls(String),
    /// The words known as this brought into view.
    Stands(String),
}

/// One thing on the page as it is told.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Said {
    /// Its number, the same from one frame to the next while it is the same thing. Never 0.
    pub id: u64,
    /// What it is.
    pub what: What,
    /// Its name.
    pub name: String,
    /// What a press on it does, or why it cannot be pressed, beside its name.
    pub more: Option<String>,
    /// What is written in it.
    pub value: Option<String>,
    /// Whether it is on, chosen or picked out.
    pub on: Option<bool>,
    /// How deep a heading is.
    pub level: Option<u8>,
    /// Whether it cannot be pressed now.
    pub off: bool,
    /// What a right-click on it does, in words, where it does anything.
    pub also: Option<String>,
    /// Which of how many it is, from 0.
    pub place: Option<(usize, usize)>,
    /// How far it is scrolled, and how far it may be.
    pub scrolled: Option<(i32, i32)>,
    /// What can be asked of it.
    pub does: Does,
    /// Where it is drawn: left, top, right and bottom. Of a thing in a list, also where the list does not show it.
    pub at: [f32; 4],
    /// What stands in it.
    pub inside: Vec<Said>,
}

impl Said {
    /// What a dialog says as it opens: the words on it in their order, without its title, which is its name already, and without what
    /// a list with a name of its own holds, which is come to by that.
    pub fn words(&self) -> String {
        fn within<'a>(said: &'a Said, title: &str, out: &mut Vec<&'a str>) {
            for inner in &said.inside {
                match inner.what {
                    What::Words | What::Heading if inner.name != title && !inner.name.is_empty() => {
                        out.push(&inner.name);
                    }
                    What::List if !inner.name.is_empty() => {}
                    _ => within(inner, title, out),
                }
            }
        }
        let mut out = Vec::new();
        within(self, &self.name, &mut out);
        let ends = |words: &str| words.ends_with(['.', '?', '!', ':', ';', ',']);
        let stopped = out.iter().map(|words| if ends(words) { (*words).to_string() } else { format!("{words}.") });
        stopped.collect::<Vec<_>>().join(" ")
    }

    /// It and everything in it, in the order it is read.
    pub fn all(&self) -> Vec<&Said> {
        let mut out = vec![self];
        for inner in &self.inside {
            out.extend(inner.all());
        }
        out
    }

    /// The number of what the keys are on in it, by the name of its press or what the page's own hands know it by; else the newest thing
    /// open over the page, which is where the reader is until the keys stand somewhere in it.
    pub fn focused(&self, name: Option<&str>) -> Option<u64> {
        let all = self.all();
        let on = name.and_then(|name| {
            all.iter().find(|said| matches!(&said.does, Does::Press(own) | Does::Hands(own) if own == name))
        });
        let open = || all.iter().rfind(|said| matches!(said.what, What::Dialog | What::Menu));
        on.or_else(open).map(|said| said.id)
    }

    /// The thing numbered `id`, in it.
    pub fn find(&self, id: u64) -> Option<&Said> {
        if self.id == id { Some(self) } else { self.inside.iter().find_map(|inner| inner.find(id)) }
    }
}

/// The number of the page itself.
pub const PAGE: u64 = 1;

/// FNV-1a over `words`, on from `from`: a number that is the same for the same thing in every run.
fn number(from: u64, words: &str) -> u64 {
    words.bytes().fold(from ^ 0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Every number in `said` its own: a second thing with the same takes the next.
fn numbered(said: &mut Said, taken: &mut std::collections::HashSet<u64>) {
    while said.id <= PAGE || !taken.insert(said.id) {
        said.id = said.id.wrapping_add(2);
    }
    for inner in &mut said.inside {
        numbered(inner, taken);
    }
}

/// A control's words with no sign that is only seen: an arrow or an ellipsis at an end says where it goes, and a star before a
/// name whose it is. What is nothing but signs is as it was.
fn plain(words: &str) -> String {
    let sign = |c: char| matches!(c, '\u{2190}'..='\u{2193}' | '\u{2026}' | ' ');
    let bare = words.trim_matches(sign);
    match bare.strip_prefix("\u{2605} ") {
        Some(name) => format!("{name}, one of mine"),
        None if bare.is_empty() => words.to_string(),
        None => bare.to_string(),
    }
}

/// What a control says, gathered from everything in it but the controls that stand in it themselves.
#[derive(Default)]
struct Told<'a> {
    is: Option<&'a Is>,
    words: Vec<&'a str>,
    value: Option<&'a str>,
    /// The first words that stand for what is drawn in it.
    called: Option<&'a str>,
    /// Whether another thing to press stands in it, or something that keeps the reader.
    holds: bool,
    keeps: bool,
    /// What the names begin with that the page's own hands know a control by, where it has no presses.
    taps: Option<&'a str>,
}

impl<'a> Told<'a> {
    /// What the boxes in `placed` say, by the names `taps` begins.
    fn of(placed: &'a Placed, taps: Option<&'a str>) -> Self {
        let mut told = Told { taps, ..Told::default() };
        placed.children.iter().for_each(|child| child.tell(&mut told));
        told
    }
}

/// How a box is come to: the clips and the layers round it, the name last given, what it stands in, and whether that is a list,
/// whose things are told also where it does not show them.
#[derive(Clone, Copy)]
struct Way<'a> {
    clip: Option<[f32; 4]>,
    drawn: Drawn,
    name: Option<&'a str>,
    parent: u64,
    listed: bool,
    /// Whether a list in it is told only where it shows its things ([`Is::in_view`]).
    in_view: bool,
    taps: Option<&'a str>,
    /// What the control it stands in was told to be: said once, by the control.
    told: Option<&'a Is>,
}

impl Default for Way<'_> {
    fn default() -> Self {
        Way {
            clip: None,
            drawn: Drawn::AS_LAID,
            name: None,
            parent: PAGE,
            listed: false,
            in_view: false,
            taps: None,
            told: None,
        }
    }
}

impl Placed {
    /// The page as a screen reader is told it: its things in the order they are laid out, in the newest thing open over it
    /// alone while one is, and the notes after that.
    pub fn said(&self) -> Said {
        self.told_by(None)
    }

    /// The same of a page with no presses of its own, whose hands know a control by a name that begins with `taps` (the Duel
    /// Companion's): each is one the page's hands answer.
    pub fn said_of(&self, taps: &str) -> Said {
        self.told_by(Some(taps))
    }

    fn told_by(&self, taps: Option<&str>) -> Said {
        let whole = self.bounds;
        let at = [0.0, 0.0, whole.width as f32, whole.height as f32];
        let mut inside = Vec::new();
        self.say(&Way { taps, ..Way::default() }, &mut inside);
        // What is modal, and the notes that came since.
        let newest = inside.iter().rposition(|said| matches!(said.what, What::Dialog | What::Menu));
        if let Some(from) = newest {
            inside.drain(..from);
            let mut first = true;
            inside.retain(|said| std::mem::take(&mut first) || said.what == What::Note);
        }
        let mut page = Said { id: PAGE, at, inside, ..Said::default() };
        let mut taken = std::collections::HashSet::new();
        for inner in &mut page.inside {
            numbered(inner, &mut taken);
        }
        page
    }

    /// What this box and what is in it say, put at the end of `out`.
    fn say<'a>(&'a self, way: &Way<'a>, out: &mut Vec<Said>) {
        if !matches!(self.seen(), Seen::Drawn(_)) {
            return;
        }
        let drawn = self.layered(way.drawn);
        let own = drawn.rect(self.bounds);
        let shown = clipped(own, way.clip);
        let mut way = Way { drawn, name: self.name.as_deref().or(way.name), ..*way };
        let away = (shown[2] <= shown[0] || shown[3] <= shown[1]) && !way.listed;
        let at = if way.listed { own } else { shown };
        if let Some(name) = self.tapped(way.taps).filter(|_| !away) {
            let mut told = Told::of(self, way.taps);
            (told.is, told.value) = (self.is.as_deref().or(told.is), self.editable());
            let own = self.reads.iter().find(|(property, _)| *property != Property::EditableText);
            let label = own.map(|(_, words)| words.as_str()).or(told.called).map(str::to_string);
            let press = Press { text: told.value.is_some(), label, ..Press::new(name) };
            // The veil under a dialog, and a ground that only holds what is pressed, are nothing themselves.
            if !told.keeps && (!told.holds || !told.words.is_empty()) {
                out.push(Said { does: Does::Hands(name.to_string()), ..self.control(&press, &told, &way, at) });
                return;
            }
        }
        if let Some(control) = self.marked(&way).filter(|_| !away) {
            out.push(control);
            return;
        }
        if let Some(said) = self.is_still(&way).filter(|_| !away).map(|is| self.thing(is, &way, at, out.len())) {
            // Words nobody is to hear are no heading either.
            if !(said.name.is_empty() && said.inside.is_empty() && said.does == Does::Nothing) {
                out.push(said);
            }
            return;
        }
        if let Some(press) = self
            .press
            .as_ref()
            .filter(|press| !press.holds() && !press.hands && (press.menu || !press.dragged) && !away)
        {
            let told = Told::of(self, way.taps);
            // The veil under a dialog, and what only holds other things to press, are nothing themselves.
            let only_holds = told.holds && told.words.is_empty() && press.label.is_none() && press.called.is_none();
            if !told.keeps && !only_holds {
                out.push(self.control(press, &told, &way, at));
                return;
            }
        }
        if let Some(control) = self.described(&way).filter(|_| !away) {
            out.push(control);
            return;
        }
        // A field nothing here writes in is its words.
        for (property, value) in self.reads.iter().filter(|(_, value)| !away && !value.is_empty()) {
            let what = if *property == Property::EditableText { What::Words } else { What::Picture };
            let id = number(way.parent, &format!("{what:?} {}", out.len()));
            out.push(Said { id, what, name: value.clone(), at, ..Said::default() });
        }
        if self.silent {
            return;
        }
        // Words that are one name to press, a card's in a table, are said by what is pressed, and once.
        let pressed = |text: &str| {
            self.children.iter().filter_map(|child| child.press.as_ref()).any(|press| {
                !press.holds() && press.called.as_deref().or(press.label.as_deref()) == Some(text.trim_matches(' '))
            })
        };
        let words = self.text.as_ref().filter(|text| !away && !text.trim_matches(' ').is_empty());
        if let Some(text) = words.filter(|text| !pressed(text)) {
            let id = number(way.parent, &format!("words {}", out.len()));
            out.push(Said { id, name: text.clone(), at, ..Said::default() });
        }
        if let (Some((by, most)), Some(name)) = (self.scrolled.filter(|(_, most)| *most > 0 && !away), way.name) {
            let id = number(0, &format!("list {name}"));
            let mut inside = Vec::new();
            let clip = way.in_view.then_some(shown);
            let within = Way { clip, parent: id, listed: !way.in_view, ..way };
            self.children.iter().for_each(|child| child.say(&within, &mut inside));
            let does = Does::Scrolls(name.to_string());
            let scrolled = Some((by, most));
            out.push(Said { id, what: What::List, scrolled, does, at, inside, ..Said::default() });
            return;
        }
        if self.clip && !way.listed {
            way.clip = Some(clipped(self.reach(own, drawn.size()), way.clip));
        }
        // A name in words that goes on to another line, or has its picture before it, is one thing to press.
        let mut links: Vec<&str> = Vec::new();
        for child in self.in_order() {
            if self.text.is_some()
                && let Some((press, _)) = child.presses().first()
            {
                if links.contains(&press.name.as_str()) {
                    continue;
                }
                links.push(press.name.as_str());
            }
            child.say(&way, out);
        }
    }

    /// Where the words known as `name` stand in a list, for them to be brought into view: the list's name, where the list is
    /// drawn, and where they are, also past its ends.
    pub fn told_at(&self, name: &str) -> Option<(String, [f32; 4], [f32; 4])> {
        fn go<'a>(
            placed: &'a Placed,
            name: &str,
            drawn: Drawn,
            list: Option<(&'a str, [f32; 4])>,
            own: Option<&'a str>,
        ) -> Option<(String, [f32; 4], [f32; 4])> {
            let drawn = placed.layered(drawn);
            let own = placed.name.as_deref().or(own);
            let at = drawn.rect(placed.bounds);
            if placed.is.as_ref().is_some_and(|is| is.stands && is.known.as_deref() == Some(name)) {
                return list.map(|(list, r)| (list.to_string(), r, at));
            }
            let list = if placed.scrolled.is_some() { own.map(|own| (own, at)) } else { list };
            placed.children.iter().find_map(|child| go(child, name, drawn, list, own))
        }
        go(self, name, Drawn::AS_LAID, None, None)
    }

    /// What it says it is, but for what the control round it has said already.
    fn is_still<'a>(&'a self, way: &Way<'a>) -> Option<&'a Is> {
        self.is.as_deref().filter(|is| !way.told.is_some_and(|told| std::ptr::eq(told, *is)))
    }

    /// What stands in it, in the order it is read.
    fn in_order(&self) -> Vec<&Placed> {
        let mut children: Vec<&Placed> = self.children.iter().collect();
        children.sort_by_key(|child| child.read.unwrap_or(i32::MAX));
        children
    }

    /// The one control in this box, when words for it stand on the box: what it chooses, before what is chosen (`format, TCG`).
    fn described(&self, way: &Way<'_>) -> Option<Said> {
        let what = self.reads.iter().find(|(property, _)| *property != Property::EditableText)?;
        let mut inside = Vec::new();
        self.children.iter().for_each(|child| child.say(way, &mut inside));
        let mut control = inside.pop().filter(|said| inside.is_empty() && matches!(said.does, Does::Press(_)))?;
        // A switch says for itself whether it is on.
        if control.on.is_none() && control.name != what.1 {
            control.name = format!("{}, {}", what.1, control.name);
        }
        Some(control)
    }

    /// The one control in this box, when what it is was said round it and not in it.
    fn marked<'a>(&'a self, way: &Way<'a>) -> Option<Said> {
        let is = self.is_still(way).filter(|is| is.hands.is_none() && is.pressed() == is.what && !is.holds())?;
        let mut inside = Vec::new();
        self.children.iter().for_each(|child| child.say(way, &mut inside));
        let control = inside.pop().filter(|said| inside.is_empty() && matches!(said.does, Does::Press(_)))?;
        let name = is.name.clone().unwrap_or(control.name);
        Some(Said { what: is.what, name, on: is.on.or(control.on), place: is.place.or(control.place), ..control })
    }

    /// The name the page's hands know this box by, when it is one of their controls.
    fn tapped(&self, taps: Option<&str>) -> Option<&str> {
        let keeps = self.is.as_ref().is_some_and(|is| matches!(is.what, What::Dialog | What::Menu));
        self.name.as_deref().filter(|name| !keeps && taps.is_some_and(|taps| name.starts_with(taps)))
    }

    /// What is written in it, when it is a field.
    fn editable(&self) -> Option<&str> {
        let own = self.reads.iter().find(|(property, _)| *property == Property::EditableText);
        own.map(|(_, value)| value.as_str()).or_else(|| self.children.iter().find_map(Placed::editable))
    }

    /// A box that says what it is: words that are a heading or a note, a card, or what other things stand in.
    fn thing<'a>(&'a self, is: &'a Is, way: &Way<'a>, at: [f32; 4], index: usize) -> Said {
        let told = Told::of(self, way.taps);
        let holds = is.holds();
        let key = is.known.as_ref().or(is.hands.as_ref()).or(is.scrolled.as_ref().map(|(name, ..)| name));
        let id = key.map_or_else(|| number(way.parent, &format!("{:?} {index}", is.what)), |key| number(0, key));
        let mut inside = Vec::new();
        if holds {
            let in_view = way.in_view || is.in_view;
            let list = is.what == What::List && !in_view;
            let clip = if list { None } else { way.clip };
            let within = Way { clip, parent: id, listed: way.listed || list, in_view, ..*way };
            self.children.iter().for_each(|child| child.say(&within, &mut inside));
            // One picked out is painted last, over its neighbours, and is still where it was among them.
            inside.sort_by_key(|said| said.place.map_or(usize::MAX, |(at, _)| at));
        }
        // What it is called stands on it as words for a picture too: that is once.
        inside.retain(|said| said.what != What::Picture || is.name.as_ref() != Some(&said.name));
        // A note is said as it comes, by its name: its words are that, and only what is pressed in it is in it.
        let note = is.what == What::Note;
        if note {
            inside.retain(|said| said.does != Does::Nothing);
        }
        let words = || if holds && !note { String::new() } else { told.words.join(" ") };
        let name = is.name.clone().unwrap_or_else(words);
        let does = match (&is.hands, &is.scrolled) {
            (Some(name), _) => Does::Hands(name.clone()),
            (None, Some((name, ..))) => Does::Scrolls(name.clone()),
            (None, None) => is.known.clone().filter(|_| is.stands).map_or(Does::Nothing, Does::Stands),
        };
        Said {
            id,
            what: is.what,
            name,
            on: is.on,
            level: is.level,
            also: is.also.clone(),
            value: told.value.map(str::to_string),
            place: is.place,
            scrolled: is.scrolled.as_ref().map(|(_, by, most)| (*by, *most)),
            does,
            at,
            inside,
            ..Said::default()
        }
    }

    /// Something to press, its words in it.
    fn control<'a>(&'a self, press: &'a Press, told: &Told<'a>, way: &Way<'a>, at: [f32; 4]) -> Said {
        let id = number(0, &format!("press {}", press.name));
        let mut inside = Vec::new();
        if told.holds {
            // Only what the control itself was told to be is said already: a heading on a button is a heading still.
            let said = told.is.filter(|is| is.pressed() == is.what);
            let within = Way { parent: id, told: said, ..*way };
            self.children.iter().for_each(|child| child.say(&within, &mut inside));
            inside.retain(|said| said.all().iter().any(|said| said.does != Does::Nothing));
        }
        let words = Some(plain(&told.words.join(" "))).filter(|words| !words.is_empty());
        let is = told.is;
        // A row that is one switch is called by its first words, and the rest say what it does or how it stands: all of it is its
        // name, as Compose has it. What would stand beside a name no Android reader is told.
        let row = is.filter(|is| is.what == What::Switch).and_then(|is| is.name.as_deref()).map(|called| {
            let rest = told.words.iter().copied().filter(|words| *words != called);
            std::iter::once(called).chain(rest).collect::<Vec<_>>().join(", ")
        });
        let named = press
            .called
            .clone()
            .or_else(|| press.label.clone())
            .or(row)
            .or_else(|| is.and_then(|is| is.name.clone()))
            .or(words);
        let said = press.reason.clone().or_else(|| press.caption.clone()).or_else(|| press.tip.clone());
        let name = named.or_else(|| said.clone()).unwrap_or_default();
        Said {
            id,
            what: if press.text { What::Field } else { is.map_or(What::Button, Is::pressed) },
            more: said.filter(|said| *said != name),
            name,
            value: told.value.map(str::to_string),
            on: is.and_then(|is| is.on),
            off: press.off,
            also: press.menu.then(|| "Open its menu".to_string()),
            place: is.and_then(|is| is.place),
            does: Does::Press(press.name.clone()),
            at,
            inside,
            ..Said::default()
        }
    }

    /// What is in a control, but for the controls in it.
    fn tell<'a>(&'a self, told: &mut Told<'a>) {
        if !matches!(self.seen(), Seen::Drawn(_)) {
            return;
        }
        if self.press.as_ref().is_some_and(|press| !press.holds()) || self.tapped(told.taps).is_some() {
            told.holds = true;
            return;
        }
        // What only holds a press off stands before a veil, whose words these are not. One that says something under a pointer is a
        // word of the button it is on.
        told.keeps |=
            self.press.as_ref().is_some_and(|press| press.holds() && press.caption.is_none() && press.tip.is_none());
        if let Some(is) = &self.is {
            told.keeps |= matches!(is.what, What::Dialog | What::Menu);
            told.holds |= is.hands.is_some();
            told.is = told.is.or(Some(is));
            if is.what == What::List {
                // What it holds to press is told in it, and its words beside that.
                let mut within = Told { taps: told.taps, ..Told::default() };
                self.children.iter().for_each(|child| child.tell(&mut within));
                if within.holds {
                    (told.holds, told.keeps) = (true, told.keeps || within.keeps);
                    return;
                }
            }
        }
        for (property, value) in &self.reads {
            if *property == Property::EditableText {
                told.value = Some(value);
            } else {
                told.called = told.called.or(Some(value));
                told.words.push(value);
            }
        }
        if self.silent {
            return;
        }
        told.words.extend(self.text.as_deref().filter(|text| !text.is_empty()));
        self.children.iter().for_each(|child| child.tell(told));
    }
}
