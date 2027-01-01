//! What fills the model's window, and what to do about it (`ContextPanel.kt`): a form of figures in words.

use neue_core::ai::chat::AiSession;
use neue_core::ai::context_windows;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::memory::memory_budget;
use neue_core::ai::providers::providers::{self, Wire};
use neue_core::ai::report::book::guide_facts::decimal;
use neue_core::ai::trace::run_trace::{self, RunTrace};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::panel;
use super::setup;
use super::state::AiState;
use super::usage;
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Field};

const DONE: &str = "ai:context:done";
/// How much it reads, under what it has cost.
const WHOLE: &str = "ai:context:whole";
const FOCUS: &str = "ai:context:focus";
const COMPACT: &str = "ai:context:compact";
const CLEAR: &str = "ai:context:clear";
const FRESH: &str = "ai:context:fresh";
/// What a memory's Open begins with, then its place.
const MEMORY: &str = "ai:context:memory:";

/// `RUNS_SHOWN`: the runs listed, newest last.
const RUNS_SHOWN: usize = 6;
/// The slowest tools named under them (`TraceWords.slowest`).
const SLOWEST: usize = 3;
const KEPT: &str = "Kept on this device for two weeks, never a word of the conversation: \
                    Settings \u{203a} App & support \u{203a} Diagnostics & performance saves them to send.";

/// The least turns a summary is made of.
const LEAST: usize = 4;

/// The dialog.
pub(super) struct Context {
    /// The memories by what they are called here, their kind, and how long each was as this opened, in UTF-16 units.
    memories: Vec<(&'static str, MemoryKind, i64)>,
    /// The conversation's runs since the app opened, oldest first.
    runs: Vec<RunTrace>,
    focus: String,
    writing: Option<Writing>,
    /// How much it reads is shown too: asked for, or nearly more than it can.
    whole: bool,
}

/// Whether the connection in use is a command-line app's, which keeps its own history and compacts it itself.
pub(super) fn owns(app: &App) -> bool {
    app.settings().ai.connection().is_some_and(runs_as_cli)
}

/// `runsAsCli(connection)`: whether it is one of those.
pub(crate) fn runs_as_cli(connection: &neue_core::stored::generated::AiConnection) -> bool {
    let provider = providers::by_id(Some(&connection.provider));
    provider.is_some_and(|p| matches!(p.wire, Wire::ClaudeCli | Wire::CodexCli))
}

/// A part of the form: what it is over what it holds (`Labelled`).
pub(super) fn labelled(kit: &Kit, label: &str, holds: Vec<Node>) -> Node {
    let parts = std::iter::once(kit.label(label, false)).chain(holds).collect();
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
}

/// The parts of a form, a line apart (`Form`).
pub(super) fn form(kit: &Kit, parts: Vec<Node>) -> Node {
    Node::column(kit.px(tokens().grid.line as f32), Bias::START, parts).with(Modifier::FillMaxWidth)
}

impl Context {
    /// It as it opens: `whole`, or what it has cost first.
    pub fn new(app: &App, whole: bool) -> Self {
        let long = |path: &str| {
            let text = app.folder.as_ref().and_then(|root| root.read(path).ok());
            text.map_or(0, |text| String::from_utf8_lossy(&text).encode_utf16().count() as i64)
        };
        let memories = memories(app).into_iter().map(|(label, kind, path)| (label, kind, long(&path))).collect();
        let of = app.held::<AiState>().and_then(|ai| Some((&ai.session()?.id, ai.opened_at)));
        let runs =
            of.zip(app.folder.as_ref()).map(|((id, since), root)| usage::of(root, id, since)).unwrap_or_default();
        let whole = whole
            || app.held::<AiState>().is_some_and(|ai| {
                let window = i64::from(panel::window(app).max(1));
                ai.session().is_some_and(|s| ai.used(app, s) * 10 >= window * 6)
            });
        Context { memories, runs, focus: String::new(), writing: None, whole }
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => self.focus = writing.field.text().to_string(),
        }
        true
    }

    /// What the conversation has cost, in money.
    fn cost(app: &App, s: &AiSession) -> String {
        if s.turns.is_empty() {
            return "Nothing yet: you have not asked it anything.".to_string();
        }
        let of = app.settings().ai.connection().and_then(|c| Some((c, providers::by_id(Some(&c.provider))?)));
        let Some((c, p)) = of else { return "No connection is set up.".to_string() };
        setup::so_far(p, &setup::who(p, &c.label), &c.model, c.base_url.as_deref(), &s.usage)
    }

    fn used(kit: &Kit, app: &App, ai: &AiState, s: &AiSession) -> Node {
        let words = context_windows::words;
        let (used, measured) = (ai.used(app, s), s.context > 0);
        let window = i64::from(panel::window(app).max(1));
        let figure = kit.title(&format!("{}{}", if measured { "" } else { "\u{2248} " }, words(used)), false);
        let of = format!("of {} tokens \u{b7} {}%", words(window), used * 100 / window);
        let how = if owns(app) {
            "This connection's app keeps its own history and compacts it itself; these are the app's estimate."
        } else if measured {
            "As the provider counted it on the last answer."
        } else {
            "An estimate, until the next answer is counted."
        };
        let head = Node::row(kit.px(8.0), Bias::END, vec![figure, kit.words(&of, false, true)]);
        Node::column(0, Bias::START, vec![head, kit.words(how, false, true)])
    }

    fn fills(kit: &Kit, app: &App, s: &AiSession) -> Node {
        let slices = context_windows::breakdown(s, &panel::tools(app), s.context);
        let total = slices.iter().map(|slice| slice.tokens).sum::<i64>().max(1);
        let figure = |words: &str, wide: f32, quiet: bool| {
            let colour = if quiet { kit.colors.quiet } else { kit.colors.ink };
            kit.nu_text(words, Role::Label, colour, Some(1), TextAlign::Right).with(Modifier::Width(kit.px(wide)))
        };
        let rows = slices.iter().map(|slice| {
            let row = vec![
                kit.words_line(slice.label, false, TextAlign::Left).weighted(1.0, true),
                figure(&context_windows::words(slice.tokens), 56.0, true),
                figure(&format!("{}%", slice.tokens * 100 / total), 40.0, false),
            ];
            Node::row(kit.px(10.0), Bias::CENTER, row)
        });
        labelled(kit, "What fills it", rows.collect())
    }

    fn remembers(&self, kit: &Kit, app: &App) -> Node {
        let window = panel::window(app);
        let rows = self.memories.iter().enumerate().map(|(i, &(label, kind, size))| {
            let read = size.min(i64::from(memory_budget::chars(kind, window)));
            let tokens = |chars: i64| context_windows::words(chars / 4);
            let words = match size {
                0 => "empty".to_string(),
                size if read >= size => format!("{} tokens", tokens(size)),
                size => format!("{} of {} tokens", tokens(read), tokens(size)),
            };
            let opens = ActionStyle { opens: true, ..ActionStyle::default() };
            let row = vec![
                kit.words_line(label, false, TextAlign::Left).weighted(1.0, true),
                kit.label(&words, true),
                kit.action("Open", opens).pressing(Press::new(format!("{MEMORY}{i}"))),
            ];
            Node::row(kit.px(10.0), Bias::CENTER, row)
        });
        labelled(kit, "What it remembers, read every time", rows.collect())
    }

    /// Each run of this conversation, traced: rounds, tools, time, tokens and cost, never what was said. None where none was.
    fn ran(&self, kit: &Kit) -> Option<Node> {
        let before = self.runs.len().saturating_sub(RUNS_SHOWN);
        let mut said: Vec<Node> =
            self.runs[before..].iter().map(|run| kit.words(&run_trace::run_words(run), false, false)).collect();
        if before > 0 {
            said.push(kit.words(&format!("{before} before these."), false, true));
        }
        let slowest = run_trace::slowest(&self.runs, SLOWEST);
        if !slowest.is_empty() {
            said.push(kit.words(&format!("Slowest tools: {}", slowest.join(" \u{b7} ")), false, true));
        }
        said.push(kit.words(KEPT, false, true));
        (!self.runs.is_empty()).then(|| labelled(kit, "Its runs since the app opened", said))
    }

    fn room(&self, kit: &Kit, ai: &AiState, s: &AiSession) -> Node {
        let (said, caret) = parts::written(self.writing.as_ref(), FOCUS, &self.focus);
        let field = kit.field_typed(said, Some("Make room"), "What a summary must keep (optional)", caret, None);
        let does = |words: &str, name: &str, off: bool, why: &str| {
            let style = ActionStyle { disabled: off, ..ActionStyle::default() };
            kit.action(words, style).pressing(Press::new(name).unless(off, Some(why)))
        };
        let busy = ai.running();
        let short = s.turns.len() <= LEAST;
        let results = s.turns.iter().any(neue_core::ai::chat::ChatTurn::is_tool_results);
        let cleared = usize::try_from(s.cleared_before).unwrap_or(0) >= s.turns.len();
        let why = if busy { "Answering" } else { "Too short to summarise yet" };
        let ways = vec![
            does("Compact now", COMPACT, busy || short, why),
            does("Clear old tool results", CLEAR, !results || cleared, "No tool results to clear"),
            does("Start fresh with a summary", FRESH, busy || s.turns.is_empty(), "Answering"),
        ];
        // On a phone they go on to a second line, or the last is cut to "Start f…".
        let ways = Node::flow(kit.px((tokens().grid.unit * 2) as f32), Along::Start, 0, ways);
        let about = "Compact summarises all but the last few exchanges. Clearing cuts old tool results short, which costs \
                     nothing. A fresh start keeps only a summary.";
        let parts = vec![
            field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(FOCUS))]),
            ways.outside(vec![kit.flush_start()]),
            kit.words(about, false, true),
        ];
        Node::column(0, Bias::START, parts)
    }
}

/// The memories every answer reads, by what they are called here.
fn memories(app: &App) -> Vec<(&'static str, MemoryKind, String)> {
    let path = |kind, id| format!("ai/{}", ai_memory::path(kind, id));
    let mut out = vec![
        ("About you", MemoryKind::User, path(MemoryKind::User, None)),
        ("Its own notes", MemoryKind::Agent, path(MemoryKind::Agent, None)),
    ];
    if let Some(deck) = &app.builder.deck_id {
        out.push(("Its notes on this deck", MemoryKind::Guide, path(MemoryKind::Guide, Some(deck))));
    }
    out
}

impl Dialog for Context {
    fn title(&self, app: &App) -> String {
        format!("What {} has cost", app.assistant())
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(format!("Neue takes nothing for {}, and cannot see your bill.", app.assistant()))
    }

    fn width(&self) -> f32 {
        620.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let ai = app.held::<AiState>()?;
        let Some(s) = ai.session() else { return Some(kit.words("No conversation yet.", false, false)) };
        let about = "Each time it answers it reads its instructions, the rules, what it remembers, its tools and this \
                     conversation. The model reads only so much at once; past most of it, the start of the conversation is \
                     summarised.";
        let reads =
            labelled(kit, "How much it reads", vec![Self::used(kit, app, ai, s), kit.words(about, false, true)]);
        let mut parts = vec![labelled(kit, "This conversation", vec![kit.words(&Self::cost(app, s), false, false)])];
        if !self.whole {
            let opens = ActionStyle { opens: true, ..ActionStyle::default() };
            let more = kit.action("How much it reads", opens).pressing(Press::new(WHOLE));
            parts.push(more.outside(vec![kit.flush_start()]));
            return Some(form(kit, parts));
        }
        parts.extend([reads, Self::fills(kit, app, s)]);
        let mut done = Vec::new();
        if s.summarized > 0 {
            let name = app.assistant();
            done.push(format!(
                "The first {} messages are summarised. {name} can still recall their words.",
                s.summarized
            ));
        }
        if s.carried_from.is_some() {
            done.push("This conversation carries on from an earlier one, with its summary.".into());
        }
        if s.cleared_before > 0 {
            done.push("Old tool results are sent cut short.".into());
        }
        if !done.is_empty() {
            parts.push(labelled(kit, "Already done", done.iter().map(|w| kit.words(w, false, false)).collect()));
        }
        parts.push(self.remembers(kit, app));
        if !owns(app) {
            parts.push(self.room(kit, ai, s));
        }
        let words = context_windows::words;
        let mut spent = format!("{} read \u{b7} {} written", words(s.usage.read()), words(s.usage.output));
        if s.usage.cache_read > 0 {
            spent.push_str(&format!(" \u{b7} {} from cache", words(s.usage.cache_read)));
        }
        if let Some(cost) = s.usage.cost_usd {
            spent.push_str(&format!(" \u{b7} about ${}", decimal(cost, 2)));
        }
        parts.push(labelled(
            kit,
            "Read and written in this conversation, in tokens",
            vec![kit.words(&spent, false, false)],
        ));
        parts.extend(self.ran(kit));
        Some(form(kit, parts))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        vec![kit.action("Done", primary).pressing(Press::new(DONE))]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        match name {
            DONE => return After::Closes,
            WHOLE => self.whole = true,
            FOCUS => self.writing = Some(Writing::new(FOCUS, &self.focus, false)),
            COMPACT => {
                let focus = Some(neue_core::kotlin::trim(&self.focus).to_string()).filter(|focus| !focus.is_empty());
                app.with(|ai: &mut AiState, app| ai.compacts_now(app, focus));
                return After::Closes;
            }
            FRESH => {
                app.with(|ai: &mut AiState, app| ai.starts_fresh(app));
                return After::Closes;
            }
            CLEAR => app.with(|ai: &mut AiState, app| ai.clear_results(app)),
            name if name.starts_with(MEMORY) => {
                let at = name[MEMORY.len()..].parse::<usize>().ok();
                let Some((.., path)) = at.and_then(|at| memories(app).into_iter().nth(at)) else { return After::Stays };
                super::hands::open_brain(app, path.strip_prefix("ai/").unwrap_or(&path));
                return After::Closes;
            }
            _ => {}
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
