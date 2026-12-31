//! Thoughts (`apps/ThoughtsApp.kt`, `docs/world/DESKTOP.md` §3, §6.5): the conversation held here as one stream. What the
//! person asked, what Ai reasoned (folded, opened by a press), what it said and what it did, each of these a line that leads
//! to what it made; all of it, its words or its actions. At its foot, a line to ask on.

use std::collections::HashMap;

use neue_core::ai::chat::{ChatTurn, Part, Role as Speaker, ToolResult};
use neue_core::ai::text::chat_follow::ChatFollow;
use neue_core::ai::tool_spec;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::world_address::WorldAddress;
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::World;
use super::lazy::{AT_ONCE, List};
use super::view::View;
use crate::shell::{App, Drawn};
use crate::world::{Talk, Worlds};

/// What everything pressed in it begins with.
pub(super) const THOUGHT: &str = "world:thought:";
/// `<place>`: all of it, its words, its actions.
const FILTER: &str = "world:thought:filter:";
const NEW_TOPIC: &str = "world:thought:new";
/// `<row>`, or `live`.
const FOLD: &str = "world:thought:fold:";
/// `<row>:<the call's id>`.
const GO: &str = "world:thought:go:";
/// The line to ask on.
pub(super) const ASK_HERE: &str = "world:field:thoughts";
/// What the box its rows scroll in is called.
pub(super) const SCROLL: &str = "scroll:world:thoughts";

/// How many lines of a question, of a folded thought and of an action are in sight.
const ASKED: usize = 6;
const FOLDED: usize = 2;
const DID: usize = 3;
/// How tall a finger's line of words that is pressed is, dp (`TouchMetrics.LINK`).
const LINK: f32 = 32.0;

/// `ThoughtsFilter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
enum Filter {
    #[default]
    All,
    Words,
    Actions,
}

const FILTERS: [(Filter, &str); 3] = [(Filter::All, "All"), (Filter::Words, "Words"), (Filter::Actions, "Actions")];

/// `Goes`: where an action's row leads.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Goes {
    Page(String),
    App(AppRef),
    File(String),
}

/// `Thought`: a row of the stream.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Thought<'t> {
    Asked(String),
    Reasoned(&'t str),
    Said(String),
    Did { id: &'t str, words: String, failed: bool, goes: Option<Goes> },
}

/// What the window holds of its own while it is open.
#[derive(Default)]
pub(super) struct Stream {
    filter: Filter,
    /// The thoughts opened or folded by hand, or read as they came: by their first words, in the conversation of this id.
    opened: HashMap<String, bool>,
    of: Option<String>,
}

/// `action(r, input)`: what a tool did, in words, and where that leads.
fn action<'t>(r: &'t ToolResult, input: Option<&Object>) -> Thought<'t> {
    let words = if kotlin::is_blank(&r.summary) { r.name.replace('_', " ") } else { r.summary.clone() };
    let said = |key: &str| input.and_then(|input| tool_spec::string(input, key)).map(str::to_string);
    let terminal = || Goes::App(BuiltInApp::Terminal.app());
    let goes = match r.name.as_str() {
        "world_write" | "world_read" => said("path").map(Goes::File),
        "world_run" => Some(said("path").map_or_else(terminal, Goes::File)),
        "world_tool" => Some(terminal()),
        "world_show" => said("id").map(|id| Goes::Page(WorldAddress::Board(id).format())),
        "world_app" => said("slug").map(|slug| Goes::App(AppRef::Made(slug))),
        "world_open" => said("address").map(Goes::Page),
        _ => None,
    };
    Thought::Did { id: &r.id, words, failed: r.is_error, goes }
}

/// `thoughts(turns, filter)`: the stream, each call matched to what came of it.
fn thoughts(turns: &[ChatTurn], filter: Filter) -> Vec<Thought<'_>> {
    let calls: HashMap<&str, &Object> =
        turns.iter().flat_map(|turn| turn.tool_uses()).map(|call| (call.id.as_str(), &call.input)).collect();
    let mut all = Vec::new();
    for turn in turns {
        if turn.role == Speaker::User && turn.is_tool_results() {
            all.extend(turn.tool_results().into_iter().map(|r| action(r, calls.get(r.id.as_str()).copied())));
            // What the person sent while it worked, read with these.
            all.extend(turn.person_words().into_iter().map(Thought::Asked));
        } else if turn.role == Speaker::User {
            all.extend(Some(turn.person_text()).filter(|said| !kotlin::is_blank(said)).map(Thought::Asked));
        } else {
            all.extend(turn.parts.iter().filter_map(|part| match part {
                Part::Reasoning(thought) => Some(Thought::Reasoned(&thought.text)),
                _ => None,
            }));
            all.extend(Some(turn.text()).filter(|said| !kotlin::is_blank(said)).map(Thought::Said));
        }
    }
    all.retain(|thought| match filter {
        Filter::All => true,
        Filter::Words => matches!(thought, Thought::Asked(_) | Thought::Said(_)),
        Filter::Actions => matches!(thought, Thought::Did { .. }),
    });
    all
}

/// What a thought is known by: its first two hundred letters.
fn key(text: &str) -> String {
    kotlin::trim(text).chars().take(200).collect()
}

/// `DeskApps.summary`'s: the first line of the last thing said.
pub(super) fn summary(talk: &Talk) -> String {
    let turns = talk.session.iter().flat_map(|s| s.turns.iter().rev());
    let said = turns.map(ChatTurn::text).find(|said| !kotlin::is_blank(said)).unwrap_or_default();
    kotlin::lines(&said).first().copied().unwrap_or_default().chars().take(80).collect()
}

impl View<'_> {
    /// `ThoughtsApp`.
    pub(super) fn thoughts(&self, (width, height): (i32, i32)) -> Node {
        let (kit, talk) = (self.kit, &self.worlds.talk);
        let pad = self.px(16.0);
        if !self.ai() {
            let words = kit.words(
                "Ai is off. Turn it on in Settings \u{203a} Assistant \u{203a} Connections to watch it think here.",
                false,
                true,
            );
            return Node::stack((Bias::START, Bias::START), vec![words]).with(Modifier::Padding(pad, pad, pad, pad));
        }
        let (session, filter) = (talk.here(), self.page.stream.filter);
        let rows = thoughts(session.map_or(&[], |s| s.turns.as_slice()), filter);
        // As wide as 72 letters of prose, in the middle of a window wider than that.
        let column = self.reading() + self.px(32.0);
        let across = column.min(width - 2 * pad).max(0);
        let foot = self.ask_here(column.min(width));
        let foot = Node::stack((Bias::CENTER, Bias::START), vec![foot])
            .outside(vec![Modifier::Width(width), Modifier::Padding(0, self.px(tokens().grid.line as f32), 0, 0)]);
        let foot_box =
            neue_kit::layout::measure(&foot, neue_kit::layout::Constraints::up_to(width, neue_kit::layout::INFINITY));
        let bar = self.px(40.0);
        let room = (height - bar - foot_box.bounds.height).max(0);
        let mut layers = Vec::new();
        if rows.is_empty() && !talk.live() {
            let words = if session.is_none() {
                let ai = crate::pages::duel::ai_name(self.app);
                format!(
                    "Nothing yet. Ask {ai} below: what it reasons, does and says while it works here is written in this \
                     stream as it happens."
                )
            } else {
                let of = FILTERS.iter().find(|(f, _)| *f == filter).map_or("", |(_, words)| words);
                format!("Nothing to show under {of}.")
            };
            layers.push(kit.words(&words, false, true).with(Modifier::Padding(pad, pad, pad, pad)));
        }
        let mut now = self.arriving(talk, filter, across);
        let many = rows.len() + usize::from(now.is_some());
        let list = List {
            name: SCROLL,
            size: (width, room),
            pad: (pad, pad, (width - across) / 2),
            many,
            at: self.app.scrolled(SCROLL),
            at_once: AT_ONCE,
            gone: 0,
            loose: rows.len() < many,
        };
        let mut opened: Vec<_> = self.page.stream.opened.iter().collect();
        opened.sort();
        let how = &self.app.settings().ai.show_reasoning;
        let of = (session.map(|s| s.id.as_str()), filter, opened, how, kit.sp(Role::Text).to_bits());
        let gap = self.px(10.0);
        layers.push(self.page.lazy.column(
            &list,
            of,
            |_| self.px(60.0),
            |i| {
                let row = rows
                    .get(i)
                    .map_or_else(|| now.take().unwrap_or_else(Node::space), |row| self.thought(i, row, across));
                let over = if i == 0 { 0 } else { gap };
                row.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, over, 0, 0)])
            },
        ));
        let stream = Node::stack((Bias::START, Bias::START), layers)
            .outside(vec![Modifier::Width(width), Modifier::Height(room)]);
        Node::column(0, Bias::START, vec![self.thoughts_bar((width, bar)), stream, foot])
    }

    fn thoughts_bar(&self, (width, high): (i32, i32)) -> Node {
        let talk = &self.worlds.talk;
        let one = |(i, (filter, words)): (usize, &(Filter, &str))| {
            let on = *filter == self.page.stream.filter;
            self.kit.chosen_word(words, on, on).pressing(Press::new(format!("{FILTER}{i}")))
        };
        let choice = self.kit.across(0, FILTERS.iter().enumerate().map(one).collect());
        let mut row = vec![choice, Node::space().weighted(1.0, true)];
        if talk.here().is_some() && !talk.running {
            row.push(self.act("New topic", ActionStyle::default(), Press::new(NEW_TOPIC)));
        }
        let pad = self.px(4.0);
        Node::row(self.px(8.0), Bias::CENTER, row).outside(vec![
            Modifier::Width(width),
            Modifier::Height(high),
            Modifier::Padding(pad, 0, pad, 0),
        ])
    }

    /// What is on its way while it works: the thought it is in, what it did since its last turn, and what it is saying.
    fn arriving(&self, talk: &Talk, filter: Filter, width: i32) -> Option<Node> {
        if !talk.live() {
            return None;
        }
        let mut now = Vec::new();
        if filter != Filter::Actions && !kotlin::is_blank(&talk.reasoning) {
            now.push(self.reasoning(&talk.reasoning, "live", true));
        }
        if filter != Filter::Words {
            now.extend(talk.activity.iter().map(|(words, failed)| self.did(words, *failed, None)));
        }
        if filter != Filter::Actions && !talk.streaming.is_empty() {
            now.push(self.reply(&talk.streaming, width));
        }
        (!now.is_empty()).then(|| Node::column(self.px(10.0), Bias::START, now))
    }

    fn thought(&self, i: usize, row: &Thought<'_>, width: i32) -> Node {
        let kit = self.kit;
        match row {
            Thought::Asked(words) => {
                let you = kit.label("You", true).outside(vec![Modifier::Padding(0, self.px(2.0), 0, 0)]);
                let words = kit.nu_text(words, Role::Text, kit.colors.ink, Some(ASKED), TextAlign::Left);
                Node::row(self.px(8.0), Bias::START, vec![you, words])
            }
            Thought::Reasoned(text) => self.reasoning(text, &i.to_string(), false),
            Thought::Said(text) => self.reply(text, width),
            Thought::Did { id, words, failed, goes } => {
                self.did(words, *failed, goes.as_ref().map(|_| format!("{GO}{i}:{id}")))
            }
        }
    }

    /// `ReplyView`: its name, then what it says.
    fn reply(&self, text: &str, width: i32) -> Node {
        let name = crate::ai::marked(self.kit, self.app, 14.0, false);
        let said = self.markdown(text, width);
        Node::column(self.px((tokens().grid.unit * 2) as f32), Bias::START, vec![name, said])
    }

    /// Whether a thought is open: as a hand left it, else as the settings have it, and always as it comes.
    fn unfolded(&self, text: &str, live: bool) -> bool {
        self.page.stream.unfolded(self.app, text, live)
    }

    /// `ReasoningView`: what it thought, its first lines alone until it is opened.
    fn reasoning(&self, text: &str, at: &str, live: bool) -> Node {
        let kit = self.kit;
        if self.app.settings().ai.show_reasoning == "hidden" {
            return Node::space();
        }
        let open = self.unfolded(text, live);
        let head = vec![
            kit.label(if live { "Thinking" } else { "How it thought" }, true),
            kit.label(if open { "\u{2212}" } else { "+" }, true),
        ];
        let press = Press::new(format!("{FOLD}{at}")).caption(if open { "Fold" } else { "Read" });
        let mut how = vec![Modifier::Press(press)];
        if self.finger() {
            how.push(Modifier::HeightIn(self.px(LINK), neue_kit::layout::INFINITY));
        }
        let head = Node::row(self.px(6.0), Bias::CENTER, head).outside(how);
        let text = kotlin::trim(text);
        let words = if open {
            kit.words(text, false, true)
        } else {
            let first = kotlin::lines(text).into_iter().filter(|line| !kotlin::is_blank(line)).take(FOLDED);
            let first = first.collect::<Vec<_>>().join("\n");
            kit.nu_text(&first, Role::Text, kit.colors.quiet, Some(FOLDED), TextAlign::Left)
        };
        let aside = self.px(tokens().grid.gutter as f32);
        Node::column(self.px(4.0), Bias::START, vec![head, words])
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(aside, 0, 0, 0)])
    }

    /// `DidRow`: what it did, quiet, and in ink when that failed; pressed, what it made is opened.
    fn did(&self, words: &str, failed: bool, press: Option<String>) -> Node {
        let kit = self.kit;
        let words = if press.is_some() { format!("{words} \u{2192}") } else { words.to_string() };
        let ink = if failed { kit.colors.ink } else { kit.colors.quiet };
        let down = self.px(2.0);
        let mut how = vec![Modifier::FillMaxWidth];
        how.extend(press.map(|name| Modifier::Press(Press::new(name).caption("Open"))));
        how.push(Modifier::Padding(0, down, 0, down));
        kit.nu_text(&words, Role::Text, ink, Some(DID), TextAlign::Left).outside(how)
    }

    /// `AskLine`: the line under the stream. A conversation that is under way is written to on the panel's own (R7.8b).
    fn ask_here(&self, width: i32) -> Node {
        let ai = crate::pages::duel::ai_name(self.app);
        let blank = kotlin::is_blank(self.page.drafts.get(ASK_HERE).map_or("", String::as_str));
        let press = Press::new(format!("{}{ASK_HERE}", super::ASK)).unless(blank, Some("Type a question first"));
        let style = ActionStyle { primary: true, disabled: blank, ..ActionStyle::default() };
        let row = vec![
            self.mark(16.0),
            self.field(ASK_HERE, None, &format!("Ask {ai} to find something out here")).weighted(1.0, true),
            self.act("Ask", style, press),
        ];
        let pad = self.px(12.0);
        Node::row(self.px(8.0), Bias::CENTER, row)
            .outside(vec![Modifier::Width(width), Modifier::Padding(pad, pad, pad, pad)])
    }
}

impl Stream {
    fn unfolded(&self, app: &App, text: &str, live: bool) -> bool {
        self.opened.get(&key(text)).copied().unwrap_or(live || app.settings().ai.show_reasoning == "open")
    }
}

impl World {
    /// Something in Thoughts was pressed.
    pub(super) fn pressed_thought(&mut self, app: &mut App, w: &mut Worlds, name: &str) {
        let of = |prefix: &str| name.strip_prefix(prefix);
        w.desk.touched();
        let turns = w.talk.here().map_or(&[][..], |s| s.turns.as_slice());
        let rows = thoughts(turns, self.stream.filter);
        if name == NEW_TOPIC {
            match &mut w.ai {
                Some(ai) => ai.new_topic(),
                None => super::asks(app),
            }
        } else if let Some((filter, _)) = of(FILTER).and_then(|i| FILTERS.get(i.parse::<usize>().ok()?)) {
            self.stream.filter = *filter;
        } else if let Some(at) = of(FOLD) {
            let row = at.parse::<usize>().ok().and_then(|i| rows.get(i));
            let (text, live) = match row {
                Some(Thought::Reasoned(text)) => (*text, false),
                None if at == "live" => (w.talk.reasoning.as_str(), true),
                _ => return,
            };
            let open = self.stream.unfolded(app, text, live);
            self.stream.opened.insert(key(text), !open);
        } else if let Some((i, call)) = of(GO).and_then(|at| at.split_once(':')) {
            let row = i.parse::<usize>().ok().and_then(|i| rows.into_iter().nth(i));
            let Some(Thought::Did { id, goes: Some(goes), .. }) = row else { return };
            if id != call {
                return;
            }
            match goes {
                Goes::Page(address) => w.browse_there(&address),
                Goes::App(app) => w.desk.open(&app),
                Goes::File(path) => {
                    w.save_editor(app);
                    w.show_file(Some(path));
                    w.desk.open(&BuiltInApp::Editor.app());
                }
            }
        }
    }

    /// Another conversation is read afresh, and a thought read as it came stays open. Whether what is drawn is another.
    pub(super) fn settles_thoughts(&mut self, app: &mut App, w: &Worlds) -> bool {
        let mut changed = false;
        let id = w.talk.here().map(|s| s.id.clone());
        if self.stream.of != id {
            self.stream.of = id;
            changed = !self.stream.opened.is_empty();
            self.stream.opened = HashMap::new();
        }
        if w.talk.live() && !kotlin::is_blank(&w.talk.reasoning) {
            self.stream.opened.entry(key(&w.talk.reasoning)).or_insert(true);
        }
        let by = self.lazy.moved(SCROLL);
        if by != 0 {
            *app.scrolls.entry(SCROLL.into()).or_insert(0.0) += by as f32;
        }
        changed || by != 0
    }

    /// How far down the stream goes, as `FollowEnd` counts it.
    pub(super) fn tail(&self, w: &Worlds) -> (Option<String>, usize) {
        let (talk, filter) = (&w.talk, self.stream.filter);
        let rows = thoughts(talk.here().map_or(&[], |s| s.turns.as_slice()), filter).len();
        let coming = talk.activity.len() + kotlin::length(&talk.reasoning) / 200 + kotlin::length(&talk.streaming) / 80;
        (talk.here().map(|s| s.id.clone()), rows + if talk.live() { coming } else { 0 })
    }
}

/// `FollowEnd`: a list kept at its end as it grows, only while its reader is there.
pub(super) struct FollowEnd {
    follow: ChatFollow,
    /// What it showed when it last did: of what, and how much.
    shown: Option<(Option<String>, usize)>,
    /// Where it was left, and how far down it went then.
    ends: f32,
    most: f32,
    /// It opens at its end, as the Terminal does; Thoughts is read from its top.
    from_end: bool,
    /// It was sent on to its new end before it was laid out.
    ahead: bool,
}

impl Default for FollowEnd {
    fn default() -> Self {
        FollowEnd { follow: ChatFollow::new(true), shown: None, ends: 0.0, most: 0.0, from_end: false, ahead: false }
    }
}

impl FollowEnd {
    /// One that opens at its end.
    pub fn from_end() -> Self {
        FollowEnd { from_end: true, ..FollowEnd::default() }
    }

    /// Before the list called `list` is laid out showing `now`: a reader at its end is laid out at the new one, for
    /// [`FollowEnd::keep`] to find there.
    pub fn ahead(&mut self, app: &mut App, list: &str, now: &(Option<String>, usize)) {
        let at = app.scrolls.get(list).copied().unwrap_or(0.0);
        let same = self.shown.as_ref().is_some_and(|was| was.0 == now.0 && was.1 != now.1);
        if same && now.1 > 0 && (at - self.ends).abs() < 1.0 && self.follow.should_follow(false) {
            app.scrolls.insert(list.into(), super::THE_END);
            self.ahead = true;
        }
    }

    /// The list called `list`, which shows `now`. Whether it moved.
    pub fn keep(&mut self, app: &mut App, drawn: &Drawn<'_>, list: &str, now: (Option<String>, usize)) -> bool {
        let ahead = std::mem::take(&mut self.ahead);
        let Some((stands, most)) = drawn.placed.scroll(list) else {
            if ahead {
                app.scrolls.remove(list);
            }
            self.shown = None;
            return false;
        };
        if ahead {
            app.scrolls.insert(list.into(), stands as f32);
            self.ends = stands as f32;
        }
        let (most, at) = (most as f32, app.scrolls.get(list).copied().unwrap_or(0.0));
        if self.shown.is_none() && self.from_end {
            self.follow = ChatFollow::new(true);
        } else if self.shown.is_none() {
            // As its window opens it is read from its top, and followed only when there is no more of it than that.
            self.follow.reader_scrolled(most <= at);
            self.shown = Some(now.clone());
        } else if self.shown.as_ref().is_some_and(|(of, _)| *of != now.0) {
            self.follow = ChatFollow::new(true);
        } else if (at - self.ends).abs() >= 1.0 {
            // Where its reader went, they went before it grew.
            self.follow.reader_scrolled(at >= self.most.min(most) - 1.0);
        }
        (self.ends, self.most) = (at, most);
        if self.shown.as_ref() == Some(&now) {
            return false;
        }
        let follows = now.1 > 0 && self.follow.should_follow(false);
        self.shown = Some(now);
        if !follows {
            return false;
        }
        self.ends = most;
        super::scrolled_to(app, list, at, most)
    }
}
