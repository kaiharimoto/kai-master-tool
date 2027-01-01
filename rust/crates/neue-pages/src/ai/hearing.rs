//! Speaking to Ai (`AiVoice.kt`): the microphone's words written into the box, talk mode, an answer read aloud, and the speech
//! model fetched for it. The words go into the box after what is there, to be read over before they are sent; in talk mode they
//! are sent, the answer is read aloud, and it listens again.
//!
//! The table's push-to-talk asks for the same model and takes the same microphone ([`ask_model`], [`mic_taken`]).

use neue_core::ai::chat::MODE_DUEL;
use neue_core::ai::voice::hints;
use neue_core::ai::voice::spoken;
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::kotlin;
use neue_sound::mic::Owner;
use neue_sound::{Ask, Heard};

use super::hands::{set_open, set_up};
use super::notice;
use super::state::{AiState, Ends};
use super::voice::Voice;
use crate::chessy::stage;
use crate::pages::duel::duels::Duels;
use crate::shell::{App, Field, Held};
use crate::sound::{Deaf, Downloading, Listening, ORDINARY, Ordinary, Reading, Sound};

/// `Hints.prompt`'s room, and `Spoken.of`'s, in UTF-16 units.
const HINTS: usize = 700;
const SPOKEN: usize = 900;
/// How much of the microphone's level fills the figure.
const LOUD: f32 = 6.0;
/// `AiPrefs.SPEAK_NEVER`.
const NEVER: &str = "never";

/// Where the microphone is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Mouth {
    /// Shut, for Ai.
    #[default]
    Shut,
    /// `hearing`.
    Open,
    /// `transcribing`: shut again, and what was said is being written out.
    Writing,
}

/// Somebody speaking to Ai.
struct Speaking {
    listening: Listening,
    /// The words are sent once they are written out.
    sends: bool,
    /// Its words in the box.
    words: HeardWords,
}

/// The words heard, as they stand in the box: after what stood there as the microphone opened, and after what is typed there since
/// (`HeardWords`). Each time more is heard they are put in place of what was heard before.
struct HeardWords {
    /// The box as it was last left here: what is typed since makes it another.
    left: String,
    /// What was put in it, and where it begins.
    put: String,
    at: usize,
}

impl HeardWords {
    fn over(text: &str) -> Self {
        Self { left: text.to_string(), put: String::new(), at: 0 }
    }

    /// `words` put in the box, which says `text` with its caret at `caret`: what it says then and where its caret is. The caret of
    /// one nobody touched goes after the words; else it stays where the person left it.
    fn heard(&mut self, text: &str, caret: usize, words: &str) -> (String, usize) {
        let words = kotlin::trim(words);
        let touched = text != self.left;
        // By where it was edited and never by looking for them: a short word heard may stand in what was typed too.
        let stands = if self.put.is_empty() {
            None
        } else if text.starts_with(&self.left[..self.at + self.put.len()]) {
            Some(self.at)
        } else {
            text.ends_with(&self.left[self.at..]).then(|| text.len() - (self.left.len() - self.at))
        };
        let (from, to, gap) = match stands {
            Some(at) => (at, at + self.put.len(), ""),
            None if words.is_empty() => (text.len(), text.len(), ""),
            None => {
                // The space somebody has just typed is theirs: the next word they type goes after it.
                let from = if touched { text.len() } else { kotlin::trim_end(text).len() };
                let parted = text[..from].chars().next_back().is_none_or(kotlin::is_whitespace_char);
                (from, text.len(), if parted { "" } else { " " })
            }
        };
        let now = format!("{}{gap}{words}{}", &text[..from], &text[to..]);
        let caret = if (!touched && caret >= text.len()) || text.is_empty() {
            now.len()
        } else if caret <= from {
            caret
        } else if stands.is_some() && caret >= to {
            caret - to + from + words.len()
        } else {
            from
        };
        (self.at, self.put, self.left) = (from + gap.len(), words.to_string(), now.clone());
        (now, caret)
    }
}

/// The speech model on its way.
struct Coming {
    downloading: Downloading,
    model: VoiceModel,
    /// How much of it is here, 0 to 1.
    here: f32,
    /// For the table's push-to-talk: nothing listens once it is here, the key was let go of long ago.
    for_duel: bool,
}

/// What is heard of the person and said to them.
#[derive(Default)]
pub(crate) struct Hearing {
    speaking: Option<Speaking>,
    mouth: Mouth,
    /// A reader is told of it once a conversation.
    ordinary: Ordinary,
    level: f32,
    talk: bool,
    reading: Option<Reading>,
    /// An answer read aloud in a picture alone ([`stand`]).
    pictured: bool,
    coming: Option<Coming>,
    /// The runs that were over when it was last looked.
    ends: Ends,
}

impl Held for Hearing {
    fn make(_: &App) -> Self {
        Hearing::default()
    }
}

/// Whether an answer of Ai's is being read aloud (`aloud`).
pub(crate) fn reads(app: &App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    app.held::<Hearing>().is_some_and(|h| h.reading.is_some())
}

impl Hearing {
    /// The microphone is open.
    pub fn hears(&self) -> bool {
        self.mouth == Mouth::Open
    }

    /// It is open to the system's ordinary recogniser, which may send what is said to its maker ([`ORDINARY`]).
    pub fn goes_out(&self) -> bool {
        self.hears() && self.ordinary.listens
    }

    /// What was said is being written out.
    pub fn writes(&self) -> bool {
        self.mouth == Mouth::Writing
    }

    /// `talkMode`.
    pub fn talks(&self) -> bool {
        self.talk
    }

    /// `aloud`: an answer is being read.
    pub fn aloud(&self) -> bool {
        self.reading.is_some() || self.pictured
    }

    /// The level as the figure says it: a hundred is as loud as it shows.
    pub fn percent(&self) -> i32 {
        ((self.level * LOUD).clamp(0.0, 1.0) * 100.0) as i32
    }

    /// `voiceDownload`: how much of the speech model is here, in hundredths, while it comes.
    pub fn fetched(&self) -> Option<i32> {
        self.coming.as_ref().map(|coming| (coming.here * 100.0) as i32)
    }
}

/// How much of the speech model is here, in hundredths, while it comes.
pub(crate) fn fetched(app: &App) -> Option<i32> {
    app.held::<Hearing>().and_then(Hearing::fetched)
}

/// `previewVoice`: it as it stands in a picture, where nobody listens and nothing is read.
pub fn stand(app: &mut App, listening: bool, level: f32, talk: bool, aloud: bool) {
    app.with(|h: &mut Hearing, _| {
        h.mouth = if listening { Mouth::Open } else { Mouth::Shut };
        (h.level, h.talk, h.pictured) = (level, talk, aloud);
    });
}

/// What the memory guard waits for: the microphone, talk mode, an answer read aloud, and the speech model on its way.
pub fn microphone(app: &App) -> bool {
    app.held::<Hearing>().is_some_and(|h| h.mouth != Mouth::Shut)
}

/// Whether something of the window's own stands over what the page shows: a dialog, a menu, the palette, the card opened large, zen, or
/// Chessy. What a box says is then said by the window.
pub(crate) fn behind(app: &App) -> bool {
    app.overlaid() || app.desk.viewing.is_some() || app.zen.stands() || stage::covers(app)
}

/// Whether the table's box says that the system's ordinary recogniser listens.
pub(crate) fn table_says(app: &App, duels: &Duels) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    duels.voice.goes_out() && !behind(app) && !app.under_ai()
}

/// What the window says where no box in sight does: the system's ordinary recogniser listens, for Ai or for the table. `bare`, the page has
/// the whole window and no panel stands by it.
pub(crate) fn unsaid(app: &App, bare: bool) -> Option<&'static str> {
    if crate::GUESTS_ALONE {
        return None;
    }
    let ai =
        app.held::<Hearing>().is_some_and(Hearing::goes_out) && (bare || behind(app) || !super::panel::has_box(app));
    let of = |duels: &Duels| duels.voice.goes_out() && (duels.spot.open.is_none() || !table_says(app, duels));
    (ai || app.held::<Duels>().is_some_and(of)).then_some(ORDINARY)
}

/// See [`microphone`].
pub fn talking(app: &App) -> bool {
    app.held::<Hearing>().is_some_and(Hearing::talks)
}

/// See [`microphone`].
pub fn aloud(app: &App) -> bool {
    app.held::<Hearing>().is_some_and(Hearing::aloud)
}

/// See [`microphone`].
pub fn fetching(app: &App) -> bool {
    fetched(app).is_some()
}

/// `voiceModel`: the speech model chosen.
pub(crate) fn model(app: &App) -> VoiceModel {
    VoiceModel::of(Some(&app.settings().ai.voice_model))
}

/// The action's: the panel opened, and the microphone opened or shut (`toggleVoice`).
pub(crate) fn speak(app: &mut App) {
    if crate::GUESTS_ALONE {
        return;
    }
    if app.settings().ai.enabled {
        set_open(app, true);
        toggle(app);
    }
}

/// The action's: the panel opened, and talk mode begun or ended (`toggleTalk`).
pub(crate) fn talk(app: &mut App) {
    if crate::GUESTS_ALONE {
        return;
    }
    if app.settings().ai.enabled {
        set_open(app, true);
        toggle_talk(app);
    }
}

/// `toggleVoice()`.
pub(super) fn toggle(app: &mut App) {
    if microphone(app) {
        app.with(|h: &mut Hearing, _| h.shut());
    } else {
        listen(app, false);
    }
}

impl Hearing {
    /// It stops listening, and what was heard so far is still written out.
    fn shut(&self) {
        if let Some(speaking) = &self.speaking {
            speaking.listening.stop();
        }
    }

    /// The microphone let go of: nothing heard since it opened is written or sent.
    fn lets_go(&mut self) {
        (self.speaking, self.mouth, self.level) = (None, Mouth::Shut, 0.0);
    }

    /// `stopSpeaking()`: whoever speaks, the table saying its moves too, or a microphone opened next would hear it.
    fn hush(&mut self, app: &mut App) {
        self.reading = None;
        app.with(|sound: &mut Sound, _| sound.stop_speaking());
    }
}

/// Talk mode over, with why where there is a reason, or a note where it was not on.
fn deaf(app: &mut App, why: &str) {
    app.with(|h: &mut Hearing, _| h.talk = false);
    app.note(why);
}

/// `listen(send)`: the level as it goes, and the words into the box after what is there.
fn listen(app: &mut App, sends: bool) {
    if !app.settings().ai.enabled || app.held::<Hearing>().is_some_and(|h| h.speaking.is_some()) {
        return;
    }
    let wanted = model(app);
    let (here, owner, needs) =
        app.with(|sound: &mut Sound, _| (sound.can_listen(), sound.owner(), sound.needs_model(wanted)));
    if !here {
        return deaf(app, "No microphone could be found");
    }
    if owner == Some(Owner::Seminar) {
        return deaf(app, "A seminar is recording: the microphone is its until it stops");
    }
    if needs {
        // Talk mode waits for the yes: any other way out of the dialog leaves nothing on that nobody listens for (B348).
        let talks = app.with(|h: &mut Hearing, _| std::mem::take(&mut h.talk));
        return asks_model(app, false, talks);
    }
    app.with(|h: &mut Hearing, app| h.hush(app));
    let ask = Ask { model: wanted, hints: likely(app), command: false };
    let waker = app.waker.clone();
    match app.with(|sound: &mut Sound, _| sound.listen(Owner::Ai, ask, waker)) {
        Ok(listening) => app.with(|h: &mut Hearing, app| {
            let words = app.with(|ai: &mut AiState, _| HeardWords::over(ai.draft.text()));
            h.speaking = Some(Speaking { listening, sends, words });
            (h.mouth, h.level, h.ordinary.listens) = (Mouth::Open, 0.0, false);
            // Talk mode listens at every turn, and a reader hears of it at the first.
            h.ordinary.told &= sends;
        }),
        Err(Deaf::NoMicrophone) => deaf(app, "No microphone could be found"),
        Err(Deaf::Taken(_)) => deaf(app, "A seminar is recording: the microphone is its until it stops"),
        Err(Deaf::Failed(why)) => deaf(app, &why),
    }
}

/// `hints()`: the open deck's cards, and the game's words.
fn likely(app: &App) -> String {
    let deck = &app.builder.deck;
    let mut seen = std::collections::HashSet::new();
    let of = deck.main.iter().chain(&deck.extra).chain(&deck.side).filter(|id| seen.insert(**id));
    let names: Vec<String> = of.filter_map(|id| Some(app.builder.cards.by_id(*id)?.name.clone())).collect();
    hints::prompt(&names, HINTS)
}

/// `toggleTalk()`: a conversation out loud, or its end.
pub(super) fn toggle_talk(app: &mut App) {
    if talking(app) {
        return end_talk(app);
    }
    if app.settings().ai.connection().is_none() {
        return set_up(app, false);
    }
    let speaks = app.with(|sound: &mut Sound, _| sound.can_speak()) || app.settings().ai.speak_replies == NEVER;
    app.with(|ai: &mut AiState, app| {
        ai.notice =
            (!speaks).then(|| "This computer has no voice to speak with, so replies stay on screen.".to_string());
        // What was answered before it began is not read.
        app.with(|h: &mut Hearing, _| (h.talk, h.ends, h.ordinary.told) = (true, ai.ends, false));
    });
    listen(app, true);
}

/// `endTalk()`.
fn end_talk(app: &mut App) {
    app.with(|h: &mut Hearing, app| {
        h.talk = false;
        h.shut();
        h.hush(app);
    });
}

/// `micTaken()`: somebody else takes the microphone. Talk mode would only listen again over them, so it ends, and an answer
/// being read stops.
pub(crate) fn mic_taken(app: &mut App) {
    let by = app.with(|sound: &mut Sound, _| sound.owner());
    if app.with(|h: &mut Hearing, _| std::mem::take(&mut h.talk)) {
        let why = match by {
            Some(Owner::Seminar) => "Talk mode ended: a seminar is recording.",
            _ => "Talk mode ended: the duel's microphone is in use.",
        };
        app.with(|ai: &mut AiState, _| ai.notice = Some(why.to_string()));
    }
    app.with(|h: &mut Hearing, app| h.hush(app));
}

/// Ai turned off, whichever way: nothing listens for it, is read out or is fetched for it. What the table asked for stays.
pub(super) fn off(app: &mut App) {
    if app.held::<Hearing>().is_some() {
        app.with(|h: &mut Hearing, app| {
            h.talk = false;
            h.lets_go();
            h.coming = h.coming.take().filter(|coming| coming.for_duel);
            // Asked again at every tick while Ai is off, so only its own reading is stopped: the table goes on saying its moves.
            if h.reading.is_some() {
                h.hush(app);
            }
        });
    }
}

/// `askVoiceModel(forDuel)`: the model asked for, for Ai's voice or the table's commands.
pub(crate) fn ask_model(app: &mut App, for_duel: bool) {
    if crate::GUESTS_ALONE {
        return;
    }
    asks_model(app, for_duel, false);
}

fn asks_model(app: &mut App, for_duel: bool, talks: bool) {
    if crate::GUESTS_ALONE {
        return;
    }
    if !fetching(app) {
        app.open_dialog(Voice { for_duel, talks });
    } else if talks {
        app.with(|h: &mut Hearing, _| h.talk = true);
    }
}

/// The dialog's yes: the model fetched, and talk mode on again where it was talk mode that asked.
pub(super) fn agreed(app: &mut App, for_duel: bool, talks: bool) {
    if talks {
        app.with(|h: &mut Hearing, _| h.talk = true);
    }
    fetch(app, for_duel);
}

/// `downloadVoiceModel()`: the speech model fetched. Once it is here the microphone opens, or, for the table, it is made
/// ready for the next hold.
pub(crate) fn fetch(app: &mut App, for_duel: bool) {
    if fetching(app) || !(for_duel || app.settings().ai.enabled) {
        return;
    }
    let (model, waker) = (model(app), app.waker.clone());
    match app.with(|sound: &mut Sound, _| sound.download(model, waker)) {
        Some(downloading) => app.with(|h: &mut Hearing, _| {
            h.coming = Some(Coming { downloading, model, here: 0.0, for_duel });
        }),
        None => unfetched(app, "try again"),
    }
}

fn unfetched(app: &mut App, why: &str) {
    deaf(app, &format!("The speech model could not be downloaded: {why}"));
}

/// What was heard, read, fetched and answered since the last tick. Whether any of it is drawn.
pub(super) fn hear(app: &mut App) -> bool {
    if app.held::<Hearing>().is_none() {
        return false;
    }
    if !app.settings().ai.enabled {
        // However it was turned off: nobody is heard with nothing on screen to say so.
        off(app);
        return came(app);
    }
    let heard = heard(app);
    let read = read(app);
    let came = came(app);
    let answered = answered(app);
    heard || read || came || answered
}

fn heard(app: &mut App) -> bool {
    let mut any = false;
    while let Some(next) = app.with(|h: &mut Hearing, _| h.speaking.as_ref().and_then(|s| s.listening.next())) {
        any = true;
        let Some(heard) = next else {
            let of = app.with(|h: &mut Hearing, _| {
                (h.mouth, h.level) = (Mouth::Shut, 0.0);
                h.speaking.take()
            });
            if of.is_some_and(|s| s.listening.taken_by().is_some()) {
                mic_taken(app);
            }
            break;
        };
        match heard {
            Heard::Ordinary => {
                if app.with(|h: &mut Hearing, _| h.ordinary.begins()) {
                    app.says(ORDINARY);
                }
            }
            Heard::Level(level) => app.with(|h: &mut Hearing, _| h.level = level),
            Heard::Transcribing => app.with(|h: &mut Hearing, _| h.mouth = Mouth::Writing),
            Heard::Partial(words) => {
                written(app, &words);
            }
            Heard::Final(words) => {
                let sends = written(app, &words) && !kotlin::is_blank(&words);
                app.with(|ai: &mut AiState, app| {
                    if !sends || !ai.send(app) {
                        ai.writes_in_box();
                    }
                });
            }
            Heard::Failed(why) => failed(app, &why),
        }
    }
    any
}

/// `words` in the box after what stood there. Whether they are to be sent once they are all there.
fn written(app: &mut App, words: &str) -> bool {
    // Speech is input: talk mode goes minutes with no key and no pointer.
    let time = app.time;
    app.ambient.input(time);
    app.with(|h: &mut Hearing, app| {
        let Some(speaking) = &mut h.speaking else { return false };
        app.with(|ai: &mut AiState, _| {
            let (text, caret) = speaking.words.heard(ai.draft.text(), ai.draft.caret().at, words);
            ai.draft = Field::at(text, caret);
        });
        speaking.sends
    })
}

fn failed(app: &mut App, why: &str) {
    if app.with(|h: &mut Hearing, _| std::mem::take(&mut h.talk)) {
        let mut letters = why.chars();
        let first: String = letters.next().into_iter().flat_map(char::to_lowercase).collect();
        let why = format!("Talk mode ended: {first}{}", letters.as_str());
        app.with(|ai: &mut AiState, _| ai.notice = Some(why));
    } else {
        app.note(why.strip_suffix('.').unwrap_or(why));
    }
}

/// An answer read to its end: talk mode listens again.
fn read(app: &mut App) -> bool {
    let over = app.with(|h: &mut Hearing, _| h.reading.take_if(|reading| reading.over()).is_some());
    if over && talking(app) {
        listen(app, true);
    }
    over
}

fn came(app: &mut App) -> bool {
    let mut any = false;
    while let Some(next) = app.with(|h: &mut Hearing, _| h.coming.as_ref().and_then(|coming| coming.downloading.next()))
    {
        any = true;
        match next {
            Some(Ok(bytes)) => app.with(|h: &mut Hearing, _| {
                if let Some(coming) = &mut h.coming {
                    coming.here = (bytes as f32 / coming.model.bytes() as f32).clamp(0.0, 1.0);
                }
            }),
            Some(Err(why)) => {
                app.with(|h: &mut Hearing, _| h.coming = None);
                unfetched(app, &why);
            }
            None => {
                let Some(coming) = app.with(|h: &mut Hearing, _| h.coming.take()) else { break };
                if coming.for_duel {
                    app.note("Voice is ready. Hold M, or the microphone, to speak a command");
                    app.with(|sound: &mut Sound, _| sound.prewarm(coming.model));
                    // Talk mode, begun while it was on its way for the table, waited for it too (B348).
                    if talking(app) {
                        listen(app, true);
                    }
                } else {
                    let sends = talking(app);
                    listen(app, sends);
                }
            }
        }
    }
    any
}

/// Talk mode follows the answers: one that landed is read aloud (`answerAloud`), and one stopped, or that went wrong, ends it.
/// Where a message was typed the microphone is open yet: it is let go of first, or Ai would hear itself, and what it said would be
/// sent as the person's own words (B346).
fn answered(app: &mut App) -> bool {
    let now = app.held::<AiState>().map(|ai| ai.ends).unwrap_or_default();
    let before = app.with(|h: &mut Hearing, _| std::mem::replace(&mut h.ends, now));
    if now == before || !talking(app) {
        return false;
    }
    if now.short != before.short {
        app.with(|h: &mut Hearing, _| h.lets_go());
        end_talk(app);
        return true;
    }
    let reply = app.held::<AiState>().and_then(|ai| {
        let session = ai.session()?;
        Some((notice::answer(session)?, session.mode == MODE_DUEL))
    });
    // At its own table it says no more aloud than the log writes of its words.
    let reply = reply.map(|(words, at_table)| {
        let words = if at_table { crate::pages::duel::as_the_log_says(app, words) } else { words };
        spoken::of(&words, SPOKEN)
    });
    let (rate, never) = (app.settings().ai.speech_rate, app.settings().ai.speak_replies == NEVER);
    let waker = app.waker.clone();
    let speaks = !never && app.with(|sound: &mut Sound, _| sound.can_speak());
    let reading = reply.filter(|_| speaks).and_then(|words| {
        app.with(|h: &mut Hearing, _| h.lets_go());
        app.with(|sound: &mut Sound, _| sound.speak(&words, rate, waker))
    });
    if reading.is_some() {
        app.with(|h: &mut Hearing, _| h.reading = reading);
    } else {
        listen(app, true);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::HeardWords;

    /// `box` with its caret at the bar.
    fn put(words: &mut HeardWords, now: &str, heard: &str) -> String {
        let caret = now.find('|').expect("a caret");
        let (text, caret) = words.heard(&now.replace('|', ""), caret, heard);
        format!("{}|{}", &text[..caret], &text[caret..])
    }

    /// `HeardWordsTest`'s own cases.
    #[test]
    fn what_is_typed_while_it_listens_is_kept_and_the_caret_stays() {
        for (stood, steps) in [
            ("", vec![("|", " said aloud ", "said aloud|")]),
            ("Look at this  ", vec![("Look at this  |", "and that", "Look at this and that|")]),
            ("", vec![("typed by ha|", "said aloud", "typed by ha| said aloud")]),
            ("", vec![("by |", "said", "by |said"), ("by hand |said", "said it", "by hand |said it")]),
            ("kept", vec![("|", "said", "said|")]),
            ("one two", vec![("one| two", "three", "one| two three")]),
            (
                "a",
                vec![
                    ("a|", "dr", "a dr|"),
                    ("a dr|", "draw a", "a draw a|"),
                    ("a draw a|", "Draw a card.", "a Draw a card.|"),
                ],
            ),
            ("", vec![("|", "draw", "draw|"), ("so draw|", "draw a card", "so draw a card|")]),
            ("", vec![("|", "draw", "draw|"), ("draw it|", "draw a card", "draw a card it|")]),
            ("", vec![("|", "draw", "draw|"), ("other|", "draw a card", "other| draw a card")]),
            ("kept  ", vec![("kept  |", "", "kept  |")]),
            ("", vec![("|", "a", "a|"), ("a banana|", "a card", "a card banana|")]),
            (
                "I play ",
                vec![("I play |", "I", "I play I|"), ("I play I, In short|", "I draw", "I play I draw, In short|")],
            ),
            ("", vec![("|", "a", "a|"), ("what a|", "a card", "what a card|")]),
        ] {
            let mut words = HeardWords::over(stood);
            for (now, heard, then) in steps {
                assert_eq!(put(&mut words, now, heard), then, "{stood:?} {now:?} {heard:?}");
            }
        }
    }
}
