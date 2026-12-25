//! Teaching Ai on Shootout (`ShootoutTeachViews.kt`): the four steps with where each stands, the line over a hand, Ai's answer in
//! a supervised session, its one question or the person's own note on the hand just answered, and the calibration set's exam.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::shootout::bench::shootout_words as words;
use neue_core::shootout::model::trial::Stratum;
use neue_core::shootout::store::shootout_log::{COMPARE, LEFT, StoredTrial};
use neue_core::shootout::teach::hand_kinds::HandKind;
use neue_core::shootout::teach::teach_steps::{StepState, TeachAction, TeachStep};
use neue_core::{kotlin, prep};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};

use super::hands::How;
use super::setup::READ;
use super::{GOES, OPENS, PLAIN, PRIMARY, Sheet, TRUST, trust};
use crate::ai::interview;
use crate::ai::marked;
use crate::shell::App;
use crate::shootout::{Mode, NoteOn, Shootouts, View, answer_of, judge_problem};

/// The note on the hand just answered.
pub(super) const NOTE: &str = "shootout:in:note";
/// A step, by its number.
const STEP: &str = "shootout:step:";
const INTERVIEW: &str = "shootout:interview";
const RUBRIC: &str = "shootout:rubric";
const NOTE_ON: &str = "shootout:note:on";
const CANCEL: &str = "shootout:note:cancel";
const ACCEPT: &str = "shootout:accept";
const KEEP: &str = "shootout:note:keep";
const BACK: &str = "shootout:exam:back";
const APPRENTICE: &str = "shootout:exam:apprentice";

/// A step moved on; the last is the trust panel's.
pub(super) fn act(s: &mut Shootouts, app: &mut App, action: TeachAction) {
    if action == TeachAction::Trust { trust::open(s, app) } else { s.act(app, action) }
}

pub(super) fn chose(app: &mut App, name: &str) -> bool {
    if name == INTERVIEW {
        interview::start(app);
        return true;
    }
    app.with(|s: &mut Shootouts, app| {
        if let Some(number) = name.strip_prefix(STEP) {
            let steps = s.teach.progress.as_ref().map(|p| p.steps.as_slice()).unwrap_or_default();
            let action = steps.iter().find(|step| step.number.to_string() == number).map(|step| step.action);
            if let Some(action) = action {
                // The fourth step's own is always the trust panel, where judging alone is switched on.
                act(s, app, if number == "4" { TeachAction::Trust } else { action });
            }
            return true;
        }
        match name {
            RUBRIC => app.open_dialog(trust::Rubric::default()),
            NOTE_ON => s.note_on_last(),
            CANCEL => s.teach.note = None,
            KEEP => s.send_note(),
            ACCEPT => s.accept(),
            BACK => s.view = View::Setup,
            APPRENTICE => s.act(app, TeachAction::Apprentice),
            _ => return false,
        }
        true
    })
}

/// A step's own word, short enough to stand beside it on a phone.
fn short(step: &TeachStep) -> &'static str {
    match (step.number, step.action, step.state) {
        (4, ..) => "Trust",
        (_, TeachAction::Exam, _) => "Exam",
        (_, TeachAction::Calibration, StepState::Done) => "New set",
        (.., StepState::NotStarted) => "Begin",
        (.., StepState::InProgress) => "Continue",
        _ => "Again",
    }
}

/// A kind of hand as a line begins with it: "Going first with a starter, interaction from them".
pub(super) fn sentence(kind: HandKind) -> String {
    let words = kind.words();
    format!("Going {}", words.strip_prefix("going ").unwrap_or(&words))
}

/// The same by its key; the key where it is none.
pub(super) fn sentence_of(key: &str) -> String {
    HandKind::parse(Some(key)).map_or_else(|| key.to_string(), sentence)
}

/// A kept hand in the order it was shown: the turn's draw, when it is one of the hand, last and marked.
fn shown(hand: &[i32], draw: Option<i32>) -> Vec<(i32, bool)> {
    let mut cards: Vec<(i32, bool)> = hand.iter().map(|id| (*id, false)).collect();
    if let Some(at) = draw.and_then(|draw| hand.iter().position(|id| *id == draw)) {
        let (id, _) = cards.remove(at);
        cards.push((id, true));
    }
    cards
}

impl Sheet<'_> {
    /// `TeachSetup`: the four steps, in order, and what of the rubric there is.
    pub fn teach_steps(&self) -> Node {
        let (kit, s) = (self.kit, self.s);
        let ai = marked(kit, self.app, 14.0, false);
        let about = format!(
            "Four steps, in order. {} learns from your answers and is measured against them; you stay the judge.",
            self.name
        );
        let mut page = vec![self.row(8.0, vec![kit.section("Teach"), ai]), self.words(&about)];
        page.push(match &s.teach.progress {
            None => kit.working(&format!("Reading what {} has learned", self.name), None),
            Some(progress) => {
                let next = progress.next().map(|step| step.number);
                let steps = progress.steps.iter().map(|step| self.step(step, next == Some(step.number)));
                self.column(0.0, steps.collect()).with(Modifier::FillMaxWidth)
            }
        });
        page.extend(judge_problem(self.app).map(|why| self.medium(&why, None)));
        let tell = format!("Tell {} how you judge (interview)", self.name);
        let more = vec![self.act(&tell, GOES, INTERVIEW), self.act("The rubric", OPENS, RUBRIC)];
        page.push(self.flush(self.flow_middle((16.0, 8.0), more)));
        self.held(READ, 10.0, page)
    }

    /// `StepRow`: its numeral, its name and where it stands, the counts under them. The next one's action is the page's.
    fn step(&self, step: &TeachStep, next: bool) -> Node {
        let kit = self.kit;
        let name = if next { self.medium(&step.name, Some(1)) } else { self.lines(&step.name, false, 1) };
        let status =
            if next { kit.label("Next", false) } else { kit.label(&step.status, step.state == StepState::NotStarted) };
        let said = self.column(
            2.0,
            vec![self.row(8.0, vec![name.weighted(1.0, false), status]), self.lines(&step.words, false, 2)],
        );
        let mut row = vec![kit.label(&format!("{:02}", step.number), !next), said.weighted(1.0, true)];
        if !next {
            let sitting = self.sitting();
            let off = self.s.thinking || sitting.is_some();
            row.push(self.act_unless(short(step), PLAIN, &format!("{STEP}{}", step.number), off, sitting.as_deref()));
        }
        let down = self.px(10.0);
        self.row(if self.phone { 12.0 } else { 16.0 }, row)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
    }

    /// `TeachBanner`: how this session teaches, what Ai has done alone, and the way to a note on the last hand.
    /// That way is not here where it is `folded` with the reasons.
    pub fn teach_banner(&self, folded: bool) -> Option<Node> {
        let (teach, name) = (&self.s.teach, self.name);
        let audit = self.s.dealt.is_some() && self.s.audits();
        let parts: Vec<String> = [
            teach.place().map(|_| "Calibration set \u{b7} judged blind".to_string()),
            (teach.mode == Mode::Apprentice).then(|| format!("Apprentice \u{b7} {name} is predicting silently")),
            (teach.mode == Mode::Supervised)
                .then(|| format!("You see {name}'s answer first, so your answers count a little less")),
            (teach.solo > 0 || teach.audits > 0)
                .then(|| format!("{name} judged {} alone \u{b7} {} back to you", teach.solo, teach.audits)),
            teach.routing.then(|| format!("{name} is judging a hand of a kind it has earned")),
            audit.then(|| format!("An audit: {name} judged this hand; you judge it blind")),
        ]
        .into_iter()
        .flatten()
        .collect();
        let notes = teach.last_answered.is_some() && !folded;
        if !self.ai || parts.is_empty() && !notes {
            return None;
        }
        let mut row = vec![self.lines(&parts.join(" \u{b7} "), true, 2).weighted(1.0, true)];
        if notes && teach.note.is_none() {
            row.push(self.act("Note on the last hand", OPENS, NOTE_ON));
        }
        Some(self.row(12.0, row).with(Modifier::FillMaxWidth))
    }

    /// `AskCard`: Ai's one question about the hand just answered, or a note of the person's own. The hand stands in it, since the
    /// next is already on the page.
    pub fn note_card(&self) -> Option<Node> {
        let note: &NoteOn = self.s.teach.note.as_ref()?;
        let shown = note.shown.as_ref().map(|t| self.asked_hand(t));
        let mut page = Vec::new();
        if let Some(question) = &note.question {
            let asks = self.kit.label("asks about the hand you just answered", true);
            page.push(self.row(8.0, vec![marked(self.kit, self.app, 14.0, false), asks]));
            page.extend(shown);
            if let (Some(ai), Some(you)) = (&note.ai_said, &note.you_said) {
                page.push(self.words(&format!("It said {ai}; you said {you}.")));
            }
            page.push(self.medium(question, None));
        } else {
            page.push(self.kit.section("A note on the hand you just answered"));
            page.extend(shown);
        }
        let asked = note.question.is_some();
        let blank = kotlin::is_blank(&note.draft);
        let row = vec![
            self.field(NOTE, if asked { "Your answer, in a line" } else { "What decided it" }).weighted(1.0, true),
            self.act(if asked { "Skip" } else { "Cancel" }, PLAIN, CANCEL),
            self.act_unless("Keep", PRIMARY, KEEP, blank, Some("Write a line first")),
        ];
        page.push(self.row(8.0, row).with(Modifier::FillMaxWidth));
        page.push(self.quiet(&format!(
            "It goes with that hand into the examples {} is shown; notes that keep coming back are offered for the rubric.",
            self.name
        )));
        let down = self.px(12.0);
        Some(self.column(8.0, page).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)]))
    }

    /// `AskedHand`: a kept hand as small card art, its situation over it.
    fn asked_hand(&self, t: &StoredTrial) -> Node {
        let mut strips: Vec<(&str, Vec<(i32, bool)>)> = Vec::new();
        strips.extend(t.opponent.as_ref().map(|hand| ("Their hand", shown(hand, t.their_turn_draw))));
        if t.kind == COMPARE {
            strips.push(("This hand", shown(&t.left, None)));
            strips.push(("Or this hand", shown(&t.right, None)));
        } else {
            strips.push(("Your hand", shown(&t.hand, t.turn_draw)));
        }
        let (width, gap, apart) = if self.phone { (26.0, 3.0, 12.0) } else { (44.0, 4.0, 24.0) };
        let strips = strips.into_iter().enumerate().map(|(which, (words, cards))| {
            let cards = cards
                .into_iter()
                .enumerate()
                .map(|(i, (id, draw))| self.hand_card(id, width, draw.then_some("Draw"), How::read(6 + which), i));
            self.column(4.0, vec![self.kit.label(words, false), Node::row(self.px(gap), Bias::START, cards.collect())])
        });
        let strips = self.flow((apart, 8.0), strips.collect());
        let of = Stratum::ENTRIES.into_iter().find(|of| of.name() == t.stratum);
        let mut page: Vec<Node> = of.map(|of| self.words(words::situation(of))).into_iter().collect();
        page.push(strips);
        self.column(6.0, page)
    }

    /// Why nothing begins while Ai sits its exam.
    pub fn sitting(&self) -> Option<String> {
        self.s.teach.exam_running().then(|| format!("{} is sitting its exam", self.name))
    }

    /// `VerdictBox`: in a supervised session Ai's answer and its reason, taken with a key or corrected by any other. As tall
    /// while it judges as once it has, so that the hands never move when its answer comes.
    pub fn verdict(&self, alone: bool) -> Option<Node> {
        let (s, kit) = (self.s, self.kit);
        if s.teach.mode != Mode::Supervised || !self.ai {
            return None;
        }
        let whole =
            |words: Node| Node::row(0, Bias::CENTER, vec![words.weighted(1.0, true)]).with(Modifier::FillMaxWidth);
        let inside = if let Some(verdict) = &s.teach.verdict {
            let answer = answer_of(verdict).map(|answer| {
                let key = if self.phone { String::new() } else { format!("{} \u{b7} ", words::key_of(answer)) };
                format!("{key}{}", words::label(answer, alone))
            });
            let side = verdict.prefer.as_deref();
            let side = side
                .map(|side| (if side == LEFT { "\u{2190} the left hand" } else { "the right hand \u{2192}" }).into());
            let answer = answer.or(side).unwrap_or_else(|| "?".to_string());
            let mut said = vec![self.medium(&format!("says {answer}"), Some(1)).weighted(1.0, false)];
            said.extend(verdict.sure.map(|sure| self.lines(words::certainty(sure), true, 1)));
            let mut row = vec![marked(kit, self.app, 14.0, false), self.row(8.0, said).weighted(1.0, true)];
            row.push(self.act("Accept", PRIMARY, ACCEPT));
            if !self.phone {
                row.extend(self.key(DeskAction::ShootoutAccept));
            }
            let mut page = vec![self.row(8.0, row).with(Modifier::FillMaxWidth)];
            page.extend(verdict.why.as_ref().map(|why| self.lines(&format!("\u{201c}{why}\u{201d}"), false, 2)));
            self.column(4.0, page)
        } else if s.teach.judging {
            let waits = "is judging this hand. Answer whenever you like: an answer before it lands is blind.";
            whole(self.lines(&format!("{} {waits}", self.name), false, 3))
        } else {
            let none = format!("{} has no answer for this hand.", self.name);
            whole(self.lines(s.teach.trouble.as_deref().unwrap_or(&none), true, 3))
        };
        let (tall, down) = (self.px(if self.phone { 92.0 } else { 76.0 }), self.px(8.0));
        let across = if s.teach.verdict.is_some() { Bias::START } else { Bias::CENTER };
        Some(Node::stack((Bias::START, across), vec![inside]).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(tall),
            Modifier::Padding(0, down, 0, down),
        ]))
    }

    /// `ExamView`: what Ai's exam on a calibration set came to.
    pub fn exam(&self) -> Node {
        let (kit, s) = (self.kit, self.s);
        let about = format!(
            "{} answers the calibration set you just judged, each hand blind: shown only the hands you had answered before \
             it, your rubric and the model as it stood before the set. Agreement is counted within one step of your \
             answer.",
            self.name
        );
        let head = self.row(8.0, vec![marked(kit, self.app, 14.0, false), self.title("The first exam", 1)]);
        let mut page = vec![self.held(READ, 8.0, vec![head, self.words(&about)])];
        match &s.teach.exam {
            None => page.push(self.words("No calibration set to answer.")),
            Some(exam) => {
                if let Some(problem) = &exam.problem {
                    page.push(self.medium(problem, None));
                } else if exam.running {
                    let so_far = [
                        Some(format!("{} of {} answered", exam.done, exam.of)),
                        exam.left_ms.map(time_left),
                        (exam.failed > 0).then(|| format!("{} not judged", exam.failed)),
                    ];
                    page.push(kit.working(&so_far.into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} "), None));
                } else {
                    if exam.of == 0 {
                        page.push(self.medium(s.teach.trouble.as_deref().unwrap_or("No hand was judged."), None));
                    } else {
                        let share = prep::pct(exam.agreed as f64 / exam.of as f64);
                        page.push(self.title(&format!("{} of {} · {share}", exam.agreed, exam.of), 1));
                        let failed =
                            if exam.failed > 0 { format!(" \u{b7} {} not judged", exam.failed) } else { String::new() };
                        page.push(self.words(&format!("hands agreed with you, within one step{failed}")));
                    }
                    let wide = self.px(if self.phone { 220.0 } else { 360.0 });
                    let kinds = exam.by_kind.iter().map(|(kind, agreed, n)| {
                        let said = self.words(&sentence_of(kind)).outside(vec![Modifier::WidthIn(wide, INFINITY)]);
                        let row = vec![said, self.lines(&format!("{agreed} of {n}"), false, 1)];
                        Node::row(self.px(16.0), Bias::START, row)
                    });
                    page.push(self.column(4.0, kinds.collect()));
                    page.push(self.quiet(
                        "One exam is a first reading, not a verdict: a kind opens only once enough hands agree that the \
                         bottom of its range clears your bar. Apprentice sessions add to it without asking anything of \
                         you.",
                    ));
                }
            }
        }
        let sitting = self.sitting();
        let does = vec![
            self.act("Back", PLAIN, BACK),
            self.act_unless("Trust panel", OPENS, TRUST, sitting.is_some(), sitting.as_deref()),
            self.act_unless(
                "Begin an apprentice session",
                PRIMARY,
                APPRENTICE,
                sitting.is_some() || s.thinking,
                sitting.as_deref(),
            ),
        ];
        page.push(self.flush(self.row(12.0, does)));
        self.scrolls(16.0, page)
    }
}

/// `timeLeft`.
fn time_left(ms: i64) -> String {
    match (ms + 30_000) / 60_000 {
        _ if ms < 45_000 => "under a minute left".to_string(),
        ..=1 => "about a minute left".to_string(),
        minutes => format!("about {minutes} minutes left"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_hand_stands_as_it_was_shown_the_turn_s_draw_last() {
        assert_eq!(shown(&[1, 2, 1], Some(1)), [(2, false), (1, false), (1, true)], "one copy of it");
        assert_eq!(shown(&[1, 2], Some(3)), [(1, false), (2, false)]);
        assert_eq!(shown(&[1, 2], None), [(1, false), (2, false)]);
    }

    #[test]
    fn a_step_s_word_is_what_a_press_does_now() {
        let step = |number, action, state| TeachStep {
            number,
            name: String::new(),
            state,
            status: String::new(),
            words: String::new(),
            action,
            label: String::new(),
        };
        let said = |n, a, s| short(&step(n, a, s));
        assert_eq!(said(1, TeachAction::Calibration, StepState::NotStarted), "Begin");
        assert_eq!(said(1, TeachAction::Calibration, StepState::InProgress), "Continue");
        assert_eq!(said(1, TeachAction::Calibration, StepState::Done), "New set");
        assert_eq!(said(1, TeachAction::Exam, StepState::InProgress), "Exam");
        assert_eq!(said(2, TeachAction::Apprentice, StepState::Done), "Again");
        assert_eq!(said(4, TeachAction::Trust, StepState::NotStarted), "Trust");
    }
}
