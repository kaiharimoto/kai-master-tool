//! `core/ai/playbook/PlaybookEdits.kt`: how the playbook is written, one entry at a time or many at once, each checked
//! before it is kept. An entry that says less than a player could use is refused with what it lacks, and the same entry
//! twice with the one it repeats.
//!
//! An edit to what a run proved lets the run go, and a run on another version of the deck reads as none
//! ([`unprove_stale`]).
//!
//! Parity lane: `ai-playbook`.

use crate::ai::brain::brain_items::said_by_person;
use crate::ai::evidence::evidence::PERSON;
use crate::ai::web::one_line;
use crate::ai::{distinct, distinct_by, take};
use crate::kotlin;

use super::playbook::{Confidence, Going, Kind, Play, Playbook, Source, Step, line_print};
use super::{playbook_ids, playbook_search, spoken};

/// `PlaybookEdits.Draft`: an entry as written, every field optional.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    /// `kind`.
    pub kind: Option<Kind>,
    /// `title`.
    pub title: Option<String>,
    /// `body`.
    pub body: Option<String>,
    /// `cards`.
    pub cards: Option<Vec<String>>,
    /// `needs`.
    pub needs: Option<Vec<String>>,
    /// `steps`.
    pub steps: Option<Vec<Step>>,
    /// `endBoard`.
    pub end_board: Option<String>,
    /// `through`.
    pub through: Option<Vec<String>>,
    /// `weakTo`.
    pub weak_to: Option<Vec<String>>,
    /// `situation`.
    pub situation: Option<String>,
    /// `choice`.
    pub choice: Option<String>,
    /// `why`.
    pub why: Option<String>,
    /// `against`.
    pub against: Option<String>,
    /// `going`.
    pub going: Option<Going>,
    /// `sources`.
    pub sources: Option<Vec<Source>>,
    /// `confidence`.
    pub confidence: Option<Confidence>,
    /// `againstId`: set by the app.
    pub against_id: Option<String>,
}

/// `PlaybookEdits.UNSAID`: said of an entry added with no word on how sure it is.
pub const UNSAID: &str = "no confidence given: kept as inferred. Say stated where the author or the person says it, shown where a replay shows it.";

/// `PlaybookEdits.ACCOUNT`: what a source Ai calls the person's reads as where nothing they said holds it: Ai's own claim of what
/// was said.
pub const ACCOUNT: &str = "Ai's account of the person";

/// `PlaybookEdits.fromPerson(d, said, kept)`: the draft with "the person" as a source only where `said`, what they said, holds the
/// words (B1398): the source's note, or a whole sentence of the entry, as they said it. Any other is Ai's account of them, and an
/// entry that rests on nothing else is inferred. A source of `kept`, the entry's own before, stands as it was.
///
/// `is_card`: whether words, as [`playbook_search::norm`] leaves them, are a card's name and nothing more. That they named a card says nothing of it.
#[must_use]
pub fn from_person(
    d: &Draft,
    said: &[String],
    kept: &[Source],
    is_card: &dyn Fn(&str) -> bool,
) -> (Draft, Option<String>) {
    let lower = |reference: &str| kotlin::lowercase(kotlin::trim(reference));
    let heard: Vec<String> = said.iter().map(|s| format!(" {} ", playbook_search::norm(s))).collect();
    let theirs_are = |words: &str| {
        let words = playbook_search::norm(words);
        let whole = || heard.iter().any(|said| said.contains(&format!(" {words} ")));
        let theirs =
            words.split(' ').count() >= 3 && whole() || heard.iter().any(|said| spoken::by_letters(&words, said));
        theirs && !is_card(&words)
    };
    let fields = [&d.title, &d.body, &d.situation, &d.choice, &d.why, &d.end_board];
    let whole = fields
        .into_iter()
        .flatten()
        .flat_map(|text| text.split(['.', '!', '?', '\n', '\u{3002}', '\u{ff01}', '\u{ff1f}']))
        .any(theirs_are);
    let mut out = d.clone();
    let mut claimed = false;
    for s in out.sources.iter_mut().flatten() {
        let theirs = whole || theirs_are(&s.note) || kept.iter().any(|k| lower(&k.ref_) == lower(&s.ref_));
        if said_by_person(&s.ref_) && !theirs {
            let rest: String = kotlin::trim(&s.ref_).chars().skip(PERSON.chars().count()).collect();
            s.ref_ = format!("{ACCOUNT}{rest}");
            claimed = true;
        }
    }
    if !claimed {
        return (out, None);
    }
    let alone = kept.is_empty() && out.sources.iter().flatten().all(|s| s.ref_.starts_with(ACCOUNT));
    if alone {
        out.confidence = Some(Confidence::Inferred);
    }
    let sure = if alone { ", inferred" } else { "" };
    let words = format!(
        "\u{201c}the person\u{201d} is a source only where their words are found: this is kept as your account of them{sure}. Put what they said, word for word, in the source's note."
    );
    (out, Some(words))
}

/// `PlaybookEdits.Outcome`.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// The playbook after.
    pub book: Playbook,
    /// What was done, a line each.
    pub said: Vec<String>,
    /// The entries changed.
    pub changed: Vec<String>,
}

impl Outcome {
    /// `message`.
    #[must_use]
    pub fn message(&self) -> String {
        self.said.join("\n")
    }

    fn refused(book: &Playbook, why: String) -> Self {
        Self { book: book.clone(), said: vec![why], changed: Vec::new() }
    }
}

/// `BODY_CAP`: the most one entry's body may hold, in UTF-16 units.
pub const BODY_CAP: usize = 20_000;
/// `FIELD_CAP`: the most one field may hold.
pub const FIELD_CAP: usize = 4_000;
/// `STEPS_CAP`: the most steps a line may have.
pub const STEPS_CAP: usize = 60;

/// `PlaybookEdits.fromModel(d)`: `d` as the model may write it, a verified kept as inferred, and what was said of it.
#[must_use]
pub fn from_model(d: &Draft) -> (Draft, Option<String>) {
    if d.confidence == Some(Confidence::Verified) {
        (
            Draft { confidence: Some(Confidence::Inferred), ..d.clone() },
            Some(
                "confidence “verified” is the app's to give, once a tool has run the entry: kept as inferred (stated, \
                 shown or inferred are yours)."
                    .to_string(),
            ),
        )
    } else {
        (d.clone(), None)
    }
}

/// `PlaybookEdits.overflow(d)`: the fields of `d` longer than they may be, in words; empty when nothing is cut.
#[must_use]
pub fn overflow(d: &Draft) -> String {
    let past = |field: &Option<String>, cap: usize| {
        field.as_ref().is_some_and(|text| kotlin::length(kotlin::trim(text)) > cap)
    };
    let long: Vec<&str> = [
        ("body", past(&d.body, BODY_CAP)),
        ("title", past(&d.title, FIELD_CAP)),
        ("end_board", past(&d.end_board, FIELD_CAP)),
        ("situation", past(&d.situation, FIELD_CAP)),
        ("choice", past(&d.choice, FIELD_CAP)),
        ("why", past(&d.why, FIELD_CAP)),
        ("against", past(&d.against, FIELD_CAP)),
    ]
    .into_iter()
    .filter_map(|(name, long)| long.then_some(name))
    .collect();
    if long.is_empty() {
        String::new()
    } else {
        format!(
            " (cut: {} past {FIELD_CAP} characters, body past {BODY_CAP} — say the rest in a second entry, or tighten it)",
            long.join(", ")
        )
    }
}

/// `PlaybookEdits.add(book, drafts, now, sourced)`: `drafts` added to `book`, each kept or refused with why. `sourced`:
/// an entry must say where it was learned.
#[must_use]
pub fn add(book: &Playbook, drafts: &[Draft], now: i64, sourced: bool) -> Outcome {
    let mut out = Outcome { book: book.clone(), said: Vec::new(), changed: Vec::new() };
    for (i, d) in drafts.iter().enumerate() {
        let mut play = build(d, now);
        let why = refusal(&play, sourced);
        let twin = (!kotlin::is_blank(&play.title))
            .then(|| out.book.entries.iter().find(|e| e.kind == play.kind && same(&e.title, &play.title)))
            .flatten();
        let named = take(&play.title, 60);
        let line = same_line(&out.book, &play).map(|e| (e.id.clone(), take(&e.title, 60)));
        if let Some(why) = why {
            out.said.push(format!("Entry {} (“{named}”) not kept: {why}", i + 1));
        } else if let Some(twin) = twin {
            let id = &twin.id;
            out.said
                .push(format!("Entry {} (“{named}”) is already {id}: update {id} instead, adding your source.", i + 1));
        } else if let Some((id, title)) = line {
            out.said.push(format!(
                "Entry {} (“{named}”) is the very line {id} (“{title}”) under another title: update {id} instead, adding what is new.",
                i + 1
            ));
        } else {
            let id = playbook_ids::of(&play, out.book.next);
            out.said.push(format!("Kept {id}: {}{}", take(&play.title, 80), overflow(d)));
            play.id.clone_from(&id);
            out.book.entries.push(play);
            out.book.next = out.book.next.wrapping_add(1);
            out.changed.push(id);
        }
    }
    out
}

/// The entry of `book` that is the very line `play` is: its needs, steps, end board and turn, whatever either is called and says beside them.
#[must_use]
pub fn same_line<'a>(book: &'a Playbook, play: &Play) -> Option<&'a Play> {
    let print = (play.kind == Kind::Line && !play.steps.is_empty()).then(|| line_print(play))?;
    book.entries.iter().find(|e| e.kind == Kind::Line && line_print(e) == print)
}

/// A field given, trimmed and cut, or the one there was.
fn field(given: Option<&String>, cap: usize, old: &str) -> String {
    given.map_or_else(|| old.to_string(), |text| take(kotlin::trim(text), cap))
}

/// A field that stands in the head of an entry: on one line, whoever wrote it.
fn head(given: Option<&String>, old: &str) -> String {
    let given = given.map(|text| one_line::joined(text));
    field(given.as_ref(), FIELD_CAP, old)
}

/// `PlaybookEdits.update(book, id, draft, now, sourced)`: entry `id` with `draft`'s fields in place of its own, sources
/// always added to, the result checked as an add is. An edit to what a run proved lets the run go.
#[must_use]
pub fn update(book: &Playbook, id: &str, draft: &Draft, now: i64, sourced: bool) -> Outcome {
    let Some(old) = book.entry(id) else {
        return Outcome::refused(book, format!("No entry {id}: playbook_search finds them."));
    };
    let mut kept = Play {
        id: old.id.clone(),
        kind: draft.kind.unwrap_or(old.kind),
        title: head(draft.title.as_ref(), &old.title),
        body: field(draft.body.as_ref(), BODY_CAP, &old.body),
        cards: draft.cards.as_ref().map_or_else(|| old.cards.clone(), |c| names(c)),
        needs: draft.needs.as_ref().map_or_else(|| old.needs.clone(), |n| names(n)),
        steps: draft.steps.as_ref().map_or_else(|| old.steps.clone(), |s| steps(s)),
        end_board: field(draft.end_board.as_ref(), FIELD_CAP, &old.end_board),
        through: draft.through.as_ref().map_or_else(|| old.through.clone(), |t| lines(t)),
        weak_to: draft.weak_to.as_ref().map_or_else(|| old.weak_to.clone(), |w| lines(w)),
        situation: field(draft.situation.as_ref(), FIELD_CAP, &old.situation),
        choice: field(draft.choice.as_ref(), FIELD_CAP, &old.choice),
        why: field(draft.why.as_ref(), FIELD_CAP, &old.why),
        against: head(draft.against.as_ref(), &old.against),
        against_id: draft.against_id.as_ref().map_or_else(|| old.against_id.clone(), |a| kotlin::trim(a).to_string()),
        going: draft.going.unwrap_or(old.going),
        sources: by_ref(old.sources.iter().cloned().chain(sources(draft.sources.as_deref().unwrap_or_default()))),
        confidence: draft.confidence.map_or(old.confidence, |c| stronger(old.confidence, c)),
        updated_at: now,
        check: old.check.clone(),
    };
    if let Some(why) = refusal(&kept, sourced) {
        return Outcome::refused(book, format!("{} not updated: {why}", old.id));
    }
    // One that was the same already may be mended in its words.
    if let Some(e) = same_line(book, &kept).filter(|_| line_print(&kept) != line_print(old)) {
        let (id, title) = (&e.id, take(&e.title, 60));
        let why = format!(
            "{} not updated: it would be the very line {id} (“{title}”) is. Update {id} instead, or merge them.",
            old.id
        );
        return Outcome::refused(book, why);
    }
    // A run proves what it ran: an edit to the needs, steps, end board or going leaves the entry unproven.
    let rerun = kept.check.is_some() && line_print(&kept) != line_print(old);
    if rerun {
        kept.check = None;
    }
    let unproven =
        if rerun { " Its steps changed, so the run that proved it no longer does: check it again." } else { "" };
    let n = kept.sources.len();
    let said = format!(
        "Updated {}: {} ({n} source{}){}{unproven}",
        old.id,
        take(&kept.title, 80),
        if n == 1 { "" } else { "s" },
        overflow(draft)
    );
    Outcome { book: book.with(&kept), said: vec![said], changed: vec![old.id.clone()] }
}

fn by_ref(list: impl IntoIterator<Item = Source>) -> Vec<Source> {
    distinct_by(list, |s| kotlin::lowercase(&s.ref_))
}

/// `PlaybookEdits.merge(book, keep, fold, now)`: `fold` folded into `keep`: a field `keep` lacks is taken from them, and
/// whatever else they said is kept in its body under "Also (was id)". Entries of different kinds are never folded.
///
/// They are compared by the entries they are, not as they were typed: `" line-1"` is `line-1`, which is never folded into
/// itself.
#[must_use]
pub fn merge(book: &Playbook, keep: &str, fold: &[String], now: i64) -> Outcome {
    let Some(k) = book.entry(keep) else { return Outcome::refused(book, format!("No entry {keep}.")) };
    let mut others: Vec<&Play> = Vec::new();
    for id in fold {
        match book.entry(id) {
            Some(play) if play.id == k.id => {}
            Some(play) => others.push(play),
            None => return Outcome::refused(book, format!("No entry {id}.")),
        }
    }
    if others.is_empty() {
        return Outcome::refused(book, format!("Name the entries to fold into {keep}."));
    }
    if let Some(o) = others.iter().find(|o| o.kind != k.kind) {
        return Outcome::refused(
            book,
            format!(
                "{} is a {} and {} a {}: only entries of one kind are folded together. Link them in their words instead.",
                o.id,
                o.kind.word(),
                k.id,
                k.kind.word()
            ),
        );
    }
    let pick = |own: &str, of: fn(&Play) -> &String| {
        if kotlin::is_blank(own) {
            others.iter().map(|o| of(o)).find(|text| !kotlin::is_blank(text)).cloned().unwrap_or_default()
        } else {
            own.to_string()
        }
    };
    let filled = Play {
        situation: pick(&k.situation, |p| &p.situation),
        choice: pick(&k.choice, |p| &p.choice),
        why: pick(&k.why, |p| &p.why),
        end_board: pick(&k.end_board, |p| &p.end_board),
        against: pick(&k.against, |p| &p.against),
        against_id: pick(&k.against_id, |p| &p.against_id),
        steps: if k.steps.is_empty() {
            others.iter().find(|o| !o.steps.is_empty()).map(|o| o.steps.clone()).unwrap_or_default()
        } else {
            k.steps.clone()
        },
        needs: together(&k.needs, &others, |p| &p.needs, kotlin::lowercase),
        ..k.clone()
    };
    // What each folded entry said that the kept one does not already say, whole.
    let written = playbook_search::render(&filled, false);
    let already: Vec<&str> = kotlin::lines(&written).into_iter().map(kotlin::trim).collect();
    let mut words: Vec<String> = vec![k.body.clone()];
    for o in &others {
        let bare = Play { sources: Vec::new(), cards: Vec::new(), ..(*o).clone() };
        let rendered = playbook_search::render(&bare, false);
        let said: Vec<&str> = kotlin::lines(&rendered)
            .into_iter()
            .skip(1)
            .filter(|line| !kotlin::is_blank(line) && !already.contains(&kotlin::trim(line)))
            .collect();
        if !said.is_empty() {
            words.push(format!("Also (was {}, “{}”):\n{}", o.id, take(&o.title, 80), said.join("\n")));
        }
    }
    let whole = words.into_iter().filter(|w| !kotlin::is_blank(w)).collect::<Vec<_>>().join("\n\n");
    let whole_length = kotlin::length(&whole);
    let mut merged = Play {
        body: take(&whole, BODY_CAP),
        cards: together(&k.cards, &others, |p| &p.cards, kotlin::lowercase),
        through: together(&k.through, &others, |p| &p.through, str::to_string),
        weak_to: together(&k.weak_to, &others, |p| &p.weak_to, str::to_string),
        sources: by_ref(k.sources.iter().chain(others.iter().flat_map(|o| &o.sources)).cloned()),
        confidence: others.iter().fold(k.confidence, |c, o| stronger(c, o.confidence)),
        updated_at: now,
        ..filled
    };
    // Only the kept entry's own run, and only while it still proves what the merge leaves.
    if line_print(&merged) != line_print(k) {
        merged.check = None;
    }
    let gone = distinct(others.iter().map(|o| o.id.clone()));
    let said = format!(
        "Folded {} into {} ({} sources).{}",
        gone.join(", "),
        k.id,
        merged.sources.len(),
        if whole_length > BODY_CAP {
            format!(" Its body is past {BODY_CAP} characters and was cut: tighten it with an update.")
        } else {
            String::new()
        }
    );
    let entries = book
        .entries
        .iter()
        .filter(|e| !gone.contains(&e.id))
        .map(|e| if e.id == k.id { merged.clone() } else { e.clone() })
        .collect();
    let changed = std::iter::once(k.id.clone()).chain(gone).collect();
    Outcome { book: Playbook { entries, ..book.clone() }, said: vec![said], changed }
}

/// `keep`'s list and every folded entry's after it, each once by `key`.
fn together(own: &[String], others: &[&Play], of: fn(&Play) -> &Vec<String>, key: fn(&str) -> String) -> Vec<String> {
    distinct_by(own.iter().chain(others.iter().flat_map(|o| of(o))).cloned(), |text| key(text))
}

/// `PlaybookEdits.unproveStale(book, prints)`: `book` with every run made on another version of the deck let go: a check
/// whose deck print is none of `prints`.
#[must_use]
pub fn unprove_stale(book: &Playbook, prints: &[String]) -> Playbook {
    if prints.is_empty() {
        return book.clone();
    }
    let stale = |e: &Play| e.check.as_ref().is_some_and(|c| !kotlin::is_blank(&c.deck) && !prints.contains(&c.deck));
    let entries =
        book.entries.iter().map(|e| if stale(e) { Play { check: None, ..e.clone() } } else { e.clone() }).collect();
    Playbook { entries, ..book.clone() }
}

/// `PlaybookEdits.remove(book, id)`.
#[must_use]
pub fn remove(book: &Playbook, id: &str) -> Outcome {
    let Some(p) = book.entry(id) else { return Outcome::refused(book, format!("No entry {id}.")) };
    let entries = book.entries.iter().filter(|e| e.id != p.id).cloned().collect();
    Outcome {
        book: Playbook { entries, ..book.clone() },
        said: vec![format!("Removed {}: {}", p.id, take(&p.title, 80))],
        changed: vec![p.id.clone()],
    }
}

/// `PlaybookEdits.refusal(play, sourced)`: what `play` lacks to be kept, or none.
#[must_use]
pub fn refusal(play: &Play, sourced: bool) -> Option<&'static str> {
    let line = play.kind == Kind::Line;
    if kotlin::is_blank(&play.title) {
        Some("it needs a title.")
    } else if sourced && play.sources.is_empty() {
        Some("say where it was learned (sources: a chapter's section, a replay's game and turn).")
    } else if line && play.steps.len() < 2 {
        Some("a line is its steps, at least two, card by card.")
    } else if line && play.needs.is_empty() {
        Some("a line names the cards the hand needs to start it (needs).")
    } else if line && kotlin::is_blank(&play.end_board) {
        Some("a line says the board it ends on (end_board).")
    } else if play.kind == Kind::Decision
        && [&play.situation, &play.choice, &play.why].into_iter().any(|t| kotlin::is_blank(t))
    {
        Some("a decision is its situation, its choice and why — all three.")
    } else if play.kind == Kind::Matchup && kotlin::is_blank(&play.against) {
        Some("a matchup names the deck it is against.")
    } else if !line && play.kind != Kind::Decision && kotlin::is_blank(&play.body) {
        Some("say it in the body.")
    } else {
        None
    }
}

fn build(d: &Draft, now: i64) -> Play {
    Play {
        id: "pending".to_string(),
        kind: d.kind.unwrap_or(Kind::Principle),
        title: head(d.title.as_ref(), ""),
        body: field(d.body.as_ref(), BODY_CAP, ""),
        cards: names(d.cards.as_deref().unwrap_or_default()),
        needs: names(d.needs.as_deref().unwrap_or_default()),
        steps: steps(d.steps.as_deref().unwrap_or_default()),
        end_board: field(d.end_board.as_ref(), FIELD_CAP, ""),
        through: lines(d.through.as_deref().unwrap_or_default()),
        weak_to: lines(d.weak_to.as_deref().unwrap_or_default()),
        situation: field(d.situation.as_ref(), FIELD_CAP, ""),
        choice: field(d.choice.as_ref(), FIELD_CAP, ""),
        why: field(d.why.as_ref(), FIELD_CAP, ""),
        against: head(d.against.as_ref(), ""),
        going: d.going.unwrap_or(Going::Either),
        sources: sources(d.sources.as_deref().unwrap_or_default()),
        confidence: d.confidence.unwrap_or(Confidence::Inferred),
        updated_at: now,
        against_id: kotlin::trim(d.against_id.as_deref().unwrap_or_default()).to_string(),
        check: None,
    }
}

fn names(list: &[String]) -> Vec<String> {
    let all = list.iter().map(|n| take(kotlin::trim(&one_line::joined(n)), 120)).filter(|n| !kotlin::is_blank(n));
    distinct_by(all, |n| kotlin::lowercase(n)).into_iter().take(60).collect()
}

fn lines(list: &[String]) -> Vec<String> {
    let all = list.iter().map(|l| take(kotlin::trim(l), FIELD_CAP)).filter(|l| !kotlin::is_blank(l));
    distinct(all).into_iter().take(30).collect()
}

fn steps(list: &[Step]) -> Vec<Step> {
    list.iter()
        .filter(|s| !kotlin::is_blank(&s.card) || !kotlin::is_blank(&s.action))
        .map(|s| Step {
            card: take(kotlin::trim(&one_line::joined(&s.card)), 120),
            action: take(kotlin::trim(&s.action), FIELD_CAP),
            result: take(kotlin::trim(&s.result), FIELD_CAP),
        })
        .take(STEPS_CAP)
        .collect()
}

fn sources(list: &[Source]) -> Vec<Source> {
    list.iter()
        .filter(|s| !kotlin::is_blank(&s.ref_))
        .map(|s| Source {
            ref_: take(kotlin::trim(&one_line::joined(&s.ref_)), 200),
            note: take(kotlin::trim(&s.note), 400),
        })
        .collect()
}

/// The surer of two: verified over shown over stated over inferred.
fn stronger(a: Confidence, b: Confidence) -> Confidence {
    let rank = |c: Confidence| match c {
        Confidence::Inferred => 0,
        Confidence::Stated => 1,
        Confidence::Shown => 2,
        Confidence::Verified => 3,
    };
    if rank(b) > rank(a) { b } else { a }
}

/// `PlaybookEdits.same(a, b)`: two titles that name the same thing, case and punctuation aside.
#[must_use]
pub fn same(a: &str, b: &str) -> bool {
    playbook_search::norm(a) == playbook_search::norm(b)
}
