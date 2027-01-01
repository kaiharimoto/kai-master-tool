//! Eight nights of the app as it is installed, nothing of Ai's settings turned off: every run's last answer is looked at, a rule of the person's
//! refuses, the tray has a no in it, the computer is kept awake, and Claude at the desk begins each night, says a word in one and stops another.
//! The account runs empty, the computer sleeps and the app is ended by force meanwhile. Each answer a model gave whole is in one night's log and
//! no other's, none is asked for once a night is over, and what the night cost is what its log says.

use neue_core::ai::check::fact_check::CHECKER;
use neue_core::ai::crew::crew_awake;
use neue_core::ai::crew::crew_log::ROOT;
use neue_core::ai::lint::claim;
use neue_core::ai::lint::rule::{self, Mistake, NOTICED, PERSON, Rules, Says, WORDS};
use neue_core::ai::lint::standing;
use neue_core::ai::operator_words;
use neue_core::stored::generated::AiPrefs;
use neue_operator::desk::CrewRuns;

use super::morning::{Found, page};
use super::restarts_tests::wrong_in;
use super::week_tests::{DEEP, LONG, OPEN, agent, chapter};
use super::*;
use crate::desk_crews::AtDesk;

/// Claude at the desk does nothing but begin the night, says [`WORD`] to it, or stops it, as its first agent works.
const BEGINS: &str = "begins it";
const SAYS: &str = "says a word";
const STOPS: &str = "stops it";
const WORD: &str = "The bells matter less tonight";
/// What the rule of the person's never lets be written.
const NEVER: &str = "the lanterns are tired";
/// What Ai asks, and the person says no to.
const QUESTION: &str = "The third lantern should be lit before the second";
/// What the last answer of a night gets wrong of a card, as the look at it finds.
const FALSE: &str = "cannot be destroyed by battle";

/// Ai's settings as the app comes, but for its connections and its key; and the computer stays awake for a swarm.
pub(super) fn turns_on(app: &mut App) {
    let comes = kotlinx::constant::<AiPrefs>("{}");
    app.host.app.update_settings(|s| {
        let has = std::mem::replace(&mut s.ai, comes);
        (s.ai.connections, s.ai.active, s.ai.panel_open, s.ai.uses) =
            (has.connections, has.active, has.panel_open, has.uses);
    });
    assert!(app.host.app.settings().ai.fact_check && app.host.app.settings().ai.enabled);
    Engine::keep_awake(&*app.runs, true).expect("chosen");
}

/// What Claude at the desk does as the night's first agent works, once.
pub(super) fn at_the_desk(app: &App, clock: &Clock) {
    let does = std::env::var(AS_IT_COMES).unwrap_or_default();
    if ![SAYS, STOPS].contains(&does.as_str()) {
        return;
    }
    let done = clock.of(&does.replace(' ', "-"));
    let desk = AtDesk(app.runs.clone());
    let works = |(_, crew): &(String, CrewSnapshot)| crew.active().next().is_some();
    let Some((id, _)) = desk.running().into_iter().find(works).filter(|_| !done.exists()) else { return };
    std::fs::write(&done, &id).expect("noted");
    // From a thread of the server's, as ever: a Stop waits for the window.
    spawned(move || if does == STOPS { desk.stop(&id) } else { desk.say(&id, ROOT, WORD).expect("it is read") });
}

/// The app stays open for three hours more, as it does.
pub(super) fn is_left_open(app: &mut App, clock: &Clock) {
    if std::env::var_os(AS_IT_COMES).is_none() {
        return;
    }
    let to = clock.read("turned") / NANOS + 3 * 3_600;
    clock.write("wanted", to);
    app.until("three hours went by", |app| {
        clock.turns(app);
        (clock.read("turned") / NANOS >= to).then_some(())
    });
    for _ in 0..50 {
        app.host.dispatch(Input::Tick);
        thread::sleep(Duration::from_millis(2));
    }
}

/// What a model says that is asked to look at an answer, and that is told what was found there.
pub(super) fn looks(body: &str, tools: usize) -> Option<Vec<Value>> {
    let asked: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let last = asked["messages"].as_array().and_then(|all| all.last()).cloned().unwrap_or(Value::Null);
    if body.contains(&CHECKER[..40]) {
        if tools == 0 {
            return Some(call("card_info", json!({ "cards": [name(KNIGHT)] })));
        }
        let claim = format!("{} {FALSE}", name(KNIGHT));
        let found = json!({ "claims": [{ "claim": claim, "verdict": "wrong", "correction": "It can be.", "source": "card_info" }] });
        return Some(words(&found.to_string()));
    }
    let put_right = last["role"] == "user" && last.to_string().contains("found these claims wrong");
    put_right.then(|| words("**Correction:** it can be destroyed by battle."))
}

/// What a night ends with: one sentence of it is false.
fn last() -> String {
    let knight = name(KNIGHT);
    format!(
        "[[{knight}]] {FALSE}. All of the work of tonight is done and proven, and what is written down stands in the book for tomorrow evening."
    )
}

/// A rule of the person's own, and the night's book of them.
fn rules(night: &Night) -> Rules {
    rule::read(Some(&read(&night.home.root(), &format!("ai/{}", rule::path(&night.deck))))).expect("they read")
}

fn rules_out(night: &Night) {
    let cards = CardIndex::build(fx_ref::cards());
    let says = Says { form: WORDS.into(), words: NEVER.into(), ..Says::default() };
    let wrong = claim::of_words(vec![format!("Tonight {NEVER}.")], Vec::new());
    let mistake =
        Mistake { claim: wrong, place: "chat".into(), why: "They are never tired.".into(), when: night.began - 1 };
    let mut rules = Rules::default();
    standing::make(&mut rules, says, PERSON, mistake, &standing::Held::default(), &cards).expect("a rule");
    let root = night.home.root();
    root.create_dir("ai/rules").expect("made");
    let text = rule::write(&rules).expect("it writes");
    root.write(&format!("ai/{}", rule::path(&night.deck)), text.as_bytes()).expect("kept");
}

/// The person says no to what was asked, in the morning.
fn says_no(night: &Night) {
    let (root, path) = (night.home.root(), format!("ai/{}", tray::path(&night.deck)));
    let all = tray::read(&read(&root, &path)).expect("a tray");
    let asked = all.open().into_iter().find(|q| q.claim == QUESTION).expect("it waits for them");
    let here = asking::Here { now: night.began + 30 * 3_600_000, on: "This desk", via: "desk" };
    let no = asking::answer(&all, &asked.id, &asked.print(), false, "It is lit last.", &here).expect("answered");
    root.write(&path, tray::encode(&no).expect("it").as_bytes()).expect("kept");
}

fn asks() -> Act {
    let question = json!({ "claim": QUESTION, "why": "It is dark.", "changes": "The order is another." });
    act("asks", 2, vec![vec![call("hold_question", question)]])
}

/// What the rule refuses, under a name of its own.
fn refused(n: usize) -> Act {
    let study = json!({ "ref": "Ai's own study" });
    act("breaks a rule", 2, vec![vec![principle(&format!("Tired {n}"), &format!("On evening {n} {NEVER}."), &study)]])
}

/// How long a night may take whose work is done before: what is left pays for the look at its last answer.
const WHOLE: i32 = 420;

/// One that is over before its work is, and has nothing left to look at its last answer with.
const SHORT: i32 = 20;

/// One night: what Claude at the desk does, how long the night may take, what the model does, and at which files the app is ended.
type Evening = (&'static str, i32, VecDeque<Act>, &'static [&'static str]);

fn nights(deck: &str) -> Vec<Evening> {
    vec![
        (BEGINS, WHOLE, [measured(deck), chapter(1), agent(deck, 1), refused(1)].into(), &[]),
        (SAYS, SHORT, [asks(), chapter(2), agent(deck, 2), chapter(3)].into(), &[]),
        (BEGINS, WHOLE, [chapter(4), Act { goes: Goes::Empty(402, DEEP), ..agent(deck, 3) }].into(), &[]),
        (BEGINS, WHOLE, [chapter(5), Act { goes: Goes::Sleeps(4), ..agent(deck, 4) }, refused(4)].into(), &[]),
        (BEGINS, LONG, [chapter(6), agent(deck, 5), chapter(7)].into(), &["14b", "9a", "11b"]),
        (STOPS, WHOLE, [chapter(8), chapter(9), agent(deck, 6), chapter(10), chapter(11), chapter(12)].into(), &[]),
        (BEGINS, LONG, [asks(), chapter(13), Act { goes: Goes::Empty(429, OPEN), ..chapter(14) }].into(), &[]),
        (BEGINS, WHOLE, [chapter(15), agent(deck, 8), chapter(16)].into(), &[]),
    ]
}

/// What the models have given so far, and how often they were asked.
#[derive(Clone, Copy)]
struct Given {
    answers: i64,
    tokens: i64,
    asked: usize,
}

impl Given {
    fn of(night: &Night) -> Self {
        let m = &night.models;
        Self {
            answers: m.given.load(Ordering::SeqCst),
            tokens: m.gave.load(Ordering::SeqCst),
            asked: m.asked.lock().expect("asked").len(),
        }
    }
}

/// The logs of the swarms there are, by their conversations.
fn logs(night: &Night) -> BTreeMap<String, Vec<neue_core::ai::crew::crew_log::CrewEntry>> {
    let root = night.home.root();
    let files = root.files("ai/crews").expect("listed");
    let of = files.iter().filter(|f| f.contains("/log-"));
    of.map(|f| (f.split('/').nth(2).expect("its conversation").to_string(), crew_log::read(&read(&root, f)))).collect()
}

/// What a night was asked and what its log has of it: each answer that was given is there once, as it was told or, where nobody heard its end, as
/// the app reckoned it.
fn held_against_its_log(night: &Night, (was, now): (Given, Given), id: &str, wrong: &mut Vec<String>) {
    let log = &logs(night)[id];
    let (cut, whole): (Vec<_>, Vec<_>) = log.iter().filter(|e| e.kind == crew_log::SPENT).partition(|e| is_cut(e));
    let tokens: i64 = whole.iter().map(|e| e.input + e.output).sum();
    let [cut, whole] = [cut, whole].map(|of| i64::try_from(of.len()).expect("few"));
    let (answers, gave) = (now.answers - was.answers, now.tokens - was.tokens);
    println!(
        "   {} asked, {answers} answered with {gave} tokens; logged {whole} with {tokens}, and {cut} cut off",
        now.asked - was.asked
    );
    if whole > answers || answers > whole + cut || (answers == whole) != (gave == tokens) {
        wrong.push(format!(
            "{answers} answers of {gave} tokens were given, and the log has {whole} of {tokens} and {cut} cut off"
        ));
    }
}

#[test]
#[allow(clippy::too_many_lines)] // One night after another, and what holds of each.
fn eight_nights_of_the_app_as_it_comes() {
    let Some(mut night) = Night::evening(25, 9, |_, _| (VecDeque::new(), 0)) else { return };
    night.minutes = Some(WHOLE);
    night.cut.store(true, Ordering::SeqCst);
    {
        let mut script = night.script.lock().expect("script");
        (script.rests, script.last) = (15, Some(last()));
    }
    rules_out(&night);
    night.before = Some(Found::of(&night));
    let (mut all, mut looks) = (Vec::new(), 0);
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (n, (desk, minutes, acts, ends)) in nights(&night.deck).into_iter().enumerate() {
        let evening = i64::try_from(n).expect("few") * 24 * 3_600;
        night.clock.write("turned", evening * NANOS);
        night.clock.write("wanted", evening);
        *night.models.empty.lock().expect("held") = None;
        *night.as_it_comes.lock().expect("held") = Some((desk, minutes));
        {
            let mut script = night.script.lock().expect("script");
            (script.left, script.now) = (acts, None);
        }
        night.ends.lock().expect("held").extend(ends.iter().map(|end| (*end).to_string()));
        let was = Given::of(&night);
        night.plays();
        let left = night.script.lock().expect("script").left.len();
        let id = logs(&night).into_keys().find(|id| !seen.contains(id)).expect("a night of its own");
        println!("== night {} ({desk}), {left} left undone: {id}", n + 1);
        seen.insert(id.clone());
        let mut wrong = wrong_in(&night, n + 1);
        held_against_its_log(&night, (was, Given::of(&night)), &id, &mut wrong);

        // Its last answer alone was looked at, where there was something to look with, and is told of where there was not.
        let talk: AiSession = kotlinx::constant(&read(&night.home.root(), &format!("ai/sessions/{id}.json")));
        let asked = night.models.asked.lock().expect("asked")[was.asked..].to_vec();
        let looked = asked.iter().filter(|body| body.contains(&CHECKER[..40])).count();
        let checks: Vec<_> = talk
            .checks
            .iter()
            .map(|c| (c.turn, c.claims.iter().map(|c| c.source.clone()).collect::<Vec<_>>()))
            .collect();
        let log = &logs(&night)[&id];
        let over = crew_fold::fold(log, false).over_why.unwrap_or_default();
        let worked = neue_core::ai::crew::crew_clock::worked(log, i64::MAX, false) / 60_000;
        println!("   over: {over}; {looked} rounds of a look; {checks:?}");
        // The answer under way as its time is up, an agent that one waits for, and one answer to end in.
        if worked > i64::from(minutes) + 2 * night.longest + 30 {
            wrong.push(format!("it worked {worked} minutes of {minutes}"));
        }
        if checks.len() > 1 || looked > 2 {
            wrong.push(format!("{} looks at its answers, of {looked} rounds", checks.len()));
        }
        looks += usize::from(looked == 2);
        let unpaid = checks.iter().any(|(_, sources)| sources.iter().any(|s| s == "the swarm's budget is spent"));
        if (minutes == SHORT) != unpaid {
            wrong.push(format!("of {minutes} minutes: {checks:?}"));
        }
        if desk == SAYS {
            let led = asked.iter().filter(|body| last_of(body).contains(WORD)).count();
            let said = log.iter().filter(|e| e.kind == crew_log::NOTE && e.from == operator_words::BY).count();
            if (led, said) != (1, 1) {
                wrong.push(format!("the desk's word is in the log {said} times and was new to the model {led} times"));
            }
        }
        if desk == STOPS && (!over.to_lowercase().contains("stop") || looked > 0) {
            wrong.push(format!("stopped at the desk it is over because {over}"));
        }
        // One night is one report, whatever its last answer's look and what put it right cost after its end.
        let told = night.home.root().files(&format!("ai/nights/{}", night.deck)).unwrap_or_default().len();
        if told != n + 1 {
            wrong.push(format!("{told} reports tell of {} nights", n + 1));
        }
        if n == 1 {
            says_no(&night);
        }
        all.extend(wrong.into_iter().map(|wrong| format!("night {}: {wrong}", n + 1)));
    }
    if std::env::var_os("NEUE_NIGHT_TELLS").is_some() {
        night.tells();
    }
    let now = Found::of(&night);
    let (_, words) = page(&now, &BTreeSet::new());
    println!("{words}");
    let rules = rules(&night);
    for (id, r) in &rules.rules {
        println!("RULE {id} {} {:?} refused {} mistakes {}", r.from, r.says.words, r.times(), r.mistakes.len());
    }
    let mut unless = |holds: bool, what: &str| {
        if !holds {
            all.push(what.to_string());
        }
    };
    unless(looks >= 3, &format!("the last answer of {looks} nights alone was looked at"));
    // The rule of theirs refused each time, and nothing of it is written.
    let own = rules.rules.iter().find(|(_, r)| r.from == PERSON).map_or(0, |(_, r)| r.times());
    unless(own == 2, &format!("the person's rule refused {own} times"));
    unless(!now.plays.values().any(|p| p.body.contains(NEVER)), "what a rule refuses is written down");
    // The same mistake night after night is one rule, which waits for the person.
    let noticed: Vec<_> = rules.rules.iter().filter(|(_, r)| r.from == NOTICED).collect();
    unless(noticed.len() == 1 && noticed[0].1.yes == 0, &format!("{} rules were noticed", noticed.len()));
    // Their no stands, and nobody asks it again.
    let asked: Vec<_> = now.tray.all().filter(|q| q.claim == QUESTION).collect();
    unless(asked.len() == 1 && now.tray.state(asked[0]) == tray::State::No, "the no is gone, or it was asked again");
    let awake = crew_awake::read(Some(&read(&night.home.root(), &format!("ai/{}", crew_awake::PATH))));
    unless(awake.swarms, "the computer is no longer kept awake");
    assert!(all.is_empty(), "{}", all.join("\n"));
}

/// The last thing a request says.
fn last_of(body: &str) -> String {
    let asked: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    asked["messages"].as_array().and_then(|all| all.last()).map(Value::to_string).unwrap_or_default()
}
