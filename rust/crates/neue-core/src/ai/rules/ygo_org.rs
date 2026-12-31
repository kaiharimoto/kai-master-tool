//! `core/ai/rules/YgoOrg.kt`: Konami's own OCG documentation as `YGOrganization`'s card database gives it, the FAQ notes on a
//! card and the Q&A entries, with their English. The strongest source of rulings there is, with the caveat that it is the
//! OCG's ([`CAVEAT`], with every answer). The addresses to ask and the JSON they answer with, read; the fetching is the
//! caller's. A shape a reader does not expect is an error in words.
//!
//! Parity lane: `ai-rules`.

use std::sync::LazyLock;

use crate::json::{self, Element, Object};
use crate::kotlin::{self, regex::Regex};

/// `YgoOrg.BASE`.
pub const BASE: &str = "https://db.ygoresources.com";
/// `YgoOrg.NOT_TCG`: where it says what its database is, and is not, for the TCG.
pub const NOT_TCG: &str = "https://db.ygorganization.com/about/not_tcg";
/// `YgoOrg.ATTRIBUTION`.
pub const ATTRIBUTION: &str = "Source: YGOrganization's card database (db.ygoresources.com) — Konami's OCG FAQ and \
     Q&A, translated into English by YGOrganization.";
/// `YgoOrg.CAVEAT`: on every answer from here, in our own words.
pub const CAVEAT: &str = "These are Konami's OCG (Japanese) rulings, translated by YGOrganization. TCG rulings usually \
     match, but they can differ: where a TCG ruling (Konami's TCG rulings, or the TCG section on Yugipedia) disagrees, \
     the TCG one stands for TCG play. Say which game a ruling comes from, and name any exception marked here (\"TCG \
     caveat\"). An unmarked entry is not a promise that the TCG agrees (https://db.ygorganization.com/about/not_tcg). \
     At an event the head judge has the final word.";
/// `YgoOrg.INDEX_URL`.
pub const INDEX_URL: &str = "https://db.ygoresources.com/data/idx/card/name/en";
/// `YgoOrg.MAX_QAS`: at most this many Q&As are read for one question.
pub const MAX_QAS: i32 = 8;

const NBSP: char = '\u{A0}';

/// `cardUrl(id)`.
#[must_use]
pub fn card_url(id: i32) -> String {
    format!("{BASE}/data/card/{id}")
}

/// `qaUrl(id)`.
#[must_use]
pub fn qa_url(id: i32) -> String {
    format!("{BASE}/data/qa/{id}")
}

/// `cardPage(id)`: the page a person reads.
#[must_use]
pub fn card_page(id: i32) -> String {
    format!("{BASE}/card#{id}")
}

/// `qaPage(id)`.
#[must_use]
pub fn qa_page(id: i32) -> String {
    format!("{BASE}/qa#{id}")
}

/// `YgoOrg.Index`: the English name index, both ways. A card can have several names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Index {
    by_name: Vec<(String, Vec<i32>)>,
}

impl Index {
    /// `size`.
    #[must_use]
    pub fn size(&self) -> usize {
        self.by_name.len()
    }

    /// `id(name)`: looked up exactly, then ignoring case and spacing, then by its letters and digits alone.
    #[must_use]
    pub fn id(&self, name: &str) -> Option<i32> {
        let n = kotlin::trim(name);
        let first = |key: &dyn Fn(&str) -> String, wanted: &str| {
            let found = self.by_name.iter().find(|(name, _)| !wanted.is_empty() && key(name) == wanted);
            found.and_then(|(_, ids)| ids.first().copied())
        };
        self.by_name
            .iter()
            .find(|(name, _)| name == n)
            .and_then(|(_, ids)| ids.first().copied())
            .or_else(|| first(&fold, &fold(n)))
            .or_else(|| first(&letters, &letters(n)))
    }

    /// `names(id)`: every name the index gives `id`, in the index's order.
    #[must_use]
    pub fn names(&self, id: i32) -> Vec<String> {
        let of = |(name, ids): &(String, Vec<i32>)| {
            let n = ids.iter().filter(|i| **i == id).count();
            std::iter::repeat_n(name.clone(), n).collect::<Vec<_>>()
        };
        self.by_name.iter().flat_map(of).collect()
    }

    /// `name(id, prefer)`: the first name `prefer` knows (the app's own card names), else the first.
    #[must_use]
    pub fn name(&self, id: i32, prefer: impl Fn(&str) -> bool) -> Option<String> {
        let all: Vec<String> = self.names(id).iter().map(|n| n.replace(NBSP, " ")).collect();
        all.iter().find(|n| prefer(n)).or(all.first()).cloned()
    }
}

fn fold(s: &str) -> String {
    let s = s.replace(NBSP, " ");
    let s = kotlin::trim(&s);
    let bare = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(s);
    kotlin::lowercase(bare).split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

fn letters(s: &str) -> String {
    let mut unit = [0; 2];
    kotlin::lowercase(s)
        .chars()
        .filter(|c| matches!(c.encode_utf16(&mut unit), [one] if kotlin::is_letter_or_digit(*one)))
        .collect()
}

/// `index(json)`.
///
/// # Errors
///
/// When the answer is not JSON, or holds no card, said in words.
pub fn index(json: &str) -> Result<Index, String> {
    let root = root(json, "name index")?;
    let ids = |e: &Element| match e {
        Element::Array(ids) => ids.iter().filter_map(Element::int_or_null).collect(),
        _ => Vec::new(),
    };
    let by_name: Vec<(String, Vec<i32>)> =
        root.entries().map(|(name, e)| (name.to_string(), ids(e))).filter(|(_, ids)| !ids.is_empty()).collect();
    if by_name.is_empty() {
        return Err("YGOrganization's name index came back without any cards.".to_string());
    }
    Ok(Index { by_name })
}

/// `YgoOrg.Note`: one FAQ note, English, or Konami's Japanese where it is not translated yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// `text`.
    pub text: String,
    /// `translated`.
    pub translated: bool,
    /// `tcg`: `YGOrganization`'s warning that it may not hold in the TCG.
    pub tcg: Option<String>,
}

/// `YgoOrg.Section`: the notes on one part of the card's text; no label for the card as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// `label`.
    pub label: Option<String>,
    /// `notes`.
    pub notes: Vec<Note>,
}

/// `YgoOrg.Card`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// `id`: Konami's, not a passcode.
    pub id: i32,
    /// `name`.
    pub name: Option<String>,
    /// `sections`.
    pub sections: Vec<Section>,
    /// `faqDate`: Konami's.
    pub faq_date: Option<String>,
    /// `translatedDate`.
    pub translated_date: Option<String>,
    /// `outdatedNotes`: older English notes no longer in Konami's database, left out as the site leaves them out.
    pub outdated_notes: usize,
    /// `qaIds`.
    pub qa_ids: Vec<i32>,
}

/// `card(json)`.
///
/// # Errors
///
/// When the answer is not JSON, or names no card, said in words.
pub fn card(json: &str) -> Result<Card, String> {
    let root = root(json, "card")?;
    let id = int(&root, "cardId").ok_or("YGOrganization's card answer has no card id.")?;
    let data = object(&root, "cardData");
    let name = data.and_then(|d| object(d, "en").or_else(|| object(d, "ja"))).and_then(|d| text_of(d, "name"));
    let faq = object(&root, "faqData");
    let mut outdated = 0;
    let mut sections = Vec::new();
    for (key, pendulum) in [("entries", false), ("pendEntries", true)] {
        let Some(entries) = faq.and_then(|f| object(f, key)) else { continue };
        let mut effects: Vec<i32> = entries.keys().filter_map(kotlin::to_int_or_null).collect();
        effects.sort_unstable();
        for effect in effects {
            sections.extend(section(entries.get(&effect.to_string()), effect, pendulum, &mut outdated));
        }
    }
    let meta = faq.and_then(|f| object(f, "meta"));
    let dated = |of: &str| meta.and_then(|m| object(m, of)).and_then(|m| text_of(m, "date")).map(str::to_string);
    Ok(Card {
        id,
        name: name.map(str::to_string),
        sections,
        faq_date: dated("ja"),
        translated_date: dated("en"),
        outdated_notes: outdated,
        qa_ids: ints(root.get("qaIndex")),
    })
}

/// The notes on one effect; none when none is left.
fn section(entries: Option<&Element>, effect: i32, pendulum: bool, outdated: &mut usize) -> Option<Section> {
    let Some(Element::Array(list)) = entries else { return None };
    let list: Vec<&Object> = list.iter().filter_map(Element::as_object).collect();
    let first = list.first()?;
    let mut rest = &list[..];
    let mut label = match (pendulum, effect != 0) {
        (true, true) => Some(format!("About the Pendulum Effect's {} part:", numeral(effect))),
        (true, false) => Some("About the Pendulum Effect:".to_string()),
        (false, true) => Some(format!("About the effect's {} part:", numeral(effect))),
        (false, false) => None,
    };
    if effect != 0 && is_label(text_of(first, "ja")) {
        label = text_of(first, "en").or_else(|| text_of(first, "ja")).map(str::to_string);
        rest = &list[1..];
    }
    let mut notes = Vec::new();
    for e in rest {
        // No Japanese: a note Konami's database no longer has. The site shows it only to its editors.
        let Some(ja) = text_of(e, "ja") else {
            *outdated += 1;
            continue;
        };
        let en = text_of(e, "en");
        let warning = object(e, "note").filter(|n| text_of(n, "type") == Some("invalid_tcg"));
        notes.push(Note {
            text: en.unwrap_or(ja).to_string(),
            translated: en.is_some(),
            tcg: warning.map(|n| text_of(n, "body").unwrap_or_default().to_string()),
        });
    }
    (!notes.is_empty()).then_some(Section { label, notes })
}

/// `【①の効果について】`: a section's own heading, as the site reads it.
fn is_label(ja: Option<&str>) -> bool {
    ja.is_some_and(|ja| (ja.starts_with('【') && ja.ends_with('】')) || (ja.starts_with("【『") && ja.contains("』】")))
}

fn numeral(n: i32) -> String {
    let circled = u32::try_from(n).ok().filter(|n| (1..=20).contains(n)).and_then(|n| char::from_u32(0x245F + n));
    circled.map_or_else(|| format!("#{n}"), String::from)
}

/// `YgoOrg.Status`: where a Q&A's English stands against Konami's, in the site's own terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// `CONFIRMED`.
    Confirmed,
    /// `UNCONFIRMABLE`.
    Unconfirmable,
    /// `OUTDATED`.
    Outdated,
    /// `UNTRANSLATED`.
    Untranslated,
    /// `RETRACTED`.
    Retracted,
    /// `UNKNOWN`.
    Unknown,
}

impl Status {
    /// `Status.of(raw)`.
    #[must_use]
    pub fn of(raw: Option<&str>) -> Self {
        match raw {
            Some("confirmed") => Self::Confirmed,
            Some("unconfirmable") => Self::Unconfirmable,
            Some("outdated") => Self::Outdated,
            Some("zombie") => Self::Retracted,
            Some("untranslated") => Self::Untranslated,
            _ => Self::Unknown,
        }
    }

    /// `word`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Confirmed => "up to date",
            Self::Unconfirmable => "unconfirmable",
            Self::Outdated => "outdated",
            Self::Untranslated => "untranslated",
            Self::Retracted => "retracted",
            Self::Unknown => "not stated",
        }
    }

    /// `meaning`.
    #[must_use]
    pub fn meaning(self) -> &'static str {
        match self {
            Self::Confirmed => "the English matches Konami's current entry",
            Self::Unconfirmable => {
                "a legacy translation with no record of its source; Konami's entry may have changed since"
            }
            Self::Outdated => "Konami edited the entry after it was translated, so Konami's Japanese is given instead",
            Self::Untranslated => "no English yet, so Konami's Japanese is given",
            Self::Retracted => "Konami deleted the entry",
            Self::Unknown => "the translation's status is not given",
        }
    }

    /// `shown`: whether the entry may be read as a ruling at all.
    #[must_use]
    pub fn shown(self) -> bool {
        self != Self::Retracted
    }
}

/// `YgoOrg.Qa`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Qa {
    /// `id`.
    pub id: i32,
    /// `cards`.
    pub cards: Vec<i32>,
    /// `question`.
    pub question: String,
    /// `answer`.
    pub answer: String,
    /// `date`: Konami's, its last update.
    pub date: Option<String>,
    /// `status`.
    pub status: Status,
    /// `translated`: English, or Konami's Japanese.
    pub translated: bool,
    /// `tcg`: warnings that this may not hold in the TCG.
    pub tcg: Vec<String>,
    /// `precedent`: what it is a precedent for.
    pub precedent: Vec<String>,
}

/// `qa(json)`.
///
/// # Errors
///
/// When the answer is not JSON, or holds no Q&A, id, question or answer, said in words.
pub fn qa(json: &str) -> Result<Qa, String> {
    let root = root(json, "Q&A")?;
    let data = object(&root, "qaData").ok_or("YGOrganization's Q&A answer has no Q&A in it.")?;
    let (en, ja) = (object(data, "en"), object(data, "ja"));
    let id = en.and_then(|e| int(e, "id")).or_else(|| ja.and_then(|j| int(j, "id")));
    let id = id.ok_or("YGOrganization's Q&A answer has no id.")?;
    let status = en.map_or(Status::Untranslated, |e| Status::of(text_of(e, "translationStatus")));
    // The site's own choice: an outdated or retracted English is not shown; Konami's Japanese stands in.
    let english =
        en.filter(|e| !matches!(status, Status::Outdated | Status::Retracted) && text_of(e, "answer").is_some());
    let shown = english.or(ja);
    let question = shown.and_then(|t| text_of(t, "question").or_else(|| text_of(t, "title")));
    let answer = shown.and_then(|t| text_of(t, "answer"));
    if (question.is_none() || answer.is_none()) && status != Status::Retracted {
        return Err(format!("YGOrganization's Q&A {id} has no question or answer."));
    }
    let dated = |of: Option<&Object>, key: &str| {
        of.and_then(|o| object(o, key)).and_then(|s| text_of(s, "date")).map(str::to_string)
    };
    let notes = object(&root, "notes");
    let bodies = |key: &str| match notes.and_then(|n| n.get(key)) {
        Some(Element::Array(all)) => {
            all.iter().filter_map(|e| text_of(e.as_object()?, "body")).map(str::to_string).collect()
        }
        _ => Vec::new(),
    };
    Ok(Qa {
        id,
        cards: ints(root.get("cards")),
        question: question.unwrap_or_default().to_string(),
        answer: answer.unwrap_or_default().to_string(),
        date: dated(ja, "thisSrc").or_else(|| dated(en, "tlSrc")).or_else(|| dated(en, "thisSrc")),
        status,
        translated: english.is_some(),
        tcg: bodies("invalid_tcg"),
        precedent: bodies("precedent"),
    })
}

/// `pick(qaIds, with, max)`: which of a card's Q&As to read: the newest first, only those shared with `with`'s when
/// given, at most `max`.
#[must_use]
pub fn pick(qa_ids: &[i32], with: Option<&[i32]>, max: i32) -> Vec<i32> {
    let mut out = crate::ai::distinct(qa_ids.iter().filter(|id| with.is_none_or(|w| w.contains(id))));
    out.sort_unstable_by(|a, b| b.cmp(a));
    out.into_iter().copied().take(usize::try_from(max).unwrap_or(0)).collect()
}

static REF: LazyLock<Regex> = LazyLock::new(|| Regex::new("<<(\\d+)>>", false));

/// What names a card by Konami's id.
pub type Naming<'a> = &'a dyn Fn(i32) -> Option<String>;

/// `names(text, name)`: `text` with every `<<id>>` replaced by the card's name, or `card #id` where it has none.
#[must_use]
pub fn names(text: &str, name: Naming<'_>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut last = 0;
    for m in REF.find_all(text) {
        out.extend(&chars[last..m.start]);
        let id = m.group(1);
        out += &kotlin::to_int_or_null(id).and_then(name).unwrap_or_else(|| format!("card #{id}"));
        last = m.end;
    }
    out.extend(&chars[last..]);
    out
}

/// `dateWords(date)`: what a date says, where the site knows it does not mean what it says.
#[must_use]
pub fn date_words(date: Option<&str>) -> String {
    match date {
        None => "date not given",
        Some("2017-03-24") => {
            "from before Master Rule 4 (April 2017; the date Konami gives is a placeholder) — check it against today's \
             rules"
        }
        Some("2022-12-30") => "dated 2022-12-30, which Konami stamped on old entries by mistake: likely older",
        Some(date) => date,
    }
    .to_string()
}

/// `text(card, qas, total, name, with)`: the FAQ notes and the Q&As in words for Ai; `total` is how many Q&As the card
/// has (or shares with `with`), of which `qas` were read. A retracted one is counted, not shown.
#[must_use]
pub fn text(card: &Card, qas: &[Qa], total: usize, name: Naming<'_>, with: Option<&str>) -> String {
    let mut out = String::new();
    let title = card.name.clone().or_else(|| name(card.id)).unwrap_or_else(|| format!("card #{}", card.id));
    out += &format!("Konami's OCG documentation for “{title}” — {}\n", card_page(card.id));
    faq(card, name, &mut out);
    if card.outdated_notes > 0 {
        out += &format!("({} older notes no longer in Konami's database left out)\n", card.outdated_notes);
    }
    let mut shown: Vec<&Qa> = qas.iter().filter(|q| q.status.shown()).collect();
    let date = |q: &Qa| q.date.clone().unwrap_or_default();
    shown.sort_by(|a, b| kotlin::compare(&date(b), &date(a)).then_with(|| b.id.cmp(&a.id)));
    let gone = qas.len() - shown.len();
    let scope = with.map(|w| format!(" shared with “{w}”")).unwrap_or_default();
    if total == 0 {
        out += &format!("\nQ&A{scope}: none.\n");
    } else {
        let rest = if total > qas.len() { " (the rest not read)" } else { "" };
        out += &format!("\nQ&A{scope}: {} of {total}, newest first{rest}:\n", shown.len());
    }
    for q in shown {
        out += &format!("\nQ&A #{} — Konami {}; translation {}", q.id, date_words(q.date.as_deref()), q.status.word());
        if q.status != Status::Confirmed {
            out += &format!(" ({})", q.status.meaning());
        }
        out += &format!(" — {}\n", qa_page(q.id));
        out += &format!("Q: {}\n", kotlin::trim(&names(&q.question, name)));
        out += &format!("A: {}\n", kotlin::trim(&names(&q.answer, name)));
        for p in &q.precedent {
            out += &format!("  Precedent for: {}\n", names(p, name));
        }
        for t in &q.tcg {
            out += &format!("  TCG caveat (YGOrganization): {}\n", names(t, name));
        }
    }
    if gone > 0 {
        out += &format!("({gone} retracted by Konami, left out)\n");
    }
    kotlin::trim_end(&out).to_string()
}

/// Said where a card has none.
pub(crate) const NO_NOTES: &str = "FAQ notes: none.";

fn faq(card: &Card, name: Naming<'_>, out: &mut String) {
    if card.sections.is_empty() {
        *out += &format!("{NO_NOTES}\n");
        return;
    }
    let updated = card.faq_date.as_ref().map(|d| format!("Konami's FAQ updated {d}"));
    let translated = card.translated_date.as_ref().map(|d| format!("translated {d}"));
    let dates: Vec<String> = updated.into_iter().chain(translated).collect();
    let dates = if dates.is_empty() { String::new() } else { format!(" ({})", dates.join(", ")) };
    *out += &format!("FAQ notes{dates}:\n");
    for s in &card.sections {
        if let Some(label) = &s.label {
            *out += &format!("{}\n", names(label, name));
        }
        for n in &s.notes {
            let from = if n.translated { "" } else { "[untranslated, Konami's Japanese] " };
            *out += &format!("- {from}{}\n", names(&n.text, name));
            if let Some(tcg) = &n.tcg {
                let said = names(tcg, name);
                let said = if kotlin::is_blank(&said) { "may not apply in the TCG" } else { &said };
                *out += &format!("  TCG caveat (YGOrganization): {said}\n");
            }
        }
    }
}

fn root(json: &str, what: &str) -> Result<Object, String> {
    match json::parse_strict(json) {
        Ok(Element::Object(o)) => Ok(o),
        _ => Err(format!("YGOrganization's {what} answer was not the JSON expected.")),
    }
}

fn object<'a>(o: &'a Object, key: &str) -> Option<&'a Object> {
    o.get(key).and_then(Element::as_object)
}

fn text_of<'a>(o: &'a Object, key: &str) -> Option<&'a str> {
    match o.get(key) {
        Some(Element::Primitive { content, is_string: true }) => Some(content),
        _ => None,
    }
}

fn int(o: &Object, key: &str) -> Option<i32> {
    o.get(key).and_then(Element::int_or_null)
}

fn ints(e: Option<&Element>) -> Vec<i32> {
    match e {
        Some(Element::Array(all)) => all.iter().filter_map(Element::int_or_null).collect(),
        _ => Vec::new(),
    }
}
