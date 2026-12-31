//! The person's words found where nothing stands between one word and the next, as in Japanese, Chinese or Thai (LATER 69): by their letters,
//! in their order, and as much of them as three words are elsewhere.

/// How much has to stand as they said it: a word is two, a letter of a script without spaces one, and a run of katakana, which is how such a
/// script writes a name, a word.
const ENOUGH: usize = 6;

/// Whether `c` is of a script that is written without spaces.
fn unspaced(c: char) -> bool {
    matches!(u32::from(c),
        0x0e00..=0x0eff | 0x1000..=0x109f | 0x1780..=0x17ff | 0x3040..=0x30ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0xff66..=0xff9f)
}

fn katakana(c: char) -> bool {
    matches!(u32::from(c), 0x30a0..=0x30ff | 0xff66..=0xff9f)
}

/// The words of `norm`, a text as `playbook_search::norm` leaves it, with each letter of such a script by itself, but for katakana, which
/// stands in runs.
fn apart(norm: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in norm.split(' ').filter(|w| !w.is_empty()) {
        let mut run = String::new();
        for c in word.chars() {
            let alone = unspaced(c) && !katakana(c);
            if alone || run.chars().next().is_some_and(|first| katakana(first) != katakana(c)) {
                out.extend((!run.is_empty()).then(|| std::mem::take(&mut run)));
            }
            if alone {
                out.push(c.to_string());
            } else {
                run.push(c);
            }
        }
        out.extend((!run.is_empty()).then_some(run));
    }
    out
}

/// Whether `words` stand in `said`, both as `playbook_search::norm` leaves them, and are enough to be known by. Never for words that have none of
/// such a script: those are found whole, by the spaces round them.
pub(super) fn by_letters(words: &str, said: &str) -> bool {
    let words = apart(words);
    let letter = |w: &String| w.chars().all(|c| unspaced(c) && !katakana(c));
    let letters = words.iter().filter(|w| letter(w)).count();
    words.iter().any(|w| w.chars().all(unspaced))
        && letters + 2 * (words.len() - letters) >= ENOUGH
        && apart(said).windows(words.len()).any(|there| there == words)
}
