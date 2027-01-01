//! Claude at your desk as the window shows it (`:neue`'s `OperatorBadge.kt`, and what `OperatorSettings.kt` reads): what the
//! operator last said of itself, the bar's Claude, and the check-ins that were missed. The operator is the window's to hand
//! over ([`stands`]); a scene, a test and a phone have none, and nothing here opens anything.
//!
//! Its switch is the person's alone. It is written in two places and no other, which a law test holds: Settings' own rows,
//! and the bar's Disconnect, which only turns it off.

use std::sync::Arc;

use neue_core::duel::lounge::lounge_probe::Probe;
use neue_core::kotlin;
use neue_core::operator::held_questions::Told;
use neue_core::operator::operator_inbox::InboxMessage;
use neue_core::operator::operator_log::OperatorCall;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;

use crate::ai::face;
use crate::library::civil;
use crate::shell::{App, Held, Menu, Note, Row};

/// The bar's Claude.
pub(crate) const CLAUDE: &str = "shell:claude";
/// `CONNECTED_MS`: how long after a call the bar says so.
pub const CONNECTED_MS: i64 = 2 * 60_000;
/// How long a missed check-in is said: until it is dismissed.
const UNTIL_DISMISSED: i64 = 365 * 86_400_000;

/// What the operator says of itself (`OperatorCenter`'s state).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    /// `running`.
    pub running: bool,
    /// `problem`.
    pub problem: Option<String>,
    /// What the tunnel said last.
    pub tunnel: Option<String>,
    /// `checking`: Settings' Test is knocking.
    pub checking: bool,
    /// `check`: what it found last.
    pub check: Option<Probe>,
    /// The newest calls, newest first.
    pub calls: Vec<OperatorCall>,
    /// When a call last came in; 0 for never.
    pub last_at: i64,
    /// Knocks refused since the app opened.
    pub refused: i32,
    /// `keepProblem`: why Keep Neue running is not as its switch says.
    pub keep_problem: Option<String>,
    /// Missed check-ins the person has not dismissed: each one's key and words.
    pub missed: Vec<(String, String)>,
    /// How many times they were looked for and found: each says them again.
    pub looked: u32,
}

/// A word of Ai's to Claude as far as the window knows it, every field the app's own but its kind and its words.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    /// It. What the conversation had read from outside the app and what was kept of it are the operator's to add.
    pub message: InboxMessage,
    /// Claude's turns in its thread.
    pub claude_turns: i32,
}

/// What a word of Ai's to Claude came to, said to Ai (`OperatorCenter.Said`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Said {
    /// To the model.
    pub text: String,
    /// In the chat.
    pub summary: String,
    /// Whether it went.
    pub sent: bool,
}

/// What a run of Ai's in a conversation ended with, for a turn of Claude's there (`replyToClaude`).
#[derive(Debug, Clone, PartialEq)]
pub enum Ended {
    /// It answered Claude's turn, with this.
    Answered(Box<Word>),
    /// The last words there are not Claude's.
    Spoken,
    /// The conversation cannot be read.
    Unread,
}

/// The operator, for the window. Asked on the window's own thread, so none of it waits but [`AtDesk::ai_says`].
pub trait AtDesk: Send + Sync {
    /// What it says of itself now.
    fn view(&self) -> View;
    /// `address`, for the port the settings hold.
    fn address(&self, port: i32) -> String;
    /// `command`: the line Claude Code adds it with, `token` in it.
    fn command(&self, port: i32, token: &str) -> String;
    /// `loadToken()`; none when the keys could not be read.
    fn token(&self) -> Option<String>;
    /// `regenerate()`.
    ///
    /// # Errors
    ///
    /// In words to say.
    fn regenerate(&self) -> Result<(), String>;
    /// A missed check-in dismissed.
    fn dismiss(&self, key: &str);
    /// `canKeepRunning`: whether the app can be kept running here.
    fn keeps_running(&self) -> bool;
    /// Whether there is a tunnel for its door here.
    fn tunnels(&self) -> bool;
    /// `test()`: knocks on the person's own address, from outside; what it finds is [`View::check`].
    fn test(&self);
    /// `fromAi(draft, ask)`: Ai's word to Claude, judged and kept or refused with why. It reads and writes files: never on the
    /// window's thread.
    fn ai_says(&self, _word: Word) -> Said {
        let text = "Claude at your desk is off, so nobody would read it: nothing was sent.".to_string();
        Said { text, summary: "Claude is not listening".to_string(), sent: false }
    }
    /// A run of Ai's in `conversation` has ended.
    fn ran(&self, _conversation: &str, _how: Ended) {}
    /// The person spoke in `conversation`, where Claude had a thread.
    fn person_spoke(&self, _conversation: &str) {}
    /// What became of the questions held for the person, or of a deck's goals: lines of the inbox's `kind`, in turn.
    fn tells(&self, _kind: &'static str, _told: Vec<Told>) {}
}

/// What the window holds of it.
#[derive(Default)]
pub struct Operator {
    desk: Option<Arc<dyn AtDesk>>,
    view: View,
    /// When the bar lets go of Claude, on the window's clock; none until a call just seen is given its time.
    until: Option<i64>,
    here: bool,
}

impl Held for Operator {
    fn make(_: &App) -> Self {
        Self::default()
    }
}

/// `desk` is this app's operator from now on.
pub fn stands(app: &mut App, desk: Arc<dyn AtDesk>) {
    app.with(|held: &mut Operator, _| held.desk = Some(desk));
    follow(app);
}

/// The operator, where this window has one.
pub(crate) fn desk(app: &App) -> Option<Arc<dyn AtDesk>> {
    app.held::<Operator>()?.desk.clone()
}

/// Whether this window has one.
pub(crate) fn is_here(app: &App) -> bool {
    app.held::<Operator>().is_some_and(|held| held.desk.is_some())
}

/// What it said last.
pub(crate) fn view(app: &App) -> Option<&View> {
    app.held::<Operator>().filter(|held| held.desk.is_some()).map(|held| &held.view)
}

/// What it says of itself, read again. Whether it is another.
pub fn follow(app: &mut App) -> bool {
    let Some(desk) = desk(app) else { return false };
    let view = desk.view();
    let (changed, missed) = app.with(|held: &mut Operator, _| {
        if held.view == view {
            return (false, None);
        }
        // What the log held as it opened is no call that came in.
        if view.last_at > held.view.last_at {
            (held.here, held.until) = (true, None);
        }
        let again = view.looked != held.view.looked;
        let missed = view.missed.first().filter(|_| again).cloned();
        held.view = view;
        (true, missed)
    });
    if let Some((key, words)) = missed {
        let note = Note::new(words).with("Dismiss", move |_| desk.dismiss(&key));
        app.notes.say(note.lasting(UNTIL_DISMISSED));
    }
    changed
}

/// Whether the bar says Claude is here: its switch is on, and a call came in the last two minutes.
fn here(app: &App) -> bool {
    app.settings().operator.on && app.held::<Operator>().is_some_and(|held| held.here)
}

/// When the bar next lets go of it; at once for a call just seen, which is not given its time yet.
pub(crate) fn next(app: &App) -> Option<i64> {
    if crate::GUESTS_ALONE {
        return None;
    }
    app.held::<Operator>().filter(|held| held.here).map(|held| held.until.unwrap_or(i64::MIN))
}

/// Time passed. Whether the bar let go of it.
pub(crate) fn tick(app: &mut App, time: i64) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    if next(app).is_none() {
        return false;
    }
    app.with(|held: &mut Operator, _| {
        let until = *held.until.get_or_insert(time + CONNECTED_MS);
        if time < until {
            return false;
        }
        (held.here, held.until) = (false, None);
        true
    })
}

/// `OperatorBadge`: said on every page while Claude is here.
pub(crate) fn badge(kit: &Kit, app: &App) -> Option<Node> {
    here(app).then(|| {
        let press = Press::labelled(CLAUDE, "Claude is at your desk").caption("What Claude did");
        let pad = kit.px(6.0);
        Node::row(pad, Bias::CENTER, vec![face::mark(kit, app, 16.0, "Claude"), kit.label("Claude", false)])
            .with(Modifier::Height(kit.px(28.0)))
            .with(Modifier::Padding(pad, 0, pad, 0))
            .pressing(press)
    })
}

/// Its menu: the last calls, all of them, and Disconnect.
pub(crate) fn menu(app: &App, at: (f32, f32)) -> Menu {
    let settings = |app: &mut App| app.go_to_setting(SettingsTopic::Operator, "What Claude did");
    let mut rows = vec![Row::head("Claude at your desk")];
    let calls = view(app).map(|view| view.calls.as_slice()).unwrap_or_default();
    for (n, call) in calls.iter().take(6).enumerate() {
        rows.push(Row::new(format!("call:{n}"), short(&call_line(call, app.zone), 72), settings));
    }
    rows.push(Row::new("all", "Everything Claude did", settings).apart(true));
    rows.push(Row::new("off", "Disconnect", disconnect).hint("Turns it off"));
    Menu::new("claude", at, rows)
}

/// `disconnect()`: the switch turned off.
fn disconnect(app: &mut App) {
    app.update_settings(|s| s.operator.on = false);
}

/// The first `most` characters of `words`, as Kotlin counts them.
pub(crate) fn short(words: &str, most: usize) -> String {
    let units: Vec<u16> = words.encode_utf16().take(most).collect();
    String::from_utf16_lossy(&units)
}

/// `callLine(call)`: when, which door, the tool, and how it went.
pub(crate) fn call_line(call: &OperatorCall, zone: fn(i64) -> i64) -> String {
    let seconds = (call.at + zone(call.at)).div_euclid(1_000);
    let (_, month, day) = civil(seconds.div_euclid(86_400));
    let rest = seconds.rem_euclid(86_400);
    let input = if kotlin::is_blank(&call.input) { String::new() } else { format!(" ({})", short(&call.input, 60)) };
    let went = if call.ok { format!("ok {} ms", call.ms) } else { format!("failed: {}", short(&call.why, 60)) };
    format!(
        "{month:02}-{day:02} {:02}:{:02}:{:02}  {}  {}{input}  {went}",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60,
        call.door,
        call.tool
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;

    use crate::builder::BuilderState;
    use crate::faces::Faces;

    #[derive(Default)]
    struct Fake(Mutex<View>, Mutex<Vec<String>>);

    impl AtDesk for Fake {
        fn view(&self) -> View {
            self.0.lock().expect("it").clone()
        }
        fn address(&self, port: i32) -> String {
            format!("at {port}")
        }
        fn command(&self, port: i32, token: &str) -> String {
            format!("add {port} {token}")
        }
        fn token(&self) -> Option<String> {
            None
        }
        fn regenerate(&self) -> Result<(), String> {
            Ok(())
        }
        fn dismiss(&self, key: &str) {
            self.1.lock().expect("it").push(key.to_string());
        }
        fn keeps_running(&self) -> bool {
            false
        }
        fn tunnels(&self) -> bool {
            false
        }
        fn test(&self) {}
    }

    fn app(on: bool) -> (App, Arc<Fake>) {
        let builder = BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default(), "2026-12-15");
        let mut app = App::new(builder, Faces::new());
        app.update_settings(|s| s.operator.on = on);
        let fake = Arc::new(Fake::default());
        stands(&mut app, Arc::clone(&fake) as Arc<dyn AtDesk>);
        (app, fake)
    }

    fn called(fake: &Fake, at: i64) {
        let mut view = fake.0.lock().expect("it");
        view.last_at = at;
        view.calls.insert(0, OperatorCall::new(at, "here", "127.0.0.1", "desk_status"));
    }

    #[test]
    fn the_bar_says_claude_for_two_minutes_after_a_call_and_asks_for_one_tick() {
        let (mut app, fake) = app(true);
        assert!(!here(&app) && next(&app).is_none() && !follow(&mut app), "nothing to say, and nothing to wake for");
        called(&fake, 5);
        assert!(follow(&mut app) && here(&app));
        assert_eq!(next(&app), Some(i64::MIN), "given its time on the next tick");
        assert!(!tick(&mut app, 1_000));
        assert_eq!(next(&app), Some(1_000 + CONNECTED_MS));
        // Another starts the two minutes again.
        called(&fake, 6);
        assert!(follow(&mut app) && !tick(&mut app, 60_000));
        assert!(!tick(&mut app, 60_000 + CONNECTED_MS - 1) && here(&app));
        assert!(tick(&mut app, 60_000 + CONNECTED_MS) && !here(&app) && next(&app).is_none());
    }

    #[test]
    fn disconnect_turns_the_switch_off_and_the_word_goes_at_once() {
        let (mut app, fake) = app(true);
        called(&fake, 5);
        follow(&mut app);
        let menu = menu(&app, (0.0, 0.0));
        assert_eq!(menu.rows.len(), 4, "its name, the one call, all of them, and Disconnect");
        disconnect(&mut app);
        assert!(!here(&app) && !app.settings().operator.on);
    }

    #[test]
    fn a_missed_check_in_stands_until_it_is_dismissed_and_is_said_again_when_it_is_looked_for_again() {
        let (mut app, fake) = app(true);
        let miss = |looked| {
            let mut view = fake.0.lock().expect("it");
            (view.missed, view.looked) = (vec![("k@1".into(), "It did not check in.".into())], looked);
        };
        miss(1);
        follow(&mut app);
        assert_eq!(app.notes.said().map(Note::words), Some("It did not check in."));
        // Another note took its place, and a call says nothing of it.
        app.notes.say(Note::new("Another"));
        called(&fake, 9);
        follow(&mut app);
        assert_eq!(app.notes.said().map(Note::words), Some("Another"));
        miss(2);
        follow(&mut app);
        assert_eq!(app.notes.said().map(Note::words), Some("It did not check in."));
    }

    #[test]
    fn a_call_is_one_line() {
        let mut call = OperatorCall::new(1_798_067_045_000, "tunnel", "203.0.113.9", "desk_read");
        (call.input, call.ms) = ("path: logs/neue.log".to_string(), 12);
        let utc = |_| 0;
        assert_eq!(call_line(&call, utc), "12-23 23:04:05  tunnel  desk_read (path: logs/neue.log)  ok 12 ms");
        (call.ok, call.why, call.input) = (false, "x".repeat(80), String::new());
        let hour: fn(i64) -> i64 = |_| 3_600_000;
        assert_eq!(call_line(&call, hour), format!("12-24 00:04:05  tunnel  desk_read  failed: {}", "x".repeat(60)));
    }
}
