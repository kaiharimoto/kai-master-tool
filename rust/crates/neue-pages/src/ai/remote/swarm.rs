//! Heavy Swarm on the phone (`SwarmPanel.kt`): one column and four tabs. Now is a campaign's state, its spend and its Pause and
//! Stop; Guide what waits as a draft, never as the guide, and the marks that steer; Decisions the advisor's journal, the day's
//! spot check first; Held what waits for the person, a batch at a time. Each print is worked out here from what is shown.

use std::collections::HashMap;

use neue_core::ai::remote::remote_messages::{
    RemoteMessage, SWARM_BATCH, SwarmClass, SwarmReverse, SwarmReverseBatch, SwarmRoute, SwarmStart, SwarmSteer,
};
use neue_core::ai::swarm::campaign::{PAUSED, RUNNING, STOPPED};
use neue_core::ai::swarm::steer::{DEEPER, ENOUGH, PRIORITY, QUESTION, WRONG};
use neue_core::ai::swarm::swarm_feed::{self, CampaignCard, ClassCard, Row, SwarmFeed};
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::panel::{act, at, lines, ways};
use crate::ai::course::monitor::first;
use crate::parts::{self, Writing};

pub(super) const CAMPAIGN: &str = "ai:remote:campaign";
/// What each control begins with, then its place.
const TAB: &str = "ai:remote:tab:";
const OP: &str = "ai:remote:op:";
const ORDER: &str = "ai:remote:order:";
const TARGET: &str = "ai:remote:target:";
const MARK: &str = "ai:remote:mark:";
const WORDS: &str = "ai:remote:words";
const FILTER: &str = "ai:remote:filter:";
const WHY: &str = "ai:remote:why:";
const AGREE: &str = "ai:remote:agree:";
const TURN: &str = "ai:remote:reverse:";
const LET: &str = "ai:remote:let:";
const BATCH: &str = "ai:remote:batch:";

const TABS: [&str; 4] = ["Now", "Guide", "Decisions", "Held"];
const FILTERS: [&str; 4] = ["All", "Outside", "Same model", "Unsure"];
const MARKS: [(&str, &str); 5] =
    [(PRIORITY, "Priority"), (DEEPER, "Deeper"), (QUESTION, "Question"), (WRONG, "Wrong"), (ENOUGH, "Enough")];

/// The most drafts, and decisions, shown.
const DRAFTS: usize = 30;
const DECISIONS: usize = 40;

/// What a press did.
pub(super) enum Did {
    /// Something on show is other.
    Changed,
    /// The keys go to this field.
    Writes(Writing),
    /// This goes to the desk, with the words the phone's unlock shows of it.
    Sends(Box<RemoteMessage>, String),
}

/// What is on show, and what is being said.
#[derive(Default)]
pub(super) struct Tabs {
    tab: usize,
    filter: usize,
    /// What a mark goes on, and the words with it.
    target: String,
    words: String,
    /// Why a decision is turned, by its number.
    whys: HashMap<i32, String>,
}

const PLAIN: ActionStyle = ActionStyle { primary: false, toggled: None, opens: false, goes: false, disabled: false };

/// One of several words chosen.
fn choice(kit: &Kit, of: &str, words: &[&str], now: usize) -> Node {
    let one =
        |(i, word): (usize, &&str)| kit.chosen_word(word, i == now, i == now).pressing(Press::new(format!("{of}{i}")));
    Node::row(0, Bias::CENTER, words.iter().enumerate().map(one).collect()).outside(vec![kit.flush_start()])
}

/// What may be asked of a campaign as it stands: what it is called, and its word.
fn ops(c: &CampaignCard) -> Vec<(&'static str, &'static str)> {
    let mut out = Vec::new();
    match c.state.as_str() {
        RUNNING => out.push(("Pause", "pause")),
        PAUSED => out.push(("Go on", "start")),
        _ => {}
    }
    if c.state != STOPPED {
        out.push(("Stop", "stop"));
    }
    out
}

fn mine<'a>(c: &'a CampaignCard, feed: &'a SwarmFeed) -> impl Iterator<Item = &'a Row> {
    feed.journal.iter().filter(|r| r.campaign == c.id)
}

/// What is held for the person, the oldest first, as many as one signature covers.
fn held(c: &CampaignCard, feed: &SwarmFeed) -> Vec<Row> {
    let mut out: Vec<Row> = mine(c, feed).filter(|r| r.outcome == "held" && !r.reversed).cloned().collect();
    out.sort_by_key(|r| r.n);
    out.truncate(SWARM_BATCH);
    out
}

/// The kinds of decision the advisor makes no more, until the person lets it.
fn stopped<'a>(c: &'a CampaignCard, feed: &'a SwarmFeed) -> impl Iterator<Item = &'a ClassCard> {
    feed.classes.iter().filter(|k| k.paused && (k.campaign == c.id || kotlin::is_blank(&k.campaign)))
}

/// Whether a decision may be answered from here.
fn turns(r: &Row) -> bool {
    !r.reversed && ["kept", "undone", "held"].contains(&r.outcome.as_str())
}

/// The campaign `chosen` by its id; the first where it is none of the desk's.
fn campaign<'a>(feed: &'a SwarmFeed, chosen: Option<&str>) -> Option<&'a CampaignCard> {
    feed.campaigns.iter().find(|c| chosen == Some(&c.id)).or_else(|| feed.campaigns.first())
}

impl Tabs {
    /// The section, on the campaign chosen by its id; none while the desk has no campaign.
    pub fn draw(
        &self,
        kit: &Kit,
        (feed, chosen): (&SwarmFeed, Option<&str>),
        busy: bool,
        writing: Option<&Writing>,
    ) -> Option<Node> {
        let c = campaign(feed, chosen)?;
        let about = "The advisor keeps or undoes what the swarm writes; every decision is yours to reverse.";
        let mut parts = vec![kit.label("Heavy Swarm", false), kit.words(about, false, true)];
        if feed.campaigns.len() > 1 {
            parts.push(kit.choice_menu(&c.name).pressing(Press::labelled(CAMPAIGN, "Campaign")));
        }
        parts.push(choice(kit, TAB, &TABS, self.tab));
        parts.extend(match self.tab {
            0 => Self::now(kit, c, feed, busy),
            1 => self.guide(kit, c, feed, (busy, writing)),
            2 => self.decisions(kit, c, feed, (busy, writing)),
            _ => Self::held(kit, c, feed, busy),
        });
        Some(Node::column(kit.px((tokens().grid.unit * 2) as f32), Bias::START, parts))
    }

    fn now(kit: &Kit, c: &CampaignCard, feed: &SwarmFeed, busy: bool) -> Vec<Node> {
        let words = |said: &str| kit.words(said, false, false);
        let about = format!(
            "{} running \u{b7} {} queued \u{b7} {} drafts waiting for the advisor \u{b7} {} held for you",
            c.running, c.queued, c.waiting, c.held
        );
        let mut out = vec![kit.words(&format!("{}: {}", c.name, c.state), true, false), words(&about)];
        if !kotlin::is_blank(&c.spend) {
            out.push(words(&c.spend));
        }
        let counts: Vec<String> = c.counts.0.iter().map(|(what, many)| format!("{many} {what}")).collect();
        out.push(words(&counts.join(" \u{b7} ")));
        let does = ops(c).into_iter().map(|(says, op)| act(kit, says, format!("{OP}{op}"), PLAIN, busy));
        out.push(ways(kit, does.collect()));
        if !feed.orders.is_empty() {
            out.push(kit.label("Providers", false));
            let about = "An order saved on your desk: no connection or key is sent from here.";
            out.push(kit.words(about, false, true));
            let orders = feed.orders.iter().enumerate();
            out.push(ways(kit, orders.map(|(i, o)| act(kit, o, format!("{ORDER}{i}"), PLAIN, busy)).collect()));
        }
        out
    }

    fn guide(
        &self,
        kit: &Kit,
        c: &CampaignCard,
        feed: &SwarmFeed,
        (busy, writing): (bool, Option<&Writing>),
    ) -> Vec<Node> {
        let about = "Status from the latest desktop sync. Open Guide to read the accepted chapters.";
        let mut out = vec![kit.words(about, false, true)];
        let drafts: Vec<_> = feed.drafts.iter().filter(|d| d.campaign == c.id).collect();
        if drafts.is_empty() {
            out.push(kit.words("No drafts wait.", false, true));
        }
        out.extend(drafts.iter().rev().take(DRAFTS).map(|d| {
            let said = format!("Draft \u{b7} not kept \u{2014} {} ({})", d.title, d.outcome);
            lines(kit, &said, 2, false)
        }));
        out.push(kit.label("Steer", false));
        let about = "Marks move where the swarm works next; they never change a rating. Wrong with words is kept as your own \
                     words.";
        out.push(kit.words(about, false, true));
        if c.targets.is_empty() {
            out.push(kit.words("The desk has not listed what this campaign studies yet.", false, false));
        }
        let targets = c.targets.iter().enumerate().map(|(i, t)| {
            let style = ActionStyle { toggled: Some(self.target == t.id), ..PLAIN };
            act(kit, &first(&t.words, 40), format!("{TARGET}{i}"), style, busy)
        });
        out.push(ways(kit, targets.collect()));
        let (said, caret) = parts::written(writing, WORDS, &self.words);
        let field = kit.field_typed(said, Some("Your words"), "For Wrong or Question", caret, None);
        out.push(field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(WORDS))]));
        let why = (!c.targets.iter().any(|t| t.id == self.target)).then_some("Choose what it is on first");
        let marks = MARKS.iter().enumerate().map(|(i, (_, says))| {
            let off = busy || why.is_some();
            let press = Press::new(format!("{MARK}{i}")).unless(off, why);
            kit.action(says, ActionStyle { disabled: off, ..PLAIN }).pressing(press)
        });
        out.push(ways(kit, marks.collect()));
        out
    }

    fn decisions(
        &self,
        kit: &Kit,
        c: &CampaignCard,
        feed: &SwarmFeed,
        (busy, writing): (bool, Option<&Writing>),
    ) -> Vec<Node> {
        let mut out = vec![choice(kit, FILTER, &FILTERS, self.filter)];
        let mut rows: Vec<&Row> = mine(c, feed).collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.n));
        let all = self.filter == 0;
        let draw = |r: &&Row| self.decision(kit, r, busy, writing);
        // The day's spot check first, drawn by the desk, so the rate it gives is a fair reading of the advisor.
        let (spot, others): (Vec<&Row>, Vec<&Row>) = rows.iter().partition(|r| all && c.spot.contains(&r.n));
        if !spot.is_empty() {
            out.push(kit.label("Today's spot check", false));
            let about = "Look at these first: what you say of them is how the advisor is measured.";
            out.push(kit.words(about, false, true));
            out.extend(spot.iter().map(draw));
            out.push(kit.label("Everything else", false));
        }
        let shows = |r: &&Row| match self.filter {
            1 => r.outside,
            2 => r.same_model,
            3 => (1..=3).contains(&r.sure),
            _ => true,
        };
        if !rows.iter().any(shows) {
            out.push(kit.words("Nothing here.", false, true));
        }
        out.extend(others.iter().filter(|r| shows(r)).take(DECISIONS).map(draw));
        for (i, k) in stopped(c, feed).enumerate() {
            out.push(kit.words(&k.words, false, false));
            out.push(act(kit, "Let the advisor decide these again", format!("{LET}{i}"), PLAIN, busy));
        }
        out
    }

    fn decision(&self, kit: &Kit, r: &Row, busy: bool, writing: Option<&Writing>) -> Node {
        let mut about = format!("{} by {}", r.outcome, r.by);
        for (so, says) in [
            (r.same_model, " \u{b7} judged by the model that wrote it".to_string()),
            (r.outside, " \u{b7} read from outside".to_string()),
            (r.sure > 0, format!(" \u{b7} sure {}/5", r.sure)),
            (r.reversed, " \u{b7} reversed".to_string()),
        ] {
            if so {
                about.push_str(&says);
            }
        }
        let title = format!("{}. {}", r.n, r.title);
        let title = kit.nu_text(&title, Role::TextMedium, kit.colors.ink, Some(2), TextAlign::Left);
        let mut parts = vec![title, kit.words(&about, false, false)];
        parts.extend(r.reasons.iter().map(|reason| lines(kit, &format!("\u{2013} {reason}"), 3, false)));
        if turns(r) {
            let name = format!("{WHY}{}", r.n);
            let kept = self.whys.get(&r.n).map_or("", String::as_str);
            let (said, caret) = parts::written(writing, &name, kept);
            let field = kit.field_typed(said, Some("Why"), "The advisor reads it next time", caret, None);
            parts.push(field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(name))]));
            let turn = if r.outcome == "kept" { "Undo" } else { "Keep" };
            let does = [("Agree", AGREE), (turn, TURN)];
            parts.push(ways(kit, does.map(|(says, of)| act(kit, says, format!("{of}{}", r.n), PLAIN, busy)).into()));
        }
        let pad = kit.px(tokens().grid.unit as f32);
        Node::column(0, Bias::START, parts).with(Modifier::Padding(0, pad, 0, pad))
    }

    fn held(kit: &Kit, c: &CampaignCard, feed: &SwarmFeed, busy: bool) -> Vec<Node> {
        let held = held(c, feed);
        if held.is_empty() {
            return vec![kit.words("Nothing waits for you.", false, true)];
        }
        let mut out = Vec::new();
        for r in &held {
            out.push(lines(kit, &format!("{}. {}", r.n, r.title), 2, false));
            out.extend(r.reasons.iter().take(2).map(|reason| lines(kit, &format!("\u{2013} {reason}"), 2, false)));
        }
        let does = [("Keep", "keep"), ("Undo", "undo")]
            .map(|(says, to)| act(kit, &format!("{says} these {}", held.len()), format!("{BATCH}{to}"), PLAIN, busy));
        out.push(ways(kit, does.into()));
        out
    }

    /// What is typed in the field called `name`.
    pub fn says(&mut self, name: &str, text: String) {
        if name == WORDS {
            self.words = text;
        } else if let Some(n) = name.strip_prefix(WHY).and_then(|n| n.parse().ok()) {
            self.whys.insert(n, text);
        }
    }

    /// What pressing `name` does, if it is one of these.
    pub fn chose(&mut self, (feed, chosen): (&SwarmFeed, Option<&str>), name: &str) -> Option<Did> {
        let c = campaign(feed, chosen)?;
        if let Some(tab) = at(name, TAB) {
            if tab != self.tab {
                // What was being said on another tab goes with it.
                *self = Tabs { tab, ..Tabs::default() };
            }
            return Some(Did::Changed);
        }
        if let Some(filter) = at(name, FILTER) {
            self.filter = filter;
            return Some(Did::Changed);
        }
        if let Some(target) = at(name, TARGET) {
            self.target.clone_from(&c.targets.get(target)?.id);
            return Some(Did::Changed);
        }
        if name == WORDS {
            return Some(Did::Writes(Writing::new(WORDS, &self.words, false)));
        }
        if let Some(n) = name.strip_prefix(WHY).and_then(|n| n.parse::<i32>().ok()) {
            let said = self.whys.get(&n).map_or("", String::as_str);
            return Some(Did::Writes(Writing::new(name, said, false)));
        }
        let (message, asked) = self.message(c, feed, name)?;
        if name.starts_with(MARK) {
            self.words = String::new();
        }
        Some(Did::Sends(Box::new(message), asked))
    }

    fn message(&self, c: &CampaignCard, feed: &SwarmFeed, name: &str) -> Option<(RemoteMessage, String)> {
        let campaign = c.id.clone();
        let print = swarm_feed::print_campaign(c);
        if let Some(op) = name.strip_prefix(OP) {
            let (_, op) = ops(c).into_iter().find(|(_, of)| *of == op)?;
            let start = SwarmStart { campaign, op: op.to_string(), print, approval: None };
            return Some((RemoteMessage::SwarmStart(start), c.name.clone()));
        }
        if let Some(order) = at(name, ORDER) {
            let order = feed.orders.get(order)?.clone();
            let route = SwarmRoute { campaign, order, print, approval: None };
            return Some((RemoteMessage::SwarmRoute(route), String::new()));
        }
        if let Some(mark) = at(name, MARK) {
            let target = c.targets.iter().find(|t| t.id == self.target)?;
            let target = kotlin::trim(&target.id).to_string();
            let steer = SwarmSteer {
                campaign,
                deck: c.deck.clone(),
                target: target.clone(),
                mark: MARKS.get(mark)?.0.to_string(),
                words: kotlin::trim(&self.words).to_string(),
                print,
                approval: None,
            };
            return Some((RemoteMessage::SwarmSteer(steer), target));
        }
        if let Some(i) = at(name, LET) {
            let k = stopped(c, feed).nth(i)?;
            let (cls, print) = (k.cls.clone(), swarm_feed::print_class(k));
            let class = SwarmClass { campaign, cls, op: "resume".to_string(), print, approval: None };
            return Some((RemoteMessage::SwarmClass(class), k.words.clone()));
        }
        if let Some(to) = name.strip_prefix(BATCH) {
            let held = held(c, feed);
            let titles: Vec<String> = held.iter().map(|r| format!("{}. {}", r.n, r.title)).collect();
            let ns: Vec<i32> = held.iter().map(|r| r.n).collect();
            let batch = SwarmReverseBatch {
                campaign,
                sampled: ns.iter().copied().filter(|n| c.spot.contains(n)).collect(),
                ns,
                to: to.to_string(),
                why: String::new(),
                print: swarm_feed::batch_print(&held),
                approval: None,
            };
            return (!held.is_empty()).then(|| (RemoteMessage::SwarmReverseBatch(batch), titles.join("\n")));
        }
        let agrees = name.starts_with(AGREE);
        let n: i32 = name.strip_prefix(if agrees { AGREE } else { TURN })?.parse().ok()?;
        let r = mine(c, feed).find(|r| r.n == n).filter(|r| turns(r))?;
        let why = self.whys.get(&n).filter(|_| !agrees).map_or("", |why| kotlin::trim(why));
        let to = match r.outcome.as_str() {
            _ if agrees => "agree",
            "kept" => "undo",
            _ => "keep",
        };
        let reverse = SwarmReverse {
            campaign,
            n,
            to: to.to_string(),
            why: why.to_string(),
            print: swarm_feed::print_row(r),
            approval: None,
            sampled: c.spot.contains(&n),
        };
        Some((RemoteMessage::SwarmReverse(reverse), r.title.clone()))
    }
}
