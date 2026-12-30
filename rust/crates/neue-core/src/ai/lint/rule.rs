//! A rule as it is kept, the deck's rules as a file, and two devices' copies of it made one.
//!
//! What this version does not know stays as it is: a rule of a form of a later version refuses nothing here and is handed on whole,
//! and so is a field added to a rule. A later version that narrows a form gives it a new name, or an older one would refuse too much.

use crate::ai::memory::ai_memory;
use crate::ai::{distinct, distinct_by, take};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Map, Typed};
use crate::kotlinx_class;
use crate::sha1;

use super::claim::{Claim, Move};

/// The folder under `ai/`.
pub const FOLDER: &str = "rules";
/// What stands in a deck's place for the rules of every deck.
pub const EVERY: &str = "every-deck";

/// Never this siding move.
pub const MOVE: &str = "never_move";
/// Not true of this card.
pub const UNTRUE: &str = "not_true";
/// Needs this proof first.
pub const PROOF: &str = "needs_proof";
/// Not a good enough source.
pub const SOURCE: &str = "not_source";
/// Never these words.
pub const WORDS: &str = "never_words";
/// The forms this version knows how to run.
pub const FORMS: [&str; 5] = [MOVE, UNTRUE, PROOF, SOURCE, WORDS];

/// The person corrected it.
pub const PERSON: &str = "person";
/// The app proved it.
pub const PROVED: &str = "proof";
/// The app noticed it, and what it makes of it is no proof: it watches, as Ai's own do.
pub const NOTICED: &str = "noticed";
/// Ai thinks so.
pub const AI: &str = "ai";

/// The person turned it off.
pub const OFF: &str = "off";
/// The person undid it: it is not made again of the same mistake.
pub const UNDONE: &str = "undone";

/// The most refusals kept in a rule, the newest; how many there were is counted on.
pub const REFUSALS: usize = 30;
/// The most mistakes kept in a rule.
pub const MISTAKES: usize = 10;
/// The longest a refused thing is kept to be put back. One that is longer is listed by its first words alone.
pub const HELD: usize = 12_000;
/// Reminders that stand together are a sign that a form is missing.
const ALIKE: usize = 3;

kotlinx_class! {
    /// What a rule says, which is all that makes it that rule.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Says {
        /// One of [`FORMS`].
        "form" => pub form: String = String::new(),
        /// The matchup it is of, by name; every one where there is none.
        "against" => pub against: String = String::new(),
        /// The same by its id in the library.
        "againstId" => pub against_id: String = String::new(),
        /// The turn it is of; both where there is none.
        "going" => pub going: String = String::new(),
        /// [`UNTRUE`], [`PROOF`]: the cards, as printed.
        "cards" => pub cards: Vec<String> = Vec::new(),
        /// [`MOVE`]: the cards that never go out, together where there are several.
        "out" => pub out: Vec<String> = Vec::new(),
        /// [`MOVE`]: the cards that never come in with them.
        "in" => pub into: Vec<String> = Vec::new(),
        /// The words that are not true, no source, or never to be written; for [`PROOF`], one word of which the claim has.
        "words" => pub words: String = String::new(),
        /// [`UNTRUE`]: what the card's text says of it, letter for letter. No part of its id: a card's text changes.
        "quote" => pub quote: String = String::new(),
        /// [`PROOF`]: `ruling`, `engine`, or either.
        "proof" => pub proof: String = String::new(),
        /// [`SOURCE`]: only of what an opponent plays.
        "theirs" => pub theirs: bool = false,
    }
}

kotlinx_class! {
    /// A mistake a rule came of.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Mistake {
        /// What was written.
        "claim" => pub claim: Claim = Claim::default(),
        /// Where: `siding`, `playbook:line-3`, `guide:c2`.
        "at" => pub place: String = String::new(),
        /// The person's own words of it, unchanged, or what proved it wrong.
        "why" => pub why: String = String::new(),
        /// When.
        "when" => pub when: i64 = 0,
    }
}

kotlinx_class! {
    /// Something a rule refused.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Refused {
        /// Where it was to go.
        "at" => pub place: String = String::new(),
        /// The thing itself as it came, to be put through the other checks again; nothing where it was too long to keep.
        "held" => pub held: String = String::new(),
        /// Its first words.
        "words" => pub words: String = String::new(),
        /// Whether nothing else refused it then.
        "alone" => pub alone: bool = false,
        /// How often.
        "times" => pub times: i32 = 1,
        /// When last.
        "when" => pub when: i64 = 0,
        /// When it was put through the other checks again.
        "back" => pub back: i64 = 0,
    }
}

kotlinx_class! {
    /// Why a rule stopped by itself.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Stopped {
        /// In words.
        "why" => pub why: String = String::new(),
        /// What it refused that proved right.
        "claim" => pub claim: Claim = Claim::default(),
        /// Whether the app proved it: then this only tells why, and what is proved now decides. Else the person said or kept it.
        "proved" => pub proved: bool = false,
        /// When.
        "when" => pub when: i64 = 0,
    }
}

kotlinx_class! {
    /// A rule. Whether it counts is no field of it: see [`super::standing`].
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Rule {
        /// What it says.
        "says" => pub says: Says = Says::default(),
        /// Whose it is: [`PERSON`], [`PROVED`], [`NOTICED`] or [`AI`].
        "from" => pub from: String = AI.to_string(),
        /// When it was made.
        "made" => pub made: i64 = 0,
        /// The mistakes it came of, the first first.
        "mistakes" => pub mistakes: Vec<Mistake> = Vec::new(),
        /// When the person last said yes to it.
        "yes" => pub yes: i64 = 0,
        /// [`OFF`], [`UNDONE`] or nothing.
        "hand" => pub hand: String = String::new(),
        /// When the person last set that.
        "handAt" => pub hand_at: i64 = 0,
        /// Why it stopped by itself, the last time it did.
        "stopped" => pub stopped: Option<Stopped> = None,
        /// What it refused, each thing by its print.
        "refused" => pub refused: Map<String, Refused> = Map::default(),
        /// What it would have refused while it only watched.
        "watched" => pub watched: Map<String, Refused> = Map::default(),
        /// How often it refused what is kept no more.
        "more" => pub more: i32 = 0,
    }
}

kotlinx_class! {
    /// A mistake that fits no form: told to whoever works on the deck, and no rule.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Reminder {
        /// In words.
        "words" => pub words: String = String::new(),
        /// What sort of mistake, in a word or two.
        "sort" => pub sort: String = String::new(),
        /// Whether the person said it.
        "person" => pub person: bool = false,
        /// When.
        "when" => pub when: i64 = 0,
        /// When the person took it away.
        "gone" => pub gone: i64 = 0,
    }
}

kotlinx_class! {
    /// A siding plan Ai saved, by which the app knows it for Ai's while it stands unchanged.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Wrote {
        /// The plan's print ([`plan_print`]).
        "print" => pub print: String = String::new(),
        /// When.
        "when" => pub when: i64 = 0,
    }
}

/// A deck's rules.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rules {
    /// Each by its id.
    pub rules: Vec<(String, Rule)>,
    /// The mistakes that fit no form, each by its print.
    pub reminders: Vec<(String, Reminder)>,
    /// The siding plans Ai saved, each by its matchup and turn.
    pub wrote: Vec<(String, Wrote)>,
    /// The file as it was read, with whatever of it this version does not know.
    whole: Object,
}

const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

/// `ai/`'s path to a deck's rules, or to those of [`EVERY`] deck.
#[must_use]
pub fn path(deck: &str) -> String {
    format!("{FOLDER}/{}.json", ai_memory::safe_id(deck))
}

/// The print of anything kept by its words.
fn print(words: &str) -> String {
    take(&sha1::of(words.as_bytes().to_vec()), 16)
}

/// The print of a siding plan's moves, whatever order they are in.
#[must_use]
pub fn plan_print(plan: &Move) -> String {
    let of = |cards: &[String]| {
        let mut names: Vec<String> = cards.iter().map(|c| super::forms::plain(c).join(" ")).collect();
        names.sort();
        names.join("+")
    };
    print(&format!("{}|{}|{}", plan.going, of(&plan.out), of(&plan.into)))
}

/// A rule's id: a print of what it says, so that the same rule is the same everywhere, whoever made it.
#[must_use]
pub fn id(says: &Says) -> String {
    let of = |s: &str| super::forms::plain(s).join(" ");
    let cards = |list: &[String]| {
        let mut names: Vec<String> = distinct(list.iter().map(|c| of(c)));
        names.sort();
        names.join("+")
    };
    // By the name where there is one: a list brought in again has another id and the same name.
    let against = if kotlin::is_blank(&says.against) { says.against_id.clone() } else { of(&says.against) };
    let theirs = if says.theirs { "theirs" } else { "" };
    let parts = [
        says.form.clone(),
        against,
        says.going.clone(),
        cards(&says.cards),
        cards(&says.out),
        cards(&says.into),
        of(&says.words),
        says.proof.clone(),
        theirs.to_string(),
    ];
    format!("rule-{}", print(&parts.join("|")))
}

impl Rules {
    /// A rule by its id.
    #[must_use]
    pub fn rule(&self, id: &str) -> Option<&Rule> {
        self.rules.iter().find(|(held, _)| held == id).map(|(_, r)| r)
    }

    /// `rule` in its place, or after the others.
    pub fn put(&mut self, id: &str, rule: Rule) {
        match self.rules.iter_mut().find(|(held, _)| held == id) {
            Some((_, held)) => *held = rule,
            None => self.rules.push((id.to_string(), rule)),
        }
    }

    /// How many rules the file holds that this version cannot run: of a form it does not know, or not to be read at all.
    #[must_use]
    pub fn unknown(&self) -> usize {
        let held = self.whole.get("rules").and_then(Element::as_object);
        let unread = held.map_or(0, |of| of.keys().filter(|k| self.rule(k).is_none()).count());
        unread + self.rules.iter().filter(|(_, r)| !FORMS.contains(&r.says.form.as_str())).count()
    }

    /// That Ai saved `plan` at `place`, a matchup and its turn.
    pub fn wrote(&mut self, place: &str, plan: &Move, now: i64) {
        let one = Wrote { print: plan_print(plan), when: now };
        match self.wrote.iter_mut().find(|(held, _)| held == place) {
            Some((_, held)) => *held = one,
            None => self.wrote.push((place.to_string(), one)),
        }
    }

    /// Whether the plan that stands at `place` is as Ai saved it.
    #[must_use]
    pub fn is_ais(&self, place: &str, plan: &Move) -> bool {
        let print = plan_print(plan);
        self.wrote.iter().any(|(held, w)| held == place && w.print == print)
    }

    /// A reminder kept, once.
    pub fn remind(&mut self, words: &str, sort: &str, person: bool, now: i64) {
        let id = print(&super::forms::plain(words).join(" "));
        if let Some((_, r)) = self.reminders.iter_mut().find(|(held, _)| *held == id) {
            r.person |= person;
            // Said again after it was taken away, by the person alone.
            if person && r.gone > 0 {
                (r.when, r.gone) = (now, 0);
            }
            return;
        }
        let (words, sort) = (kotlin::trim(words).to_string(), kotlin::trim(sort).to_string());
        self.reminders.push((id, Reminder { words, sort, person, when: now, gone: 0 }));
    }

    /// The sorts of mistake that fit no form [`ALIKE`] times or more: each is a form the app lacks.
    #[must_use]
    pub fn forms_wanting(&self) -> Vec<(String, usize)> {
        let sort = |r: &Reminder| super::forms::plain(&r.sort).join(" ");
        let held: Vec<String> = self.reminders.iter().filter(|(_, r)| r.gone == 0).map(|(_, r)| sort(r)).collect();
        distinct(held.iter().filter(|s| !s.is_empty()).cloned())
            .into_iter()
            .map(|s| (s.clone(), held.iter().filter(|h| **h == s).count()))
            .filter(|(_, n)| *n >= ALIKE)
            .collect()
    }
}

impl Rule {
    /// How often it refused.
    #[must_use]
    pub fn times(&self) -> i32 {
        self.refused.0.iter().fold(self.more, |n, (_, r)| n.saturating_add(r.times))
    }

    /// Something it refused, or while it only `watches` would have, kept once and counted.
    pub fn refuse(&mut self, watches: bool, place: &str, held: &str, alone: bool, now: i64) {
        let key = print(&format!("{place}\n{held}"));
        let list = if watches { &mut self.watched } else { &mut self.refused };
        if let Some((_, r)) = list.0.iter_mut().find(|(k, _)| *k == key) {
            (r.times, r.when, r.alone) = (r.times.saturating_add(1), now, alone);
        } else {
            let words = take(&kotlin::lines(held).join(" "), 160);
            let held = if kotlin::length(held) > HELD { String::new() } else { held.to_string() };
            list.0.push((key, Refused { place: place.to_string(), held, words, alone, times: 1, when: now, back: 0 }));
        }
        self.cut();
    }

    /// What it alone refused, to go through the other checks once it refuses no more.
    #[must_use]
    pub fn to_put_back(&self) -> Vec<(&str, &Refused)> {
        // Refused again since it was put back, it waits again.
        let waits = |r: &Refused| r.alone && (r.back == 0 || r.back < r.when) && !r.held.is_empty();
        let mut all: Vec<_> = self.refused.0.iter().filter(|(_, r)| waits(r)).map(|(k, r)| (k.as_str(), r)).collect();
        all.sort_by_key(|(_, r)| r.when);
        all
    }

    /// That one of them went through the other checks, whatever they said.
    pub fn put_back(&mut self, key: &str, now: i64) {
        self.refused.0.iter_mut().filter(|(k, _)| k == key).for_each(|(_, r)| r.back = now);
    }

    /// Only so much is kept: the newest.
    fn cut(&mut self) {
        let gone = newest(&mut self.refused.0);
        self.more = gone.iter().fold(self.more, |n, r| n.saturating_add(r.times));
        newest(&mut self.watched.0);
    }
}

/// Sorted by when, and no more than [`REFUSALS`]: what was let go.
fn newest(list: &mut Vec<(String, Refused)>) -> Vec<Refused> {
    list.sort_by(|a, b| a.1.when.cmp(&b.1.when).then_with(|| kotlin::compare(&a.0, &b.0)));
    let over = list.len().saturating_sub(REFUSALS);
    list.drain(..over).map(|(_, r)| r).collect()
}

/// A deck's rules read: none where there is a file and it does not read, which is never written over and never taken for no rules.
#[must_use]
pub fn read(text: Option<&str>) -> Option<Rules> {
    let Some(text) = text.filter(|t| !kotlin::is_blank(t)) else { return Some(Rules::default()) };
    let Ok(Element::Object(whole)) = json::parse_strict(text) else { return None };
    let held = |key: &str| match whole.get(key) {
        None => Some(Object::default()),
        Some(Element::Object(of)) => Some(of.clone()),
        Some(_) => None,
    };
    let (rules, reminders, wrote) = (held("rules")?, held("reminders")?, held("wrote")?);
    let mut rules = each::<Rule>(&rules);
    rules.sort_by(|a, b| a.1.made.cmp(&b.1.made).then_with(|| kotlin::compare(&a.0, &b.0)));
    let mut reminders = each::<Reminder>(&reminders);
    reminders.sort_by(|a, b| a.1.when.cmp(&b.1.when).then_with(|| kotlin::compare(&a.0, &b.0)));
    Some(Rules { rules, reminders, wrote: each::<Wrote>(&wrote), whole })
}

fn each<T: Typed>(of: &Object) -> Vec<(String, T)> {
    of.entries().filter_map(|(k, e)| Some((k.to_string(), kotlinx::from_tree(e, &JSON).ok()?))).collect()
}

/// The rules as the file holds them, over what it held: what this version does not know is written back as it was. Its keys are in
/// one order whoever writes it, or two devices would go on sending each other the same rules.
///
/// # Errors
///
/// A number that no document can hold, in what was there.
pub fn write(rules: &Rules) -> Result<String, Failure> {
    let mut whole = rules.whole.clone();
    over(&mut whole, "rules", &rules.rules)?;
    over(&mut whole, "reminders", &rules.reminders)?;
    if !rules.wrote.is_empty() {
        over(&mut whole, "wrote", &rules.wrote)?;
    }
    json::write(&in_order(&Element::Object(whole))).map_err(|why| Failure::new(why.to_string()))
}

fn in_order(e: &Element) -> Element {
    match e {
        Element::Object(of) => {
            let mut keys: Vec<&str> = of.keys().collect();
            keys.sort_by(|a, b| kotlin::compare(a, b));
            let mut out = Object::default();
            for k in keys {
                out.put(k, of.get(k).map_or(Element::Null, in_order));
            }
            Element::Object(out)
        }
        Element::Array(all) => Element::Array(all.iter().map(in_order).collect()),
        other => other.clone(),
    }
}

fn over<T: Typed>(whole: &mut Object, key: &str, all: &[(String, T)]) -> Result<(), Failure> {
    let mut held = whole.get(key).and_then(Element::as_object).cloned().unwrap_or_default();
    for (id, one) in all {
        let Element::Object(new) = one.write(&JSON)? else { continue };
        let was = held.get(id).and_then(Element::as_object).cloned().unwrap_or_default();
        held.put(id, Element::Object(laid(was, &new)));
    }
    whole.put(key, Element::Object(held));
    Ok(())
}

/// `new` laid over `was`: every field `new` has, and those of `was` it does not.
fn laid(mut was: Object, new: &Object) -> Object {
    for (k, v) in new.entries() {
        // What a rule says is read as one thing, so a field of a later version in it is kept too.
        let v = match (k, was.get(k), v) {
            ("says", Some(Element::Object(held)), Element::Object(v)) => Element::Object(laid(held.clone(), v)),
            _ => v.clone(),
        };
        was.put(k, v);
    }
    was
}

/// Two devices' copies of a deck's rules as one: every rule of both, and of one rule every mistake and refusal and the person's
/// newest word. What this version does not know is the side's that changed it since `base`. None where one does not read. The same
/// whichever is `mine`, so that both devices write the same.
#[must_use]
pub fn merge(base: Option<&str>, mine: &str, theirs: &str) -> Option<String> {
    let (m, t) = (read(Some(mine))?, read(Some(theirs))?);
    let mut out = Rules {
        whole: joined(&base.and_then(|b| read(Some(b))).unwrap_or_default().whole, &m.whole, &t.whole),
        ..Rules::default()
    };
    let ids = |key: &str| distinct(entries(&m, key).keys().chain(entries(&t, key).keys()).map(String::from));
    for k in ids("rules") {
        match (m.rule(&k), t.rule(&k)) {
            _ if stands_whole(&mut out.whole, "rules", &k, (&m, m.rule(&k).is_some()), (&t, t.rule(&k).is_some())) => {}
            (Some(a), Some(b)) => out.rules.push((k, one_rule(a, b))),
            (a, b) => out.rules.extend(a.or(b).map(|r| (k, r.clone()))),
        }
    }
    for k in ids("reminders") {
        let of = |r: &Rules| r.reminders.iter().find(|(held, _)| *held == k).map(|(_, r)| r.clone());
        match (of(&m), of(&t)) {
            (a, b) if stands_whole(&mut out.whole, "reminders", &k, (&m, a.is_some()), (&t, b.is_some())) => {}
            (Some(a), Some(b)) => out.reminders.push((k, one_reminder(&a, &b))),
            (a, b) => out.reminders.extend(a.or(b).map(|r| (k, r))),
        }
    }
    for k in ids("wrote") {
        let of = |r: &Rules| r.wrote.iter().find(|(held, _)| *held == k).map(|(_, w)| w.clone());
        match (of(&m), of(&t)) {
            (a, b) if stands_whole(&mut out.whole, "wrote", &k, (&m, a.is_some()), (&t, b.is_some())) => {}
            (Some(a), Some(b)) => out.wrote.push((k, later(&a, &b, |w| w.when).clone())),
            (a, b) => out.wrote.extend(a.or(b).map(|w| (k, w))),
        }
    }
    write(&out).ok()
}

fn entries(of: &Rules, key: &str) -> Object {
    of.whole.get(key).and_then(Element::as_object).cloned().unwrap_or_default()
}

/// Whether one side holds entry `k` in a shape this version cannot read: a later version's, which then stands as it is there, and
/// never half of it beside half of the other's.
fn stands_whole(whole: &mut Object, key: &str, k: &str, mine: (&Rules, bool), theirs: (&Rules, bool)) -> bool {
    let unread = |(of, reads): (&Rules, bool)| entries(of, key).get(k).filter(|_| !reads).cloned();
    let later = match (unread(mine), unread(theirs)) {
        (Some(a), Some(b)) => greater(&json::to_text(&in_order(&a)), &json::to_text(&in_order(&b)), &a, &b).clone(),
        (a, b) => match a.or(b) {
            Some(one) => one,
            None => return false,
        },
    };
    let mut all = whole.get(key).and_then(Element::as_object).cloned().unwrap_or_default();
    all.put(k, later);
    whole.put(key, Element::Object(all));
    true
}

/// Two objects key by key; where they differ, the one that is not as it was, and of two that are not the greater text.
fn joined(was: &Object, a: &Object, b: &Object) -> Object {
    let keys = distinct(a.keys().chain(b.keys()).map(String::from));
    let text = |e: &Element| json::to_text(&in_order(e));
    let mut out = Object::default();
    for k in keys {
        let v = match (a.get(&k), b.get(&k)) {
            (Some(Element::Object(a)), Some(Element::Object(b))) => {
                let was = was.get(&k).and_then(Element::as_object).cloned().unwrap_or_default();
                Element::Object(joined(&was, a, b))
            }
            (Some(a), Some(b)) if was.get(&k) == Some(a) => b.clone(),
            (Some(a), Some(b)) if was.get(&k) == Some(b) => a.clone(),
            (Some(a), Some(b)) => greater(&text(a), &text(b), a, b).clone(),
            (a, b) => a.or(b).cloned().unwrap_or(Element::Null),
        };
        out.put(k, v);
    }
    out
}

fn greater<'a, T>(a: &str, b: &str, of_a: &'a T, of_b: &'a T) -> &'a T {
    if kotlin::compare(a, b).is_lt() { of_b } else { of_a }
}

/// The later of two, and of two at one time the one with the greater words.
fn later<'a, T: Typed>(a: &'a T, b: &'a T, when: impl Fn(&T) -> i64) -> &'a T {
    match when(a).cmp(&when(b)) {
        std::cmp::Ordering::Less => b,
        std::cmp::Ordering::Greater => a,
        std::cmp::Ordering::Equal => {
            let text = |t: &T| kotlinx::encode(t, &JSON).unwrap_or_default();
            greater(&text(a), &text(b), a, b)
        }
    }
}

/// Whether a rule only watches until the person has said yes: every one but theirs and what is proved, and so one whose maker is
/// not known here.
pub(super) fn first_look(rule: &Rule) -> bool {
    rule.yes == 0 && ![PERSON, PROVED].contains(&rule.from.as_str())
}

/// How much whoever a rule is from has to say: the person the most.
pub(super) fn rank(from: &str) -> usize {
    [AI, NOTICED, PROVED, PERSON].iter().position(|w| *w == from).unwrap_or(0)
}

fn one_rule(a: &Rule, b: &Rule) -> Rule {
    let hand = later(a, b, |r| r.hand_at);
    let stopped = match (&a.stopped, &b.stopped) {
        // The person's word decides something, and a proof kept here only tells why.
        (Some(x), Some(y)) if x.proved != y.proved => Some(if x.proved { y.clone() } else { x.clone() }),
        (Some(x), Some(y)) => Some(later(x, y, |s| s.when).clone()),
        (x, y) => x.clone().or_else(|| y.clone()),
    };
    let mut mistakes: Vec<Mistake> = a.mistakes.iter().chain(&b.mistakes).cloned().collect();
    mistakes.sort_by_key(|m| (m.when, m.place.clone(), kotlinx::encode(m, &JSON).unwrap_or_default()));
    // What stands before the oldest either keeps, where it let some go, is counted there already: counted again, each join of the
    // same two would add to it.
    let line = |r: &Rule| r.refused.0.iter().map(|(k, x)| (x.when, k.clone())).min().filter(|_| r.more > 0);
    let from = line(a).max(line(b));
    let mut refused = both(&a.refused, &b.refused).0;
    refused.retain(|(k, r)| from.as_ref().is_none_or(|from| (r.when, k) >= (from.0, &from.1)));
    let mut out = Rule {
        says: newest_says(a, b).clone(),
        from: if rank(&a.from) < rank(&b.from) { b.from.clone() } else { a.from.clone() },
        made: a.made.min(b.made),
        mistakes: first_and_last(distinct(mistakes)),
        yes: a.yes.max(b.yes),
        hand: hand.hand.clone(),
        hand_at: hand.hand_at,
        stopped,
        refused: Map(refused),
        watched: both(&a.watched, &b.watched),
        more: a.more.max(b.more),
    };
    out.cut();
    out
}

/// The words of the one that was made or said again last, whose quote is the newer; of two at one time the greater.
fn newest_says<'a>(a: &'a Rule, b: &'a Rule) -> &'a Says {
    let of = |r: &Rule| (r.mistakes.iter().map(|m| m.when).max(), kotlinx::encode(&r.says, &JSON).unwrap_or_default());
    let ((at_a, a_says), (at_b, b_says)) = (of(a), of(b));
    match at_a.cmp(&at_b) {
        std::cmp::Ordering::Less => &b.says,
        std::cmp::Ordering::Greater => &a.says,
        std::cmp::Ordering::Equal => greater(&a_says, &b_says, &a.says, &b.says),
    }
}

/// The first mistake, which the rule is tested on, and the last ones.
pub(super) fn first_and_last(all: Vec<Mistake>) -> Vec<Mistake> {
    let over = all.len().saturating_sub(MISTAKES);
    all.into_iter().enumerate().filter(|(i, _)| *i == 0 || *i > over).map(|(_, m)| m).collect()
}

fn both(a: &Map<String, Refused>, b: &Map<String, Refused>) -> Map<String, Refused> {
    let one = |k: &String| {
        let of = |m: &Map<String, Refused>| m.0.iter().find(|(held, _)| held == k).map(|(_, r)| r.clone());
        match (of(a), of(b)) {
            (Some(x), Some(y)) => {
                let last = later(&x, &y, |r| r.when);
                Some(Refused { times: x.times.max(y.times), back: x.back.max(y.back), ..last.clone() })
            }
            (x, y) => x.or(y),
        }
    };
    let keys = distinct_by(a.0.iter().chain(&b.0).map(|(k, _)| k.clone()), Clone::clone);
    Map(keys.iter().filter_map(|k| Some((k.clone(), one(k)?))).collect())
}

fn one_reminder(a: &Reminder, b: &Reminder) -> Reminder {
    let last = later(a, b, |r| r.when.max(r.gone)).clone();
    Reminder { person: a.person || b.person, ..last }
}
