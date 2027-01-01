//! Commands spoken (`DuelVoice.kt`, and `spotHeard` of `Spotlight.kt`): M held, or the word beside the command line, and what
//! was said is read as a line, shown before it is made, and read back. What hears and what speaks is the platform's, behind
//! [`Speech`]: [`super::ear`] where the device has a voice, and none in a scene, which has no microphone.

use std::collections::HashMap;

use neue_core::ai::voice::hints;
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::net::duel_wire::Line;
use neue_core::duel::text::Eyes;
use neue_core::duel::text::answer;
use neue_core::duel::text::preview::preview;
use neue_core::duel::text::spotlight::{self, Mode, State};
use neue_core::duel::voice::duel_aloud::{self, Names};
use neue_core::duel::voice::duel_speech::{self, Spoken};
use neue_core::kotlin;

use super::duels::Duels;
use super::net::Role;
use crate::ai::hearing;
use crate::shell::App;
use crate::sound::{ORDINARY, Ordinary};

/// `Hints.prompt`'s and `DuelSpeech.hints`' room, in UTF-16 units.
const HINTS: usize = 700;
/// How often what hears is asked while it listens: Kotlin's figure of the level follows it so (`delay(70)`).
const LISTENS_MS: i64 = 70;
/// How long the box waits, once nothing listens any more and no words came, before it is typed in again.
const STILL_MS: i64 = 250;
/// How much of the microphone's level fills the figure.
const LOUD: f32 = 6.0;

/// The words a command is likely to use, where there is no table to take them from.
const COMMAND_WORDS: [&str; 14] = [
    "summon",
    "set",
    "activate",
    "attack",
    "monster zone",
    "spell zone",
    "battle phase",
    "main phase",
    "end turn",
    "graveyard",
    "banish",
    "hand",
    "yes",
    "no response",
];

/// The platform's ear and its voice.
pub trait Speech {
    /// Whether there is a microphone (`Voice.canListen`).
    fn hears(&self) -> bool;

    /// A microphone may have come or gone since [`Speech::hears`] was asked.
    fn looks_again(&mut self) {}

    /// Whether it can say anything aloud (`Voice.canSpeak`).
    fn speaks(&self) -> bool {
        true
    }

    /// Listens, for the listening numbered `turn`, in place of whatever it was hearing or writing out; `hints` are words
    /// likely to be said, and `model` writes them out where the platform needs one.
    fn listen(&mut self, turn: u64, hints: &str, model: VoiceModel);

    /// Why nobody can listen now, though there is a microphone: a seminar keeps it.
    fn kept(&self) -> Option<&'static str> {
        None
    }

    /// Whether `model` is to be fetched first (`Voice.needsModel`).
    fn needs(&self, _model: VoiceModel) -> bool {
        false
    }

    /// `model` made ready before the first command (`prewarm`).
    fn warms(&mut self, _model: VoiceModel) {}

    /// Let go of: what was said is written out now. It may be told so again.
    fn stop(&mut self);

    /// What is being said is wanted no more.
    fn forget(&mut self);

    /// What there is to tell since it was last asked, each with the listening it is of.
    fn told(&mut self) -> Vec<(u64, Heard)>;

    /// Says `words` aloud at `rate` of its own pace, in place of what it was saying.
    fn say(&mut self, words: &str, rate: f32);

    /// Says nothing more.
    fn hush(&mut self);

    /// Whether it says something still, or anybody listens at the microphone: what comes next would talk over them.
    fn taken(&mut self) -> bool {
        false
    }
}

/// What is told of a listening (`Heard`).
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    /// The system's ordinary recogniser listens, which may send what is said to its maker.
    Ordinary,
    /// How loud the microphone is, 0 to 1.
    Level(f32),
    /// The words so far.
    Partial(String),
    /// It listens no more, and writes out what it heard.
    Writing,
    /// What was said.
    Words(String),
    /// Nothing was, and why.
    Failed(String),
    /// It ended without words: the microphone was taken back, or nothing came.
    Over,
}

/// `VoicePhase`: where the microphone is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// Nothing listens.
    #[default]
    Idle,
    /// Someone is speaking.
    Listening,
    /// What was said is being written out.
    Writing,
    /// Words came.
    Heard,
    /// None did.
    Failed,
}

/// `DuelVoice`: the voice of the duel's command line.
#[derive(Default)]
pub struct Voice {
    speech: Option<Box<dyn Speech>>,
    /// Where the microphone is.
    pub phase: Phase,
    /// A reader is told of it once as the page opens.
    ordinary: Ordinary,
    /// How loud it is, 0 to 1.
    pub level: f32,
    /// The words so far, where they are heard as they are said.
    pub partial: String,
    /// Why nothing was heard, the last time.
    pub failure: Option<String>,
    /// The key, or the word, is held down.
    pub held: bool,
    /// The number of the last listening: what an earlier one tells changes nothing.
    turn: u64,
    /// The box was open as it began to listen.
    boxed: bool,
    /// Since when the box waits with nothing listening.
    still: Option<i64>,
    /// A die or a coin is in the air, whose number the log holds back.
    pub(super) rolls: bool,
    /// How far the other player's moves were said.
    told: Option<Told>,
}

/// The table whose moves are said as they land (B617), and how far they were.
struct Told {
    /// The duel, and the person's part at it.
    of: (String, Option<Role>),
    /// How far back the log has gone since it was last read.
    low: usize,
    /// What was hidden on a guest's table since then.
    called: Names,
    /// What has been said, by entry.
    said: HashMap<i32, Line>,
    /// How far the log went as it was last looked at, and since when it goes no further.
    seen: (usize, i64),
}

impl Voice {
    /// A platform's voice, in place of none.
    pub fn given(&mut self, speech: Box<dyn Speech>) {
        self.speech = Some(speech);
    }

    /// Whether there is one at all.
    pub fn is_here(&self) -> bool {
        self.speech.is_some()
    }

    /// Whether there is one and it can listen.
    pub fn hears(&self) -> bool {
        self.speech.as_ref().is_some_and(|s| s.hears())
    }

    /// `busy`: listening, or writing out what was said.
    pub fn busy(&self) -> bool {
        matches!(self.phase, Phase::Listening | Phase::Writing)
    }

    /// It listens by the system's ordinary recogniser, which may send what is said to its maker ([`ORDINARY`]).
    pub fn goes_out(&self) -> bool {
        self.phase == Phase::Listening && self.ordinary.listens
    }

    /// The level as the figure says it: a hundred is as loud as it shows.
    pub fn percent(&self) -> i32 {
        ((self.level * LOUD).clamp(0.0, 1.0) * 100.0) as i32
    }

    /// The page opened: what was done while it was shut is not said.
    pub(super) fn begins_anew(&mut self) {
        self.told = None;
        self.ordinary.told = false;
    }

    /// `finally`: a listening that ended, whatever came of it.
    fn ended(&mut self) {
        self.level = 0.0;
        self.held = false;
    }
}

impl Duels {
    /// The device's own voice, once the app has handed one over. It may come after the table was made: the shells give a table
    /// its network first, and the table is made by that.
    pub(super) fn finds_the_voice(&mut self, app: &App) {
        if !crate::GUESTS_ALONE
            && !self.voice.is_here()
            && let Some(ear) = super::ear::of(app)
        {
            self.voice.given(ear);
        }
    }

    /// `press()`: the key went down, or a finger on the word: it listens until it is let go of.
    pub fn voice_press(&mut self, app: &mut App) {
        if self.voice.held {
            return;
        }
        // The Lounge's page is a friend's, and hears nobody.
        if app.guest {
            return app.missing("Speaking a command");
        }
        if let Some(speech) = &mut self.voice.speech {
            speech.looks_again();
        }
        if !self.voice.hears() {
            return self.voice_failed("No microphone could be found");
        }
        let model = hearing::model(app);
        if let Some(why) = self.voice.speech.as_ref().and_then(|s| s.kept()) {
            return self.voice_failed(why);
        }
        if self.voice.speech.as_ref().is_some_and(|s| s.needs(model)) {
            // Fetched once, after asking, in the table's words.
            return hearing::ask_model(app, true);
        }
        // Talk mode would listen again over this, and what Ai reads aloud would be heard.
        hearing::mic_taken(app);
        let hints = self.voice_hints(app);
        self.open_spotlight("", Mode::Listening);
        let boxed = self.spot.open.is_some();
        let voice = &mut self.voice;
        // A press while the last words are still being written out drops them.
        voice.turn += 1;
        (voice.phase, voice.held, voice.level, voice.boxed) = (Phase::Listening, true, 0.0, boxed);
        (voice.partial, voice.failure, voice.still, voice.ordinary.listens) = (String::new(), None, None, false);
        if let Some(speech) = &mut voice.speech {
            // What the duel was saying would be heard.
            speech.hush();
            speech.listen(voice.turn, &hints, model);
        }
    }

    /// `prewarm()`: the page opened, with a voice set up: the model is read in before the first command.
    pub(super) fn warm_the_voice(&mut self, app: &App) {
        let model = hearing::model(app);
        if let Some(speech) = self.voice.speech.as_mut().filter(|s| !s.needs(model)) {
            speech.warms(model);
        }
    }

    /// `release()`: let go, and what was said is written out now.
    pub fn voice_release(&mut self) {
        let voice = &mut self.voice;
        if !std::mem::take(&mut voice.held) || voice.phase != Phase::Listening {
            return;
        }
        if let Some(speech) = &mut voice.speech {
            speech.stop();
        }
    }

    /// `toggle()`: from the palette or a menu, where there is no letting go: a press, and the next one sends.
    pub fn voice_toggle(&mut self, app: &mut App) {
        if self.voice.held || self.voice.phase == Phase::Listening {
            self.voice_release();
        } else {
            self.voice_press(app);
        }
    }

    /// `cancel()`: the box shut while it listened or wrote out: the words are dropped, and never made once they come.
    pub fn voice_cancel(&mut self) {
        let voice = &mut self.voice;
        if !voice.busy() {
            return;
        }
        voice.turn += 1;
        voice.ended();
        (voice.partial, voice.phase) = (String::new(), Phase::Idle);
        if let Some(speech) = &mut voice.speech {
            speech.forget();
        }
    }

    /// Nothing listens for a box that is shut.
    pub(super) fn mind_the_voice(&mut self) {
        if self.voice.boxed && self.spot.open.is_none() {
            self.voice_cancel();
            self.voice.boxed = false;
        }
    }

    fn voice_failed(&mut self, why: &str) {
        self.voice.failure = Some(why.to_string());
        self.voice.phase = Phase::Failed;
        self.problem = Some(why.strip_suffix('.').unwrap_or(why).to_string());
    }

    /// `DuelSpeech.hints`: what is likely to be said at this table, through the bottom seat's eyes.
    pub fn voice_hints(&self, app: &App) -> String {
        let of_the_table = self.shown().and_then(|g| {
            let pool = self.pool(app);
            duel_speech::hints(&g.state, Eyes { seat: self.bottom, catalog: &pool, secret: g.header.seed }, HINTS).ok()
        });
        of_the_table.unwrap_or_else(|| {
            let words: Vec<String> = COMMAND_WORDS.iter().map(ToString::to_string).collect();
            hints::prompt(&words, HINTS)
        })
    }

    /// `say(text)`: said aloud, where that is asked for. Its words are through the seat's own eyes.
    pub(super) fn read_out(&mut self, app: &App, words: &str) {
        let settings = app.settings();
        // Whoever's own reader says it is not told in two voices.
        if !settings.duel.speak || app.listened || kotlin::is_blank(words) {
            return;
        }
        self.finds_the_voice(app);
        if let Some(speech) = self.voice.speech.as_mut().filter(|s| s.speaks()) {
            speech.say(words, settings.ai.speech_rate);
        }
    }

    /// The other player's moves as this seat may see them, for whom that is asked for: how far the log goes, and whose table it is.
    fn followed(&self, app: &App) -> Option<((String, Option<Role>), usize)> {
        let on = app.settings().duel.speak
            && !app.listened
            && self.voice.is_here()
            && self.replay.is_none()
            && !self.spectating()
            && !self.watching();
        if !on {
            return None;
        }
        let game = self.game.as_ref();
        let id = game.map(|g| g.header.id.clone()).unwrap_or_default();
        // A guest's log comes with the first table it is sent: before that there is nothing to begin from.
        let to = if self.net.guest() { usize::try_from(self.net.lines.last()?.i + 1).ok()? } else { game?.cursor };
        Some(((id, self.net.role), to))
    }

    /// `readTheirMoves()`: said as they land ([`duel_aloud`]). Begun at the table as it stands, each is said once; a run waits
    /// until the table is still, and nothing is said while the person speaks, anyone listens, or something else is being read.
    pub(super) fn read_their_moves(&mut self, app: &App) {
        if crate::GUESTS_ALONE {
            return;
        }
        self.finds_the_voice(app);
        let Some((of, to)) = self.followed(app) else {
            self.voice.told = None;
            return;
        };
        let now = self.now();
        let Some(told) = self.voice.told.as_mut().filter(|told| told.of == of) else {
            let mut said = HashMap::new();
            // Begun at the table as it stands: what is taken back and made again is not new.
            let old = self.moves_across(app, to.saturating_sub(duel_aloud::BACK));
            duel_aloud::fresh(old, &mut said);
            self.voice.told = Some(Told { of, low: to, called: self.names(app), said, seen: (to, now) });
            return;
        };
        told.low = told.low.min(to);
        let moved = told.seen.0 != to;
        if moved {
            told.seen = (to, now);
            let names = self.names(app);
            self.voice.told.iter_mut().for_each(|told| told.called.plus(names.clone()));
        }
        let Some(told) = self.voice.told.as_ref() else { return };
        if told.low == to || now < told.seen.1 + duel_aloud::SETTLE_MS {
            return;
        }
        if self.voice.rolls
            || self.voice.held
            || self.voice.busy()
            || hearing::reads(app)
            || self.voice.speech.as_mut().is_some_and(|s| s.taken())
        {
            return;
        }
        let from = self.voice.told.as_mut().map_or(to, |told| std::mem::replace(&mut told.low, to));
        let theirs = self.moves_across(app, from);
        let names = self.names(app);
        let Some(told) = self.voice.told.as_mut() else { return };
        let called = std::mem::replace(&mut told.called, names);
        let fresh: Vec<String> =
            duel_aloud::fresh(theirs, &mut told.said).iter().map(|line| called.open(&line.text)).collect();
        self.read_out(app, &duel_aloud::words(&fresh));
    }

    /// What the cards of a guest's table are called; nothing at any other.
    fn names(&self, app: &App) -> Names {
        let table = self.net.remote.as_ref().filter(|_| self.net.guest());
        table.map(|g| duel_aloud::names(&g.state, self.my_seat(), &self.pool(app))).unwrap_or_default()
    }

    /// What the other player did from entry `from` on, as it may be said here.
    fn moves_across(&self, app: &App, from: usize) -> Vec<Line> {
        let seat = if self.net.role.is_some() { self.my_seat() } else { 1 - app.settings().duel.ai_seat };
        if self.net.guest() {
            return duel_aloud::sent(&self.net.lines, i32::try_from(from).unwrap_or(i32::MAX), seat);
        }
        let pool = self.pool(app);
        let game = self.game.as_ref().filter(|g| !g.state.solo);
        game.and_then(|g| duel_aloud::moves(g, from, seat, &pool, self.net.role.is_some()).ok()).unwrap_or_default()
    }

    /// When the other player's moves are looked at next.
    pub(super) fn aloud_due(&self, app: &App) -> Option<i64> {
        let (of, to) = self.followed(app)?;
        let now = self.now();
        let Some(told) = self.voice.told.as_ref().filter(|told| told.of == of) else { return Some(now) };
        if told.seen.0 != to {
            return Some(now);
        }
        (told.low != to).then(|| (told.seen.1 + duel_aloud::SETTLE_MS).max(now + LISTENS_MS))
    }

    /// What was told of the listening since it was last asked. Whether anything drawn changed.
    pub(super) fn hear_the_voice(&mut self, app: &App) -> bool {
        if crate::GUESTS_ALONE {
            return false;
        }
        let told = self.voice.speech.as_mut().map(|s| s.told()).unwrap_or_default();
        let mut changed = false;
        for (turn, heard) in told {
            if turn != self.voice.turn || !self.voice.busy() {
                continue;
            }
            changed = true;
            let voice = &mut self.voice;
            match heard {
                Heard::Level(level) => {
                    voice.level = level;
                    // It is told to stop at every slice, so that none is lost.
                    if !voice.held
                        && let Some(speech) = &mut voice.speech
                    {
                        speech.stop();
                    }
                }
                Heard::Ordinary => {
                    if voice.ordinary.begins() {
                        app.says(ORDINARY);
                    }
                }
                Heard::Partial(words) => voice.partial = words,
                Heard::Writing => voice.phase = Phase::Writing,
                Heard::Words(words) => {
                    voice.ended();
                    voice.phase = Phase::Heard;
                    self.spot_heard(app, &words);
                }
                Heard::Failed(why) => {
                    voice.ended();
                    // Nothing said is usually a key let go of too soon.
                    let soon = "Nothing heard. Hold to speak, and let go when you are done.";
                    self.voice_failed(if why.starts_with("Nothing was said") { soon } else { &why });
                }
                Heard::Over => {
                    voice.ended();
                    voice.phase = Phase::Idle;
                }
            }
        }
        changed | self.type_again()
    }

    /// Listening ended without words: the box is typed in again after a moment, with why.
    fn type_again(&mut self) -> bool {
        let voice = &self.voice;
        let quiet = voice.is_here() && matches!(voice.phase, Phase::Idle | Phase::Failed) && !voice.held;
        let waits = quiet && self.spot.open.as_ref().is_some_and(|st| st.mode == Mode::Listening);
        let now = self.now();
        let since = *self.voice.still.get_or_insert(now);
        if !waits {
            self.voice.still = None;
        } else if now >= since + STILL_MS {
            self.voice.still = None;
            if let Some(st) = &mut self.spot.open {
                (st.mode, st.problem) = (Mode::Typing, self.voice.failure.clone());
            }
            return true;
        }
        false
    }

    /// When the voice is looked at next.
    pub(super) fn voice_due(&self) -> Option<i64> {
        let listens = self.voice.busy().then(|| self.now() + LISTENS_MS);
        listens.or_else(|| self.voice.still.map(|since| since + STILL_MS))
    }

    /// `spotHeard(heard)`: the words made the line's, and sorted. A move is shown with the words over it and waits for Enter
    /// or "yes", unless it is to be made at once; a question is answered in the box, never in the log; undo and "no" need
    /// nothing more.
    pub fn spot_heard(&mut self, app: &App, heard: &str) {
        // A replay is a record, not a table to play on: words written out once one is open change nothing.
        if self.replay.is_some() {
            return;
        }
        let Some(g) = self.shown() else { return };
        let (s, secret, cursor) = (g.state.clone(), g.header.seed, i32::try_from(g.cursor).unwrap_or(i32::MAX));
        let pool = self.pool(app);
        let eyes = Eyes { seat: self.bottom, catalog: &pool, secret };
        let line = duel_speech::normalize(heard);
        let sits = self.ai_at_table(app);
        let meant = duel_speech::classify(&line, &s, eyes, sits).unwrap_or(Spoken::Unknown(String::new()));
        let shown = |line: &str| State { heard: Some(heard.to_string()), ..State::new(line) };
        let answers = |line: &str, said: String| State { mode: Mode::Answer, answer: Some(said), ..shown(line) };
        match meant {
            Spoken::Command(line) if !app.settings().duel.voice_confirm => {
                self.spot_make(app, &line, false, Some(heard.to_string()));
            }
            Spoken::Command(line) => {
                let said = match preview(&line, &s, eyes) {
                    Ok(p) if p.ok => spotlight::sentence(&p.actions, &p.words, &s, eyes),
                    Ok(p) => p.problem.unwrap_or_default(),
                    Err(thrown) => thrown.what.to_string(),
                };
                self.spot.open = Some(State { mode: Mode::Heard, shown_at: Some(cursor), ..shown(&line) });
                self.read_out(app, &said);
            }
            Spoken::Confirm => {
                let waits = |st: &&mut State| !kotlin::is_blank(&st.text) && st.mode != Mode::Answer;
                if let Some(st) = self.spot.open.as_mut().filter(waits) {
                    if st.mode == Mode::Listening {
                        st.mode = Mode::Heard;
                    }
                    self.spot_enter(app, false);
                } else {
                    self.spot.open = Some(answers("", "Nothing to confirm. Say the move first.".into()));
                }
            }
            Spoken::Cancel => self.close_spotlight(),
            Spoken::Undo => {
                self.undo(app);
                self.close_spotlight();
            }
            Spoken::Cue(cue) if sits => {
                self.give(app, cue);
                self.close_spotlight();
            }
            Spoken::ToAi(words) if sits => {
                self.say_to_ai(app, &words);
                self.close_spotlight();
            }
            // "No response" with a chain open passes priority across one screen; any other cue is Ai's.
            Spoken::Cue(_) if !s.solo && !s.chain.is_empty() => {
                let seat = self.bottom;
                let pass = DuelAction::Answer(action::Answer { seat, respond: false });
                self.act(app, &[pass], Some(seat));
                self.close_spotlight();
            }
            Spoken::Cue(_) => self.spot.open = Some(answers("", "No Ai sits at this table.".into())),
            Spoken::Query(q) => {
                let said = answer::answer(&q, &s, self.bottom, &pool, secret).unwrap_or_else(|t| t.what.to_string());
                if q.uid.is_some() {
                    self.inspected = q.uid;
                }
                self.spot.open = Some(answers(&line, said.clone()));
                self.read_out(app, &said);
            }
            Spoken::ToAi(_) | Spoken::Unknown(_) => {
                self.spot.open = Some(answers("", "Didn't catch that.".into()));
            }
        }
    }
}
