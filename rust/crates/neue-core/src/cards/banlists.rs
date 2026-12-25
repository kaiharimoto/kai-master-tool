//! `core/cards/Banlists.kt`: every Forbidden & Limited list, by date (Phase B §3, `docs/phases/B.md`).
//!
//! Yugipedia keeps each list as a page ("April 2025 Lists (TCG)") whose `{{Limitation list}}` template gives the
//! dates and the cards by name, as written on the list. A list is kept as it was read: the names as Yugipedia wrote
//! them, matched to the pool only when asked ([`LimitationList::matched`]), so a name the pool spells another way is
//! kept and reported, never dropped. A card a list does not name is unlimited on it. Dates are `yyyy-MM-dd`, which
//! compare as text.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use super::wikitext;
use crate::ai::web::html_text;
use crate::deck::ban_source::BanSource;
use crate::kotlin;
use crate::model::card::{BanStatus, Card, CardId, Format};
use crate::search::text_matching::normalize;

/// The pool's name lookup a list's names are matched through.
pub type Lookup<'p> = dyn Fn(&str) -> Option<&'p Card> + 'p;

/// `LimitationList`: one list as it was read.
#[derive(Debug, Clone)]
pub struct LimitationList {
    /// Whose list it is.
    pub region: Format,
    /// The page's title: "April 2025 Lists (TCG)".
    pub title: String,
    /// The first day it was in force.
    pub start: String,
    /// The last day it was in force; none while it still is (or the page does not say).
    pub end: Option<String>,
    /// The pages of the lists before and after it, as the page names them.
    pub prev: Option<String>,
    /// See `prev`.
    pub next: Option<String>,
    /// Names the page leaves out but the lists either side restrict alike, carried over by [`BanlistHistory`] and
    /// said to be inferred, never read. In the order they were carried over, each once.
    pub inferred: Vec<String>,
    /// Every card it names, by the name it was written under, with its status on it, in the page's order.
    statuses: Vec<(String, BanStatus)>,
    /// `statuses` by normalised name, the first of a name's spellings winning; made when first asked.
    by_name: OnceLock<HashMap<String, BanStatus>>,
}

impl LimitationList {
    /// A list of `statuses` in their order, each name once: a name given again keeps its first place and takes the
    /// later status, as a Kotlin map built from pairs does.
    #[must_use]
    pub fn new(
        region: Format,
        title: &str,
        start: &str,
        end: Option<&str>,
        statuses: Vec<(String, BanStatus)>,
    ) -> Self {
        let mut kept: Vec<(String, BanStatus)> = Vec::with_capacity(statuses.len());
        for (name, status) in statuses {
            if let Some(entry) = kept.iter_mut().find(|(n, _)| *n == name) {
                entry.1 = status;
            } else {
                kept.push((name, status));
            }
        }
        Self {
            region,
            title: title.to_string(),
            start: start.to_string(),
            end: end.map(str::to_string),
            prev: None,
            next: None,
            inferred: Vec::new(),
            statuses: kept,
            by_name: OnceLock::new(),
        }
    }

    /// Every card it names, by the name it was written under, with its status on it, in the page's order.
    #[must_use]
    pub fn statuses(&self) -> &[(String, BanStatus)] {
        &self.statuses
    }

    fn by_name(&self) -> &HashMap<String, BanStatus> {
        self.by_name.get_or_init(|| {
            let mut out = HashMap::with_capacity(self.statuses.len() * 2);
            for (name, status) in &self.statuses {
                out.entry(normalize(name)).or_insert(*status);
            }
            out
        })
    }

    /// `statusOf(name)`: the status of the card written `name` on this list; unlimited when it is not named.
    #[must_use]
    pub fn status_of(&self, name: &str) -> BanStatus {
        self.by_name().get(&normalize(name)).copied().unwrap_or(BanStatus::Unlimited)
    }

    /// `statusOf(card)`: by its name alone. [`LimitationList::matched`] reaches names the pool spells another way.
    #[must_use]
    pub fn status_of_card(&self, card: &Card) -> BanStatus {
        self.status_of(&card.name)
    }

    /// `names`: whether `name` is on the list at all (an unlimited entry counts: it came off it).
    #[must_use]
    pub fn names(&self, name: &str) -> bool {
        self.by_name().contains_key(&normalize(name))
    }

    /// `at`: the cards at `status`, in the page's order.
    #[must_use]
    pub fn at(&self, status: BanStatus) -> Vec<&str> {
        self.statuses.iter().filter(|(_, s)| *s == status).map(|(name, _)| name.as_str()).collect()
    }

    /// `inForce`: whether the list was in force on `date`. A list with no end is read as still in force.
    #[must_use]
    pub fn in_force(&self, date: &str) -> bool {
        kotlin::compare(&self.start, date) != Ordering::Greater
            && self.end.as_deref().is_none_or(|end| kotlin::compare(date, end) != Ordering::Greater)
    }

    /// `match`: its names matched to the pool by `lookup`.
    #[must_use]
    pub fn matched(&self, lookup: &Lookup<'_>) -> BanlistMatch {
        let mut by_card: Vec<(CardId, BanStatus)> = Vec::new();
        let mut unmatched = Vec::new();
        for (name, status) in &self.statuses {
            match lookup(name) {
                None => unmatched.push(name.clone()),
                Some(card) if !by_card.iter().any(|(id, _)| *id == card.id) => by_card.push((card.id, *status)),
                Some(_) => {}
            }
        }
        BanlistMatch { list: self.clone(), by_card, unmatched }
    }

    /// This list with `gaps` carried over from the lists either side.
    fn filled(&self, gaps: &[(String, BanStatus)]) -> Self {
        let mut statuses = self.statuses.clone();
        statuses.extend(gaps.iter().cloned());
        let mut out = Self::new(self.region, &self.title, &self.start, self.end.as_deref(), statuses);
        out.prev.clone_from(&self.prev);
        out.next.clone_from(&self.next);
        out.inferred.clone_from(&self.inferred);
        for (name, _) in gaps {
            if !out.inferred.contains(name) {
                out.inferred.push(name.clone());
            }
        }
        out
    }
}

/// `BanlistMatch`: a list's names matched to the pool, a [`BanSource`] for the validator. A card is found by any of
/// its printings, then by its name; `unmatched` are the names that reached no card, kept and reported.
#[derive(Debug, Clone)]
pub struct BanlistMatch {
    /// The list matched.
    pub list: LimitationList,
    /// Each card a name reached, with the status of the first name to reach it.
    pub by_card: Vec<(CardId, BanStatus)>,
    /// The names that reached no card, in the list's order.
    pub unmatched: Vec<String>,
}

impl BanSource for BanlistMatch {
    fn status_of(&self, card: &Card) -> BanStatus {
        card.passcodes()
            .iter()
            .find_map(|code| self.by_card.iter().find(|(id, _)| id == code).map(|(_, status)| *status))
            .unwrap_or_else(|| self.list.status_of(&card.name))
    }

    fn label(&self) -> Option<&str> {
        Some(&self.list.title)
    }
}

/// `BanChange`: what moved for one card between two lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanChange {
    /// The card, as either list wrote it.
    pub name: String,
    /// Its status before.
    pub before: BanStatus,
    /// Its status after.
    pub after: BanStatus,
}

/// `ListChanges`: every card that moved between `from` and `to`, most restricted first, then by name.
#[derive(Debug, Clone)]
pub struct ListChanges {
    /// The list moved from.
    pub from: LimitationList,
    /// The list moved to.
    pub to: LimitationList,
    /// What moved.
    pub changes: Vec<BanChange>,
}

/// `BanSpell`: one stretch of a card's history, `status` from `from` until `until` (exclusive; none while it holds).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanSpell {
    /// Its status through the stretch.
    pub status: BanStatus,
    /// The first day.
    pub from: String,
    /// The day it ended; none while it holds.
    pub until: Option<String>,
    /// The lists it held on, by title.
    pub lists: Vec<String>,
}

/// `BanlistHistory`: one region's lists, oldest first, each with the gaps in its page filled.
#[derive(Debug, Clone)]
pub struct BanlistHistory {
    /// Whose lists.
    pub region: Format,
    lists: Vec<LimitationList>,
}

/// `Reached`: each of a history's lists with its names resolved to the ids they reach, a list's once and only when a card
/// asks for it. Good for one history and one lookup: whoever keeps one drops it when either is another.
#[derive(Debug, Clone, Default)]
pub struct Reached(RefCell<HashMap<usize, HashMap<CardId, BanStatus>>>);

impl BanlistHistory {
    /// `region`'s lists of `lists`, oldest first (by start, then title). A title read twice is kept once, the later
    /// read winning in the earlier's place.
    #[must_use]
    pub fn new(region: Format, lists: &[LimitationList]) -> Self {
        let mut kept: Vec<LimitationList> = Vec::new();
        for list in lists.iter().filter(|list| list.region == region) {
            if let Some(place) = kept.iter_mut().find(|k| k.title == list.title) {
                *place = list.clone();
            } else {
                kept.push(list.clone());
            }
        }
        kept.sort_by(|a, b| kotlin::compare(&a.start, &b.start).then_with(|| kotlin::compare(&a.title, &b.title)));
        Self { region, lists: repaired(&kept) }
    }

    /// The lists, oldest first.
    #[must_use]
    pub fn lists(&self) -> &[LimitationList] {
        &self.lists
    }

    /// `isEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lists.is_empty()
    }

    /// `latest`: the newest list there is.
    #[must_use]
    pub fn latest(&self) -> Option<&LimitationList> {
        self.lists.last()
    }

    fn index_as_of(&self, date: &str) -> Option<usize> {
        self.lists.iter().rposition(|list| kotlin::compare(&list.start, date) != Ordering::Greater)
    }

    /// `asOf`: the list in force on `date`, the latest that started on or before it; none before the first.
    #[must_use]
    pub fn as_of(&self, date: &str) -> Option<&LimitationList> {
        self.index_as_of(date).and_then(|i| self.lists.get(i))
    }

    /// `named`: the list titled `title`, trimmed and in any case.
    #[must_use]
    pub fn named(&self, title: &str) -> Option<&LimitationList> {
        let title = kotlin::trim(title);
        self.lists.iter().find(|list| kotlin::equals_ignore_case(&list.title, title))
    }

    /// `changes(from, to)`: what changed between the lists in force on two days; none when either has none.
    #[must_use]
    pub fn changes(&self, from: &str, to: &str) -> Option<ListChanges> {
        Some(changes(self.as_of(from)?, self.as_of(to)?))
    }

    /// `statusOf(name, date)`: the status of the card written `name` on `date`; none when no list was in force.
    #[must_use]
    pub fn status_of(&self, name: &str, date: &str) -> Option<BanStatus> {
        self.as_of(date).map(|list| list.status_of(name))
    }

    /// `statusOf(card, date, lookup)`: through `lookup` where given; none when no list was in force.
    #[must_use]
    pub fn status_of_card(&self, card: &Card, date: &str, lookup: Option<&Lookup<'_>>) -> Option<BanStatus> {
        let i = self.index_as_of(date)?;
        Some(match lookup {
            None => self.lists.get(i)?.status_of_card(card),
            Some(lookup) => {
                let list = self.lists.get(i)?;
                if list.names(&card.name) {
                    list.status_of(&card.name)
                } else {
                    self.reached(i, card, lookup, &Reached::default()).unwrap_or(BanStatus::Unlimited)
                }
            }
        })
    }

    /// `historyOf(name)`: the card written `name` through every list, from the first that names it, a stretch at each
    /// status. Empty when no list ever named it.
    #[must_use]
    pub fn history_of(&self, name: &str) -> Vec<BanSpell> {
        self.spells(|list, _| (list.status_of(name), list.names(name)))
    }

    /// `historyOf(card, lookup)`: with `lookup`, names the pool resolves to the card count too, each list's resolved once
    /// in the [`Reached`] beside it.
    #[must_use]
    pub fn history_of_card(&self, card: &Card, lookup: Option<(&Lookup<'_>, &Reached)>) -> Vec<BanSpell> {
        self.spells(|list, i| match lookup {
            None => (list.status_of_card(card), list.names(&card.name)),
            Some(_) if list.names(&card.name) => (list.status_of(&card.name), true),
            Some((lookup, resolved)) => {
                let reached = self.reached(i, card, lookup, resolved);
                (reached.unwrap_or(BanStatus::Unlimited), reached.is_some())
            }
        })
    }

    fn spells(&self, read: impl Fn(&LimitationList, usize) -> (BanStatus, bool)) -> Vec<BanSpell> {
        let Some(first) = self.lists.iter().enumerate().position(|(i, list)| read(list, i).1) else {
            return Vec::new();
        };
        let mut out: Vec<BanSpell> = Vec::new();
        for (i, list) in self.lists.iter().enumerate().skip(first) {
            let status = read(list, i).0;
            match out.last_mut() {
                Some(last) if last.status == status => last.lists.push(list.title.clone()),
                last => {
                    if let Some(last) = last {
                        last.until = Some(list.start.clone());
                    }
                    out.push(BanSpell {
                        status,
                        from: list.start.clone(),
                        until: None,
                        lists: vec![list.title.clone()],
                    });
                }
            }
        }
        out
    }

    /// The status list `i` gives `card` through `lookup` where one of its names reaches it: each resolved card's own id and
    /// its printings', with the status of the first name in the list's order to reach each.
    fn reached(&self, i: usize, card: &Card, lookup: &Lookup<'_>, resolved: &Reached) -> Option<BanStatus> {
        if let Some(list) = resolved.0.borrow().get(&i) {
            return list.get(&card.id).copied();
        }
        let mut out = HashMap::new();
        for (name, status) in self.lists.get(i).map(LimitationList::statuses).unwrap_or_default() {
            let Some(card) = lookup(name) else { continue };
            out.entry(card.id).or_insert(*status);
            for code in card.passcodes() {
                out.entry(code).or_insert(*status);
            }
        }
        let status = out.get(&card.id).copied();
        resolved.0.borrow_mut().insert(i, out);
        status
    }
}

/// Each list with the gaps in its page filled: a card restricted alike on the lists before and after, and not named
/// on this one at all, kept at that status here and said to be inferred. The first and the newest are never filled.
fn repaired(sorted: &[LimitationList]) -> Vec<LimitationList> {
    sorted
        .iter()
        .enumerate()
        .map(|(i, list)| {
            let (Some(before), Some(after)) = (i.checked_sub(1).and_then(|b| sorted.get(b)), sorted.get(i + 1)) else {
                return list.clone();
            };
            let gaps: Vec<(String, BanStatus)> = before
                .statuses()
                .iter()
                .filter(|(name, status)| {
                    *status != BanStatus::Unlimited
                        && !list.names(name)
                        && after.names(name)
                        && after.status_of(name) == *status
                })
                .cloned()
                .collect();
            if gaps.is_empty() { list.clone() } else { list.filled(&gaps) }
        })
        .collect()
}

/// `BanlistHistory.changes(from, to)`: every name either list carries whose status differs, most restricted after
/// first, then by name in lower case.
#[must_use]
pub fn changes(from: &LimitationList, to: &LimitationList) -> ListChanges {
    let mut names: Vec<(String, &str)> = Vec::new();
    for (name, _) in to.statuses().iter().chain(from.statuses()) {
        let key = normalize(name);
        if !names.iter().any(|(k, _)| *k == key) {
            names.push((key, name));
        }
    }
    let mut moved: Vec<BanChange> = names
        .iter()
        .filter_map(|(_, name)| {
            let (before, after) = (from.status_of(name), to.status_of(name));
            (before != after).then(|| BanChange { name: (*name).to_string(), before, after })
        })
        .collect();
    moved.sort_by(|a, b| {
        a.after
            .max_copies()
            .cmp(&b.after.max_copies())
            .then_with(|| kotlin::compare(&kotlin::lowercase(&a.name), &kotlin::lowercase(&b.name)))
    });
    ListChanges { from: from.clone(), to: to.clone(), changes: moved }
}

/// `LimitationParser.Outcome`: a page read, the list or why not.
#[derive(Debug, Clone)]
pub struct Outcome {
    /// The list read.
    pub list: Option<LimitationList>,
    /// Why there is none.
    pub problem: Option<String>,
}

impl Outcome {
    fn problem(problem: String) -> Self {
        Self { list: None, problem: Some(problem) }
    }
}

/// The sections of a list, by the field that opens each.
const SECTIONS: [(&str, BanStatus); 7] = [
    ("forbidden", BanStatus::Forbidden),
    ("banned", BanStatus::Forbidden),
    ("limited", BanStatus::Limited),
    ("semi_limited", BanStatus::SemiLimited),
    ("semilimited", BanStatus::SemiLimited),
    ("unlimited", BanStatus::Unlimited),
    // Cards that came off the list: unlimited on it, and named, so their history shows the step.
    ("no_longer_on_list", BanStatus::Unlimited),
];

/// `^\|\s*([A-Za-z][A-Za-z0-9 _-]*?)\s*=(.*)$` matched whole on a trimmed line: the field's name and its value.
fn field(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix('|')?.trim_start_matches(wikitext::is_space);
    let (name, value) = rest.split_once('=')?;
    let name = name.trim_end_matches(wikitext::is_space);
    let mut chars = name.chars();
    let starts = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
    let rest_fits = chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-'));
    // `.` stops at a line terminator, and `$` then ends no whole-line match.
    let one_line = !value.contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}']);
    (starts && rest_fits && one_line).then_some((name, value))
}

/// A field's name as the parser keys it: lower case, each run of spaces and `-` one `_`.
fn key(raw: &str) -> String {
    let mut out = String::new();
    let mut run = false;
    for c in kotlin::trim(raw).chars() {
        if wikitext::is_space(c) || c == '-' {
            if !run {
                out.push('_');
            }
            run = true;
        } else {
            out.push(c.to_ascii_lowercase());
            run = false;
        }
    }
    out
}

/// Markup off a field's value.
fn clean(value: &str) -> String {
    let s = wikitext::untagged(&wikitext::unlinked(&wikitext::without_notes(value)));
    kotlin::trim(&html_text::decode(&s)).to_string()
}

/// `LimitationParser.name`: one name off a list line, before its `//` note, markup and any `|` annotation dropped;
/// none for nothing.
fn list_name(line: &str) -> Option<String> {
    let before_note = line.split_once("//").map_or(line, |(before, _)| before);
    let s = wikitext::unlinked(&wikitext::without_notes(before_note));
    let s = s.split_once('|').map_or(s.as_str(), |(before, _)| before);
    let decoded = html_text::decode(&wikitext::untagged(s));
    let name = kotlin::trim(kotlin::trim(&decoded).trim_start_matches(['*', '#', ':', ';']));
    (!name.is_empty()).then(|| name.to_string())
}

/// `LimitationParser.read`: `title`'s page read, forgivingly; `region` is the category it came from, for a page that
/// does not say its medium. A page it cannot read is a problem, never an error.
#[must_use]
pub fn read(title: &str, wikitext: &str, region: Option<Format>) -> Outcome {
    let Some(open) = wikitext::template(wikitext) else {
        return Outcome::problem(format!("{title} has no {{{{Limitation list}}}} on it."));
    };
    let mut fields: Vec<(String, String)> = Vec::new();
    let mut statuses: Vec<(String, BanStatus)> = Vec::new();
    let mut named: HashSet<String> = HashSet::new();
    let mut add = |name: String, status: BanStatus| {
        if named.insert(name.clone()) {
            statuses.push((name, status));
        }
    };
    let mut section: Option<BanStatus> = None;
    for raw in kotlin::lines(&wikitext[open..]) {
        let line = kotlin::trim(raw);
        if line.starts_with("}}") {
            break;
        }
        if line.is_empty() {
            continue;
        }
        if let Some((raw_key, value)) = field(line) {
            let key = key(raw_key);
            let value = kotlin::trim(value);
            section = SECTIONS.iter().find(|(k, _)| *k == key).map(|(_, status)| *status);
            match section {
                None => match fields.iter_mut().find(|(k, _)| *k == key) {
                    Some(entry) => entry.1 = value.to_string(),
                    None => fields.push((key, value.to_string())),
                },
                // A name written on the field's own line.
                Some(status) if !value.is_empty() => {
                    if let Some(name) = list_name(value) {
                        add(name, status);
                    }
                }
                Some(_) => {}
            }
            continue;
        }
        if let (Some(status), Some(name)) = (section, list_name(line)) {
            add(name, status);
        }
    }
    let field = |key: &str| fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    let medium = field("medium").map(|m| clean(m).to_ascii_uppercase());
    // Upper case, Kotlin's full one, makes `TCG` or `OCG` only out of those ASCII letters.
    let region = match medium.as_deref() {
        Some("TCG") => Format::Tcg,
        Some("OCG") => Format::Ocg,
        _ if title.contains("(TCG)") => Format::Tcg,
        _ if title.contains("(OCG)") => Format::Ocg,
        _ => match region {
            Some(region) => region,
            None => return Outcome::problem(format!("{title} does not say whether it is the TCG's or the OCG's.")),
        },
    };
    let Some(start) =
        field("start_date").and_then(date).or_else(|| field("start").and_then(date)).or_else(|| from_title(title))
    else {
        let given = field("start_date").unwrap_or_default();
        return Outcome::problem(format!("{title} has no start date the app can read (\u{201c}{given}\u{201d})."));
    };
    let end = field("end_date").and_then(date).or_else(|| field("end").and_then(date));
    if statuses.is_empty() {
        return Outcome::problem(format!("{title} names no cards."));
    }
    let end = end.filter(|end| kotlin::compare(end, &start) != Ordering::Less);
    let mut list = LimitationList::new(region, title, &start, end.as_deref(), statuses);
    let link = |key: &str| field(key).map(clean).filter(|v| !kotlin::is_blank(v));
    list.prev = link("prev");
    list.next = link("next");
    Outcome { list: Some(list), problem: None }
}

/// `LimitationParser.parse`: the list on `title`'s page, or none ([`read`] says why).
#[must_use]
pub fn parse(title: &str, wikitext: &str, region: Option<Format>) -> Option<LimitationList> {
    read(title, wikitext, region).list
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// A month's number from a word: its name, or three letters or more of it, in any case.
///
/// Kotlin lowers the word fully; only ASCII can then spell a month, and the one other letter that lowers to ASCII,
/// the Kelvin sign, is in no month's name, so ASCII lower case answers the same.
fn month(word: &str) -> Option<u32> {
    let w = word.to_ascii_lowercase();
    if kotlin::length(&w) < 3 {
        return None;
    }
    MONTHS.iter().position(|m| *m == w || m.starts_with(&w)).and_then(|i| u32::try_from(i + 1).ok())
}

/// `yyyy-MM-dd`, or none for a month or day out of range. The year is written as it is, however long.
fn iso(year: i32, month: i32, day: i32) -> Option<String> {
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then(|| format!("{year}-{month:02}-{day:02}"))
}

/// `(\d{4})-(\d{1,2})-(\d{1,2})` matched whole, ASCII digits only.
fn iso_parts(v: &str) -> Option<(&str, &str, &str)> {
    let mut parts = v.splitn(3, '-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    let digits = |s: &str, lengths: std::ops::RangeInclusive<usize>| {
        lengths.contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
    };
    (digits(y, 4..=4) && digits(m, 1..=2) && digits(d, 1..=2)).then_some((y, m, d))
}

/// `LimitationParser.date`: a date as a wiki writes it ("April 7, 2025", "7 April 2025", "2025-04-07",
/// "Apr. 7 2025") as `yyyy-MM-dd`; a month and year alone is its first day. None for anything else.
#[must_use]
pub fn date(value: &str) -> Option<String> {
    let v = clean(value);
    if v.is_empty() {
        return None;
    }
    if let Some((y, m, d)) = iso_parts(&v) {
        return iso(kotlin::to_int_or_null(y)?, kotlin::to_int_or_null(m)?, kotlin::to_int_or_null(d)?);
    }
    let spaced = v.replace([',', '.'], " ");
    let words: Vec<&str> = spaced.split(wikitext::is_space).filter(|w| !w.is_empty()).collect();
    let month = words.iter().find_map(|w| month(w))?;
    let numbers: Vec<i32> = words
        .iter()
        .filter_map(|w| kotlin::to_int_or_null(w.trim_end_matches(['s', 't', 'n', 'd', 'r', 'h'])))
        .collect();
    let year = *numbers.iter().find(|n| (1990..=2200).contains(*n))?;
    let day = numbers.iter().copied().find(|n| (1..=31).contains(n) && *n != year).unwrap_or(1);
    iso(year, i32::try_from(month).ok()?, day)
}

/// `([A-Za-z]+)\s+(\d{4})\s+Lists`: its first match, the word and the year.
fn title_parts(title: &str) -> Option<(&str, &str)> {
    title.char_indices().find_map(|(at, _)| {
        let rest = &title[at..];
        let word = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_alphabetic()).len();
        let after_word = rest[word..].trim_start_matches(wikitext::is_space);
        if word == 0 || after_word.len() == rest.len() - word {
            return None;
        }
        let year = after_word.get(..4).filter(|y| y.bytes().all(|b| b.is_ascii_digit()))?;
        let after_year = &after_word[4..];
        let lists = after_year.trim_start_matches(wikitext::is_space);
        (lists.len() < after_year.len() && lists.starts_with("Lists")).then_some((&rest[..word], year))
    })
}

/// `LimitationParser.fromTitle`: "April 2025 Lists (TCG)" as the first of April 2025, for a page with no start date.
#[must_use]
pub fn from_title(title: &str) -> Option<String> {
    let (word, year) = title_parts(title)?;
    iso(kotlin::to_int_or_null(year)?, i32::try_from(month(word)?).ok()?, 1)
}
