//! The rules made of Ai's mistakes on a deck (IMPROVEMENTS 132), as the person sees them: each as one sentence, where it is from, how
//! often it refused, how it stands and why, with what they may do with it. Theirs alone: nothing of Ai's reaches this.

use neue_core::ai::lint::rule::{AI, NOTICED, OFF, PERSON, PROVED, Refused, Reminder, UNDONE};
use neue_core::ai::lint::standing::Standing;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use crate::lint::by_hand::{self, Hand, Listed, Ruled, Whole};
use crate::shell::App;

/// Every control of it begins with this.
pub(super) const OWN: &str = "ai:rule:";
/// The list, or what is known in its place.
const SHOW: &str = "ai:rule:show";
/// Then the rule's place in the list.
const YES: &str = "ai:rule:yes:";
const STOP: &str = "ai:rule:off:";
const UNDO: &str = "ai:rule:undo:";
/// Then the rule's place and the refused thing's, a colon between them.
const BACK: &str = "ai:rule:back:";
/// The same, for one that is only read.
const READ: &str = "ai:rule:read:";
/// Then the reminder's place.
const FORGET: &str = "ai:rule:forget:";

/// A deck's rules, for as long as its brain is open.
pub(super) struct Rulebook {
    deck: String,
    all: Result<Listed, String>,
    /// They stand in the place of what is known.
    shown: bool,
    note: Option<String>,
    /// The refused thing that stands open to be read, by its rule and its key.
    open: Option<(String, String)>,
}

impl Rulebook {
    pub fn of(app: &App, deck: &str) -> Self {
        Self { deck: deck.to_string(), all: by_hand::listed(app, deck), shown: false, note: None, open: None }
    }

    /// They are read again.
    pub fn look(&mut self, app: &App) {
        self.all = by_hand::listed(app, &self.deck);
    }

    /// The list put in the place of what is known.
    pub fn show(&mut self) {
        self.shown = true;
    }

    /// Whether the list stands in the place of what is known.
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// Whether there is anything to show.
    pub fn some(&self) -> bool {
        self.all.as_ref().map_or(true, |all| !(all.rules.is_empty() && all.reminders.is_empty() && all.later == 0))
    }

    pub fn chose(&mut self, app: &mut App, name: &str) {
        if name == SHOW {
            (self.shown, self.note, self.open) = (!self.shown, None, None);
            return;
        }
        if let Some(thing) = name.strip_prefix(READ) {
            let of = self.refused(thing);
            self.open = of.filter(|of| self.open.as_ref() != Some(of));
            return;
        }
        let at = |start: &str| name.strip_prefix(start)?.parse::<usize>().ok();
        let Ok(all) = &self.all else { return };
        let on = |r: &Ruled| (r.every, r.id.clone());
        let hand = [(YES, Hand::Yes), (STOP, Hand::Off), (UNDO, Hand::Undone)];
        let hand = hand.into_iter().find_map(|(start, hand)| Some((on(all.rules.get(at(start)?)?), hand)));
        let back = name.strip_prefix(BACK).and_then(|n| n.split_once(':')).and_then(|(rule, thing)| {
            let r = all.rules.get(rule.parse::<usize>().ok()?)?;
            let (key, _) = *r.rule.to_put_back().get(thing.parse::<usize>().ok()?)?;
            Some((on(r), key.to_string()))
        });
        let reminder = at(FORGET).and_then(|n| all.reminders.get(n)).map(|(every, id, _)| (*every, id.clone()));
        let said = if let Some(((every, id), hand)) = hand {
            by_hand::set(app, &self.deck, (every, &id), hand)
        } else if let Some(((every, id), key)) = back {
            by_hand::put_back(app, &self.deck, (every, &id), &key).map(|()| "Written now.".to_string())
        } else if let Some((every, id)) = reminder {
            by_hand::forget(app, &self.deck, (every, &id)).map(|()| String::new())
        } else {
            return;
        };
        self.note = Some(said.unwrap_or_else(|why| format!("Not done: {why}"))).filter(|w| !kotlin::is_blank(w));
        self.look(app);
    }

    /// The refused thing at "rule:thing": its rule's id and its own key.
    fn refused(&self, at: &str) -> Option<(String, String)> {
        let (rule, thing) = at.split_once(':')?;
        let r = self.all.as_ref().ok()?.rules.get(rule.parse::<usize>().ok()?)?;
        let (key, _) = *r.rule.to_put_back().get(thing.parse::<usize>().ok()?)?;
        Some((r.id.clone(), key.to_string()))
    }

    /// What stands over the list: its own action, and what came of the last press.
    pub fn over(&self, kit: &Kit) -> Vec<Node> {
        if !self.some() && !self.shown {
            return Vec::new();
        }
        let many = self.all.as_ref().map_or(0, |all| all.rules.len());
        let words = match (self.shown, many) {
            (true, _) => "Back to what it knows".to_string(),
            (_, 0) => "Rules".to_string(),
            (_, n) => format!("Rules ({n})"),
        };
        let action = kit.action(&words, ActionStyle::default()).pressing(Press::new(SHOW));
        let mut parts = vec![Node::row(0, Bias::START, vec![action]).outside(vec![kit.flush_start()])];
        parts.extend(self.note.iter().map(|words| kit.words(words, false, false)));
        parts
    }

    /// How many rows the list has.
    pub fn rows(&self) -> usize {
        self.all.as_ref().map_or(1, |all| 1 + all.rules.len() + all.reminders.len())
    }

    /// The row `at`: what the rules are, each rule, then each reminder.
    pub fn row(&self, kit: &Kit, name: &str, at: usize) -> Node {
        let all = match &self.all {
            Ok(all) => all,
            Err(why) => return kit.words(why, false, false),
        };
        let Some(at) = at.checked_sub(1) else {
            let mut about = format!(
                "Each is made of a mistake of {name}\u{2019}s. A rule only ever refuses what {name} writes; it changes nothing by itself."
            );
            if all.later > 0 {
                about.push_str(&format!(" {} of a later version of the app do nothing here.", all.later));
            }
            return kit.words(&about, false, true);
        };
        match all.rules.get(at) {
            Some(of) => rule(kit, name, of, (at, self.open.as_ref())),
            None => all
                .reminders
                .get(at - all.rules.len())
                .map_or_else(Node::space, |(_, _, r)| reminder(kit, r, at - all.rules.len())),
        }
    }
}

fn press(kit: &Kit, words: &str, name: String) -> Node {
    kit.action(words, ActionStyle::default()).pressing(Press::new(name))
}

/// How a rule stands, in a word.
fn word(how: &Standing) -> &'static str {
    match how {
        Standing::Counts => "refuses",
        Standing::Watches => "watches",
        Standing::Waits { .. } => "waits",
        Standing::Stopped(_) => "stopped",
        Standing::Off => "off",
        Standing::Undone => "undone",
        Standing::Unknown => "not known here",
    }
}

/// Where a rule is from, how often it refused and why it stands so.
fn about(name: &str, of: &Ruled) -> String {
    let from = match of.rule.from.as_str() {
        AI => format!("{name} thinks so"),
        NOTICED => "The app noticed the mistake".into(),
        PROVED => "The app proved the mistake".into(),
        _ => "Your correction".into(),
    };
    let refused = match of.rule.times() {
        0 => "refused nothing yet".to_string(),
        1 => "refused once".into(),
        n => format!("refused {n} times"),
    };
    let every = if of.every { " \u{b7} every deck" } else { "" };
    let why = match &of.stands {
        Standing::Watches => " \u{b7} it refuses once you say yes".to_string(),
        Standing::Waits { why, .. } | Standing::Stopped(why) => format!(" \u{b7} {why}"),
        _ => String::new(),
    };
    format!("{from}{every} \u{b7} {refused}{why}")
}

fn rule(kit: &Kit, name: &str, of: &Ruled, (at, open): (usize, Option<&(String, String)>)) -> Node {
    let ink = kit.nu_text(&of.says, Role::Text, kit.colors.ink, Some(4), TextAlign::Left);
    let (counts, rule_id) = (of.stands == Standing::Counts, of.id.clone());
    let mut parts = vec![
        Node::row(kit.px(8.0), Bias::CENTER, vec![kit.label(word(&of.stands), !counts), ink.weighted(1.0, true)]),
        kit.words(&about(name, of), false, true),
    ];
    let why = of.rule.mistakes.first().map(|m| kotlin::trim(&m.why)).filter(|w| !w.is_empty());
    // The app's own words are no quotation: a person's are, whoever's the rule is.
    let quoted = [PERSON, AI].contains(&of.rule.from.as_str());
    let why = why.map(|why| if quoted { format!("\u{201c}{why}\u{201d}") } else { why.to_string() });
    parts.extend(why.map(|why| kit.words(&why, false, true)));
    let yes = match of.rule.hand.as_str() {
        OFF => "Turn on",
        UNDONE => "Make it again",
        _ => "Let it refuse",
    };
    let mut actions: Vec<Node> = of.yes.then(|| press(kit, yes, format!("{YES}{at}"))).into_iter().collect();
    if of.rule.hand.is_empty() {
        actions.extend([press(kit, "Turn off", format!("{STOP}{at}")), press(kit, "Take away", format!("{UNDO}{at}"))]);
    }
    if !actions.is_empty() {
        parts.push(Node::flow_across(0, Bias::CENTER, 0, actions).outside(vec![kit.flush_start()]));
    }
    // While it refuses there is nothing to put back, only what it stopped to read.
    // It is written only by a press under all of it.
    let kept = |(thing, (key, r)): (usize, (&str, &Refused))| {
        let words = kit.words(&format!("Refused: {}{}", by_hand::gist(r), times(r)), false, true).weighted(1.0, true);
        let whole = by_hand::whole(r);
        let shown = open.is_some_and(|(rule, of)| *rule == rule_id && of == key);
        let read =
            whole.is_some().then(|| press(kit, if shown { "Close" } else { "Read it" }, format!("{READ}{at}:{thing}")));
        let row = Node::row(kit.px(8.0), Bias::CENTER, std::iter::once(words).chain(read).collect());
        let Some(whole) = whole.filter(|_| shown) else { return row };
        let mut parts =
            vec![row, kit.words(&came_from(&whole, of.another_devices.iter().any(|of| of == key)), false, false)];
        let line = |(deep, words): &(usize, String)| {
            let pad = Modifier::Padding(kit.px(12.0) * i32::try_from(*deep).unwrap_or(0), 0, 0, 0);
            kit.words(words, false, false).outside(vec![pad])
        };
        parts.extend(whole.lines.iter().map(line));
        if !counts {
            let put = press(kit, "Write it", format!("{BACK}{at}:{thing}"));
            parts.push(Node::row(0, Bias::START, vec![put]).outside(vec![kit.flush_start()]));
        }
        Node::column(kit.px(4.0), Bias::START, parts)
    };
    parts.extend(of.rule.to_put_back().into_iter().enumerate().map(kept));
    let long = of.rule.refused.0.iter().filter(|(_, r)| r.alone && r.held.is_empty());
    parts.extend(long.map(|(_, r)| kit.words(&format!("Refused: {}{}", by_hand::gist(r), times(r)), false, true)));
    Node::column(kit.px(4.0), Bias::START, parts)
}

/// Whose a refused thing is, and what they had read.
fn came_from(whole: &Whole, elsewhere: bool) -> String {
    let read = if whole.outside.is_empty() {
        String::new()
    } else {
        format!(", after reading outside the app: {}", whole.outside.join("; "))
    };
    let says = if elsewhere { "It was refused on another device, which says: " } else { "" };
    format!("{says}{} wrote it{read}. All of it:", whole.by)
}

fn times(r: &Refused) -> String {
    if r.times > 1 { format!(" ({} times)", r.times) } else { String::new() }
}

fn reminder(kit: &Kit, r: &Reminder, at: usize) -> Node {
    let words = kit.nu_text(&r.words, Role::Text, kit.colors.ink, Some(4), TextAlign::Left);
    Node::column(
        kit.px(4.0),
        Bias::START,
        vec![
            Node::row(kit.px(8.0), Bias::CENTER, vec![kit.label("reminder", true), words.weighted(1.0, true)]),
            kit.words("No code can catch this one: it is only told before the work begins.", false, true),
            Node::row(0, Bias::START, vec![press(kit, "Remove", format!("{FORGET}{at}"))])
                .outside(vec![kit.flush_start()]),
        ],
    )
}
