//! What Claude at the desk may do with a Heavy Swarm campaign, and what stays the person's (improvement 130, `campaign_seat`).

use neue_core::ai::swarm::campaign::{Campaign, START_WORDS};
use neue_core::ai::swarm::campaign_log::{self, CampaignEntry, RESTORED, kinds};
use neue_core::operator::campaign_seat::{self, Stands};
use neue_core::operator::decision_log::{DecidedWho, WINDOW_MS, lines};
use neue_core::operator::operator_codes::LAW;

const NOW: i64 = 100 * 24 * 3_600_000;
const HOUR: i64 = 3_600_000;
const HERE: &str = "desk-a";

/// Whose a line is, as a test names it.
#[derive(Clone, Copy)]
enum By {
    Person,
    Claude,
    Code(&'static str),
}
use By::{Claude, Code, Person};

fn made() -> Campaign {
    Campaign { name: "Lanterns".into(), desk: HERE.into(), ..Campaign::new("c-1", "deck-1") }
}

/// Its log: each line `hours` before now.
fn log(of: &[(&str, By, i64)]) -> Vec<CampaignEntry> {
    let line = |(n, (kind, by, hours)): (i32, &(&str, By, i64))| {
        let why = match by {
            Person if *kind == kinds::MADE => START_WORDS.to_string(),
            Person => String::new(),
            Claude => campaign_seat::led("it looks done"),
            Code(why) => (*why).to_string(),
        };
        campaign_log::entry(n, NOW - hours * HOUR, kind, &why)
    };
    (1..).zip(of).map(line).collect()
}

fn on<'a>(campaign: &'a Campaign, log: &'a [CampaignEntry]) -> Stands<'a> {
    Stands { campaign, log, source: "ai/swarm/c-1/log.jsonl" }
}

fn marked(n: i32, hours: i64, target: &str, mark: &str, words: &str) -> CampaignEntry {
    CampaignEntry {
        target: target.into(),
        part: mark.into(),
        ..campaign_log::entry(n, NOW - hours * HOUR, kinds::STEER, words)
    }
}

/// Every line says whose it is, with nothing new stored; and `desk_decisions` can tell them.
#[test]
fn a_campaigns_log_says_who_decided_what() {
    let mut all = log(&[
        (kinds::MADE, Person, 90),
        (kinds::PAUSED, Claude, 80),
        (kinds::RESUMED, Person, 70),
        (kinds::CYCLE_BEGAN, Code(""), 65),
        (kinds::PAUSED, Code("paused: HTTP 404"), 60),
    ]);
    all.push(marked(6, 50, "lines", "PRIORITY", "The openers first."));
    all.push(marked(7, 40, "plan", "ENOUGH", &campaign_seat::led("nothing new for a week")));
    let c = made();
    let of = campaign_seat::decisions(&on(&c, &all));
    let said: Vec<_> = of.iter().map(|d| (d.outcome.as_str(), d.who, d.id.as_str())).collect();
    let (person, claude, code) = (DecidedWho::Person, DecidedWho::Claude, DecidedWho::Code);
    assert_eq!(
        said,
        [
            ("started", person, "#1"),
            ("paused", claude, "#2"),
            ("goes on", person, "#3"),
            ("paused", code, "#5"),
            ("priority", person, "#6"),
            ("enough", claude, "#7"),
        ]
    );
    let told = lines(&of, NOW, |_| "a day".into());
    assert!(told.contains("campaign:c-1/lines") && told.contains("ai/swarm/c-1/log.jsonl #6"), "{told}");
}

#[test]
fn claude_goes_on_from_its_own_pause_and_from_one_nobody_could_help() {
    let c = made();
    let may = |of: &[(&str, By, i64)]| campaign_seat::going_on(&on(&c, &log(of)), HERE, NOW);
    assert_eq!(may(&[(kinds::MADE, Person, 90), (kinds::PAUSED, Claude, 5)]), None);
    assert_eq!(may(&[(kinds::MADE, Person, 90), (kinds::PAUSED, Code("paused: HTTP 404"), 5)]), None);
    let runs = may(&[(kinds::MADE, Person, 90)]).expect("it runs");
    assert!(runs.words.contains("not paused"), "{runs:?}");
    // The person's own pause is theirs for thirty days, and another over it hides nothing.
    let theirs = [(kinds::MADE, Person, 90), (kinds::PAUSED, Person, 5)];
    let over =
        [theirs.as_slice(), &[(kinds::PAUSED, Claude, 4)], &[(kinds::PAUSED, Code("paused: HTTP 404"), 3)]].concat();
    for of in [theirs.to_vec(), over] {
        let why = may(&of).expect("theirs");
        assert!(why.code == LAW && why.words.contains("would reverse a decision of the owner's"), "{why:?}");
    }
    let old = WINDOW_MS / HOUR;
    assert_eq!(may(&[(kinds::MADE, Person, old + 90), (kinds::PAUSED, Person, old)]), None);
    // They went on since: that pause is over.
    let since = [(kinds::PAUSED, Person, 9), (kinds::RESUMED, Person, 8), (kinds::PAUSED, Claude, 7)];
    assert_eq!(may(&since), None);
}

#[test]
fn a_campaign_from_another_desk_or_a_backup_waits_for_the_persons_own_go_on() {
    let c = made();
    let other = Code("made on another desk: press Go on to run it here");
    for by in [Code(RESTORED), other] {
        let all = log(&[(kinds::MADE, Person, 90), (kinds::PAUSED, by, 5)]);
        assert!(
            campaign_seat::going_on(&on(&c, &all), HERE, NOW)
                .is_some_and(|why| why.words.contains("the owner's own Go on"))
        );
    }
    let all = log(&[(kinds::MADE, Person, 90), (kinds::PAUSED, Claude, 5)]);
    assert!(campaign_seat::going_on(&on(&c, &all), "desk-b", NOW).is_some());
}

#[test]
fn what_the_person_ended_stays_ended_and_what_they_run_is_theirs_to_end() {
    let c = made();
    let ended = |by, hours| log(&[(kinds::MADE, Person, 900), (kinds::STOPPED, by, hours)]);
    let start = |all: &[CampaignEntry], deck: &str| campaign_seat::starting(deck, &[on(&c, all)], NOW);
    assert!(start(&ended(Person, 5), "deck-1").is_some());
    assert_eq!(start(&ended(Person, 5), "deck-2"), None);
    assert_eq!(start(&ended(Claude, 6), "deck-1"), None);
    assert_eq!(start(&ended(Person, WINDOW_MS / HOUR), "deck-1"), None);

    let end = |of: &[(&str, By, i64)]| campaign_seat::ending(&on(&c, &log(of)), NOW);
    let theirs = end(&[(kinds::MADE, Person, 90), (kinds::PAUSED, Claude, 5)]).expect("started by them");
    assert!(theirs.words.contains("A pause holds it as it is"), "{theirs:?}");
    assert!(end(&[(kinds::MADE, Claude, 90), (kinds::RESUMED, Person, 5)]).is_some(), "they went on with it");
    assert_eq!(end(&[(kinds::MADE, Claude, 90), (kinds::PAUSED, Claude, 5)]), None);
}

/// The person's pause is not got past by an end and a new start: while it stands there is neither, whoever began the campaign.
#[test]
fn the_persons_pause_is_not_got_past_by_an_end_and_a_new_start() {
    let c = made();
    for by in [Person, Claude] {
        let paused = [(kinds::MADE, by, 40 * 24), (kinds::PAUSED, Person, 5 * 24), (kinds::PAUSED, Claude, 24)];
        assert!(campaign_seat::ending(&on(&c, &log(&paused)), NOW).is_some());
        let ended = log(&[paused.as_slice(), &[(kinds::STOPPED, Claude, 2)]].concat());
        let why = campaign_seat::starting("deck-1", &[on(&c, &ended)], NOW).expect("where they paused it");
        assert!(why.words.contains("paused"), "{why:?}");
    }
    // Once they went on themselves, it is Claude's end that stands.
    let since = [(kinds::PAUSED, Person, 50), (kinds::RESUMED, Person, 40), (kinds::STOPPED, Claude, 7)];
    assert_eq!(campaign_seat::starting("deck-1", &[on(&c, &log(&since))], NOW), None);
}

/// What rests in one campaign is not taken up by Claude's ending it and beginning another at once: a new one's log is empty.
#[test]
fn claude_does_not_begin_again_just_after_its_own_end() {
    let c = made();
    let ended = |by, hours| log(&[(kinds::MADE, Claude, 90), (kinds::STOPPED, by, hours)]);
    let start = |all: &[CampaignEntry]| campaign_seat::starting("deck-1", &[on(&c, all)], NOW);
    let why = start(&ended(Claude, 5)).expect("its own end");
    assert!(why.code == LAW && why.words.contains("less than six hours ago"), "{why:?}");
    assert_eq!(start(&ended(Claude, 6)), None);
    assert_eq!(start(&ended(Code("its deck was deleted"), 1)), None);
    assert_eq!(campaign_seat::starting("deck-2", &[on(&c, &ended(Claude, 5))], NOW), None);
    // Another begun since by the person, that ended by itself: the last end is not Claude's.
    let since = log(&[(kinds::MADE, Person, 3), (kinds::STOPPED, Code("its deck was deleted"), 1)]);
    let first = ended(Claude, 5);
    for all in [[on(&c, &first), on(&c, &since)], [on(&c, &since), on(&c, &first)]] {
        assert_eq!(campaign_seat::starting("deck-1", &all, NOW), None);
    }
}

/// The person's last word on a deck is read over all of its campaigns: a start of theirs is later than an older pause.
#[test]
fn the_persons_last_word_on_a_deck_is_the_one_that_counts() {
    let c = made();
    let paused = log(&[(kinds::MADE, Person, 90), (kinds::PAUSED, Person, 80), (kinds::STOPPED, Claude, 70)]);
    let begun = |hours| log(&[(kinds::MADE, Person, hours), (kinds::STOPPED, Code("its deck was deleted"), 9)]);
    let (later, earlier) = (begun(60), begun(85));
    let start = |other: &[CampaignEntry]| campaign_seat::starting("deck-1", &[on(&c, &paused), on(&c, other)], NOW);
    assert_eq!(start(&later), None);
    assert!(start(&earlier).is_some_and(|why| why.words.contains("paused")));
}

/// A campaign that nobody could work again just after Claude went on with it is not gone on with over and over.
#[test]
fn claude_does_not_go_on_again_at_once_from_what_nobody_can_do() {
    let c = made();
    let nobody = Code("paused: HTTP 404");
    let may = |hours: i64| {
        let of = [(kinds::PAUSED, nobody, hours + 1), (kinds::RESUMED, Claude, hours), (kinds::PAUSED, nobody, 0)];
        campaign_seat::going_on(&on(&c, &log(&of)), HERE, NOW)
    };
    assert!(may(1).is_some_and(|why| why.words.contains("came to the same")));
    assert_eq!(may(6), None);
}

#[test]
fn a_mark_of_the_persons_stands_and_wrong_is_never_claudes() {
    let c = made();
    let all = [marked(1, 9, "lines", "PRIORITY", ""), marked(2, 8, "plan", "DEEPER", &campaign_seat::led("thin"))];
    let mark = |target: &str, mark: &str| campaign_seat::marking(&on(&c, &all), target, mark, NOW);
    assert!(
        mark("lines", "ENOUGH").is_some_and(|why| why.code == LAW && why.words.contains("Marking this part enough"))
    );
    assert!(mark("lines", "LIFT").is_some());
    assert_eq!(mark("lines", "PRIORITY"), None, "their own word again");
    for of in campaign_seat::MARKS {
        assert_eq!(mark("plan", of), None, "{of}: over Claude's own");
        assert_eq!(mark("siding", of), None, "{of}: nobody's yet");
    }
    assert!(mark("siding", "WRONG").is_some_and(|why| why.words.contains("the owner's own word")));
}
