//! The two sides played against each other: a pretend activity with its queues, a pretend input method and a pretend person, every step
//! of theirs drawn from a chance with a seed.

use std::collections::{BTreeSet, VecDeque};

use super::*;
use crate::keys::Waiting;

fn held(text: &str, caret: usize) -> Held {
    (text.to_string(), (caret, caret))
}

/// A chance that is the same for the same seed.
struct Chance(u64);

impl Chance {
    fn of(&mut self, most: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % most
    }
}

/// What a person does, in the order the activity's thread hears it.
#[derive(Clone, Copy)]
enum Does {
    /// A letter of the keyboard's own, or its Backspace.
    Key(Option<char>),
    /// A letter of the soft keyboard's, or its Backspace.
    Soft(Option<char>),
    /// A finger on one of the two fields.
    Tap(usize),
}

/// The activity's thread, with the input method's words on it.
#[derive(Default)]
struct Activity {
    tellings: VecDeque<(i64, Held)>,
    person: VecDeque<(i64, Does)>,
    /// What the input method holds, and by which telling.
    telling: i64,
    holds: Held,
    touched: i64,
    /// On their way to the app: what was said, and the keys and fingers of a moment, which the glue tells in two rows.
    said: Vec<Said>,
    keys: Vec<(i64, Option<char>)>,
    taps: Vec<(i64, usize)>,
    /// How often the soft keyboard's Backspace took something.
    taken: usize,
}

impl Activity {
    fn says(&mut self) {
        let (telling, held, after) = (self.telling, self.holds.clone(), self.touched);
        self.said.push(Said { telling, held, composing: None, after });
    }

    fn takes_a_telling(&mut self) {
        if let Some((telling, held)) = self.tellings.pop_front() {
            (self.telling, self.holds) = (telling, held);
            self.says();
        }
    }

    fn hears_the_person(&mut self) {
        // Nobody writes with a soft keyboard that no field has yet.
        if self.telling == 0 && matches!(self.person.front(), Some((_, Does::Soft(_)))) {
            return;
        }
        match self.person.pop_front() {
            Some((time, Does::Key(letter))) => self.keys.push((time, letter)),
            Some((time, Does::Tap(field))) => {
                self.taps.push((time, field));
                self.touched = time;
            }
            Some((_, Does::Soft(letter))) => {
                let name = letter.map_or("backspace", |_| "letter");
                let was = self.holds.clone();
                self.holds = text::after_key(&self.holds, Some(name), letter).expect("done");
                self.taken += usize::from(letter.is_none() && was != self.holds);
                self.says();
            }
            None => {}
        }
    }
}

/// The app's thread, as `Shell::input` and `Shell::follow_keys` go about it.
struct App {
    typing: Typing<usize>,
    fields: [Held; 2],
    on: usize,
    /// How often the soft keyboard's Backspace found nothing left here.
    empty: usize,
}

impl App {
    fn new() -> Self {
        App { typing: Typing::after(0), fields: Default::default(), on: 0, empty: 0 }
    }

    fn hears(&mut self, said: &Said) {
        let stands = self.fields[self.on].clone();
        if let Became::Written(held, _) = self.typing.hears(said, &self.on, &stands) {
            self.empty += usize::from(held.0.is_empty() && stands.0.is_empty());
            self.fields[self.on] = held;
        }
    }

    fn key(&mut self, letter: Option<char>) {
        let name = letter.map_or("backspace", |_| "letter");
        self.fields[self.on] = text::after_key(&self.fields[self.on], Some(name), letter).expect("done");
    }

    fn goes(&mut self, activity: &mut Activity) {
        let mut said = VecDeque::from(std::mem::take(&mut activity.said));
        let mut waiting = Waiting::default();
        for (time, letter) in std::mem::take(&mut activity.keys) {
            waiting.waits(time, letter);
        }
        for (time, field) in std::mem::take(&mut activity.taps) {
            while let Some(said) = said.pop_front_if(|said| said.after < time) {
                self.hears(&said);
            }
            while let Some(letter) = waiting.before(Some(time)) {
                self.key(letter);
            }
            self.on = field;
            let end = self.fields[field].0.len();
            self.fields[field].1 = (end, end);
        }
        for said in said {
            self.hears(&said);
        }
        while let Some(letter) = waiting.before(None) {
            self.key(letter);
        }
        let stands = self.fields[self.on].clone();
        if self.typing.owes(&self.on, &stands) {
            activity.tellings.push_back((self.typing.tells(&self.on, &stands), stands));
        }
    }
}

/// All that is on its way arrives.
fn settles(activity: &mut Activity, app: &mut App) {
    for _ in 0..200 {
        activity.takes_a_telling();
        activity.hears_the_person();
        app.goes(activity);
    }
    assert!(activity.tellings.is_empty() && activity.person.is_empty() && activity.said.is_empty(), "it comes to rest");
}

/// One evening by its seed: letters, each of its own, with either keyboard, some taken back, in two fields where there are `taps`.
fn plays(seed: u64, taps: bool) {
    let mut chance = Chance(seed);
    let mut activity = Activity::default();
    let mut app = App::new();
    let (mut letters, mut time, mut to) = ('a'..='z', 0, 0);
    // Which letters each field was meant to have, by the keyboard and by the soft one.
    let mut meant: [[String; 2]; 2] = Default::default();
    let (mut backs, mut softly) = (0, 0);
    // Whoever is slow: the activity, the app, or neither.
    let (slow, app_slow) = (1 + chance.of(12), 1 + chance.of(12));
    for _ in 0..400 {
        match chance.of(10) {
            0 => {
                time += 1;
                let does = match chance.of(14) {
                    0..=5 => letters.next().map(|letter| {
                        meant[to][0].push(letter);
                        Does::Key(Some(letter))
                    }),
                    6..=9 => letters.next().map(|letter| {
                        meant[to][1].push(letter);
                        Does::Soft(Some(letter))
                    }),
                    10 => {
                        backs += 1;
                        Some(Does::Key(None))
                    }
                    11 => {
                        softly += 1;
                        Some(Does::Soft(None))
                    }
                    _ if taps => {
                        to = usize::try_from(chance.of(2)).expect("one of two");
                        Some(Does::Tap(to))
                    }
                    _ => None,
                };
                activity.person.extend(does.map(|does| (time, does)));
            }
            1..=3 if chance.of(slow) == 0 => activity.takes_a_telling(),
            4..=6 if chance.of(slow) == 0 => activity.hears_the_person(),
            // It begins anew, and says again what it holds.
            7 if activity.telling > 0 => activity.says(),
            8 | 9 if chance.of(app_slow) == 0 => app.goes(&mut activity),
            _ => {}
        }
    }
    settles(&mut activity, &mut app);
    let why = format!("seed {seed}, taps {taps}: {:?}, meant {meant:?}, {backs} and {softly} taken back", app.fields);
    let mut lost = 0;
    for (field, meant) in app.fields.iter().zip(&meant) {
        let all: Vec<char> = field.0.chars().collect();
        assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), all.len(), "a letter twice; {why}");
        for meant in meant {
            let kept: String = field.0.chars().filter(|&c| meant.contains(c)).collect();
            let left: String = meant.chars().filter(|&c| kept.contains(c)).collect();
            assert_eq!(kept, left, "the letters of one keyboard in their order; {why}");
            lost += meant.len() - kept.len();
        }
        let known = |c: &char| meant.iter().any(|meant| meant.contains(*c));
        assert!(all.iter().all(known), "a letter of the other field; {why}");
    }
    assert!(lost <= backs + softly, "{lost} lost; {why}");
    if !taps && backs == 0 {
        assert_eq!(lost + app.empty, activity.taken, "the soft keyboard's Backspace took as many; {why}");
    }
    assert_eq!(activity.holds.0, app.fields[app.on].0, "both sides hold the same in the end; {why}");
}

#[test]
fn no_letter_is_lost_or_doubled_however_late_the_two_sides_hear_of_each_other() {
    for seed in 1..=20_000 {
        plays(seed, false);
        plays(seed, true);
    }
}

#[test]
fn a_letter_taken_back_on_the_soft_keyboard_is_the_last_one_written() {
    for seed in 1..=500 {
        let mut chance = Chance(seed);
        let mut activity = Activity::default();
        let mut app = App::new();
        let mut want = String::new();
        for time in 0..40 {
            let letter = (chance.of(3) > 0).then(|| char::from(b'a' + u8::try_from(chance.of(3)).expect("small")));
            activity.person.push_back((time, Does::Soft(letter)));
            match letter {
                Some(letter) => want.push(letter),
                None => _ = want.pop(),
            }
            if chance.of(4) == 0 {
                settles(&mut activity, &mut app);
                want.push('x');
                activity.person.push_back((time, Does::Key(Some('x'))));
                settles(&mut activity, &mut app);
            }
        }
        settles(&mut activity, &mut app);
        assert_eq!(app.fields[0].0, want, "seed {seed}");
    }
}

/// The rule before this one: an older telling that comes back within half a second of the next is no word of the person's.
#[derive(Default)]
struct ByTheClock {
    all: Vec<(Held, Option<i64>)>,
    known: Held,
}

impl ByTheClock {
    fn told(&mut self, held: Held, now: i64) {
        self.all.retain(|(_, over)| over.is_none_or(|over| now - over < 500));
        if let Some((_, over @ None)) = self.all.last_mut() {
            *over = Some(now);
        }
        self.known = held.clone();
        self.all.push((held, None));
    }

    fn undoes(&self, held: &Held, stands: &Held, now: i64) -> bool {
        let last = self.all.last().is_some_and(|(told, _)| told == held);
        let late = |over: &Option<i64>| over.is_some_and(|over| now - over < 500);
        !last && self.all.iter().any(|(told, over)| told == held && late(over)) || *held == self.known && stands != held
    }
}

/// `words` typed on a keyboard the moment a field was tapped, on a computer that is slow by chance: what stands there in the end by the
/// rule before this one, through the glue's one place, and by this one.
fn typed(words: &str, seed: u64) -> (String, String) {
    let mut chance = Chance(seed);
    let (mut old, mut stands, mut at) = (ByTheClock::default(), Held::default(), 0);
    let (mut shared, mut commands, mut holds, mut said) = (Held::default(), 0, Held::default(), None);
    let mut activity = Activity::default();
    let mut app = App::new();
    let mut letters = words.chars();
    let mut came = String::new();
    app.goes(&mut activity);
    old.told(stands.clone(), 0);
    commands += 1;
    for step in 0..4_000 {
        let end = step > 3_000;
        at += i64::try_from(chance.of(120)).expect("small");
        match chance.of(8) {
            0 => {
                if let Some(letter) = letters.next() {
                    came.push(letter);
                    activity.person.push_back((at, Does::Key(Some(letter))));
                    activity.hears_the_person();
                }
            }
            // The activity's thread, now and then: each telling is the last there is, and the input method says what it holds.
            1 if end || chance.of(6) == 0 => {
                if commands > 0 {
                    (commands, holds) = (commands - 1, shared.clone());
                }
                activity.takes_a_telling();
            }
            2 if end || chance.of(3) == 0 => {
                said = Some(holds.clone());
                if activity.telling > 0 {
                    activity.says();
                }
            }
            3 | 4 if end || chance.of(3) == 0 => {
                for letter in std::mem::take(&mut came).chars() {
                    stands = text::after_key(&stands, None, Some(letter)).expect("written");
                }
                if let Some(held) = said.take()
                    && !old.undoes(&held, &stands, at)
                {
                    (old.known, stands) = (held.clone(), held);
                }
                if old.known != stands {
                    old.told(stands.clone(), at);
                    (shared, commands) = (stands.clone(), commands + 1);
                }
                app.goes(&mut activity);
            }
            _ => {}
        }
    }
    (stands.0, app.fields[0].0.clone())
}

/// What the walk of 30 December saw on two emulators: "P Lamp" and "Pper Lamp" stood where "Paper Lamp" was typed.
#[test]
fn the_clock_lost_letters_in_the_middle_of_a_name_and_the_number_loses_none() {
    let mut found = BTreeSet::new();
    for seed in 1..=20_000 {
        let (by_the_clock, now) = typed("Paper Lamp", seed);
        assert_eq!(now, "Paper Lamp", "seed {seed}");
        found.insert(by_the_clock);
    }
    for seen in ["Paper Lamp", "P Lamp", "Pper Lamp"] {
        assert!(found.contains(seen), "{seen:?} is not among the {} it left", found.len());
    }
}

/// The input method, which Android hands a keyboard's keys first: it hears late that it has another connection, keeps the letters once
/// it has one, and those it writes to a connection that is no more are lost.
#[derive(Default)]
struct Beside {
    news: VecDeque<i64>,
    keys: VecDeque<char>,
    begun: Option<i64>,
    writes: VecDeque<(i64, char)>,
}

/// `words` typed on a keyboard as `input text` types them, each key once the one before is done with, in a field that has just been
/// tapped: what stands there in the end where the input method has the keys `first`, and where they go straight to the app.
fn struck(words: &str, seed: u64, first: bool) -> String {
    let mut chance = Chance(seed);
    let (mut activity, mut app, mut beside) = (Activity::default(), App::new(), Beside::default());
    let (mut letters, mut time, mut connection) = (words.chars(), 0, 0);
    // How long the input method takes to begin, and the app to look.
    let (late, slow) = (1 + chance.of(40), 1 + chance.of(20));
    app.goes(&mut activity);
    for _ in 0..3_000 {
        match chance.of(6) {
            0 | 1 if beside.keys.is_empty() => {
                let Some(letter) = letters.next() else { continue };
                time += 1;
                if first {
                    beside.keys.push_back(letter);
                } else {
                    activity.person.push_back((time, Does::Key(Some(letter))));
                }
            }
            // Its keys may overtake the news.
            2 | 3 => match (beside.keys.front().copied(), beside.begun) {
                (Some(letter), begun) if beside.news.is_empty() || chance.of(2) == 0 => {
                    beside.keys.pop_front();
                    match begun {
                        Some(connection) => beside.writes.push_back((connection, letter)),
                        None => activity.person.push_back((time, Does::Key(Some(letter)))),
                    }
                }
                _ if chance.of(late) == 0 => beside.begun = beside.news.pop_front().or(beside.begun),
                _ => {}
            },
            4 => {
                activity.hears_the_person();
                if let Some((to, letter)) = beside.writes.pop_front()
                    && to == connection
                {
                    activity.holds = text::after_key(&activity.holds, None, Some(letter)).expect("written");
                    activity.says();
                }
                if !activity.tellings.is_empty() {
                    activity.takes_a_telling();
                    connection += 1;
                    beside.news.push_back(connection);
                }
            }
            _ if chance.of(slow) == 0 => app.goes(&mut activity),
            _ => {}
        }
    }
    settles(&mut activity, &mut app);
    app.fields[0].0.clone()
}

/// What the walks of Android 16 saw later that day, once the number had come: "Pr Lamp" and "Half a queon".
#[test]
fn a_key_the_input_method_has_first_may_be_lost_and_one_that_goes_past_it_is_not() {
    for (words, seen) in [("Paper Lamp", "Pr Lamp"), ("Half a question", "Half a queon")] {
        let mut found = BTreeSet::new();
        for seed in 1..=20_000 {
            assert_eq!(struck(words, seed, false), words, "seed {seed}");
            found.insert(struck(words, seed, true));
        }
        assert!(found.contains(words) && found.contains(seen), "{seen:?} is not among the {} it left", found.len());
    }
}

#[test]
fn two_changes_of_one_text_are_both_there() {
    let was = held("teh lamp", 3);
    let (corrected, typed) = (held("the lamp", 3), held("tehx lamp", 4));
    assert_eq!(both(&was, &corrected, &typed), held("thex lamp", 4));
    assert_eq!(both(&was, &held("te lamp", 2), &typed), held("tex lamp", 3), "taken back there, written on here");
    assert_eq!(both(&was, &held("tehs lamp", 4), &typed), held("tehxs lamp", 5));
    assert_eq!(both(&was, &held("teh lamps", 9), &typed), held("tehx lamps", 4), "the caret stays");
    assert_eq!(both(&held("aa", 2), &held("a", 1), &held("aaa", 3)), held("aa", 2));
    assert_eq!(both(&held("n\u{fc}", 3), &held("n", 1), &held("n\u{fc}\u{fc}", 5)), held("n\u{fc}", 3));
    assert_eq!(both(&held("lamp", 4), &held("lam", 3), &held("", 0)), held("", 0));
}

#[test]
fn what_was_written_on_the_way_to_another_field_is_that_fields() {
    let (was, stands) = (held("lamp", 4), held("red", 3));
    assert_eq!(elsewhere(&was, &held("lampx", 5), &stands), Some(held("redx", 4)));
    assert_eq!(elsewhere(&was, &held("lam", 3), &stands), Some(held("re", 2)));
    assert_eq!(elsewhere(&was, &held("lump", 4), &stands), None, "a word put right was the other's");
}

/// A letter past the most its field may have, or a new line where there is one line alone: the input method holds less than it was told,
/// and that is no word of the person's.
#[test]
fn what_the_input_method_cannot_hold_is_not_taken_from_the_field() {
    let mut typing = Typing::after(7);
    let stands = held("lamp\nred", 8);
    assert!(typing.owes(&0, &stands));
    let telling = typing.tells(&0, &stands);
    assert_eq!((telling, typing.owes(&0, &stands), typing.owes(&1, &stands)), (8, false, true));
    let said = |held: Held| Said { telling, held, composing: None, after: 0 };
    assert_eq!(typing.hears(&said(held("lampred", 7)), &0, &stands), Became::Heard);
    assert_eq!(typing.hears(&said(held("lampred", 7)), &0, &stands), Became::Nothing);
    assert_eq!(typing.hears(&said(held("lampreds", 8)), &0, &stands), Became::Written(held("lamp\nreds", 9), None));
    let old = Said { telling: 7, ..said(held("x", 1)) };
    assert_eq!(typing.hears(&old, &0, &stands), Became::Gone, "an activity's before this one");
}

/// The window has nothing to draw on for a moment, as the app is left and come back to: what the input method says then is written nowhere.
/// The letter after it is.
#[test]
fn what_is_said_while_nobody_can_write_it_costs_no_letter_after_it() {
    let nothing = held("", 0);
    let mut typing = Typing::after(0);
    let telling = typing.tells(&0, &nothing);
    let said = |held: Held| Said { telling, held, composing: None, after: 0 };
    typing.passes(&said(nothing.clone()));
    assert_eq!(typing.hears(&said(held("h", 1)), &0, &nothing), Became::Written(held("h", 1), None));
    // One of the person's that was written nowhere is not left on one side alone: the input method is told anew.
    typing.passes(&said(held("ht", 2)));
    assert!(typing.owes(&0, &held("h", 1)));
}

/// A word put right as the person went to another field was the first one's: nothing of it stands in the second.
#[test]
fn a_word_put_right_goes_into_no_other_field() {
    let mut typing = Typing::after(0);
    let (first, second) = (held("teh lamp", 3), held("red", 3));
    let telling = typing.tells(&0, &first);
    let said = |held: Held| Said { telling, held, composing: None, after: 0 };
    assert_eq!(typing.hears(&said(first), &0, &held("teh lamp", 3)), Became::Heard);
    assert_eq!(typing.hears(&said(held("the lamp", 3)), &1, &second), Became::Gone);
    assert!(typing.owes(&1, &second));
}
