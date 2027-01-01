//! `GuideContents.kt` without its drawing: the contents of a guide, and what a search in it finds. Only what a reader sees is
//! searched; ids, unread JSON and the author's design notes never are.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::ai::report::book::book_flow::GLOSSARY;
use neue_core::ai::report::book::guide_book::{Block, Cells, GuideBook, Section, guide_name_key};
use neue_core::ai::report::book::guide_facts::{caption, deck_rows, has_guide_layout};
use neue_core::ai::report::reader_guide::Line;
use neue_core::kotlin;

use super::rows::uses_builder_grid;

/// A row of the contents (`GuideTitle`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Title {
    /// Where it goes.
    pub id: String,
    /// Its words.
    pub text: String,
    /// The chapter's number, a chapter's alone.
    pub number: Option<usize>,
    /// Whether it is a section.
    pub section: bool,
    /// Whether the search found it itself, and not only something in it.
    pub matched: bool,
    /// The part that begins here.
    pub part: String,
    /// The words the search found, when it is not the title.
    pub excerpt: String,
}

/// The deck's cards, a name a copy: main, extra and side, those known.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decks {
    /// The main deck.
    pub main: Option<Vec<String>>,
    /// The extra deck.
    pub extra: Option<Vec<String>>,
    /// The side deck.
    pub side: Option<Vec<String>>,
}

/// Java's `\s`.
fn space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// The words as they read: no references, no marks of a link or of weight, one space between words (`readableText`).
pub(super) fn readable(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("[[") {
        let (before, open) = rest.split_at(at);
        out.push_str(before);
        // `\[\[[#^][^\]]+]]`: at least a character of name, none of them a bracket's end.
        let name = open[2..].strip_prefix(['#', '^']);
        let end =
            name.and_then(|n| n.find(']').filter(|end| *end > 0 && n[*end..].starts_with("]]")).map(|e| &n[e + 2..]));
        if let Some(after) = end {
            rest = after;
        } else {
            out.push('[');
            rest = &open[1..];
        }
    }
    out.push_str(rest);
    let bare = out.replace("[[", "").replace("]]", "").replace("**", "");
    let mut one = String::with_capacity(bare.len());
    let mut spaced = false;
    for c in bare.chars() {
        if space(c) {
            spaced = true;
            continue;
        }
        if std::mem::take(&mut spaced) {
            one.push(' ');
        }
        one.push(c);
    }
    if spaced {
        one.push(' ');
    }
    kotlin::trim(&one).to_string()
}

fn line_words(line: &Line, out: &mut Vec<String>) {
    out.extend([line.name.clone(), line.note.clone()]);
    for step in &line.steps {
        out.extend([step.action.clone(), step.phase.clone(), step.if_stopped.clone()]);
    }
}

/// `Section.searchText`: only what the reader shows.
fn search_text(section: &Section, deck_words: &dyn Fn(&Cells) -> Vec<String>) -> String {
    let mut out: Vec<String> = Vec::new();
    for block in &section.blocks.0 {
        // A phone's pictures repeat the table's own words, and must not change what is found.
        if !matches!(block, Block::Cells(_) | Block::Table(_)) {
            out.extend(block.cards());
        }
        let mut words = |of: &[&String]| out.extend(of.iter().map(ToString::to_string));
        match block {
            Block::Text(b) => words(&[&b.label, &b.text]),
            Block::Lesson(b) => words(&[&b.label, &b.maxim, &b.number]),
            Block::Odds(b) => {
                words(&[&b.title]);
                b.rows.iter().for_each(|r| words(&[&r.label]));
            }
            Block::Cells(b) => out.extend(deck_words(b)),
            Block::Engine(b) => b.edges.iter().for_each(|e| words(&[&e.verb])),
            Block::Line(b) => line_words(&b.line, &mut out),
            Block::Lanes(b) => line_words(&b.line, &mut out),
            Block::Board(b) => words(&[&b.caption]),
            Block::Ledger(b) => words(&[&b.side.matchup, &b.side.why, &b.side.plan]),
            Block::Hands(b) => b.hands.iter().for_each(|h| words(&[&h.verdict, &h.answer])),
            Block::Checklist(b) => {
                out.extend(b.items.iter().cloned());
                out.push(b.title.clone());
            }
            Block::Table(b) => out.extend(b.header.iter().chain(b.rows.iter().flatten()).cloned()),
            Block::CardNotes(b) => b.cards.iter().for_each(|c| words(&[&c.note])),
            Block::Callout(b) => words(&[&b.kind_label(), &b.text]),
            Block::Chart(b) => {
                words(&[&b.title, &b.x, &b.unit]);
                b.bars.iter().for_each(|bar| words(&[&bar.label]));
                b.series.iter().for_each(|s| words(&[&s.name]));
            }
            Block::Formula(b) => words(&[&b.math, &b.words]),
            Block::Worked(b) => {
                words(&[&b.title]);
                b.steps.iter().for_each(|s| words(&[&s.math, &s.words]));
                if let Some(result) = &b.result {
                    words(&[&result.value, &result.words]);
                }
            }
            Block::Matrix(b) => {
                words(&[&b.title, &b.rows.label, &b.cols.label]);
                out.extend(b.rows.heads.iter().chain(&b.cols.heads).chain(b.cells.iter().flatten()).cloned());
            }
            Block::Lookup(b) => words(&[&b.title]),
            Block::Stepper(b) => {
                words(&[&b.title]);
                b.frames.iter().for_each(|f| words(&[&f.words, &f.math]));
            }
            Block::Claim(b) => words(&[&b.kind_label(), &b.claim, &b.mechanism, &b.evidence, &b.consequence]),
            Block::Choice(b) => words(&[&b.why, &b.count]),
            Block::Abstract(b) => words(&[&b.text]),
            Block::Objectives(b) => {
                out.extend(b.items.iter().cloned());
                out.push(b.title.clone());
            }
            Block::Term(b) => {
                out.extend(b.also.iter().cloned());
                out.extend([b.term.clone(), b.definition.clone()]);
            }
            Block::Caption(b) => words(&[&b.text]),
            Block::Note(b) => words(&[&b.text, &b.source]),
            Block::Unknown(_) | Block::Visual(_) => {}
        }
    }
    readable(&out.join(" "))
}

/// Some words that are searched, and the same folded as a name is.
struct Body {
    text: Vec<u16>,
    folded: String,
}

impl Body {
    fn of(text: &str) -> Self {
        Self { text: text.encode_utf16().collect(), folded: guide_name_key(text) }
    }

    /// The words round where `term` first stands (`excerpt`).
    fn excerpt(&self, term: &str) -> String {
        let length = self.text.len();
        // -1 where it is not there, as Kotlin's `indexOf` says.
        let at = self.folded.find(term).map(|b| self.folded[..b].encode_utf16().count());
        let from = at.map_or(0, |a| a.saturating_sub(12)).min(length);
        let end = term.encode_utf16().count() + 40;
        let to = at.map_or(end - 1, |a| a + end).min(length);
        let words = String::from_utf16_lossy(&self.text[from..to]);
        let (before, after) = (if from == 0 { "" } else { "…" }, if to == length { "" } else { "…" });
        format!("{before}{}{after}", kotlin::trim(&words))
    }
}

/// The words of a guide, made ready the first time they are searched and not again (`GuideSearch`).
pub struct Search {
    book: Rc<GuideBook>,
    decks: Decks,
    sections: OnceCell<Vec<Vec<Body>>>,
}

impl Search {
    /// A search in `book`, whose deck is `decks`.
    #[must_use]
    pub fn new(book: Rc<GuideBook>, decks: Decks) -> Self {
        Self { book, decks, sections: OnceCell::new() }
    }

    fn deck_words(&self, cells: &Cells, counts: &HashMap<String, i32>, deck: &[String]) -> Vec<String> {
        let mut out = deck.to_vec();
        if uses_builder_grid(Some(&Block::Cells(cells.clone())), false, 0) && !deck.is_empty() {
            return out;
        }
        // Only the captions of the rows shown: a changed deck can retire a whole role.
        let copies = |name: &str| counts.get(&kotlin::lowercase(name)).copied().unwrap_or(0);
        let Decks { main, extra, side } = &self.decks;
        for (label, cards) in deck_rows(cells, &self.book, &copies, extra.as_deref(), side.as_deref(), main.as_deref())
        {
            let told = caption(cells, &label);
            out.push(label);
            if !has_guide_layout(cells) || main.is_none() {
                out.extend(once(cards));
            }
            out.push(told);
        }
        out
    }

    fn sections(&self) -> &Vec<Vec<Body>> {
        self.sections.get_or_init(|| {
            let Decks { main, extra, side } = &self.decks;
            let all = [main, extra, side].into_iter().flatten().flatten().cloned().collect();
            let deck = once(all);
            let mut counts = HashMap::new();
            for name in main.iter().flatten() {
                *counts.entry(kotlin::lowercase(name)).or_insert(0) += 1;
            }
            let words = |cells: &Cells| self.deck_words(cells, &counts, &deck);
            let of = |s: &Section| Body::of(&search_text(s, &words));
            self.book.chapters.iter().map(|c| c.sections.iter().map(of).collect()).collect()
        })
    }

    /// `guideTitles`: the contents, or what `query` finds. A chapter stays with the sections found in it, and one found by
    /// its own name comes before one that only mentions it.
    #[must_use]
    pub fn titles(&self, glossary: bool, chapter: Option<usize>, query: &str) -> Vec<Title> {
        let key = guide_name_key(query);
        let terms: Vec<&str> = key.split(space).filter(|t| !kotlin::is_blank(t)).collect();
        let mut groups: Vec<(Title, Vec<Title>)> = Vec::new();
        for (i, ch) in self.book.chapters.iter().enumerate() {
            let parent = guide_name_key(&format!("{} {}", ch.part, ch.title));
            let remaining: Vec<&str> = terms.iter().copied().filter(|t| !parent.contains(t)).collect();
            let direct = remaining.is_empty();
            let summary = (!direct && !kotlin::is_blank(&ch.summary))
                .then(|| Body::of(&readable(&ch.summary)))
                .filter(|body| remaining.iter().all(|t| body.folded.contains(t)));
            // "Mastery Arias" can match the part and a section. A part's name alone shows only its chapters.
            let needed = if direct { &terms } else { &remaining };
            let mut sections = Vec::new();
            if !terms.is_empty() || chapter == Some(i) {
                for (j, s) in ch.sections.iter().enumerate() {
                    let title = Title {
                        id: s.id.clone(),
                        text: s.title.clone(),
                        section: true,
                        matched: true,
                        ..Title::default()
                    };
                    let label = guide_name_key(&s.title);
                    let missing: Vec<&str> = needed.iter().copied().filter(|t| !label.contains(t)).collect();
                    let Some(first) = missing.first() else {
                        sections.push(title);
                        continue;
                    };
                    let body = &self.sections()[i][j];
                    if missing.iter().all(|t| body.folded.contains(t)) {
                        sections.push(Title { excerpt: body.excerpt(first), ..title });
                    }
                }
            }
            if !direct && summary.is_none() && sections.is_empty() {
                continue;
            }
            let title = Title {
                id: ch.id.clone(),
                text: ch.title.clone(),
                number: Some(i + 1),
                section: false,
                matched: direct || summary.is_some(),
                part: kotlin::trim(&ch.part).to_string(),
                excerpt: summary.map(|s| s.excerpt(remaining[0])).unwrap_or_default(),
            };
            sections.sort_by_key(|s| !s.excerpt.is_empty());
            groups.push((title, sections));
        }
        groups.sort_by_key(|(title, sections)| match title {
            t if t.matched && t.excerpt.is_empty() => 0,
            t if t.matched || sections.first().is_none_or(|s| s.excerpt.is_empty()) => 1,
            _ => 2,
        });
        let mut out = Vec::new();
        let mut last = String::new();
        for (mut title, sections) in groups {
            if title.part == last {
                title.part = String::new();
            } else {
                last.clone_from(&title.part);
            }
            out.push(title);
            out.extend(sections);
        }
        if glossary && terms.iter().all(|t| "glossary".contains(t)) {
            out.push(Title { id: GLOSSARY.into(), text: "Glossary".into(), matched: true, ..Title::default() });
        }
        out
    }
}

/// `distinct()`.
fn once(names: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    names.into_iter().filter(|n| seen.insert(n.clone())).collect()
}

/// `guideRailOpacity`: the rail comes as the first chapter's top passes from seven tenths of the room to fifteen hundredths,
/// as the published guide's does.
#[must_use]
pub fn rail_opacity(top: i32, height: i32) -> f32 {
    if height <= 0 { 0.0 } else { ((0.70 - top as f32 / height as f32) / 0.55).clamp(0.0, 1.0) }
}

#[cfg(test)]
mod tests {
    use neue_core::ai::report::book::guide_book;

    use super::*;

    const GROUPED: &str = r#"{"title":"Guide","writingStyle":"PrivateAdvice",
      "roles":[{"name":"Traps","cards":[{"card":"Tin Snare","copies":1,"note":""}]}],
      "chapters":[
        {"id":"start","title":"Why play this deck","sections":[{"id":"five","title":"Opening five"}]},
        {"id":"list","title":"The deck","part":"Fundamentals","sections":[
          {"id":"grid","title":"List","blocks":[{"type":"cells"}]},
          {"id":"turn","title":"Going first","blocks":[
            {"type":"text","text":"Count your opponent’s cards for **Kettles**. [[#draftref]]","id":"blockhash"},
            {"type":"text","text":"Count again before resolving Kettles."}]}]},
        {"id":"choices","title":"Card choices","summary":"Ratios for traps.","part":"Fundamentals","sections":[
          {"id":"monsters","title":"Monsters","blocks":[
            {"type":"choice","card":"Paper Golem","copies":1,"why":"Tribute two monsters."}]}]},
        {"id":"rules","title":"Kettles","part":"Mastery","notesHash":"underlyinghash","sections":[
          {"id":"multi","title":"Timing","blocks":[
            {"type":"callout","text":"Check the chain at resolution.","card":"Rolling Ledger"},
            {"type":"visual","of":"comparison","desk":"designmemo"}]},
          {"id":"math","title":"Levels","blocks":[{"type":"table","header":["Rank"],"rows":[["Twelve"]]}]}]}]}"#;

    fn search(json: &str, main: Option<&[&str]>) -> Search {
        let book = Rc::new(guide_book::read(Some(json)).expect("a guide"));
        let main = main.map(|m| m.iter().map(ToString::to_string).collect());
        Search::new(book, Decks { main, ..Decks::default() })
    }

    fn ids(titles: &[Title]) -> Vec<&str> {
        titles.iter().map(|t| t.id.as_str()).collect()
    }

    #[test]
    fn a_part_stands_over_its_chapters_and_changes_neither_their_numbers_nor_where_they_go() {
        let search = search(GROUPED, None);
        let all = search.titles(false, Some(1), "");
        assert_eq!(ids(&all), ["start", "list", "grid", "turn", "choices", "rules"]);
        let parts: Vec<&str> = all.iter().filter(|t| !t.section).map(|t| t.part.as_str()).collect();
        assert_eq!(parts, ["", "Fundamentals", "", "Mastery"]);
        assert_eq!(all.iter().filter_map(|t| t.number).collect::<Vec<_>>(), [1, 2, 3, 4]);
        assert_eq!(ids(&search.titles(false, Some(0), "Fundamentals")), ["list", "choices"]);
        assert_eq!(search.titles(false, Some(0), "Golem")[0].part, "Fundamentals");
    }

    #[test]
    fn a_search_finds_a_section_once_a_chapter_before_a_mention_and_nothing_a_reader_cannot_see() {
        let search = search(GROUPED, Some(&["No More Tea"]));
        let hits = |query: &str| {
            let found = search.titles(false, Some(0), query);
            found.into_iter().filter(|t| t.matched).collect::<Vec<_>>()
        };
        assert_eq!(ids(&hits("KETTLES")), ["rules", "turn"]);
        assert_eq!(hits("kettles")[1].excerpt, "…s cards for Kettles. Count again before resolving Kettles.");
        for (query, id) in [
            ("opponent's cards", "turn"),
            ("ratios", "choices"),
            ("mastery rollING timing", "multi"),
            ("twelve", "math"),
            ("tribute golem", "monsters"),
            ("tin snare", "grid"),
            ("no more tea", "grid"),
        ] {
            assert_eq!(ids(&hits(query)), [id], "{query}");
        }
        for unseen in ["PrivateAdvice", "blockhash", "draftref", "underlyinghash", "designmemo"] {
            assert!(hits(unseen).is_empty(), "{unseen}");
        }
    }

    #[test]
    fn a_fitted_list_is_searched_by_the_deck_as_it_is_and_by_its_roles_with_no_deck() {
        let fitted = GROUPED.replace(r#"{"type":"cells"}"#, r#"{"type":"cells","layout":"fitted"}"#);
        let live = search(&fitted, Some(&["Paper Golem"]));
        assert!(live.titles(false, Some(0), "Tin Snare").is_empty());
        assert_eq!(live.titles(false, Some(0), "Paper Golem").iter().filter(|t| t.id == "grid").count(), 1);
        assert_eq!(search(&fitted, None).titles(false, Some(0), "Tin Snare").last().expect("the list").id, "grid");
    }

    #[test]
    fn a_match_elsewhere_brings_its_chapter_which_is_not_itself_what_was_found() {
        let search = search(
            r#"{"title":"Guide","chapters":[
              {"id":"start","title":"Why play this deck","sections":[{"id":"five","title":"Opening five"}]},
              {"id":"lines","title":"Playing second","sections":[
                {"id":"arias","title":"Arias and Lamp Moth"},{"id":"beyond","title":"After the first turn"}]}]}"#,
            None,
        );
        let titles = |query: &str| search.titles(true, Some(0), query);
        assert_eq!(ids(&titles("  ")), ["start", "five", "lines", GLOSSARY]);
        assert_eq!(ids(&titles("  moth   AriaS ")), ["lines", "arias"]);
        for query in ["Lamp", "second Arias"] {
            assert_eq!(titles(query).iter().find(|t| t.matched).expect("a match").id, "arias");
        }
        assert_eq!(ids(&titles("playing")), ["lines"]);
        assert_eq!(ids(&titles("Gloss")), [GLOSSARY]);
    }

    #[test]
    fn the_rail_comes_with_the_first_chapter() {
        for (top, height, want) in [(0, 0, 0.0), (700, 1000, 0.0), (150, 1000, 1.0)] {
            assert!((rail_opacity(top, height) - want).abs() < 0.001, "{top} of {height}");
        }
        assert!((rail_opacity(425, 1000) - 0.5).abs() < 0.001);
        assert!((rail_opacity(0, 1000) - 1.0).abs() < 0.001);
    }

    #[test]
    fn only_a_whole_reference_is_taken_out_of_the_words() {
        assert_eq!(readable(" a [[#one]]  b [[^two]]\n[[Lamp Moth]] **c** "), "a b Lamp Moth c");
        assert_eq!(readable("[[#]] [[#a]b]] [[[#x]]"), "# #a]b [");
    }
}
