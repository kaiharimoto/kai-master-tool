//! `core/ai/evidence/Evidence.kt`: whether what Ai is about to write into a deck's guide has its numbers' proof in the
//! conversation. A percentage, odds or a probability must be one a tool computed in this conversation, or one the
//! person said; otherwise the write is refused with what to do instead ([`judge`]).
//!
//! [`sources`] reads three things of `core/ai/report/book`: the private writing style taken out of a `reader_guide`
//! answer, the person's own lines of Editor Suggestions, and the review queue's action.
//!
//! Parity lane: `ai-evidence`.

use std::sync::LazyLock;

use crate::ai::calc::calc;
use crate::ai::chat::{ChatTurn, Role};
use crate::ai::crew::knowledge_reach;
use crate::ai::memory::read_from;
use crate::ai::report::book::{book_style, reader_guide_tool, suggestions_tool};
use crate::ai::tool_spec;
use crate::ai::{crew_tools, seminar_tools, take};
use crate::json::{self, Element};
use crate::kotlin::{self, regex::Regex};

use super::ledger::{Proof, Proven, Status};
use super::numbers::{self, Claimed};

/// `Evidence.Source`: something said in the conversation a number can be read from.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    /// The tool that answered, or [`PERSON`].
    pub tool: String,
    /// What it was asked, as JSON.
    pub input: String,
    /// What it said.
    pub content: String,
}

impl Source {
    /// A source of `tool`, asked `input`, that said `content`.
    #[must_use]
    pub fn new(tool: &str, input: &str, content: &str) -> Self {
        Self { tool: tool.to_string(), input: input.to_string(), content: content.to_string() }
    }
}

/// `Evidence.PERSON`: the person, as a source.
pub const PERSON: &str = "the person";

/// `Evidence.LINE_REACH`: a playbook line run on real hands by the brain's check.
pub const LINE_REACH: &str = "line_reach";

/// `Evidence.DECK_TOOLS`: the tools whose answers depend on the deck.
pub const DECK_TOOLS: &[&str] = &[
    "hand_odds",
    "world_tool",
    "world_run",
    "code_run",
    "analyze_deck",
    "expected_winrate",
    "matchup_matrix",
    "validate_deck",
    "mapper_map",
    "mapper_starters",
    "mapper_library",
    "shootout_state",
    "shootout_results",
    "shootout_whatif",
    "field_profile",
    "field_compare",
    "deck_compare",
    "mapper_ablate",
    "deck_ratios",
    "compare_versions",
    "run_instrument",
    "shootout",
    LINE_REACH,
];

/// `Evidence.CONSULT`: an advisor's answer, an opinion.
pub const CONSULT: &str = "consult";

/// `Evidence.OPINIONS`: what one model says to another, never a source of a number: every crew tool, the advisor and
/// the helper.
#[must_use]
pub fn opinions() -> Vec<String> {
    let mut out = crew_tools::names();
    for t in [CONSULT, "delegate"] {
        if !out.iter().any(|o| o == t) {
            out.push(t.to_string());
        }
    }
    out
}

/// `Evidence.MAPPER_TOOLS`: what the Mapper counts of dealt hands vouches for a line.
pub const MAPPER_TOOLS: &[&str] =
    &["mapper_map", "mapper_starters", "mapper_library", "deck_compare", "mapper_ablate", "deck_ratios"];

/// `Evidence.QUOTED_TOOLS`: other people's words read from outside the app.
pub const QUOTED_TOOLS: &[&str] = &[
    "web_fetch",
    "web_search",
    "watch_video",
    "archetype_guide",
    "rulings",
    "browser_read",
    "browser_elements",
    "browser_screenshot",
    "course_read",
    "course_frames",
    "course_pictures",
    "replay_read",
    "course_open",
    "course_search",
    "playbook_read",
    "playbook_search",
];

/// `Evidence.quoted(s)`: someone else's words read from outside, or a free World script's output.
#[must_use]
pub fn quoted(s: &Source) -> bool {
    QUOTED_TOOLS.contains(&s.tool.as_str()) || scripted(s)
}

/// `Evidence.SCRIPT_TOOLS`: a script Ai wrote and ran free in a World.
pub const SCRIPT_TOOLS: &[&str] = &["world_run"];

/// `Evidence.scripted(s)`.
#[must_use]
pub fn scripted(s: &Source) -> bool {
    SCRIPT_TOOLS.contains(&s.tool.as_str())
}

/// `Evidence.PER_SCRIPT`: how an entry names a World script as its number's source.
pub const PER_SCRIPT: &str = "(per a World script)";

/// `Evidence.CARRIED`: the guide as it was before a write, as a source.
pub const CARRIED: &str = "the guide";

/// `Evidence.REREAD_TOOLS`: the tools that read Ai's own memory back.
pub const REREAD_TOOLS: &[&str] = &["memory_read", "recall", "session_search"];

/// `Evidence.PROOFS`: the tools whose answers the app itself works out, the only ones a number is checked by. A new tool
/// vouches for nothing until it is named here.
pub const PROOFS: &[&str] = &[
    "hand_odds",
    "calculate",
    "analyze_deck",
    "validate_deck",
    "expected_winrate",
    "matchup_matrix",
    "compare_versions",
    "side_coverage",
    "side_choose",
    "similar_cards",
    "proposals_scored",
    "world_tool",
    "run_instrument",
    "code_run",
    "field_profile",
    "field_compare",
    "ygopro_field_snapshot",
    "match_results",
    "prep_state",
    "mapper_map",
    "mapper_starters",
    "mapper_library",
    "mapper_stress",
    "mapper_solve",
    "mapper_ablate",
    "deck_compare",
    "deck_ratios",
    "shootout_state",
    "shootout_results",
    "shootout_whatif",
    "duel_solve",
    "duel_search",
    "duel_ladder",
    "duel_records",
    "duel_review",
    "eval_heldout",
    "train_status",
    "course_replays",
    "playbook_check",
    "brain_check",
    "brain_measure",
    GOLDFISH,
    LINE_REACH,
    "shootout",
];

static FACTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""action"\s*:\s*"facts""#, false));

/// Of the guide's book, the deck's facts.
fn facts(s: &Source) -> bool {
    s.tool == "reader_guide" && FACTS.contains_match_in(&s.input)
}

/// `Evidence.computed(s)`: whether the app worked `s` out, or the person said it.
#[must_use]
pub fn computed(s: &Source) -> bool {
    PROOFS.contains(&s.tool.as_str()) || s.tool == PERSON || facts(s)
}

/// `Evidence.reread(s)`: what was written before, read back: neither worked out, nor said, nor read outside, nor a
/// script's.
#[must_use]
pub fn reread(s: &Source) -> bool {
    !computed(s) && !quoted(s) && !opinions().contains(&s.tool)
}

/// `Evidence.ForBook`: what a number in the guide's book is held to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ForBook {
    /// Worked out by the app or said by the person, and the notes that stand on it.
    pub sources: Vec<String>,
    /// The answers of tools whose whole answer is a number.
    pub calculated: Vec<String>,
    /// Read outside or read back, estimates too: these stand behind words that say whose they are, and no others.
    pub heard: Vec<String>,
}

/// `Evidence.forBook(sources, notes, admitted)`: sorted by the rule [`judge`] holds the guide's entries to.
#[must_use]
pub fn for_book(sources: &[Source], notes: &[String], admitted: &dyn Fn(&Source) -> bool) -> ForBook {
    let opinions = opinions();
    let mut out = ForBook::default();
    for s in sources.iter().filter(|s| !opinions.contains(&s.tool)) {
        let code = s.tool == CODE_RUN;
        if computed(s) && (!code || (!code_of(&s.content).is_empty() && admitted(s))) {
            let bare = numbers::BARE_TOOLS.contains(&s.tool.as_str());
            let content = numbers::answer(&s.tool, &s.content).to_string();
            if bare { &mut out.calculated } else { &mut out.sources }.push(content);
        } else if !code {
            out.heard.push(s.content.clone());
        }
    }
    for note in notes {
        if plain(note) { &mut out.sources } else { &mut out.heard }.push(note.clone());
    }
    out
}

/// `Evidence.plain(text)`: whether it states its numbers as checked: neither an estimate nor said to be somebody's.
#[must_use]
pub fn plain(text: &str) -> bool {
    !numbers::is_estimate(text) && !attributed(text)
}

/// `Evidence.unsourced(texts, sources, calculated, heard)`: the numbers of the book's texts nothing stands behind.
#[must_use]
pub fn unsourced(texts: &[String], sources: &[String], calculated: &[String], heard: &[String]) -> Vec<Claimed> {
    let more = [sources, heard].concat();
    let of = |t: &String| numbers::unsourced(t, if attributed(t) { &more } else { sources }, calculated);
    texts.iter().filter(|t| !numbers::is_estimate(t)).flat_map(of).collect()
}

static ATTRIBUTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((?:per|quoted|quoting|source:|from)\s[^)]*\)|\baccording\s+to\b", true));

/// `Evidence.attributed(entry)`: whether `entry` says whose number it is.
#[must_use]
pub fn attributed(entry: &str) -> bool {
    ATTRIBUTION.contains_match_in(entry)
}

/// `Evidence.RERUNNABLE`: the tools a stale number can be computed again with, by the app alone.
pub const RERUNNABLE: &[&str] = &["hand_odds", "world_tool", "expected_winrate", "matchup_matrix"];

static LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\b(gets?\s+there|got\s+there|go(?:es)?\s+off|went\s+off|going\s+off|makes?\s+(?:the|its|this|that)\s+(?:end\s+)?board|made\s+(?:the|its|this|that)\s+(?:end\s+)?board|reach(?:es|ed)?\s+(?:the|its|this|that)\s+(?:end\s+)?board)\b",
        true,
    )
});

/// `Evidence.lineClaims(entry)`: whether `entry` claims, with a number, that a line gets there.
#[must_use]
pub fn line_claims(entry: &str) -> bool {
    LINE.contains_match_in(entry) && !numbers::claimed(entry).is_empty()
}

/// `Evidence.GOLDFISH`.
pub const GOLDFISH: &str = "goldfish";

static GOLDFISH_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""name"\s*:\s*"goldfish""#, false));

/// `Evidence.goldfish(s)`: the goldfish's answer, by its own name or through `world_tool`.
#[must_use]
pub fn goldfish(s: &Source) -> bool {
    s.tool == GOLDFISH || (s.tool == "world_tool" && GOLDFISH_NAME.contains_match_in(&s.input))
}

/// `Evidence.simulated(s)`: whether `s` played the deck's written effects out.
#[must_use]
pub fn simulated(s: &Source) -> bool {
    goldfish(s) || MAPPER_TOOLS.contains(&s.tool.as_str()) || s.tool == LINE_REACH
}

/// `Evidence.CODE_RUN`.
pub const CODE_RUN: &str = "code_run";

static CODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^code ([A-Za-z][A-Za-z0-9_]*@\d+) #([0-9a-f]{12})$", false));

/// `Evidence.codeOf(content)`: the package line `code_run` writes, as "name@v#hash"; empty when none.
#[must_use]
pub fn code_of(content: &str) -> String {
    CODE.find(content).map(|m| format!("{}#{}", m.group(1), m.group(2))).unwrap_or_default()
}

/// `Evidence.codeLine(name, version, hash)`.
#[must_use]
pub fn code_line(name: &str, version: i32, hash: &str) -> String {
    format!("code {name}@{version} #{}", take(hash, 12))
}

/// `Evidence.byCode(p)`: whether `p` stands on Ai's own code.
#[must_use]
pub fn by_code(p: &Proven) -> bool {
    p.proofs.iter().any(|x| !x.code.is_empty())
}

/// `Evidence.proofWords(p)`: how a proof is said wherever it shows.
#[must_use]
pub fn proof_words(p: &Proof) -> String {
    if p.code.is_empty() {
        let input = if (3..=80).contains(&kotlin::length(&p.input)) { format!(" {}", p.input) } else { String::new() };
        format!("computed by the app: {}{input}", p.tool)
    } else {
        format!("computed by Ai's code ({})", p.code.split('#').next().unwrap_or(""))
    }
}

/// `Evidence.codeOff(ledger)`: every checked entry Ai's code vouched for made stale.
#[must_use]
pub fn code_off(ledger: &[Proven]) -> Vec<Proven> {
    ledger
        .iter()
        .map(|p| {
            if p.status == Status::Checked && by_code(p) {
                Proven {
                    status: Status::Stale,
                    note: "Ai's code is not counted as a proof now".to_string(),
                    ..p.clone()
                }
            } else {
                p.clone()
            }
        })
        .collect()
}

/// `Evidence.unmounted(ledger, mounted)`: every checked entry whose package is no longer in use made stale.
#[must_use]
pub fn unmounted(ledger: &[Proven], mounted: &[String]) -> Vec<Proven> {
    ledger
        .iter()
        .map(|p| {
            if p.status == Status::Checked && p.proofs.iter().any(|x| !x.code.is_empty() && !mounted.contains(&x.code))
            {
                Proven {
                    status: Status::Stale,
                    note: "its package of Ai's code is no longer in use".to_string(),
                    ..p.clone()
                }
            } else {
                p.clone()
            }
        })
        .collect()
}

static LIBRARY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\blibrary ([0-9a-f]{12})\b", false));

/// `Evidence.libraryOf(content)`: the library fingerprint a goldfish answer names, or empty.
#[must_use]
pub fn library_of(content: &str) -> String {
    LIBRARY.find(content).map(|m| m.group(1).to_string()).unwrap_or_default()
}

/// The rate an entry claims, said back by the check that judges it: the entry's own word, and no proof of it.
static CLAIMS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"claims \d{1,3} %", false));

/// `Evidence.unproved(text, names)`: `text` with the numbers taken out of those of `names` that state a rate. A cup called "about
/// 62% ours" would else prove one, wherever the answer of a check names it. A name with no rate in it stands as it is.
#[must_use]
pub fn unproved(text: &str, names: &[String]) -> String {
    let mut rated: Vec<&String> = Vec::new();
    for name in names {
        if !rated.contains(&name) && !numbers::values(name, false).is_empty() {
            rated.push(name);
        }
    }
    rated.sort_by_key(|name| std::cmp::Reverse(kotlin::length(name)));
    rated.into_iter().fold(text.to_string(), |said, name| {
        let bare: String = name
            .chars()
            .map(|c| if u16::try_from(u32::from(c)).is_ok_and(kotlin::is_digit) { '#' } else { c })
            .collect();
        said.replace(name.as_str(), &bare)
    })
}

/// `Evidence.workedOut(content)`: what `prep_state` worked out. What stands above its countdown (the event's name and notes,
/// the field's name) and the opponents' names of the rounds were written by somebody, Ai too, and prove nothing.
#[must_use]
pub fn worked_out(content: &str) -> String {
    let below = content.rsplit_once("\nCountdown:\n").map_or("", |(_, below)| below);
    kotlin::lines(below).into_iter().filter(|l| !l.starts_with("At the event: ")).collect::<Vec<_>>().join("\n")
}

/// `Evidence.sources(turns)`: every tool answer and every word of the person's in `turns`, newest first.
#[must_use]
pub fn sources(turns: &[ChatTurn]) -> Vec<Source> {
    // `associateBy`: the last call of an id wins.
    let calls: Vec<_> = turns.iter().flat_map(ChatTurn::tool_uses).collect();
    let call_of = |id: &str| calls.iter().rev().find(|c| c.id == id).copied();
    let mut out: Vec<Source> = Vec::new();
    for t in turns {
        if t.is_tool_results() {
            for r in t.tool_results().into_iter().filter(|r| !r.is_error) {
                let call = call_of(&r.id);
                let content = read_from::without(knowledge_reach::without(&r.content));
                let name = r.name.strip_prefix("mcp__neue__").unwrap_or(&r.name);
                let input = call.map(|c| json::to_text(&Element::Object(c.input.clone()))).unwrap_or_default();
                let arg = |key: &str| call.and_then(|c| tool_spec::string(&c.input, key));
                let starts = |mark: &str| kotlin::trim_start(content).starts_with(mark);
                if seminar_tools::names().iter().any(|n| n == name) {
                    let said = spoken(content);
                    if !kotlin::is_blank(&said) {
                        out.push(Source::new(PERSON, &input, &said));
                    }
                } else if name == "reader_guide" && arg("action") == Some(suggestions_tool::READ) {
                    let said = suggestions_tool::person_lines(content);
                    if !kotlin::is_blank(&said) {
                        out.push(Source::new(PERSON, &input, &said));
                    }
                } else if name == "reader_guide"
                    && (arg("action") == Some(reader_guide_tool::REVIEW_QUEUE)
                        || starts("{\"review_queue\":true")
                        || arg("for") == Some("writing_style")
                        || starts("{\"private_writing_style\":true"))
                {
                    // A passage under review proves nothing, nor the private style: neither is a source.
                } else if name == "reader_guide" {
                    out.push(Source::new(name, &input, &book_style::without_preference(content)));
                } else if name == "brain_check" {
                    out.push(Source::new(name, &input, &CLAIMS.replace(content, "claims a rate")));
                } else if name == "prep_state" {
                    out.push(Source::new(name, &input, &worked_out(content)));
                } else {
                    out.push(Source::new(name, &input, content));
                }
            }
            out.extend(t.person_words().iter().map(|w| Source::new(PERSON, "", w)));
        } else if t.role == Role::User && !kotlin::is_blank(&t.person_text()) {
            out.push(Source::new(PERSON, "", &t.person_text()));
        }
    }
    out.reverse();
    out
}

static HIT_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new("^seminar:[^ ]+ \u{2014} ", false));
static SPEECH_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^\\[[0-9]+(:[0-9][0-9])+(\u{2013}[0-9]+(:[0-9][0-9])+)?\\] You: \"", false));

/// `Evidence.spoken(content)`: the lines of a seminar's answer the person said, and nothing they did.
#[must_use]
pub fn spoken(content: &str) -> String {
    kotlin::lines(content)
        .into_iter()
        .map(|l| HIT_PREFIX.replace(l, ""))
        .filter(|l| SPEECH_LINE.contains_match_in(l))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `Evidence.Verdict`.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// `Words`: no number in it that needs a proof.
    Words,
    /// `Proved`: every number found; what the ledger keeps.
    Proved(Proven),
    /// `Refused`: a number nobody computed, with what to do instead.
    Refused(String),
}

/// The statuses of a record a check computed, weakest first.
const COMPUTED: [Status; 3] = [Status::Contradicted, Status::Stale, Status::Checked];

fn rank(s: Status) -> usize {
    COMPUTED.iter().position(|c| *c == s).map_or(usize::MAX, |i| i)
}

/// `Evidence.judge(entry, sources, deck, now, carried, admitted)`: `entry` judged against `sources`, each claimed number
/// traced to the newest source that computed it. `admitted` says whether a `code_run` answer may vouch.
#[must_use]
pub fn judge(
    entry: &str,
    sources: &[Source],
    deck: &str,
    now: i64,
    carried: &[Proven],
    admitted: &dyn Fn(&Source) -> bool,
) -> Verdict {
    judged(entry, entry, sources, deck, now, carried, admitted)
}

/// The sentences of `text`, a line's end being one's too.
pub(crate) fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut from = 0;
        for (at, end) in line.char_indices().filter(|(_, c)| matches!(c, '.' | '!' | '?')) {
            let after = at + end.len_utf8();
            if line[after..].starts_with(kotlin::is_whitespace_char) {
                out.push(kotlin::trim(&line[from..after]));
                from = after;
            }
        }
        out.push(kotlin::trim(&line[from..]));
    }
    out
}

/// [`judge`], where only the numbers of `new`, some of the entry's own sentences, are asked for.
#[allow(clippy::too_many_lines)]
pub(crate) fn judged(
    entry: &str,
    new: &str,
    sources: &[Source],
    deck: &str,
    now: i64,
    carried: &[Proven],
    admitted: &dyn Fn(&Source) -> bool,
) -> Verdict {
    let claims = numbers::claimed(new);
    if claims.is_empty() {
        return Verdict::Words;
    }
    let line = line_claims(entry);
    let opinions = opinions();
    let (heard, passed): (Vec<&Source>, Vec<&Source>) = sources.iter().partition(|s| {
        let unadmitted = s.tool == CODE_RUN && (code_of(&s.content).is_empty() || !admitted(s));
        !(opinions.contains(&s.tool) || unadmitted)
    });
    let pool: Vec<&Source> = if line { heard.into_iter().filter(|s| simulated(s)).collect() } else { heard };
    let mut proofs: Vec<Proof> = Vec::new();
    let mut missing: Vec<Claimed> = Vec::new();
    let ours: Vec<&Source> = pool.iter().copied().filter(|s| computed(s)).collect();
    let mut any_quoted = false;
    let mut status = Status::Checked;
    let keep = |proofs: &mut Vec<Proof>, s: &Source, c: &Claimed| {
        let deck_of = if DECK_TOOLS.contains(&s.tool.as_str()) || s.tool == GOLDFISH || facts(s) { deck } else { "" };
        // What hangs on no deck is never asked again, only read again: each number needs words that hold it.
        let held = |p: &Proof| !deck_of.is_empty() || numbers::found(c, &values_in(&s.tool, &p.excerpt));
        if !proofs.iter().any(|p| p.tool == s.tool && p.input == s.input && held(p)) {
            proofs.push(Proof {
                tool: s.tool.clone(),
                input: s.input.clone(),
                excerpt: excerpt(&s.tool, &s.content, c),
                at: now,
                deck: deck_of.to_string(),
                library: if simulated(s) { library_of(&s.content) } else { String::new() },
                code: if s.tool == CODE_RUN { code_of(&s.content) } else { String::new() },
            });
        }
    };
    for c in &claims {
        if let Some(s) = ours.iter().find(|s| numbers::found(c, &values_of(s))) {
            keep(&mut proofs, s, c);
            continue;
        }
        if pool.iter().any(|s| reread(s) && numbers::found(c, &values_of(s))) {
            let records: Vec<&Proven> = carried
                .iter()
                .filter(|r| {
                    COMPUTED.contains(&r.status)
                        && !r.proofs.is_empty()
                        && numbers::found(c, &numbers::values(&r.entry, false))
                })
                .collect();
            if !records.is_empty() {
                for p in records.iter().flat_map(|r| r.proofs.iter()) {
                    if !proofs.contains(p) {
                        proofs.push(p.clone());
                    }
                }
                // `minBy`: the first of the weakest.
                let mut all: Vec<Status> = records.iter().map(|r| r.status).collect();
                all.push(status);
                status = all.iter().copied().fold(all[0], |a, b| if rank(b) < rank(a) { b } else { a });
                continue;
            }
        }
        match pool.iter().find(|s| (quoted(s) || reread(s)) && numbers::found(c, &values_of(s))) {
            None => missing.push(c.clone()),
            Some(q) => {
                any_quoted = true;
                keep(&mut proofs, q, c);
            }
        }
    }
    let estimate = numbers::is_estimate(entry);
    let unattributed = any_quoted && !attributed(entry) && !estimate;
    let written = || missing.iter().map(|c| format!("\u{201c}{}\u{201d}", c.written)).collect::<Vec<_>>().join(", ");
    if missing.is_empty() && unattributed {
        Verdict::Refused(refused_quoted(&proofs))
    } else if missing.is_empty() {
        let s = if any_quoted && !estimate {
            Status::Quoted
        } else if any_quoted {
            Status::Estimate
        } else {
            status
        };
        Verdict::Proved(Proven { entry: entry.to_string(), proofs, status: s, checked_at: now, note: String::new() })
    } else if estimate {
        Verdict::Proved(Proven {
            entry: entry.to_string(),
            proofs,
            status: Status::Estimate,
            checked_at: now,
            note: String::new(),
        })
    } else if line {
        Verdict::Refused(format!(
            "Not written: a line's or a hand's percentage \u{2014} that it gets there, goes off or makes the board \u{2014} is held to the goldfish, which plays the deck's written effects through the engine, and nothing in this conversation from it computed {}. Run it (world_tool goldfish, with the deck and a target fx_target names) and write the number it gives; or write the line without the number; or mark it \u{201c}(estimate)\u{201d}. A world_run simulation cannot vouch for a line.{}",
            written(),
            passed_over(&missing, &passed)
        ))
    } else {
        Verdict::Refused(format!(
            "Not written: the guide keeps only numbers a check computed, and nothing in this conversation computed {}. Compute it first (hand_odds, calculate, or an instrument with world_tool) and write it then; or write the entry without the number; or, if it is your judgment, say so in the entry with \u{201c}(estimate)\u{201d}. A number read in a guide, a page or a video is written as its author's: \u{201c}(per <author>)\u{201d}.{}",
            written(),
            passed_over(&missing, &passed)
        ))
    }
}

/// Where a number that is `missing` did stand and why that is no proof, so that whoever saw it there does not leave it out: another agent's
/// or model's report, or a script of Ai's own. Nothing where it stood nowhere.
fn passed_over(missing: &[Claimed], passed: &[&Source]) -> String {
    let gave = |code: bool| {
        let mut of = passed.iter().filter(|s| (s.tool == CODE_RUN) == code);
        of.any(|s| missing.iter().any(|c| numbers::found(c, &numbers::values(&s.content, code))))
    };
    let mut out = String::new();
    if gave(false) {
        out += " An agent, an advisor or a helper said it, and one model's word proves nothing to another: compute it again here, \
                and it is written.";
    }
    if gave(true) {
        out += " Your own code printed it (code_run), and that is no proof here: compute it again with hand_odds, calculate or an \
                instrument, and it is written.";
    }
    out
}

/// The tools of `proofs` that `keep` says, each once.
fn distinct_tools(proofs: &[Proof], keep: impl Fn(&Proof) -> bool) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for p in proofs {
        if keep(p) && !out.contains(&p.tool.as_str()) {
            out.push(&p.tool);
        }
    }
    out
}

fn refused_quoted(proofs: &[Proof]) -> String {
    let outside = distinct_tools(proofs, |p| QUOTED_TOOLS.contains(&p.tool.as_str()));
    let back = distinct_tools(proofs, |p| {
        reread(&Source { tool: p.tool.clone(), input: p.input.clone(), content: String::new() })
    });
    let script = distinct_tools(proofs, |p| SCRIPT_TOOLS.contains(&p.tool.as_str()));
    let mut why: Vec<String> = Vec::new();
    if !outside.is_empty() {
        why.push(format!(
            "{} only read that number in someone else's words \u{2014} it is their claim, not a check of ours",
            outside.join(", ")
        ));
    }
    if !script.is_empty() {
        why.push(format!(
            "{} only printed that number from a script written in a World \u{2014} the app has not checked it; write it \u{201c}{PER_SCRIPT}\u{201d}, or compute it with an instrument (world_tool, run_instrument) or hand_odds",
            script.join(", ")
        ));
    }
    if !back.is_empty() {
        why.push(format!(
            "{} only read that number back from what was written before \u{2014} a number of the guide's own that no check of ours computed, or someone else's written down",
            back.join(", ")
        ));
    }
    format!(
        "Not written: {}. Say whose it is in the entry, \u{201c}(per <author>, <where>)\u{201d}, and it is kept as quoted; or compute it yourself (hand_odds, calculate, world_tool) and write that; or write the entry without the number.",
        why.join("; and ")
    )
}

/// `Evidence.valuesOf(s)`: the probabilities `s` states: a script's every number, and of a calculation its answer.
#[must_use]
pub fn values_of(s: &Source) -> Vec<f64> {
    values_in(&s.tool, &s.content)
}

/// What of `content` counts as a number that `tool` gave.
fn values_in(tool: &str, content: &str) -> Vec<f64> {
    numbers::values(numbers::answer(tool, content), numbers::BARE_TOOLS.contains(&tool))
}

/// The few lines of `content` around where `claim`'s number stands. A calculation is kept whole, for its answer comes last.
fn excerpt(tool: &str, content: &str, claim: &Claimed) -> String {
    if tool == "calculate" {
        return take(content, calc::MAX_LENGTH + 100);
    }
    let lines = kotlin::lines(content);
    let at = lines
        .iter()
        .position(|l| numbers::found(claim, &numbers::values(l, false)))
        .or_else(|| lines.iter().position(|l| numbers::found(claim, &numbers::values(l, true))));
    let pick: &[&str] = match at {
        None => &lines[..lines.len().min(3)],
        Some(at) => &lines[at.saturating_sub(1)..(at + 2).min(lines.len())],
    };
    around(tool, &pick.join("\n"), claim)
}

/// The most of a text that is kept as a proof.
const KEPT: usize = 400;

/// The first of `text` that is kept, or where `claim`'s number stands past it, as much from a word nearer to the number.
fn around(tool: &str, text: &str, claim: &Claimed) -> String {
    let first = take(text, KEPT);
    let holds = |of: &str| numbers::found(claim, &values_in(tool, of));
    if first.len() == text.len() || holds(&first) || !holds(text) {
        return first;
    }
    let mut from = 0;
    while let Some(next) = text.get(from + take(&text[from..], KEPT / 2).len()..).and_then(|rest| rest.find(' ')) {
        from += take(&text[from..], KEPT / 2).len() + next + 1;
        let part = take(&text[from..], KEPT);
        if holds(&part) {
            return part;
        }
    }
    first
}
