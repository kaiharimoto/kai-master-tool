//! The conversation drawn (`AiChat.kt`'s `Transcript` and what stands in it): only the rows on show are laid out, from the one
//! at the top of the box or, while the reader stands at the end, back from the last.

use crate::effects;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use neue_core::ai::chat::AiSession;
use neue_core::ai::check::fact_check::{Check, Claim, OPINION, Verdict};
use neue_core::ai::proposals::proposals::{self, APPLIED, DECLINED, OPEN, Proposal, ProposalOp};
use neue_core::ai::providers::providers;
use neue_core::ai::unanswered;
use neue_core::ai::wire::own_server;
use neue_core::duel::effects::fx_asks::{self, FxAsk, FxOffer};
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::answer::{Sheet, opens};
use super::crews::block::{Block, REPORTS_WAIT};
use super::directory::file;
use super::face;
use super::proposed::No;
use super::rows::{Entry, Reply, Who, check_line};
use super::run::Asked;
use super::state::{AiState, Ask, Place, Writing};
use crate::edits::TAKEN_BACK;
use crate::shell::{App, choosing};
use crate::{ai_face, assistant, chessy, sync};

/// The box the conversation scrolls in.
pub const SCROLL: &str = "scroll:ai";
/// The box a conversation with nothing in it greets in.
pub const GREETS: &str = "scroll:ai:greeting";
/// What a press on a thought begins with, then its row; the one arriving is `live`.
pub(super) const THOUGHT: &str = "ai:thought:";
/// What a press on a check or a summary begins with, then its row.
pub(super) const OPENS: &str = "ai:opens:";
/// What the Undo beside a change to the deck begins with, then its row.
pub(super) const UNDO: &str = "ai:undo:";
/// Why a change cannot be taken back once its deck was closed, or fifty steps later; or one that left the deck as it was.
const LET_GO: &str = "This is no longer in the deck's History";
pub(super) const YES: &str = "ai:yes";
pub(super) const NO: &str = "ai:no";
/// All that a card was given on show, or what fits again.
pub(super) const WHOLE: &str = "ai:ask-whole";
/// Why a question takes no answer yet.
const JUST_CAME: &str = "This question has just come up: read it first";
/// What an answer to choose begins with, then its place.
pub(super) const OPTION: &str = "ai:option:";
pub(super) const OWN: &str = "ai:own";
pub(super) const ANSWER: &str = "ai:answer";
pub(super) const FIX: &str = "ai:fix";
/// The question the app ended on asked again, or the answer it ended in gone on with.
pub(super) const ASK_AGAIN: &str = "ai:ask-again";
/// Where a model of the person's own is now, asked for anew under the failure to reach it.
pub(super) const ADDRESS: &str = "ai:address";
/// What something to ask first begins with, then its place.
pub(super) const IDEA: &str = "ai:idea:";
pub(super) const DEMO: &str = "ai:demo";
/// What a proposal's Apply and Not now begin with, then its row.
pub(super) const APPLY: &str = "ai:apply:";
/// The words of one of the conversation's rows, which may be chosen: by the conversation and the row.
pub const WORDS: &str = "ai:words:";
pub(super) const DECLINE: &str = "ai:decline:";
/// What an offer's Write and Not now begin with, then its row.
pub(super) const WRITE: &str = "ai:write:";
pub(super) const NOT_NOW: &str = "ai:notnow:";

/// The most characters of a refusal that is shown as it was said, and of one that is read at rest.
const PLAIN: usize = 160;
const TOLD: usize = 400;
const TRIED: &str = "ai:tried";
/// Between two rows, and over the first, beside them all and under the last, in dp.
const BETWEEN: f32 = 12.0;
const EDGE: f32 = 16.0;
const FOOT: f32 = 24.0;
/// How tall a line that opens is to a finger (`TouchMetrics.LINK`).
const LINK: f32 = 32.0;
/// The still mark by the assistant's name (`AiName`).
pub(super) const MARK: f32 = 14.0;
/// How many of a question's answers the digit keys choose at the duel's table.
const DIGITS: usize = 6;
/// A folded thought's lines.
const FOLDED: usize = 2;

/// One row of the box.
#[derive(Clone, Copy)]
enum Item<'a> {
    Row(usize, &'a Entry),
    /// What is said under a question the app ended before it was answered.
    Unanswered(&'static str, bool),
    Thinking,
    Plan,
    /// The agents it started.
    Crew,
    /// Where its crews of another device are told of: with none, the space round it alone.
    Elsewhere,
    Did(usize),
    Writing,
    Asks,
    Problem,
    Notice,
    /// The box for a key videos are watched with.
    Video,
}

/// What the conversation is drawn with.
pub(super) struct Talk<'a> {
    pub sheet: Sheet<'a>,
    pub ai: &'a AiState,
    pub app: &'a App,
    /// How wide the panel is, in pixels.
    pub width: i32,
}

/// `text` in Label, on as many lines as it takes.
fn label(kit: &Kit, text: &str, quiet: bool) -> Node {
    let colour = if quiet { kit.colors.quiet } else { kit.colors.ink };
    kit.nu_text(text, Role::Label, colour, None, TextAlign::Left)
}

/// The assistant's name with its still mark, as a reply begins.
pub(super) fn named(kit: &Kit, app: &App) -> Node {
    marked(kit, app, MARK, false)
}

/// `AiName`: the assistant's name beside its still mark `side` dp wide, in quiet ink where it is `quiet`; while Chessy is the
/// assistant her line, at the size of a reply's head where the mark is a small one.
pub fn marked(kit: &Kit, app: &App, side: f32, quiet: bool) -> Node {
    if face::chessy(app) {
        return assistant::line(kit, face::worn(app), app.builder.form.phone(), side < 20.0);
    }
    let name = app.assistant();
    Node::row(kit.px(5.0), Bias::CENTER, vec![face::mark(kit, app, side, name), kit.label(name, quiet)])
}

/// What to ask first (`ideas`).
pub(super) fn ideas(app: &App) -> Vec<&'static str> {
    let deck = &app.builder.deck;
    let holds = !(deck.main.is_empty() && deck.extra.is_empty() && deck.side.is_empty());
    let webs = app.held::<crate::webs::Webs>().is_some_and(|webs| !webs.library().webs.is_empty());
    let mut out = Vec::new();
    if holds {
        out.extend(["Assess this deck", "Sort this deck into groups"]);
    }
    out.push("Build me a deck");
    out.push(if holds { "Which cards here are limited?" } else { "Explain going first versus second" });
    if webs {
        out.push("Write siding plans for my web");
    }
    out.push("What is topping in the TCG right now?");
    if !webs {
        out.push("Build a web of the current field");
    }
    out
}

/// How a thought is known, whether it is still arriving or filed: by how it begins.
pub(super) fn thought_key(text: &str) -> String {
    kotlin::trim(text).chars().take(200).collect()
}

impl Talk<'_> {
    fn kit(&self) -> &Kit {
        self.sheet.kit
    }

    fn unit(&self, units: i32) -> i32 {
        self.kit().px((tokens().grid.unit * units) as f32)
    }

    /// How wide a row is.
    fn room(&self) -> i32 {
        self.width - 2 * self.kit().px(EDGE)
    }

    fn name(&self) -> &str {
        self.app.assistant()
    }

    /// An ask, a plan or a problem, set apart by space and not by a box.
    fn apart(&self, between: i32, parts: Vec<Node>) -> Node {
        let around = self.unit(2);
        Node::column(between, Bias::START, parts)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, around, 0, around)])
    }

    /// A line that opens, as tall as a finger needs.
    fn line(&self, inside: Node, name: String, caption: &str) -> Node {
        let mut chain = vec![Modifier::Press(Press::new(name).caption(caption))];
        if self.app.builder.form.touch() {
            chain.insert(0, Modifier::HeightIn(self.kit().px(LINK), INFINITY));
        }
        Node::stack((Bias::START, Bias::CENTER), vec![inside]).outside(chain)
    }

    fn action(&self, words: &str, name: String, style: ActionStyle) -> Node {
        self.kit().action(words, style).pressing(Press::new(name))
    }

    /// The conversation in a box `height` pixels tall.
    pub fn draw(&self, height: i32) -> Node {
        let ai = self.ai;
        // Kotlin greets over a question here, and nobody could answer it.
        if ai.rows().is_empty() && !ai.running() && ai.asks.is_none() {
            ai.at_end.set(true);
            return self.greeting(height);
        }
        let items = self.items();
        if items.is_empty() {
            return Node::space();
        }
        let kit = self.kit();
        let (between, edge, foot) = (kit.px(BETWEEN), kit.px(EDGE), kit.px(FOOT));
        let mut tall = HashMap::new();
        let mut size = |i: usize| *tall.entry(i).or_insert_with(|| self.tall(&items[i]));
        let last = items.len() - 1;
        // Where the box begins: the row at its top, and how far into it.
        let end = |size: &mut dyn FnMut(usize) -> i32| {
            let mut foot = height - foot;
            for i in (0..=last).rev() {
                let top = foot - size(i);
                foot = top - between;
                // It begins in this row, or in the space over it.
                if foot <= 0 && (i > 0 || top <= edge) {
                    return (i, -top);
                }
            }
            (0, -edge)
        };
        let (mut at, mut into) = match ai.stands(items.len()) {
            Place::End => end(&mut size),
            Place::Row(row, into) => (row.min(last), into),
            Place::Top => (0, -edge),
        };
        while into < 0 && at > 0 {
            at -= 1;
            into += size(at) + between;
        }
        while at < last && into >= size(at) + between {
            into -= size(at) + between;
            at += 1;
        }
        if at == 0 {
            into = into.max(-edge);
        }
        // Past the end there is nothing: the box stops at it.
        let below = |size: &mut dyn FnMut(usize) -> i32, (at, into): (usize, i32)| {
            let mut y = -into;
            for i in at..=last {
                y += size(i) + if i == last { foot } else { between };
                if y > height {
                    return false;
                }
            }
            true
        };
        let at_end = below(&mut size, (at, into));
        if at_end {
            (at, into) = end(&mut size);
        }
        ai.at_end.set(at_end);
        ai.place.set(Some(Place::Row(at, into)));
        let (mut y, mut places, mut rows) = (-into, Vec::new(), Vec::new());
        for (i, item) in items.iter().enumerate().skip(at) {
            if y >= height {
                break;
            }
            places.push((edge, y));
            rows.push(self.item(item).outside(vec![Modifier::WidthIn(0, self.room())]));
            y += size(i) + between;
        }
        Node::place(places, rows).outside(vec![
            Modifier::Named(SCROLL.into()),
            Modifier::Width(self.width),
            Modifier::Height(height),
            Modifier::ScrollClip(kit.px(crate::builder::SCROLL_REACH)),
        ])
    }

    /// The crews of the conversation on screen, where any run.
    fn crew(&self) -> Option<Block<'_>> {
        Block::of(self.kit(), self.app, &self.ai.session()?.id)
    }

    /// `unanswered(ai)`: what is said under a question the app ended before it was answered (LATER 36): never while Ai works, with a card
    /// of its own waiting or what went wrong on show, nor where the conversation's swarm carries its root on by itself.
    ///
    /// Beside it stands the press that has the answer after all, where the panel's connection is the one it was asked on: on another, what is
    /// said begins another conversation, and the words say what to do.
    fn unanswered(&self) -> Option<(&'static str, bool)> {
        let ai = self.ai;
        let session = ai.session()?;
        if ai.running() || ai.asks.is_some() || ai.problem.is_some() || !ai.queue.is_empty() {
            return None;
        }
        let words = unanswered::words(&session.turns, &session.mode, ai.opened_at)?;
        let crew = self.crew();
        let carried = crew.as_ref().is_some_and(Block::carries_on);
        let words = if crew.is_some_and(|crew| crew.reports_wait()) { REPORTS_WAIT } else { words };
        (!carried && !self.elsewhere(session)).then(|| (words, ai.is_on_its_own(self.app)))
    }

    /// Whether another device wrote `session` last, and may still be at work on the answer. The disk is asked once, and again as a sync
    /// begins or ends.
    fn elsewhere(&self, session: &AiSession) -> bool {
        let asked = (session.id.clone(), session.updated_at, sync::running(self.app), sync::last_at(self.app));
        let mut kept = self.ai.elsewhere.borrow_mut();
        if let Some((of, was)) = &*kept
            && *of == asked
        {
            return *was;
        }
        let now = sync::elsewhere(self.app, &file(&session.id), session.updated_at);
        *kept = Some((asked, now));
        now
    }

    fn items(&self) -> Vec<Item<'_>> {
        let (ai, live) = (self.ai, &self.ai.live);
        let mut out: Vec<Item<'_>> = ai.rows().iter().enumerate().map(|(i, row)| Item::Row(i, row)).collect();
        out.extend(self.unanswered().map(|(words, can)| Item::Unanswered(words, can)));
        if !kotlin::is_blank(&live.reasoning) {
            out.push(Item::Thinking);
        }
        if !ai.todos.is_empty() {
            out.push(Item::Plan);
        }
        if self.crew().is_some_and(|crew| crew.stands()) {
            out.push(Item::Crew);
        }
        if ai.session().is_some() {
            out.push(Item::Elsewhere);
        }
        out.extend((0..live.activity.len()).map(Item::Did));
        if !live.written.is_empty() {
            out.push(Item::Writing);
        }
        if ai.asks.is_some() {
            out.push(Item::Asks);
        }
        if ai.problem.is_some() {
            out.push(Item::Problem);
        }
        if ai.notice.is_some() && !ai.running() {
            out.push(Item::Notice);
        }
        if ai.video.is_some() && !ai.running() {
            out.push(Item::Video);
        }
        out
    }

    /// How tall a row is; one of the conversation's own is measured once for what it says.
    fn tall(&self, item: &Item<'_>) -> i32 {
        let measured = || {
            let room = Constraints { max_height: INFINITY, min_height: 0, ..Constraints::up_to(self.room(), 0) };
            measure(&self.item(item), room).bounds.height
        };
        let Item::Row(i, row) = *item else { return measured() };
        let mut key = DefaultHasher::new();
        let chessy = face::chessy(self.app);
        let look = (self.sheet.phone, self.app.builder.form.touch(), self.kit().density.to_bits(), chessy);
        (look, self.app.text_scale().to_bits(), self.ai.opened.contains(&i)).hash(&mut key);
        match row {
            Entry::Person { text, images, who } => {
                let sizes: Vec<_> = images.iter().map(|image| (image.width, image.height)).collect();
                (0, text, sizes, *who == Who::You).hash(&mut key);
            }
            Entry::Reply(reply) => {
                (1, &reply.text, self.sheet.pool.size()).hash(&mut key);
                if let Some(check) = &reply.check {
                    format!("{check:?}").hash(&mut key);
                }
            }
            Entry::Line { summary, is_error, change } => (2, summary, is_error, change.is_some()).hash(&mut key),
            Entry::Thought(text) => (3, text, self.unfolded(text, false), self.hides()).hash(&mut key),
            Entry::Proposed(p) => {
                let said = (self.ai.applied.get(&p.id), self.ai.since.get(&p.id), self.ai.beside.get(&p.id));
                (4, &p.id, &p.state, &p.title, said).hash(&mut key);
            }
            Entry::Request(offer) => (6, &offer.id, self.became(offer)).hash(&mut key),
            Entry::Summarized { summary, carried } => (5, summary, carried).hash(&mut key),
        }
        let key = key.finish();
        let mut heights = self.ai.heights.borrow_mut();
        if heights.0 != self.width {
            *heights = (self.width, HashMap::new());
        }
        if let Some(known) = heights.1.get(&key) {
            return *known;
        }
        let tall = measured();
        heights.1.insert(key, tall);
        tall
    }

    fn item(&self, item: &Item<'_>) -> Node {
        let (kit, ai) = (self.kit(), self.ai);
        match *item {
            Item::Row(i, row) => self.row(i, row),
            Item::Unanswered(words, can) => {
                let (press, how) = match words {
                    unanswered::NONE => ("Ask again", "Send it again to ask."),
                    REPORTS_WAIT => ("Go on", "Say \u{201c}go on\u{201d} and Ai reads them."),
                    _ => ("Go on", "Say \u{201c}go on\u{201d} to have the rest."),
                };
                if !can {
                    return kit.words(&format!("{words} {how}"), true, false);
                }
                let press = self.action(press, ASK_AGAIN.into(), ActionStyle::default());
                self.apart(self.unit(2), vec![kit.words(words, true, false), press.outside(vec![kit.flush_start()])])
            }
            Item::Thinking => self.thought(&ai.live.reasoning, "live", true),
            Item::Plan => self.plan(),
            Item::Crew => self.crew().map_or_else(Node::space, |crew| crew.draw()),
            Item::Elsewhere => self.crew().map_or_else(Node::space, |crew| crew.elsewhere()),
            Item::Did(i) => {
                let of = &ai.live.activity[i];
                let words = if kotlin::is_blank(&of.summary) { &of.name } else { &of.summary };
                self.did(words, of.is_error)
            }
            Item::Writing => {
                let blocks = self.chooses("live", self.sheet.blocks(&ai.live.blocks(), self.room()));
                Node::column(self.unit(2), Bias::START, vec![named(kit, self.app), blocks])
            }
            Item::Asks => ai.asks.as_ref().map_or_else(Node::space, |ask| self.asks(ask, false)),
            Item::Problem => ai.problem.as_ref().map_or_else(Node::space, |problem| {
                let mut parts = vec![kit.words(&problem.message, true, false)];
                if problem.auth {
                    let style = ActionStyle { goes: true, ..ActionStyle::default() };
                    parts.push(self.action("Fix the connection", FIX.into(), style).outside(vec![kit.flush_start()]));
                } else if let Some(words) = ai.after_a_problem(self.app) {
                    // Its words are in the conversation: once the line is back, they are not typed twice.
                    let again = self.action(words, ASK_AGAIN.into(), ActionStyle::default());
                    let mut row = vec![again];
                    let c = self.app.settings().ai.connection();
                    let moved = |c: &AiConnection| {
                        let p = providers::by_id(Some(&c.provider)).filter(|p| providers::typed_address(p))?;
                        let url = c.base_url.as_deref().or(p.base_url)?;
                        Some(own_server::unreached(&problem.message, p, url, self.app.android))
                    };
                    if c.and_then(moved) == Some(true) {
                        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
                        row.push(self.action("Change the address", ADDRESS.into(), opens));
                    }
                    parts.push(kit.across(kit.px(8.0), row).outside(vec![kit.flush_start()]));
                }
                self.apart(self.unit(2), parts)
            }),
            Item::Notice => ai.notice.as_ref().map_or_else(Node::space, |words| self.did(words, false)),
            Item::Video => ai.video.as_ref().map_or_else(Node::space, |card| {
                let caret = (ai.writing == Some(Writing::Video)).then(|| card.field.caret());
                self.apart(self.unit(2), card.draw(kit, self.app, caret))
            }),
        }
    }

    fn row(&self, i: usize, row: &Entry) -> Node {
        let kit = self.kit();
        match row {
            Entry::Person { text, images, who } => {
                let head = match who {
                    Who::You => "You",
                    Who::Queued => "You \u{b7} read while it worked",
                    Who::Claude => "Claude, for you",
                };
                let mut parts = vec![kit.label(head, false)];
                if !images.is_empty() {
                    parts.push(super::pictures::sent(kit, self.ai, i, images));
                }
                if !kotlin::is_blank(text) {
                    parts.push(self.chooses(&i.to_string(), kit.words(text, false, false)));
                }
                Node::column(self.unit(1), Bias::START, parts).with(Modifier::FillMaxWidth)
            }
            Entry::Reply(reply) => self.reply(i, reply),
            Entry::Line { summary, is_error, change: None } => self.did(summary, *is_error),
            Entry::Line { summary, change: Some(later), .. } => self.changed(i, summary, *later),
            Entry::Thought(text) => self.thought(text, &i.to_string(), false),
            Entry::Proposed(p) => self.proposal(i, p),
            Entry::Request(offer) => self.request(i, offer),
            Entry::Summarized { summary, carried } => {
                let open = self.ai.opened.contains(&i);
                let what =
                    if *carried { "Carried on from an earlier conversation" } else { "Above: summarised to fit" };
                let then = if open { "Hide the summary" } else { "Show the summary" };
                let line = label(kit, &format!("{what} \u{b7} {then}"), true);
                let line = self.line(line, format!("{OPENS}{i}"), if open { "Hide" } else { "Show" });
                let mut parts = vec![line.outside(vec![Modifier::FillMaxWidth])];
                if open {
                    let around = self.unit(2);
                    let words = Node::stack(
                        (Bias::START, Bias::START),
                        vec![self.chooses(&i.to_string(), kit.words(summary, false, false))],
                    );
                    parts.push(words.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, around, 0, around)]));
                }
                Node::column(kit.px(6.0), Bias::START, parts).with(Modifier::FillMaxWidth)
            }
        }
    }

    /// What it changed in the deck, and its Undo: that change alone, and nothing that was done since.
    fn changed(&self, i: usize, summary: &str, later: usize) -> Node {
        let kit = self.kit();
        let state = &self.app.builder;
        let change = self.ai.session().and_then(|session| state.change(&session.id, summary, later));
        let why = change.map_or_else(|| Some(LET_GO.to_string()), |change| state.without(&change).err());
        let words = if why.as_deref() == Some(TAKEN_BACK) { "Taken back" } else { "Undo" };
        let style = ActionStyle { disabled: why.is_some(), ..ActionStyle::default() };
        let press = Press::new(format!("{UNDO}{i}")).unless(why.is_some(), why.as_deref());
        let undo = kit.action(words, style).pressing(press);
        let said = label(kit, summary, true).weighted(1.0, true);
        Node::row(self.unit(2), Bias::CENTER, vec![said, undo]).with(Modifier::FillMaxWidth)
    }

    /// `ActivityLine`: what it did, quiet; what failed, in ink and said so.
    pub(super) fn did(&self, summary: &str, is_error: bool) -> Node {
        // Told to the model so that it mends its call: long, and with the names of its tools. A person is told that it did not work,
        // and has the rest at rest on it.
        if is_error && (summary.contains('_') || summary.chars().count() > PLAIN) {
            let tip: String = summary.chars().take(TOLD).collect();
            let said = label(self.kit(), "One try did not work, and it was told why.", true);
            return said.pressing(Press::new(TRIED).tip(&tip, None));
        }
        let words = if is_error { format!("Could not: {summary}") } else { summary.to_string() };
        label(self.kit(), &words, !is_error)
    }

    /// `words`, which may be chosen and copied, on the conversation's row `at`.
    fn chooses(&self, at: &str, words: Node) -> Node {
        let session = self.ai.session().map_or("", |session| session.id.as_str());
        words.outside(vec![choosing::chooses(self.kit(), self.app, format!("{WORDS}{session}:{at}"))])
    }

    /// `ReplyView` and the check under it.
    fn reply(&self, i: usize, reply: &Reply) -> Node {
        self.reply_in(&i.to_string(), i, reply)
    }

    /// The same, its words chosen by `at`: the log beside the duel's table shows it too.
    pub(super) fn reply_in(&self, at: &str, i: usize, reply: &Reply) -> Node {
        let kit = self.kit();
        let mut parts = vec![named(kit, self.app), self.chooses(at, self.sheet.blocks(&reply.blocks(), self.room()))];
        let named_cards = reply.named();
        let cards = named_cards.iter().filter_map(|name| self.sheet.pool.by_name(name)).take(12).map(|card| {
            let over = self.ai.over.as_deref().and_then(|name| name.strip_prefix(CHIP));
            let medium = over == Some(&card.id.0.to_string());
            let role = if medium { Role::TextMedium } else { Role::Text };
            let mut press = opens(card);
            press.name = format!("{CHIP}{}", card.id.0);
            kit.nu_text(&card.name, role, kit.colors.ink, Some(1), TextAlign::Left).pressing(press)
        });
        let cards: Vec<Node> = cards.collect();
        if !cards.is_empty() {
            let gap = kit.px(6.0);
            parts.push(Node::flow(gap, Along::Start, gap, cards));
        }
        let answer = Node::column(self.unit(2), Bias::START, parts);
        let turn = i32::try_from(reply.turn).ok();
        let unchecked = self.ai.not_checked(&self.app.settings().ai);
        match reply.check.as_ref().or_else(|| unchecked.iter().find(|c| Some(c.turn) == turn)) {
            Some(check) => Node::column(0, Bias::START, vec![answer, self.check(i, check, "the card text")]),
            None => answer,
        }
    }

    /// `CheckLine`: how an answer's claims stood up, and each of them once it is opened.
    pub(super) fn check(&self, i: usize, check: &Check, against: &str) -> Node {
        let kit = self.kit();
        // Nothing to open: no claim was looked at.
        if check.not_run() {
            return kit.label(&check_line(check, against), true).with(Modifier::Padding(0, kit.px(4.0), 0, 0));
        }
        let open = self.ai.opened.contains(&i);
        let wrong = check.claims.iter().any(|c| c.verdict == Verdict::Wrong);
        let words = check_line(check, against) + if open { "" } else { "\u{2026}" };
        let line = self.line(label(kit, &words, !wrong), format!("{OPENS}{i}"), if open { "Hide" } else { "Show" });
        let mut parts = vec![line];
        if open {
            let claims = check.claims.iter().map(|claim| self.claim(claim)).collect();
            parts.push(self.apart(self.unit(2), claims));
        }
        Node::column(kit.px(6.0), Bias::START, parts)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, kit.px(4.0), 0, 0)])
    }

    fn claim(&self, claim: &Claim) -> Node {
        let kit = self.kit();
        let opinion = claim.kind == OPINION;
        let wrong = !opinion && claim.verdict == Verdict::Wrong;
        let verdict = match claim.verdict {
            // Advice nothing could check: said so, never a verdict.
            _ if opinion => "Opinion, unchecked",
            Verdict::Ok => "Right",
            Verdict::Wrong => "Wrong",
            Verdict::Unsure => "Could not be confirmed",
        };
        let mut parts = vec![kit.label(verdict, !wrong), kit.words(&claim.claim, false, false)];
        if !kotlin::is_blank(&claim.correction) {
            parts.push(kit.words(&format!("In fact: {}", claim.correction), wrong, false));
        }
        if !kotlin::is_blank(&claim.source) {
            parts.push(kit.words(&claim.source, false, true));
        }
        Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    fn hides(&self) -> bool {
        self.app.settings().ai.show_reasoning == "hidden"
    }

    /// Whether a thought is open: as it was left by hand, else as the settings say, and always as it arrives.
    pub(super) fn unfolded(&self, text: &str, live: bool) -> bool {
        unfolded(self.ai, self.app, text, live)
    }

    /// `ReasoningView`: what it thought, folded to its first lines unless it is opened.
    pub(super) fn thought(&self, text: &str, at: &str, live: bool) -> Node {
        if self.hides() {
            return Node::space();
        }
        let kit = self.kit();
        let open = self.unfolded(text, live);
        let head = vec![
            kit.label(if live { "Thinking" } else { "How it thought" }, true),
            kit.label(if open { "\u{2212}" } else { "+" }, true),
        ];
        let head = Node::row(kit.px(6.0), Bias::CENTER, head);
        let head = self.line(head, format!("{THOUGHT}{at}"), if open { "Fold" } else { "Read" });
        let text = kotlin::trim(text);
        let folded = || {
            let lines = kotlin::lines(text).into_iter().filter(|line| !kotlin::is_blank(line));
            lines.take(FOLDED).collect::<Vec<_>>().join("\n")
        };
        let shown = if open { text.to_string() } else { folded() };
        let most = (!open).then_some(FOLDED);
        let words = kit.nu_text(&shown, Role::Text, kit.colors.quiet, most, TextAlign::Left);
        let aside = kit.px(tokens().grid.gutter as f32);
        Node::column(kit.px(4.0), Bias::START, vec![head, words])
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(aside, 0, 0, 0)])
    }

    /// `TodoView`: the plan, what is done quiet and the step in hand in Medium.
    fn plan(&self) -> Node {
        let kit = self.kit();
        let steps: Vec<(char, &str)> = self.ai.todos.iter().map(|step| step_of(step)).collect();
        let done = steps.iter().filter(|(mark, _)| *mark == 'x').count();
        let mut parts = vec![kit.label(&format!("Plan \u{b7} {done} of {} done", steps.len()), false)];
        parts.extend(steps.iter().map(|(mark, words)| {
            let now = *mark == '>';
            let mark_node = kit.words(if now { "\u{2192}" } else { "\u{b7}" }, false, !now);
            Node::row(kit.px(8.0), Bias::START, vec![mark_node, kit.words(words, now, *mark == 'x')])
        }));
        self.apart(kit.px(4.0), parts)
    }

    /// `QuestionCard` and what is asked first; `numbered` where the digit keys choose the first answers.
    pub(super) fn asks(&self, ask: &Ask, numbered: bool) -> Node {
        let kit = self.kit();
        // One that took another's place by itself is read before it is answered (B1387).
        let settles = ask.settles.is_some();
        match &ask.what {
            Asked::Confirm { title, detail, whole, .. } => {
                let action = |words: &str, name: &str, primary: bool| {
                    let style = ActionStyle { primary, disabled: settles, ..ActionStyle::default() };
                    kit.action(words, style).pressing(Press::new(name).unless(settles, Some(JUST_CAME)))
                };
                let actions =
                    vec![action("Don't", NO, false).outside(vec![kit.flush_start()]), action("Do it", YES, true)];
                let said = if ask.whole && !whole.is_empty() { whole } else { detail };
                let mut parts = vec![kit.words(title, true, false), kit.words(said, false, false)];
                if !whole.is_empty() {
                    let words = if ask.whole { "Show less" } else { "Show all" };
                    let all = kit.action(words, ActionStyle::default()).pressing(Press::new(WHOLE));
                    let row = Node::row(0, Bias::CENTER, vec![all]);
                    parts.push(row.outside(vec![kit.flush_start()]));
                }
                parts.push(Node::row(0, Bias::CENTER, actions));
                self.apart(self.unit(2), parts)
            }
            Asked::Question { question, options, multiple, cards, heard } => {
                let mut parts = Vec::new();
                if !heard.is_empty() {
                    let point = |words: &String| {
                        let words = self.sheet.marked(words, false);
                        Node::row(kit.px(8.0), Bias::START, vec![kit.words("\u{2013}", false, true), words])
                    };
                    let lines = std::iter::once(kit.label("What I heard", false)).chain(heard.iter().map(point));
                    parts.push(Node::column(kit.px(4.0), Bias::START, lines.collect()).with(Modifier::FillMaxWidth));
                }
                if !cards.is_empty() {
                    parts.push(self.sheet.about(cards, self.room()));
                }
                parts.push(self.sheet.marked(question, true));
                let options = options.iter().enumerate().map(|(k, option)| {
                    let chosen = ask.picked.contains(option);
                    let does = if *multiple { "Choose" } else { "Answer" };
                    let digit = (numbered && k < DIGITS).then(|| (k + 1).to_string());
                    let does = digit.as_ref().map_or_else(|| does.to_string(), |n| format!("{does} \u{b7} {n}"));
                    let press = Press::new(format!("{OPTION}{k}")).caption(does).unless(settles, Some(JUST_CAME));
                    kit.tag(option, chosen, digit.as_deref()).pressing(press)
                });
                let gap = kit.px(6.0);
                parts.push(Node::flow(gap, Along::Start, gap, options.collect()));
                let caret = (self.ai.writing == Some(Writing::Own)).then(|| ask.own.caret());
                let field = kit.dense_typed(ask.own.text(), "Or say it your way", caret);
                let mut line = vec![field.pressing(Press::field(OWN)).weighted(1.0, true)];
                let typed = !kotlin::is_blank(ask.own.text());
                if *multiple || typed {
                    let off = ask.picked.is_empty() && !typed;
                    let why = if off { "Choose or type an answer" } else { JUST_CAME };
                    let off = off || settles;
                    let style = ActionStyle { primary: true, disabled: off, ..ActionStyle::default() };
                    let press = Press::new(ANSWER).unless(off, Some(why));
                    line.push(kit.action("Answer", style).pressing(press));
                }
                parts.push(Node::row(kit.px(8.0), Bias::CENTER, line));
                self.apart(self.unit(2), parts)
            }
        }
    }

    /// `ProposalCard`: a change with its cards, why, and what it should do. Nothing changes until it is applied.
    fn proposal(&self, i: usize, p: &Proposal) -> Node {
        let kit = self.kit();
        let title = if kotlin::is_blank(&p.title) { proposals::ops_words(&p.ops) } else { p.title.clone() };
        let mut parts = vec![kit.label("A change, proposed", false), kit.words(&title, p.state == OPEN, false)];
        let ops = |of: [&str; 2]| p.ops.iter().filter(|op| of.contains(&op.op.as_str())).collect::<Vec<&ProposalOp>>();
        let sides = [("Out", ops(["remove", "move"])), ("In", ops(["add", "set"]))];
        parts.push(self.sheet.sides(&sides, self.room()));
        parts.push(kit.words(&proposals::ops_words(&p.ops), false, false));
        if !kotlin::is_blank(&p.why) {
            parts.push(kit.words(&p.why, false, false));
        }
        parts.extend(p.expect.iter().map(|e| kit.words(&proposals::expect_words(e), false, false)));
        if !p.evidence.is_empty() {
            parts.push(kit.words(&format!("From: {}", p.evidence.join(" \u{b7} ")), false, true));
        }
        if let Some((noes, unlike)) = self.ai.beside.get(&p.id) {
            let when = if *unlike == No::Since { "You said no" } else { "You said no before" };
            parts.push(kit.label(when, false));
            parts.extend(noes.iter().map(|words| kit.words(words, false, false)));
            if let No::Others(unlike) = unlike {
                parts.push(kit.label(&format!("How this one is different, by {}", self.app.assistant()), false));
                parts.push(kit.words(unlike, false, false));
            } else if *unlike == No::Since {
                parts.push(kit.words("That is this very change: the deck was left as it was.", false, false));
            } else if p.state == OPEN {
                // What is known, and no answer put in their mouth.
                let said = format!(
                    "You said no to this very change. {} proposes it in answer to your last message. Apply takes your no back.",
                    self.app.assistant()
                );
                parts.push(kit.words(&said, false, false));
            }
        }
        match p.state.as_str() {
            APPLIED => {
                let said =
                    self.ai.applied.get(&p.id).map_or("Applied on the builder: save the deck to keep it.", |s| s);
                parts.push(kit.words(said, false, false));
                parts.extend(self.ai.since.get(&p.id).map(|since| kit.words(since, false, false)));
            }
            DECLINED => parts.push(kit.words("Not now: the deck was left as it was.", false, false)),
            _ => {
                // Why an Apply did not go through: another deck's unsaved changes, or a deck no longer kept.
                let why = self.ai.applied.get(&p.id).map(|why| kit.words(why, true, false));
                let said_no = self.ai.beside.get(&p.id).is_some_and(|(_, no)| *no == No::Since);
                let row = if said_no {
                    // Their no is said already. A newer word of theirs goes before it.
                    let apply = kit.action("Apply all the same", ActionStyle::default());
                    apply.pressing(Press::new(format!("{APPLY}{i}")))
                } else {
                    self.decides(("Apply", format!("{APPLY}{i}")), format!("{DECLINE}{i}"))
                };
                parts.push(Node::column(kit.px(6.0), Bias::START, why.into_iter().chain([row]).collect()));
            }
        }
        self.apart(kit.px(10.0), parts)
    }

    /// `FxRequestCard`: the cards whose effects it offers to write, and what that costs. Nothing is asked for until the
    /// person's own press.
    fn request(&self, i: usize, offer: &FxOffer) -> Node {
        let kit = self.kit();
        let what = if kotlin::is_blank(&offer.what) { "Cards to write" } else { &offer.what };
        let what = [("the ", "The "), ("what ", "What ")]
            .into_iter()
            .find_map(|(from, to)| Some(format!("{to}{}", what.strip_prefix(from)?)))
            .unwrap_or_else(|| what.to_string());
        let mut parts = vec![kit.label("Effects to write", false), kit.words(&what, true, false)];
        let groups: [(&str, &[i32]); 3] = [
            ("To write", &offer.write),
            ("To repair", &offer.repair),
            ("Already done \u{b7} reused at no cost", &offer.reused),
        ];
        parts.push(self.sheet.offered(groups, self.room()));
        if !offer.nothing.is_empty() {
            let (many, s) = (offer.nothing.len(), if offer.nothing.len() == 1 { " has" } else { "s have" });
            parts.push(kit.words(&format!("{many} Normal Monster{s} no effect to write."), false, true));
        }
        parts.push(kit.words(&fx_asks::cost_words(&offer.estimate()), false, false));
        let to_write = offer.to_write();
        if let Some(words) = self.became(offer) {
            parts.push(kit.words(&words, false, false));
        } else if to_write.is_empty() {
            parts.push(kit.words("Nothing to write: every card here is already done.", false, false));
        } else {
            let write = match to_write.len() {
                1 => "Write it".to_string(),
                many => format!("Write these {many}"),
            };
            parts.push(self.decides((&write, format!("{WRITE}{i}")), format!("{NOT_NOW}{i}")));
        }
        self.apart(kit.px(10.0), parts)
    }

    /// What became of an offer once it was answered; none while it waits.
    fn became(&self, offer: &FxOffer) -> Option<String> {
        let asked = effects::asked(self.app).unwrap_or(&self.ai.asked);
        if !asked.requests.iter().any(|request| request.id == offer.id) {
            return self.ai.not_now.contains(&offer.id).then(|| "Not now: nothing was asked.".to_string());
        }
        let to_write = offer.to_write();
        let asks: Vec<&FxAsk> = to_write.iter().filter_map(|card| asked.of(*card)).collect();
        let done = asks.iter().filter(|ask| ask.state == fx_asks::WRITTEN).count();
        let tokens: i64 = asks.iter().map(|ask| ask.tokens).sum();
        let mut words = format!("Asked \u{b7} {done} of {} written", to_write.len());
        if tokens > 0 {
            words += &format!(" \u{b7} {} tokens so far", fx_asks::tokens(tokens));
        }
        Some(words)
    }

    /// Not now and what goes ahead, side by side; that waits while Ai answers.
    fn decides(&self, (goes, press): (&str, String), not_now: String) -> Node {
        let kit = self.kit();
        let busy = self.ai.running();
        let why = format!("{} is still answering: Stop it first, or wait", self.name());
        let style = ActionStyle { primary: true, disabled: busy, ..ActionStyle::default() };
        let goes = kit.action(goes, style).pressing(Press::new(press).unless(busy, Some(&why)));
        let not_now = self.action("Not now", not_now, ActionStyle::default()).outside(vec![kit.flush_start()]);
        Node::row(0, Bias::CENTER, vec![not_now, goes])
    }

    /// `Greeting`: a conversation with nothing in it, and what to ask. It scrolls where it is taller than its room, as over a
    /// soft keyboard: Kotlin's is squeezed there, its face to a mark and its last rows cut through (B793).
    fn greeting(&self, height: i32) -> Node {
        let kit = self.kit();
        let (chessy, edge) = (face::chessy(self.app), kit.px(EDGE));
        let face = face::greets(kit, self.app, if chessy { chessy::GREETING } else { ai_face::GREETING });
        // On Android Chessy's name stands at her side; else the name is under the face.
        let head = if chessy && self.app.android {
            let between = kit.px(12.0);
            let beside = self.width - 2 * edge - kit.px(chessy::GREETING) - between;
            vec![Node::row(between, Bias::CENTER, vec![face, face::her_name(kit, self.app, beside)])]
        } else if chessy {
            vec![face, face::her_name(kit, self.app, INFINITY)]
        } else {
            vec![face, kit.title(self.name(), false)]
        };
        let ideas = ideas(self.app).into_iter().enumerate();
        let ideas =
            ideas.map(|(i, idea)| kit.tag(idea, false, None).pressing(Press::new(format!("{IDEA}{i}")).caption("Ask")));
        let gap = kit.px(8.0);
        let goes = ActionStyle { goes: true, ..ActionStyle::default() };
        let about = "Ask me anything about the game, or have me do it: build a deck, tune the one that is open, sort it \
                     into groups, write a siding plan, read the latest tournament results, change a setting. I remember \
                     what you tell me.";
        let rest = [
            kit.words(about, false, false),
            Node::flow(gap, Along::Start, gap, ideas.collect()),
            self.action("What can you do?", DEMO.into(), goes).outside(vec![kit.flush_start()]),
        ];
        Node::column(edge, Bias::START, head.into_iter().chain(rest).collect()).outside(vec![
            Modifier::Named(GREETS.into()),
            Modifier::Width(self.width),
            Modifier::Height(height),
            Modifier::VerticalScrolled(kit.px(crate::builder::SCROLL_REACH), self.app.scrolled(GREETS)),
            Modifier::Padding(edge, edge, edge, edge),
        ])
    }
}

/// What a press on a card named under an answer begins with, then its passcode.
pub(super) const CHIP: &str = "ai:chip:";

/// Whether a thought is open.
pub(super) fn unfolded(ai: &AiState, app: &App, text: &str, live: bool) -> bool {
    let kept = ai.thoughts.get(&thought_key(text)).copied();
    kept.unwrap_or_else(|| live || app.settings().ai.show_reasoning == "open" || ai.tuning())
}

/// A step of a plan: its mark (`x` done, `>` in hand, a space for later) and its words.
fn step_of(step: &str) -> (char, &str) {
    let step = kotlin::trim(step);
    let marks = [("[x]", 'x'), ("[X]", 'x'), ("[>]", '>'), ("[ ]", ' ')];
    let marked = marks.into_iter().find_map(|(mark, is)| Some((is, kotlin::trim(step.strip_prefix(mark)?))));
    marked.unwrap_or((' ', step))
}
