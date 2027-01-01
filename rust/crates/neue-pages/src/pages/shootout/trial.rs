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
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, kotlin_round, measure};
use neue_kit::press::Press;

use super::hands::{CARD, CHOICE, DRAW_MINE, DRAW_THEIRS, FIRST_HAND, How, SECOND_HAND, Tap};
use super::setup::READ;
use super::{ASKS, HANDS_UP, OPENS, PLAIN, PRIMARY, Sheet, chord, tall};
use crate::builder::Form;
use crate::shell::{App, Menu, Room, Row, SWIPE};
use crate::shootout::{Dealt, Shootouts, View, WhyAsk, answer_of, chose_left};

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
/// An answer's own line, a finger's least, in dp.
const ANSWER_ROW: f32 = 44.0;
/// The least height a hand's cards are read in, dp, and the box a page too short for that scrolls in.
const LEAST_HAND: f32 = 96.0;
const TRIAL: &str = "scroll:shootout:trial";
/// A card's words in the strip they are read in, by its passcode.
const READ_ON: &str = "scroll:shootout:read:";
/// The words of the card being read, over the title of two hands lying down: a press puts them away.
const READ_AWAY: &str = "shootout:strip:away";
/// The strip a card is read in, and the same on a phone lying down, which holds a line more and the top of the next, in dp.
const READ_STRIP: f32 = 56.0;
const READ_LYING: f32 = 88.0;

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
                READ_AWAY => s.reading = None,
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
pub(super) fn you_said(t: &StoredTrial, alone: bool) -> String {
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

/// The hands' side and what is asked beside it, on a phone lying down: how wide each is, how high the hands, and whether their
/// side is drawn up.
struct Lying {
    left: i32,
    asks: i32,
    height: i32,
    drawn_up: bool,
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
        let mut above = self.situation(words::situation(stratum), &self.progress(), room);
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
        if s.teach.note.is_none() && !self.lying() {
            below.push(self.reading_strip(self.last_said(alone, folded).as_deref()));
        }
        below.extend(self.verdict(alone));
        if dealt.rates() {
            if !self.lying() {
                let question = self.words(words::question(alone));
                below.push(if folded { self.why_folded(question) } else { question });
            }
            let shown = s.teach.verdict.as_ref().filter(|_| self.ai).and_then(answer_of);
            below.push(self.answers(s.thinking, alone, ANSWER, (shown, self.across(room))));
            if self.lying() && !self.one_hand() {
                below.push(self.strip_beside(self.last_said(alone, false).as_deref(), &above, room));
            }
            if !folded {
                below.push(self.why(&s.marks.tags, s.marks.decisive, alone));
            }
        } else {
            let this = |words: &str, side: char| {
                let of = if side == 'l' { FIRST_HAND } else { SECOND_HAND };
                let press = Press::new(format!("{CHOICE}{side}")).unless(s.thinking, Some("Thinking"));
                // An arrow is no word.
                let plain = words.trim_matches(['\u{2190}', '\u{2192}', ' ']);
                let press = if plain == words { press } else { press.told(format!("{plain}, {of}")) };
                self.kit.action(words, ActionStyle { disabled: s.thinking, ..PLAIN }).pressing(press)
            };
            let ask = self.words("Which would you rather open with?");
            if self.lying() {
                below.push(ask);
                // One hand stands over the other there, or beside it under theirs.
                let theirs = dealt.theirs(s.drawn.1).is_some();
                let (one, other) =
                    if theirs { ("← This one", "This one →") } else { ("The upper one", "The lower one") };
                below.push(self.flush(self.flow((12.0, 0.0), vec![this(one, 'l'), this(other, 'r')])));
            } else {
                // A phone has them one over the other, and no keys for the arrows to stand for.
                let (one, other) =
                    if self.phone { ("The upper one", "The lower one") } else { ("← This one", "This one →") };
                let row = vec![ask.weighted(1.0, true), this(one, 'l'), this(other, 'r')];
                below.push(self.row(12.0, row).with(Modifier::FillMaxWidth));
            }
        }
        if self.lying() {
            if self.is_pair() {
                below.push(self.strip_beside(self.last_said(alone, false).as_deref(), &above, room));
            }
            below.extend(above.split_off(1));
        }
        if !self.phone && self.kit.has_keys() {
            below.push(self.keys_line(!dealt.rates(), alone));
        }
        // Lying down the reasons stand beside the hands, and take none of their room.
        if self.phone && !self.lying() && !folded && dealt.rates() {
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

    /// How wide what stands round a hand is, in pixels.
    fn across(&self, room: Room) -> i32 {
        (room.width - 2 * self.edges().0).max(0)
    }

    /// What `above` and `below` leave of `room` for the hands, dp.
    fn left(&self, above: &[Node], below: &[Node], room: Room) -> (f32, f32) {
        let (across, down, gap) = self.edges();
        let width = (room.width - 2 * across).max(0);
        let taken: i32 = above.iter().chain(below).map(|node| tall(node, width) + gap).sum();
        let height = (room.height - 2 * down - taken).max(0);
        (width as f32 / self.kit.density, height as f32 / self.kit.density)
    }

    /// The least height the hands on the page can be read in, dp.
    fn least_hands(&self) -> f32 {
        let hands = if self.one_hand() { 1.0 } else { 2.0 };
        hands * (LEAST_HAND + self.head_height())
    }

    /// `above`, then what is left of `room` for the hands, then `below`: a hand is as large as it can be.
    pub fn filled(
        &self,
        above: Vec<Node>,
        below: Vec<Node>,
        room: Room,
        hands: impl FnOnce((f32, f32)) -> Node,
    ) -> Node {
        if self.lying() {
            return self.beside(above, below, room, hands);
        }
        let (across, down, gap) = self.edges();
        let (width, left) = self.left(&above, &below, room);
        let least = self.least_hands();
        let mut parts = above;
        let padded = Modifier::Padding(across, down, across, down);
        if self.kit.large() && left < least {
            // With large letters what is said round the hands left them nothing: the page scrolls, and they are seen.
            let hands = hands((width, least)).outside(vec![Modifier::FillMaxWidth, Modifier::Height(self.px(least))]);
            parts.push(hands);
            parts.extend(below);
            let scrolled = Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(TRIAL));
            return Node::column(gap, Bias::START, parts)
                .with(Modifier::FillMaxWidth)
                .outside(vec![Modifier::FillMaxSize, scrolled, padded])
                .named(TRIAL);
        }
        parts.push(hands((width, left)).outside(vec![Modifier::FillMaxWidth]).weighted(1.0, true));
        parts.extend(below);
        Node::column(gap, Bias::START, parts).outside(vec![Modifier::FillMaxSize, padded])
    }

    /// [`Self::filled`] on a phone lying down, which has no height for what is asked under the hands: `above` over them, and
    /// `below` beside them, where it scrolls, under the words of the card being read. Kotlin has them one under another
    /// there, and the hands no room at all (B105).
    fn beside(&self, above: Vec<Node>, below: Vec<Node>, room: Room, hands: impl FnOnce((f32, f32)) -> Node) -> Node {
        let (across, down, gap) = (self.px(12.0), self.px(4.0), self.px(8.0));
        let Lying { left, asks, height, drawn_up } = self.sides(&above, room);
        // From its top with each hand: drawn up for a reason, it began the next with its best answers out of sight.
        let judged = match self.s.view {
            View::Versus => self.s.versus.answers,
            _ => self.s.log.as_ref().map_or(0, |log| log.trials.len()),
        };
        let about = format!("{ASKS}{judged}{}", if self.s.asking.is_some() { ":why" } else { "" });
        let alone = self.one_hand();
        let hands = hands((left as f32 / self.kit.density, height as f32 / self.kit.density));
        let mut cards = above;
        cards.push(hands.outside(vec![Modifier::FillMaxWidth, Modifier::Height(height)]));
        if alone {
            // Under the one hand, whose cards the width holds small: the answers stay where they are while a card is read.
            let told =
                self.last_said(self.alone(), false).filter(|_| self.s.view == View::Trial && self.s.asking.is_none());
            cards.push(self.words_strip(self.s.reading, told.as_deref(), !drawn_up));
        }
        let hands_up = about.replacen(ASKS, HANDS_UP, 1);
        let said = Node::column(gap, Bias::START, below)
            .outside(vec![
                Modifier::Width(asks),
                Modifier::FillMaxHeight,
                Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(&about)),
            ])
            .named(about);
        let mut cards = Node::column(gap, Bias::START, cards);
        if drawn_up {
            let by = Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(&hands_up));
            cards = cards.outside(vec![Modifier::FillMaxSize, by]).named(hands_up);
        } else {
            cards = cards.with(Modifier::FillMaxSize);
        }
        let mut over = vec![cards];
        if let Some(reading) = self.s.reading.filter(|_| !alone && !self.is_pair()) {
            let words = self.words_strip(Some(reading), None, true);
            over.push(words.outside(vec![
                Modifier::Ground(Ground::Over(self.kit.colors.paper)),
                Modifier::Press(Press::new(READ_AWAY).caption("Put its words away")),
            ]));
        }
        let cards = Node::stack((Bias::START, Bias::START), over).with(Modifier::FillMaxHeight).weighted(1.0, true);
        Node::row(across, Bias::START, vec![cards, said])
            .outside(vec![Modifier::FillMaxSize, Modifier::Padding(across, down, across, down)])
    }

    /// The two sides of a phone lying down, `above` over the hands: with large letters what stands over the hands and in them
    /// leaves the cards nothing (B1194), so they keep their room, and their side is drawn up by a finger, from its top with each
    /// hand.
    fn sides(&self, above: &[Node], room: Room) -> Lying {
        let (across, down, gap) = (self.px(12.0), self.px(4.0), self.px(8.0));
        let width = (room.width - 2 * across).max(0);
        // Two hands to choose from ask one short question, and need the width.
        let asks = if self.is_pair() { kotlin_round(width as f32 / 3.0) } else { kotlin_round(width as f32 * 0.4) };
        let (left, alone) = (width - asks - across, self.one_hand());
        let taken: i32 = above.iter().map(|node| tall(node, left) + gap).sum();
        let taken = if alone { taken + self.px(READ_LYING) + gap } else { taken };
        let (left_over, least) = (room.height - 2 * down - taken, self.hands_least(alone));
        Lying { left, asks, height: left_over.max(least), drawn_up: left_over < least }
    }

    /// `handsLeast`: the least room hands have lying down, their heads and their cards' words with them, as large as the letters
    /// are, in pixels: one, or more.
    fn hands_least(&self, one: bool) -> i32 {
        self.px((if one { 116.0 } else { 212.0 }) * (1.0 + self.kit.text_scale) / 2.0)
    }

    /// Whether a finger across the page answers it: it does for a hand, and says nothing of two to choose from.
    fn swipes(&self) -> bool {
        self.s.view == View::Versus || self.s.asking.is_none() && self.s.dealt.as_ref().is_none_or(Dealt::rates)
    }

    /// The strip of two hands lying down, in its place under what is asked: the card being read has its words there under the
    /// question of a pair, and over the title for theirs over yours, so that no answer moves. There no card is read in it: it is
    /// as high as its words, and in sight under the answers.
    /// `above` is what the page began with, whose title alone stands over the hands.
    pub fn strip_beside(&self, said: Option<&str>, above: &[Node], room: Room) -> Node {
        let title = above.get(..1).unwrap_or_default();
        if self.is_pair() { self.reading_strip(said) } else { self.told(said, !self.sides(title, room).drawn_up) }
    }

    /// Whether two hands to choose from are on the page.
    fn is_pair(&self) -> bool {
        let s = self.s;
        s.view == View::Trial && s.asking.is_none() && s.dealt.as_ref().is_some_and(|d| !d.rates())
    }

    /// Whether one hand is on the page, and not theirs over yours or two to choose from.
    pub fn one_hand(&self) -> bool {
        let dealt = if self.s.view == View::Versus { &self.s.versus.dealt } else { &self.s.dealt };
        self.s.asking.is_some() || dealt.as_ref().is_some_and(|d| d.rates() && d.theirs(0).is_none())
    }

    /// The situation, and how far the session has come.
    pub fn situation(&self, situation: &str, progress: &str, room: Room) -> Vec<Node> {
        let title = self.title(situation, 2);
        if self.lying() {
            return vec![title, self.lines(progress, true, 2)];
        }
        let title = title.weighted(1.0, true);
        let free = Constraints::up_to(INFINITY, INFINITY);
        let long = [self.title(situation, 1), self.lines(progress, true, 1)];
        let long: i32 = long.iter().map(|node| measure(node, free).bounds.width).sum();
        // The question is read before how far the session has come: it is never what gives way.
        if self.phone || long + self.px(16.0) > room.width - 2 * self.px(32.0) {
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
        self.words_strip(self.s.reading, said, true)
    }

    /// The same with `reading` read in it, or no card.
    fn words_strip(&self, reading: Option<i32>, said: Option<&str>, up: bool) -> Node {
        let card = reading.and_then(|id| self.app.builder.cards.by_id(CardId(id)));
        let said = match card {
            Some(card) => {
                let text = card.description.replace('\n', " ");
                if self.lying() {
                    // All of it, drawn up by a finger.
                    let read = vec![self.kit.label(&card.name, false), self.words(&text)];
                    let scroll = format!("{READ_ON}{}", card.id.0);
                    let by = Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(&scroll));
                    self.column(2.0, read).outside(vec![Modifier::FillMaxSize, by]).named(scroll)
                } else {
                    self.column(2.0, vec![self.kit.label(&card.name, false), self.lines(&text, false, 2)])
                }
            }
            None => self.told(said, up),
        };
        Node::stack((Bias::START, Bias::START), vec![said]).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(self.px(if self.lying() { READ_LYING } else { READ_STRIP })),
        ])
    }

    /// What the strip says while no card is read in it.
    fn told(&self, said: Option<&str>, up: bool) -> Node {
        match said {
            Some(said) => self.quiet(&format!("{said} Hold a card to read it.")),
            None if self.phone && self.swipes() => {
                let up = if up { ", up for a coin flip." } else { "." };
                self.quiet(&format!("Hold a card to read it. Swipe right for a win, left for a loss{up}"))
            }
            None if self.touch => self.quiet("Hold a card to read it."),
            None => self.quiet("Hover a card to read it."),
        }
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
        self.answers(true, alone, STILL, (None, 0))
    }

    /// The scale of a hand being judged.
    pub fn answer_scale(&self, thinking: bool, alone: bool, room: Room) -> Node {
        self.answers(thinking, alone, ANSWER, (None, self.across(room)))
    }

    /// `AnswerScale`: the five answers, best to worst, each a word and its band in tens, under its key at a desk; Ai's own, once
    /// it is shown, under its name.
    fn answers(&self, off: bool, alone: bool, prefix: &str, (ai, room): (Option<Answer>, i32)) -> Node {
        let (gap, tall) = if self.phone { (4.0, 64.0) } else { (8.0, 72.0) };
        if prefix == ANSWER && (self.lying() || !self.answers_fit(alone, room, gap)) {
            return self.answers_listed(off, alone, ai);
        }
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
        Node::row(self.px(gap), Bias::START, words::SCALE.iter().enumerate().map(one).collect())
            .outside(vec![Modifier::FillMaxWidth, Modifier::Height(self.px(tall))])
    }

    /// Whether each word of the five answers has room in a fifth of a line `room` pixels wide.
    fn answers_fit(&self, alone: bool, room: i32, gap: f32) -> bool {
        if self.kit.large() {
            // A line of the band and one of the answer are as high as they stand in, or more.
            return false;
        }
        let inside = (room - 4 * self.px(gap)) / 5 - 2 * self.px(if self.phone { 4.0 } else { 12.0 });
        let fits = |word: &str| self.kit.width_of(word, Role::Text) <= inside;
        words::SCALE.iter().all(|answer| words::label(*answer, alone).split(' ').all(fits))
    }

    /// The question over its five answers, each on a line of its own a finger can press, whose own height parts them from it:
    /// beside a hand on a phone lying down.
    fn answers_listed(&self, off: bool, alone: bool, ai: Option<Answer>) -> Node {
        let one = |(i, answer): (usize, &Answer)| {
            let label = words::label(*answer, alone);
            // Ai's answer is this one: its words in Medium, and its name in the band's place.
            let parts = if ai == Some(*answer) {
                vec![self.medium(label, None).weighted(1.0, true), self.kit.label(self.name, false)]
            } else {
                vec![self.words(label).weighted(1.0, true), self.kit.label(words::band(*answer), true)]
            };
            self.row(8.0, parts).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Height(self.px(ANSWER_ROW)),
                Modifier::Press(Press::new(format!("{ANSWER}{i}")).caption(label).unless(off, None)),
            ])
        };
        let mut listed = vec![self.words(words::question(alone))];
        listed.extend(words::SCALE.iter().enumerate().map(one));
        Node::column(0, Bias::START, listed).with(Modifier::FillMaxWidth)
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
        let mut below = if self.lying() { above.split_off(1) } else { Vec::new() };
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
