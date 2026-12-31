//! What the person does with a deck's rules, and they alone: a rule off or on again, one undone, and what it alone refused put
//! through the other checks. No tool, no action and no setting reaches this (`tests/lint_law.rs`).
//!
//! What comes back never takes the place of anything: an entry is added, a plan goes in where none stands, a chapter where there is none.
//! The rest is shown for the person to have written anew. What an agent or a study wrote may rest on words from outside the app, so it
//! comes back by a press on it alone, which is the person's Keep of it.

use neue_core::ai::chat::{AiSession, MODE_WRITE};
use neue_core::ai::lint::claim::Claim;
use neue_core::ai::lint::forms;
use neue_core::ai::lint::rule::{self, Mistake, OFF, PERSON, Refused, Reminder, Rule, Rules, Says, UNDONE};
use neue_core::ai::lint::standing::{self, Made, Standing};
use neue_core::ai::report::book::guide_book;
use neue_core::ai::web::one_line;
use neue_core::json::{Element, Object, parse};
use neue_core::kotlin;

use super::{EVERY, of};
use crate::library::now;
use crate::shell::App;
use crate::tools::{self, Caller, Desk, Group, Reply, Talk, files, units};
use crate::tray;

/// What the person may do with a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hand {
    /// Yes to it: on again, or going on.
    Yes,
    /// Off for now.
    Off,
    /// Undone: it is not made again but by them.
    Undone,
}

/// A rule as the person sees it.
pub(crate) struct Ruled {
    /// Whether it is of every deck.
    pub every: bool,
    /// Its id.
    pub id: String,
    /// It.
    pub rule: Rule,
    /// What it says, as one sentence.
    pub says: String,
    /// How it stands now.
    pub stands: Standing,
    /// Whether their yes would have it refuse.
    pub yes: bool,
    /// Which of what it refused another device tells of: what is said of who wrote it is that device's word.
    pub another_devices: Vec<String>,
}

/// A deck's rules and those of every deck, as the person sees them.
#[derive(Default)]
pub(crate) struct Listed {
    /// What wants the person first, then what refuses, then what does nothing, the newest first in each.
    pub rules: Vec<Ruled>,
    /// The mistakes that fit no form: whether each is of every deck, its id and it.
    pub reminders: Vec<(bool, String, Reminder)>,
    /// How many rules of a later version of the app there are.
    pub later: usize,
}

/// The rules of `deck` to be shown.
///
/// # Errors
///
/// They do not read, in words.
pub(crate) fn listed(app: &App, deck: &str) -> Result<Listed, String> {
    let all = of(app, deck).map_err(|_| unreadable())?;
    let mut out = Listed::default();
    let here = super::all_here(app, deck);
    let another_devices = |rule: &Rule| {
        let ours = |held: &str| here.contains(&super::print_here(held));
        rule.to_put_back().iter().filter(|(_, r)| !ours(&r.held)).map(|(key, _)| (*key).to_string()).collect()
    };
    for (every, rules) in [(false, &all.own), (true, &all.every)] {
        for (id, rule) in &rules.rules {
            let stands = |rule: &Rule| standing::stands(rule, &all.held, &app.builder.cards);
            let mut said = rule.clone();
            standing::yes(&mut said, now());
            let how = stands(rule);
            out.rules.push(Ruled {
                every,
                id: id.clone(),
                says: forms::sentence(&rule.says),
                yes: how != Standing::Counts && stands(&said) == Standing::Counts,
                another_devices: another_devices(rule),
                rule: rule.clone(),
                stands: how,
            });
        }
        let stands = rules.reminders.iter().filter(|(_, r)| r.gone == 0);
        out.reminders.extend(stands.map(|(id, r)| (every, id.clone(), r.clone())));
        out.later += rules.unknown();
    }
    let rank = |how: &Standing| match how {
        Standing::Waits { .. } | Standing::Stopped(_) | Standing::Watches => 0,
        Standing::Counts => 1,
        Standing::Off | Standing::Undone | Standing::Unknown => 2,
    };
    out.rules.sort_by_key(|r| (rank(&r.stands), std::cmp::Reverse(r.rule.made)));
    Ok(out)
}

fn unreadable() -> String {
    "This deck\u{2019}s rules could not be read, so nothing of Ai\u{2019}s is written for it until they can. The file is left as it is."
        .to_string()
}

/// The rules of `home` read, changed by `does` and written.
fn changed<R>(app: &App, home: &str, does: impl FnOnce(&mut Rules) -> Option<R>) -> Result<R, String> {
    let path = rule::path(home);
    let mut rules = files::known_as(app, &path, rule::read).map_err(|_| unreadable())?;
    let done = does(&mut rules).ok_or("The rule is not there any more.")?;
    files::write(app, &path, &rule::write(&rules).map_err(|why| why.what)?)?;
    Ok(done)
}

fn home(deck: &str, every: bool) -> &str {
    if every { EVERY } else { deck }
}

/// The person's word on rule `id`; and where it refuses no more, what it alone refused goes through the other checks. What came of it,
/// in words.
///
/// # Errors
///
/// Nothing was changed, and why.
pub(crate) fn set(app: &mut App, deck: &str, (every, id): (bool, &str), hand: Hand) -> Result<String, String> {
    let waits: Vec<(String, bool)> = changed(app, home(deck, every), |rules| {
        let mut rule = rules.rule(id)?.clone();
        match hand {
            Hand::Yes => standing::yes(&mut rule, now()),
            Hand::Off => standing::hand(&mut rule, OFF, now()),
            Hand::Undone => standing::hand(&mut rule, UNDONE, now()),
        }
        let ours = |deck: &str, held: &str| super::all_here(app, deck).contains(&super::print_here(held));
        let here = |held: &str| by_itself(held).is_some_and(|for_deck| ours(&for_deck, held));
        let waits = rule.to_put_back().iter().map(|(key, r)| (key.to_string(), here(&r.held))).collect();
        rules.put(id, rule);
        Some(waits)
    })?;
    tray::ruling::settled(app, deck, id);
    if hand == Hand::Yes {
        return Ok(String::new());
    }
    let (mut back, mut stays) = (0, Vec::new());
    // The newest first: of two plans for one matchup the later one is the better.
    for (key, _) in waits.iter().rev().filter(|(_, by_itself)| *by_itself) {
        match put_back(app, deck, (every, id), key) {
            Ok(()) => back += 1,
            Err(why) => stays.push(why),
        }
    }
    let mut said = match back {
        0 => String::new(),
        1 => "One thing it had refused is written now.".to_string(),
        n => format!("{n} things it had refused are written now."),
    };
    if let Some(first) = stays.first() {
        let more = if stays.len() > 1 { format!(" ({} more)", stays.len() - 1) } else { String::new() };
        let between = if said.is_empty() { "" } else { " " };
        said = format!("{said}{between}Not written: {first}{more}");
    }
    Ok(said)
}

/// The person marked something of Ai's wrong: a rule made of it, theirs. What it says and how it stands, in words.
///
/// # Errors
///
/// It is no rule, and why; nothing was changed.
pub(crate) fn make(app: &App, deck: &str, says: Says, mistake: Mistake, for_every: bool) -> Result<String, String> {
    let all = of(app, deck).map_err(|_| unreadable())?;
    // The first rule of a deck finds nothing read yet of what it is to be held to.
    let held = super::held(app, deck);
    let cards = &app.builder.cards;
    let sentence = forms::sentence(&says);
    let home = forms::home(&says, cards, deck, for_every).to_string();
    let mut rules = if home == EVERY { all.every } else { all.own };
    let (Made::New(id) | Made::Again(id) | Made::Refused(id)) =
        standing::make(&mut rules, says, PERSON, mistake, &held, cards)?;
    let stands = rules.rule(&id).map(|r| standing::stands(r, &held, cards));
    files::write(app, &rule::path(&home), &rule::write(&rules).map_err(|why| why.what)?)?;
    Ok(match stands {
        Some(Standing::Waits { why, .. }) => {
            format!("The rule waits: {why}. It is in Ai\u{2019}s brain, under the deck\u{2019}s rules.")
        }
        _ => sentence,
    })
}

/// The person sided it so themselves, from `before` to `after`: whichever rules refuse what they did now and did not before stop at
/// once. Those rules, each as its sentence.
pub(crate) fn sided(app: &App, deck: &str, before: &Claim, after: &Claim) -> Vec<String> {
    let cards = &app.builder.cards;
    let mut stopped = Vec::new();
    for home in [deck, EVERY] {
        let said = changed(app, home, |rules| {
            let news: Vec<String> = rules
                .rules
                .iter()
                .filter(|(_, r)| r.hand.is_empty() && !forms::refuses(&r.says, before, cards))
                .map(|(id, _)| id.clone())
                .collect();
            let mut now_so = rules.clone();
            let ids = standing::right(&mut now_so, after, ("you sided it so yourself", false), cards, now());
            let ids: Vec<&String> = ids.iter().filter(|id| news.contains(id)).collect();
            for id in &ids {
                rules.put(id, now_so.rule(id)?.clone());
            }
            let said = |id: &&String| rules.rule(id).map(|r| forms::sentence(&r.says));
            (!ids.is_empty()).then(|| ids.iter().filter_map(said).collect::<Vec<_>>())
        });
        stopped.extend(said.unwrap_or_default());
    }
    stopped
}

/// The deck of what was refused, where it may come back with no press on it: the conversation on the panel wrote it, and no agent and no
/// study. Whether it was here is asked apart: a file that came by sync says what it likes.
fn by_itself(held: &str) -> Option<String> {
    let Ok(Element::Object(call)) = parse(held) else { return None };
    let own = call.get("byItself").and_then(Element::content) == Some("true");
    call.get("deck").and_then(Element::content).filter(|_| own).map(String::from)
}

/// What was refused as the person reads it before they have it written: whose it is, what they had read outside the app, and every word
/// that would be written.
pub(crate) struct Whole {
    /// Who wrote it.
    pub by: String,
    /// What they had read outside; none where nothing is known of it.
    pub outside: Vec<String>,
    /// All of it, a line a field, each with how deep it stands.
    pub lines: Vec<(usize, String)>,
}

/// `r` whole; none where it is not kept as a call.
pub(crate) fn whole(r: &Refused) -> Option<Whole> {
    let Ok(Element::Object(call)) = parse(&r.held) else { return None };
    let by = call.get("by").and_then(Element::content).map(one_line::joined).filter(|by| !by.is_empty());
    let outside = match call.get("outside") {
        Some(Element::Array(all)) => all.iter().filter_map(Element::content).map(one_line::joined).collect(),
        _ => Vec::new(),
    };
    let mut lines = Vec::new();
    laid_out(call.get("input")?, 0, None, &mut lines);
    Some(Whole { by: by.unwrap_or_else(|| "It is not known who".into()), outside, lines })
}

fn laid_out(of: &Element, deep: usize, name: Option<&str>, out: &mut Vec<(usize, String)>) {
    let head = |words: &str| name.map_or_else(|| words.to_string(), |name| format!("{name}: {words}"));
    match of {
        Element::Object(of) => {
            out.extend(name.map(|name| (deep, format!("{name}:"))));
            let deep = deep + usize::from(name.is_some());
            for (key, value) in of.entries() {
                laid_out(value, deep, Some(key), out);
            }
        }
        Element::Array(all) if all.iter().all(|one| one.content().is_some()) => {
            out.push((deep, head(&all.iter().filter_map(Element::content).collect::<Vec<_>>().join(", "))));
        }
        Element::Array(all) => {
            for (n, one) in all.iter().enumerate() {
                laid_out(one, deep, Some(&format!("{} {}", name.unwrap_or("part"), n + 1)), out);
            }
        }
        of => out.push((deep, head(of.content().unwrap_or("nothing")))),
    }
}

/// One thing a rule alone refused, put through every other check of its door. It is not tried again by itself, whatever they say.
///
/// # Errors
///
/// It is not written, and why.
pub(crate) fn put_back(app: &mut App, deck: &str, (every, id): (bool, &str), key: &str) -> Result<(), String> {
    let all = of(app, deck).map_err(|_| unreadable())?;
    let rule = if every { all.every.rule(id) } else { all.own.rule(id) }.ok_or("The rule is not there any more.")?;
    if standing::stands(rule, &all.held, &app.builder.cards) == Standing::Counts {
        return Err("The rule still refuses it: turn it off first.".into());
    }
    let refused = rule.to_put_back().into_iter().find(|(k, _)| *k == key).map(|(_, r)| r.held.clone());
    let held = refused.ok_or("It has gone through the other checks already.")?;
    let Ok(Element::Object(call)) = parse(&held) else {
        return Err("It is a draft of Heavy Swarm\u{2019}s: Keep it in the campaign\u{2019}s journal.".into());
    };
    let words = |key: &str| call.get(key).and_then(Element::content).unwrap_or_default().to_string();
    let (tool, written_for) = (words("tool"), words("deck"));
    let input = call.get("input").and_then(Element::as_object).cloned().ok_or("What it was is not kept whole.")?;
    if let Some(why) = in_the_way(app, &tool, &written_for, &input) {
        return Err(why);
    }
    let said = written(app, &tool, &written_for, input);
    // Tried once, it does not wait any longer: what another check says of it is told, and it can be written anew.
    let at = now();
    changed(app, home(deck, every), |rules| {
        let mut rule = rules.rule(id)?.clone();
        rule.put_back(key, at);
        rules.put(id, rule);
        Some(())
    })?;
    said
}

/// What was refused, in a line for the person: what it was and what it said first.
pub(crate) fn gist(r: &Refused) -> String {
    let Ok(Element::Object(call)) = parse(&r.held) else {
        let draft = "In a draft of Heavy Swarm\u{2019}s: Keep it in the campaign\u{2019}s journal";
        let what = if r.held.is_empty() { "Too long to keep" } else { draft };
        let words = if r.held.is_empty() { format!(": {}", r.words) } else { String::new() };
        return format!("{what}{words}");
    };
    let none = Object::default();
    let input = call.get("input").and_then(Element::as_object).unwrap_or(&none);
    let word =
        |of: &Object, key: &str| units(kotlin::trim(of.get(key).and_then(Element::content).unwrap_or_default()), 120);
    let list = |key: &str| match input.get(key) {
        Some(Element::Array(all)) => all.iter().filter_map(Element::content).collect::<Vec<_>>().join(", "),
        _ => String::new(),
    };
    let first = |key: &str| match input.get(key) {
        Some(Element::Array(all)) => all.first().and_then(Element::as_object).cloned(),
        of => of.and_then(Element::as_object).cloned(),
    };
    match call.get("tool").and_then(Element::content).unwrap_or_default() {
        "set_siding_plan" => {
            let going = if word(input, "turn") == "second" { "second" } else { "first" };
            let (against, out, into) = (word(input, "against"), list("out"), list("in"));
            format!("Against {against}, going {going}: out {out}; in {into}")
        }
        "playbook_write" => {
            let entry = first("entries").or_else(|| first("entry")).unwrap_or_default();
            format!("In the playbook: {}", word(&entry, "title"))
        }
        "reader_guide" => match first("chapter") {
            Some(chapter) => format!("In the guide, the chapter {}", word(&chapter, "title")),
            None => "In the guide, a part of a chapter".into(),
        },
        _ => format!("In the notes: {}", word(input, "text")),
    }
}

/// What would be written over, or why nothing can be said of it: it is left to the person.
fn in_the_way(app: &mut App, tool: &str, deck: &str, input: &Object) -> Option<String> {
    let word = |key: &str| input.get(key).and_then(Element::content).unwrap_or_default();
    match tool {
        "playbook_write" if word("run") == "true" => Some(
            "it was to be run first and written only if its run passed, which is not done from here. Ask for it again."
                .into(),
        ),
        "set_siding_plan" => match tools::plan_stands(app, deck, input) {
            Ok(false) => None,
            Ok(true) => Some(format!("there is a plan against {} for that turn now.", word("against"))),
            Err(why) => Some(why),
        },
        "playbook_write" if word("op") == "add" => None,
        // A deck's notes are written where the deck stands now, which is asked of the one that is open.
        "memory" if word("scope") == "deck" && app.builder.deck_id.as_deref() != Some(deck) => {
            Some("its deck is not the one open: open it first.".into())
        }
        "memory" if word("action") == "add" => None,
        "reader_guide" if word("action") == "write_chapter" => {
            let text = files::known(app, &guide_book::path(deck)).ok();
            let book = text.map(|text| guide_book::read(text.as_deref()));
            let chapter = input.get("chapter").and_then(Element::as_object);
            let of = |key: &str| chapter.and_then(|c| c.get(key)).and_then(Element::content).unwrap_or_default();
            let same = |a: &str, b: &str| kotlin::lowercase(kotlin::trim(a)) == kotlin::lowercase(kotlin::trim(b));
            match book {
                None => Some("the guide book could not be read just now.".into()),
                Some(book) => book
                    .is_some_and(|b| b.chapters.iter().any(|c| c.id == of("id") || same(&c.title, of("title"))))
                    .then(|| format!("the guide has a chapter \u{201c}{}\u{201d} now.", of("title"))),
            }
        }
        _ => Some("it was a change to something that may be newer now. Ask for it again.".into()),
    }
}

/// The call made again, by nobody's conversation: a number that was proved in the one it came from needs its proof anew.
fn written(app: &mut App, tool: &str, deck: &str, mut input: Object) -> Result<(), String> {
    let key = if tool == "memory" { "id" } else { "deck_id" };
    if tool != "reader_guide" {
        input.put(key, Element::string(deck));
    }
    let name = tools::stored(app, deck)?.map(|d| d.entry.name).ok_or("Its deck is not in the library any more.")?;
    let session =
        AiSession { mode: MODE_WRITE.into(), deck_id: Some(deck.into()), deck_name: Some(name), ..AiSession::new("") };
    let mut talk = Talk { session: Some(session), ..Talk::default() };
    let mut at = Desk { app, talk: &mut talk, caller: &Caller::default(), book: None };
    let groups: [&mut dyn Group; 4] = [&mut tools::WebTools, &mut tools::Learn, &mut tools::Memory, &mut tools::Guide];
    match groups.into_iter().find_map(|group| group.answer(&mut at, tool, &input)) {
        Some(Reply::Done(answer)) if !answer.is_error => Ok(()),
        Some(Reply::Done(answer)) => Err(answer.content),
        Some(Reply::Threw(why)) => Err(why),
        _ => Err("Ask for it again: it cannot be written from here.".into()),
    }
}

/// A reminder the person takes away.
///
/// # Errors
///
/// Nothing was changed, and why.
pub(crate) fn forget(app: &App, deck: &str, (every, id): (bool, &str)) -> Result<(), String> {
    changed(app, home(deck, every), |rules| {
        rules.reminders.iter_mut().find(|(held, _)| held == id).map(|(_, r)| r.gone = now())
    })
}

#[cfg(test)]
mod tests {
    use neue_core::ai::crew::agent_role;
    use neue_core::ai::lint::claim;
    use neue_core::ai::lint::rule::WORDS;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::card::{Card, CardId};
    use neue_core::model::deck::Deck;
    use neue_profile::DataRoot;

    use super::*;
    use crate::builder::BuilderState;
    use crate::faces::Faces;
    use crate::tools::crews::Agent;

    /// What an agent or a study wrote is kept as one that waits for a press on it.
    #[test]
    fn only_the_panels_own_write_comes_back_by_itself() {
        let kept = |caller: &Caller| by_itself(&crate::lint::call(caller, "d", "memory", &Object::default()));
        assert_eq!(kept(&Caller::default()).as_deref(), Some("d"));
        let role = agent_role::named(Some("worker")).expect("a role");
        let agent = Agent {
            crew: "c".into(),
            task: "t1".into(),
            role,
            mode: String::new(),
            connection: None,
            turns: Vec::new(),
            unit: None,
        };
        assert_eq!(kept(&Caller { agent: Some(agent), ..Caller::default() }), None);
        let mut outside = Caller::default();
        outside.within.read_outside = true;
        assert_eq!(kept(&outside), None);
        assert_eq!((by_itself("draft:swarm-1/d-1"), by_itself("")), (None, None));
    }

    /// Another device turned the rule on again between the list and the press: the refused thing stays where it is.
    #[test]
    fn nothing_is_put_back_past_a_rule_that_refuses_it() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let card = Card { id: CardId(900_000_001), name: "Lantern Fox".into(), ..Card::default() };
        let builder = BuilderState::new(vec![card], Deck::default(), "", StoredGroups::default(), "2026-12-15");
        let mut app = App::new(builder, Faces::new());
        app.folder = Some(root);
        let mut rules = Rules::default();
        let says = Says { form: WORDS.into(), words: "lantern loop".into(), ..Says::default() };
        let wrong =
            Mistake { claim: claim::of_words(vec!["The lantern loop".into()], Vec::new()), ..Mistake::default() };
        let mut rule = Rule { says: says.clone(), from: PERSON.into(), mistakes: vec![wrong], ..Rule::default() };
        rule.refuse(
            false,
            "memory:guide",
            &crate::lint::call(&Caller::default(), "d", "memory", &Object::default()),
            true,
            5,
        );
        let (id, key) = (rule::id(&says), rule.to_put_back()[0].0.to_string());
        rules.put(&id, rule);
        app.folder.as_ref().expect("it").create_dir("ai/rules").expect("made");
        files::write(&app, &rule::path("d"), &rule::write(&rules).expect("written")).expect("kept");
        let why = put_back(&mut app, "d", (false, &id), &key).expect_err("it refuses");
        assert!(why.contains("turn it off first"), "{why}");
        let after = listed(&app, "d").expect("they read");
        assert_eq!((after.rules[0].rule.to_put_back().len(), after.rules[0].rule.times()), (1, 1));
    }
}
