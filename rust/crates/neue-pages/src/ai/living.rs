//! The documents Ai keeps (`LivingDoc.kt`): how a deck plays, and what it knows about the person, each read as a document and
//! the first printed as one (`AiDocs.kt`). They are the memory's own files: what Ai writes shows here, and the brain edits the
//! words.

use std::collections::HashMap;
use std::rc::Rc;

use neue_core::ai::chat::MODE_REFACTOR;
use neue_core::ai::evidence::evidence;
use neue_core::ai::evidence::ledger::{self, Proven, Status};
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::report::report_pdf::{self, KeyCard, Printing};
use neue_core::ai::report::session_report::{self, GuideDoc, SessionReport};
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::ydk::deck_qr::Miniz;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use neue_profile::DataRoot;
use skia_safe::textlayout::TextAlign;

use super::answer::{CARD, Sheet, opens};
use super::cards::Names;
use super::context::{form, labelled};
use super::lazy::Lazy;
use super::memory::on_disk;
use super::{hands, scores, tune};
use crate::builder::CARD_RATIO;
use crate::faces::{self, Shown, Slot};
use crate::menus::Ask;
use crate::reader::exports::{date, print, safe};
use crate::reader::page::{self, Reader};
use crate::shell::{After, App, Dialog};
use crate::work::{Came, Work};
use crate::{decklist_pdf, library};

const EDIT: &str = "ai:living:edit";
const REFACTOR: &str = "ai:living:refactor";
const BOOK: &str = "ai:living:book";
const TEACH: &str = "ai:living:teach";
const PDF: &str = "ai:living:pdf";
const LEARN: &str = "ai:living:learn";
/// The box the document scrolls in.
const LIST: &str = "scroll:dialog:living";

/// How many key cards are shown, and how wide each is, in dp; and how wide one is printed, in pixels.
const KEY_CARDS: usize = 8;
const KEY_WIDE: f32 = 84.0;
const PRINTED: i32 = 150;
/// The last sessions the bars show.
const SESSIONS: usize = 8;
/// The score said as a share of games, not of a hundred.
const MIRROR: &str = "Mirror match";

/// A document read away from the window.
struct Text {
    doc: GuideDoc,
    reports: Vec<SessionReport>,
    /// Each entry's proof, by the entry and by what follows its label, since a section shows it without.
    proofs: HashMap<String, Proven>,
}

/// Which document it is.
#[derive(Clone, PartialEq, Eq)]
enum Of {
    Deck { id: String, name: String },
    Person,
}

/// A row of the document.
#[derive(Clone, Copy)]
enum Row {
    /// The scores and the key cards.
    Top,
    Empty,
    Head(usize),
    Entry(usize, usize),
}

/// The dialog.
pub(super) struct Living {
    of: Of,
    text: Option<Result<Text, String>>,
    work: Option<Work<Result<Text, String>>>,
    list: Lazy,
    cards: Names,
}

/// The deck's two prints as the builder holds it, the one now and the one older builds took.
type Prints = Option<(String, String)>;

/// `GuideRead.of`: a deck's notes sorted by their labels, its sessions, and each entry's proof as it stands to the deck now.
fn of_deck(root: &DataRoot, deck: &str, prints: &Prints) -> Result<Text, String> {
    let doc = session_report::parse(on_disk(root, &ai_memory::path(MemoryKind::Guide, Some(deck)))?.as_deref());
    let mut all = ledger::read(on_disk(root, &ledger::path(deck))?.as_deref());
    if let Some((now, before)) = prints {
        all = ledger::stale_against(&all, now, None, std::slice::from_ref(before));
    }
    let mut proofs = HashMap::new();
    for proof in all {
        proofs.entry(session_report::split(&proof.entry).1).or_insert_with(|| proof.clone());
        proofs.entry(proof.entry.clone()).or_insert(proof);
    }
    let reports = session_report::read(on_disk(root, &session_report::path(deck))?.as_deref());
    Ok(Text { doc, reports, proofs })
}

fn of_person(root: &DataRoot) -> Result<Text, String> {
    let text = on_disk(root, &ai_memory::path(MemoryKind::User, None))?;
    Ok(Text { doc: session_report::profile(text.as_deref()), reports: Vec::new(), proofs: HashMap::new() })
}

/// The newest of the sessions, the first of two as old.
fn latest(reports: &[SessionReport]) -> Option<&SessionReport> {
    reports.last()
}

/// The three scores side by side (`ScoresRow`): each with how it moved since the session before, and what it measures.
pub(super) fn scores_row(kit: &Kit, phone: bool, of: &SessionReport, log: &[SessionReport]) -> Node {
    type Read = fn(&SessionReport) -> i32;
    let all: [(&str, Read, &str); 3] = [
        (
            if phone { "Knows it" } else { "Understanding" },
            |r| r.understanding,
            "What the deck is for, and how its cards fit",
        ),
        (if phone { "Plays it" } else { "Playing it" }, |r| r.playing, "Piloting it, turn by turn"),
        (MIRROR, |r| r.mirror, "Best-of-three wins it expects against the same deck"),
    ];
    let column = |(label, read, caption): (&str, Read, &str)| {
        let share = label == MIRROR;
        let value = if share { format!("{}%", read(of)) } else { read(of).to_string() };
        let mut figure = vec![kit.title(&value, false)];
        if !share {
            figure.push(kit.words("of 100", false, true));
        }
        if let Some(by) = session_report::change(log, of, read) {
            let words = match by {
                0 => "\u{b1}0".to_string(),
                by if by > 0 => format!("+{by}"),
                by => format!("\u{2212}{}", by.unsigned_abs()),
            };
            figure.push(kit.label(&words, by < 0));
        }
        let figure = Node::row(kit.px(4.0), Bias::END, figure);
        Node::column(0, Bias::START, vec![kit.label(label, false), figure, kit.words(caption, false, true)])
            .weighted(1.0, true)
    };
    Node::row(kit.px(if phone { 14.0 } else { 20.0 }), Bias::START, all.map(column).into()).with(Modifier::FillMaxWidth)
}

/// The scores session by session, with their legend and count (`HistoryBars`).
fn history(kit: &Kit, reports: &[SessionReport]) -> Node {
    let named = |(k, name): (usize, &str)| {
        Node::row(kit.px(6.0), Bias::CENTER, vec![scores::swatch(kit, k), kit.words(name, false, false)])
    };
    let mut legend: Vec<Node> = ["Understanding", "Playing it", MIRROR].into_iter().enumerate().map(named).collect();
    legend.push(Node::space().weighted(1.0, true));
    legend.push(kit.label(&format!("{} sessions", reports.len()), true));
    let legend = Node::row(kit.px(16.0), Bias::CENTER, legend).with(Modifier::FillMaxWidth);
    let parts = vec![kit.label("Session by session", false), scores::history(kit, reports), legend];
    Node::column(kit.px(6.0), Bias::START, parts).with(Modifier::FillMaxWidth)
}

/// The cards the notes name most, as the pool knows them (`keyCards`).
fn key_cards(app: &App, doc: &GuideDoc) -> Vec<KeyCard> {
    let mut out: Vec<KeyCard> = Vec::new();
    for card in doc.card_mentions().iter().filter_map(|name| app.builder.cards.by_name(name)) {
        if out.iter().all(|(id, _)| *id != card.id.0) {
            out.push((card.id.0, card.name.clone()));
        }
    }
    out.truncate(KEY_CARDS);
    out
}

/// A deck's teaching notes as a document to keep (`deliverGuide`): asked where to.
fn deliver_guide(app: &mut App, name: &str, text: &Text) {
    let cards = key_cards(app, &text.doc);
    let faces: HashMap<i32, _> = cards
        .iter()
        .filter_map(|(id, _)| Some((*id, print(&app.faces.best(app.faces.worn(*id))?, PRINTED)?)))
        .collect();
    let updated = date(app, text.reports.iter().map(|r| r.at).max().unwrap_or_else(library::now));
    let image = |id: i32| faces.get(&id).cloned();
    let made = decklist_pdf::faces().map(|fonts| {
        let with = Printing { fonts: &fonts, zlib: Some(Rc::new(Miniz)) };
        report_pdf::guide(&text.doc, name, &text.reports, &cards, &updated, &image, &with)
    });
    match made {
        Some(bytes) => {
            app.asked.push(Ask::KeepDocument { name: format!("{} \u{b7} guide.pdf", safe(name)), bytes, missing: 0 });
        }
        None => app.failed("The guide could not be made"),
    }
}

/// A Fine Tuning session's report as a document to keep (`deliverReport`): asked where to.
pub fn deliver_report(app: &mut App, report: &SessionReport) {
    let read = app.folder.as_ref().and_then(|root| of_deck(root, &report.deck_id, &None).ok());
    let (doc, log) = read.map_or_else(|| (session_report::parse(None), Vec::new()), |text| (text.doc, text.reports));
    let log = if log.is_empty() { vec![report.clone()] } else { log };
    let day = date(app, report.at);
    let made = decklist_pdf::faces().map(|fonts| {
        let with = Printing { fonts: &fonts, zlib: Some(Rc::new(Miniz)) };
        report_pdf::session(report, &log, &doc, &day, &with)
    });
    let name = format!("{} \u{b7} session report {day}.pdf", safe(&report.deck_name));
    match made {
        Some(bytes) => app.asked.push(Ask::KeepDocument { name, bytes, missing: 0 }),
        None => app.failed("The report could not be made"),
    }
}

impl Living {
    fn open(app: &App, of: Of) -> Self {
        let mut living = Living { of, text: None, work: None, list: Lazy::default(), cards: Names::default() };
        let Some(root) = app.folder.clone() else {
            living.text = Some(Err("there is no folder to read it from".to_string()));
            return living;
        };
        let on = living.of.clone();
        let state = &app.builder;
        let prints = match &on {
            Of::Deck { id, .. } if state.deck_id.as_ref() == Some(id) => {
                let find = |card: CardId| state.cards.by_id(card);
                Some((ledger::fingerprint(&state.deck, Some(&find)), ledger::fingerprint_v1(&state.deck)))
            }
            _ => None,
        };
        // Off the frame thread: the notes have no cap, and may be thousands of entries.
        let work = Work::begin("Teaching notes", app.waker.clone(), move |_, tell| {
            tell.say(match &on {
                Of::Deck { id, .. } => of_deck(&root, id, &prints),
                Of::Person => of_person(&root),
            });
        });
        match work {
            Ok(work) => living.work = Some(work),
            Err(why) => living.text = Some(Err(why)),
        }
        living
    }

    /// How `deck` plays, or the builder's; none where there is no saved deck to tell of.
    pub fn deck(app: &App, deck: Option<&str>) -> Option<Self> {
        let state = &app.builder;
        let id = deck.map(str::to_string).or_else(|| state.deck_id.clone())?;
        let name = if state.deck_id.as_ref() == Some(&id) {
            state.name.clone()
        } else {
            library::names(app).remove(&id).unwrap_or_else(|| "this deck".to_string())
        };
        Some(Living::open(app, Of::Deck { id, name }))
    }

    /// What Ai knows about the person.
    pub fn person(app: &App) -> Self {
        Living::open(app, Of::Person)
    }

    fn read(&self) -> Option<&Text> {
        self.text.as_ref()?.as_ref().ok()
    }

    fn rows(&self, text: &Text) -> Vec<Row> {
        let mut rows = Vec::new();
        if matches!(self.of, Of::Deck { .. }) {
            rows.push(Row::Top);
        }
        if text.doc.is_empty() {
            rows.push(Row::Empty);
            return rows;
        }
        for (i, section) in text.doc.sections.iter().enumerate() {
            rows.push(Row::Head(i));
            rows.extend((0..section.entries.len()).map(|k| Row::Entry(i, k)));
        }
        rows
    }

    /// The scores, what they were before, and the cards named most.
    fn top(kit: &Kit, app: &App, text: &Text) -> Node {
        let grid = tokens().grid;
        let mut parts = Vec::new();
        if let Some(last) = latest(&text.reports) {
            let mut known = vec![scores_row(kit, app.builder.form.phone(), last, &text.reports)];
            if !kotlin::is_blank(&last.why) {
                let why = kit.words(&last.why, false, false);
                known.push(why.with(Modifier::Padding(0, kit.px((grid.unit * 2) as f32), 0, 0)));
            }
            parts.push(labelled(kit, "How well it knows this deck", known));
            if text.reports.len() >= 2 {
                parts.push(history(kit, &text.reports[text.reports.len().saturating_sub(SESSIONS)..]));
            }
        } else {
            let words = format!(
                "No session has scored this deck yet: each Fine Tuning session ends with {}'s confidence, and it shows here.",
                app.assistant()
            );
            parts.push(kit.words(&words, false, true));
        }
        let cards = key_cards(app, &text.doc);
        if !cards.is_empty() {
            parts.push(labelled(kit, "Key cards", vec![Living::cards(kit, app, &cards)]));
        }
        form(kit, parts).with(Modifier::Padding(0, 0, 0, kit.px(grid.line as f32)))
    }

    fn cards(kit: &Kit, app: &App, cards: &[KeyCard]) -> Node {
        let wide = kit.px(KEY_WIDE);
        let tall = (wide as f32 / CARD_RATIO).round() as i32;
        let one = |(id, name): &KeyCard| {
            let card = app.builder.cards.by_id(CardId(*id))?;
            let shown = Shown { corner: app.builder.listed(card), ..Shown::default() };
            let face = faces::face(kit, &app.faces, Slot::Said(*id), card, wide, tall, shown);
            let name = kit.nu_text(name, Role::Label, kit.colors.ink, Some(2), TextAlign::Left);
            let under = vec![face.outside(vec![Modifier::Press(opens(card))]), name];
            Some(Node::column(kit.px(4.0), Bias::START, under).with(Modifier::Width(wide)))
        };
        Node::flow(kit.px(10.0), Along::Start, kit.px(10.0), cards.iter().filter_map(one).collect())
    }

    /// Where an entry's number came from (`ProofLine`): one that no longer holds is said louder, never in a colour.
    fn proof(kit: &Kit, proof: &Proven) -> Node {
        let checked = proof.status == Status::Checked;
        let words = if checked {
            let by = if evidence::by_code(proof) { "Computed by Ai's code" } else { "Checked" };
            let proofs: Vec<String> = proof.proofs.iter().map(evidence::proof_words).collect();
            format!("{by} \u{b7} {}", proofs.join(" \u{b7} "))
        } else {
            let mark = ledger::mark(Some(proof)).unwrap_or_default();
            let mut letters = mark.chars();
            let first = letters.next().map(|c| kotlin::uppercase(&c.to_string())).unwrap_or_default();
            format!("{first}{}", letters.as_str())
        };
        kit.words(&words, proof.status == Status::Contradicted, checked)
    }

    fn row(&self, kit: &Kit, app: &App, text: &Text, row: Row) -> Node {
        let grid = tokens().grid;
        match row {
            Row::Top => Living::top(kit, app, text),
            Row::Empty => {
                let name = app.assistant();
                let words = match self.of {
                    Of::Deck { .. } => format!(
                        "{name} has noted nothing about this deck yet. Teach it the deck, let it study it, or have it learn it from first principles."
                    ),
                    Of::Person => format!(
                        "Nothing yet. Learn About You is an interview \u{2014} your goals, your preferences, how you work \
                         \u{2014} and what {name} learns is kept here."
                    ),
                };
                kit.words(&words, false, true)
            }
            Row::Head(i) => {
                let section = &text.doc.sections[i];
                let over = if i == 0 { 0 } else { kit.px((grid.line * 2) as f32) };
                let head = vec![
                    kit.label(&format!("{:02}", i + 1), true),
                    kit.words(&section.name, true, false).weighted(1.0, true),
                    kit.label(&section.entries.len().to_string(), true),
                ];
                Node::row(kit.px(10.0), Bias::END, head)
                    .is(Is::a(What::Heading))
                    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, over, 0, 0)])
            }
            Row::Entry(i, k) => {
                let entry = &text.doc.sections[i].entries[k];
                let sheet = Sheet {
                    kit,
                    pool: &app.builder.cards,
                    names: &self.cards,
                    faces: &app.faces,
                    corner: &|card| app.builder.listed(card),
                    phone: app.builder.form.phone(),
                    pictured: false,
                };
                let words = sheet.text(&neue_core::ai::text::chat_markdown::inline(entry));
                let mut said = vec![words.with(Modifier::FillMaxWidth)];
                said.extend(text.proofs.get(entry).map(|proof| Living::proof(kit, proof)));
                let said = Node::column(kit.px(2.0), Bias::START, said).weighted(1.0, true);
                Node::row(kit.px(10.0), Bias::START, vec![kit.label("\u{2013}", true), said])
                    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, kit.px(2.0), 0, 0)])
            }
        }
    }

    /// Whether the document's deck is the one on the builder.
    fn on_builder(&self, app: &App) -> bool {
        matches!(&self.of, Of::Deck { id, .. } if app.builder.deck_id.as_ref() == Some(id))
    }
}

impl Dialog for Living {
    fn title(&self, app: &App) -> String {
        match &self.of {
            Of::Deck { name, .. } => format!("How {name} plays"),
            Of::Person => format!("What {} knows about you", app.assistant()),
        }
    }

    fn describes(&self, app: &App) -> Option<String> {
        let name = app.assistant();
        if self.of == Of::Person {
            return Some(format!(
                "Your profile: in front of {name} in every conversation, and built on each time it learns about you."
            ));
        }
        let text = self.read();
        let sessions = match text.map_or(0, |text| text.reports.len()) {
            0 => "No sessions scored yet".to_string(),
            1 => "One session so far".to_string(),
            n => format!("{n} sessions so far"),
        };
        let entries = text.map_or(0, |text| text.doc.entry_count());
        let all = if entries > 0 { format!(" {entries} entries, all of them here.") } else { String::new() };
        Some(format!("{name}'s notes on this deck, kept across every Fine Tuning session. {sessions}.{all}"))
    }

    fn width(&self) -> f32 {
        if self.of == Of::Person { 760.0 } else { 880.0 }
    }

    fn scrolls(&self) -> bool {
        false
    }

    fn shows_cards(&self) -> bool {
        true
    }

    fn fitted(&self) -> bool {
        true
    }

    fn body_in(&self, kit: &Kit, app: &App, (width, height): (i32, i32)) -> Node {
        let text = match &self.text {
            None => return kit.words("Reading the notes\u{2026}", false, true),
            Some(Err(why)) => return kit.words(&format!("This cannot be read: {why}"), false, false),
            Some(Ok(text)) => text,
        };
        let rows = self.rows(text);
        let between = kit.px(6.0);
        let within = Constraints { min_height: 0, max_height: INFINITY, ..Constraints::up_to(width, 0) };
        // As tall as what it holds while there is room for all of it.
        let mut tall = -between;
        for row in &rows {
            tall += measure(&self.row(kit, app, text, *row), within).bounds.height + between;
            if tall >= height {
                tall = height;
                break;
            }
        }
        let size = (width, tall.max(0));
        self.list.draw((kit, LIST), size, (rows.len(), between), |at| self.row(kit, app, text, rows[at]))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let plain = ActionStyle::default();
        let (opens, primary) = (ActionStyle { opens: true, ..plain }, ActionStyle { primary: true, ..plain });
        let does = |words: &str, name: &str, style: ActionStyle, off: Option<&str>| {
            let style = ActionStyle { disabled: off.is_some(), ..style };
            kit.action(words, style).pressing(Press::new(name).unless(off.is_some(), off))
        };
        let edit = does(&format!("Edit in {}'s notes", app.assistant()), EDIT, opens, None);
        if self.of == Of::Person {
            let ai = &app.settings().ai;
            let why = ai.connection().is_none().then(|| format!("Set up {} first", app.assistant()));
            let more = ActionStyle { opens: true, ..primary };
            return vec![edit, does("Learn more about me", LEARN, more, why.as_deref())];
        }
        let away = (!self.on_builder(app)).then_some("Open the deck in the builder first");
        let empty = self.read().is_none_or(|text| text.doc.is_empty()).then_some("Nothing to tidy up yet");
        let unread = self.read().is_none().then_some("The notes are being read");
        vec![
            edit,
            does("Tidy up", REFACTOR, opens, empty.or(away)),
            does(
                if app.dialog_is::<Reader>() { "Back to guide" } else { "Player's guide" },
                BOOK,
                ActionStyle { goes: true, ..plain },
                None,
            ),
            does("Teach it more", TEACH, opens, away),
            does("Save notes as PDF", PDF, primary, unread),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name.starts_with(CARD) {
            if let Some(id) = hands::reads(app, name) {
                app.desk.viewing = Some(id);
            }
            return After::Stays;
        }
        match (name, &self.of) {
            (EDIT, Of::Deck { id, .. }) => {
                hands::open_brain(app, &ai_memory::path(MemoryKind::Guide, Some(id)));
            }
            (EDIT, Of::Person) => hands::look_into(app),
            (REFACTOR, _) => tune::ask(app, Some(MODE_REFACTOR)),
            (TEACH, _) => tune::ask(app, None),
            (LEARN, _) => tune::ask_about(app),
            // The book written for people from these notes, which may be what stands under this.
            (BOOK, Of::Deck { id, .. }) => {
                if !app.dialog_is::<Reader>() {
                    page::open(app, Some(id));
                }
            }
            (PDF, Of::Deck { name, .. }) => {
                if let Some(text) = self.read() {
                    deliver_guide(app, name, text);
                }
                return After::Stays;
            }
            _ => return After::Stays,
        }
        After::Closes
    }

    fn moves(&mut self, list: &str, pixels: f32) -> Option<bool> {
        (list == LIST).then(|| self.list.scrolled(pixels))
    }

    fn lives(&mut self, _: &mut App, _: bool, _: i64) -> bool {
        let Some(came) = self.work.as_ref().and_then(Work::next) else { return false };
        self.text = Some(match came {
            Came::Found(text) => text,
            Came::Died(why) => Err(why),
            Came::Over => Err("the reading of it ended early".to_string()),
        });
        self.work = None;
        true
    }
}
