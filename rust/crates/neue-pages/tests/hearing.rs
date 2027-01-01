//! Speaking to Ai (`AiVoice.kt`): the microphone at the box, talk mode, an answer read aloud, the speech model fetched, and the
//! one microphone shared with the table, over a voice of the tests' own.

use neue_pages_common as common;

use common::ai::{Made, ai, connected, draft, long, open, show};
use common::mouth::{Mouth, until};
use common::table::Table;
use common::window::Window;
use neue_core::ai::chat::{ChatTurn, MODE_CHAT, MODE_DUEL};
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::duel::text::spotlight::Mode;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_kit::reader::What;
use neue_pages::ai::hearing;
use neue_pages::ai::run::{Problem, Told};
use neue_pages::builder::Form;
use neue_pages::chessy::stage;
use neue_pages::desk::Input;
use neue_pages::pages::duel::net::{Network, table_over};
use neue_pages::shell::PageId;
use neue_pages::sound::{ORDINARY, Sound};
use neue_sound::Heard;

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (2560, 1440), 1.0);
const SPEAK: &str = "ai:speak";
const TALK: &str = "ai:talk";
const DOWNLOAD: &str = "ai:voice:download";
const M: Input<'static> = Input::Key("m", false, false, false);

/// The panel with a connection, a run of nobody's and a voice.
fn desk() -> (Window, Made, Mouth) {
    let (mut w, made) = open(DESK);
    w.hands.app.update_settings(|s| s.ai.panel_width = 720.0);
    let mouth = Mouth::given(&mut w.hands.app);
    w.settled();
    (w, made, mouth)
}

fn notice(w: &Window, words: &str) -> bool {
    w.mentions(words)
}

/// Whether somebody is listened to, the thread's own word for it.
fn listens(mouth: &Mouth, times: usize) -> bool {
    let kept = mouth.kept();
    kept.asks.len() == times && kept.open == 1
}

/// An action chosen, as from a menu: a moment after the one before, which would else be the same press heard twice.
fn does(w: &mut Window, action: DeskAction) {
    w.hands.clock += 1_000;
    w.hands.dispatch(Input::Chosen(action));
}

/// The run's answer, landed.
fn lands(made: &Made, words: &str) {
    let mut session = made.0.borrow().begun.last().expect("begun").session.clone();
    session.turns.push(ChatTurn::assistant(words, 0));
    let mut kept = made.0.borrow_mut();
    kept.tells.push_back(Told::Session(Box::new(session)));
    kept.tells.push_back(Told::Over { problem: None, out_of_steps: false });
}

#[test]
fn what_is_said_goes_into_the_box_after_what_is_there_and_is_not_sent() {
    let (mut w, made, mouth) = desk();
    w.click("ai:box");
    w.typed("Look at this  ");
    neue_pages::ai::hands::lets_go(&mut w.hands.app);
    w.click(SPEAK);
    until(&mut w, "listened to", |_| listens(&mouth, 1));
    assert!(w.says("Stop") && w.says("Listening \u{b7} pause to finish") && w.mentions("  listening"));
    assert!(hearing::microphone(&w.hands.app) && !hearing::talking(&w.hands.app));
    assert!(!mouth.kept().asks[0].command);
    mouth.hears(Heard::Level(0.05));
    until(&mut w, "a level", |w| w.says("30%"));
    mouth.hears(Heard::Level(1.0));
    until(&mut w, "the most", |w| w.says("100%"));
    mouth.hears(Heard::Partial("and what".into()));
    until(&mut w, "words so far", |w| draft(w) == "Look at this and what");
    mouth.hears(Heard::Transcribing);
    until(&mut w, "written out", |w| w.mentions("writing down what you said"));
    assert!(w.says("Speak") && hearing::microphone(&w.hands.app), "it is not over yet");
    mouth.hears(Heard::Final(" and what of that? ".into()));
    until(&mut w, "over", |w| !hearing::microphone(&w.hands.app));
    assert_eq!(draft(&w), "Look at this and what of that?");
    assert!(made.0.borrow().begun.is_empty(), "to be read over first");
    w.typed("!");
    assert_eq!(draft(&w), "Look at this and what of that?!", "the keys are the box's");
    assert!(w.says("Enter sends"));
}

/// How often a screen reader was told that what is said may leave the phone: what stands for it now.
fn told(w: &Window) -> usize {
    w.hands.app.aloud.said().iter().filter(|said| said.name == ORDINARY).count()
}

/// The phone's ordinary recogniser may send what is said to its maker: that is said for as long as it listens, by the box, and over the
/// page where the box is out of sight. The device's own is never said to (B1647).
#[test]
fn that_what_is_said_may_leave_the_phone_is_said_while_it_may() {
    let (mut w, _, mouth) = desk();
    w.hands.app.listened = true;
    w.click(SPEAK);
    until(&mut w, "listened to", |_| listens(&mouth, 1));
    mouth.hears(Heard::Level(0.05));
    until(&mut w, "a level", |w| w.says("30%"));
    assert!(!w.says(ORDINARY) && told(&w) == 0, "the device's own");
    // It lacks the language, and the other takes over.
    mouth.hears(Heard::Ordinary);
    until(&mut w, "said so", |w| w.says(ORDINARY));
    assert_eq!(told(&w), 1);
    for words in ["and", "and what"] {
        mouth.hears(Heard::Partial(words.into()));
        until(&mut w, "words so far", |w| draft(w) == words);
        assert!(w.says(ORDINARY) && told(&w) == 1, "not at every word");
    }
    let times = |w: &Window| w.said().iter().filter(|words| *words == ORDINARY).count();
    // Out of sight or behind the list of conversations, the box says nothing: the window does, once.
    for open in [false, true] {
        neue_pages::ai::hands::set_open(&mut w.hands.app, open);
        w.settled();
        assert_eq!((times(&w), told(&w)), (1, 1), "open: {open}");
    }
    mouth.hears(Heard::Transcribing);
    until(&mut w, "written out", |w| w.mentions("writing down what you said"));
    assert!(!w.says(ORDINARY), "it listens no more");
    mouth.hears(Heard::Final("and what".into()));
    until(&mut w, "over", |w| !hearing::microphone(&w.hands.app));
    // The next is the device's own until it is told otherwise.
    w.click(SPEAK);
    until(&mut w, "listened to", |_| listens(&mouth, 2));
    assert!(!w.says(ORDINARY));
}

type Does = Box<dyn Fn(&mut Window)>;

/// Whatever comes over the box, the window says it there, once and over it; and the box again once that is gone.
#[test]
fn what_stands_over_the_box_does_not_hide_that_what_is_said_may_leave_the_phone() {
    let (mut w, _) = open((Form::Phone { tall: true }, (720, 1280), 2.0));
    let mouth = Mouth::given(&mut w.hands.app);
    w.click(SPEAK);
    until(&mut w, "listened to", |_| listens(&mouth, 1));
    mouth.hears(Heard::Ordinary);
    until(&mut w, "said so", |w| w.says(ORDINARY));
    // How often it is said, and whether over the page: the window's own stands on a ground.
    let said = |w: &Window| {
        let noted = w.hands.page.said().all().iter().filter(|s| s.what == What::Note && s.name == ORDINARY).count();
        (w.said().iter().filter(|words| *words == ORDINARY).count(), noted)
    };
    assert_eq!(said(&w), (1, 0));
    let card = w.hands.app.builder.deck.main[0];
    let over: [(&str, Does); 4] = [
        ("a dialog", Box::new(|w| neue_pages::ai::hands::open_context(&mut w.hands.app))),
        ("the card large", Box::new(move |w| w.hands.app.desk.viewing = Some(card))),
        ("the palette", Box::new(|w| does(w, DeskAction::Palette))),
        ("a menu", Box::new(|w| w.click("ai:more"))),
    ];
    for (what, comes) in over {
        comes(&mut w);
        w.settled();
        assert!(w.hands.app.covered(), "{what}");
        assert_eq!(said(&w), (1, 1), "{what}");
        w.key("escape");
        w.settled();
        assert_eq!(said(&w), (1, 0), "{what} gone");
        assert!(hearing::microphone(&w.hands.app), "{what}");
    }
}

/// A dialog on a phone stands clear of the line for as long as it is there, whatever the letters, so that what closes it is pressed and
/// not the line.
#[test]
fn a_phones_dialog_stands_clear_of_the_line() {
    for (form, size) in [(Form::Phone { tall: true }, (720, 1280)), (Form::Phone { tall: false }, (1280, 720))] {
        for letters in [1.0, 2.0] {
            let (mut w, _) = open((form, size, 2.0));
            let mouth = Mouth::given(&mut w.hands.app);
            w.hands.app.font_scale = letters;
            w.settled();
            w.click(SPEAK);
            until(&mut w, "listened to", |_| listens(&mouth, 1));
            mouth.hears(Heard::Ordinary);
            until(&mut w, "said so", |w| w.says(ORDINARY));
            neue_pages::ai::hands::open_context(&mut w.hands.app);
            w.settled();
            let of = format!("{form:?} x{letters}");
            // Lying down in the largest letters it is higher than its room, and a finger draws its foot up.
            for _ in 0..if letters > 1.0 { 4 } else { 0 } {
                w.hands.drag((10.0, 300.0), (10.0, 60.0), 20);
                w.hands.wait(1_500);
            }
            let read = w.hands.page.readings();
            let line = read.iter().find(|r| r.value == ORDINARY).expect("the line").exact;
            let done = w.hands.page.press_at("ai:context:done").expect("its Done");
            assert!(done[3] <= line[1], "{of}: {done:?} over {line:?}");
            assert!(done[1] >= 0.0 && done[3] - done[1] > 0.0, "{of}: {done:?}");
            w.click("ai:context:done");
            assert!(!w.hands.app.dialog_open(), "{of}");
        }
    }
}

/// Over Chessy as well, who has the window for herself.
#[test]
fn chessy_does_not_hide_that_what_is_said_may_leave_the_phone() {
    let (mut w, _) = open((Form::Phone { tall: true }, (720, 1280), 2.0));
    let mouth = Mouth::given(&mut w.hands.app);
    w.click(SPEAK);
    until(&mut w, "listened to", |_| listens(&mouth, 1));
    mouth.hears(Heard::Ordinary);
    until(&mut w, "said so", |w| w.says(ORDINARY));
    let clock = w.hands.clock;
    stage::take_over(&mut w.hands.app, clock);
    for _ in 0..20 {
        w.hands.wait(500);
        assert!(stage::covers(&w.hands.app) && hearing::microphone(&w.hands.app));
        assert_eq!(w.said().iter().filter(|words| *words == ORDINARY).count(), 1, "once");
    }
}

/// At every turn of talk mode it is there to be read, and a reader is told once.
#[test]
fn talk_mode_says_at_every_turn_that_what_is_said_may_leave_the_phone() {
    let (mut w, made, mouth) = desk();
    w.hands.app.listened = true;
    w.click(TALK);
    for turn in 1..=2 {
        until(&mut w, "listened to", |_| listens(&mouth, turn));
        mouth.hears(Heard::Ordinary);
        until(&mut w, "said so", |w| w.says(ORDINARY));
        assert_eq!(told(&w), usize::from(turn == 1), "turn {turn}");
        mouth.hears(Heard::Final("draw".into()));
        until(&mut w, "sent", |_| made.0.borrow().begun.len() == turn);
        assert!(!w.says(ORDINARY));
        lands(&made, "An answer.");
        until(&mut w, "read", |_| mouth.kept().read.len() == turn);
        w.hands.wait(5_000);
        mouth.kept().reads = 0;
    }
}

/// On the smallest phone, either way up, with the largest letters, over the keyboard or not, the words are whole and the microphone's
/// own button and Send stand in the window.
#[test]
fn a_small_phone_has_room_for_it_and_for_the_microphone_s_button() {
    let (upright, lying) = ((Form::Phone { tall: true }, (720, 1280)), (Form::Phone { tall: false }, (1280, 720)));
    for (form, size) in [upright, lying] {
        for letters in [1.0, 1.3, 2.0] {
            for keyboard in [0, 300] {
                let (mut w, _) = open((form, size, 2.0));
                let mouth = Mouth::given(&mut w.hands.app);
                w.hands.app.font_scale = letters;
                w.hands.app.ime = keyboard;
                w.settled();
                let stands = |w: &Window, name: &str| {
                    let (seen, whole) = (w.hands.page.press_at(name), w.hands.page.whole(name));
                    seen.zip(whole).is_some_and(|(a, b)| (a[3] - a[1]) + 1.0 >= b[3] - b[1] && a[2] + 1.0 >= b[2])
                };
                let of = format!("{form:?} x{letters} keyboard {keyboard}");
                let before = (stands(&w, SPEAK), stands(&w, TALK), stands(&w, "ai:send"));
                w.click(SPEAK);
                until(&mut w, "listened to", |_| listens(&mouth, 1));
                mouth.hears(Heard::Ordinary);
                until(&mut w, "said so", |w| w.says(ORDINARY));
                let read = w.hands.page.readings();
                let line = read.iter().find(|r| r.value == ORDINARY).expect("the line").exact;
                let low = (size.1 - keyboard) as f32;
                assert!(
                    line[0] >= 0.0 && line[1] >= 0.0 && line[2] <= size.0 as f32 && line[3] <= low,
                    "{of}: {line:?}"
                );
                let after = (stands(&w, SPEAK), stands(&w, TALK), stands(&w, "ai:send"));
                assert_eq!((before, after), ((true, true, true), (true, true, true)), "{of}");
            }
        }
    }
}

#[test]
fn pressed_again_it_stops_and_what_was_said_is_written_out() {
    let (mut w, _, mouth) = desk();
    mouth.kept().said = "as far as this".into();
    w.click(SPEAK);
    until(&mut w, "listened to", |_| listens(&mouth, 1));
    w.click(SPEAK);
    until(&mut w, "written", |w| draft(w) == "as far as this");
    until(&mut w, "over", |w| !hearing::microphone(&w.hands.app));
    // Nothing said is said so, in a note.
    w.click(SPEAK);
    mouth.hears(Heard::Failed("Nothing was said.".into()));
    until(&mut w, "said so", |w| w.says("Nothing was said"));
    until(&mut w, "over", |w| !hearing::microphone(&w.hands.app));
    // With no microphone at all, too.
    mouth.kept().deaf = true;
    w.click(SPEAK);
    w.settled();
    assert!(w.says("No microphone could be found") && !hearing::microphone(&w.hands.app));
}

#[test]
fn talk_mode_sends_reads_the_answer_and_listens_again_until_it_is_ended() {
    let (mut w, made, mouth) = desk();
    mouth.kept().reads = 1;
    w.click(TALK);
    until(&mut w, "listened to", |_| listens(&mouth, 1));
    assert!(w.says("End talk") && w.says("Talk mode \u{b7} listening"));
    assert!(!notice(&w, "This computer has no voice"));
    assert_eq!(w.why_not(SPEAK).as_deref(), Some("Talk mode is listening"));
    mouth.hears(Heard::Final("What do I side in?".into()));
    until(&mut w, "sent", |_| made.0.borrow().begun.len() == 1);
    assert_eq!(draft(&w), "");
    until(&mut w, "said to go on", |w| w.says("Talk mode \u{b7} End talk ends it"));
    assert_eq!(made.0.borrow().begun[0].session.turns.last().expect("a turn").text(), "What do I side in?");
    lands(&made, "Two **Marsh Choir**.");
    until(&mut w, "read aloud", |_| mouth.kept().read.len() == 1);
    assert_eq!(mouth.kept().read[0].0, "Two Marsh Choir.", "as it is spoken, not as it is set");
    assert!(w.says("Talk mode \u{b7} speaking \u{b7} End talk ends it") && w.mentions("  speaking"));
    assert!(hearing::aloud(&w.hands.app) && listens_no_more(&mouth), "it never hears itself");
    mouth.kept().reads = 0;
    until(&mut w, "listened to again", |_| listens(&mouth, 2));
    assert!(!hearing::aloud(&w.hands.app));
    // Ended as an answer is read, the reading stops as well.
    mouth.kept().reads = 1;
    mouth.hears(Heard::Final("And then?".into()));
    until(&mut w, "sent", |_| made.0.borrow().begun.len() == 2);
    lands(&made, "A long answer.");
    until(&mut w, "read aloud", |_| mouth.kept().read.len() == 2);
    let before = mouth.kept().hushes;
    w.click(TALK);
    assert!(!hearing::aloud(&w.hands.app) && mouth.kept().hushes == before + 1);
    assert!(w.says("Talk") && !hearing::talking(&w.hands.app));
    until(&mut w, "shut", |w| !hearing::microphone(&w.hands.app));
    assert_eq!(mouth.kept().asks.len(), 2, "and it listens no more");
}

/// Nothing heard is nothing said: what stands in the box is the person's own to send.
#[test]
fn a_silence_sends_nothing_that_was_typed() {
    for silence in ["", "  \n"] {
        let (mut w, made, mouth) = desk();
        w.click("ai:box");
        w.typed("Not yet");
        w.click(TALK);
        until(&mut w, "listened to", |_| listens(&mouth, 1));
        mouth.hears(Heard::Final(silence.into()));
        until(&mut w, "over", |_| !listens(&mouth, 1));
        w.settled();
        assert!(made.0.borrow().begun.is_empty(), "{silence:?}");
        assert!(draft(&w).starts_with("Not yet"), "{}", draft(&w));
    }
}

fn listens_no_more(mouth: &Mouth) -> bool {
    mouth.kept().open == 0
}

#[test]
fn an_answer_is_not_read_where_nothing_speaks_or_it_is_not_wanted() {
    let (mut w, made, mouth) = desk();
    mouth.kept().dumb = true;
    show(&mut w, long(1));
    w.click(TALK);
    until(&mut w, "listened to", |_| listens(&mouth, 1));
    assert!(notice(&w, "This computer has no voice to speak with, so replies stay on screen."));
    mouth.hears(Heard::Final("One".into()));
    until(&mut w, "sent", |_| made.0.borrow().begun.len() == 1);
    lands(&made, "An answer.");
    until(&mut w, "listened to again", |_| listens(&mouth, 2));
    w.click(TALK);
    until(&mut w, "shut", |w| !hearing::microphone(&w.hands.app));
    // One who asked for none is not told of it.
    mouth.kept().dumb = false;
    w.hands.app.update_settings(|s| s.ai.speak_replies = "never".into());
    let begun = made.0.borrow().begun.len();
    if begun == 2 {
        lands(&made, "What was said as it ended.");
    }
    w.click(TALK);
    until(&mut w, "listened to", |_| listens(&mouth, 3));
    assert!(!notice(&w, "This computer has no voice"));
    assert!(mouth.kept().read.is_empty(), "{:?}", mouth.kept().read);
}

#[test]
fn what_stops_the_answer_ends_talk_mode() {
    for stopped in [true, false] {
        let (mut w, made, mouth) = desk();
        w.click(TALK);
        until(&mut w, "listened to", |_| listens(&mouth, 1));
        mouth.hears(Heard::Final("One".into()));
        until(&mut w, "sent", |_| made.0.borrow().begun.len() == 1);
        if stopped {
            w.click("ai:stop");
        } else {
            let problem = Some(Problem { message: "The key was refused.".into(), auth: true });
            made.0.borrow_mut().tells.push_back(Told::Over { problem, out_of_steps: false });
        }
        until(&mut w, "ended", |w| !hearing::talking(&w.hands.app));
        let kept = mouth.kept();
        assert_eq!((kept.asks.len(), kept.read.len()), (1, 0));
    }
    // One that never began ends it too, and nothing said ends it with why.
    let (mut w, made, mouth) = desk();
    made.0.borrow_mut().refuses = Some("No model there.".into());
    w.click(TALK);
    mouth.hears(Heard::Final("One".into()));
    until(&mut w, "ended", |w| !hearing::talking(&w.hands.app));
    until(&mut w, "over", |w| !hearing::microphone(&w.hands.app));
    w.click(TALK);
    mouth.hears(Heard::Failed("Nothing was said.".into()));
    until(&mut w, "ended", |w| notice(w, "Talk mode ended: nothing was said."));
    assert!(!hearing::talking(&w.hands.app));
}

#[test]
fn an_answer_from_before_talk_mode_is_not_read() {
    let (mut w, made, mouth) = desk();
    w.click("ai:box");
    w.typed("One");
    w.key("enter");
    lands(&made, "An answer nobody asked to hear.");
    until(&mut w, "landed", |w| !ai(w).running());
    w.click(TALK);
    until(&mut w, "listened to", |_| listens(&mouth, 1));
    assert!(mouth.kept().read.is_empty());
}

#[test]
fn the_model_is_asked_for_and_fetched_once_and_then_it_listens() {
    let (mut w, _, mouth) = desk();
    mouth.kept().lacks = true;
    w.click(SPEAK);
    assert!(w.says("Voice on this computer") && w.says("Download 147 MB") && mouth.kept().asks.is_empty());
    w.is_set(&[("tm", "Standard")]);
    w.click("voice:model:2");
    w.is_set(&[("tm", "Accurate")]);
    assert!(w.says("Download 487 MB") && w.mentions("downloaded once (487 MB)"));
    w.click("ai:voice:later");
    assert!(!w.has(DOWNLOAD) && mouth.kept().fetched.is_empty(), "not without a yes");
    w.click(SPEAK);
    w.click(DOWNLOAD);
    assert!(!w.has(DOWNLOAD) && hearing::fetching(&w.hands.app));
    assert_eq!(w.why_not(SPEAK).as_deref(), Some("The speech model is downloading"));
    mouth.kept().pieces.push_back(Ok(VoiceModel::SmallEn.bytes() / 2 + 1));
    until(&mut w, "half", |w| w.says("Downloading the speech model \u{b7} 50%"));
    mouth.kept().pieces.push_back(Ok(VoiceModel::SmallEn.bytes()));
    until(&mut w, "listened to", |_| listens(&mouth, 1));
    assert!(!hearing::fetching(&w.hands.app));
    let kept = mouth.kept();
    assert_eq!((kept.fetched.as_slice(), kept.asks[0].model), (&[VoiceModel::SmallEn][..], VoiceModel::SmallEn));
}

#[test]
fn a_model_that_could_not_be_fetched_is_said_and_ends_talk_mode() {
    let (mut w, _, mouth) = desk();
    mouth.kept().lacks = true;
    w.click(TALK);
    w.click(DOWNLOAD);
    assert!(hearing::talking(&w.hands.app));
    mouth.kept().pieces.push_back(Err("it came damaged".into()));
    until(&mut w, "said so", |w| w.says("The speech model could not be downloaded: it came damaged"));
    assert!(!hearing::talking(&w.hands.app) && !hearing::fetching(&w.hands.app) && mouth.kept().asks.is_empty());
}

#[test]
fn the_keys_open_the_panel_and_do_the_same() {
    let (mut w, _, mouth) = desk();
    w.hands.app.update_settings(|s| s.ai.panel_open = false);
    w.settled();
    assert!(!w.has(SPEAK));
    does(&mut w, DeskAction::AiVoice);
    until(&mut w, "listened to", |w| w.has(SPEAK) && listens(&mouth, 1));
    does(&mut w, DeskAction::AiVoice);
    until(&mut w, "shut", |w| !hearing::microphone(&w.hands.app));
    does(&mut w, DeskAction::AiTalk);
    until(&mut w, "listened to", |_| listens(&mouth, 2));
    assert!(hearing::talking(&w.hands.app));
    // Off, nothing of it is left, and the keys are nothing.
    neue_pages::ai::hands::enable(&mut w.hands.app, false);
    until(&mut w, "shut", |_| listens_no_more(&mouth));
    assert!(!hearing::talking(&w.hands.app) && !hearing::microphone(&w.hands.app));
    does(&mut w, DeskAction::AiVoice);
    does(&mut w, DeskAction::AiTalk);
    w.settled();
    assert!(!hearing::microphone(&w.hands.app) && !hearing::talking(&w.hands.app));
}

/// Whether nobody is heard and nothing is said, for as long as it is looked at.
fn stays_shut(w: &mut Window, mouth: &Mouth, asks: usize) {
    for _ in 0..40 {
        w.hands.dispatch(Input::Tick);
        w.settled();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let app = &w.hands.app;
    assert!(!hearing::microphone(app) && !hearing::talking(app) && !hearing::aloud(app) && !hearing::fetching(app));
    let kept = mouth.kept();
    assert_eq!((kept.asks.len(), kept.open), (asks, 0));
}

#[test]
fn the_microphone_never_opens_once_ai_is_off() {
    // The model is still on its way as Ai is turned off by its switch.
    let (mut w, _, mouth) = desk();
    mouth.kept().lacks = true;
    w.click(SPEAK);
    w.click(DOWNLOAD);
    neue_pages::ai::hands::enable(&mut w.hands.app, false);
    mouth.kept().pieces.push_back(Ok(VoiceModel::BaseEn.bytes()));
    stays_shut(&mut w, &mouth, 0);
    // Its dialog may still be there to be answered.
    let (mut w, _, mouth) = desk();
    mouth.kept().lacks = true;
    w.click(SPEAK);
    w.hands.app.update_settings(|s| s.ai.enabled = false);
    w.settled();
    w.click(DOWNLOAD);
    stays_shut(&mut w, &mouth, 0);
    // Turned off by whatever else writes the settings, while it listens and while it is answered.
    for answered in [false, true] {
        let (mut w, made, mouth) = desk();
        w.click(TALK);
        until(&mut w, "listened to", |_| listens(&mouth, 1));
        if answered {
            mouth.hears(Heard::Final("One".into()));
            until(&mut w, "sent", |_| made.0.borrow().begun.len() == 1);
        }
        w.hands.app.update_settings(|s| s.ai.enabled = false);
        if answered {
            lands(&made, "An answer.");
        }
        stays_shut(&mut w, &mouth, 1);
        assert!(mouth.kept().read.is_empty());
    }
}

/// The table with the same voice, in both shells' order: its network first, which makes it, and then what hears.
fn table() -> (Table, Mouth) {
    let mut w = Window::bare(Form::Desk, (2560, 1440), 1.0);
    let network = Network { open: |_, _| Ok(None), dial: |_, _| Err(String::new()), talk: |_, _| Err(String::new()) };
    table_over(&mut w.hands.app, network);
    let mouth = Mouth::given(&mut w.hands.app);
    (Table::over(w).begun(), mouth)
}

#[test]
fn a_command_is_heard_by_the_same_microphone_and_ends_talk_mode() {
    let (mut t, mouth) = table();
    let w = &mut t.window;
    // The model was read in as the page opened.
    until(w, "made ready", |_| !mouth.kept().warmed.is_empty());
    connected(&mut w.hands.app);
    hearing_talks(w, &mouth);
    // The keys are the box's, where a plain M is a letter.
    w.hands.dispatch(Input::Key("m", false, false, true));
    until(w, "listened to for the table", |_| mouth.kept().asks.len() == 2);
    assert!(mouth.kept().asks[1].command && !hearing::talking(&w.hands.app));
    mouth.hears(Heard::Level(0.05));
    until(w, "a level", |w| w.says("30 %"));
    mouth.kept().said = "end turn".into();
    w.hands.dispatch(Input::LetGo(Some("m")));
    until(w, "understood", |w| {
        let duels = w.hands.app.held::<neue_pages::pages::duel::duels::Duels>().expect("a table");
        duels.spot.open.as_ref().is_some_and(|open| open.mode == Mode::Heard)
    });
    assert!(!hearing::microphone(&w.hands.app));
}

/// Talk mode begun by its key, and listening.
fn hearing_talks(w: &mut Window, mouth: &Mouth) {
    does(w, DeskAction::AiTalk);
    until(w, "listened to", |_| mouth.kept().asks.len() == 1);
    assert!(hearing::talking(&w.hands.app));
}

#[test]
fn the_table_asks_for_the_model_in_its_own_words_and_does_not_listen_once_it_is_here() {
    let (mut t, mouth) = table();
    let w = &mut t.window;
    // The model there was is read in as the page opened, on a thread of its own: after this it is gone.
    until(w, "made ready", |_| !mouth.kept().warmed.is_empty());
    mouth.kept().lacks = true;
    mouth.kept().warmed.clear();
    w.hands.dispatch(M);
    w.settled();
    assert!(w.says("Speak your moves") && w.mentions("Fast is quickest for short commands."));
    w.click(DOWNLOAD);
    mouth.kept().pieces.push_back(Ok(VoiceModel::BaseEn.bytes()));
    until(w, "ready", |w| w.says("Voice is ready. Hold M, or the microphone, to speak a command"));
    until(w, "read in", |_| mouth.kept().warmed == [VoiceModel::BaseEn]);
    assert!(mouth.kept().asks.is_empty(), "the key was let go of long ago");
}

#[test]
fn quick_settings_say_what_this_computer_has() {
    let (mut w, _, mouth) = desk();
    show(&mut w, long(1));
    neue_pages::ai::hands::open_settings(&mut w.hands.app);
    w.settled();
    let (model, voice) = ("Downloaded the first time you speak.", "This computer has no voice to speak with");
    assert!(!w.mentions(model) && !w.mentions(voice));
    mouth.kept().lacks = true;
    mouth.kept().dumb = true;
    w.settled();
    assert!(w.mentions(model) && w.mentions(voice));
    assert_eq!(w.hands.shell.page(), PageId::Builder);
}

#[test]
fn the_table_hears_with_ai_off() {
    let (mut t, mouth) = table();
    let w = &mut t.window;
    mouth.kept().lacks = true;
    w.hands.app.update_settings(|s| s.ai.enabled = false);
    w.hands.dispatch(M);
    w.settled();
    w.click(DOWNLOAD);
    mouth.kept().pieces.push_back(Ok(VoiceModel::BaseEn.bytes()));
    until(w, "ready", |w| w.says("Voice is ready. Hold M, or the microphone, to speak a command"));
    w.hands.dispatch(Input::LetGo(Some("m")));
    w.hands.dispatch(M);
    until(w, "listened to", |_| listens(&mouth, 1));
    assert!(mouth.kept().asks[0].command);
}

/// The table says a move aloud; the microphone is never opened over it.
#[test]
fn whoever_is_being_read_aloud_stops_before_ai_listens() {
    for talks in [false, true] {
        let (mut w, _, mouth) = desk();
        let app = &mut w.hands.app;
        mouth.kept().reads = 1;
        let waker = app.waker.clone();
        let table = app.with(|sound: &mut Sound, _| sound.speak("Drew a card", 1.0, waker)).expect("reading");
        until(&mut w, "the table read", |_| mouth.kept().read.len() == 1);
        let before = mouth.kept().hushes;
        does(&mut w, if talks { DeskAction::AiTalk } else { DeskAction::AiVoice });
        assert!(mouth.kept().hushes > before, "told to stop as it is pressed");
        until(&mut w, "listened to", |_| mouth.kept().open == 1);
        let before = mouth.kept().hushes;
        if talks {
            does(&mut w, DeskAction::AiTalk);
            assert!(mouth.kept().hushes > before, "and as talk mode ends");
        }
        drop(table);
    }
}

/// Ai is off and M was pressed: what the table reads aloud from then on is left to it.
#[test]
fn with_ai_off_nothing_stops_the_table_s_own_words() {
    let (mut t, mouth) = table();
    let w = &mut t.window;
    w.hands.app.update_settings(|s| s.ai.enabled = false);
    w.hands.dispatch(M);
    until(w, "listened to", |_| listens(&mouth, 1));
    mouth.hears(Heard::Final("nothing at all".into()));
    until(w, "nobody listens", |_| mouth.kept().open == 0);
    w.settled();
    let before = mouth.kept().hushes;
    for _ in 0..5 {
        w.hands.clock += 100;
        w.hands.dispatch(Input::Tick);
    }
    assert_eq!(mouth.kept().hushes, before);
}

/// An answer is read aloud with talk mode over: nobody listens, so only the press itself can stop it.
#[test]
fn an_answer_being_read_stops_as_m_goes_down() {
    let (mut t, mouth) = table();
    let w = &mut t.window;
    let made = connected(&mut w.hands.app);
    hearing_talks(w, &mouth);
    mouth.kept().reads = 1;
    mouth.hears(Heard::Final("And then?".into()));
    until(w, "sent", |_| made.0.borrow().begun.len() == 1);
    lands(&made, "A long answer.");
    until(w, "read aloud", |w| hearing::aloud(&w.hands.app));
    until(w, "nobody listens", |_| mouth.kept().open == 0);
    neue_pages::ai::hands::lets_go(&mut w.hands.app);
    w.hands.clock += 1_000;
    w.hands.dispatch(M);
    assert!(!hearing::aloud(&w.hands.app) && !hearing::talking(&w.hands.app));
}

/// An answer of the duel's own conversation is read aloud as the log writes it, its hidden cards "a card"; in any other
/// conversation it is read as it was written.
#[test]
fn at_the_table_no_more_is_said_aloud_or_in_a_notification_than_the_log_writes() {
    for (mode, told) in [(MODE_DUEL, "I set a card."), (MODE_CHAT, "I set ")] {
        let (mut t, mouth) = table();
        mouth.kept().reads = 1;
        let seen: Vec<String> = t.hand(0).into_iter().map(|uid| t.name(uid)).collect();
        let held =
            t.hand(1).into_iter().map(|uid| t.name(uid)).find(|name| !seen.contains(name)).expect("a card of its own");
        let w = &mut t.window;
        let made = connected(&mut w.hands.app);
        hearing_talks(w, &mouth);
        mouth.hears(Heard::Final("Your move".into()));
        until(w, "sent", |_| made.0.borrow().begun.len() == 1);
        made.0.borrow_mut().begun[0].session.mode = mode.into();
        lands(&made, &format!("I set {held}."));
        until(w, "read aloud", |_| mouth.kept().read.len() == 1);
        let read = mouth.kept().read[0].0.clone();
        assert!(read.starts_with(told) && read.contains(&held) == (mode == MODE_CHAT), "{mode}: {read}");
        // Nor on the phone's notification, which stands outside the app.
        let (_, line) = neue_pages::ai::notice::answered(&mut w.hands.app).expect("told of");
        assert!(line.starts_with(told) && line.contains(&held) == (mode == MODE_CHAT), "{mode}: {line}");
    }
}

/// The same of an answer said to a screen reader, which nobody reads aloud.
#[test]
fn at_the_table_a_screen_reader_is_told_no_more_than_the_log_writes() {
    for (mode, told) in [(MODE_DUEL, "Ai: I set a card."), (MODE_CHAT, "Ai: I set ")] {
        let (mut t, _mouth) = table();
        let seen: Vec<String> = t.hand(0).into_iter().map(|uid| t.name(uid)).collect();
        let held =
            t.hand(1).into_iter().map(|uid| t.name(uid)).find(|name| !seen.contains(name)).expect("a card of its own");
        let w = &mut t.window;
        w.hands.app.listened = true;
        let made = connected(&mut w.hands.app);
        neue_pages::ai::hands::set_open(&mut w.hands.app, true);
        w.settled();
        w.click("ai:box");
        w.typed("Your move");
        w.key("enter");
        until(w, "sent", |_| made.0.borrow().begun.len() == 1);
        made.0.borrow_mut().begun[0].session.mode = mode.into();
        lands(&made, &format!("I set {held}."));
        let answer = |w: &Window| w.hands.app.aloud.said().into_iter().map(|s| s.name).find(|s| s.starts_with("Ai: "));
        until(w, "said", |w| answer(w).is_some());
        let said = answer(w).expect("said");
        assert!(said.starts_with(told) && said.contains(&held) == (mode == MODE_CHAT), "{mode}: {said}");
    }
}

/// A message typed in talk mode, while it listens, and sent; its microphone is open yet.
fn typed_in_talk(w: &mut Window, made: &Made, mouth: &Mouth) {
    w.click(TALK);
    until(w, "listened to", |_| listens(mouth, 1));
    w.click("ai:box");
    w.typed("By hand");
    w.key("enter");
    until(w, "sent", |_| made.0.borrow().begun.len() == 1);
    assert!(listens(mouth, 1));
}

/// What was sent, and that nothing more is for a while.
fn sent(w: &mut Window, made: &Made) -> Vec<String> {
    for _ in 0..40 {
        w.hands.dispatch(Input::Tick);
        w.settled();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let made = made.0.borrow();
    made.begun.iter().map(|b| b.session.turns.last().expect("a turn").text()).collect()
}

/// B346: Ai never hears itself. What was typed in talk mode is answered aloud with the microphone shut, and nothing heard since
/// is sent as the person's.
#[test]
fn an_answer_to_what_was_typed_in_talk_mode_is_never_heard() {
    let (mut w, made, mouth) = desk();
    typed_in_talk(&mut w, &made, &mouth);
    mouth.kept().reads = 1;
    // Heard as the answer lands, and by a microphone that takes its time.
    mouth.kept().slow = 30;
    lands(&made, "The answer.");
    until(&mut w, "read aloud", |_| mouth.kept().read.len() == 1);
    assert_eq!(mouth.kept().heard_itself, 0, "shut before the first word");
    mouth.hears(Heard::Final("The answer.".into()));
    assert_eq!(sent(&mut w, &made), ["By hand"]);
    assert!(hearing::aloud(&w.hands.app) && !hearing::microphone(&w.hands.app));
    mouth.kept().tells.clear();
    mouth.kept().reads = 0;
    until(&mut w, "listened to again after the last", |_| listens(&mouth, 2));
    assert!(hearing::talking(&w.hands.app));
    // Another conversation put on screen as an answer is read: it is read to its end, and only then listened to.
    w.typed("Again by hand");
    w.key("enter");
    until(&mut w, "sent", |_| made.0.borrow().begun.len() == 2);
    mouth.kept().reads = 1;
    lands(&made, "Another.");
    until(&mut w, "read aloud", |_| mouth.kept().read.len() == 2);
    show(&mut w, long(1));
    assert_eq!(sent(&mut w, &made).len(), 2);
    let kept = mouth.kept();
    assert_eq!((kept.open, kept.heard_itself), (0, 0));
}

/// A Stop, or an answer that went wrong, ends it with what was half heard, which is not sent.
#[test]
fn what_is_half_heard_as_talk_mode_is_stopped_is_not_sent() {
    for stopped in [true, false] {
        let (mut w, made, mouth) = desk();
        typed_in_talk(&mut w, &made, &mouth);
        mouth.kept().said = "half a sen".into();
        if stopped {
            w.click("ai:stop");
        } else {
            let problem = Some(Problem { message: "The key was refused.".into(), auth: true });
            made.0.borrow_mut().tells.push_back(Told::Over { problem, out_of_steps: false });
        }
        until(&mut w, "ended", |w| !hearing::talking(&w.hands.app));
        assert_eq!(sent(&mut w, &made), ["By hand"]);
        assert!(!hearing::microphone(&w.hands.app) && mouth.kept().open == 0);
        assert_eq!(draft(&w), "");
    }
}

/// B347: what is typed while it listens stays, and the keys go on where they were.
#[test]
fn what_is_typed_while_it_listens_is_kept() {
    let (mut w, made, mouth) = desk();
    w.click(SPEAK);
    until(&mut w, "listened to", |_| listens(&mouth, 1));
    w.click("ai:box");
    w.typed("by ha");
    mouth.hears(Heard::Final("said aloud".into()));
    until(&mut w, "over", |w| !hearing::microphone(&w.hands.app));
    assert_eq!(draft(&w), "by ha said aloud");
    w.typed("nd");
    assert_eq!(draft(&w), "by hand said aloud");
    assert!(made.0.borrow().begun.is_empty());
}

/// B348: talk mode begun without the model waits for a yes. Not now, or Escape, leaves nothing on.
#[test]
fn talk_mode_is_not_left_on_where_the_model_is_not_wanted() {
    for by_key in [true, false] {
        let (mut w, _, mouth) = desk();
        mouth.kept().lacks = true;
        w.click(TALK);
        if by_key {
            w.key("escape");
        } else {
            w.click("ai:voice:later");
        }
        w.settled();
        assert!(!w.has(DOWNLOAD) && !hearing::talking(&w.hands.app) && w.says("Talk"), "{by_key}");
        // A yes goes on with it.
        w.click(TALK);
        w.click(DOWNLOAD);
        assert!(hearing::talking(&w.hands.app));
        mouth.kept().pieces.push_back(Ok(VoiceModel::BaseEn.bytes()));
        until(&mut w, "listened to", |_| listens(&mouth, 1));
        assert!(w.says("Talk mode \u{b7} listening"));
    }
}

/// B348's last corner: talk mode begun while the model comes for the table listens once it is here.
#[test]
fn talk_mode_begun_as_the_model_comes_for_the_table_listens_once_it_is_here() {
    for talks in [true, false] {
        let (mut t, mouth) = table();
        let w = &mut t.window;
        connected(&mut w.hands.app);
        mouth.kept().lacks = true;
        w.hands.dispatch(M);
        w.hands.dispatch(Input::LetGo(Some("m")));
        w.settled();
        w.click(DOWNLOAD);
        assert!(hearing::fetching(&w.hands.app));
        if talks {
            does(w, DeskAction::AiTalk);
            assert!(hearing::talking(&w.hands.app));
        }
        mouth.kept().pieces.push_back(Ok(VoiceModel::BaseEn.bytes()));
        until(w, "here", |w| !hearing::fetching(&w.hands.app));
        if talks {
            until(w, "listened to", |_| listens(&mouth, 1));
        }
        assert_eq!(mouth.kept().asks.len(), usize::from(talks));
    }
}

#[test]
fn the_model_is_fetched_from_its_row_in_settings_where_people_are_sent_for_it() {
    const FETCH: &str = "settings:seminars:fetch";
    let (mut w, _, mouth) = desk();
    mouth.kept().lacks = true;
    w.go(PageId::Settings);
    let topic = SettingsTopic::Teaching;
    let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
    w.click(&format!("settings:family:{}", topic.family().ordinal()));
    w.click(&format!("settings:topic:{place}"));
    w.settled();
    assert!(w.says("Download 147 MB"));
    w.click(FETCH);
    assert!(!w.has(FETCH) && hearing::fetching(&w.hands.app));
    mouth.kept().pieces.push_back(Ok(VoiceModel::BaseEn.bytes() / 2 + 1));
    until(&mut w, "half", |w| w.says("Downloading the speech model \u{b7} 50%"));
    mouth.kept().pieces.push_back(Ok(VoiceModel::BaseEn.bytes()));
    until(&mut w, "here", |w| !hearing::fetching(&w.hands.app));
    w.settled();
    assert!(!w.has(FETCH) && !w.mentions("Downloading the speech model"));
    assert!(mouth.kept().asks.is_empty(), "nobody listens for it");
}
