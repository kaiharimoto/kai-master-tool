//! Commands spoken, through a voice of the tests' own: a key or a word held, what is shown while it listens, what was said
//! shown before it is made, read back, and dropped where nobody waits for it any more.

use neue_pages_common as common;

use common::ai::connected;
use common::ear::Ear;
use common::table::{Table, zone};
use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{self, Answer, DuelAction};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::state::ZoneKind;
use neue_core::duel::text::spotlight::Mode;
use neue_kit::reader::What;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::voice::{Heard, Phase};
use neue_pages::shell::PageId;
use neue_pages::sound::ORDINARY;

const SPEAK: &str = "hold:duel:speak";
const M: Input<'static> = Input::Key("m", false, false, false);

fn mode(t: &Table) -> Option<Mode> {
    t.duel().spot.open.as_ref().map(|st| st.mode)
}

fn line_of(t: &Table) -> Option<String> {
    t.duel().spot.open.as_ref().map(|st| st.text.clone())
}

fn phase(t: &Table) -> Phase {
    t.duel().voice.phase
}

/// The desk's table with a voice.
fn desk() -> (Table, Ear) {
    let mut t = Table::desk();
    let ear = Ear::given(&mut t);
    (t, ear)
}

fn down(t: &mut Table) {
    assert!(t.window.hands.dispatch(M).handled, "M is the voice's");
}

fn up(t: &mut Table) {
    t.window.hands.dispatch(Input::LetGo(Some("m")));
}

fn aloud(t: &mut Table) {
    t.window.hands.app.update_settings(|s| s.duel.speak = true);
}

/// A move of Ai's at the seat across, or of the person's on that seat's cards.
fn across(t: &mut Table, by: &str, action: DuelAction) {
    let by = Provenance { by: by.into(), ai_seat: Some(1), ..Provenance::default() };
    t.duels(|d, _| {
        let game = d.game.as_ref().expect("a duel");
        let acted = game.act(&[action], Some(1), 0, false, Some(&by), &[]).expect("made");
        assert_eq!(acted.problem, None);
        d.game = Some(acted.game);
    });
}

fn phase_to(phase: DuelPhase) -> DuelAction {
    DuelAction::Phase(action::Phase { phase })
}

/// B617: what the other player does is said as it lands, once and as this seat may see it, and only where that is asked for.
#[test]
fn the_other_seats_moves_are_said_aloud_once_and_name_no_hidden_card() {
    let (mut t, ear) = desk();
    across(&mut t, Provenance::AI, phase_to(DuelPhase::Standby));
    t.pass(2_000);
    assert!(ear.aloud().is_empty(), "nothing unless that is asked for");
    aloud(&mut t);
    t.pass(2_000);
    assert!(ear.aloud().is_empty(), "nor what was done before it was");

    // A card Set from its hand: this seat sees that one was.
    let card = t.hand(1)[0];
    let name = t.name(card);
    let to = zone(1, ZoneKind::Spell, 0);
    let set =
        action::Move { uid: card, to, pos: Some(CardPosition::FaceDownAtk), how: Some("set".into()), over: false };
    across(&mut t, Provenance::AI, DuelAction::Move(set));
    t.pass(300);
    assert!(ear.aloud().is_empty(), "the table is not still yet");
    t.pass(2_000);
    let said = ear.aloud();
    assert!(
        said.len() == 1 && said[0] == "Sam sets a card in S/T 1." && !said[0].contains(&name),
        "{said:?}, of {name}"
    );
    t.pass(2_000);
    assert!(ear.aloud().is_empty(), "once");

    // The person's own hand on its cards, and its talk, are not its moves.
    across(&mut t, Provenance::PERSON, phase_to(DuelPhase::Main1));
    across(&mut t, Provenance::AI, DuelAction::Chat(action::Chat { seat: 1, text: "Well played".into() }));
    t.pass(2_000);
    assert!(ear.aloud().is_empty());

    // While the person speaks, or anything else is heard, it waits; and of a run the last few are said.
    down(&mut t);
    for lp in 1..=5 {
        across(&mut t, Provenance::AI, DuelAction::Lp(action::Lp { seat: 1, delta: -100 * lp, set: None }));
    }
    t.pass(2_000);
    assert!(ear.aloud().is_empty(), "not over the person");
    up(&mut t);
    ear.told().taken = true;
    ear.tells(&mut t, Heard::Over);
    t.pass(2_000);
    assert!(ear.aloud().is_empty(), "nor over what is read");
    ear.told().taken = false;
    t.pass(2_000);
    let said = ear.aloud();
    assert!(said.len() == 1 && said[0].starts_with("2 moves before. ") && said[0].contains("500"), "{said:?}");
    assert!(!said[0].contains(" 100"), "{said:?}");

    // Taken back and made anew, only the new one is said.
    t.duels(|d, _| d.game = Some(d.game.as_ref().expect("a duel").undo().expect("undone")));
    across(&mut t, Provenance::AI, DuelAction::Lp(action::Lp { seat: 1, delta: -900, set: None }));
    t.pass(2_000);
    let said = ear.aloud();
    assert!(said.len() == 1 && said[0].contains("900") && !said[0].contains("before"), "{said:?}");
}

/// The log holds a die's number back while it rolls, and so does the voice; a move taken back and made again is not news.
#[test]
fn a_die_is_said_once_it_lies_and_a_move_made_again_is_not_said_twice() {
    let (mut t, ear) = desk();
    aloud(&mut t);
    t.pass(1_000);
    // Thrown, with the clock where it is.
    let now = common::table::clock_at(0);
    common::table::clock_at(now);
    t.window.hands.app.with(|d: &mut Duels, _| {
        let game = d.game.as_ref().expect("a duel");
        let by = Provenance { by: Provenance::AI.into(), ai_seat: Some(1), ..Provenance::default() };
        let rolls = DuelAction::Dice(Box::new(action::Dice { seat: 1, value: 1, toss: None }));
        d.game = Some(game.act(&[rolls], Some(1), now, false, Some(&by), &[]).expect("made").game);
    });
    t.window.settled();
    let mut waited = 0;
    while ear.told().said.is_empty() {
        let hidden = t.window.mentions("rolls a die\u{2026}");
        t.pass(50);
        waited += 50;
        assert!(waited < 10_000, "it is never said");
        assert!(!hidden || ear.told().said.is_empty() || !t.window.mentions("rolls a die\u{2026}"), "said in the air");
    }
    assert!(waited > 900, "a die is in the air for a second: {waited}");
    assert!(ear.aloud()[0].contains("rolls a die: "));

    across(&mut t, Provenance::AI, DuelAction::Lp(action::Lp { seat: 1, delta: -700, set: None }));
    t.pass(2_000);
    assert_eq!(ear.aloud().len(), 1);
    t.duels(|d, _| d.game = Some(d.game.as_ref().expect("a duel").undo().expect("undone")));
    t.pass(2_000);
    t.duels(|d, _| d.game = Some(d.game.as_ref().expect("a duel").redo().expect("made again")));
    t.pass(2_000);
    assert!(ear.aloud().is_empty(), "it was said");
}

#[test]
fn a_command_is_said_shown_and_then_made() {
    let (mut t, ear) = desk();
    let had = t.entries();
    down(&mut t);
    assert_eq!((mode(&t), phase(&t)), (Some(Mode::Listening), Phase::Listening));
    assert!(t.window.says("Listening") && t.window.says("Let go to send") && t.window.says("0 %"));
    // Its own repeats, and the letter they would type, are nothing.
    for _ in 0..3 {
        assert!(t.window.hands.dispatch(Input::Again("m", false, false, false)).handled);
        t.window.typed("m");
    }
    assert_eq!((ear.told().listens, line_of(&t).as_deref()), (1, Some("")));
    let card = t.held(0, true, 0);
    assert!(ear.told().hints.contains(&t.name(card)), "{}", ear.told().hints);
    ear.tells(&mut t, Heard::Level(0.05));
    ear.tells(&mut t, Heard::Partial("summon hand".into()));
    assert!(t.window.says("30 %") && t.window.says("\u{201c}summon hand\u{201d}"), "{:?}", t.window.said());
    ear.tells(&mut t, Heard::Level(0.9));
    assert!(t.window.says("100 %"));
    assert_eq!(ear.told().stops, 0, "it is held yet");
    up(&mut t);
    assert_eq!(ear.told().stops, 1);
    // It is told again with every slice, so that a stop is never lost.
    ear.tells(&mut t, Heard::Level(0.1));
    assert_eq!(ear.told().stops, 2);
    ear.tells(&mut t, Heard::Writing);
    assert!(t.window.says("Writing out what you said\u{2026}") && t.window.says("Writing"));
    ear.tells(&mut t, Heard::Words("Summon hand one to monster three.".into()));
    assert_eq!((mode(&t), phase(&t), t.entries()), (Some(Mode::Heard), Phase::Heard, had), "shown, and not made");
    assert_eq!(line_of(&t).as_deref(), Some("summon h1 to m3"));
    assert!(t.window.mentions("Summon hand one to monster three."), "{:?}", t.window.said());
    let first = t.hand(0)[0];
    t.key("enter");
    assert_eq!((mode(&t), t.zone(0, ZoneKind::Monster, 2)), (None, Some(first)));
    assert!(ear.aloud().is_empty(), "nothing is said aloud unless that is asked for");
}

#[test]
fn yes_makes_what_is_shown_and_no_drops_it() {
    let (mut t, ear) = desk();
    aloud(&mut t);
    let had = t.entries();
    ear.says(&mut t, "yes");
    let nothing = "Nothing to confirm. Say the move first.";
    assert!(t.window.says(nothing), "{:?}", t.window.said());
    // After a question there is nothing to confirm either: it is answered, and not asked again.
    ear.says(&mut t, "how many cards in my hand");
    assert_eq!((mode(&t), line_of(&t).as_deref()), (Some(Mode::Answer), Some("my hand")));
    assert_eq!(ear.aloud().len(), 1);
    ear.says(&mut t, "yes");
    assert!(t.window.says(nothing), "{:?}", t.window.said());
    ear.says(&mut t, "draw a card");
    assert_eq!((mode(&t), t.entries()), (Some(Mode::Heard), had));
    assert_eq!(ear.aloud().len(), 1, "read back once");
    // M is the voice's again in a box that holds words heard, not a letter of the line's.
    ear.says(&mut t, "yes");
    assert_eq!((mode(&t), t.entries()), (None, had + 1));
    assert_eq!(ear.told().listens, 5);
    ear.says(&mut t, "draw a card");
    ear.says(&mut t, "cancel");
    assert_eq!((mode(&t), t.entries()), (None, had + 1));
    ear.says(&mut t, "undo");
    assert_eq!(mode(&t), None);
    assert_eq!(t.duel().shown().expect("a duel").cursor, had, "the draw is taken back");
}

#[test]
fn a_move_is_made_at_once_where_nothing_is_to_confirm() {
    let (mut t, ear) = desk();
    t.window.hands.app.update_settings(|s| s.duel.voice_confirm = false);
    let had = t.entries();
    ear.says(&mut t, "draw a card");
    assert_eq!((mode(&t), t.entries()), (None, had + 1));
    // What the table will not do is shown with its words and why.
    ear.says(&mut t, "attack monster one with monster two");
    assert_eq!(t.entries(), had + 1);
    let st = t.duel().spot.open.clone().expect("the box says why");
    assert!(st.problem.is_some(), "{st:?}");
    assert_eq!(st.heard.as_deref(), Some("attack monster one with monster two"));
    assert!(!st.text.is_empty(), "the line stands to be put right: {st:?}");
}

#[test]
fn what_is_read_back_is_the_move_the_answer_or_what_changed() {
    let (mut t, ear) = desk();
    ear.says(&mut t, "how many cards in my hand");
    assert!(ear.aloud().is_empty());
    t.key("escape");
    aloud(&mut t);
    t.window.hands.app.update_settings(|s| s.ai.speech_rate = 1.25);
    let (had, log) = (t.entries(), t.log());
    ear.says(&mut t, "what is hand two");
    assert_eq!(t.duel().inspected, Some(t.hand(0)[1]), "a card asked after is the card read");
    ear.aloud();
    ear.says(&mut t, "how many cards in my hand");
    let answer = t.duel().spot.open.as_ref().and_then(|st| st.answer.clone()).expect("answered in the box");
    assert_eq!(ear.told().said, [(answer.clone(), 1.25)]);
    assert!(t.window.says(&answer));
    assert_eq!((t.entries(), t.log()), (had, log), "a question is in no log");
    ear.aloud();
    // A move is read as the box words it, never as it was said.
    ear.says(&mut t, "summon hand one to monster three");
    let words = ear.aloud();
    let name = t.name(t.hand(0)[0]);
    assert!(words.len() == 1 && words[0].contains(&name) && words[0].contains("M3"), "{words:?}");
    // The table is another since: nothing is made, and it says so aloud too.
    let card = t.hand(0)[1];
    t.put(card, zone(0, ZoneKind::Monster, 4));
    let had = t.entries();
    ear.says(&mut t, "yes");
    assert_eq!(t.entries(), had);
    assert_eq!(ear.aloud(), ["The table changed. Check the move again."]);
    assert!(t.window.mentions("The table changed."), "{:?}", t.window.said());
    ear.says(&mut t, "yes");
    assert!(t.entries() > had && mode(&t).is_none());
    // A line typed is not read back, and its answer is.
    ear.aloud();
    t.spot_line("bp");
    assert!(ear.aloud().is_empty());
    t.spot_line("?hand");
    assert_eq!(ear.aloud().len(), 1);
    // What it was saying it says no more once it listens, or it would hear itself.
    let (hushes, listens) = {
        let told = ear.told();
        (told.hushes, told.listens)
    };
    assert_eq!(hushes, listens);
    // A voice that only hears is asked to say nothing.
    t.key("escape");
    ear.told().dumb = true;
    ear.says(&mut t, "how many cards in my hand");
    assert!(ear.aloud().is_empty());
}

#[test]
fn nothing_said_puts_the_box_back_to_typing() {
    let (mut t, ear) = desk();
    t.key("m");
    ear.tells(&mut t, Heard::Failed("Nothing was said".into()));
    let soon = "Nothing heard. Hold to speak, and let go when you are done.";
    assert_eq!((phase(&t), t.note()), (Phase::Failed, soon.trim_end_matches('.').to_string()));
    t.pass(400);
    assert_eq!(mode(&t), Some(Mode::Typing));
    // In the box too, though there is no line it is said of.
    let why = t.duel().spot.open.as_ref().and_then(|st| st.problem.clone());
    assert_eq!((why.as_deref(), t.window.says(soon)), (Some(soon), true));
    // The keys are the line's again, an m with them.
    t.spot_types("m1");
    assert_eq!((line_of(&t).as_deref(), ear.told().listens), (Some("m1"), 1));
    t.key("escape");
    // It ended with nothing at all: typing again, and nothing said of it.
    down(&mut t);
    ear.tells(&mut t, Heard::Over);
    assert_eq!((phase(&t), t.duel().voice.held), (Phase::Idle, false));
    assert_eq!(mode(&t), Some(Mode::Listening), "for a moment yet");
    // What it says after its end is nothing.
    ear.tells(&mut t, Heard::Words("draw a card".into()));
    assert_eq!((line_of(&t).as_deref(), phase(&t)), (Some(""), Phase::Idle));
    t.pass(400);
    assert_eq!(t.duel().spot.open.as_ref().map(|st| (st.mode, st.problem.clone())), Some((Mode::Typing, None)));
    up(&mut t);
    // The voice's own reason, as it says it.
    t.key("escape");
    t.key("m");
    ear.tells(&mut t, Heard::Failed("The microphone went away.".into()));
    assert_eq!(t.note(), "The microphone went away");
}

#[test]
fn words_nobody_waits_for_are_dropped() {
    let (mut t, ear) = desk();
    let had = t.entries();
    t.window.hands.app.update_settings(|s| s.duel.voice_confirm = false);
    // Shut with Esc while it listens, and while it writes out.
    for writes in [false, true] {
        down(&mut t);
        let turn = ear.told().turn;
        if writes {
            up(&mut t);
            ear.tells(&mut t, Heard::Writing);
        }
        t.key("escape");
        assert_eq!((mode(&t), phase(&t)), (None, Phase::Idle));
        assert_eq!(ear.told().forgets, 1 + usize::from(writes));
        ear.tells_of(&mut t, turn, Heard::Words("draw a card".into()));
        assert_eq!((t.entries(), mode(&t)), (had, None), "its words come and change nothing");
        up(&mut t);
    }
    // Spoken over: only the last is heard.
    t.key("m");
    let first = ear.told().turn;
    t.key("m");
    ear.tells_of(&mut t, first, Heard::Words("end turn".into()));
    assert_eq!((t.entries(), phase(&t)), (had, Phase::Listening));
    ear.tells(&mut t, Heard::Words("draw a card".into()));
    assert_eq!(t.entries(), had + 1);
    // Another page.
    down(&mut t);
    t.window.go(PageId::Decks);
    t.window.go(PageId::Duel);
    assert_eq!((phase(&t), t.duel().voice.held, ear.told().forgets), (Phase::Idle, false, 3));
    ear.tells(&mut t, Heard::Words("draw a card".into()));
    assert_eq!(t.entries(), had + 1);
}

#[test]
fn the_word_listens_while_it_is_held() {
    let (mut t, ear) = desk();
    let at = t.window.at(SPEAK);
    assert_eq!(t.read_in(SPEAK), "Speak");
    let press = |t: &Table| {
        let presses = t.window.hands.page.presses();
        let (press, _) = presses.into_iter().find(|(press, _)| press.name == SPEAK).expect("the word");
        (press.caption.clone().unwrap_or_default(), press.tip.clone().unwrap_or_default())
    };
    assert_eq!(press(&t), ("Hold to speak".into(), "Hold to speak a command \u{b7} Hold M".into()));
    t.window.point(at);
    t.window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    assert_eq!((phase(&t), ear.told().listens), (Phase::Listening, 1));
    assert_eq!(t.read_in(SPEAK), "Listening");
    assert_eq!(press(&t).1, "Listening \u{b7} let go to send \u{b7} Hold M");
    t.window.point((at.0 + 2.0, at.1));
    assert!(t.duel().voice.held, "it moved, and is on the word yet");
    t.window.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
    assert_eq!((t.duel().voice.held, ear.told().stops), (false, 1));
    ear.tells(&mut t, Heard::Writing);
    assert_eq!(t.read_in(SPEAK), "Writing");
    ear.tells(&mut t, Heard::Words("draw a card".into()));
    assert_eq!(line_of(&t).as_deref(), Some("draw"));
    t.key("escape");
    // Off the word it has let go, and coming back is no new press; what is under the hand is not carried.
    let (entries, hand) = (t.entries(), t.hand(0));
    let on = t.card(hand[0]);
    t.window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    t.window.point(on);
    assert!(!t.duel().voice.held && ear.told().stops == 2);
    t.window.point(at);
    t.window.hands.dispatch(Input::Released(on.0, on.1, Button::Primary));
    assert_eq!((ear.told().listens, t.entries(), t.hand(0)), (2, entries, hand));
    // The other button is not a hold.
    t.key("escape");
    t.window.click_at(at, Button::Secondary);
    assert_eq!(ear.told().listens, 2);
}

/// The phone's ordinary recogniser may send what is said to its maker, and the box says so for as long as it listens: on the smallest
/// phone with the largest letters too, with the word that is held in its place. A reader is told once (B1647).
#[test]
fn that_a_command_may_leave_the_phone_is_said_while_it_may() {
    for (tall, size) in [(true, (720, 1280)), (false, (1280, 720))] {
        for letters in [1.0, 1.3, 2.0] {
            let of = format!("tall {tall} x{letters}");
            let mut t = Table::new(Form::Phone { tall }, size, 2.0);
            t.window.hands.app.font_scale = letters;
            t.window.hands.app.listened = true;
            let ear = Ear::given(&mut t);
            t.window.settled();
            let told = |t: &Table| t.window.hands.app.aloud.said().iter().filter(|said| said.name == ORDINARY).count();
            let mut had = 0;
            for (time, ordinary) in [(1, false), (2, true), (3, true)] {
                t.duels(Duels::voice_press);
                ear.tells(&mut t, Heard::Level(0.05));
                assert!(!t.window.says(ORDINARY), "{of}: the device's own, or not known to listen yet");
                if ordinary {
                    ear.tells(&mut t, Heard::Ordinary);
                    ear.tells(&mut t, Heard::Partial("summon hand one to monster zone three".into()));
                }
                assert_eq!(t.window.says(ORDINARY), ordinary, "{of}");
                // What was said stands for a moment, and another would stand beside it.
                let now = told(&t);
                assert!(if time == 3 { now <= had } else { now == usize::from(ordinary) }, "{of}: {now}, {time}");
                had = now;
                if ordinary {
                    let read = t.window.hands.page.readings();
                    let line = read.iter().find(|r| r.value == ORDINARY).expect("the line").exact;
                    let inside = line[0] >= 0.0 && line[2] <= size.0 as f32 && line[3] <= size.1 as f32;
                    assert!(inside, "{of}: {line:?}");
                    let (seen, whole) = (t.window.hands.page.press_at(SPEAK), t.window.hands.page.whole(SPEAK));
                    assert!(seen.zip(whole).is_some_and(|(a, b)| a[3] - a[1] + 1.0 >= b[3] - b[1]), "{of}: the word");
                }
                t.duels(|d, _| d.voice_release());
                ear.tells(&mut t, Heard::Writing);
                assert!(!t.window.says(ORDINARY), "{of}: it listens no more");
                ear.tells(&mut t, Heard::Over);
                t.duels(|d, _| d.close_spotlight());
            }
        }
    }
}

/// With no duel there is no box, and it listens all the same: the window says it in the box's place.
#[test]
fn with_no_box_the_window_says_that_a_command_may_leave_the_phone() {
    let times = |t: &Table| t.window.said().iter().filter(|words| *words == ORDINARY).count();
    let (mut t, ear) = desk();
    t.duels(|d, _| d.game = None);
    t.duels(Duels::voice_press);
    ear.tells(&mut t, Heard::Ordinary);
    assert_eq!((mode(&t), times(&t)), (None, 1));
    ear.tells(&mut t, Heard::Over);
    assert_eq!(times(&t), 0);
}

/// A dialog, or Ai's panel over all of a phone, hides the box and not what it says of who listens.
#[test]
fn what_stands_over_the_box_does_not_hide_that_a_command_may_leave_the_phone() {
    let times = |t: &Table| t.window.said().iter().filter(|words| *words == ORDINARY).count();
    let noted = |t: &Table| {
        t.window.hands.page.said().all().iter().filter(|s| s.what == What::Note && s.name == ORDINARY).count()
    };
    let mut t = Table::new(Form::Phone { tall: true }, (720, 1280), 2.0);
    let _made = connected(&mut t.window.hands.app);
    let ear = Ear::given(&mut t);
    t.duels(Duels::voice_press);
    ear.tells(&mut t, Heard::Ordinary);
    assert_eq!((times(&t), noted(&t)), (1, 0));
    neue_pages::ai::hands::open_context(&mut t.window.hands.app);
    t.window.settled();
    assert!(t.window.hands.app.dialog_open());
    assert_eq!((times(&t), noted(&t)), (1, 1), "a dialog");
    t.window.hands.app.close_dialog();
    neue_pages::ai::hands::set_open(&mut t.window.hands.app, true);
    t.window.settled();
    assert!(t.duel().voice.goes_out());
    assert_eq!((times(&t), noted(&t)), (1, 1), "Ai's panel");
    neue_pages::ai::hands::set_open(&mut t.window.hands.app, false);
    t.window.settled();
    assert_eq!((times(&t), noted(&t)), (1, 0), "the box again");
}

#[test]
fn a_finger_holds_the_word_on_a_phone() {
    for tall in [true, false] {
        let size = if tall { (1080, 2400) } else { (2400, 1080) };
        let mut t = Table::new(Form::Phone { tall }, size, 2.625);
        let ear = Ear::given(&mut t);
        let [_, top, right, bottom] = t.window.hands.page.press_at(SPEAK).expect("the word");
        // Its last pixel, at the window's side.
        let at = (right - 1.0, top.midpoint(bottom));
        t.window.hands.finger(4, FingerPhase::Down, at);
        assert_eq!((phase(&t), ear.told().listens), (Phase::Listening, 1), "tall {tall}");
        // Another finger is nobody's meanwhile, nor once the first has gone, and a little off the word is on it for a finger.
        let card = t.hand(0)[0];
        let (on, had) = (t.card(card), t.entries());
        t.window.hands.finger(5, FingerPhase::Down, on);
        t.window.hands.finger(4, FingerPhase::Moved, (at.0, bottom + 2.0));
        t.pass(1_000);
        assert!(t.duel().voice.held, "tall {tall}");
        t.window.hands.finger(4, FingerPhase::Up, at);
        assert_eq!((t.duel().voice.held, ear.told().stops), (false, 1));
        for step in 1..=8_i16 {
            t.window.hands.finger(5, FingerPhase::Moved, (on.0, on.1 - 40.0 * f32::from(step)));
        }
        t.window.hands.finger(5, FingerPhase::Up, (on.0, on.1 - 320.0));
        assert_eq!((t.entries(), t.duel().carrying), (had, false), "tall {tall}");
        ear.tells(&mut t, Heard::Words("draw a card".into()));
        assert_eq!(line_of(&t).as_deref(), Some("draw"));
        // The next finger is the table's again, and one the system takes away has let go.
        t.duels(|d, _| d.close_spotlight());
        t.window.hands.finger(6, FingerPhase::Down, at);
        t.window.hands.finger(6, FingerPhase::Cancelled, at);
        assert_eq!((t.duel().voice.held, ear.told().listens), (false, 2));
        assert_eq!(ear.told().stops, 2);
        t.duels(|d, _| d.close_spotlight());
        t.tap_at(t.card(card));
        assert_eq!(t.duel().inspected, Some(card), "tall {tall}");
    }
}

#[test]
fn a_window_that_loses_the_keyboard_lets_go() {
    let (mut t, ear) = desk();
    down(&mut t);
    // Another key up is nothing to it.
    t.window.hands.dispatch(Input::LetGo(Some("n")));
    assert!(t.duel().voice.held);
    t.window.hands.dispatch(Input::LetGo(None));
    assert_eq!((t.duel().voice.held, ear.told().stops), (false, 1));
    // And the next M is a new one.
    down(&mut t);
    assert_eq!(ear.told().listens, 2);
}

#[test]
fn a_line_keeps_its_letters_and_alt_m_speaks_over_it() {
    let (mut t, ear) = desk();
    let alt = Input::Key("m", false, false, true);
    // In the log's box and in the line, m is a letter.
    t.key("ctrl enter");
    t.window.typed("he");
    assert!(!t.window.hands.dispatch(M).handled, "the box's own");
    t.window.typed("m");
    assert_eq!((t.duel().chat.as_str(), ear.told().listens), ("hem", 0));
    t.window.hands.dispatch(alt);
    t.window.typed("m");
    assert_eq!((t.duel().chat.as_str(), ear.told().listens, mode(&t)), ("hem", 1, Some(Mode::Listening)));
    t.window.hands.dispatch(Input::LetGo(Some("m")));
    ear.tells(&mut t, Heard::Over);
    t.key("escape");
    t.key("slash");
    t.spot_types("m1");
    assert_eq!((line_of(&t).as_deref(), ear.told().listens), (Some("m1"), 1));
    // Spoken over a line typed, "yes" is said of that line.
    t.key("escape");
    t.key("slash");
    t.spot_types("draw");
    let had = t.entries();
    t.key("alt m");
    assert_eq!((mode(&t), line_of(&t).as_deref()), (Some(Mode::Listening), Some("draw")));
    ear.tells(&mut t, Heard::Words("yes".into()));
    assert_eq!((t.entries(), mode(&t)), (had + 1, None));
}

#[test]
fn cues_and_what_no_line_reads_are_answered_in_the_box() {
    let (mut t, ear) = desk();
    // Nobody sits across: with Ai here a cue is given to it.
    t.window.hands.app.update_settings(|s| s.ai.enabled = false);
    let had = t.entries();
    ear.says(&mut t, "no response");
    assert!(t.window.says("No Ai sits at this table."), "{:?}", t.window.said());
    ear.says(&mut t, "the weather is fair");
    assert!(t.window.says("Didn't catch that."), "{:?}", t.window.said());
    assert_eq!(t.entries(), had);
    t.key("escape");
    // With a chain open it passes priority across the screen.
    let spell = t.held(0, false, 0);
    let at = t.hand(0).iter().position(|u| *u == spell).expect("in the hand") + 1;
    t.played(&format!("a h{at}"));
    let had = t.entries();
    assert!(!t.state().chain.is_empty());
    ear.says(&mut t, "no response");
    assert_eq!((t.entries(), mode(&t)), (had + 1, None));
    let last = t.duel().game.as_ref().and_then(|g| g.entries.last()).map(|e| e.action.clone());
    assert_eq!(last, Some(DuelAction::Answer(Answer { seat: 0, respond: false })));
}

#[test]
fn from_the_palette_one_press_listens_and_the_next_sends() {
    let (mut t, ear) = desk();
    let toggle = |t: &mut Table| t.duels(Duels::voice_toggle);
    toggle(&mut t);
    assert_eq!((phase(&t), ear.told().listens), (Phase::Listening, 1));
    toggle(&mut t);
    assert_eq!((t.duel().voice.held, ear.told().stops), (false, 1));
    // Until it writes, another press is no new listening.
    toggle(&mut t);
    assert_eq!((phase(&t), ear.told().listens), (Phase::Listening, 1));
    ear.tells(&mut t, Heard::Words("draw a card".into()));
    toggle(&mut t);
    assert_eq!(ear.told().listens, 2);
    // Held in two places at once, it is one listening; let go of once it writes already, there is nothing to stop.
    ear.tells(&mut t, Heard::Over);
    t.duels(|d, _| d.close_spotlight());
    down(&mut t);
    let at = t.window.at(SPEAK);
    t.window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    assert_eq!(ear.told().listens, 3);
    let stops = ear.told().stops;
    ear.tells(&mut t, Heard::Writing);
    up(&mut t);
    t.window.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
    assert_eq!((t.duel().voice.held, phase(&t)), (false, Phase::Writing));
    assert_eq!(ear.told().stops, stops);
}

#[test]
fn over_a_replay_and_with_no_duel_nothing_is_heard() {
    let (mut t, ear) = desk();
    t.window.hands.app.update_settings(|s| s.duel.voice_confirm = false);
    t.key("m");
    t.duels(|d, _| {
        let game = d.game.clone().expect("a duel");
        assert!(d.open_game("a replay", &game));
    });
    let had = t.entries();
    ear.tells(&mut t, Heard::Words("draw a card".into()));
    assert_eq!((t.entries(), mode(&t), phase(&t)), (had, None, Phase::Idle));
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let ear = Ear::given(&mut t);
    t.key("m");
    // The words likely are the commands' own.
    assert!(ear.told().hints.starts_with("summon, set, activate"), "{}", ear.told().hints);
    ear.tells(&mut t, Heard::Words("draw a card".into()));
    assert_eq!(mode(&t), None);
}

#[test]
fn a_duel_spoken_is_the_duel_typed() {
    let lines = [
        ("Draw a card.", "draw"),
        ("Main phase one", "main1"),
        ("Normal summon hand one to monster zone three.", "summon h1 to m3"),
        ("Set the second card in my hand in back row two", "set h2 in s2"),
        ("Battle phase", "bp"),
        ("End turn", "end"),
    ];
    let (mut spoken, ear) = desk();
    let mut typed = Table::desk();
    let had = typed.entries();
    for (said, line) in lines {
        ear.says(&mut spoken, said);
        assert_eq!(mode(&spoken), Some(Mode::Heard), "{said:?}: {:?}", spoken.duel().spot.open);
        ear.says(&mut spoken, "yes");
        assert_eq!(mode(&spoken), None, "{said:?}: {:?}", spoken.duel().spot.open);
        typed.spot_line(line);
    }
    assert!(typed.entries() > had + 5);
    let of = |t: &Table| {
        let game = t.duel().game.clone().expect("a duel");
        game.entries.into_iter().map(|e| e.action).collect::<Vec<_>>()
    };
    assert_eq!(of(&spoken), of(&typed));
}

#[test]
fn where_nothing_hears_it_says_so() {
    let mut t = Table::desk();
    let gone = |t: &mut Table| {
        t.pass(9_000);
        assert_eq!(t.note(), "");
    };
    // No voice at all: there is no microphone, and what is chosen for one is kept.
    t.key("m");
    assert_eq!(t.note(), "No microphone could be found");
    assert_eq!(mode(&t), None);
    let was = t.window.hands.app.settings().duel.clone();
    for row in ["Say the moves aloud", "Make spoken moves at once"] {
        gone(&mut t);
        t.click("duel:bar:table");
        t.choose(row);
        assert_eq!(t.note(), "", "{row}");
    }
    let now = t.window.hands.app.settings().duel.clone();
    assert_eq!((now.speak, now.voice_confirm), (!was.speak, !was.voice_confirm));
    gone(&mut t);
    // One with no microphone.
    let ear = Ear::given(&mut t);
    ear.told().deaf = true;
    t.window.hands.lay_out();
    let deaf = "No microphone could be found";
    assert_eq!(t.window.why_not(SPEAK).as_deref(), Some(deaf));
    t.click(SPEAK);
    assert_eq!((t.note().as_str(), ear.told().listens), ("", 0));
    t.key("m");
    assert_eq!((t.note().as_str(), mode(&t), phase(&t)), (deaf, None, Phase::Failed));
}

#[test]
fn the_menu_turns_reading_back_and_confirming() {
    let (mut t, _ear) = desk();
    let set = |t: &Table| {
        let duel = &t.window.hands.app.settings().duel;
        (duel.speak, duel.voice_confirm)
    };
    assert_eq!(set(&t), (false, true));
    for (row, after) in [
        ("Say the moves aloud", (true, true)),
        ("Make spoken moves at once", (true, false)),
        ("Keep the moves silent", (false, false)),
        ("Confirm spoken moves first", (false, true)),
    ] {
        t.click("duel:bar:table");
        t.choose(row);
        assert_eq!(set(&t), after, "{row}");
    }
}

#[test]
fn it_is_looked_at_only_while_it_listens() {
    let (mut t, ear) = desk();
    let wakes = |t: &Table| t.window.hands.shell.wakes(&t.window.hands.app, t.window.hands.clock);
    t.pass(9_000);
    assert_eq!(wakes(&t), None, "a voice that waits asks for nothing");
    let asked = ear.told().asked;
    down(&mut t);
    assert!(wakes(&t).is_some());
    t.pass(700);
    let looks = ear.told().asked - asked;
    assert!((5..=30).contains(&looks), "{looks} looks in 700 ms");
    // Silence draws nothing.
    assert!(!t.window.hands.dispatch(Input::Tick).redraw);
    up(&mut t);
    ear.tells(&mut t, Heard::Words("draw a card".into()));
    t.key("escape");
    t.pass(9_000);
    assert_eq!(wakes(&t), None);
}

#[test]
fn m_is_a_letter_of_what_is_written_to_ai_beside_a_box_that_holds_words_heard() {
    let (mut t, ear) = desk();
    ear.says(&mut t, "draw a card");
    assert_eq!((mode(&t), ear.told().listens), (Some(Mode::Heard), 1));
    t.window.hands.app.update_settings(|s| {
        s.ai.enabled = true;
        s.ai.panel_open = true;
        s.ai.connections = vec![common::ai::connection("one")];
        s.ai.active = Some("one".into());
    });
    t.window.settled();
    t.window.click("ai:box");
    t.window.typed("m");
    t.window.settled();
    assert_eq!((common::ai::draft(&t.window).as_str(), ear.told().listens), ("m", 1), "nobody listens for it");
}
