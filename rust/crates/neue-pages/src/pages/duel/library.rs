//! The library of replays (`DuelReplay.kt`'s `ReplayLibrary`): the duel in play kept as one, one opened, or one let go; and
//! over them how the finished duels against Ai ended, and Ai's against itself.

use neue_core::duel::coach::misplay_rate::{self, MarkCount, Month};
use neue_core::duel::record::duel_scores::{self, MatchScore, Score};
use neue_core::duel::text::hand_words;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::charts;
use super::duels::Duels;
use super::replay_bar::points;
use super::replays::{self, ReplayInfo};
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote, written};
use crate::shell::{After, App, Dialog, Field};

const TITLE: &str = "Replays";
const NAME: &str = "duel:library:name";
const KEEP: &str = "duel:library:keep";
const WATCH: &str = "duel:library:watch:";
const DELETE: &str = "duel:library:delete:";
/// The tally's columns: who Ai played, how it went, what Ai saw, what they saw, who went first (`TALLY_WEIGHTS`).
const TALLY: [f32; 5] = [0.9, 1.1, 1.1, 1.1, 1.2];

/// "Replays".
#[derive(Default)]
struct Library {
    /// What the duel in play is to be called.
    name: String,
    writing: Option<Writing>,
}

/// Opens it, once, over the duel whose holder is `duels`.
pub(super) fn open(app: &mut App, duels: &mut Duels) {
    if crate::GUESTS_ALONE {
        return;
    }
    let titled = |d: &dyn Dialog| d.title(app) == TITLE;
    if app.top_dialog().is_some_and(titled) {
        return;
    }
    duels.open_library(&app.waker);
    app.open_dialog(Library::default());
}

impl Library {
    fn wrote(&mut self, app: &mut App, wrote: Wrote) -> bool {
        let Some(writing) = &self.writing else { return false };
        match wrote {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Changed => self.name = writing.field.text().to_string(),
            Wrote::Done => {
                self.keep(app);
                self.writing = Some(Writing::new(NAME, "", false));
            }
        }
        true
    }

    fn takes(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(input));
        self.wrote(app, wrote)
    }

    fn keep(&mut self, app: &mut App) {
        let name = std::mem::take(&mut self.name);
        told(app, |duels, app| duels.save_replay(app, &name));
    }

    /// The duel in play, and what it is kept as.
    fn in_play(&self, kit: &Kit, duels: &Duels) -> Node {
        let (said, caret) = written(self.writing.as_ref(), NAME, &self.name);
        let field = kit
            .field_typed(said, Some("The duel in play"), "Its name", caret, None)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(NAME))])
            .named(NAME);
        // A networked duel still going is two people's: kept once it has ended.
        let why = duels.keep_refusal();
        let primary = ActionStyle { primary: true, disabled: why.is_some(), ..ActionStyle::default() };
        let keep = Press::new(KEEP).unless(why.is_some(), why);
        let keep = kit.action("Keep the duel", primary).pressing(keep);
        Node::row(kit.px((tokens().grid.unit * 2) as f32), Bias::END, vec![field.weighted(1.0, true), keep])
            .with(Modifier::FillMaxWidth)
    }
}

/// Something done to the duel by the dialog, and what it has to say said over the dialog.
pub(super) fn told<R>(app: &mut App, does: impl FnOnce(&mut Duels, &mut App) -> R) -> R {
    app.with(|duels: &mut Duels, app| {
        let answer = does(duels, app);
        for words in duels.unsaid.drain(..).chain(duels.problem.take()) {
            app.note(words);
        }
        answer
    })
}

/// What Ai is called (`AiState.name`).
pub(crate) fn ai_name(app: &App) -> &str {
    app.assistant()
}

/// `TallyHead`: the columns' names, or one over them all.
fn tally_head(kit: &Kit, cells: &[&str]) -> Node {
    let unit = tokens().grid.unit as f32;
    let row = cells.iter().enumerate().map(|(i, words)| {
        let share = if cells.len() == 1 { 1.0 } else { TALLY[i] };
        kit.label(words, false).weighted(share, true)
    });
    Node::row(kit.px(unit * 2.0), Bias::START, row.collect())
        .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, kit.px(unit), 0, kit.px(unit))])
}

/// `ResultsTable`: a row for each person and setting; a sentence on a phone, where five columns do not fit.
fn results_table(kit: &Kit, scores: &[Score], ai: &str, phone: bool) -> Node {
    let saw = format!("{ai} saw");
    let head: &[&str] = if phone { &["Against people"] } else { &["Against", "Result", &saw, "They saw", "First"] };
    let mut rows = vec![tally_head(kit, head)];
    for score in scores {
        let mut said = Vec::new();
        if phone {
            said.push(kit.words(&duel_scores::words(score, ai), false, false));
        } else {
            let cells = duel_scores::cells(score, ai);
            let row = [&cells.against, &cells.result, &cells.ai_saw, &cells.they_saw, &cells.first];
            let row = row
                .into_iter()
                .zip(TALLY)
                .enumerate()
                .map(|(i, (words, share))| kit.words(words, false, i != 0).weighted(share, true));
            said.push(Node::row(kit.px(8.0), Bias::START, row.collect()).with(Modifier::FillMaxWidth));
            said.extend(cells.note.as_ref().map(|note| kit.words(note, false, true)));
        }
        rows.push(
            Node::column(kit.px(2.0), Bias::START, said)
                .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, kit.px(6.0), 0, kit.px(6.0))]),
        );
    }
    Node::column(0, Bias::START, rows).with(Modifier::FillMaxWidth)
}

/// `MatchesTable`: Ai against itself, a sentence a pairing.
fn matches_table(kit: &Kit, matches: &[MatchScore]) -> Node {
    let unit = kit.px(tokens().grid.unit as f32);
    let mut rows = vec![tally_head(kit, &["Ai vs Ai"])];
    rows.extend(matches.iter().map(|m| {
        kit.words(&duel_scores::match_words(m), false, false)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, unit, 0, unit)])
    }));
    Node::column(0, Bias::START, rows).with(Modifier::FillMaxWidth)
}

/// Ai's games counted, its name over them; none before there is one.
fn tallies(kit: &Kit, app: &App, duels: &Duels) -> Option<Node> {
    let results = &duels.records.results;
    let (scores, matches) = (duel_scores::ai_against(results, None, false), duel_scores::ai_vs_ai(results));
    if scores.is_empty() && matches.is_empty() {
        return None;
    }
    let ai = ai_name(app);
    let mut parts = vec![crate::ai::marked(kit, app, 14.0, false)];
    if !scores.is_empty() {
        parts.push(results_table(kit, &scores, ai, app.builder.form.phone()));
    }
    if !matches.is_empty() {
        parts.push(matches_table(kit, &matches));
    }
    Some(Node::column(kit.px((tokens().grid.unit * 2) as f32), Bias::START, parts).with(Modifier::FillMaxWidth))
}

/// What of a folder cannot be read, and that it is left alone.
fn left(kit: &Kit, n: usize, (one, some): (&str, &str), folder: &str) -> Option<Node> {
    let what = if n == 1 { one } else { some };
    let words = format!("{what} in duel/{folder} cannot be read by this version ({n}). Each file is left as it is.");
    (n > 0).then(|| kit.words(&words, false, true))
}

/// The chart's months: the last year (`MAX_MONTHS`).
const MAX_MONTHS: usize = 12;

/// `MisplayChart`: the person's mistakes and blunders per hundred decisions judged, a bar a month, its count under it; and how
/// many of its reviews do not compare with the others.
fn misplay_chart(kit: &Kit, months: &[Month], before: usize) -> Node {
    let shown = &months[months.len().saturating_sub(MAX_MONTHS)..];
    let top = shown.iter().map(|m| m.range().1).fold(10.0, f64::max);
    let bars = shown.iter().map(|m| {
        let bar = Node::space().outside(vec![
            Modifier::Width(kit.px(52.0)),
            Modifier::Height(kit.px(72.0)),
            Modifier::Draw(charts::misplays(kit, m, top)),
        ]);
        let count = kit.label(&format!("{}/{}", m.misplays, m.decisions), true);
        let said = vec![kit.label(&points(m.rate()), false), bar, kit.label(&m.label(), false), count];
        Node::column(0, Bias::CENTER, said).outside(vec![Modifier::Width(kit.px(52.0))])
    });
    let about = "Mistakes and blunders per 100 of your decisions, judged by the app's own search from your view of the \
                 table; the line is the range the count allows.";
    let mut parts = vec![
        kit.words("Your misplays by month", true, false),
        kit.words(about, false, true),
        Node::row(kit.px(10.0), Bias::END, bars.collect()),
    ];
    parts.extend((before > 0).then(|| kit.words(&misplay_rate::before_words(before), false, false)));
    Node::column(kit.px(tokens().grid.unit as f32), Bias::START, parts).with(Modifier::FillMaxWidth)
}

/// What its review found, in a line.
fn reviewed(duels: &Duels, r: &ReplayInfo, before: &[&str]) -> Option<String> {
    let book = duels.review_of(&r.id)?;
    let more = if !book.fits(i32::try_from(r.steps).unwrap_or(i32::MAX), &r.print) {
        " (edited since: review it again)"
    } else if !book.complete {
        " (stopped part way)"
    } else if before.contains(&r.id.as_str()) {
        " (from before the search was mended: review it again)"
    } else {
        ""
    };
    Some(format!("Reviewed: {}{more}", MarkCount::of(book, None).words()))
}

fn row(kit: &Kit, app: &App, duels: &Duels, r: &ReplayInfo, before: &[&str]) -> Node {
    let unit = tokens().grid.unit as f32;
    let mut about = vec![replays::dated(app, r.saved), hand_words::steps(r.entries)];
    about.extend((!r.decks.is_empty()).then(|| r.decks.clone()));
    about.extend(r.parent.as_ref().map(|_| "a what-if".to_string()));
    let mut said = vec![kit.words(&r.name, false, false), kit.words(&about.join(" \u{b7} "), false, true)];
    said.extend(reviewed(duels, r, before).map(|words| kit.words(&words, false, false)));
    let goes = ActionStyle { goes: true, ..ActionStyle::default() };
    let deletes = kit.action("Delete", ActionStyle::default());
    Node::row(
        kit.px(unit * 2.0),
        Bias::CENTER,
        vec![
            Node::column(0, Bias::START, said).weighted(1.0, true),
            deletes.pressing(Press::new(format!("{DELETE}{}", r.id))),
            kit.action("Watch", goes).pressing(Press::new(format!("{WATCH}{}", r.id))),
        ],
    )
    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, kit.px(unit), 0, kit.px(unit))])
}

impl Dialog for Library {
    fn title(&self, _: &App) -> String {
        TITLE.into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let words = "Every duel can be kept and watched again, a step, a phase or a turn at a time, either way \u{2014} \
                     and edited, noted, or played on from any point.";
        Some(words.into())
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let duels = app.held::<Duels>()?;
        // Between its parts the space doubles.
        let mut parts = Vec::new();
        if duels.game.is_some() {
            parts.extend([self.in_play(kit, duels), Node::space()]);
        }
        if let Some(tallies) = tallies(kit, app, duels) {
            parts.extend([tallies, Node::space()]);
        }
        let (months, before) = (duels.misplays(app), duels.judged_before());
        if !months.is_empty() {
            parts.extend([misplay_chart(kit, &months, before.len()), Node::space()]);
        }
        let library = &duels.library;
        if library.is_reading() && library.replays.is_empty() {
            parts.push(kit.words("Reading the replays kept\u{2026}", false, true));
        } else if library.replays.is_empty() {
            parts.push(kit.words("No replays yet. Keep a duel above and it is here to watch.", false, true));
        }
        let rows = library.replays.iter().map(|r| row(kit, app, duels, r, &before)).collect();
        parts.push(Node::column(0, Bias::START, rows).with(Modifier::FillMaxWidth));
        parts.extend(left(kit, library.unread, ("One replay", "Some replays"), "replays"));
        parts.extend(left(kit, duels.records.unread(), ("One result", "Some results"), "records"));
        let gap = kit.px(tokens().grid.line as f32);
        Some(Node::column(gap, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        if name == NAME {
            self.writing = Some(Writing::new(NAME, &self.name, false));
        } else if name == KEEP {
            self.keep(app);
        } else if let Some(id) = name.strip_prefix(DELETE) {
            told(app, |duels, _| duels.delete_replay(id));
        } else if let Some(id) = name.strip_prefix(WATCH)
            && told(app, |duels, _| duels.open_replay(id, None))
        {
            return After::Closes;
        }
        After::Stays
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.takes(app, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}
