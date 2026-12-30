//! A chapter of the deck's guide as a draft: held like any other until it is kept, and never in the book before. It is one change
//! of the store `guide:<deck>`, a chapter whole before and after.
//!
//! **A chapter teaches what is proven.** It is written on entries of the playbook that a run of the app or the person's own word
//! stands behind, each by the words it had then ([`Rests`]); one that has changed or is proven no more refuses it. It names no card
//! that is neither in the deck nor in one of them.
//!
//! **The guide is the person's.** The campaign writes over the chapters it wrote itself, as it left them ([`Taught`]), and no
//! others: one the person or another writer made or changed since is held for the person, whatever an advisor says.

use super::draft::{ADD, Draft, DraftOp, EDIT};
use super::injection_signs;
use super::keep_gates::{self, G1, G4, G7, G8, G9, G10, G13, Refusal};
use crate::ai::brain::brain_items::{PERSON, source_of};
use crate::ai::evidence::evidence;
use crate::ai::playbook::playbook::{Play, Playbook, line_print};
use crate::ai::report::book::book_checks::number_texts;
use crate::ai::report::book::guide_book::{self, Block, Chapter, GuideBook};
use crate::ai::report::book::guide_pages;
use crate::ai::swarm::rate::parts::{DECISIONS, FIELD, LINES, MATCHUP, PLAN, Part, RULINGS, SIDING};
use crate::ai::swarm::rate::proved::Known;
use crate::ai::take;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::sync::sha256;

/// How the store of a chapter's draft begins.
pub const STORE: &str = "guide:";

/// The store a deck's guide is.
#[must_use]
pub fn store(deck: &str) -> String {
    format!("{STORE}{deck}")
}

/// Whether a draft is a chapter of the guide.
#[must_use]
pub fn is(d: &Draft) -> bool {
    d.resource.starts_with(STORE)
}

/// The chapter that teaches a part, its id and its title; none for what a guide has no chapter on.
#[must_use]
pub fn of_part(part: &Part, against: &str) -> Option<(String, String)> {
    let said = |id: &str, title: &str| Some((id.to_string(), title.to_string()));
    match part.kind.as_str() {
        PLAN => said("the-game-plan", "The game plan"),
        LINES => said("the-lines", "The lines"),
        DECISIONS => said("the-decisions", "The decisions"),
        RULINGS => said("the-rulings", "The rulings"),
        // How they play, how to beat them and what to side are one chapter: a reader sits across from one deck.
        FIELD | MATCHUP | SIDING => {
            let who = if kotlin::is_blank(against) { &part.target } else { against };
            Some((format!("against-{}", crate::ai::memory::ai_memory::safe_id(&part.target)), format!("Against {who}")))
        }
        _ => None,
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

kotlinx_class! {
    /// An entry of the playbook a chapter was written on, and the words it had.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Rests {
        /// Its id.
        "id" => pub id: String,
        /// Its print then ([`print`]).
        "print" => pub print: String,
    }
}

/// An entry's words as one short print: what a run proves of it is not enough here, for a principle's or a matchup's own words are not
/// in that.
fn print(p: &Play) -> String {
    let all = format!("{}\n{}\n{}", line_print(p), keep_gates::text(p), p.all_cards().join("\n"));
    take(&sha256::hex_text(&all), 16)
}

impl Rests {
    /// `p` as it stands.
    #[must_use]
    pub fn on(p: &Play) -> Self {
        Self { id: p.id.clone(), print: print(p) }
    }

    /// The entry, where it still says what it said.
    #[must_use]
    pub fn still<'a>(&self, book: &'a Playbook) -> Option<&'a Play> {
        book.entries.iter().find(|p| p.id == self.id && print(p) == self.print)
    }
}

kotlinx_class! {
    /// A chapter the campaign wrote into the guide.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Taught {
        /// The chapter's id.
        "chapter" => pub chapter: String,
        /// Its stamp as it was left: another now, and somebody has gone on with it.
        "stamp" => pub stamp: String,
        /// What it teaches.
        "rests" => pub rests: Vec<Rests> = Vec::new(),
        /// When it was kept.
        "at" => pub at: i64 = 0,
    }
}

/// The deck's list of chapters kept ([`crate::ai::swarm::swarm_paths::taught`]): none for no file.
///
/// # Errors
///
/// One is there and does not read: every chapter would pass for the person's own.
pub fn read(text: Option<&str>) -> Result<Vec<Taught>, String> {
    match text.filter(|t| !kotlin::is_blank(t)) {
        None => Ok(Vec::new()),
        Some(text) => kotlinx::decode(text, &JSON).map_err(|why| why.what),
    }
}

/// The list as it is written.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn write(all: &[Taught]) -> Result<String, Failure> {
    kotlinx::encode(&all.to_vec(), &JSON)
}

/// `all` with `one` in the place of its chapter's.
#[must_use]
pub fn put(all: &[Taught], one: Taught) -> Vec<Taught> {
    let mut out: Vec<Taught> = all.iter().filter(|t| t.chapter != one.chapter).cloned().collect();
    out.push(one);
    out
}

/// A chapter as its draft keeps it.
#[must_use]
pub fn chapter(text: Option<&str>) -> Option<Chapter> {
    kotlinx::decode(text?, &guide_book::JSON).ok()
}

/// The change that writes `after`, over `before` as the unit read it.
///
/// # Errors
///
/// A block kept as it was that cannot be written.
pub fn op(before: Option<&Chapter>, after: &Chapter) -> Result<DraftOp, Failure> {
    let text = |c: &Chapter| kotlinx::encode(c, &guide_book::JSON);
    Ok(DraftOp {
        op: if before.is_some() { EDIT } else { ADD }.to_string(),
        id: after.id.clone(),
        before: before.map(text).transpose()?,
        after: text(after)?,
        rev: before.map(guide_pages::stamp).transpose()?.unwrap_or_default(),
    })
}

/// What a chapter's draft is judged by.
pub struct Context<'a> {
    /// The deck's book as it is now.
    pub book: &'a GuideBook,
    /// The playbook, as it is now.
    pub playbook: &'a Playbook,
    /// Its entries' states.
    pub known: Known<'a>,
    /// What the unit was given to teach.
    pub rests: &'a [Rests],
    /// The stores the campaign may write.
    pub scope: &'a [String],
    /// Whether the deck holds a card of this name.
    pub in_deck: &'a dyn Fn(&str) -> bool,
}

/// Whether an entry may be taught: a run of the app or the person's own word stands behind it.
#[must_use]
pub fn teachable(known: &Known<'_>, p: &Play) -> bool {
    known.proven(p) || (source_of(p) == PERSON && known.worth(p) >= 1.0)
}

/// Why a chapter cannot be kept; none, and it goes to the advisor. A chapter is one thing, and is refused whole.
#[must_use]
pub fn judge(d: &Draft, c: &Context<'_>) -> Vec<Refusal> {
    let no = |gate, words: String| vec![Refusal { gate, words, op: None }];
    if d.resource != store(&d.deck) || !c.scope.contains(&d.resource) {
        return no(G8, format!("{} is outside the campaign's scope", d.resource));
    }
    let [op] = &d.ops[..] else { return no(G4, "a chapter's draft holds one chapter".into()) };
    let Some(after) = chapter(Some(&op.after)).filter(|a| a.id == op.id && a.written()) else {
        return no(G4, "the draft holds no written chapter".into());
    };
    if guide_book::VIEWS.contains(&after.id.as_str()) {
        return no(G8, format!("{} is written by the app alone", after.id));
    }
    if after.blocks().any(|b| matches!(b, Block::Unknown(_))) {
        return no(G4, "a block of it does not read".into());
    }
    let mut out = Vec::new();
    let mut refuse = |gate, words: String| out.push(Refusal { gate, words, op: None });
    if moved(op, c.book) {
        refuse(G7, format!("the chapter {} changed since the unit read it: the unit goes again", op.id));
    }
    if c.rests.is_empty() {
        refuse(G10, "it teaches nothing that is proven".into());
    }
    let mut stands: Vec<&Play> = Vec::new();
    for r in c.rests {
        match r.still(c.playbook).filter(|p| teachable(&c.known, p)) {
            Some(p) => stands.push(p),
            None => {
                refuse(G10, format!("{}, which it teaches, changed or is no longer proven: the unit goes again", r.id));
            }
        }
    }
    let theirs =
        |name: &str| stands.iter().flat_map(|p| p.all_cards()).any(|card| kotlin::equals_ignore_case(&card, name));
    let mut strange: Vec<String> =
        after.blocks().flat_map(Block::cards).filter(|n| !(c.in_deck)(n) && !theirs(n)).collect();
    strange = crate::ai::distinct(strange);
    if !strange.is_empty() {
        let shown: Vec<&str> = strange.iter().take(4).map(String::as_str).collect();
        refuse(G13, format!("it names {}, in neither the deck nor what it teaches", shown.join(", ")));
    }
    let texts = guide_book::tree(&after).map(|tree| number_texts(Some(&tree))).unwrap_or_default();
    // Its numbers are those of what it teaches, of what its unit computed, or of the chapter as it was.
    let mut behind: Vec<String> = stands.iter().map(|p| keep_gates::text(p)).collect();
    behind.extend(d.evidence.iter().map(|s| s.content.clone()));
    let was = chapter(op.before.as_deref()).and_then(|was| guide_book::tree(&was).ok());
    behind.extend(was.map(|tree| number_texts(Some(&tree))).unwrap_or_default());
    let unsourced = evidence::unsourced(&texts, &behind, &[], &[]);
    if let Some(first) = unsourced.first() {
        refuse(G1, format!("nothing computed \u{201c}{}\u{201d}", take(&first.written, 80)));
    }
    if d.outside_sourced() {
        let signs = injection_signs::find(&texts.join("\n"), &d.outside);
        for s in signs {
            refuse(G9, s);
        }
    }
    out
}

/// Whether the chapter the unit read is another now, or is gone, or one stands where there was none.
#[must_use]
pub fn moved(op: &DraftOp, book: &GuideBook) -> bool {
    let now = book.chapters.iter().find(|c| c.id == op.id);
    match (op.op == EDIT, now) {
        (true, Some(now)) => guide_pages::stamp(now).ok().as_ref() != Some(&op.rev),
        (true, None) => true,
        // Planned in the outline, with nothing in it, is nobody's words.
        (false, now) => now.is_some_and(Chapter::written),
    }
}

/// Why a chapter waits for the person's own Keep; none where it is the campaign's own, as it left it, or new.
#[must_use]
pub fn theirs(op: &DraftOp, taught: &[Taught]) -> Option<String> {
    let ours = |t: &Taught| t.chapter == op.id && t.stamp == op.rev;
    let was = chapter(op.before.as_deref()).filter(|_| op.op == EDIT)?;
    (!taught.iter().any(ours)).then(|| {
        format!(
            "\u{201c}{}\u{201d} is your own chapter, or was changed since the study wrote it: held for you",
            take(&was.title, 80)
        )
    })
}

/// How much of what is proven of a part the guide teaches: of `proven`, those the chapter was written on that still say what they
/// said. A chapter somebody has gone on with teaches what it did.
#[must_use]
pub fn teaches(taught: Option<&Taught>, proven: &[&Play]) -> usize {
    let Some(t) = taught else { return 0 };
    proven.iter().filter(|p| t.rests.contains(&Rests::on(p))).count()
}

/// `book` with the chapter in it: in the place of the one with its id, else behind the last the person reads.
#[must_use]
pub fn into(book: &GuideBook, chapter: &Chapter) -> GuideBook {
    let mut next = book.clone();
    if let Some(was) = next.chapters.iter_mut().find(|c| c.id == chapter.id) {
        *was = chapter.clone();
        return next;
    }
    // Between the app's own that stand first and those that stand last.
    let views = |c: &Chapter| guide_book::VIEWS.contains(&c.id.as_str());
    let first = next.chapters.iter().take_while(|c| views(c)).count();
    let after = next.chapters.iter().rposition(|c| !views(c)).map_or(first, |at| at + 1);
    next.chapters.insert(after, chapter.clone());
    next
}

/// `book` with a kept chapter taken back: as it was before, or gone where it was new.
///
/// # Errors
///
/// Somebody has gone on with it since: why, in words.
pub fn out_of(book: &GuideBook, op: &DraftOp) -> Result<GuideBook, String> {
    let left = chapter(Some(&op.after)).ok_or("the chapter as it was kept does not read")?;
    let same = |c: &Chapter| guide_pages::stamp(c).ok() == guide_pages::stamp(&left).ok();
    let mut next = book.clone();
    let Some(at) = next.chapters.iter().position(|c| c.id == op.id) else {
        return Err(format!("the chapter {} is no longer in the guide", op.id));
    };
    if !next.chapters.get(at).is_some_and(same) {
        return Err(format!("the chapter {} changed since it was kept", op.id));
    }
    match chapter(op.before.as_deref()) {
        Some(was) => next.chapters[at] = was,
        None => drop(next.chapters.remove(at)),
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::brain::brain_items::BrainState;
    use crate::ai::playbook::playbook::{Kind, Source};
    use crate::ai::report::book::guide_book::{Blocks, Section};
    use crate::ai::swarm::rate::parts;

    fn with_text(id: &str, title: &str, text: &str) -> Chapter {
        let block =
            format!(r#"[{{"type":"text","text":{}}}]"#, crate::json::to_text(&crate::json::Element::string(text)));
        let blocks: Blocks = kotlinx::decode(&block, &guide_book::JSON).expect("a block");
        let section = Section { id: format!("{id}/s"), title: "How".into(), blocks };
        Chapter { sections: vec![section], ..Chapter::new(id, title) }
    }

    fn playbook() -> Playbook {
        let line = Play {
            cards: vec!["Made Starter".into()],
            body: "It opens 41 % of hands.".into(),
            ..Play::new("line-1", Kind::Line, "The opening")
        };
        let said = Play {
            sources: vec![Source { ref_: "the person, 2099-01-02".into(), note: String::new() }],
            ..Play::new("principle-2", Kind::Principle, "Go second")
        };
        let unproven = Play::new("line-3", Kind::Line, "A longer opening");
        Playbook { entries: vec![line, said, unproven], ..Playbook::new("d1") }
    }

    fn draft(op: DraftOp) -> Draft {
        Draft { ops: vec![op], deck: "d1".into(), kind: "chapter".into(), ..Draft::new("u1", &store("d1")) }
    }

    struct Bed {
        book: GuideBook,
        playbook: Playbook,
        states: Vec<(String, BrainState)>,
        rests: Vec<Rests>,
        scope: Vec<String>,
    }

    impl Bed {
        fn new() -> Self {
            let playbook = playbook();
            let rests = playbook.entries.iter().take(2).map(Rests::on).collect();
            let states = [("p:line-1", BrainState::Checked), ("p:line-3", BrainState::Said)];
            let states = states.map(|(id, s)| (id.to_string(), s)).to_vec();
            let book = GuideBook { chapters: vec![with_text("mine", "Mine", "My words.")], ..GuideBook::new("Made") };
            Self { book, playbook, states, rests, scope: vec![store("d1")] }
        }

        fn gates(&self, d: &Draft) -> Vec<&'static str> {
            let refusals = judge(
                d,
                &Context {
                    book: &self.book,
                    playbook: &self.playbook,
                    known: Known { entries: &self.playbook.entries, states: &self.states },
                    rests: &self.rests,
                    scope: &self.scope,
                    in_deck: &|name| name == "Made Starter",
                },
            );
            refusals.into_iter().map(|r| r.gate).collect()
        }
    }

    fn new(text: &str) -> Draft {
        draft(op(None, &with_text("the-lines", "The lines", text)).expect("written"))
    }

    #[test]
    fn a_chapter_teaches_what_is_proven_and_no_more() {
        let mut bed = Bed::new();
        let good = new("Open with [[Made Starter]], in 41 % of hands.");
        assert_eq!(bed.gates(&good), Vec::<&str>::new());
        assert_eq!(bed.gates(&new("It opens 63 % of hands.")), [G1]);
        // Its line was edited, or a run spoke against it, after the unit read it.
        bed.states[0].1 = BrainState::Contradicted;
        assert_eq!(bed.gates(&good), [G10, G1]);
        bed = Bed::new();
        bed.playbook.entries[1].title = "Go first".into();
        assert_eq!(bed.gates(&good), [G10]);
        bed = Bed::new();
        bed.rests = vec![Rests::on(&bed.playbook.entries[2])];
        assert!(bed.gates(&new("Open it.")).contains(&G10), "a line no run checked is not taught");
        bed.rests.clear();
        assert_eq!(bed.gates(&new("Open it.")), [G10]);
    }

    #[test]
    fn a_chapter_names_no_card_from_elsewhere() {
        let bed = Bed::new();
        let block = r#"[{"type":"cards","cards":[{"card":"Made Stranger"}]}]"#;
        let blocks: Blocks = kotlinx::decode(block, &guide_book::JSON).expect("a block");
        let mut c = with_text("the-lines", "The lines", "Open it.");
        c.sections.push(Section { id: "x".into(), title: "Cards".into(), blocks });
        assert_eq!(bed.gates(&draft(op(None, &c).expect("written"))), [G13]);
    }

    #[test]
    fn it_writes_the_guide_alone_and_never_the_apps_own_chapters() {
        let mut bed = Bed::new();
        let view = with_text("swarm-progress", "Progress", "Open it.");
        assert_eq!(bed.gates(&draft(op(None, &view).expect("written"))), [G8]);
        assert_eq!(bed.gates(&Draft { resource: "playbook:d1".into(), ..new("Open it.") }), [G8]);
        assert_eq!(bed.gates(&draft(op(None, &Chapter::new("the-lines", "The lines")).expect("written"))), [G4]);
        bed.scope = vec!["playbook:d1".into()];
        assert_eq!(bed.gates(&new("Open it.")), [G8]);
    }

    #[test]
    fn a_chapter_of_the_persons_waits_for_them() {
        let bed = Bed::new();
        let mine = bed.book.chapters[0].clone();
        let over = op(Some(&mine), &with_text("mine", "Mine", "Its words.")).expect("written");
        assert_eq!(bed.gates(&draft(over.clone())), Vec::<&str>::new());
        assert!(theirs(&over, &[]).expect("theirs").contains("\u{201c}Mine\u{201d} is your own"));
        let as_left = Taught { chapter: "mine".into(), stamp: over.rev.clone(), rests: Vec::new(), at: 1 };
        assert_eq!(theirs(&over, std::slice::from_ref(&as_left)), None);
        let changed = Taught { stamp: "another".into(), ..as_left };
        assert!(theirs(&over, &[changed]).is_some(), "the person has gone on with it");
        assert_eq!(theirs(&new("Open it.").ops[0], &[]), None);
    }

    #[test]
    fn one_that_changed_since_it_was_read_goes_again() {
        let mut bed = Bed::new();
        let over = op(Some(&bed.book.chapters[0]), &with_text("mine", "Mine", "Its words.")).expect("written");
        bed.book.chapters[0].title = "Mine again".into();
        assert_eq!(bed.gates(&draft(over)), [G7]);
        bed.book.chapters.push(with_text("the-lines", "The lines", "Somebody was first."));
        assert_eq!(bed.gates(&new("Open it.")), [G7]);
        bed.book.chapters.pop();
        bed.book.chapters.push(Chapter::new("the-lines", "Planned"));
        assert_eq!(bed.gates(&new("Open it.")), Vec::<&str>::new());
    }

    #[test]
    fn a_kept_chapter_goes_in_and_comes_out_again() {
        let mut book = Bed::new().book;
        book.chapters.insert(0, with_text("swarm-regional", "Regional", "x"));
        book.chapters.push(with_text("swarm-progress", "Progress", "x"));
        let put = new("Open it.").ops[0].clone();
        let after = chapter(Some(&put.after)).expect("a chapter");
        let ids = |b: &GuideBook| b.chapters.iter().map(|c| c.id.clone()).collect::<Vec<_>>();
        let with = into(&book, &after);
        assert_eq!(ids(&with), ["swarm-regional", "mine", "the-lines", "swarm-progress"]);
        assert_eq!(out_of(&with, &put).expect("taken back"), book);
        let mut on = with.clone();
        on.chapters[2].title = "The person's".into();
        assert!(out_of(&on, &put).is_err(), "somebody went on with it");
        // Over one that was there.
        let over = op(Some(&with.chapters[2]), &with_text("the-lines", "The lines", "Better.")).expect("written");
        let better = into(&with, &chapter(Some(&over.after)).expect("a chapter"));
        assert_eq!(ids(&better), ids(&with));
        assert_eq!(out_of(&better, &over).expect("taken back"), with);
        let empty =
            GuideBook { chapters: vec![with_text("swarm-regional", "Regional", "x")], ..GuideBook::new("Made") };
        assert_eq!(ids(&into(&empty, &after)), ["swarm-regional", "the-lines"]);
    }

    #[test]
    fn what_it_teaches_is_counted_by_the_words_it_was_written_on() {
        let bed = Bed::new();
        let t = Taught { chapter: "the-lines".into(), stamp: String::new(), rests: bed.rests.clone(), at: 1 };
        let proven: Vec<&Play> = bed.playbook.entries.iter().take(2).collect();
        assert_eq!((teaches(None, &proven), teaches(Some(&t), &proven)), (0, 2));
        let changed = Play { body: "Another.".into(), ..proven[0].clone() };
        assert_eq!(teaches(Some(&t), &[&changed, proven[1]]), 1);
        let kept = put(&[], t.clone());
        assert_eq!(read(Some(&write(&kept).expect("written"))).expect("read"), kept);
        assert_eq!(put(&kept, Taught { at: 2, ..t }).len(), 1);
        assert_eq!(read(None).expect("none"), Vec::new());
        assert!(read(Some("{")).is_err(), "one that does not read is no empty list");
    }

    #[test]
    fn each_part_has_one_chapter() {
        let web = |id: &str| parts::WebDeck { id: id.into(), name: "Lanterns".into(), share: 0.4, mine: false };
        let all = parts::derive(&parts::Inputs { web: vec![web("d2")], ..parts::Inputs::new("d1") });
        let of = |kind: &str| of_part(all.iter().find(|p| p.kind == kind).expect("a part"), "Lanterns").expect("one");
        assert_eq!(of(PLAN).0, "the-game-plan");
        assert_eq!(of(MATCHUP), ("against-d2".into(), "Against Lanterns".into()));
        assert_eq!(of(MATCHUP), of(SIDING));
        assert_eq!(of(FIELD), of(SIDING));
    }
}
