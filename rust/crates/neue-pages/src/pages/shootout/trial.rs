//! A hand to judge (`TrialView`, `WhyView`): the situation and how far the session has come, the hands, the card being read,
//! the one question and its five answers, and why, if the person likes to say.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::model::card::CardId;
use neue_core::shootout::bench::shootout_reasons as reasons;
use neue_core::shootout::bench::shootout_run::SESSION_MS;
use neue_core::shootout::bench::shootout_words as words;
use neue_core::shootout::bench::trial_draws::Shown as Hand;
use neue_core::shootout::model::trial::{Answer, Stratum};
use neue_core::shootout::store::shootout_log::{RATE, StoredTrial};
use neue_kit::grounds::Ground;
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;

use super::hands::{CARD, CHOICE, DRAW_MINE, DRAW_THEIRS, How, Tap};
use super::setup::READ;
use super::{OPENS, PLAIN, PRIMARY, Sheet, chord, tall};
use crate::builder::Form;
use crate::shell::{App, Menu, Room, Row, SWIPE};
use crate::shootout::{Shootouts, View, WhyAsk, answer_of, chose_left};

/// The surprise question's few words.
pub(super) const WHY: &str = "shootout:in:why";
const ANSWER: &str = "shootout:answer:";
/// The answers of the hand a first visit is shown, which answer nothing.
const STILL: &str = "shootout:still:";
const TAG: &str = "shootout:tag:";
/// The word they are behind on a low phone.
pub(super) const REASONS: &str = "shootout:reasons";
/// A note that has a phone's page to itself.
const NOTE_PAGE: &str = "scroll:shootout:note";
const STOP_HERE: &str = "shootout:stop:here";
const CARRY_ON: &str = "shootout:carry-on";
const SKIP: &str = "shootout:why:skip";
const DONE: &str = "shootout:why:done";

pub(super) fn chose(app: &mut App, name: &str) -> bool {
    app.with(|s: &mut Shootouts, _| {
        if let Some(at) = name.strip_prefix(ANSWER) {
            let Some(answer) = at.parse::<usize>().ok().and_then(|at| words::SCALE.get(at)) else { return false };
            if s.view == View::Versus { s.versus_answer(*answer) } else { s.answer(*answer) }
        } else if let Some(tag) = name.strip_prefix(TAG) {
            s.toggle_tag(tag);
        } else if let Some(side) = name.strip_prefix(CHOICE) {
            s.prefer(side == "l");
        } else {
            let versus = s.view == View::Versus;
            match name {
                DRAW_MINE | DRAW_THEIRS if versus => s.versus_draw(name == DRAW_THEIRS),
                DRAW_MINE | DRAW_THEIRS => s.draw(name == DRAW_THEIRS),
                STOP_HERE if versus => s.versus_stop(),
                STOP_HERE => s.stop(),
                CARRY_ON => s.carry_on(),
                SKIP | DONE => s.close_why(name == DONE),
                _ => return false,
            }
        }
        true
    })
}

/// `noteAlone`: whether a note, or Ai's question, has a phone's page to itself; the hand after it waits, and no key answers it
/// unseen.
pub(super) fn note_alone(app: &App, s: &Shootouts) -> bool {
    app.builder.form.phone() && s.view == View::Trial && s.teach.note.is_some() && s.asking.is_none()
}

/// The answer kept in `t`, in words.
fn you_said(t: &StoredTrial, alone: bool) -> String {
    if t.kind != RATE {
        let which = if chose_left(t) { "first" } else { "second" };
        return format!("You chose the {which} hand.");
    }
    let answer = words::SCALE.into_iter().find(|a| Some(a.name()) == t.answer.as_deref());
    answer.map(|a| format!("You answered: {}.", words::label(a, alone))).unwrap_or_default()
}

/// The reasons a hand went as it did and the note on the last one, where the page has no room for them (B1054).
pub(super) fn reasons_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    let s = app.held::<Shootouts>()?;
    let decided = s.marks.decisive.map(|id| {
        let card = app.builder.cards.by_id(CardId(id)).map_or_else(|| id.to_string(), |card| card.name.clone());
        format!("Decided by {card}")
    });
    let mut rows = vec![Row::head(decided.unwrap_or_else(|| "Tap the card that decided it".to_string()))];
    let alone = s.stand.as_ref().is_none_or(crate::shootout::Stand::alone);
    rows.extend(reasons::tags_for(alone).iter().map(|tag| {
        let does = move |app: &mut App| app.with(|s: &mut Shootouts, _| s.toggle_tag(tag));
        Row::new(*tag, reasons::words(tag), does).chosen(s.marks.tags.iter().any(|t| t == tag))
    }));
    if app.settings().ai.enabled && s.teach.last_answered.is_some() && s.teach.note.is_none() {
        let does = |app: &mut App| app.with(|s: &mut Shootouts, _| s.note_on_last());
        rows.push(Row::new("note", "Note on the last hand\u{2026}", does).apart(true));
    }
    // The card its first line asks for is pressed with the menu open: that press counts.
    Some(Menu { beneath: Some(CARD), ..Menu::new("shootoutreasons", at, rows) })
}

impl Sheet<'_> {
    pub fn trial(&self, room: Room) -> Node {
        self.trial_with(room, false)
    }

    /// The same, the reasons and the note on the last hand behind one word where it is `folded`: on a phone where the hands would
    /// lose a row without it (B1054).
    fn trial_with(&self, room: Room, folded: bool) -> Node {
        let s = self.s;
        // A phone has no room for a note, or for Ai's question, beside a hand to be judged: one thing at a time.
        if note_alone(self.app, s)
            && let Some(note) = self.note_card()
        {
            let across = self.px(12.0);
            return Node::column(0, Bias::START, vec![note])
                .outside(vec![
                    Modifier::FillMaxSize,
                    Modifier::Padding(across, 0, across, 0),
                    Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(NOTE_PAGE)),
                ])
                .named(NOTE_PAGE);
        }
        // The question about the hand just answered stands though the last one left the screen while Ai judged alone.
        let of_asked =
            s.asking.as_ref().and_then(|a| Stratum::ENTRIES.into_iter().find(|of| of.name() == a.trial.stratum));
        let Some(stratum) = s.dealt.as_ref().map(|dealt| dealt.proposal.stratum()).or(of_asked) else {
            let judging = format!("{} is judging a hand of a kind it has earned", self.name);
            return self.working(if s.teach.routing { &judging } else { "Choosing a hand" });
        };
        let mut above = self.situation(words::situation(stratum), &self.progress());
        above.extend(self.teach_banner(folded));
        if s.lasted >= SESSION_MS {
            above.push(self.long_enough(false));
        }
        if let Some((_, said)) = &s.fatigue {
            let stop = self.act("Stop here", PLAIN, STOP_HERE);
            let on = self.act("Carry on", PLAIN, CARRY_ON);
            above.push(self.flow((12.0, 4.0), vec![self.words(said), stop, on]));
        }
        let alone = self.alone();
        if let Some(asking) = &s.asking {
            return self.asked(above, asking, alone, room);
        }
        let Some(dealt) = &s.dealt else { return self.working("Choosing a hand") };
        let mut below = Vec::new();
        below.extend(self.note_card());
        if s.teach.note.is_none() {
            below.push(self.reading_strip(self.last_said(alone, folded).as_deref()));
        }
        below.extend(self.verdict(alone));
        if dealt.rates() {
            let question = self.words(words::question(alone));
            below.push(if folded { self.why_folded(question) } else { question });
            let shown = s.teach.verdict.as_ref().filter(|_| self.ai).and_then(answer_of);
            below.push(self.answers(s.thinking, alone, ANSWER, shown));
            if !folded {
                below.push(self.why(&s.marks.tags, s.marks.decisive, alone));
            }
        } else {
            let this =
                |words, side| self.act_unless(words, PLAIN, &format!("{CHOICE}{side}"), s.thinking, Some("Thinking"));
            let ask = self.words("Which would you rather open with?").weighted(1.0, true);
            let row = vec![ask, this("← This one", 'l'), this("This one →", 'r')];
            below.push(self.row(12.0, row).with(Modifier::FillMaxWidth));
        }
        if !self.phone && self.kit.has_keys() {
            below.push(self.keys_line(!dealt.rates(), alone));
        }
        if self.phone && !folded && dealt.rates() {
            let (mine, theirs) = (dealt.mine(s.drawn.0), dealt.theirs(s.drawn.1));
            if self.short(&mine, theirs.as_ref(), self.left(&above, &below, room)) {
                return self.trial_with(room, true);
            }
        }
        self.filled(above, below, room, |size| {
            if dealt.rates() {
                let how = How { which: 0, roles: true, deciding: s.marks.decisive, tap: Tap::Marks };
                let theirs = dealt.theirs(s.drawn.1);
                self.swiped(self.rated(&dealt.mine(s.drawn.0), theirs.as_ref(), how, size), alone)
            } else {
                self.compared(dealt, size)
            }
        })
    }

    /// The hands' box: a finger across it answers, and the answer it would give is said over them.
    pub fn swiped(&self, hands: Node, alone: bool) -> Node {
        let mut parts = vec![hands];
        if let Some(answer) = self.page.hint {
            let (across, down) = (self.px(12.0), self.px(6.0));
            parts.push(self.medium(words::label(answer, alone), Some(1)).outside(vec![
                Modifier::Ground(Ground::Over(self.kit.colors.paper)),
                Modifier::Padding(across, down, across, down),
            ]));
        }
        Node::stack((Bias::CENTER, Bias::START), parts).with(Modifier::FillMaxSize).named(format!("{SWIPE}shootout"))
    }

    /// Round a trial, either side and at its top and foot, and between its parts.
    fn edges(&self) -> (i32, i32, i32) {
        let (across, down, gap) = if self.phone { (12.0, 10.0, 8.0) } else { (32.0, 16.0, 12.0) };
        (self.px(across), self.px(down), self.px(gap))
    }

    /// What `above` and `below` leave of `room` for the hands, dp.
    fn left(&self, above: &[Node], below: &[Node], room: Room) -> (f32, f32) {
        let (across, down, gap) = self.edges();
        let width = (room.width - 2 * across).max(0);
        let taken: i32 = above.iter().chain(below).map(|node| tall(node, width) + gap).sum();
        let height = (room.height - 2 * down - taken).max(0);
        (width as f32 / self.kit.density, height as f32 / self.kit.density)
    }

    /// `above`, then what is left of `room` for the hands, then `below`: a hand is as large as it can be.
    pub fn filled(
        &self,
        above: Vec<Node>,
        below: Vec<Node>,
        room: Room,
        hands: impl FnOnce((f32, f32)) -> Node,
    ) -> Node {
        let (across, down, gap) = self.edges();
        let hands = hands(self.left(&above, &below, room));
        let mut parts = above;
        parts.push(hands.outside(vec![Modifier::FillMaxWidth]).weighted(1.0, true));
        parts.extend(below);
        Node::column(gap, Bias::START, parts)
            .outside(vec![Modifier::FillMaxSize, Modifier::Padding(across, down, across, down)])
    }

    /// The situation, and how far the session has come.
    pub fn situation(&self, situation: &str, progress: &str) -> Vec<Node> {
        let title = self.title(situation, 2).weighted(1.0, true);
        if self.phone {
            let row = Node::row(self.px(16.0), Bias::END, vec![title]).with(Modifier::FillMaxWidth);
            return vec![row, self.lines(progress, true, 2)];
        }
        let row = vec![title, self.lines(progress, true, 1)];
        vec![Node::row(self.px(16.0), Bias::END, row).with(Modifier::FillMaxWidth)]
    }

    /// Ten minutes in, the words in what room its action leaves. `off` while nothing can be stopped.
    pub fn long_enough(&self, off: bool) -> Node {
        let words = self.words("Ten minutes in: a good place to stop. Every answer is kept.").weighted(1.0, false);
        self.row(12.0, vec![words, self.act_unless("Stop and see the results", PLAIN, STOP_HERE, off, None)])
    }

    /// `progressWords`: a calibration set's while one runs, else the stop rule's.
    fn progress(&self) -> String {
        let s = self.s;
        let mut parts = Vec::new();
        if let Some((at, of)) = s.teach.place() {
            parts.push(format!("Hand {at} of {of} · calibration"));
        } else {
            parts.extend(s.settled.as_ref().map(|k| {
                let enough = if k.enough { " · enough to stop" } else { "" };
                format!("{} of {} cards known within ±{} points{enough}", k.known, k.of, k.half_width as i64)
            }));
            parts.push(format!("{} this session", words::hands(s.answers)));
        }
        if s.lasted >= 60_000 {
            parts.push(format!("{} min", s.lasted / 60_000));
        }
        parts.join(" · ")
    }

    /// `ReadingStrip`: the card being read, under the hands.
    /// Where none is, `said` and how one is read.
    pub fn reading_strip(&self, said: Option<&str>) -> Node {
        let card = self.s.reading.and_then(|id| self.app.builder.cards.by_id(CardId(id)));
        let said = match card {
            Some(card) => {
                let text = self.lines(&card.description.replace('\n', " "), false, 2);
                self.column(2.0, vec![self.kit.label(&card.name, false), text])
            }
            None if said.is_some() => self.quiet(&format!("{} Hold a card to read it.", said.unwrap_or_default())),
            None if self.phone => {
                self.quiet("Hold a card to read it. Swipe right for a win, left for a loss, up for a coin flip.")
            }
            None if self.touch => self.quiet("Hold a card to read it."),
            None => self.quiet("Hover a card to read it."),
        };
        Node::stack((Bias::START, Bias::START), vec![said])
            .outside(vec![Modifier::FillMaxWidth, Modifier::Height(self.px(56.0))])
    }

    /// `lastSaid`: what a finger is told where no card is being read: that its note was kept, or the answer it gave, which a
    /// swipe says nothing of, and where a note on it is written while that way is `folded` with the reasons.
    fn last_said(&self, alone: bool, folded: bool) -> Option<String> {
        let s = self.s;
        if !self.touch {
            return None;
        }
        if s.teach.noted {
            return Some("Your note is kept with that hand.".to_string());
        }
        let id = s.teach.last_answered.as_ref()?;
        let kept = s.log.as_ref()?.trials.iter().rev().find(|t| t.id == *id)?;
        let way = if folded && self.ai { " Note on the last hand is under Why." } else { "" };
        Some(you_said(kept, alone) + way)
    }

    /// A first visit's answers: the scale, still.
    pub fn still_answers(&self, alone: bool) -> Node {
        self.answers(true, alone, STILL, None)
    }

    /// The scale of a hand being judged.
    pub fn answer_scale(&self, thinking: bool, alone: bool) -> Node {
        self.answers(thinking, alone, ANSWER, None)
    }

    /// `AnswerScale`: the five answers, best to worst, each a word and its band in tens, under its key at a desk; Ai's own, once
    /// it is shown, under its name.
    fn answers(&self, off: bool, alone: bool, prefix: &str, ai: Option<Answer>) -> Node {
        let one = |(i, answer): (usize, &Answer)| {
            let label = words::label(*answer, alone);
            let mut head = Vec::new();
            if !self.phone {
                head.push(self.kit.label(&words::key_of(*answer).to_string(), false));
            }
            let chosen = ai == Some(*answer);
            // A phone's place has room for the band or Ai's name, not both side by side.
            if !chosen || !self.phone {
                head.push(self.kit.label(words::band(*answer), true));
            }
            if chosen && !self.phone {
                head.push(Node::space().weighted(1.0, true));
            }
            if chosen {
                head.push(self.kit.label(self.name, false));
            }
            let most = if self.phone { 2 } else { 1 };
            let said = if chosen { self.medium(label, Some(most)) } else { self.lines(label, false, most) };
            let parts = vec![self.row(8.0, head).with(Modifier::FillMaxWidth), said];
            // A fifth of an upright phone is no room for "Plays through" on one line: it has two there, and less round them (B131).
            let (across, down) = match (self.phone, self.app.builder.form == Form::Phone { tall: true }) {
                (true, true) => (4.0, 3.0),
                (true, false) => (6.0, 8.0),
                (false, _) => (12.0, 8.0),
            };
            let (across, down) = (self.px(across), self.px(down));
            Node::column_along(0, Along::Between, Bias::START, parts)
                .outside(vec![
                    Modifier::FillMaxSize,
                    Modifier::Press(Press::new(format!("{prefix}{i}")).caption(label).unless(off, None)),
                    Modifier::Padding(across, down, across, down),
                ])
                .weighted(1.0, true)
        };
        let (gap, tall) = if self.phone { (4.0, 64.0) } else { (8.0, 72.0) };
        Node::row(self.px(gap), Bias::START, words::SCALE.iter().enumerate().map(one).collect())
            .outside(vec![Modifier::FillMaxWidth, Modifier::Height(self.px(tall))])
    }

    /// `WhyRow`: the reasons the hand went as it did, and the card that decided it. They explain a rating and never move one.
    fn why(&self, tags: &[String], decisive: Option<i32>, alone: bool) -> Node {
        let label = self.kit.section("Why, if you like");
        let mut row = vec![label.outside(vec![Modifier::Padding(0, 0, self.px(4.0), 0)])];
        row.extend(reasons::tags_for(alone).iter().map(|tag| {
            let on = tags.iter().any(|t| t == tag);
            let press = Press::new(format!("{TAG}{tag}")).caption(if on { "Take it off" } else { "Why it went so" });
            self.kit.action(reasons::words(tag), ActionStyle { toggled: Some(on), ..PLAIN }).pressing(press)
        }));
        let decided = decisive.map(|id| format!("Decided by {}", self.card(id)));
        let ask = if self.touch { "Tap the card that decided it" } else { "Click the card that decided it" };
        let said = self.lines(decided.as_deref().unwrap_or(ask), decided.is_none(), 1);
        row.push(said.outside(vec![Modifier::Padding(self.px(6.0), 0, 0, 0)]));
        self.flow_middle((6.0, 6.0), row)
    }

    /// The question, and at its end the word that opens the reasons and the note on the last hand; how many are given after it.
    fn why_folded(&self, question: Node) -> Node {
        let marks = &self.s.marks;
        let given = marks.tags.len() + usize::from(marks.decisive.is_some());
        let word = if given == 0 { "Why".to_string() } else { format!("Why \u{b7} {given}") };
        let press = Press::new(REASONS).caption("The reasons, and a note on the last hand");
        let style = ActionStyle { toggled: (given > 0).then_some(true), ..OPENS };
        let row = vec![question.weighted(1.0, true), self.kit.action(&word, style).pressing(press)];
        self.row(12.0, row).with(Modifier::FillMaxWidth)
    }

    /// `KeysLine`: the trial's keys, read from the table, where there are keys (B123).
    fn keys_line(&self, compares: bool, alone: bool) -> Node {
        let key = |action| chord(action).unwrap_or_default();
        let mut row = Vec::new();
        let mut say = |keys: &str, words: &str| {
            row.extend(self.cap(keys));
            row.push(self.kit.label(words, true));
        };
        if compares {
            say(&format!("{} {}", key(DeskAction::ShootoutLeft), key(DeskAction::ShootoutRight)), "choose");
        } else {
            say(&format!("{}–{}", key(DeskAction::ShootoutAnswer1), key(DeskAction::ShootoutAnswer5)), "answer");
        }
        say(&key(DeskAction::ShootoutDrawMine), if alone { "draw" } else { "draw for you" });
        if !alone {
            say(&key(DeskAction::ShootoutDrawTheirs), "for them");
        }
        if !compares {
            let bricked = key(DeskAction::ShootoutTagBricked);
            let rest = [DeskAction::ShootoutTagInterrupted, DeskAction::ShootoutTagOutResourced].map(key);
            say(&if alone { bricked } else { format!("{bricked} {}", rest.join(" ")) }, "why");
            say(&key(DeskAction::ShootoutDeciding), "the card that decided it");
        }
        say(&key(DeskAction::ShootoutResults), "results");
        say("Esc", "stop");
        self.flow((6.0, 4.0), row)
    }

    /// `WhyView`: the hand just answered stands again, with one short "why?".
    fn asked(&self, above: Vec<Node>, asking: &WhyAsk, alone: bool, room: Room) -> Node {
        let t = &asking.trial;
        let rated = t.kind == RATE;
        let mut above = above;
        above.push(self.title(&asking.question, 3));
        above.push(self.words(&you_said(t, alone)));
        let mut below = Vec::new();
        if rated {
            below.push(self.why(&asking.tags, asking.decisive, alone));
        }
        // The words are Kotlin's; the card they name is one everybody plays.
        let hint = "A few words, if you like: “they had Imperm for my only starter”";
        below.push(self.field(WHY, hint).outside(vec![Modifier::WidthIn(0, self.px(READ))]));
        let mut does = vec![self.act("Skip", PLAIN, SKIP), self.act("Done", PRIMARY, DONE)];
        if !self.phone && self.kit.has_keys() {
            does.extend(self.key(DeskAction::ShootoutStart));
            does.push(self.kit.label("done", true));
            does.extend(self.cap("Esc"));
            does.push(self.kit.label("skip", true));
        }
        below.push(self.flush(self.row(8.0, does)));
        self.filled(above, below, room, |size| {
            if rated {
                let hand = Hand { opening: t.hand.clone(), drawn: Vec::new(), draw: None, shifted: false };
                let how = How { which: 4, roles: true, deciding: asking.decisive, tap: Tap::Marks };
                return self.hand(&hand, how, size, self.between());
            }
            let named = |which: &str, ids: &[i32]| self.lines(&format!("{which}: {}", self.names(ids)), false, 2);
            self.column(8.0, vec![named("First", &t.left), named("Second", &t.right)])
        })
    }

    /// A hand's cards by name.
    pub fn names(&self, ids: &[i32]) -> String {
        ids.iter().map(|id| self.card(*id)).collect::<Vec<_>>().join(", ")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_field_s_name_is_one_of_the_page_s() {
        assert!(super::WHY.starts_with(super::super::FIELD));
    }
}
