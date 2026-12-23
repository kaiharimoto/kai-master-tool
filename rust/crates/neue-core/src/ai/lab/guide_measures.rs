//! `core/ai/lab/GuideMeasures.kt`: what a guide run produced, as it is kept (`measures.json`) and read beside another's,
//! and the measuring of it ([`of`]): by code, never by a model and never by the run itself.
//!
//! Parity lanes: `harness-lab`, `lab-book`.

use std::sync::LazyLock;

use super::lab_book::{self, Proofs, texts_of};
use super::lab_budget;
use super::lab_trial::{self, RunRecord};
use crate::ai::distinct;
use crate::ai::evidence::numbers;
use crate::ai::report::book::book_checks::number_texts;
use crate::ai::report::book::guide_book::{self, Block, Chapter, GuideBook, Worked};
use crate::ai::report::reader_guide::{Line, Step};
use crate::ai::style::writing_style;
use crate::ai::tune_intensity::TuneIntensity;
use crate::json::{Element, Object};
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::Failure;
use crate::kotlinx_class;

kotlinx_class! {
    /// `GuideMeasures`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GuideMeasures {
        /// `chaptersPlanned`.
        "chaptersPlanned" => pub chapters_planned: i32 = 0,
        /// `chaptersWritten`.
        "chaptersWritten" => pub chapters_written: i32 = 0,
        /// `sections`.
        "sections" => pub sections: i32 = 0,
        /// `blocks`.
        "blocks" => pub blocks: i32 = 0,
        /// `writes`.
        "writes" => pub writes: i32 = 0,
        /// `writesRefused`.
        "writesRefused" => pub writes_refused: i32 = 0,
        /// `refusedNumbers`.
        "refusedNumbers" => pub refused_numbers: i32 = 0,
        /// `refusedChecks`.
        "refusedChecks" => pub refused_checks: i32 = 0,
        /// `cardsNamed`.
        "cardsNamed" => pub cards_named: i32 = 0,
        /// `playedNotInDeck`.
        "playedNotInDeck" => pub played_not_in_deck: i32 = 0,
        /// `playedNotInDeckNames`.
        "playedNotInDeckNames" => pub played_not_in_deck_names: Vec<String> = Vec::new(),
        /// `stepClaims`.
        "stepClaims" => pub step_claims: i32 = 0,
        /// `stepClaimsSupported`.
        "stepClaimsSupported" => pub step_claims_supported: i32 = 0,
        /// `stepClaimsNotInText`.
        "stepClaimsNotInText" => pub step_claims_not_in_text: i32 = 0,
        /// `stepClaimsUncheckable`.
        "stepClaimsUncheckable" => pub step_claims_uncheckable: i32 = 0,
        /// `numbers`.
        "numbers" => pub numbers: i32 = 0,
        /// `numbersProven`.
        "numbersProven" => pub numbers_proven: i32 = 0,
        /// `numbersEstimate`.
        "numbersEstimate" => pub numbers_estimate: i32 = 0,
        /// `numbersUnproven`.
        "numbersUnproven" => pub numbers_unproven: i32 = 0,
        /// `deckCards`.
        "deckCards" => pub deck_cards: i32 = 0,
        /// `deckCardsCovered`.
        "deckCardsCovered" => pub deck_cards_covered: i32 = 0,
        /// `mainCards`.
        "mainCards" => pub main_cards: i32 = 0,
        /// `mainInRoles`.
        "mainInRoles" => pub main_in_roles: i32 = 0,
        /// `lines`.
        "lines" => pub lines: i32 = 0,
        /// `lineStarts`.
        "lineStarts" => pub line_starts: i32 = 0,
        /// `fieldDecks`.
        "fieldDecks" => pub field_decks: i32 = 0,
        /// `matchupsCovered`.
        "matchupsCovered" => pub matchups_covered: i32 = 0,
        /// `ledgers`.
        "ledgers" => pub ledgers: i32 = 0,
        /// `words`.
        "words" => pub words: i32 = 0,
        /// `tokens`.
        "tokens" => pub tokens: i64 = 0,
        /// `input`.
        "input" => pub input: i64 = 0,
        /// `output`.
        "output" => pub output: i64 = 0,
        /// `cacheRead`.
        "cacheRead" => pub cache_read: i64 = 0,
        /// `rounds`.
        "rounds" => pub rounds: i32 = 0,
        /// `toolErrors`.
        "toolErrors" => pub tool_errors: i32 = 0,
        /// `notHere`.
        "notHere" => pub not_here: i32 = 0,
        /// `ms`.
        "ms" => pub ms: i64 = 0,
        /// `cents`.
        "cents" => pub cents: Option<f64> = None,
        /// `chaptersTarget`.
        "chaptersTarget" => pub chapters_target: i32 = 0,
        /// `completed`.
        "completed" => pub completed: bool = false,
        /// `firstChapterRound`.
        "firstChapterRound" => pub first_chapter_round: i32 = 0,
        /// `claims`.
        "claims" => pub claims: i32 = 0,
        /// `claimsWhole`.
        "claimsWhole" => pub claims_whole: i32 = 0,
        /// `claimsEvidenced`.
        "claimsEvidenced" => pub claims_evidenced: i32 = 0,
        /// `choices`.
        "choices" => pub choices: i32 = 0,
        /// `choicesReasoned`.
        "choicesReasoned" => pub choices_reasoned: i32 = 0,
        /// `mainExplained`.
        "mainExplained" => pub main_explained: i32 = 0,
        /// `worked`.
        "worked" => pub worked: i32 = 0,
        /// `terms`.
        "terms" => pub terms: i32 = 0,
        /// `termsBeforeUse`.
        "termsBeforeUse" => pub terms_before_use: i32 = 0,
        /// `styleVersion`.
        "styleVersion" => pub style_version: i32 = 0,
        /// `styleSpread`.
        "styleSpread" => pub style_spread: f64 = 0.0,
        /// `styleFlatRun`.
        "styleFlatRun" => pub style_flat_run: i32 = 0,
        /// `styleStockPerK`.
        "styleStockPerK" => pub style_stock_per_k: f64 = 0.0,
        /// `styleFillerPerK`.
        "styleFillerPerK" => pub style_filler_per_k: f64 = 0.0,
        /// `styleDashesPerK`.
        "styleDashesPerK" => pub style_dashes_per_k: f64 = 0.0,
        /// `styleOpenerRepeat`.
        "styleOpenerRepeat" => pub style_opener_repeat: f64 = 0.0,
    }
}

fn share(a: i32, b: i32) -> f64 {
    if b <= 0 { 0.0 } else { f64::from(a) / f64::from(b) }
}

impl GuideMeasures {
    /// `deckCoverage`.
    #[must_use]
    pub fn deck_coverage(&self) -> f64 {
        share(self.deck_cards_covered, self.deck_cards)
    }

    /// `rolesCoverage`.
    #[must_use]
    pub fn roles_coverage(&self) -> f64 {
        share(self.main_in_roles, self.main_cards)
    }

    /// `matchupCoverage`.
    #[must_use]
    pub fn matchup_coverage(&self) -> f64 {
        share(self.matchups_covered, self.field_decks)
    }

    /// `provenShare`: the numbers a tool proved, of those not said to be estimates.
    #[must_use]
    pub fn proven_share(&self) -> f64 {
        share(self.numbers_proven, self.numbers.wrapping_sub(self.numbers_estimate))
    }

    /// `stepSupport`.
    #[must_use]
    pub fn step_support(&self) -> f64 {
        share(self.step_claims_supported, self.step_claims_supported.wrapping_add(self.step_claims_not_in_text))
    }

    /// `n` per thousand of the book's words.
    fn per_thousand(&self, n: i32) -> f64 {
        if self.words == 0 { 0.0 } else { f64::from(n) * 1000.0 / f64::from(self.words) }
    }

    /// `claimsWholePerK`.
    #[must_use]
    pub fn claims_whole_per_k(&self) -> f64 {
        self.per_thousand(self.claims_whole)
    }

    /// `choicesCoverage`.
    #[must_use]
    pub fn choices_coverage(&self) -> f64 {
        share(self.main_explained, self.main_cards)
    }

    /// `workedPerK`.
    #[must_use]
    pub fn worked_per_k(&self) -> f64 {
        self.per_thousand(self.worked)
    }

    /// `termsInOrder`.
    #[must_use]
    pub fn terms_in_order(&self) -> f64 {
        share(self.terms_before_use, self.terms)
    }

    /// `coveragePerKiloword`: deck cards covered, lines and matchups per thousand words.
    #[must_use]
    pub fn coverage_per_kiloword(&self) -> f64 {
        self.per_thousand(self.deck_cards_covered.wrapping_add(self.lines).wrapping_add(self.matchups_covered))
    }
}

/// `GuideMeasures.target(intensity)`: the chapters each intensity asks for.
#[must_use]
pub fn target(intensity: &str) -> i32 {
    match TuneIntensity::of(Some(intensity)) {
        TuneIntensity::Quick => 5,
        TuneIntensity::Standard => 8,
        TuneIntensity::Deep => 11,
    }
}

/// `GuideMeasures.Deck`: the deck as the trial snapshotted it: printed names, one a copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deck {
    /// The Main Deck.
    pub main: Vec<String>,
    /// The Extra Deck.
    pub extra: Vec<String>,
    /// The Side Deck.
    pub side: Vec<String>,
}

impl Deck {
    /// `all`: every name of the deck in lower case, each once.
    #[must_use]
    pub fn all(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for card in self.main.iter().chain(&self.extra).chain(&self.side) {
            let card = crate::kotlin::lowercase(card);
            if !out.contains(&card) {
                out.push(card);
            }
        }
        out
    }
}

fn n(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

fn lower<'a>(names: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    distinct(names.into_iter().map(|name| kotlin::lowercase(name)))
}

/// A book as JSON, without what is the author's own.
fn whole(book: &GuideBook) -> Result<Element, Failure> {
    let read = GuideBook { writing_style: String::new(), methodology: String::new(), ..book.clone() };
    guide_book::tree(&read)
}

/// The blocks of the written chapters, in reading order.
fn blocks(book: &GuideBook) -> impl Iterator<Item = &Block> {
    book.chapters.iter().flat_map(Chapter::blocks)
}

static BRACKETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]+)]]", false));
static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new("\"([^\"]{2,})\"", false));
static REFERENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[[#^][^\]]+]]", false));
static SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+", false));
static PARAGRAPH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n\s*\n", false));

/// What a run is measured against: its deck, the web's other decks, what its tools computed, and each card's printed text.
#[derive(Clone, Copy)]
pub struct Against<'a> {
    /// The deck as the trial snapshotted it.
    pub deck: &'a Deck,
    /// The names of the web's other decks.
    pub field: &'a [String],
    /// What the run's tools computed.
    pub proofs: &'a Proofs,
    /// The trial's intensity.
    pub intensity: &'a str,
    /// A card's printed text by name; none when it is not a card.
    pub text: &'a dyn Fn(&str) -> Option<String>,
}

/// `GuideMeasures.of(book, deck, field, record, proofs, intensity, text)`: `book` as `record` left it.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write, as Kotlin throws.
#[allow(clippy::too_many_lines)]
pub fn of(book: &GuideBook, record: &RunRecord, against: Against<'_>) -> Result<GuideMeasures, Failure> {
    let Against { deck, field, proofs, intensity, text } = against;
    let written = n(book.chapters.iter().filter(|c| c.written()).count());
    let writes: Vec<_> = record
        .calls
        .iter()
        .filter(|c| {
            c.name.strip_prefix("mcp__neue__").unwrap_or(&c.name) == "reader_guide"
                && lab_book::WRITES.contains(&c.action.as_str())
        })
        .collect();
    let all = deck.all();
    let strays: Vec<String> = distinct(played(book))
        .into_iter()
        .filter(|name| !kotlin::is_blank(name) && !all.contains(&kotlin::lowercase(name)))
        .collect();
    let claims: Vec<Claim> = blocks(book)
        .filter_map(|b| if let Block::Line(b) = b { Some(&b.line.steps) } else { None })
        .flatten()
        .flat_map(|s| step_claims(s, deck, text))
        .collect();
    let of_claims = |kind: Claim| n(claims.iter().filter(|c| **c == kind).count());
    let whole = whole(book)?;
    let strings = texts_of(Some(&whole));
    // Every card the reader meets: the blocks' own and every [[Card]] in any words.
    let bracketed: Vec<String> =
        strings.iter().flat_map(|s| BRACKETS.find_all(s)).map(|m| kotlin::trim(m.group(1)).to_string()).collect();
    let named = lower(book.cards().iter().chain(&bracketed));
    let claimed: Vec<_> = number_texts(Some(&whole))
        .into_iter()
        .flat_map(|s| {
            let estimate = numbers::is_estimate(&s);
            numbers::claimed(&s).into_iter().map(move |c| (estimate, c))
        })
        .collect();
    let computed: Vec<f64> = proofs
        .sources
        .iter()
        .flat_map(|s| numbers::values(s, false))
        .chain(proofs.calculated.iter().flat_map(|s| numbers::values(s, true)))
        .collect();
    let estimates = n(claimed.iter().filter(|(estimate, _)| *estimate).count());
    let proven = n(claimed.iter().filter(|(estimate, c)| !estimate && numbers::found(c, &computed)).count());
    let main = lower(&deck.main);
    let in_roles = lower(book.roles.iter().flat_map(|r| &r.cards).map(|c| &c.card));
    let lines: Vec<&Line> = blocks(book)
        .filter_map(|b| match b {
            Block::Line(b) => Some(&b.line),
            Block::Lanes(b) => Some(&b.line),
            _ => None,
        })
        .collect();
    let prose_of_all = kotlin::lowercase(&strings.join("\n"));
    let sided: Vec<&String> =
        blocks(book).filter_map(|b| if let Block::Ledger(b) = b { Some(&b.side.matchup) } else { None }).collect();
    let field = || field.iter().filter(|name| !kotlin::is_blank(name));
    let covered = |name: &&String| {
        sided.iter().any(|s| kotlin::equals_ignore_case(s, name)) || prose_of_all.contains(&kotlin::lowercase(name))
    };
    let chapters_target = target(intensity);
    let style = writing_style::measure(&prose(book));
    let tb = textbook(book, deck)?;
    Ok(GuideMeasures {
        chapters_planned: n(book.chapters.len()),
        chapters_written: written,
        sections: n(book.chapters.iter().map(|c| c.sections.len()).sum()),
        blocks: n(blocks(book).count()),
        writes: n(writes.len()),
        writes_refused: n(writes.iter().filter(|c| !c.refused.is_empty() || c.error).count()),
        refused_numbers: n(writes.iter().filter(|c| c.refused == lab_book::NUMBERS).count()),
        refused_checks: n(writes.iter().filter(|c| c.refused == lab_book::CHECK).count()),
        cards_named: n(named.len()),
        played_not_in_deck: n(strays.len()),
        played_not_in_deck_names: strays.into_iter().take(20).collect(),
        step_claims: n(claims.len()),
        step_claims_supported: of_claims(Claim::Supported),
        step_claims_not_in_text: of_claims(Claim::NotInText),
        step_claims_uncheckable: of_claims(Claim::Uncheckable),
        numbers: n(claimed.len()),
        numbers_proven: proven,
        numbers_estimate: estimates,
        numbers_unproven: n(claimed.len()) - estimates - proven,
        deck_cards: n(all.len()),
        deck_cards_covered: n(all.iter().filter(|c| named.contains(c)).count()),
        main_cards: n(main.len()),
        main_in_roles: n(main.iter().filter(|c| in_roles.contains(c)).count()),
        lines: n(lines.len()),
        line_starts: n(lower(lines.iter().filter_map(|l| l.steps.first()).map(|s| &s.card)).len()),
        field_decks: n(field().count()),
        matchups_covered: n(field().filter(covered).count()),
        ledgers: n(sided.len()),
        words: words(book),
        tokens: lab_budget::tokens(&record.usage),
        input: record.usage.input,
        output: record.usage.output,
        cache_read: record.usage.cache_read,
        rounds: record.rounds,
        tool_errors: n(record.calls.iter().filter(|c| c.error && !c.not_here).count()),
        not_here: n(record.calls.iter().filter(|c| c.not_here).count()),
        ms: record.ms(),
        cents: record.cents,
        chapters_target,
        completed: record.end == lab_trial::DONE && written >= chapters_target,
        first_chapter_round: record.first_chapter_round,
        claims: tb.claims,
        claims_whole: tb.claims_whole,
        claims_evidenced: tb.claims_evidenced,
        choices: tb.choices,
        choices_reasoned: tb.choices_reasoned,
        main_explained: tb.main_explained,
        worked: tb.worked,
        terms: tb.terms,
        terms_before_use: tb.terms_before_use,
        style_version: writing_style::VERSION,
        style_spread: style.spread,
        style_flat_run: style.flat_run,
        style_stock_per_k: style.stock_per_k,
        style_filler_per_k: style.filler_per_k,
        style_dashes_per_k: style.dashes_per_k,
        style_opener_repeat: style.opener_repeat,
    })
}

/// `GuideMeasures.Textbook`: the textbook's counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Textbook {
    /// `claim` blocks.
    pub claims: i32,
    /// Those with all four parts.
    pub claims_whole: i32,
    /// Those whose evidence carries a number or a reference.
    pub claims_evidenced: i32,
    /// `choice` blocks.
    pub choices: i32,
    /// Those with a why and a count that differ.
    pub choices_reasoned: i32,
    /// The Main Deck's cards a choice explains.
    pub main_explained: i32,
    /// `worked` examples: computed, or written with two steps and a result.
    pub worked: i32,
    /// `term`s defined.
    pub terms: i32,
    /// Those defined before the book first uses them.
    pub terms_before_use: i32,
}

/// `GuideMeasures.textbook(book, deck)`: read off each block's JSON by its `"type"`, so a book is measured the same whether
/// this build reads its blocks or keeps them as unknown.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write, as Kotlin throws.
pub fn textbook(book: &GuideBook, deck: &Deck) -> Result<Textbook, Failure> {
    fn list<'a>(e: &'a Element, key: &str) -> &'a [Element] {
        match e.as_object().and_then(|o| o.get(key)) {
            Some(Element::Array(all)) => all,
            _ => &[],
        }
    }
    fn word<'a>(o: &'a Object, key: &str) -> &'a str {
        match o.get(key) {
            Some(Element::Primitive { content, is_string: true }) => kotlin::trim(content),
            _ => "",
        }
    }
    let root = whole(book)?;
    let blocks: Vec<&Object> = list(&root, "chapters")
        .iter()
        .flat_map(|c| list(c, "sections"))
        .flat_map(|s| list(s, "blocks"))
        .filter_map(Element::as_object)
        .collect();
    let of = |kind: &'static str| blocks.iter().filter(move |o| word(o, "type") == kind);
    let has = |o: &Object, key: &str| !word(o, key).is_empty();
    let whole_claim = |o: &&&Object| ["claim", "mechanism", "evidence", "consequence"].iter().all(|key| has(o, key));
    let evidenced = |o: &&&Object| {
        let evidence = word(o, "evidence");
        !numbers::claimed(evidence).is_empty() || REFERENCE.contains_match_in(evidence)
    };
    let reasoned = |o: &&&Object| {
        has(o, "why") && has(o, "count") && !kotlin::equals_ignore_case(word(o, "why"), word(o, "count"))
    };
    let main = lower(&deck.main);
    let explained = distinct(of("choice").map(|o| kotlin::lowercase(word(o, "card"))));
    let shown = |o: &&&Object| {
        let steps = match o.get("steps") {
            Some(Element::Array(steps)) => steps.len(),
            _ => 0,
        };
        has(o, "compute") || (steps >= 2 && o.get("result").is_some())
    };
    // A term is in order when no block before its definition uses it in words.
    let words: Vec<String> =
        blocks.iter().map(|o| kotlin::lowercase(&texts_of(Some(&Element::Object((*o).clone()))).join(" "))).collect();
    let terms: Vec<(usize, String)> = blocks
        .iter()
        .enumerate()
        .filter(|(_, o)| word(o, "type") == "term" && has(o, "term"))
        .map(|(i, o)| (i, kotlin::lowercase(word(o, "term"))))
        .collect();
    Ok(Textbook {
        claims: n(of("claim").count()),
        claims_whole: n(of("claim").filter(whole_claim).count()),
        claims_evidenced: n(of("claim").filter(evidenced).count()),
        choices: n(of("choice").count()),
        choices_reasoned: n(of("choice").filter(reasoned).count()),
        main_explained: n(explained.iter().filter(|c| main.contains(c)).count()),
        worked: n(of("worked").filter(shown).count()),
        terms: n(terms.len()),
        terms_before_use: n(terms.iter().filter(|(at, term)| !words[..*at].iter().any(|w| uses(w, term))).count()),
    })
}

/// `(?<![\w-])term(?![\w-])`: the term standing alone somewhere in a text.
fn uses(text: &str, term: &str) -> bool {
    let joins = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    text.char_indices().any(|(at, _)| {
        text[at..].strip_prefix(term).is_some_and(|after| !after.starts_with(joins)) && !text[..at].ends_with(joins)
    })
}

/// `GuideMeasures.prose(book)`: the book's prose as a reader meets it, paragraph by paragraph.
#[must_use]
pub fn prose(book: &GuideBook) -> Vec<String> {
    let said = |text: &String| (!kotlin::is_blank(text)).then(|| text.clone());
    let mut out: Vec<String> = said(&book.big_idea).into_iter().collect();
    for c in book.chapters.iter().filter(|c| c.written()) {
        out.extend(said(&c.summary));
        out.extend(c.blocks().flat_map(paragraphs));
    }
    out
}

/// A block's paragraphs.
fn paragraphs(b: &Block) -> Vec<String> {
    let said = |all: Vec<&String>| all.into_iter().filter(|t| !kotlin::is_blank(t)).cloned().collect();
    match b {
        Block::Text(b) => PARAGRAPH.split(&b.text),
        Block::Callout(b) => vec![b.text.clone()],
        Block::Lesson(b) => vec![b.maxim.clone()],
        Block::Ledger(b) => said(vec![&b.side.plan, &b.side.why]),
        Block::Hands(b) => said(b.hands.iter().map(|h| &h.answer).collect()),
        Block::Line(b) => said(vec![&b.line.note]),
        Block::Claim(b) => said(vec![&b.claim, &b.mechanism, &b.evidence, &b.consequence]),
        Block::Choice(b) => said(vec![&b.why, &b.count]),
        Block::Abstract(b) => vec![b.text.clone()],
        Block::Note(b) => vec![b.text.clone()],
        Block::Term(b) => vec![b.definition.clone()],
        Block::Formula(b) => said(vec![&b.words]),
        Block::Worked(b) => said(worked_words(b).collect()),
        Block::Stepper(b) => said(b.frames.iter().map(|f| &f.words).collect()),
        _ => Vec::new(),
    }
}

fn worked_words(b: &Worked) -> impl Iterator<Item = &String> {
    b.steps.iter().map(|s| &s.words).chain(b.result.iter().map(|r| &r.words))
}

/// `GuideMeasures.played(book)`: names the book plays as the deck's own: not the cards that stop it, the boards it faces or
/// the cards it sides in.
#[must_use]
pub fn played(book: &GuideBook) -> Vec<String> {
    let mut out: Vec<String> = book.roles.iter().flat_map(|r| &r.cards).map(|c| c.card.clone()).collect();
    for b in blocks(book) {
        match b {
            Block::Line(b) => {
                out.extend(b.line.steps.iter().map(|s| s.card.clone()));
                out.extend(b.line.end_board.iter().chain(&b.line.end_set).cloned());
            }
            Block::Hands(b) => out.extend(b.hands.iter().flat_map(|h| h.cards.clone())),
            Block::CardNotes(b) => out.extend(b.cards.iter().map(|c| c.card.clone())),
            Block::Engine(b) => out.extend(b.edges.iter().flat_map(|e| [e.from.clone(), e.to.clone()])),
            Block::Odds(b) => out.extend(b.rows.iter().flat_map(|r| r.cards.clone())),
            Block::Lesson(b) => out.push(b.card.clone()),
            // The theory of a card the deck plays; what it beat is not played.
            Block::Choice(b) => out.push(b.card.clone()),
            // Two lanes are theirs as well as yours.
            _ => {}
        }
    }
    out
}

/// `GuideMeasures.Claim`: what a step's card's printed text says of another card its action names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// It names it, or an archetype its name holds.
    Supported,
    /// It does not.
    NotInText,
    /// The step's card has no text here.
    Uncheckable,
}

/// `GuideMeasures.stepClaims(s, deck, text)`: each other card a step's action names, read against the step's card.
#[must_use]
pub fn step_claims(s: &Step, deck: &Deck, text: &dyn Fn(&str) -> Option<String>) -> Vec<Claim> {
    let cards = distinct(deck.main.iter().chain(&deck.extra).chain(&deck.side));
    let found: Vec<&String> = cards
        .into_iter()
        .filter(|name| kotlin::length(name) > 3 && kotlin::contains_ignore_case(&s.action, name))
        .collect();
    // The longest name wins: one inside another is not a second card.
    let written = found.iter().filter(|name| {
        !found.iter().any(|o| kotlin::length(o) > kotlin::length(name) && kotlin::contains_ignore_case(o, name))
    });
    let bracketed = BRACKETS.find_all(&s.action);
    let own_name = kotlin::lowercase(&s.card);
    let others: Vec<String> = distinct(
        bracketed
            .iter()
            .map(|m| kotlin::lowercase(kotlin::trim(m.group(1))))
            .chain(written.map(|name| kotlin::lowercase(name))),
    )
    .into_iter()
    .filter(|name| *name != own_name && text(name).is_some())
    .collect();
    if others.is_empty() {
        return Vec::new();
    }
    let Some(own) = text(&s.card) else { return vec![Claim::Uncheckable; others.len()] };
    let quoted: Vec<String> = QUOTED.find_all(&own).iter().map(|m| kotlin::lowercase(m.group(1))).collect();
    let own = kotlin::lowercase(&own);
    others
        .iter()
        .map(|name| {
            if own.contains(name) || quoted.iter().any(|q| name.contains(q)) {
                Claim::Supported
            } else {
                Claim::NotInText
            }
        })
        .collect()
}

/// `GuideMeasures.words(book)`: the words a reader reads: prose, captions, steps, notes; never ids, stamps or card lists.
#[must_use]
pub fn words(book: &GuideBook) -> i32 {
    let count = |text: &String| n(SPACE.split(text).iter().filter(|w| !kotlin::is_blank(w)).count());
    let mut total = count(&book.big_idea) + count(&book.subtitle);
    for c in book.chapters.iter().filter(|c| c.written()) {
        total += count(&c.title) + count(&c.summary);
        total += c.sections.iter().map(|s| count(&s.title)).sum::<i32>();
        total += c.blocks().flat_map(read_words).map(count).sum::<i32>();
    }
    total
}

/// The texts of a block a reader reads.
fn read_words(b: &Block) -> Vec<&String> {
    match b {
        Block::Text(b) => vec![&b.text],
        Block::Callout(b) => vec![&b.text],
        Block::Lesson(b) => vec![&b.maxim, &b.label],
        Block::Checklist(b) => b.items.iter().collect(),
        Block::Table(b) => b.header.iter().chain(b.rows.iter().flatten()).collect(),
        Block::Line(b) => line_words(&b.line),
        Block::Lanes(b) => line_words(&b.line),
        Block::Ledger(b) => vec![&b.side.plan, &b.side.why],
        Block::Hands(b) => b.hands.iter().flat_map(|h| [&h.verdict, &h.answer]).collect(),
        Block::CardNotes(b) => b.cards.iter().map(|c| &c.note).collect(),
        Block::Board(b) => vec![&b.caption],
        Block::Engine(b) => b.edges.iter().map(|e| &e.verb).collect(),
        Block::Claim(b) => vec![&b.claim, &b.mechanism, &b.evidence, &b.consequence],
        Block::Choice(b) => vec![&b.why, &b.count],
        Block::Abstract(b) => vec![&b.text],
        Block::Objectives(b) => b.items.iter().collect(),
        Block::Term(b) => vec![&b.term, &b.definition],
        Block::Caption(b) => vec![&b.text],
        Block::Note(b) => vec![&b.text],
        Block::Formula(b) => vec![&b.words],
        Block::Worked(b) => worked_words(b).collect(),
        Block::Stepper(b) => b.frames.iter().map(|f| &f.words).collect(),
        Block::Matrix(b) => b.cells.iter().flatten().collect(),
        _ => Vec::new(),
    }
}

fn line_words(l: &Line) -> Vec<&String> {
    std::iter::once(&l.note).chain(l.steps.iter().flat_map(|s| [&s.action, &s.if_stopped])).collect()
}
