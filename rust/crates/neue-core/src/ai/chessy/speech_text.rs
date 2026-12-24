//! `core/ai/chessy/SpeechText.kt`: the rhythm of what Chessy is saying, cut to the reply's own words. Fed the reply as it
//! streams, stepped by the rig, and read as the mockup's rhythm is. The same text gives the same rhythm.
//!
//! Parity lane: `chessy-speech`.

use super::chessy_rig::{SpeechAt, Syllable, mulberry};
use crate::kotlin::floats::{at_least, coerce, narrow};
use crate::kotlin::{is_digit, is_letter_or_digit, is_whitespace_char, length, lowercase};

/// `SpeechText`: see the file.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct SpeechText {
    syllables: Vec<Syllable>,
    at: usize,
    end: f32,
    played: f32,
    fed: String,
    cursor: usize,
    count: i32,
    phrase_start: bool,
    fence: bool,
    code: bool,
    line_start: bool,
    skipping: bool,
    now: SpeechAt,
}

impl Default for SpeechText {
    /// `reset`.
    fn default() -> Self {
        Self {
            syllables: Vec::new(),
            at: 0,
            end: 0.0,
            played: 0.0,
            fed: String::new(),
            cursor: 0,
            count: 0,
            phrase_start: true,
            fence: false,
            code: false,
            line_start: true,
            skipping: false,
            now: SILENT,
        }
    }
}

impl SpeechText {
    /// `now`: the mouth now: how open, whether on a stressed syllable, and how far through it.
    #[must_use]
    pub fn now(&self) -> SpeechAt {
        self.now
    }

    /// `behind`: how far the rhythm has fallen behind the text, in ms.
    #[must_use]
    pub fn behind(&self) -> f32 {
        at_least(self.end - self.played, 0.0)
    }

    /// `feed`: the reply so far: a longer copy of the last carries on; anything else is a new reply, begun afresh.
    pub fn feed(&mut self, text: &str) {
        if !text.starts_with(&self.fed[..self.cursor]) {
            *self = Self::default();
        }
        text.clone_into(&mut self.fed);
        // only whole tokens: up to the last space or line break, the rest waits for its end
        let Some((last, space)) = text[self.cursor..].char_indices().rfind(|(_, c)| is_whitespace_char(*c)) else {
            return;
        };
        let to = self.cursor + last + space.len_utf8();
        self.read(&text[self.cursor..to]);
        self.cursor = to;
    }

    /// `advance`: move the rhythm on `ms`.
    pub fn advance(&mut self, ms: f32) {
        if self.end - self.played > LAG {
            self.played = self.end - LAG;
        }
        let hurry = 1.0 + coerce((self.end - self.played) / LAG, 0.0, 1.0) * (HURRY - 1.0);
        self.played += ms * hurry;
        while self.syllables.get(self.at).is_some_and(|s| s.t0 + s.d <= self.played) {
            self.at += 1;
        }
        self.now = match self.syllables.get(self.at) {
            Some(s) if self.played >= s.t0 => s.at(coerce((self.played - s.t0) / s.d, 0.0, 1.0)),
            _ => SILENT,
        };
        // what is spoken is let go of, so a long reply never keeps its whole rhythm
        if self.at > 512 {
            self.syllables.drain(..self.at);
            self.at = 0;
        }
    }

    /// Reads a run of whole tokens into syllables and pauses.
    fn read(&mut self, text: &str) {
        let mut i = 0;
        while let Some(c) = text[i..].chars().next() {
            if c == '\n' {
                self.pause(PAUSE_LINE);
                self.line_start = true;
                self.skipping = false;
                i += 1;
                continue;
            }
            if is_whitespace_char(c) {
                i += c.len_utf8();
                continue;
            }
            // a line that opens or closes a fence, a line inside one, and a table's row are not spoken
            if self.line_start {
                self.line_start = false;
                if text[i..].starts_with("```") {
                    self.fence = !self.fence;
                    self.skipping = true;
                } else if self.fence || c == '|' {
                    self.skipping = true;
                }
            }
            let j = text[i..].find(is_whitespace_char).map_or(text.len(), |n| i + n);
            if !self.skipping {
                self.token(&text[i..j]);
            }
            i = j;
        }
    }

    /// One token: its words spoken, then the pause its punctuation asks for.
    fn token(&mut self, raw: &str) {
        let ticks = raw.matches('`').count();
        let quiet = self.code || ticks > 0 || raw.contains("://") || raw.starts_with("www.");
        if ticks % 2 == 1 {
            self.code = !self.code;
        }
        if quiet {
            return;
        }
        let mut word = String::new();
        for ch in raw.chars() {
            if is_word(ch) || ch == '\'' || ch == '’' {
                word.push(ch);
                continue;
            }
            if !word.is_empty() {
                self.say(&word);
                word.clear();
            }
            match ch {
                ',' | ';' | ':' | '、' | '—' | '–' => self.pause(PAUSE_COMMA),
                '.' | '!' | '?' | '…' | '。' | '！' | '？' => self.pause(PAUSE_STOP),
                _ => {}
            }
        }
        if !word.is_empty() {
            self.say(&word);
        }
    }

    /// A word's syllables, then the small gap between words.
    fn say(&mut self, word: &str) {
        let n = syllables_of(word);
        if n == 0 {
            return;
        }
        for k in 0..n {
            let r1 = dice(self.count, 1);
            let r2 = dice(self.count, 2);
            let r3 = dice(self.count, 3);
            let stress = (k == 0 && (self.phrase_start || n >= 3)) || r3 < 0.12;
            self.phrase_start = false;
            let d = SYLLABLE * (0.85 + 0.3 * r1) * if stress { 1.3 } else { 1.0 };
            let peak = if stress { 0.85 + 0.15 * r2 } else { 0.4 + 0.45 * r2 };
            self.syllables.push(Syllable { t0: self.end, d, peak, stress, close: dice(self.count, 4) < 0.55 });
            self.end += d;
            self.count = self.count.wrapping_add(1);
        }
        self.end += WORD_GAP;
    }

    fn pause(&mut self, ms: f32) {
        self.end += ms;
        self.phrase_start = true;
    }
}

/// `isLetterOrDigit` of a character: one past U+FFFF is two halves, and neither is a letter.
fn is_word(c: char) -> bool {
    u16::try_from(u32::from(c)).is_ok_and(is_letter_or_digit)
}

/// `SILENT`: nothing said: the lips together.
pub const SILENT: SpeechAt = SpeechAt { open: 0.0, stress: false, u: 0.0 };
/// A syllable's length (ms, about five a second).
pub const SYLLABLE: f32 = 160.0;
/// The gap between words.
pub const WORD_GAP: f32 = 30.0;
/// The pause at a comma.
pub const PAUSE_COMMA: f32 = 180.0;
/// At a full stop.
pub const PAUSE_STOP: f32 = 320.0;
/// At a line's end.
pub const PAUSE_LINE: f32 = 260.0;
/// How far behind the text the rhythm may fall (ms).
pub const LAG: f32 = 1500.0;
/// How much faster it plays at that distance.
pub const HURRY: f32 = 1.6;

/// `syllablesOf`: the syllables in `word`: a number is a syllable a two digits (at most four), a kana or kanji one each,
/// else its vowel groups.
#[must_use]
pub fn syllables_of(word: &str) -> i32 {
    if word.is_empty() {
        return 0;
    }
    if word.chars().all(|c| u16::try_from(u32::from(c)).is_ok_and(is_digit)) {
        return i32::try_from(length(word).div_ceil(2)).map_or(4, |n| n.min(4));
    }
    // a small kana (the ゃ of にゃ) belongs to the syllable before it; っ is a beat of its own
    let is_wide =
        |c: &char| matches!(*c, '\u{3040}'..='\u{30FF}' | '\u{4E00}'..='\u{9FFF}') && !SMALL_KANA.contains(*c);
    let wide = word.chars().filter(is_wide).take(6).count();
    if wide > 0 {
        return i32::try_from(wide).unwrap_or(6);
    }
    let w = lowercase(word);
    let mut groups = 0;
    let mut in_vowel = false;
    for ch in w.chars() {
        let v = VOWELS.contains(ch);
        if v && !in_vowel {
            groups += 1;
        }
        in_vowel = v;
    }
    if groups > 1 && w.ends_with('e') && !w.ends_with("le") && !w.ends_with("ee") {
        groups -= 1;
    }
    groups.clamp(1, 6)
}

const SMALL_KANA: &str = "ぁぃぅぇぉゃゅょゎァィゥェォャュョヮ";
const VOWELS: &str = "aeiouyàáâãäåèéêëìíîïòóôõöùúûüýæøœ";

/// A number from 0 to 1 for syllable `n`'s `k`th choice, so the rhythm never depends on time.
fn dice(n: i32, k: i32) -> f32 {
    let a = n.wrapping_mul(4).wrapping_add(k).wrapping_add(0x2F6B);
    narrow(mulberry(a.wrapping_add(0x6D2B_79F5)))
}
