//! Fine Tuning's ways in, and Learn About You's (`TuneLauncher.kt`): how Ai is to learn the open deck, or the person, how long
//! it may take, and a start. Only the person's press on Start starts one: a course is studied by [`crate::study`], and the person
//! is interviewed, and the deck learned, in the panel.

use neue_core::ai::chat::{
    MODE_COURSE, MODE_PRINCIPLES, MODE_PROFILE, MODE_REFACTOR, MODE_SEMINAR, MODE_STUDY, MODE_TUNE, MODE_WRITE,
};
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::memory::{memory_budget, profile_coverage};
use neue_core::ai::seminar::seminar_codec;
use neue_core::ai::tune_intensity::TuneIntensity;
use neue_core::kotlin;
use neue_core::prep::prep_plan;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_store::decks;
use skia_safe::textlayout::TextAlign;

use super::context::{form, labelled};
use super::course::{Studies, notes, replays};
use super::lessons;
use super::{hands, review};
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote};
use crate::seminars::clock;
use crate::shell::{After, App, Dialog, Drawn, Field, Menu, Row};
use crate::{reader, study};

const CANCEL: &str = "ai:tune:cancel";
const START: &str = "ai:tune:start";
const REPLAYS: &str = "ai:tune:replays";
const NOTES: &str = "ai:tune:notes";
const ADDRESS: &str = "ai:tune:address";
const AGAINST: &str = "ai:tune:against";
const SEMINAR: &str = "ai:tune:seminar";
/// What a way begins with, then its mode.
const WAY: &str = "ai:tune:way:";
/// What an intensity begins with, then its place.
const INTENSITY: &str = "ai:tune:intensity:";
/// What pointing a course at the open deck begins with, then the course's id.
const POINT: &str = "ai:tune:point:";
const PROFILE: &str = "ai:profile:open";
/// Where the seminars are kept, a folder a deck.
const SEMINARS: &str = "ai/seminars";

/// The launcher.
pub(super) struct Tune {
    mode: &'static str,
    intensity: TuneIntensity,
    /// Whether the deck has a guide to refactor.
    guided: bool,
    /// The seminars kept for the deck, the newest first: each one's id and what it is called.
    seminars: Vec<(String, String)>,
    /// The library's other decks, by their names.
    others: Vec<(String, String)>,
    /// The course's address.
    address: String,
    /// Every deck of the library, by its id: a course for none of them has lost its own.
    decks: Vec<String>,
    /// What became of the last course pointed at another deck.
    pointed: Option<String>,
    writing: Option<Writing>,
}

/// What was chosen from the launcher's menus.
#[derive(Default)]
struct Picked {
    seminar: Option<String>,
    against: Option<String>,
}

impl crate::shell::Held for Picked {
    fn make(_: &App) -> Self {
        Picked::default()
    }
}

/// The launcher opened (`askTune`), on `mode` when one is asked for.
pub fn ask(app: &mut App, mode: Option<&'static str>) {
    let tune = Tune::new(app, mode.unwrap_or(MODE_TUNE));
    app.with(|picked: &mut Picked, _| *picked = Picked::default());
    app.open_dialog(tune);
}

/// Learn About You's opened.
pub fn ask_about(app: &mut App) {
    let intensity = TuneIntensity::of(Some(&app.settings().ai.tune_intensity));
    app.open_dialog(Profile { intensity });
}

/// The seminars kept for `deck`, as they are chosen among.
fn seminars(app: &App, deck: &str) -> Vec<(String, String)> {
    let Some(root) = &app.folder else { return Vec::new() };
    let read = |path: String| seminar_codec::read(Some(&String::from_utf8(root.read(&path).ok()?).ok()?));
    let files = root.files(&format!("{SEMINARS}/{deck}")).unwrap_or_default();
    let own = files.into_iter().filter(|path| {
        let name = path.rsplit('/').next().unwrap_or(path);
        !name.starts_with('.') && name.strip_suffix(".json").is_some()
    });
    let mut all: Vec<_> = own.filter_map(read).filter(|seminar| seminar.deck == deck).collect();
    all.sort_by_key(|seminar| std::cmp::Reverse(seminar.started_at));
    let called = |at: i64, long: i64| {
        let day = if at <= 0 { String::new() } else { prep_plan::iso_of((at + (app.zone)(at)).div_euclid(86_400_000)) };
        format!("{day} \u{b7} {}", clock(long))
    };
    all.iter().map(|seminar| (seminar.id.clone(), called(seminar.started_at, seminar.duration_ms))).collect()
}

/// A big choice (`Option`): in medium ink when it is the one, and what it does under it.
fn option(kit: &Kit, name: String, (title, line): (&str, &str), selected: bool) -> Node {
    Node::column(0, Bias::START, vec![kit.words(title, selected, !selected), kit.words(line, false, true)])
        .outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::new(name))])
}

/// The intensities in a row, the first flush with what is over it.
fn intensities(kit: &Kit, now: TuneIntensity) -> Node {
    let words = TuneIntensity::ENTRIES.iter().enumerate().map(|(i, of)| {
        let chosen = *of == now;
        kit.chosen_word(of.label(), chosen, chosen).pressing(Press::new(format!("{INTENSITY}{i}")))
    });
    kit.across(0, words.collect()).outside(vec![kit.flush_start()])
}

fn chosen_intensity(name: &str) -> Option<TuneIntensity> {
    TuneIntensity::ENTRIES.get(name.strip_prefix(INTENSITY)?.parse::<usize>().ok()?).copied()
}

/// Cancel, and the start, which waits while there is `why` it cannot be.
fn footer(kit: &Kit, start: &str, why: Option<&str>) -> Vec<Node> {
    let style = ActionStyle { primary: true, disabled: why.is_some(), ..ActionStyle::default() };
    vec![
        kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
        kit.action(start, style).pressing(Press::new(START).unless(why.is_some(), why)),
    ]
}

impl Tune {
    fn new(app: &App, mode: &'static str) -> Self {
        let deck = app.builder.deck_id.clone();
        let guide = deck.as_ref().and_then(|id| {
            let path = format!("ai/{}", ai_memory::path(MemoryKind::Guide, Some(id)));
            String::from_utf8(app.folder.as_ref()?.read(&path).ok()?).ok()
        });
        let kept = app.library.as_deref().and_then(|library| decks::all(library).ok()).unwrap_or_default();
        let decks = kept.iter().map(|of| of.entry.id.clone()).collect();
        let mut others: Vec<(String, String)> = kept
            .into_iter()
            .filter(|of| Some(&of.entry.id) != deck.as_ref())
            .map(|of| {
                let name = if kotlin::is_blank(&of.entry.name) { "Untitled".to_string() } else { of.entry.name };
                (of.entry.id, name)
            })
            .collect();
        others.sort_by_key(|(_, name)| kotlin::lowercase(name));
        Tune {
            mode,
            intensity: TuneIntensity::of(Some(&app.settings().ai.tune_intensity)),
            guided: ai_memory::has_entries(guide.as_deref()),
            seminars: deck.as_deref().map(|deck| seminars(app, deck)).unwrap_or_default(),
            others,
            address: String::new(),
            decks,
            pointed: None,
            writing: None,
        }
    }

    fn course(&self) -> bool {
        self.mode == MODE_COURSE
    }

    /// Whether a matchup may be learned with the deck.
    fn matchup(&self) -> bool {
        [MODE_TUNE, MODE_STUDY, MODE_PRINCIPLES].contains(&self.mode)
    }

    /// Why it cannot start; none when it can.
    fn why_not(&self, app: &App) -> Option<String> {
        let ai = &app.settings().ai;
        if app.builder.deck_id.is_none() {
            Some("Save the deck first".into())
        } else if ai.connection().is_none() {
            Some(format!("Set up {} first", app.assistant()))
        } else if self.course() {
            kotlin::is_blank(&self.address).then(|| "Paste the course's address".into())
        } else {
            let empty = self.mode == MODE_REFACTOR && !self.guided;
            empty.then(|| "There are no notes yet: teach it the deck, or let it study it, first".into())
        }
    }

    /// The ways there are, each by its mode.
    fn ways(&self, name: &str) -> Vec<(&'static str, &'static str, String)> {
        let mut out = vec![
            (
                MODE_TUNE,
                "I'll teach you",
                format!(
                    "{name} asks about the deck one question at a time \u{2014} the plan, the lines, what each card is for, \
                     what you fear \u{2014} and writes down what you say. You know things no list online does."
                ),
            ),
            (
                MODE_STUDY,
                "Study it yourself",
                format!(
                    "{name} reads every card, the archetype's page and how recent tournament lists build it, works out the \
                     lines and thinks out loud as it goes, so you learn with it. Then it asks what it could not settle."
                ),
            ),
            (
                MODE_PRINCIPLES,
                "Learn it from first principles",
                format!(
                    "{name} reads only the cards and the rules \u{2014} no guides, no lists, nothing online \u{2014} and works \
                     out what the deck is trying to do and how its cards pair, interact and connect, thinking out loud as it goes."
                ),
            ),
            (
                MODE_WRITE,
                "Write the guide",
                format!(
                    "{name} writes a book about the deck for you to read \u{2014} the lessons, every line with the board after \
                     each play, where it breaks, each matchup, hands to solve \u{2014} a chapter at a time, from its notes and \
                     the cards. Read it in the app or as a PDF."
                ),
            ),
        ];
        if self.guided {
            let line = format!(
                "{name} rereads the whole guide against the cards and the list as it stands, drops what does not help \u{2014} \
                 wrong, stale, generic, repeated, vague \u{2014} sharpens the rest and puts it in order. You see every change \
                 before it is kept."
            );
            out.push((MODE_REFACTOR, "Refactor the guide", line));
        }
        if !self.seminars.is_empty() {
            let line = format!(
                "{name} reads a seminar you recorded \u{2014} what you said about your card choices and the hands you played \
                 \u{2014} part by part, and writes it into the guide and the playbook, each entry citing its moment. You see \
                 every change before it is kept."
            );
            out.push((MODE_SEMINAR, "Learn from a seminar", line));
        }
        let line = format!(
            "Paste the address of a guide you own \u{2014} a Metafy course, say. It opens in your browser for you to log in once; \
             then {name} reads it chapter by chapter at a person's pace, takes notes, and writes what it learned into the guide, \
             citing it. You review every change when you come back."
        );
        out.push((MODE_COURSE, "Study a course someone wrote", line));
        out
    }

    /// The courses whose deck was deleted, each pointed at the open one by the person's own press.
    fn orphans(&self, kit: &Kit, app: &App) -> Option<Node> {
        let orphans = app.held::<Studies>()?.orphans(&self.decks);
        if orphans.is_empty() {
            return None;
        }
        let deck = &app.builder.name;
        let why = app.builder.deck_id.is_none().then_some("Save this deck to your library first");
        let mut parts = Vec::new();
        for course in orphans {
            let was = if kotlin::is_blank(&course.deck_name) { "a deck" } else { &course.deck_name };
            let said = format!("{} \u{b7} was for \u{201c}{was}\u{201d}", course.label());
            let style = ActionStyle { disabled: why.is_some(), ..ActionStyle::default() };
            let point = kit.action(&format!("Point at \u{201c}{deck}\u{201d}"), style);
            let press = Press::new(format!("{POINT}{}", course.id)).unless(why.is_some(), why);
            let said = kit.nu_text(&said, Role::Text, kit.colors.ink, Some(2), TextAlign::Left);
            parts.push(Node::row(kit.px(8.0), Bias::CENTER, vec![said.weighted(1.0, true), point.pressing(press)]));
        }
        let about = if why.is_some() {
            "Save this deck to your library first."
        } else {
            "Its notes, pages, replays and exams go with it. What it wrote into the deleted deck's guide went with that deck; \
             study it again to write it into this one."
        };
        parts.push(kit.words(about, false, true));
        parts.extend(self.pointed.as_deref().map(|said| kit.words(said, false, false)));
        Some(labelled(kit, "Courses of a deleted deck", parts))
    }

    /// The course at the address begun: its browser opens for the person to log in, and the panel says what is next. Whether it
    /// was; why not is said under the address.
    fn studies(&self, app: &mut App) -> bool {
        let made = app.with(|study: &mut study::Studies, app| study.prepare(app, &self.address).is_some());
        Studies::hear(app);
        if made {
            if let Some(deck) = app.builder.deck_id.clone() {
                reader::page::leave(app, &deck);
            }
            hands::set_open(app, true);
        }
        made
    }

    /// A course whose deck is gone pointed at the open one.
    fn point(&mut self, app: &mut App, id: &str) {
        let (deck, name) = (app.builder.deck_id.clone().unwrap_or_default(), app.builder.named());
        let Some(root) = app.folder.clone() else { return };
        let course = app.held::<Studies>().and_then(|s| s.courses().iter().find(|c| c.id == id));
        let label = course.map(|course| course.label().to_string()).unwrap_or_default();
        let why = app.with(|study: &mut study::Studies, _| study.repoint(id, (&deck, &name), &self.decks));
        app.with(|studies: &mut Studies, _| studies.read(&root));
        let belongs = || format!("\u{201c}{label}\u{201d} now belongs to \u{201c}{name}\u{201d}.");
        self.pointed = Some(why.unwrap_or_else(belongs));
    }

    fn course_form(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let (said, caret) = parts::written(self.writing.as_ref(), ADDRESS, &self.address);
        let field = kit.field_typed(said, Some("The course's address"), "https://metafy.gg/\u{2026}", caret, None);
        let voice = crate::places::to(SettingsTopic::Teaching, Some("Seminar speech model"), "Voice");
        let about = format!(
            "It only reads and follows the guide's own links: it never types, buys, posts, follows or signs out, and loads \
                     no more pages than a person would. A video chapter is played silently and read from its captions, or heard \
                     through the speech model on this computer (download it in {voice}), with a picture kept at \
                     each new scene. The DuelingBook replays it links to are opened in the same browser and read move by move. \
                     Every page, picture and replay is kept on this device, so nothing is opened twice."
        );
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        let problem = app.held::<Studies>().and_then(|studies| studies.problem.as_deref());
        let field = field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(ADDRESS))]);
        let said = [field, kit.words(&about, false, true)].into_iter();
        let said = said.chain(problem.map(|problem| kit.words(problem, false, false))).collect();
        let form = [Node::column(0, Bias::START, said)];
        let way = |words: &str, name: &str| kit.action(words, opens).pressing(Press::new(name));
        let kept = Node::flow(0, Along::Start, 0, vec![way("Notes", NOTES), way("Replays", REPLAYS)]);
        form.into_iter().chain(self.orphans(kit, app)).chain([kept.outside(vec![kit.flush_start()])]).collect()
    }

    /// `A matchup, too`: the deck they expect to face.
    fn against(&self, kit: &Kit, name: &str, picked: Option<&str>) -> Node {
        let against = self.others.iter().find(|(id, _)| Some(id.as_str()) == picked).map(|(_, name)| name);
        let value = against.map_or_else(|| "No \u{2014} the deck alone".to_string(), |name| format!("Against {name}"));
        let about = match against {
            _ if self.others.is_empty() => {
                "Save the opponent's list as a deck of your library (import it, paste a ydke:// code \
                                            or send a picture) to study a matchup."
                    .to_string()
            }
            None => format!(
                "Pick the deck you expect to face, and {name} learns that matchup with this deck: their plan from their cards, \
                 where each interruption lands both ways, the rulings it rests on, going first and second, and siding."
            ),
            Some(_) if self.mode == MODE_TUNE => {
                format!("You teach the matchup too: {name} asks how you play it, step by step.")
            }
            Some(against) => format!(
                "After the deck, {name} reads every card of \u{201c}{against}\u{201d} and maps the matchup both ways, then \
                 reads its key decisions back for you to correct."
            ),
        };
        let choice = kit.choice_menu(&value).pressing(Press::labelled(AGAINST, "matchup"));
        labelled(kit, "A matchup, too", vec![choice, kit.words(&about, false, true)])
    }

    /// How long it takes, and what it does with it.
    fn takes_long(&self, kit: &Kit) -> Node {
        let of = self.intensity;
        let quick = |quick: &str, standard: &str, deep: &str| {
            match of {
                TuneIntensity::Quick => quick,
                TuneIntensity::Standard => standard,
                TuneIntensity::Deep => deep,
            }
            .to_string()
        };
        let mut about = match self.mode {
            MODE_STUDY => of.studies().to_string(),
            MODE_PRINCIPLES => {
                format!("About {} rounds of reading and reasoning, from the card text alone.", of.steps())
            }
            MODE_SEMINAR => format!(
                "About {} rounds: the seminar read a part at a time, each written up as it goes.",
                of.steps() * 2
            ),
            MODE_REFACTOR => quick(
                "A quick pass: drops and merges, checking only what looks wrong.",
                "Checks the claims that matter against the cards.",
                "Checks every line and claim against the card text, step by step.",
            ),
            MODE_WRITE => quick(
                "The essentials: the deck on one page, the lessons, how it works, the main lines and the matchups.",
                "Every chapter but the card-by-card, building and rulings ones; the lines and matchups that matter.",
                "Every chapter, every line and every matchup, each step checked against the card text.",
            ),
            _ => format!("About {} questions, one at a time; stop whenever you like.", of.questions()),
        };
        if self.mode == MODE_WRITE && !self.guided {
            about.push_str(" With no notes on the deck yet, it studies the cards as it writes.");
        }
        if ![MODE_REFACTOR, MODE_WRITE].contains(&self.mode) {
            let room = memory_budget::grouped(of.guide_budget());
            about.push_str(&format!(" It may add up to {room} characters to the guide."));
        }
        let time = if self.mode == MODE_TUNE { of.teach_time() } else { of.study_time() };
        let holds = vec![intensities(kit, of), kit.words(time, false, false), kit.words(&about, false, true)];
        labelled(kit, "Intensity", holds)
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => self.address = writing.field.text().to_string(),
        }
        true
    }
}

/// The seminar chosen, else the newest.
fn seminar<'a>(all: &'a [(String, String)], picked: Option<&str>) -> Option<&'a (String, String)> {
    all.iter().find(|(id, _)| Some(id.as_str()) == picked).or_else(|| all.first())
}

impl Dialog for Tune {
    fn title(&self, app: &App) -> String {
        format!("Fine Tuning \u{b7} {}", app.builder.name)
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(format!(
            "Three ways for {} to learn how this deck plays, one to write it up for you to read, and one to tidy what it knows. \
             What it learns goes into the deck's guide \u{2014} a document it keeps across sessions \u{2014} and each session \
             ends with a report and its confidence, as a PDF.",
            app.assistant()
        ))
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let name = app.assistant();
        let picked = app.held::<Picked>();
        let mut parts = Vec::new();
        for (mode, title, line) in self.ways(name) {
            parts.push(option(kit, format!("{WAY}{mode}"), (title, &line), mode == self.mode));
            if mode == MODE_SEMINAR && self.mode == mode && self.seminars.len() > 1 {
                let now = seminar(&self.seminars, picked.and_then(|p| p.seminar.as_deref()));
                let choice = kit.choice_menu(now.map_or("", |(_, words)| words));
                let choice = choice.pressing(Press::labelled(SEMINAR, "seminar"));
                parts.push(labelled(kit, "The seminar", vec![choice]));
            }
        }
        if self.course() {
            parts.extend(self.course_form(kit, app));
        }
        if self.matchup() {
            parts.push(self.against(kit, name, picked.and_then(|p| p.against.as_deref())));
        }
        if !self.course() {
            parts.push(self.takes_long(kit));
        }
        if app.builder.deck_id.is_none() {
            let words = format!("Save \u{201c}{}\u{201d} first: the guide belongs to a saved deck.", app.builder.name);
            parts.push(kit.words(&words, false, false));
        }
        Some(form(kit, parts))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let start = match self.mode {
            MODE_STUDY => "Start studying",
            MODE_PRINCIPLES | MODE_SEMINAR => "Start learning",
            MODE_REFACTOR => "Start refactoring",
            MODE_WRITE => "Start writing",
            MODE_COURSE => "Open the course",
            _ => "Start teaching",
        };
        footer(kit, start, self.why_not(app).as_deref())
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        match name {
            AGAINST => {
                let none = [(None, "No \u{2014} the deck alone".to_string())];
                let others = self.others.iter().map(|(id, name)| (Some(id.clone()), format!("Against {name}")));
                let now = app.held::<Picked>().and_then(|picked| picked.against.clone());
                let rows = none.into_iter().chain(others).map(|(id, words)| {
                    let chosen = id == now;
                    let key = id.clone().unwrap_or_default();
                    Row::new(key, words, move |app: &mut App| {
                        app.with(|picked: &mut Picked, _| picked.against.clone_from(&id));
                    })
                    .chosen(chosen)
                });
                app.menu = Some(Menu::new("ai-tune-against", drawn.under_choice(AGAINST), rows.collect()));
            }
            SEMINAR => {
                let picked = app.held::<Picked>().and_then(|picked| picked.seminar.clone());
                let now = seminar(&self.seminars, picked.as_deref()).map(|(id, _)| id.clone());
                let rows = self.seminars.iter().map(|(id, words)| {
                    let own = id.clone();
                    Row::new(id.clone(), words.clone(), move |app: &mut App| {
                        app.with(|picked: &mut Picked, _| picked.seminar = Some(own.clone()));
                    })
                    .chosen(Some(id) == now.as_ref())
                });
                app.menu = Some(Menu::new("ai-tune-seminar", drawn.under_choice(SEMINAR), rows.collect()));
            }
            _ => return self.chose(app, name),
        }
        After::Stays
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        match name {
            CANCEL => return After::Closes,
            ADDRESS => self.writing = Some(Writing::new(ADDRESS, &self.address, false)),
            REPLAYS => replays::open(app),
            NOTES => notes::open(app, None),
            START if self.course() => {
                if self.studies(app) {
                    return After::Closes;
                }
            }
            START if self.mode == MODE_SEMINAR && self.why_not(app).is_none() => {
                let picked = app.held::<Picked>().and_then(|picked| picked.seminar.clone());
                let id = seminar(&self.seminars, picked.as_deref()).map(|(id, _)| id.clone());
                let kept = app.folder.as_ref().map(crate::seminars::files::all).unwrap_or_default();
                let of =
                    kept.iter().find(|s| Some(&s.id) == id.as_ref() && Some(&s.deck) == app.builder.deck_id.as_ref());
                super::seminar::learn::start(app, of, self.intensity);
                return After::Closes;
            }
            START => {
                let against = app.held::<Picked>().and_then(|picked| picked.against.clone()).filter(|_| self.matchup());
                let against = against.and_then(|id| self.others.iter().find(|(of, _)| *of == id).cloned());
                lessons::start(app, self.mode, self.intensity, against);
                return After::Closes;
            }
            _ => {
                if let Some(intensity) = chosen_intensity(name) {
                    self.intensity = intensity;
                } else if let Some(id) = name.strip_prefix(POINT) {
                    self.point(app, id);
                } else if let Some(mode) = name.strip_prefix(WAY) {
                    let ways =
                        [MODE_TUNE, MODE_STUDY, MODE_PRINCIPLES, MODE_WRITE, MODE_REFACTOR, MODE_SEMINAR, MODE_COURSE];
                    self.mode = ways.into_iter().find(|way| *way == mode).unwrap_or(self.mode);
                }
            }
        }
        After::Stays
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.takes(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}

/// `startProfile(intensity)`: an interview about the person, not a deck, into the memory in front of every conversation.
fn interview(app: &mut App, intensity: TuneIntensity) {
    if app.settings().ai.connection().is_none() {
        super::setup::open(app, false);
        return;
    }
    // What a lesson still open taught is put before the person first; the one begun next is compared from here.
    review::over(app);
    app.update_settings(|s| {
        s.ai.panel_open = true;
        s.ai.tune_intensity = intensity.id().to_string();
    });
    let kept =
        app.folder.as_ref().and_then(|root| super::memory::on_disk(root, MemoryKind::User.file()).ok().flatten());
    let profile: Vec<String> =
        kept.iter().flat_map(|text| ai_memory::parse(text).entries).map(|e| format!("- {e}")).collect();
    let profile = profile.join("\n");
    // Where the profile is thin is where it starts, not at the top of an outline.
    let coverage = profile_coverage::brief(&profile_coverage::of(Some(&profile)));
    let known = if kotlin::is_blank(&profile) { "" } else { "Start from what you already know and fill the gaps. " };
    let words = format!(
        "Let's do Learn About You: interview me so you understand my goals, my preferences and how I work. {known}{coverage} \
         Intensity: {}, about {} questions.",
        intensity.label(),
        intensity.questions()
    );
    review::lesson(app, |ai, app| ai.opens_with(app, MODE_PROFILE, None, &words));
}

/// `ProfileLauncher`: an interview about the person, which needs no deck.
struct Profile {
    intensity: TuneIntensity,
}

impl Dialog for Profile {
    fn title(&self, _: &App) -> String {
        "Learn About You".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(format!(
            "{} interviews you \u{2014} your goals, your preferences, how you work \u{2014} and keeps what it learns as your \
             profile, which it reads in every conversation. It builds on it each time, and you can read or edit it whenever you \
             like.",
            app.assistant()
        ))
    }

    fn width(&self) -> f32 {
        520.0
    }

    fn body(&self, kit: &Kit, _: &App, _: i32) -> Option<Node> {
        let about = format!("About {} questions, one at a time; stop whenever you like.", self.intensity.questions());
        let holds = vec![
            intensities(kit, self.intensity),
            kit.words(self.intensity.teach_time(), false, false),
            kit.words(&about, false, true),
        ];
        Some(labelled(kit, "Intensity", holds))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let ai = &app.settings().ai;
        let why = ai.connection().is_none().then(|| format!("Set up {} first", app.assistant()));
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        let profile = kit.action("Your profile", opens).pressing(Press::new(PROFILE));
        std::iter::once(profile).chain(footer(kit, "Start the interview", why.as_deref())).collect()
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            CANCEL => return After::Closes,
            PROFILE => {
                hands::open_profile(app);
                return After::Closes;
            }
            START => {
                interview(app, self.intensity);
                return After::Closes;
            }
            _ => self.intensity = chosen_intensity(name).unwrap_or(self.intensity),
        }
        After::Stays
    }
}
