//! `core/ai/Chat.kt`: the conversation with Ai in the app's own words, not any provider's, and how it is kept
//! (`ai/sessions/<id>.json`).
//!
//! **Append-only.** A turn once added is never edited: what changes goes in as a later [`Part::Context`].
//!
//! **No new part.** A part is a sealed class read by its `"type"`: a kind an older build does not know makes the whole
//! conversation unreadable to it, so the parts are the eight here and new facts ride on fields with defaults.
//!
//! Kept as `AiFiles` writes it in `:neue` ([`SESSION_JSON`]): unknown keys ignored, defaults written, except the two
//! `@EncodeDefault(NEVER)` fields ([`ChatTurn::by`], [`ToolResult::queued`]), which are left out when empty so an
//! older build reads the turn exactly as before. A tool result's pictures and a picture's bytes are `@Transient`:
//! never kept.
//!
//! Parity lane: `ai-session`.

use crate::json::{Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Typed};
use crate::{kotlinx_class, kotlinx_enum};

use super::check::fact_check::Check;
use super::{agent_loop, compaction, operator_words, queued};

/// `AiFiles.json` in `:neue`: `Json { ignoreUnknownKeys = true; encodeDefaults = true; prettyPrint = false }`, what a
/// conversation is read and written with.
pub const SESSION_JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

kotlinx_enum! {
    /// `Role`.
    pub enum Role {
        /// `USER`: the person, or the app answering for them.
        User = "USER",
        /// `ASSISTANT`: Ai.
        Assistant = "ASSISTANT",
    }
}

kotlinx_class! {
    /// `Part.Text`: words, the person's or Ai's.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Text {
        /// The words.
        "text" => pub text: String,
    }
}

kotlinx_class! {
    /// `Part.Context`: what the app is showing, written by the app into a user turn.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Context {
        /// What it shows.
        "text" => pub text: String,
    }
}

kotlinx_class! {
    /// `Part.ToolUse`: Ai asking the app to do something.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ToolUse {
        /// The call's id.
        "id" => pub id: String,
        /// The tool's name.
        "name" => pub name: String,
        /// Its input.
        "input" => pub input: Object,
        /// Keys the provider put on this call beyond the standard ones, sent back verbatim to [`Self::extra_from`]'s
        /// kind of provider alone (Gemini's thought signature).
        "extra" => pub extra: Option<Object> = None,
        /// The `WireDialect` that wrote [`Self::extra`].
        "extraFrom" => pub extra_from: String = String::new(),
    }
}

kotlinx_class! {
    /// What a tool result keeps: every property but its pictures.
    #[derive(Debug, Clone, PartialEq)]
    struct ToolResultFields {
        "id" => id: String,
        "name" => name: String,
        "content" => content: String,
        "isError" => is_error: bool = false,
        "summary" => summary: String = String::new(),
        "queued" never => queued: Vec<String> = Vec::new(),
    }
}

/// `Part.ToolResult`: what the app answered, in a user turn.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolResult {
    /// The call it answers.
    pub id: String,
    /// The tool's name.
    pub name: String,
    /// The tool's own answer, which the model reads.
    pub content: String,
    /// Whether it failed.
    pub is_error: bool,
    /// What the chat shows for it, in words.
    pub summary: String,
    /// Pictures the answer brings, never kept: the loop puts them in the same turn after every result.
    pub pictures: Vec<Image>,
    /// Words the person queued while Ai worked, read with this result; left out when empty.
    pub queued: Vec<String>,
}

impl ToolResult {
    /// `Part.ToolResult(id, name, content)`, its other properties at their defaults.
    #[must_use]
    pub fn new(id: &str, name: &str, content: &str) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            content: content.to_string(),
            is_error: false,
            summary: String::new(),
            pictures: Vec::new(),
            queued: Vec::new(),
        }
    }

    /// `sent`: what the model is sent for it, its content and then the person's queued words, each led.
    #[must_use]
    pub fn sent(&self) -> String {
        queued::appended(&self.content, &self.queued)
    }

    fn fields(&self) -> ToolResultFields {
        ToolResultFields {
            id: self.id.clone(),
            name: self.name.clone(),
            content: self.content.clone(),
            is_error: self.is_error,
            summary: self.summary.clone(),
            queued: self.queued.clone(),
        }
    }
}

impl Typed for ToolResult {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        let f = ToolResultFields::read(element, config)?;
        Ok(Self {
            id: f.id,
            name: f.name,
            content: f.content,
            is_error: f.is_error,
            summary: f.summary,
            pictures: Vec::new(),
            queued: f.queued,
        })
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        self.fields().write(config)
    }

    fn same(&self, other: &Self) -> bool {
        self.fields().same(&other.fields()) && self.pictures.len() == other.pictures.len()
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        ToolResultFields::samples(maker)
    }
}

kotlinx_class! {
    /// `Part.Activity`: a line of what happened, for the chat alone and never sent.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Activity {
        /// The tool.
        "name" => pub name: String,
        /// What it did.
        "summary" => pub summary: String,
        /// Whether it failed.
        "isError" => pub is_error: bool = false,
    }
}

kotlinx_class! {
    /// `Part.Opaque`: a provider's own blocks, kept byte for byte to be sent back exactly as they came.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Opaque {
        /// The provider whose backend alone reads [`Self::json`].
        "provider" => pub provider: String,
        /// Its blocks.
        "json" => pub json: String,
    }
}

kotlinx_class! {
    /// `Part.Reasoning`: what the model thought before answering, for the chat alone.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Reasoning {
        /// The thinking.
        "text" => pub text: String,
    }
}

kotlinx_class! {
    /// What a picture keeps: every property but its bytes.
    #[derive(Debug, Clone, PartialEq)]
    struct ImageFields {
        "file" => file: String,
        "mime" => mime: String,
        "width" => width: i32 = 0,
        "height" => height: i32 = 0,
    }
}

/// `Part.Image`: a picture the person showed Ai, its bytes in a file of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    /// Its file, relative to Ai's folder.
    pub file: String,
    /// Its type.
    pub mime: String,
    /// Its width.
    pub width: i32,
    /// Its height.
    pub height: i32,
    /// The picture in base64, put in just before a turn is sent and never kept.
    pub data: Option<String>,
}

impl Image {
    /// `Image.WEIGHT`: roughly what a picture costs a model's window, in characters (about 1,600 tokens).
    pub const WEIGHT: usize = 6_400;

    /// `missing`: a picture's description in words, for the wires that cannot send one.
    #[must_use]
    pub fn missing(&self) -> &'static str {
        "[A picture was attached here, but it could not be read.]"
    }

    fn fields(&self) -> ImageFields {
        ImageFields { file: self.file.clone(), mime: self.mime.clone(), width: self.width, height: self.height }
    }
}

impl Typed for Image {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        let f = ImageFields::read(element, config)?;
        Ok(Self { file: f.file, mime: f.mime, width: f.width, height: f.height, data: None })
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        self.fields().write(config)
    }

    fn same(&self, other: &Self) -> bool {
        self.fields().same(&other.fields()) && self.data == other.data
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        ImageFields::samples(maker)
    }
}

/// `Part`: one piece of a turn, read and written by its `"type"`.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// `text`.
    Text(Text),
    /// `context`.
    Context(Context),
    /// `tool_use`.
    ToolUse(ToolUse),
    /// `tool_result`.
    ToolResult(ToolResult),
    /// `activity`.
    Activity(Activity),
    /// `opaque`.
    Opaque(Opaque),
    /// `reasoning`.
    Reasoning(Reasoning),
    /// `image`.
    Image(Image),
}

impl Part {
    /// A text part.
    #[must_use]
    pub fn of_text(text: &str) -> Self {
        Self::Text(Text { text: text.to_string() })
    }

    /// A context part.
    #[must_use]
    pub fn of_context(text: &str) -> Self {
        Self::Context(Context { text: text.to_string() })
    }
}

impl Typed for Part {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        let (kind, rest, config) = &kotlinx::discriminated(element, config)?;
        match kind.as_str() {
            "text" => Text::read(rest, config).map(Self::Text),
            "context" => Context::read(rest, config).map(Self::Context),
            "tool_use" => ToolUse::read(rest, config).map(Self::ToolUse),
            "tool_result" => ToolResult::read(rest, config).map(Self::ToolResult),
            "activity" => Activity::read(rest, config).map(Self::Activity),
            "opaque" => Opaque::read(rest, config).map(Self::Opaque),
            "reasoning" => Reasoning::read(rest, config).map(Self::Reasoning),
            "image" => Image::read(rest, config).map(Self::Image),
            other => Err(Failure::new(format!("{other:?} is no subclass of Part"))),
        }
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        let (kind, written) = match self {
            Self::Text(p) => ("text", p.write(config)?),
            Self::Context(p) => ("context", p.write(config)?),
            Self::ToolUse(p) => ("tool_use", p.write(config)?),
            Self::ToolResult(p) => ("tool_result", p.write(config)?),
            Self::Activity(p) => ("activity", p.write(config)?),
            Self::Opaque(p) => ("opaque", p.write(config)?),
            Self::Reasoning(p) => ("reasoning", p.write(config)?),
            Self::Image(p) => ("image", p.write(config)?),
        };
        kotlinx::with_discriminator(kind, written, config)
    }

    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Text(a), Self::Text(b)) => a.same(b),
            (Self::Context(a), Self::Context(b)) => a.same(b),
            (Self::ToolUse(a), Self::ToolUse(b)) => a.same(b),
            (Self::ToolResult(a), Self::ToolResult(b)) => a.same(b),
            (Self::Activity(a), Self::Activity(b)) => a.same(b),
            (Self::Opaque(a), Self::Opaque(b)) => a.same(b),
            (Self::Reasoning(a), Self::Reasoning(b)) => a.same(b),
            (Self::Image(a), Self::Image(b)) => a.same(b),
            _ => false,
        }
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        crate::kotlinx_kinds!(
            maker,
            "text": Text,
            "context": Context,
            "tool_use": ToolUse,
            "tool_result": ToolResult,
            "activity": Activity,
            "opaque": Opaque,
            "reasoning": Reasoning,
            "image": Image,
        )
    }
}

kotlinx_class! {
    /// `ChatTurn`: one turn of the conversation.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ChatTurn {
        /// Who spoke.
        "role" => pub role: Role,
        /// What it holds.
        "parts" => pub parts: Vec<Part>,
        /// When it was added, epoch ms.
        "at" => pub at: i64 = 0,
        /// Which kind of OpenAI-compatible provider wrote it, when its own fields must go back to it (`WireDialect`).
        "wireFrom" => pub wire_from: String = String::new(),
        /// The reasoning the provider sent apart from the answer (`DeepSeek`'s), sent back to it alone.
        "reasoning" => pub reasoning: Option<String> = None,
        /// Keys the provider put on the message beyond the standard ones, sent back verbatim to it alone.
        "extra" => pub extra: Option<Object> = None,
        /// Who spoke a user turn when it was not the person ([`operator_words::BY`] for Claude at the desk); empty
        /// for the person, and left out when empty.
        "by" never => pub by: String = String::new(),
        /// A command-line app has begun on this message: its own conversation holds it, and it may have carried it out, so it is
        /// never sent to it again. Written only when so.
        "taken" never => pub taken: bool = false,
    }
}

impl ChatTurn {
    /// `ChatTurn(role, parts, at)`, the provider's fields and the speaker at their defaults.
    #[must_use]
    pub fn new(role: Role, parts: Vec<Part>, at: i64) -> Self {
        Self {
            role,
            parts,
            at,
            wire_from: String::new(),
            reasoning: None,
            extra: None,
            by: String::new(),
            taken: false,
        }
    }

    /// `ChatTurn.user(text, context, at, images)`.
    #[must_use]
    pub fn user(text: &str, context: Option<&str>, at: i64, images: Vec<Image>) -> Self {
        let mut parts = Vec::new();
        if let Some(context) = context.filter(|c| !kotlin::is_blank(c)) {
            parts.push(Part::of_context(context));
        }
        let none = images.is_empty();
        parts.extend(images.into_iter().map(Part::Image));
        if !kotlin::is_blank(text) || none {
            parts.push(Part::of_text(text));
        }
        Self::new(Role::User, parts, at)
    }

    /// `ChatTurn.assistant(text, at)`.
    #[must_use]
    pub fn assistant(text: &str, at: i64) -> Self {
        Self::new(Role::Assistant, vec![Part::of_text(text)], at)
    }

    /// `text`: the words of the turn, context and tool traffic left out.
    #[must_use]
    pub fn text(&self) -> String {
        self.parts
            .iter()
            .filter_map(|p| match p {
                Part::Text(t) => Some(t.text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    /// `images`.
    #[must_use]
    pub fn images(&self) -> Vec<&Image> {
        self.parts
            .iter()
            .filter_map(|p| match p {
                Part::Image(i) => Some(i),
                _ => None,
            })
            .collect()
    }

    /// `toolUses`.
    #[must_use]
    pub fn tool_uses(&self) -> Vec<&ToolUse> {
        self.parts
            .iter()
            .filter_map(|p| match p {
                Part::ToolUse(u) => Some(u),
                _ => None,
            })
            .collect()
    }

    /// `toolResults`.
    #[must_use]
    pub fn tool_results(&self) -> Vec<&ToolResult> {
        self.parts
            .iter()
            .filter_map(|p| match p {
                Part::ToolResult(r) => Some(r),
                _ => None,
            })
            .collect()
    }

    /// `isToolResults`: a turn of tool results and the pictures that came with them, the app answering, not the person
    /// speaking.
    #[must_use]
    pub fn is_tool_results(&self) -> bool {
        self.role == Role::User
            && self.parts.iter().any(|p| matches!(p, Part::ToolResult(_)))
            && self.parts.iter().all(|p| matches!(p, Part::ToolResult(_) | Part::Image(_)))
    }

    /// `personWords`: the person's own words in this turn, a message's and those they queued while Ai worked;
    /// never a turn another spoke ([`Self::by`]), never Claude's led words, never context, tools or Ai.
    #[must_use]
    pub fn person_words(&self) -> Vec<String> {
        if self.role != Role::User || !self.by.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for p in &self.parts {
            match p {
                Part::Text(t) => {
                    if !operator_words::is_led(&t.text) {
                        out.push(queued::of(p).unwrap_or(&t.text).to_string());
                    }
                }
                Part::ToolResult(r) => out.extend(r.queued.iter().cloned()),
                _ => {}
            }
        }
        out.retain(|w| !kotlin::is_blank(w));
        out
    }

    /// `personText`: [`Self::person_words`] as one text.
    #[must_use]
    pub fn person_text(&self) -> String {
        self.person_words().join("\n\n")
    }

    /// `hasQueued`: whether any of the person's words here were queued while Ai worked.
    #[must_use]
    pub fn has_queued(&self) -> bool {
        self.parts.iter().any(|p| matches!(p, Part::ToolResult(r) if !r.queued.is_empty()) || queued::of(p).is_some())
    }
}

kotlinx_class! {
    /// `Usage`: tokens spent, when the provider says.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct Usage {
        /// New tokens read.
        "input" => pub input: i64 = 0,
        /// Tokens written.
        "output" => pub output: i64 = 0,
        /// Tokens read from the cache.
        "cacheRead" => pub cache_read: i64 = 0,
        /// Tokens written to the cache.
        "cacheWrite" => pub cache_write: i64 = 0,
        /// What it cost, when the provider says.
        "costUsd" => pub cost_usd: Option<f64> = None,
        /// Of [`Self::read`], what Anthropic's advisor read: never in [`Self::window`].
        "advisorRead" => pub advisor_read: i64 = 0,
    }
}

impl Usage {
    /// `read`: what the model read, all told.
    #[must_use]
    pub fn read(&self) -> i64 {
        self.input.wrapping_add(self.cache_read).wrapping_add(self.cache_write)
    }

    /// `window`: how full the executor's own window is, the advisor's reading left out.
    #[must_use]
    pub fn window(&self) -> i64 {
        self.read().wrapping_sub(self.advisor_read)
    }

    /// `Usage.plus`.
    #[must_use]
    pub fn plus(&self, other: &Self) -> Self {
        Self {
            input: self.input.wrapping_add(other.input),
            output: self.output.wrapping_add(other.output),
            cache_read: self.cache_read.wrapping_add(other.cache_read),
            cache_write: self.cache_write.wrapping_add(other.cache_write),
            cost_usd: if self.cost_usd.is_none() && other.cost_usd.is_none() {
                None
            } else {
                Some(self.cost_usd.unwrap_or(0.0) + other.cost_usd.unwrap_or(0.0))
            },
            advisor_read: self.advisor_read.wrapping_add(other.advisor_read),
        }
    }
}

/// `StopReason`: why a model stopped talking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// `END`.
    End,
    /// `TOOL_USE`.
    ToolUse,
    /// `MAX_TOKENS`.
    MaxTokens,
    /// `REFUSAL`.
    Refusal,
    /// `CANCELLED`.
    Cancelled,
    /// `ERROR`.
    Error,
    /// `PAUSED`: the provider paused a long turn of its own tools and wants it sent back to carry on.
    Paused,
}

impl StopReason {
    /// The enum's name, as Kotlin's `name` gives it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::End => "END",
            Self::ToolUse => "TOOL_USE",
            Self::MaxTokens => "MAX_TOKENS",
            Self::Refusal => "REFUSAL",
            Self::Cancelled => "CANCELLED",
            Self::Error => "ERROR",
            Self::Paused => "PAUSED",
        }
    }
}

/// `AiSession.MODE_CHAT`.
pub const MODE_CHAT: &str = "chat";
/// `AiSession.MODE_TUNE`.
pub const MODE_TUNE: &str = "tune";
/// `AiSession.MODE_STUDY`.
pub const MODE_STUDY: &str = "study";
/// `AiSession.MODE_PRINCIPLES`: Fine Tuning from the card text and the rules alone.
pub const MODE_PRINCIPLES: &str = "principles";
/// `AiSession.MODE_PROFILE`: Learn About You.
pub const MODE_PROFILE: &str = "profile";
/// `AiSession.MODE_REFACTOR`: the deck's guide rewritten whole.
pub const MODE_REFACTOR: &str = "refactor";
/// `AiSession.MODE_WRITE`: writing the reader's guide.
pub const MODE_WRITE: &str = "write";
/// `AiSession.MODE_PRESENT`: Build with Ai on Present.
pub const MODE_PRESENT: &str = "present";
/// `AiSession.MODE_RESTYLE`: Restyle on Present.
pub const MODE_RESTYLE: &str = "restyle";
/// `AiSession.MODE_DUEL`: at the duel table.
pub const MODE_DUEL: &str = "duel";
/// `AiSession.MODE_WORLD`: in Ai World.
pub const MODE_WORLD: &str = "world";
/// `AiSession.MODE_SHOOTOUT`: one hand judged as Ai's own judge.
pub const MODE_SHOOTOUT: &str = "shootout";
/// `AiSession.MODE_RUBRIC`: Shootout's interview.
pub const MODE_RUBRIC: &str = "rubric";
/// `AiSession.MODE_EFFECTS`: writing effects as code.
pub const MODE_EFFECTS: &str = "effects";
/// `AiSession.MODE_COURSE`: a course study.
pub const MODE_COURSE: &str = "course";
/// `AiSession.MODE_SLEEP`: Sleep's Ai part.
pub const MODE_SLEEP: &str = "sleep";
/// `AiSession.MODE_MATCH`: one seat of an Ai vs Ai match.
pub const MODE_MATCH: &str = "ai-vs-ai";
/// `AiSession.SEAT_PREFIX`: the start of an Ai vs Ai or Lounge seat's conversation id.
pub const SEAT_PREFIX: &str = "seat-";
/// `AiSession.MODE_AGENT`: one agent of a crew.
pub const MODE_AGENT: &str = "agent";
/// `AiSession.MODE_SWARM`: a unit of a Heavy Swarm campaign.
pub const MODE_SWARM: &str = "swarm";
/// `AiSession.MODE_KEEPER`: Heavy Swarm's advisor.
pub const MODE_KEEPER: &str = "keeper";
/// `AiSession.MODE_PLANNER`: Heavy Swarm's planner.
pub const MODE_PLANNER: &str = "planner";
/// `AiSession.MODE_SEMINAR`: learning from a seminar.
pub const MODE_SEMINAR: &str = "seminar";
/// `AiSession.CLEARED`: what an old tool result is cut to once the person clears them.
pub const CLEARED: usize = 200;
/// `AiSession.WORLD_MODES`: the modes that work in Ai World.
pub const WORLD_MODES: &[&str] = &[MODE_WORLD, MODE_EFFECTS];
/// `AiSession.DECK_MODES`: the modes that are Fine Tuning of a deck.
pub const DECK_MODES: &[&str] = &[MODE_TUNE, MODE_STUDY, MODE_PRINCIPLES, MODE_SEMINAR];

kotlinx_class! {
    /// `AiSession`: one conversation with Ai, as it is kept.
    #[derive(Debug, Clone, PartialEq)]
    pub struct AiSession {
        /// Its id.
        "id" => pub id: String,
        /// Its title.
        "title" => pub title: String = String::new(),
        /// When it began.
        "createdAt" => pub created_at: i64 = 0,
        /// When it last changed.
        "updatedAt" => pub updated_at: i64 = 0,
        /// The connection it was held on, by id.
        "connection" => pub connection: Option<String> = None,
        /// The instructions it was started with, frozen.
        "system" => pub system: String = String::new(),
        /// Its turns.
        "turns" => pub turns: Vec<ChatTurn> = Vec::new(),
        /// A CLI's session id, to carry on where it left off.
        "resume" => pub resume: Option<String> = None,
        /// The memory scope whose notes it has been given.
        "scopeShown" => pub scope_shown: Option<String> = None,
        /// Its mode.
        "mode" => pub mode: String = MODE_CHAT.to_string(),
        /// What it spent.
        "usage" => pub usage: Usage = Usage::default(),
        /// How many turns the reflection has read.
        "reflected" => pub reflected: i32 = 0,
        /// The first [`Self::summarized`] turns in a model's summary.
        "summary" => pub summary: String = String::new(),
        /// How many turns [`Self::summary`] stands for.
        "summarized" => pub summarized: i32 = 0,
        /// The deck whose guide it has been given.
        "guideShown" => pub guide_shown: Option<String> = None,
        /// The voice it was last given.
        "voiceShown" => pub voice_shown: Option<String> = None,
        /// How many tokens the model read in the last round.
        "context" => pub context: i64 = 0,
        /// Tool results in the turns before this one are sent cut short.
        "clearedBefore" => pub cleared_before: i32 = 0,
        /// The conversation it carries on from.
        "carriedFrom" => pub carried_from: Option<String> = None,
        /// Answers checked against the card text.
        "checks" => pub checks: Vec<Check> = Vec::new(),
        /// The deck a Fine Tuning conversation is about.
        "deckId" => pub deck_id: Option<String> = None,
        /// That deck's name.
        "deckName" => pub deck_name: Option<String> = None,
        /// The matchup's opponent deck.
        "againstId" => pub against_id: Option<String> = None,
        /// That deck's name.
        "againstName" => pub against_name: Option<String> = None,
        /// The advisor model offered with its first request.
        "advisor" => pub advisor: Option<String> = None,
    }
}

impl AiSession {
    /// A conversation with `id` and every other property at its default.
    #[must_use]
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            title: String::new(),
            created_at: 0,
            updated_at: 0,
            connection: None,
            system: String::new(),
            turns: Vec::new(),
            resume: None,
            scope_shown: None,
            mode: MODE_CHAT.to_string(),
            usage: Usage::default(),
            reflected: 0,
            summary: String::new(),
            summarized: 0,
            guide_shown: None,
            voice_shown: None,
            context: 0,
            cleared_before: 0,
            carried_from: None,
            checks: Vec::new(),
            deck_id: None,
            deck_name: None,
            against_id: None,
            against_name: None,
            advisor: None,
        }
    }

    /// `pinsGuide`: writing and refactoring follow the selected guide across deck switches.
    #[must_use]
    pub fn pins_guide(&self) -> bool {
        self.deck_id.is_some()
            && (DECK_MODES.contains(&self.mode.as_str()) || self.mode == MODE_WRITE || self.mode == MODE_REFACTOR)
    }

    /// `sent`: what the model is sent, the summary in front of the turns after it, or every turn; the results of
    /// tools before [`Self::cleared_before`] cut short.
    ///
    /// Every call in it is answered: one the app closed under has no result, and a provider refuses the whole conversation for it.
    #[must_use]
    pub fn sent(&self) -> Vec<ChatTurn> {
        answered(self.shortened())
    }

    fn shortened(&self) -> Vec<ChatTurn> {
        let cleared = if self.cleared_before > 0 {
            let keep = i64::try_from(self.turns.len()).unwrap_or(i64::MAX) - i64::from(self.cleared_before);
            compaction::prune(&self.turns, usize::try_from(keep.max(0)).unwrap_or(0), CLEARED)
        } else {
            self.turns.clone()
        };
        if kotlin::is_blank(&self.summary) {
            return cleared;
        }
        if self.summarized <= 0 && self.carried_from.is_none() {
            return cleared;
        }
        let skip = usize::try_from(self.summarized.max(0)).unwrap_or(0);
        let Some(first) = cleared.get(skip) else { return cleared };
        let note = Part::of_context(&if self.summarized > 0 {
            format!(
                "Summary of the conversation before this message (the earlier turns were shortened to fit):\n{}",
                self.summary
            )
        } else {
            format!("Summary of an earlier conversation this one carries on from:\n{}", self.summary)
        });
        let mut head = first.clone();
        head.parts.insert(0, note);
        let mut out = vec![head];
        out.extend(cleared.iter().skip(skip + 1).cloned());
        out
    }

    /// `unreflected`: the person's messages the reflection has not read yet.
    #[must_use]
    pub fn unreflected(&self) -> usize {
        let from = usize::try_from(self.reflected).unwrap_or(0);
        self.turns.iter().skip(from).filter(|t| t.role == Role::User && !t.is_tool_results()).count()
    }

    /// `titled()`: a title from the first thing the person said, when it has none.
    #[must_use]
    pub fn titled(&self) -> Self {
        if !kotlin::is_blank(&self.title) {
            return self.clone();
        }
        let title = self
            .turns
            .iter()
            .find(|t| t.role == Role::User && !t.is_tool_results())
            .and_then(|first| {
                let text = first.text();
                let line = kotlin::lines(&text).first().map(|l| super::take(l, 60));
                line.map(|l| kotlin::trim(&l).to_string())
                    .filter(|l| !l.is_empty())
                    .or_else(|| (!first.images().is_empty()).then(|| "A picture".to_string()))
            })
            .unwrap_or_default();
        Self { title, ..self.clone() }
    }
}

/// `AiSession.isSeatText(text)`: whether a stored conversation's text is a seat's, by its mode whatever its id.
#[must_use]
pub fn is_seat_text(text: &str) -> bool {
    // `"mode"\s*:\s*"ai-vs-ai"`, `\s` being Java's ASCII white space.
    let space = |b: u8| matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r');
    let bytes = text.as_bytes();
    let key = b"\"mode\"";
    let value = b"\"ai-vs-ai\"";
    let mut from = 0;
    while let Some(at) = bytes.get(from..).and_then(|rest| find(rest, key)) {
        let mut i = from + at + key.len();
        while bytes.get(i).is_some_and(|b| space(*b)) {
            i += 1;
        }
        if bytes.get(i) == Some(&b':') {
            i += 1;
            while bytes.get(i).is_some_and(|b| space(*b)) {
                i += 1;
            }
            if bytes.get(i..).is_some_and(|rest| rest.starts_with(value)) {
                return true;
            }
        }
        from += at + 1;
    }
    false
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// `answered(turns)`: `turns` with a result for each call that never got one, as interrupted, right after the turn that made it.
/// A call's answer is looked for in the next turn alone: a provider may give a later call an id it used before.
fn answered(turns: Vec<ChatTurn>) -> Vec<ChatTurn> {
    let mut out: Vec<ChatTurn> = Vec::with_capacity(turns.len());
    let mut turns = turns.into_iter().peekable();
    while let Some(turn) = turns.next() {
        let calls = if turn.role == Role::Assistant { turn.tool_uses() } else { Vec::new() };
        let next = turns.peek().map(ChatTurn::tool_results).unwrap_or_default();
        let open = calls.into_iter().filter(|call| !next.iter().any(|r| r.id == call.id));
        let mut missing: Vec<Part> =
            open.map(|call| Part::ToolResult(agent_loop::unanswered(call, None, true, false))).collect();
        let joins = !next.is_empty();
        out.push(turn);
        if missing.is_empty() {
            continue;
        }
        let mut results =
            if joins { turns.next() } else { None }.unwrap_or_else(|| ChatTurn::new(Role::User, Vec::new(), 0));
        missing.append(&mut results.parts);
        results.parts = missing;
        out.push(results);
    }
    out
}

/// `AiSession.readableByAi(s)`: whether Ai may read `s` back, never a seat's by its mode or its id.
#[must_use]
pub fn readable_by_ai(s: &AiSession) -> bool {
    s.mode != MODE_MATCH && !s.id.starts_with(SEAT_PREFIX)
}
