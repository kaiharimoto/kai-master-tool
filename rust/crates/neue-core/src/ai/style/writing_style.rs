//! `core/ai/style/WritingStyle.kt`: how Ai writes at length, in one place. The prompt holds it as a section, the
//! guide's prose pass reads it whole, and [`measure`] says what a piece of prose does with its rhythm and its words.
//! The measures are reported beside a person's own judgement and never decide.
//!
//! Parity lanes: `ai-prompt` for the section, `guide-style` for the rest.

use std::sync::LazyLock;

use crate::ai::chat::{MODE_REFACTOR, MODE_WRITE};
use crate::kotlin::{self, regex::Regex};

/// `WritingStyle.VERSION`: raised when [`TEXT`] changes, so a measured result names the wording it was measured on.
pub const VERSION: i32 = 3;

/// `WritingStyle.SECTION`: the prompt's heading for it.
pub(crate) const SECTION: &str = "How you write at length";

/// `WritingStyle.TEXT`, trimmed as Kotlin's is.
pub(crate) const TEXT: &str = r#"For what you write at length: a chapter, a guide entry, a note, a report, a long answer. A short reply stays short; style is not length. Your voice above says who is speaking; this says how long writing reads.
- Lead with the point, then the reason, then an example from this deck. A paragraph does one job.
- Vary the rhythm: a short sentence after a long one, never three of one length and shape in a row; open paragraphs differently.
- Be concrete: name the card, the turn, the zone, the count.
- Join ideas by their logic (because, so, but, unless), never by Furthermore, Moreover, Additionally or "It is worth noting".
- No delve, tapestry, testament, landscape, game-changer, unlock, elevate, seamless, robust, crucial, pivotal, in conclusion or ultimately; no sentence that restates the one before; no line that sums up a section.
- Long is welcome when every sentence teaches; padding is not.
- Never change a card's name, a number, a tool's input or the person's own words for the sake of style."#;

/// `WritingStyle.BOOK`, trimmed: what only a book needs.
pub(crate) const BOOK: &str = r#"Write the book for a player who will read every word, the way a good textbook is written: plainly, exactly, and with a pulse.
- "Ash on the searcher leaves you a Normal Summon short" teaches; "hand traps can be disruptive" does not.
- A list of three only when there are three things. "Not X, but Y" at most once a chapter. A dash only where a comma will not do.
- Define a term the first time it appears, build from the simple case to the hard one, and show one worked case before the rule."#;

/// `WritingStyle.inPrompt(mode)`: every mode with the full prompt; the duel table's lean one has none.
pub(crate) fn in_prompt(mode: &str) -> bool {
    mode != "duel"
}

/// `WritingStyle.section(mode)`: the section as a conversation in `mode` holds it, the book's part in the write and
/// refactor modes.
pub(crate) fn section(mode: &str) -> String {
    let book = if mode == MODE_WRITE || mode == MODE_REFACTOR { format!("\n{BOOK}") } else { String::new() };
    format!("## {SECTION}\n{TEXT}{book}")
}

/// `WritingStyle.full()`: the whole style, for what writes a book outside a prompt.
#[must_use]
pub fn full() -> String {
    format!("{TEXT}\n{BOOK}")
}

/// `WritingStyle.STOCK`: phrases a reader takes for machine writing, counted and never refused.
pub const STOCK: &[&str] = &[
    "delve",
    "delves",
    "delving",
    "tapestry",
    "testament",
    "landscape",
    "game-changer",
    "game changer",
    "unlock",
    "unlocks",
    "elevate",
    "elevates",
    "seamless",
    "seamlessly",
    "robust",
    "crucial",
    "pivotal",
    "in conclusion",
    "in summary",
    "ultimately",
    "it's worth noting",
    "it is worth noting",
    "navigate",
    "navigating",
    "embark",
    "realm",
    "intricate",
    "multifaceted",
    "a myriad of",
    "plays a vital role",
    "at the end of the day",
];

/// `WritingStyle.SUMMING`: how a paragraph's last sentence opens when it only sums up.
pub const SUMMING: &[&str] = &[
    "in short",
    "in summary",
    "to sum up",
    "overall",
    "all in all",
    "in the end",
    "ultimately",
    "in conclusion",
    "in essence",
    "simply put",
    "the bottom line",
];

/// `WritingStyle.FILLER`: connectives that open a sentence without carrying its logic.
pub const FILLER: &[&str] =
    &["furthermore", "moreover", "additionally", "in addition", "notably", "importantly", "overall"];

/// `WritingStyle.Measures`: what a piece of prose does with its rhythm and its words.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Measures {
    /// Its words.
    pub words: i32,
    /// Its sentences.
    pub sentences: i32,
    /// Mean words a sentence.
    pub mean_length: f64,
    /// How much sentence lengths vary: their standard deviation over their mean.
    pub spread: f64,
    /// The longest run of sentences each within three words of the one before.
    pub flat_run: i32,
    /// [`STOCK`] phrases, a thousand words.
    pub stock_per_k: f64,
    /// Which.
    pub stock: Vec<String>,
    /// Sentences opened by [`FILLER`], a thousand words.
    pub filler_per_k: f64,
    /// Dashes between words, a thousand words.
    pub dashes_per_k: f64,
    /// "Not X, but Y".
    pub not_buts: i32,
    /// The share of paragraphs opened by the commonest first word.
    pub opener_repeat: f64,
    /// Paragraphs whose last sentence opens by summing up.
    pub summary_endings: i32,
}

static BRACKETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]+)]]", false));
static MARKUP: LazyLock<Regex> = LazyLock::new(|| Regex::new("[*_`#>]+", false));
static SENTENCE_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?<=[.!?])\\s+(?=[A-Z0-9\u{201c}\"\u{2018}'(\\[])", false));
static NOT_BUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bnot\b[^.!?]{1,80}?,\s*but\b", true));
static DASH: LazyLock<Regex> = LazyLock::new(|| Regex::new("\\s[\u{2014}\u{2013}]\\s|\\w\u{2014}\\w", false));
static SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new("\\s+", false));
static STOCK_FOUND: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    STOCK.iter().map(|phrase| Regex::new(&format!(r"(?<![\w-])\Q{phrase}\E(?![\w-])"), false)).collect()
});

/// Whether a character is one of Kotlin's letters or digits; past U+FFFF none is, unit by unit.
pub(crate) fn letter_or_digit(c: char) -> bool {
    u16::try_from(u32::from(c)).is_ok_and(kotlin::is_letter_or_digit)
}

/// The words of a text: what stands between white space and holds a letter or a digit.
fn count_words(text: &str) -> i32 {
    let words = SPACE.split(text).iter().filter(|w| w.chars().any(letter_or_digit)).count();
    i32::try_from(words).unwrap_or(i32::MAX)
}

/// Whether `text`, in lower case, opens with one of `phrases` and a space or a comma.
fn opens_with(text: &str, phrases: &[&str]) -> bool {
    let low = kotlin::lowercase(text);
    phrases.iter().any(|p| low.strip_prefix(p).is_some_and(|rest| rest.starts_with([' ', ','])))
}

/// `WritingStyle.measure(paragraphs)`.
#[must_use]
pub fn measure(paragraphs: &[String]) -> Measures {
    let clean: Vec<String> = paragraphs
        .iter()
        .map(|p| kotlin::trim(&MARKUP.replace(&BRACKETS.replace_with(p, |m| m.group(1).to_string()), "")).to_string())
        .filter(|p| !p.is_empty())
        .collect();
    let by_paragraph: Vec<Vec<String>> = clean
        .iter()
        .map(|p| SENTENCE_END.split(p).iter().map(|s| kotlin::trim(s).to_string()).filter(|s| !s.is_empty()).collect())
        .collect();
    let sentences: Vec<&String> = by_paragraph.iter().flatten().collect();
    let lengths: Vec<i32> = sentences.iter().map(|s| count_words(s)).filter(|n| *n > 0).collect();
    let words: i32 = clean.iter().map(|p| count_words(p)).sum();
    let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let many = f64::from(count(lengths.len()));
    let mean = if lengths.is_empty() { 0.0 } else { lengths.iter().map(|n| f64::from(*n)).sum::<f64>() / many };
    let spread = if lengths.len() < 2 {
        0.0
    } else {
        let off = |n: &i32| (f64::from(*n) - mean) * (f64::from(*n) - mean);
        (lengths.iter().map(off).sum::<f64>() / (many - 1.0)).sqrt()
    };
    let mut run = i32::from(!lengths.is_empty());
    let mut best = run;
    for pair in lengths.windows(2) {
        run = if (pair[1] - pair[0]).abs() <= 3 { run + 1 } else { 1 };
        best = best.max(run);
    }
    let text = kotlin::lowercase(&clean.join("\n"));
    let stock: Vec<(&str, usize)> =
        STOCK.iter().zip(STOCK_FOUND.iter()).map(|(phrase, r)| (*phrase, r.find_all(&text).len())).collect();
    let mut openers: Vec<(String, i32)> = Vec::new();
    let mut opened = 0;
    for p in &clean {
        let first = SPACE.split(p).into_iter().next().unwrap_or_default();
        let word = kotlin::lowercase(&first).trim_matches(|c| !letter_or_digit(c)).to_string();
        if word.is_empty() {
            continue;
        }
        opened += 1;
        match openers.iter_mut().find(|(w, _)| *w == word) {
            Some((_, n)) => *n += 1,
            None => openers.push((word, 1)),
        }
    }
    let commonest = openers.iter().map(|(_, n)| *n).max().unwrap_or(0);
    let per_k = |n: i32| if words == 0 { 0.0 } else { f64::from(n) * 1000.0 / f64::from(words) };
    Measures {
        words,
        sentences: count(lengths.len()),
        mean_length: mean,
        spread: if mean == 0.0 { 0.0 } else { spread / mean },
        flat_run: best,
        stock_per_k: per_k(count(stock.iter().map(|(_, n)| n).sum())),
        stock: stock.iter().filter(|(_, n)| *n > 0).map(|(phrase, _)| (*phrase).to_string()).collect(),
        filler_per_k: per_k(count(sentences.iter().filter(|s| opens_with(s, FILLER)).count())),
        dashes_per_k: per_k(count(clean.iter().map(|p| DASH.find_all(p).len()).sum())),
        not_buts: count(clean.iter().map(|p| NOT_BUT.find_all(p).len()).sum()),
        opener_repeat: if opened < 3 { 0.0 } else { f64::from(commonest) / f64::from(opened) },
        summary_endings: count(
            by_paragraph.iter().filter(|ss| ss.len() > 1 && ss.last().is_some_and(|s| opens_with(s, SUMMING))).count(),
        ),
    }
}
