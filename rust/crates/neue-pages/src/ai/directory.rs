//! What is behind the panel's More (`AiDirectory.kt`): Ai's tools and the conversations kept, found by a word, each
//! conversation read before it is opened, and deleted.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

use neue_core::ai::ai_modes;
use neue_core::ai::chat::{AiSession, ChatTurn, MODE_MATCH, MODE_TUNE, Role, SESSION_JSON};
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::{crew_carry_on, schedules};
use neue_core::ai::memory::ai_memory;
use neue_core::ai::operator_words;
use neue_core::duel::ai::cue;
use neue_core::kotlin;
use neue_core::kotlinx;
use neue_core::prep::prep_plan;
use neue_kit::kit::{ActionStyle, Kit, Role as Type};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_profile::DataRoot;
use skia_safe::textlayout::TextAlign;

use super::crews::{self, block::Block};
use super::lazy::Lazy;
use super::seminar::bar;
use super::state::{AiState, Writing};
use crate::shell::{App, Field};
use crate::work::{Asked, Came, Work};
use crate::{nights, tray};

pub(super) const BACK: &str = "ai:directory:back";
pub(super) const FIND: &str = "ai:directory:find";
pub(super) const CLEAR: &str = "ai:directory:clear";
/// What a scope's word begins with, then its place.
pub(super) const SCOPE: &str = "ai:directory:scope:";
/// What a row begins with, then its place.
pub(super) const ROW: &str = "ai:directory:row:";
pub(super) const OPEN: &str = "ai:directory:open";
pub(super) const DELETE: &str = "ai:directory:delete";
pub(super) const KEEP: &str = "ai:directory:keep";
pub(super) const REALLY: &str = "ai:directory:really";
/// The boxes the rows and a conversation being read scroll in.
pub(super) const LIST: &str = "scroll:ai:directory";
pub(super) const READING: &str = "scroll:ai:reading";

pub(super) const GONE: &str = "This conversation is no longer available.";

/// Where the conversations are kept, under the data folder (`AiFiles`).
const SESSIONS: &str = "ai/sessions";

/// How long words are left to be typed on before they are looked for, in milliseconds.
const PAUSE: u64 = 140;

/// The file a conversation is kept in.
pub(super) fn file(id: &str) -> String {
    format!("{SESSIONS}/{}.json", ai_memory::safe_id(id))
}

/// A conversation as it is kept; none for one that cannot be read.
pub(super) fn load(root: &DataRoot, id: &str) -> Option<AiSession> {
    read(&String::from_utf8(root.read(&file(id)).ok()?).ok()?)
}

/// Whether a scheduled run's report is in what is carried on from the conversation `from`, or from one before it. Read off the
/// conversations themselves: one that came by a sync is on no record here.
pub(super) fn carries_a_report(root: &DataRoot, from: &str) -> bool {
    let mut from = Some(from.to_string());
    let mut seen = Vec::new();
    while let Some(id) = from.filter(|id| !seen.contains(id)) {
        let Some(before) = load(root, &id) else { return false };
        if schedules::is_run(&before) {
            return true;
        }
        seen.push(id);
        from = before.carried_from;
    }
    false
}

/// `sessionOf(text)`: a conversation's file, read; none where it does not read.
pub(super) fn read(text: &str) -> Option<AiSession> {
    kotlinx::decode(text, &SESSION_JSON).ok()
}

/// `isAsKept(session)`: whether `session` is what its file says, and nothing more.
pub(super) fn is_as_kept(root: &DataRoot, session: &AiSession) -> bool {
    let said = |session: &AiSession| kotlinx::encode(session, &SESSION_JSON).ok();
    load(root, &session.id).and_then(|kept| said(&kept)) == said(session)
}

/// Whether a conversation is kept, one that cannot be read now too.
pub(super) fn is_kept(root: &DataRoot, id: &str) -> bool {
    !root.is_none(&file(id))
}

/// A conversation kept as Kotlin keeps it.
pub(super) fn keep(root: &DataRoot, session: &AiSession) -> Result<(), String> {
    let text = kotlinx::encode(session, &SESSION_JSON).map_err(|why| format!("{why}"))?;
    root.create_dir(SESSIONS).map_err(|why| why.to_string())?;
    root.write(&file(&session.id), text.as_bytes()).map_err(|why| why.to_string())
}

/// A conversation as its line says it (`SessionSummary`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Summary {
    pub id: String,
    pub title: String,
    pub updated_at: i64,
    pub mode: String,
    pub messages: usize,
    /// The words of it that were searched for, when its title does not have them.
    pub excerpt: Option<String>,
}

impl Summary {
    fn of(s: &AiSession) -> Self {
        let own = |turn: &&ChatTurn| turn.role == Role::User && !turn.is_tool_results();
        Summary {
            id: s.id.clone(),
            title: s.title.clone(),
            updated_at: s.updated_at,
            mode: s.mode.clone(),
            messages: s.turns.iter().filter(own).count(),
            excerpt: None,
        }
    }

    fn named(&self) -> &str {
        if kotlin::is_blank(&self.title) { "Untitled" } else { &self.title }
    }
}

/// Words asked for (`DirectoryQuery`): each of them is somewhere in what matches, whatever its case.
#[derive(Clone)]
pub(super) struct Query(Vec<String>);

impl Query {
    pub fn of(text: &str) -> Self {
        Query(text.split(kotlin::is_whitespace_char).filter(|term| !term.is_empty()).map(str::to_string).collect())
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn matches(&self, text: &str) -> bool {
        self.0.iter().all(|term| kotlin::contains_ignore_case(text, term))
    }

    /// The words round the first of them found.
    fn excerpt(&self, text: &str) -> String {
        let letters: Vec<char> = text.chars().collect();
        let found = |term: &String| {
            let term: Vec<char> = term.chars().collect();
            let same = |a: &char, b: &char| a == b || a.to_lowercase().eq(b.to_lowercase());
            letters.windows(term.len()).position(|w| w.iter().zip(&term).all(|(a, b)| same(a, b)))
        };
        let at = self.0.iter().map(|term| found(term).unwrap_or(letters.len())).min().unwrap_or(0);
        let start = at.saturating_sub(40);
        let shown: String = letters[start..].iter().take(150).collect();
        let before = if start > 0 { "\u{2026}" } else { "" };
        let after = if letters.len() > start + 150 { "\u{2026}" } else { "" };
        format!("{before}{}{after}", kotlin::trim(&shown))
    }
}

/// The words of a turn that the conversation shows: never a tool's own nor what goes with a message unseen.
fn words_of(turn: &ChatTurn) -> String {
    let text = turn.text();
    let without = |lead: &str| text.strip_prefix(lead).unwrap_or(&text).to_string();
    match turn.by.as_str() {
        _ if turn.role == Role::Assistant => text,
        by if by == operator_words::BY || operator_words::is_led(&text) => without(operator_words::LEAD),
        crew_carry_on::BY => without(crew_carry_on::LEAD),
        schedules::BY | cue::BY => text,
        _ => turn.person_text(),
    }
}

/// Whose a turn is; none for Ai's own, which is called by its name.
fn speaker(turn: &ChatTurn) -> Option<&'static str> {
    Some(match turn.by.as_str() {
        _ if turn.role == Role::Assistant => return None,
        by if by == operator_words::BY || operator_words::is_led(&turn.text()) => "Claude",
        schedules::BY => "Scheduled",
        crew_carry_on::BY | cue::BY => "The app",
        _ => "You",
    })
}

/// The conversations' lines by their file, as long as each is the one that was read (`AiFiles.summary`): none for one that
/// does not read.
type Lines = HashMap<String, ((Option<SystemTime>, u64), Option<Summary>)>;

/// The same, shared with the threads that look through them.
#[derive(Clone, Default)]
pub(super) struct Listed(Arc<Mutex<Lines>>);

impl Listed {
    /// The line of the conversation called `id`, its file read only where it has changed since.
    fn line(&self, root: &DataRoot, id: &str) -> Option<Summary> {
        let stat = std::fs::metadata(root.file_path(&file(id)).ok()?).ok()?;
        let now = (stat.modified().ok(), stat.len());
        let lines = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((was, line)) = lines().get(id).filter(|_| now.0.is_some())
            && *was == now
        {
            return line.clone();
        }
        let line = load(root, id).map(|s| Summary::of(&s));
        lines().insert(id.to_string(), (now, line.clone()));
        line
    }
}

/// A conversation being read before it is opened.
pub(super) struct Reading {
    pub session: AiSession,
    /// Whose each turn that says anything is, and its words.
    turns: Vec<(Option<&'static str>, String)>,
    /// The turn it opens at: the first that has what was looked for.
    first: usize,
}

impl Reading {
    fn of(session: AiSession, query: &Query) -> Self {
        let said = |turn: &ChatTurn| {
            let mut words = words_of(turn);
            if kotlin::is_blank(&words) && !turn.images().is_empty() {
                words = "Picture".into();
            }
            (!kotlin::is_blank(&words)).then(|| (speaker(turn), words))
        };
        let turns: Vec<_> = session.turns.iter().filter_map(said).collect();
        let title = &session.title;
        let has = |(_, words): &(_, String)| query.matches(&format!("{title} {words}"));
        let first = if query.matches(title) { 0 } else { turns.iter().position(has).unwrap_or(0) };
        Reading { session, turns, first }
    }
}

/// How far along the reading of one is.
pub(super) enum Read {
    /// Its file is being read.
    Opening(Work<Option<Box<Reading>>>),
    /// It is no longer there.
    Gone,
    /// Here.
    Here(Box<Reading>),
}

/// Which of the rows are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Scope {
    #[default]
    All,
    Tools,
    Conversations,
}

/// What stands over what waits of a deleted conversation.
const LEFT: &str = "From a deleted conversation";

/// The way out of the setup.
pub(super) const FROM_SETUP: &str = "Back to the conversation";

const SCOPES: [(Scope, &str); 3] =
    [(Scope::All, "All"), (Scope::Tools, "Tools"), (Scope::Conversations, "Conversations")];

/// A tool of the panel's (`directoryTools`): what is pressed, where it stands, and the other words it is found by.
pub(super) struct Tool {
    pub name: String,
    section: &'static str,
    detail: String,
    aliases: &'static str,
    pub off: bool,
}

/// What Ai's panel can do, by its section.
pub(super) fn tools(app: &App, ai: &AiState) -> Vec<Tool> {
    let configured = app.settings().ai.connection().is_some();
    let (desk, running, name) = (!app.android, ai.running(), app.assistant());
    let tool = |name: &str, section, detail: &str, aliases| Tool {
        name: name.to_string(),
        section,
        detail: detail.to_string(),
        aliases,
        off: false,
    };
    let fresh = if running {
        "Available when the current answer is finished"
    } else if configured {
        "Start a fresh chat with your current memory"
    } else {
        "Set up a connection first"
    };
    let mut out = vec![if ai.wizard_open {
        tool(FROM_SETUP, "Chat", "Return to the composer", "cancel setup")
    } else {
        Tool { off: running || !configured, ..tool("New conversation", "Chat", fresh, "new chat start") }
    }];
    if desk && configured && !ai.wizard_open {
        let detail = "Agents working at once, within a budget you set";
        out.push(tool("Start a Swarm", "Run", detail, "crew parallel team workers budgets"));
    }
    if desk {
        let seminar = if bar::recording(app) { "Stop seminar" } else { "Record a seminar" };
        out.push(tool(seminar, "Teach", "Talk through the deck and play it", "teach record audio"));
    }
    if configured && !ai.tuning() {
        let detail = "Teach Ai the open deck or let it study";
        out.push(tool("Teach this deck", "Teach", detail, "training tuning tutor"));
        out.push(tool("About you", "Teach", "Learn about you and keep your profile", "interview profile"));
    }
    // Only where there is one: the lines over the message box go once what they lead to was read.
    if nights::any(app) {
        let new = if nights::waits(app) { "Not read yet" } else { "What the work of a night came to" };
        out.push(tool(nights::dialog::TITLE, "Read", new, "night overnight changed undo last night"));
    }
    if tray::any(app) {
        let waits = tray::dialog::line(app).unwrap_or_else(|| tray::to_read(app).to_string());
        out.push(tool(tray::dialog::TITLE, "Read", &waits, "questions answers unsure waiting tray"));
    }
    let guide = "guide reader book handbook player's reader's reader\u{2019}s";
    let detail = "Open the player\u{2019}s guide for the current deck";
    out.push(tool("Read the deck guide", "Read", detail, guide));
    if desk {
        let detail = "Read the seminars you recorded";
        out.push(tool("Read past seminars", "Read", detail, "recordings recorded lessons"));
    }
    let detail = format!("What {name} knows and how it thinks");
    out.push(tool(&format!("Read {name}\u{2019}s memory"), "Read", &detail, "brain memory notes knowledge"));
    if configured {
        let detail = "Change the model, effort and connection settings";
        out.push(tool("Model settings", "Connect", detail, "provider quick settings"));
        if ai.session().is_some_and(|s| !s.turns.is_empty()) {
            let detail = "See what fills the model\u{2019}s window";
            out.push(tool("Context", "Connect", detail, "token usage budget"));
        }
    }
    let detail = format!("Connect {name} to a model");
    out.push(tool("Set up a connection", "Connect", &detail, "setup provider connection"));
    out.push(tool("Close", "Panel", "Close the Ai panel", "dismiss hide"));
    out
}

/// What is behind More, while it is open.
#[derive(Default)]
pub(super) struct Directory {
    pub find: Field,
    pub scope: Scope,
    /// The row the arrows are on.
    pub at: Option<usize>,
    /// The conversations that match; none until they have been read.
    hits: Option<Rc<Vec<Summary>>>,
    /// How many are kept that this version cannot read: they are not in the list, and it says so.
    unread: usize,
    reading: Option<Work<Found>>,
    /// What agents of conversations since deleted wrote and waits for the person, as the crews last said.
    left: Vec<Left>,
    told: u64,
    /// The conversation being read before it is opened, by its id.
    pub preview: Option<(String, Read)>,
    /// Where the rows, and the conversation being read, are scrolled to.
    pub list: Lazy,
    pub turns: Lazy,
    pub confirming: bool,
}

/// The conversations found, how many could not be read, and what waits of deleted ones.
type Found = (Vec<Summary>, usize, Vec<Left>);

/// A deleted conversation, and what waits of it.
type Left = (String, Vec<CrewWrite>);

/// One row: a tool by its place among them, or a conversation, or what waits of a deleted one.
pub(super) enum Shown {
    Left(Left),
    Tool(Tool),
    Conversation(Summary),
}

impl Shown {
    fn section(&self) -> &'static str {
        match self {
            Shown::Tool(tool) => tool.section,
            Shown::Conversation(_) => "Conversations",
            Shown::Left(_) => LEFT,
        }
    }
}

impl Directory {
    /// The conversations looked through again for what is asked (`findConversations`), away from the window: a blank query and
    /// a title that matches need only a conversation's line, and the rest are read one at a time.
    pub fn look(&mut self, app: &App, on: Option<&AiSession>, listed: &Listed) {
        let query = Query::of(self.find.text());
        let on = on.filter(|s| !s.turns.is_empty());
        let Some(root) = app.folder.clone() else {
            self.hits =
                Some(Rc::new(on.and_then(|s| hit(&Summary::of(s), &query, || Some(s.clone()))).into_iter().collect()));
            return;
        };
        let (on, listed) = (on.cloned(), listed.clone());
        let left = crews::left_behind(app).filter(|_| query.is_empty());
        self.told = crews::told(app);
        self.reading = Work::begin("ai-conversations", app.waker.clone(), move |asked, tell| {
            if !query.is_empty() && waited(asked) {
                return;
            }
            let mut lines: Vec<Summary> = on.iter().map(Summary::of).collect();
            let names = root.files(SESSIONS).unwrap_or_default();
            let mut unread = 0;
            for id in names.iter().filter_map(|name| name.rsplit('/').next()?.strip_suffix(".json")) {
                if asked.stopped() {
                    return;
                }
                let line = listed.line(&root, id);
                unread += usize::from(line.is_none() && is_kept(&root, id));
                lines.extend(line.filter(|line| on.as_ref().is_none_or(|on| on.id != line.id)));
            }
            lines.sort_by_key(|line| std::cmp::Reverse(line.updated_at));
            let mut out = Vec::new();
            for line in &lines {
                if asked.stopped() {
                    return;
                }
                let whole = || on.clone().filter(|on| on.id == line.id).or_else(|| load(&root, &line.id));
                out.extend(hit(line, &query, whole));
            }
            tell.say((out, unread, left.map(|left| left()).unwrap_or_default()));
        })
        .ok();
    }

    /// Whether what waits was kept or undone since it was looked through.
    pub fn is_behind(&self, app: &App) -> bool {
        self.told != crews::told(app)
    }

    /// What was found since the last tick. Whether anything was.
    pub fn hear(&mut self) -> bool {
        let mut heard = false;
        if let Some((_, read)) = &mut self.preview
            && let Read::Opening(work) = read
            && let Some(came) = work.next()
        {
            *read = match came {
                Came::Found(Some(here)) => {
                    self.turns.to(here.first);
                    Read::Here(here)
                }
                Came::Found(None) | Came::Died(_) | Came::Over => Read::Gone,
            };
            heard = true;
        }
        while let Some(came) = self.reading.as_ref().and_then(Work::next) {
            match came {
                Came::Found((hits, unread, left)) => {
                    (self.hits, self.unread, self.left) = (Some(Rc::new(hits)), unread, left);
                    heard = true;
                }
                Came::Died(_) | Came::Over => {
                    heard |= self.hits.is_none();
                    self.hits.get_or_insert_default();
                    self.reading = None;
                }
            }
        }
        heard
    }

    /// The rows shown now, in order.
    pub fn rows(&self, app: &App, ai: &AiState) -> Vec<Shown> {
        let query = Query::of(self.find.text());
        let mut out = Vec::new();
        // Behind the setup there is only the panel to go back to.
        let setting_up = ai.wizard_open;
        if !setting_up && self.scope != Scope::Tools && query.is_empty() {
            out.extend(self.left.iter().cloned().map(Shown::Left));
        }
        if setting_up || self.scope != Scope::Conversations {
            let found = |tool: &Tool| {
                query.matches(&format!("{} {} {} {}", tool.name, tool.detail, tool.aliases, tool.section))
            };
            out.extend(tools(app, ai).into_iter().filter(found).map(Shown::Tool));
        }
        if !setting_up && self.scope != Scope::Tools {
            out.extend(self.hits.iter().flat_map(|hits| hits.iter().cloned()).map(Shown::Conversation));
        }
        out
    }

    /// The conversation called `id` read before it is opened: the one on screen as it is, and any other from its file.
    pub fn read(&mut self, app: &App, on: Option<&AiSession>, id: &str) {
        let query = Query::of(self.find.text());
        self.confirming = false;
        let read = if let Some(on) = on.filter(|s| s.id == id) {
            let here = Reading::of(on.clone(), &query);
            self.turns.to(here.first);
            Read::Here(Box::new(here))
        } else if let Some(root) = app.folder.clone() {
            let of = id.to_string();
            let work = Work::begin("ai-conversation", app.waker.clone(), move |_, tell| {
                tell.say(load(&root, &of).map(|s| Box::new(Reading::of(s, &query))));
            });
            work.map_or(Read::Gone, Read::Opening)
        } else {
            Read::Gone
        };
        self.preview = Some((id.to_string(), read));
    }

    /// `session` is on screen now: where it is the one being read, that says so too, and stands where it did.
    pub fn follows(&mut self, session: &AiSession) {
        if let Some((id, Read::Here(here))) = &mut self.preview
            && *id == session.id
        {
            **here = Reading::of(session.clone(), &Query::of(self.find.text()));
        }
    }
}

/// The pause before words are looked for. Whether it was asked to stop meanwhile, as more were typed.
fn waited(asked: &Asked) -> bool {
    thread::sleep(Duration::from_millis(PAUSE));
    asked.stopped()
}

/// The conversation of `line` if it has what is asked for, with the words that do where its title does not.
fn hit(line: &Summary, query: &Query, whole: impl FnOnce() -> Option<AiSession>) -> Option<Summary> {
    if query.is_empty() || query.matches(line.named()) {
        return Some(line.clone());
    }
    let has = |words: &String| !kotlin::is_blank(words) && query.matches(&format!("{} {words}", line.title));
    let words = whole()?.turns.iter().map(words_of).find(has)?;
    Some(Summary { excerpt: Some(query.excerpt(&words)), ..line.clone() })
}

/// The conversation called `id` deleted, with the pictures it was sent and what other devices told of its crews; what its crew
/// left here is the crews' own to let go of, but for the writes that wait. Whether it could be.
pub(super) fn delete(root: &DataRoot, id: &str) -> bool {
    let of =
        |folder: &str| root.files_and_halves(&format!("ai/{folder}/{}", ai_memory::safe_id(id))).unwrap_or_default();
    let gone = root.remove_file(&file(id)).is_ok();
    if gone {
        for left in ["images", "crewhistory"].into_iter().flat_map(of) {
            let _ = root.remove_file(&left);
        }
    }
    gone
}

/// The day a moment falls on here.
pub(super) fn day(app: &App, at: i64) -> String {
    prep_plan::iso_of((at + (app.zone)(at)).div_euclid(86_400_000))
}

fn action(kit: &Kit, words: &str, name: &str, style: ActionStyle) -> Node {
    kit.action(words, style).pressing(Press::new(name))
}

/// What is behind More as it is drawn.
struct Drawing<'a> {
    kit: &'a Kit,
    app: &'a App,
    ai: &'a AiState,
    /// How wide a row is, and how tall all of it, in pixels.
    size: (i32, i32),
}

/// It drawn, `width` × `height` pixels, in what is left under the panel's head.
pub(super) fn draw(kit: &Kit, app: &App, ai: &AiState, (width, height): (i32, i32)) -> Node {
    let gutter = kit.px(tokens().grid.gutter as f32);
    let directory = &ai.directory;
    let back = match (&directory.preview, ai.wizard_open) {
        (Some(_), _) => "Back to results",
        (None, true) => "Back to setup",
        (None, false) => "Back to chat",
    };
    let head = vec![kit.title("More...", false).weighted(1.0, true), action(kit, back, BACK, ActionStyle::default())];
    let mut parts = vec![Node::row(0, Bias::CENTER, head).with(Modifier::FillMaxWidth)];
    let on = Drawing { kit, app, ai, size: (width - 2 * gutter, height) };
    match &directory.preview {
        Some((_, Read::Here(reading))) => on.conversation(reading, &mut parts),
        Some((_, Read::Gone)) => parts.push(kit.words(GONE, false, true)),
        Some((_, Read::Opening(_))) => parts.push(kit.words("Opening conversation\u{2026}", false, true)),
        None => on.list(&mut parts),
    }
    Node::column(kit.px(APART), Bias::START, parts)
        .outside(vec![Modifier::Width(width), Modifier::Padding(gutter, 0, gutter, 0)])
}

/// Between two of its parts, in dp.
const APART: f32 = 6.0;

impl Drawing<'_> {
    /// How much height `parts` leave for one more.
    fn left(&self, parts: &[Node]) -> i32 {
        let within = Constraints { max_height: INFINITY, min_height: 0, ..Constraints::up_to(self.size.0, 0) };
        let taken: i32 = parts.iter().map(|part| measure(part, within).bounds.height + self.kit.px(APART)).sum();
        (self.size.1 - taken).max(0)
    }

    fn list(&self, parts: &mut Vec<Node>) {
        let (kit, app, ai) = (self.kit, self.app, self.ai);
        let directory = &ai.directory;
        let query = Query::of(directory.find.text());
        let caret = (ai.writing == Some(Writing::Find)).then(|| directory.find.caret());
        let looks = if ai.wizard_open { "Search tools" } else { "Search tools and conversations" };
        let field = kit.field_typed(directory.find.text(), None, looks, caret, None);
        parts.push(field.pressing(Press::field(FIND)).outside(vec![Modifier::FillMaxWidth]));
        let scopes = SCOPES.iter().enumerate().map(|(i, (scope, words))| {
            let style = ActionStyle { toggled: Some(directory.scope == *scope), ..ActionStyle::default() };
            action(kit, words, &format!("{SCOPE}{i}"), style)
        });
        if !ai.wizard_open {
            parts.push(kit.across(0, scopes.collect()));
        }
        // A person who used a newer Neue and came back would think a conversation lost.
        let unread =
            (directory.scope != Scope::Tools && query.is_empty() && !ai.wizard_open).then_some(directory.unread);
        let unread = unread.and_then(unread_words);
        let none = unread.is_none();
        parts.extend(unread.map(|words| kit.words(&words, false, true)));
        let rows = directory.rows(app, ai);
        if rows.is_empty() && none {
            let words = if directory.scope != Scope::Tools && directory.hits.is_none() {
                "Looking for conversations\u{2026}"
            } else if query.is_empty() && directory.scope == Scope::Conversations {
                "No conversations yet."
            } else {
                "No results."
            };
            parts.push(kit.words(words, false, true));
            if !query.is_empty() {
                parts.push(action(kit, "Clear search", CLEAR, ActionStyle::default()));
            }
            return;
        }
        let around = kit.px(6.0);
        let line = |i: usize| {
            if let Shown::Left((conversation, writes)) = &rows[i] {
                let review = Block::of(kit, app, conversation).map_or_else(Node::space, |block| block.left(writes));
                let over = Modifier::Padding(0, kit.px(8.0), 0, 0);
                return Node::column(0, Bias::START, vec![kit.label(LEFT, true).outside(vec![over]), review]);
            }
            let said = |row: &Shown| match row {
                Shown::Tool(tool) => (tool.section, tool.name.clone(), tool.detail.clone(), tool.off),
                Shown::Conversation(s) => ("Conversations", s.named().to_string(), detail(app, s), false),
                Shown::Left(_) => (LEFT, String::new(), String::new(), true),
            };
            let (section, title, detail, off) = said(&rows[i]);
            let words = vec![kit.words(&title, directory.at == Some(i), off), kit.words(&detail, false, true)];
            let press = Press::new(format!("{ROW}{i}")).caption(title).unless(off, None);
            let row = Node::column(0, Bias::START, words).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Press(press),
                Modifier::Padding(0, around, 0, around),
            ]);
            if i > 0 && rows[i - 1].section() == section {
                return row;
            }
            let over = Modifier::Padding(0, kit.px(8.0), 0, 0);
            Node::column(0, Bias::START, vec![kit.label(section, true).outside(vec![over]), row])
        };
        let size = (self.size.0, self.left(parts));
        parts.push(directory.list.draw((kit, LIST), size, (rows.len(), 0), line));
    }

    /// A conversation read before it is opened.
    fn conversation(&self, reading: &Reading, parts: &mut Vec<Node>) {
        let (kit, app, ai, s) = (self.kit, self.app, self.ai, &reading.session);
        let title = if kotlin::is_blank(&s.title) { "Untitled" } else { &s.title };
        parts.push(kit.nu_text(title, Type::Title, kit.colors.ink, Some(2), TextAlign::Left));
        let connection = app.settings().ai.connection().map(|c| c.id.as_str());
        if s.mode == MODE_MATCH {
            parts.push(kit.words("Ai vs Ai. Sending a message starts a new conversation.", false, true));
        } else if s.connection.as_deref() != connection {
            let words = "Saved on another connection. Sending here starts a new conversation.";
            parts.push(kit.words(words, false, true));
        }
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        let busy = ai.running();
        let on = ai.session().is_some_and(|on| on.id == s.id);
        let does = |words: &str, name: &str, off: bool, style: ActionStyle| {
            let press = Press::new(name).unless(off, Some("Answering"));
            kit.action(words, ActionStyle { disabled: off, ..style }).pressing(press)
        };
        let row = if ai.directory.confirming {
            vec![action(kit, "Keep", KEEP, ActionStyle::default()), action(kit, "Delete", REALLY, primary)]
        } else {
            let opens = ActionStyle { opens: true, ..ActionStyle::default() };
            vec![does("Open conversation", OPEN, busy, primary), does("Delete", DELETE, on && busy, opens)]
        };
        parts.push(Node::row(0, Bias::CENTER, row));
        let name = app.assistant();
        let turn = |i: usize| {
            let (by, words) = &reading.turns[i];
            Node::column(0, Bias::START, vec![kit.label(by.unwrap_or(name), true), kit.words(words, false, false)])
        };
        let size = (self.size.0, self.left(parts));
        let turns = ai.directory.turns.draw((kit, READING), size, (reading.turns.len(), kit.px(8.0)), turn);
        parts.push(turns);
    }
}

/// That some are kept and not shown.
fn unread_words(unread: usize) -> Option<String> {
    match unread {
        0 => None,
        1 => Some(
            "One conversation is not shown, as a newer Neue made it or its file is damaged. It is kept.".to_string(),
        ),
        many => Some(format!(
            "{many} conversations are not shown, as a newer Neue made them or their files are damaged. They are kept."
        )),
    }
}

fn detail(app: &App, s: &Summary) -> String {
    if let Some(words) = &s.excerpt {
        return words.clone();
    }
    let mode = match s.mode.as_str() {
        MODE_TUNE => Some("Fine Tuning"),
        MODE_MATCH => Some("Ai vs Ai"),
        mode => ai_modes::of(mode).heading,
    };
    let mode = mode.map(|mode| format!(" \u{b7} {mode}")).unwrap_or_default();
    let many = if s.messages == 1 { "" } else { "s" };
    format!("{}{mode} \u{b7} {} message{many}", day(app, s.updated_at), s.messages)
}
