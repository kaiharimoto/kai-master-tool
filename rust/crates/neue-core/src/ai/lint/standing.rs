//! Whether a rule counts now, worked out from what is kept each time it is asked: by the mistakes it came of, the cards as they are,
//! what the app has proved and what the person said.

use crate::ai::take;
use crate::ai::web::one_line;
use crate::kotlin;
use crate::search::card_index::CardIndex;

use super::claim::{self, Claim};
use super::forms::{self, refuses};
use super::rule::{
    self, FORMS, Mistake, OFF, PERSON, PROOF, Rule, Rules, Says, Stopped, UNDONE, UNTRUE, WORDS, first_and_last,
};

/// Something kept, which a rule must not refuse.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    /// What to call it: "line-3, Lantern into Reed".
    pub name: String,
    /// The thing.
    pub claim: Claim,
    /// Where it stands, as a [`Mistake`] says it.
    pub place: String,
    /// When it was last written.
    pub when: i64,
    /// Whether it was said aloud or in passing, and not written down as what is so: then only a plain instruction is a word against a rule.
    pub spoken: bool,
}

/// What every rule is held to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Held {
    /// What a run of the app proves: of each, only what the run ran ([`Claim::proved`]) is asked.
    pub proved: Vec<Kept>,
    /// What the person said or wrote, in their words.
    pub said: Vec<Kept>,
}

/// How a rule stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// It refuses.
    Counts,
    /// Ai only thinks so, or the app noticed it: it marks what it would refuse, until the person says yes.
    Watches,
    /// It refuses nothing until the person has seen why: against something proved, which no yes outweighs, or against their words.
    Waits {
        /// In words.
        why: String,
        /// Whether a yes of the person's settles it.
        yes: bool,
    },
    /// It stopped by itself.
    Stopped(String),
    /// The person turned it off.
    Off,
    /// The person undid it.
    Undone,
    /// The app has not read its cards, or the rule is of a later version: nothing is known of it here.
    Unknown,
}

/// Whether and how `rule` counts now.
#[must_use]
pub fn stands(rule: &Rule, held: &Held, index: &CardIndex) -> Standing {
    let s = &rule.says;
    if rule.hand == UNDONE {
        return Standing::Undone;
    }
    if rule.hand == OFF {
        return Standing::Off;
    }
    if !FORMS.contains(&s.form.as_str()) || index.cards().is_empty() {
        return Standing::Unknown;
    }
    let waits = |why: String, yes: bool| Standing::Waits { why, yes };
    if let [first, ..] = forms::no_cards(s, index).as_slice() {
        return waits(format!("no card is called {first} any more"), false);
    }
    if s.form == UNTRUE && !s.quote.is_empty() && !s.cards.iter().all(|c| forms::quoted(c, &s.quote, index)) {
        return waits(format!("the text of {} has changed since", s.cards.join(" and ")), false);
    }
    if !rule.mistakes.iter().any(|m| refuses(s, &m.claim, index)) {
        return waits("it does not refuse the mistake it came from".into(), false);
    }
    // What a run proves is what the cards did, and never how it is told: a rule about words has nothing to fear of it.
    // Asked each time, so a proof that is gone holds nothing back; what is kept of it only tells why.
    if let Some(right) = held.proved.iter().find(|k| s.form != WORDS && refuses(s, &k.claim.proved(), index)) {
        return match rule.stopped.as_ref().filter(|x| x.proved) {
            Some(by) => Standing::Stopped(format!("{}: {}", by.why, right.name)),
            None => waits(format!("it would refuse what the app has proved: {}", right.name), false),
        };
    }
    // How the person talks is not how a guide is to be written, so their own words are no word against a rule about words. And a
    // yes given since they said it is their newer word.
    // Their saying a thing is no ruling and no run either, so nothing they say outweighs a rule that asks for one.
    let contrary = |k: &&Kept| match s.form.as_str() {
        WORDS | PROOF => false,
        _ if k.spoken => forms::instructs(s, &k.claim, index),
        _ => refuses(s, &k.claim, index),
    };
    // And the mistake itself is no word against the rule made of it, whatever is said of where it comes from since.
    let itself = |k: &&Kept| !k.place.is_empty() && rule.mistakes.iter().any(|m| m.place == k.place);
    let against = held.said.iter().filter(|k| k.when >= rule.yes && !itself(k)).find(contrary);
    if let Some(said) = against {
        return waits(format!("it would refuse what you said yourself: {}", said.name), true);
    }
    if let Some(stopped) = rule.stopped.as_ref().filter(|x| !x.proved && x.when >= rule.yes) {
        return Standing::Stopped(stopped.why.clone());
    }
    if rule::first_look(rule) { Standing::Watches } else { Standing::Counts }
}

/// What the rules say of something Ai wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Judged {
    /// The rules that refuse it, each by its id with what the one who wrote it is told.
    pub refused: Vec<(String, String)>,
    /// Those that only watch and would refuse it.
    pub watched: Vec<String>,
    /// Those that would refuse the very part a run of the engine proves: they refuse nothing, and are to be stopped ([`right`]).
    pub outdone: Vec<String>,
}

/// `claim` held to every rule that counts, and to those that watch.
#[must_use]
pub fn judge(rules: &Rules, held: &Held, index: &CardIndex, claim: &Claim) -> Judged {
    let (mut out, proved) = (Judged::default(), claim.proved());
    for (id, rule) in rules.rules.iter().filter(|(_, r)| refuses(&r.says, claim, index)) {
        match stands(rule, held, index) {
            // Proved as it stands, and a rule says otherwise: the evidence wins, and the rule is to stop.
            Standing::Counts if rule.says.form != WORDS && refuses(&rule.says, &proved, index) => {
                out.outdone.push(id.clone());
            }
            Standing::Counts => {
                let why = rule.mistakes.first().map(|m| m.why.as_str()).unwrap_or_default();
                out.refused.push((id.clone(), forms::refusal(&rule.says, why)));
            }
            Standing::Watches => out.watched.push(id.clone()),
            _ => {}
        }
    }
    out
}

/// What became of a rule that was to be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Made {
    /// A new one, by its id; how it stands is asked as of any.
    New(String),
    /// There was one that says the same, and it has the mistake now.
    Again(String),
    /// There was one the person had turned off or undone: it stays so, and has the mistake.
    Refused(String),
}

/// A rule made of a mistake. `from` is the caller's to say, by what happened: the person's own act, a proof of the app's, or Ai.
///
/// # Errors
///
/// It does not refuse the mistake, so it is not that rule; or it takes away what another rule rests on.
pub fn make(
    rules: &mut Rules,
    says: Says,
    from: &str,
    mistake: Mistake,
    held: &Held,
    index: &CardIndex,
) -> Result<Made, String> {
    if !refuses(&says, &mistake.claim, index) {
        let said = forms::sentence(&says);
        return Err(format!("this rule would not have stopped the mistake it is for: \u{201c}{said}\u{201d}"));
    }
    let (now, id) = (mistake.when, rule::id(&says));
    if let Some(was) = rules.rule(&id) {
        let mut rule = was.clone();
        // Whoever has less to say than the one a rule is from adds the mistake to it, and takes nothing of theirs away.
        let less = rule::rank(from) < rule::rank(&rule.from);
        if !less || rule.mistakes.len() < rule::MISTAKES {
            rule.mistakes.push(mistake);
        }
        rule.mistakes = first_and_last(rule.mistakes);
        // The card's text as it is now, where it is quoted anew: the quote is no part of what makes it this rule.
        if !says.quote.is_empty() && !less {
            rule.says.quote = says.quote;
        }
        let person = from == PERSON;
        let set = !rule.hand.is_empty();
        if person {
            // The person's newest word: it is theirs now, and on.
            (rule.from, rule.yes) = (PERSON.into(), now);
            if set {
                hand(&mut rule, "", now);
            }
        } else if rule::rank(from) > rule::rank(&rule.from) {
            rule.from = from.into();
        }
        rules.put(&id, rule);
        return Ok(if set && !person { Made::Refused(id) } else { Made::Again(id) });
    }
    // Two rules never refuse each other's grounds: what one quotes as true must not be what the other calls untrue.
    let grounds = |s: &Says| Claim { texts: vec![s.quote.clone()], cards: s.cards.clone(), ..Claim::default() };
    let clashes = |(_, r): &&(String, Rule)| {
        stands(r, held, index) == Standing::Counts
            && (refuses(&r.says, &grounds(&says), index) || refuses(&says, &grounds(&r.says), index))
    };
    if let Some((_, other)) = rules.rules.iter().find(clashes) {
        let other = forms::sentence(&other.says);
        return Err(format!("it goes against a rule there is: \u{201c}{other}\u{201d}"));
    }
    // The person's own is their word from the moment they made it.
    let yes = if from == PERSON { now } else { 0 };
    rules.put(&id, Rule { says, from: from.into(), made: now, yes, mistakes: vec![mistake], ..Rule::default() });
    Ok(Made::New(id))
}

/// Something proved right, or that the person kept or said: whichever rules refuse it stop at once. Their ids, for the person to be
/// told. The person's yes since sets one going again. A proof (`proved`) stops one for as long as it stands, which [`stands`] works
/// out from what is held: here it is only written down, and never over a word of the person's that stops the rule by itself.
pub fn right(
    rules: &mut Rules,
    claim: &Claim,
    (why, proved): (&str, bool),
    index: &CardIndex,
    now: i64,
) -> Vec<String> {
    let mut out = Vec::new();
    let claim = if proved { &claim.proved() } else { claim };
    for (id, rule) in rules.rules.iter_mut().filter(|(_, r)| r.hand.is_empty() && refuses(&r.says, claim, index)) {
        let said = rule.stopped.as_ref().is_some_and(|s| !s.proved && s.when >= rule.yes);
        if proved && (said || rule.says.form == WORDS) {
            continue;
        }
        let why = kotlin::trim(why).to_string();
        rule.stopped = Some(Stopped { why, claim: claim.clone(), proved, when: now });
        out.push(id.clone());
    }
    out
}

/// The person said something at `when`, in a conversation: where it plainly tells to make the very move a rule refuses, and they have not
/// said yes since, the rule stops. Their ids. Nothing else they say stops one: what sounds like it is most often said of Ai's repeating the
/// mistake, and Off is one press away.
pub fn heard(rules: &mut Rules, text: &str, index: &CardIndex, when: i64) -> Vec<String> {
    let claim = claim::of_speech(text);
    let mut out = Vec::new();
    for (id, rule) in &mut rules.rules {
        let newer = when > rule.yes.max(rule.made) && rule.stopped.as_ref().is_none_or(|s| s.proved || when > s.when);
        if newer && rule.hand.is_empty() && forms::instructs(&rule.says, &claim, index) {
            let why = format!("you said: \u{201c}{}\u{201d}", take(kotlin::trim(text), 200));
            rule.stopped = Some(Stopped { why, claim: claim.clone(), proved: false, when });
            out.push(id.clone());
        }
    }
    out
}

/// The person's yes: a rule that watches counts from now, and one that stopped or waited on their own words goes on.
pub fn yes(rule: &mut Rule, now: i64) {
    rule.yes = now;
    if !rule.hand.is_empty() {
        hand(rule, "", now);
    }
}

/// The person's Off or Undo. It is their newest word, whatever another device's clock said of the one before.
pub fn hand(rule: &mut Rule, hand: &str, now: i64) {
    (rule.hand, rule.hand_at) = (hand.to_string(), now.max(rule.hand_at.saturating_add(1)));
}

/// The rules as whoever writes for the deck is told them before it begins: what counts, and the reminders, which refuse nothing.
#[must_use]
pub fn brief(rules: &Rules, held: &Held, index: &CardIndex, most: usize) -> String {
    let mut counts: Vec<&(String, Rule)> =
        rules.rules.iter().filter(|(_, r)| stands(r, held, index) == Standing::Counts).collect();
    counts.sort_by_key(|(_, r)| std::cmp::Reverse((r.times(), r.made)));
    let over = counts.len().saturating_sub(most);
    let mut out: Vec<String> =
        counts.iter().take(most).map(|(_, r)| format!("- {}", one_line::joined(&forms::sentence(&r.says)))).collect();
    if !out.is_empty() {
        out.insert(0, "Rules of this deck. Code refuses what breaks one, so do not write it:".into());
    }
    if over > 0 {
        out.push(format!("({over} more: what breaks one of them is refused with the rule's words.)"));
    }
    let told: Vec<String> = rules
        .reminders
        .iter()
        .filter(|(_, r)| r.gone == 0)
        .map(|(_, r)| format!("- {}", one_line::joined(&r.words)))
        .collect();
    if !told.is_empty() {
        out.push("Mistakes made before, which no code can catch. Keep them in mind:".into());
        out.extend(told.into_iter().rev().take(most));
    }
    out.join("\n")
}
