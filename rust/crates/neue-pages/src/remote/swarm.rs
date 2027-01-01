//! Heavy Swarm on the phone (`SwarmPanel.kt`): one column and four tabs. **Now**: its state, its lanes, its spend, Pause and
//! Stop. **Guide**: what waits as a draft, and the marks that steer. **Decisions**: the advisor's journal, today's spot check
//! first. **Held**: what waits for the person, a batch at a time. Every decision is a signed message, its print worked out here
//! from what is shown, and every press called by what it is on: its campaign, or its own print.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::ai::remote::remote_messages::{
    RemoteMessage, SWARM_BATCH, SwarmClass, SwarmReverse, SwarmReverseBatch, SwarmRoute, SwarmStart, SwarmSteer,
};
use neue_core::ai::swarm::steer;
use neue_core::ai::swarm::swarm_feed::{self, CampaignCard, ClassCard, Row, SwarmFeed};
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::panel::{Asks, Pen};
use crate::parts::Writing;
use crate::shell::{App, Menu, Row as MenuRow};

const PREFIX: &str = "swarm:";
const CAMPAIGN: &str = "swarm:campaign";
const WORDS: &str = "swarm:words";
const WHY: &str = "swarm:why:";
const TABS: [&str; 4] = ["Now", "Guide", "Decisions", "Held"];
const FILTERS: [&str; 4] = ["All", "Outside", "Same model", "Unsure"];
const MARKS: [(&str, &str); 5] = [
    (steer::PRIORITY, "Priority"),
    (steer::DEEPER, "Deeper"),
    (steer::QUESTION, "Question"),
    (steer::WRONG, "Wrong"),
    (steer::ENOUGH, "Enough"),
];

/// Where the person is in it, and what they have written.
#[derive(Default)]
pub(super) struct Swarm {
    tab: usize,
    /// The campaign chosen; the first until one is.
    campaign: Rc<RefCell<Option<String>>>,
    filter: usize,
    target: String,
    words: String,
    /// By the decision's campaign and number.
    whys: HashMap<String, String>,
}

/// A decision's place in its campaign, whatever became of it since.
fn place(r: &Row) -> String {
    format!("{}/{}", r.campaign, r.n)
}

/// What a press names in `c`; none for one that is on another campaign.
fn within<'a>(c: &CampaignCard, at: &'a str) -> Option<&'a str> {
    at.strip_prefix(c.id.as_str())?.strip_prefix('/')
}

/// A decision that can be answered: one that stands, and that was made.
fn answerable(r: &Row) -> bool {
    !r.reversed && matches!(r.outcome.as_str(), "kept" | "undone" | "held")
}

/// What is held for the person, the oldest first, as many as one signature covers.
fn held(c: &CampaignCard, f: &SwarmFeed) -> Vec<Row> {
    let waits = |r: &&Row| r.campaign == c.id && swarm_feed::awaits(r);
    let mut held: Vec<Row> = f.journal.iter().filter(waits).cloned().collect();
    held.sort_by_key(|r| r.n);
    held.truncate(SWARM_BATCH);
    held
}

/// The classes paused for this campaign, or for all of them.
fn paused<'a>(c: &'a CampaignCard, f: &'a SwarmFeed) -> impl Iterator<Item = &'a ClassCard> {
    f.classes.iter().filter(|k| k.paused && (k.campaign == c.id || kotlin::is_blank(&k.campaign)))
}

impl Swarm {
    /// Whether the press called `name` is one of this section's.
    pub fn has(name: &str) -> bool {
        name.starts_with(PREFIX)
    }

    /// Whether it may ask something of the desk: all but what turns this page alone, so that one added later is counted.
    pub fn sends(name: &str) -> bool {
        let what = name.strip_prefix(PREFIX).and_then(|name| name.split_once(':')).map(|(what, _)| what);
        what.is_some_and(|what| !["tab", "filter", "target", "why"].contains(&what))
    }

    fn card<'a>(&self, f: &'a SwarmFeed) -> Option<&'a CampaignCard> {
        let chosen = self.campaign.borrow();
        f.campaigns.iter().find(|c| Some(&c.id) == chosen.as_ref()).or_else(|| f.campaigns.first())
    }

    /// The section; none where no campaign is.
    pub fn section(&self, pen: &Pen<'_>, f: &SwarmFeed) -> Option<Node> {
        let c = self.card(f)?;
        let kit = pen.kit;
        let mut parts = vec![
            kit.label("Heavy Swarm", false),
            pen.quiet("The advisor keeps or undoes what the swarm writes; every decision is yours to reverse."),
        ];
        if f.campaigns.len() > 1 {
            let menu = kit
                .choice_menu(&c.name)
                .pressing(Press::new(CAMPAIGN).caption("Campaign"))
                .outside(vec![Modifier::Describes("Campaign".into())]);
            parts.push(menu.named(CAMPAIGN));
        }
        parts.push(choice(pen, "swarm:tab:", &TABS, self.tab));
        parts.extend(match self.tab {
            0 => now(pen, c, f),
            1 => self.guide(pen, c, f),
            2 => self.decisions(pen, c, f),
            _ => waiting(pen, c, f),
        });
        let gap = kit.px((tokens().grid.unit * 2) as f32);
        Some(Node::column(gap, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    /// What waits as a draft, never drawn as the guide; and the marks.
    fn guide(&self, pen: &Pen<'_>, c: &CampaignCard, f: &SwarmFeed) -> Vec<Node> {
        let mine: Vec<_> = f.drafts.iter().filter(|d| d.campaign == c.id).collect();
        let mut parts =
            vec![pen.quiet("Status from the latest desktop sync. Open Guide to read the accepted chapters.")];
        if mine.is_empty() {
            parts.push(pen.quiet("No drafts wait."));
        }
        for d in mine.iter().rev().take(30) {
            let words = format!("Draft \u{b7} not kept \u{2014} {} ({})", d.title, d.outcome);
            parts.push(pen.clipped(&words, 2, Role::Text, false));
        }
        parts.push(pen.kit.label("Steer", false));
        parts.push(pen.quiet(
            "Marks move where the swarm works next; they never change a rating. Wrong with words is kept as your own words.",
        ));
        if c.targets.is_empty() {
            parts.push(pen.words("The desk has not listed what this campaign studies yet."));
        }
        let target = |t: &swarm_feed::Target| {
            let style = ActionStyle { toggled: Some(self.target == t.id), ..ActionStyle::default() };
            let words = String::from_utf16_lossy(&t.words.encode_utf16().take(40).collect::<Vec<_>>());
            pen.action(&format!("swarm:target:{}/{}", c.id, t.id), &words, style, None)
        };
        parts.push(pen.line(c.targets.iter().map(target).collect()));
        parts.push(pen.field(WORDS, "Your words", &self.words, "For Wrong or Question"));
        let known = c.targets.iter().any(|t| t.id == self.target);
        let why = (!known).then_some("Choose what it is on first");
        let marks = MARKS.iter().enumerate().map(|(at, (_, words))| {
            pen.action(&format!("swarm:mark:{}/{}/{at}", c.id, self.target), words, ActionStyle::default(), why)
        });
        parts.push(pen.line(marks.collect()));
        parts
    }

    fn decisions(&self, pen: &Pen<'_>, c: &CampaignCard, f: &SwarmFeed) -> Vec<Node> {
        let mut rows: Vec<&Row> = f.journal.iter().filter(|r| r.campaign == c.id).collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.n));
        let all = self.filter == 0;
        let mut parts = vec![choice(pen, "swarm:filter:", &FILTERS, self.filter)];
        let shown: Vec<&Row> = rows
            .iter()
            .copied()
            .filter(|r| match self.filter {
                1 => r.outside,
                2 => r.same_model,
                3 => (1..=3).contains(&r.sure),
                _ => true,
            })
            .collect();
        // Today's spot check first: drawn by the desk, so the rate it gives is a fair reading of the advisor.
        let spot: Vec<&Row> = rows.iter().copied().filter(|r| c.spot.contains(&r.n)).collect();
        if all && !spot.is_empty() {
            parts.push(pen.kit.label("Today's spot check", false));
            parts.push(pen.quiet("Look at these first: what you say of them is how the advisor is measured."));
            parts.extend(spot.iter().map(|r| self.decision(pen, r)));
            parts.push(pen.kit.label("Everything else", false));
        }
        if shown.is_empty() {
            parts.push(pen.quiet("Nothing here."));
        }
        let rest = shown.iter().filter(|r| !all || !c.spot.contains(&r.n)).take(40);
        parts.extend(rest.map(|r| self.decision(pen, r)));
        for k in paused(c, f) {
            parts.push(pen.words(&k.words));
            parts.push(pen.does(
                &format!("swarm:class:{}/{}", c.id, swarm_feed::print_class(k)),
                "Let the advisor decide these again",
            ));
        }
        parts
    }

    fn decision(&self, pen: &Pen<'_>, r: &Row) -> Node {
        let mut words = format!("{} by {}", r.outcome, r.by);
        if r.same_model {
            words.push_str(" \u{b7} judged by the model that wrote it");
        }
        if r.outside {
            words.push_str(" \u{b7} read from outside");
        }
        if r.sure > 0 {
            words.push_str(&format!(" \u{b7} sure {}/5", r.sure));
        }
        if r.reversed {
            words.push_str(" \u{b7} reversed");
        }
        let head = pen.clipped(&format!("{}. {}", r.n, r.title), 2, Role::TextMedium, false);
        let mut parts = vec![head, pen.words(&words)];
        parts.extend(r.reasons.iter().map(|why| pen.clipped(&format!("\u{2013} {why}"), 3, Role::Text, false)));
        if answerable(r) {
            let at = swarm_feed::print_row(r);
            let own = place(r);
            let why = self.whys.get(&own).map_or("", String::as_str);
            parts.push(pen.field(&format!("{WHY}{own}"), "Why", why, "The advisor reads it next time"));
            let (to, does) = if r.outcome == "kept" { ("undo", "Undo") } else { ("keep", "Keep") };
            parts.push(pen.line(vec![
                pen.does(&format!("swarm:agree:{at}"), "Agree"),
                pen.does(&format!("swarm:{to}:{at}"), does),
            ]));
        }
        pen.item(parts)
    }

    /// The menu the press called `name` opens, if it is one that does.
    pub fn menu(&self, f: &SwarmFeed, name: &str, under: &dyn Fn(&str) -> (f32, f32)) -> Option<Menu> {
        if name != CAMPAIGN {
            return None;
        }
        let now = self.card(f)?.id.clone();
        let row = |c: &CampaignCard| {
            let (chosen, id) = (Rc::clone(&self.campaign), c.id.clone());
            let choose = move |_: &mut App| *chosen.borrow_mut() = Some(id.clone());
            MenuRow::new(c.id.clone(), c.name.clone(), choose).chosen(c.id == now)
        };
        Some(Menu::new(CAMPAIGN, under(CAMPAIGN), f.campaigns.iter().map(row).collect()))
    }

    /// The field the press called `name` puts the keys in, if it is one.
    pub fn writes(&self, name: &str) -> Option<Writing> {
        if name == WORDS {
            return Some(Writing::new(WORDS, &self.words, false));
        }
        let of = name.strip_prefix(WHY)?;
        Some(Writing::new(name, self.whys.get(of).map_or("", String::as_str), false))
    }

    /// The field called `name` says `said` now.
    pub fn wrote(&mut self, name: &str, said: &str) {
        if name == WORDS {
            self.words = said.to_string();
        } else if let Some(of) = name.strip_prefix(WHY) {
            self.whys.insert(of.to_string(), said.to_string());
        }
    }

    /// What the press called `name` does: something here turned, or a message to send, which nothing is while one is on its
    /// way.
    pub fn chose(&mut self, f: &SwarmFeed, name: &str, busy: bool) -> Option<Asks> {
        let (what, at) = name.strip_prefix(PREFIX)?.split_once(':')?;
        let index = || at.parse::<usize>().ok();
        match what {
            "tab" => self.tab = index()?,
            "filter" => self.filter = index()?,
            "target" => self.target = within(self.card(f)?, at)?.to_string(),
            _ if !busy => return self.asks(f, what, at),
            _ => {}
        }
        None
    }

    fn asks(&mut self, f: &SwarmFeed, what: &str, at: &str) -> Option<Asks> {
        let c = self.card(f)?;
        let (campaign, print) = (c.id.clone(), swarm_feed::print_campaign(c));
        let reverse = |to: &str| {
            let r = f.journal.iter().find(|r| r.campaign == c.id && swarm_feed::print_row(r) == at)?;
            let why =
                self.whys.get(&place(r)).filter(|_| to != "agree").map_or("", |why| kotlin::trim(why)).to_string();
            let (n, to, sampled) = (r.n, to.to_string(), c.spot.contains(&r.n));
            let print = swarm_feed::print_row(r);
            let message = SwarmReverse { campaign: c.id.clone(), n, to, why, print, approval: None, sampled };
            Some((RemoteMessage::SwarmReverse(message), r.title.clone()))
        };
        match what {
            "do" => {
                let start = SwarmStart { campaign, op: within(c, at)?.to_string(), print, approval: None };
                Some((RemoteMessage::SwarmStart(start), c.name.clone()))
            }
            "order" => {
                let order = f.orders.iter().find(|order| Some(order.as_str()) == within(c, at))?.clone();
                let route = SwarmRoute { campaign, order, print, approval: None };
                Some((RemoteMessage::SwarmRoute(route), String::new()))
            }
            "mark" => {
                let (on, mark) = within(c, at)?.rsplit_once('/')?;
                let target = c.targets.iter().find(|t| t.id == on && t.id == self.target)?.id.clone();
                let (deck, mark) = (c.deck.clone(), MARKS.get(mark.parse::<usize>().ok()?)?.0.to_string());
                let target = kotlin::trim(&target).to_string();
                let words = kotlin::trim(&std::mem::take(&mut self.words)).to_string();
                let asked = target.clone();
                let steer = SwarmSteer { campaign, deck, target, mark, words, print, approval: None };
                Some((RemoteMessage::SwarmSteer(steer), asked))
            }
            "agree" | "undo" | "keep" => reverse(what),
            "class" => {
                let k = paused(c, f).find(|k| Some(swarm_feed::print_class(k).as_str()) == within(c, at))?;
                let (cls, op, print) = (k.cls.clone(), "resume".to_string(), swarm_feed::print_class(k));
                Some((
                    RemoteMessage::SwarmClass(SwarmClass { campaign, cls, op, print, approval: None }),
                    k.words.clone(),
                ))
            }
            "batch" => {
                let rows = held(c, f);
                let ns: Vec<i32> = rows.iter().map(|r| r.n).collect();
                let sampled = ns.iter().copied().filter(|n| c.spot.contains(n)).collect();
                let titles: Vec<String> = rows.iter().map(|r| format!("{}. {}", r.n, r.title)).collect();
                let (to, all) = at.split_once(':')?;
                let (to, why, print) = (to.to_string(), String::new(), swarm_feed::batch_print(&rows));
                // Every row it began on, and no other.
                if print != all {
                    return None;
                }
                let batch = SwarmReverseBatch { campaign, ns, to, why, print, approval: None, sampled };
                Some((RemoteMessage::SwarmReverseBatch(batch), titles.join("\n")))
            }
            _ => None,
        }
    }
}

/// Every option in view (`Choice.row`), its first word at the edge.
fn choice(pen: &Pen<'_>, prefix: &str, words: &[&str], chosen: usize) -> Node {
    let one = |(i, word): (usize, &&str)| {
        pen.kit.chosen_word(word, i == chosen, i == chosen).pressing(Press::new(format!("{prefix}{i}")))
    };
    pen.line(words.iter().enumerate().map(one).collect())
}

fn now(pen: &Pen<'_>, c: &CampaignCard, f: &SwarmFeed) -> Vec<Node> {
    let mut parts = vec![
        pen.medium(&format!("{}: {}", c.name, c.state)),
        pen.words(&format!(
            "{} running \u{b7} {} queued \u{b7} {} drafts waiting for the advisor \u{b7} {} held for you",
            c.running, c.queued, c.waiting, c.held
        )),
    ];
    if !kotlin::is_blank(&c.review) {
        parts.push(pen.words(&c.review));
    }
    if !kotlin::is_blank(&c.spend) {
        parts.push(pen.words(&c.spend));
    }
    let counts: Vec<String> = c.counts.0.iter().map(|(of, n)| format!("{n} {of}")).collect();
    parts.push(pen.words(&counts.join(" \u{b7} ")));
    let act = |op: &str| format!("swarm:do:{}/{op}", c.id);
    let mut does = Vec::new();
    match c.state.as_str() {
        "running" => does.push(pen.does(&act("pause"), "Pause")),
        "paused" => does.push(pen.does(&act("start"), "Go on")),
        _ => {}
    }
    if c.state != "stopped" {
        does.push(pen.does(&act("stop"), "Stop"));
    }
    parts.push(pen.line(does));
    if !f.orders.is_empty() {
        parts.push(pen.kit.label("Providers", false));
        parts.push(pen.quiet("An order saved on your desk: no connection or key is sent from here."));
        let orders = f.orders.iter().map(|order| pen.does(&format!("swarm:order:{}/{order}", c.id), order));
        parts.push(pen.line(orders.collect()));
    }
    parts
}

/// Held for the person: one signature over every title shown.
fn waiting(pen: &Pen<'_>, c: &CampaignCard, f: &SwarmFeed) -> Vec<Node> {
    let held = held(c, f);
    if held.is_empty() {
        return vec![pen.quiet("Nothing waits for you.")];
    }
    let mut parts = Vec::new();
    for r in &held {
        parts.push(pen.clipped(&format!("{}. {}", r.n, r.title), 2, Role::Text, false));
        let whys = r.reasons.iter().take(2);
        parts.extend(whys.map(|why| pen.clipped(&format!("\u{2013} {why}"), 2, Role::Text, false)));
    }
    let all = swarm_feed::batch_print(&held);
    parts.push(pen.line(vec![
        pen.does(&format!("swarm:batch:keep:{all}"), &format!("Keep these {}", held.len())),
        pen.does(&format!("swarm:batch:undo:{all}"), &format!("Undo these {}", held.len())),
    ]));
    parts
}
