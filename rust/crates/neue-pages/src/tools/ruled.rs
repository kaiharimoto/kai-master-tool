//! `rule_draft` (IMPROVEMENTS 132): Ai fills in the form of a rule from a mistake it was told of. The app checks that the mistake is
//! one it made and that every field is real, and says whose the rule is: Ai's, which only watches until the person's yes. Nothing Ai
//! gives sets a yes, turns a rule on or off, or makes one the person's.

use neue_core::ai::ai_modes;
use neue_core::ai::chat::{AiSession, ChatTurn, Role};
use neue_core::ai::lint::claim::{self, Claim};
use neue_core::ai::lint::forms;
use neue_core::ai::lint::notice::{self, DRAFT, LONGEST, REMINDER, SIDING};
use neue_core::ai::lint::rule::{self, Mistake};
use neue_core::ai::lint::standing::{Made, Standing};
use neue_core::ai::memory::reflection;
use neue_core::ai::questions::tray::Asker;
use neue_core::ai::tool_spec;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::siding::deck_siding::Turn;

use super::decks::{DECK_IS_GONE, is_gone};
use super::{Answer, Desk, Group, Reply, files, learn, webs};
use crate::library::now;
use crate::lint::{self, drafted};
use crate::tray::ruling;

/// The tool.
pub(super) struct Ruled;

impl Group for Ruled {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        (name == DRAFT).then(|| drafts(desk, i).unwrap_or_else(|why| Answer::fail(format!("No rule: {why}."))).into())
    }
}

fn drafts(at: &mut Desk<'_>, i: &Object) -> Result<Answer, String> {
    let caller = at.caller;
    // A mistake is told where it was made. An agent, a study, a crew's root and Claude at the desk say theirs in their report.
    if !lint::in_conversation(caller) || caller.operator.is_some() || caller.within.in_crew {
        return Err("only the person's own conversation drafts one: say the mistake in your report".into());
    }
    let blind = at.mode().is_some_and(|mode| ai_modes::of(mode).blind);
    if blind {
        return Err("this session's answers are held out from what you learn".into());
    }
    let deck = learn::in_view(at).ok_or("no deck is in view: open the one it is about")?;
    if is_gone(at.app, &deck) {
        return Ok(Answer::fail(DECK_IS_GONE));
    }
    let field = |key: &str| tool_spec::string(i, key).map(kotlin::trim).unwrap_or_default();
    let said = field("said");
    let whole = if said.is_empty() { Some(String::new()) } else { persons_words(at, said) };
    let whole = whole.ok_or(
        "those are not the person's words in this conversation: copy them letter for letter, or leave said out",
    )?;
    if field("form") == REMINDER {
        return reminds(at, &deck, field("mistake"), field("sort"));
    }
    // Which deck across is meant, as a siding plan's is.
    let against = field("against");
    let across = if against.is_empty() { None } else { Some(webs::across(at.app, &deck, against)?) };
    let says = forms::fill(i, &at.app.builder.cards, &|_| across.clone())?;
    let (claim, place) = mistaken(at, &deck, (field("mistake"), field("going")), across.as_ref())?;
    let mistake = Mistake { claim, place, why: whole, when: now() };
    let (asked, why) = (says.clone(), mistake.why.clone());
    let new = drafted::by_ai(at.app, &deck, says, mistake)?;
    // One that only watches is no use until the person has seen it, so it asks. Where there is no room it is found in the list.
    let watches = !matches!(new.made, Made::Refused(_)) && new.stands == Standing::Watches;
    let run = at.talk.session.as_ref().map_or_else(String::new, |s| s.id.clone());
    let by = Asker { who: "ai".into(), run, task: String::new() };
    let waits = watches && ruling::asks(at.app, &deck, &asked, (&why, by, caller.outside.clone())).unwrap_or(false);
    let words = match (&new.made, &new.stands) {
        (Made::Refused(_), _) => "The person took this rule away before, and it stays so. Do not draft it again.".to_string(),
        (_, Standing::Counts) => "This rule was there already, and refuses it.".to_string(),
        (_, Standing::Watches) if waits => {
            "Drafted: it watches, and refuses nothing until the person says yes to it. They are asked, under Your yes or no. Tell them so."
                .to_string()
        }
        (_, Standing::Watches) => {
            "Drafted: it watches, and refuses nothing until the person says yes to it in your brain, under Rules. Tell them so.".to_string()
        }
        (_, Standing::Waits { why, .. } | Standing::Stopped(why)) => {
            format!("Drafted, and it waits: {why}. Tell the person: it is in your brain, under Rules.")
        }
        _ => "Drafted. It is in your brain, under Rules, for the person to look at.".to_string(),
    };
    Ok(Answer::ok(format!("{}\n{words}", new.says), format!("Drafted a rule: {}", new.says)))
}

/// What the person said in this conversation where `words` are: the whole of each sentence they are in, for a piece of one may say the
/// opposite.
fn persons_words(at: &Desk<'_>, words: &str) -> Option<String> {
    let turns = at.talk.session.as_ref().map_or(&[][..], |s| &s.turns);
    turns.iter().rev().flat_map(ChatTurn::person_words).find_map(|said| {
        let from = said.find(words)?;
        let ends = ['.', '!', '?', '\n'];
        let start = said[..from].rfind(ends).map_or(0, |i| i + 1);
        let to = from + words.len();
        let over = words.ends_with(ends);
        let end = if over { to } else { said[to..].find(ends).map_or(said.len(), |i| to + i + 1) };
        Some(kotlin::trim(&said[start..end]).to_string())
    })
}

/// The mistake as it stands, and where: an entry of the playbook, a plan Ai saved, or its own words in this conversation. What the
/// person wrote is no mistake of Ai's.
fn mistaken(
    at: &mut Desk<'_>,
    deck: &str,
    (what, going): (&str, &str),
    across: Option<&(String, String)>,
) -> Result<(Claim, String), String> {
    if kotlin::equals_ignore_case(what, SIDING) {
        let Some(across) = across else { return Err("say against which deck the plan is".into()) };
        let turn = match going {
            claim::FIRST => Turn::First,
            claim::SECOND => Turn::Second,
            _ => return Err("say whether the plan is for going first or second".into()),
        };
        return webs::plan_of_ais(at.app, deck, across, turn).map(|claim| (claim, SIDING.to_string()));
    }
    let entries = learn::view(at.app, deck).map(|book| book.entries).unwrap_or_default();
    if let Some(p) = entries.iter().find(|p| kotlin::equals_ignore_case(&p.id, what)) {
        if drafted::persons(p) {
            return Err(format!("{} is the person's own word: ask them, and change it if they say so", p.id));
        }
        // A run stands behind some of it, which the rule is held to as any is.
        return Ok((claim::of_run(p, &[], false), format!("playbook:{}", p.id)));
    }
    let turns = at.talk.session.as_ref().map_or(&[][..], |s| &s.turns);
    let own = turns.iter().rev().filter(|t| t.role == Role::Assistant).map(ChatTurn::text);
    // Of a long answer the paragraph alone.
    let part = own
        .filter_map(|text| kotlin::lines(&text).into_iter().find(|line| line.contains(what)).map(ToString::to_string));
    let part = Some(what).filter(|w| !w.is_empty()).and_then(|_| part.into_iter().next());
    part.map(|text| (claim::of_words(vec![text], Vec::new()), "chat".to_string())).ok_or_else(|| {
        "the mistake is not found: give a playbook entry's id, \"siding\", or your own words from one line of this conversation, letter for letter".to_string()
    })
}

/// A mistake that fits no form: told to whoever writes for the deck from now on, so never of a conversation that holds words from
/// outside the app.
fn reminds(at: &mut Desk<'_>, deck: &str, words: &str, sort: &str) -> Result<Answer, String> {
    let outside = |s: &AiSession| reflection::read_outside(s, false) || s.carried_from.is_some();
    if at.caller.within.read_outside || at.talk.session.as_ref().is_none_or(outside) {
        return Err("this conversation read from outside the app or goes on from another, so what it would remind you of is the person's to say".into());
    }
    let words = kotlin::lines(words).join(" ");
    let long = kotlin::length(&words) > LONGEST;
    if words.is_empty() || long || kotlin::length(sort) > 40 {
        return Err(format!("a reminder is one sentence of {LONGEST} characters at most, and its sort a word or two"));
    }
    let path = rule::path(deck);
    let mut rules = files::known_as(at.app, &path, rule::read)?;
    if notice::reminded(&rules) {
        return Err(format!(
            "{} reminders of yours stand already: the person can take some away in your brain",
            notice::REMINDERS
        ));
    }
    rules.remind(&words, sort, false, now());
    files::write(at.app, &path, &rule::write(&rules).map_err(|why| why.what)?)?;
    let said = "Kept as a reminder for whoever writes for this deck. It refuses nothing. The person can take it away in your brain, under Rules.";
    Ok(Answer::ok(said, "Kept a reminder of a mistake"))
}
