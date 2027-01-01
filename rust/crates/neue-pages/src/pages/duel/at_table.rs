//! Ai itself in its seat at the person's own table (`DuelAi.kt`, `DuelAiCues.kt`, and the page's one ordered effect): what the
//! person hands it, by a button, a key, a word or a line, and what it is told with each.
//!
//! - **A cue at a time.** The person's moves never start Ai; a cue does, or a watch it left for itself, or its own turn where
//!   it is told to take those. One given while Ai answers waits for it.
//! - **It is told what its seat may see** and no more: what happened since it last read, the table as it stands, what it knows
//!   of its deck, and its watches, all through [`DuelView`](neue_core::duel::view::DuelView).
//! - **It never holds up the person.** Whatever way its answer ends, what waited on it goes on ([`mind`]).
//!
//! The table and the conversation are held apart: what is asked for with the table in hand is kept as a [`Want`] and done once
//! it is put down.

use neue_core::ai::brain::brain_items::BrainItem;
use neue_core::ai::brain::sleep::sleep;
use neue_core::ai::chat::MODE_DUEL;
use neue_core::ai::memory::ai_memory::MemoryKind;
use neue_core::ai::memory::memory_budget::{self, Focus};
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::playbook::playbook_search::ByState;
use neue_core::duel::Thrown;
use neue_core::duel::ai::brief::{self, Told};
use neue_core::duel::ai::cue::{self, AiCue, Standing};
use neue_core::duel::ai::duel_triggers::{self, Hit};
use neue_core::duel::ai::{duel_guide, duel_position};
use neue_core::duel::text::command::{self, Ui};
use neue_core::duel::text::words;
use neue_core::duel::turn_start::TurnStart;
use neue_core::kotlin;
use neue_core::model::card_identity;

use super::duels::Duels;
use super::library::ai_name;
use super::search_seat::SEARCH;
use crate::ai::{AiState, Cued, Guide, hands, recheck};
use crate::shell::App;
use crate::tools::{brain, files, learn};

/// The words the person hands Ai at the table without typing them (`Cue`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cue {
    Say,
    YourMove,
    CatchUp,
    NoResponse,
    Done,
    Pass,
}

impl Cue {
    /// What the log says the person said, and what it asks of Ai.
    pub(crate) fn both(self) -> (&'static str, &'static str) {
        match self {
            Cue::Say => ("", "They said this to you at the table. Answer briefly; move only if they ask you to."),
            Cue::YourMove => (
                "Your move",
                "Your move: respond to what they did, or play your turn with duel_act. Stop where they could respond.",
            ),
            Cue::CatchUp => (
                "Catch up",
                "Read what they did. If a move of theirs is unclear, or could have been an activation you would answer, ask with \
                 ask_user. Move nothing yet.",
            ),
            Cue::NoResponse => ("No response", "They do not respond to your last move. Go on."),
            Cue::Done => (
                "Done responding",
                "They responded on the table: their moves are above. Go on from there, resolving the chain as it now stands.",
            ),
            Cue::Pass => (
                "Over to you",
                "They activated something and pass priority to you: respond with a chain link, or say you do not and let them \
                 resolve it.",
            ),
        }
    }
}

/// Something asked of Ai with the table in hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Want {
    Cue(Cue),
    /// The person's own words.
    Say(String),
    /// Its seat's turn, played now.
    Turn,
    /// Its answer stopped.
    Stop,
    /// The first answers of its question, by their digit.
    Option(usize),
    /// What was picked of several, sent.
    Picked,
}

/// What the page's effect goes by: it is gone through again when any of it is another.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Each is one thing the effect goes by.
pub(super) struct Keys {
    duel: String,
    turn: i32,
    active: i32,
    before: bool,
    fired: usize,
    queued: bool,
    running: bool,
    watching: bool,
    plays: bool,
    going: bool,
    held: bool,
    spectating: bool,
    replayed: bool,
    opens: bool,
    put_back: bool,
}

/// What Ai is woken for next.
enum Next {
    Nothing,
    Triggered,
    Queued,
    Turn,
}

/// A deck Ai reads at the table: its id, its name, and whether it is the other seat's.
type Known = (String, String, bool);

/// What a cue is sent with.
struct Prepared {
    context: Vec<String>,
    session: Option<String>,
    fresh: bool,
    cursor: usize,
}

impl Duels {
    /// `aiAtTable`: Ai is on, and this is a table of the person's own.
    pub(super) fn ai_at_table(&self, app: &App) -> bool {
        !crate::GUESTS_ALONE && app.settings().ai.enabled && !self.networked() && self.game.is_some()
    }

    /// Whether there is an Ai to say something to here: it sits at the table, and somebody set it up.
    pub(super) fn ai_to_ask(&self, app: &App) -> bool {
        self.ai_at_table(app) && (!app.settings().ai.connections.is_empty() || self.talking(app))
    }

    /// `duelTalking`: Ai's conversation at this table is the one open, so the log's foot speaks for it.
    pub(super) fn talking(&self, app: &App) -> bool {
        if !self.ai_at_table(app) {
            return false;
        }
        let session = app.held::<AiState>().and_then(AiState::session);
        session.is_some_and(|s| s.mode == MODE_DUEL && self.ai.session.as_ref() == Some(&s.id))
    }

    /// Whether the conversation open is Ai's own of a duel for two at this table: written as Ai sees it, where the log says it as the player
    /// across may read it.
    pub(crate) fn its_own_words(&self, app: &App) -> bool {
        self.talking(app) && self.game.as_ref().is_some_and(|g| !g.state.solo)
    }

    /// The seat Ai takes the turns of (`aiRolls`), whoever plays it.
    pub(super) fn ais_turns(&self, app: &App) -> Option<i32> {
        let prefs = &app.settings().duel;
        let two = self.game.as_ref().is_some_and(|g| !g.state.solo);
        (self.ai_at_table(app) && prefs.ai_plays && two).then_some(prefs.ai_seat)
    }

    /// `aiEngaged`, `aiSitsAt`: the seat Ai sits at, which is not the person's to look out of: it takes its turns, or is
    /// spoken to here.
    pub(crate) fn ai_engaged(&self, app: &App) -> Option<i32> {
        let two = self.game.as_ref().is_some_and(|g| !g.state.solo);
        let sits = self.ai_at_table(app) && two && self.ai.session.is_some();
        self.ais_turns(app).or(sits.then_some(app.settings().duel.ai_seat))
    }

    /// `sitsAcross`: the person never sits at the seat Ai plays, whichever way the duel came to the table, a new one or one played
    /// on, and whenever Ai sat down to it: from there they would look into its hand. Whether they were moved.
    pub(super) fn sits_across(&mut self, app: &App) -> bool {
        let its = self.ai_engaged(app) == Some(self.bottom) && !self.spectating();
        if its {
            (self.bottom, self.strip, self.attacking) = (1 - self.bottom, None, None);
            self.close_spotlight();
            self.turned();
        }
        its
    }

    /// `aiCueNow`: what the log's foot offers Ai now, which its first button and the key both give.
    pub(super) fn cue_now(&self, app: &App) -> AiCue {
        let Some(s) = self.state() else { return AiCue::YourMove };
        let answer = &self.ai.answer;
        cue::primary(Standing {
            waiting: answer.going || answer.held.is_some(),
            running: app.held::<AiState>().is_some_and(AiState::running) && self.talking(app),
            responding: self.ai.responding,
            top_seat: s.chain.last().map(|link| link.seat),
            ai_seat: if s.solo { 0 } else { app.settings().duel.ai_seat },
            solo: s.solo,
        })
    }

    /// `aiWaits`: whether Ai would play its seat's turn by itself, but for the table having been put back by Undo or Redo.
    pub(super) fn ai_waits(&self, app: &App) -> bool {
        let its = self.state().is_some_and(|s| self.ais_turns(app) == Some(s.active) && !s.before_turn_one());
        its && self.ai.answer.put_back && app.settings().duel.ai_player != SEARCH
    }

    /// `giveCue`: by its button, its key, a line or a word heard.
    pub(super) fn give(&mut self, app: &App, cue: AiCue) {
        // The foot's first button is the search's, while it waits on a table put back.
        if self.search_waits(app) {
            return self.go_on();
        }
        let cue = match cue {
            AiCue::DontWait => return self.dont_wait(app),
            AiCue::Busy => return,
            AiCue::Done => Cue::Done,
            AiCue::NoResponse => Cue::NoResponse,
            AiCue::Pass => Cue::Pass,
            AiCue::YourMove => Cue::YourMove,
        };
        self.hand(app, cue);
    }

    /// `cue` said in the log, and wanted of Ai.
    pub(super) fn hand(&mut self, app: &App, cue: Cue) {
        self.say(app, cue.both().0);
        self.ai.wants.push(if cue == Cue::YourMove { Want::Turn } else { Want::Cue(cue) });
    }

    /// `newTopic()`: Ai's side of the log begins again, and its next cue opens a new conversation that reads the whole duel.
    pub(super) fn new_topic(&mut self) {
        (self.ai.session, self.ai.answer.read, self.ai.responding, self.ai.fresh) = (None, None, false, true);
    }

    /// A digit while Ai's question stands in the log's foot: that answer of its, as a click on it. False when none stands there,
    /// and the digit is a zone's.
    pub(super) fn answer_digit(&mut self, app: &App, digit: usize) -> bool {
        let at = digit.checked_sub(1).filter(|_| self.talking(app));
        let at = at.filter(|at| app.held::<AiState>().is_some_and(|ai| ai.offers(*at)));
        self.ai.wants.extend(at.map(Want::Option));
        at.is_some()
    }

    /// Enter while some of several answers are picked: they are sent. Whether there were any.
    pub(super) fn answer_picked(&mut self, app: &App) -> bool {
        let picked = self.talking(app) && app.held::<AiState>().is_some_and(AiState::picked_some);
        self.ai.wants.extend(picked.then_some(Want::Picked));
        picked
    }

    /// `stopAtTable`: whether Ai is answering at this table, and may be stopped.
    pub(super) fn answers_here(&self, app: &App) -> bool {
        let answers = |ai: &AiState| ai.running() && ai.session().is_some_and(|s| s.mode == MODE_DUEL);
        self.ai_at_table(app) && app.held::<AiState>().is_some_and(answers)
    }

    /// `lineCue`: a cue typed on a line; false when no Ai sits at the table.
    pub(super) fn line_cue(&mut self, app: &App, ui: &Ui) -> bool {
        if !self.ai_at_table(app) {
            return false;
        }
        match (ui.cue, ui.arg.as_str()) {
            (Some(cue), _) => self.give(app, cue),
            (None, command::CUE_CATCH_UP) => self.hand(app, Cue::CatchUp),
            (None, command::CUE_RESPOND) => self.ai.responding = true,
            _ => {}
        }
        true
    }

    /// Y and Shift Y: the foot's first button, whatever it is now, or Catch up; what a key may not do now is said.
    pub(super) fn cue_by_key(&mut self, app: &App, catching: bool) {
        if self.replay.is_some() {
            return;
        }
        // With no Ai here, Y is No response across the table while a chain stands.
        if !self.ai_at_table(app) {
            if !catching {
                self.pass(app);
            }
            return;
        }
        let ai = ai_name(app);
        match self.cue_now(app) {
            AiCue::Busy => self.refuse(format!("{ai} is thinking. Esc stops it.")),
            cue if !catching => self.give(app, cue),
            AiCue::YourMove => self.hand(app, Cue::CatchUp),
            _ => self.refuse(format!("Catch up is for when nothing is open: {ai} waits on your answer first.")),
        }
    }

    fn keys(&self, app: &App) -> Option<Keys> {
        let (s, prefs, answer) = (&self.game.as_ref()?.state, &app.settings().duel, &self.ai.answer);
        Some(Keys {
            duel: self.game.as_ref()?.header.id.clone(),
            turn: s.turn,
            active: s.active,
            before: s.before_turn_one(),
            fired: answer.fired.len(),
            queued: self.ai.queued.is_some(),
            running: app.held::<AiState>().is_some_and(AiState::running),
            watching: self.watcher(app).is_some(),
            plays: prefs.ai_plays,
            going: answer.going,
            held: answer.held.is_some(),
            spectating: self.spectating(),
            replayed: self.replay.is_some(),
            opens: self.auto_turn.is_some(),
            put_back: answer.put_back,
        })
    }

    /// The page's one effect, in its order: Ai's answer is settled first, so that the person's moves go on, a held change is
    /// made and a turn opens, and only then is Ai woken, for its watches, a cue that was kept, or its own turn.
    fn settled(&mut self, app: &App) -> Next {
        let watching = self.watcher(app).is_some();
        if self.ai.answer.going || (!watching && self.ai.answer.held.is_some()) {
            self.answered(app);
        }
        if !watching {
            self.ai.answer.fired = Vec::new();
        }
        self.resume_turn(app);
        let prefs = &app.settings().duel;
        let Some(s) = self.game.as_ref().map(|g| &g.state) else { return Next::Nothing };
        let its_turn = self.ais_turns(app) == Some(s.active)
            && prefs.ai_player != SEARCH
            && self.ai.asked_turn != Some(s.turn)
            && self.replay.is_none()
            && !self.waits_on_ai()
            && self.auto_turn.is_none()
            // Nor on a table Undo or Redo put back, until the person has moved on it.
            && !self.ai.answer.put_back
            && !s.before_turn_one();
        if watching && !self.ai.answer.fired.is_empty() {
            Next::Triggered
        } else if self.ai.queued.is_some() {
            Next::Queued
        } else if its_turn {
            Next::Turn
        } else {
            Next::Nothing
        }
    }

    /// `knownOpponent`: the other seat's deck as Ai may know it: the one it named for this duel, else that seat's own where it
    /// may see everything.
    fn known_opponent(&self, app: &App, seat: i32) -> Option<String> {
        let g = self.game.as_ref().filter(|g| !g.state.solo)?;
        if let Some(named) = self.ai.opponent.as_ref().filter(|o| o.duel == g.header.id) {
            return named.deck_id.clone();
        }
        let other = usize::try_from(1 - seat).ok().and_then(|i| g.header.seats.get(i));
        other.filter(|_| self.ai_knows(app) == brief::FULL)?.deck_id.clone()
    }

    /// `duelGuide`: the decks whose guides and combos Ai reads here, each by its id, its name and whether it is the other
    /// seat's; and the name they go by together, so that a conversation is given them once.
    fn guides(&self, app: &App) -> Option<(String, Vec<Known>)> {
        let g = self.game.as_ref().filter(|_| !self.networked())?;
        let prefs = &app.settings().duel;
        let seat = if g.state.solo { 0 } else { prefs.ai_seat };
        let of = |seat: i32| {
            let s = usize::try_from(seat).ok().and_then(|i| g.header.seats.get(i))?;
            Some((s.deck_id.clone()?, s.deck_name.clone()))
        };
        let (id, name) = of(seat)?;
        let full = !g.state.solo && self.ai_knows(app) == brief::FULL;
        let theirs = of(1 - seat).filter(|(other, _)| full && *other != id);
        let key = theirs.as_ref().map_or_else(|| id.clone(), |(other, _)| format!("{id}+full:{other}"));
        let mut decks = vec![(id, name, false)];
        decks.extend(theirs.map(|(id, name)| (id, name, true)));
        Some((key, decks))
    }

    /// `cueContext`: what every cue carries, then what it asks.
    fn context(&mut self, app: &App, ask: &str, said: &str) -> Result<Vec<String>, Thrown> {
        let watches = self.live_watches();
        let Some(g) = &self.game else { return Ok(vec![ask.to_string()]) };
        let (s, prefs) = (&g.state, &app.settings().duel);
        let seat = if s.solo { 0 } else { prefs.ai_seat };
        let viewer = brief::viewer(self.ai_knows(app), seat);
        let pool = self.pool(app);
        let read = self.ai.answer.read;
        // Moves taken back since Ai last read leave its mark past the log's end.
        let taken_back = read.is_some_and(|read| read > g.cursor) || self.ai.answer.took_back;
        let from = read.unwrap_or(g.floor).min(g.cursor);
        let lines = brief::since(g, from, seat, viewer, &pool)?;
        // The cue's own words reach Ai as the message, and not twice.
        let lines: Vec<String> = lines
            .into_iter()
            .filter(|l| !(l.chat && l.text.ends_with(said)))
            .map(|l| format!("{}. {}", l.i, l.text))
            .collect();
        let knows = match self.ai_knows(app) {
            brief::FULL => "full knowledge",
            brief::AUTO => "auto knowledge (duel_peek only if a hidden card would change your play)",
            _ => "your seat's knowledge only",
        };
        let mut out = vec![format!(
            "At the duel table: you are {}, with {knows}. Turn {}, {} to play, {} Phase.",
            words::seat_label(s, seat),
            s.turn,
            words::seat_label(s, s.active),
            s.phase.label()
        )];
        if prefs.auto_draw {
            out.push(TurnStart::FOR_AI.to_string());
            if s.active == seat && TurnStart::next(g)?.is_some() {
                out.push(
                    "Your turn's draw is not made yet; the table makes it \u{2014} wait for it, then move on through the phases \
                     yourself."
                        .to_string(),
                );
            }
        }
        if taken_back {
            out.push("Moves were taken back since you last read: the table below is how it stands now.".to_string());
        }
        if lines.is_empty() {
            out.push("Nothing new on the table since you last read.".to_string());
        } else {
            // Kotlin's words where nothing but a cue came since: the last is one under the first.
            let to = i64::try_from(g.cursor).unwrap_or(i64::MAX) - 1;
            out.push(format!(
                "What happened on the table since you last read (entries {from}\u{2013}{to}), as your seat saw it:"
            ));
            out.extend(lines.into_iter().rev().take(LINES).rev());
        }
        out.push("The table now, as your seat sees it (duel_state only if you need it again):".to_string());
        let tally = self.tally(app, viewer);
        let with = Told { seat: Some(seat), tally: tally.as_deref(), rulings: Some(&self.rulings), history: &[] };
        out.push(brief::describe(s, viewer, &pool, g.header.seed, &with)?);
        let mine = usize::try_from(seat).ok().and_then(|i| g.header.seats.get(i));
        // What is disproved on this deck is never among them, whatever the setting says.
        if let Some(book) = mine.and_then(|dealt| learn::table_view(app, dealt)).filter(|book| !book.entries.is_empty())
        {
            let at = duel_position::of(s, seat, viewer, &pool, self.known_opponent(app, seat).as_deref());
            let of = |by: Option<&ByState<'_>>| duel_guide::playbook(&book, &at, duel_guide::PLAYBOOK_BUDGET, by);
            let learned =
                if app.settings().ai.brain_retrieval { by_state(app, &book, |by| of(Some(by))) } else { of(None) };
            out.extend(Some(learned).filter(|learned| !kotlin::is_blank(learned)));
        }
        if prefs.ai_triggers {
            out.push(if watches.is_empty() {
                "Your watches: none. Leave one with duel_watch for each response your hand or set cards hold."
                    .to_string()
            } else {
                let all: Vec<String> = watches.iter().map(|w| format!("- {}", duel_triggers::describe(w))).collect();
                format!("Your watches (private):\n{}", all.join("\n"))
            });
        }
        out.push(ask.to_string());
        self.ai.answer.took_back = false;
        Ok(out)
    }

    fn prepared(&mut self, app: &App, ask: &str, said: &str) -> Option<Prepared> {
        let cursor = self.game.as_ref()?.cursor;
        match self.context(app, ask, said) {
            Ok(context) => Some(Prepared { context, session: self.ai.session.clone(), fresh: self.ai.fresh, cursor }),
            Err(thrown) => {
                self.refuse(thrown.what);
                None
            }
        }
    }

    /// The cue went: the conversation it is in, and how much of the log Ai has read.
    fn cued(&mut self, session: String, cursor: usize) {
        (self.ai.fresh, self.ai.session, self.ai.answer.read) = (false, Some(session), Some(cursor));
    }
}

/// How many of the log's newest lines a cue tells.
const LINES: usize = 60;

/// `brainByState`: a card's name read as its card, and each entry's state as the brain computes it, for [`duel_guide::playbook`].
fn by_state(app: &App, book: &Playbook, then: impl FnOnce(&ByState<'_>) -> String) -> String {
    let cards = &app.builder.cards;
    let key = |name: &str| match cards.by_name(name) {
        Some(card) => format!("#{}", card_identity::canonical(card.id, |id| cards.by_id(id)).0),
        None => kotlin::lowercase(kotlin::trim(name)),
    };
    let items: Vec<BrainItem> = brain::read(app, &book.deck_id).map(|read| read.items(app)).unwrap_or_default();
    let states: Vec<(String, String)> = items.into_iter().map(|it| (it.id, it.state.word().to_string())).collect();
    let cools = app.settings().ai.sleep_cue_cooling;
    let marks = cools.then(|| files::read(app, &sleep::marks_path(&book.deck_id))).flatten();
    let cold = marks
        .and_then(|text| sleep::read_marks(Some(&text)))
        .map(|marks| marks.cold.0.into_iter().collect::<Vec<String>>())
        .unwrap_or_default();
    then(&ByState { key: &key, states: &states, cold: &cold })
}

/// `tableGuide(guideForPrompt(deck))`: the guide as the table reads it, its most useful entries within the table's room.
pub(crate) fn table_guide(app: &App, deck: &str) -> String {
    let entries = recheck::said(app, deck);
    if entries.is_empty() {
        return String::new();
    }
    memory_budget::pick(
        &entries,
        i32::try_from(duel_guide::GUIDE_BUDGET).unwrap_or(i32::MAX),
        &Focus::default(),
        MemoryKind::Guide,
        "guide",
    )
    .lines()
}

/// The guides and combos of `decks`, for Ai at the table.
fn guide_block(app: &mut App, decks: &[Known]) -> String {
    let blocks = decks.iter().map(|(id, name, theirs)| {
        let guide = table_guide(app, id);
        recheck::marked(app, id);
        // A file that does not read has nothing to tell; what keeps it says so.
        let combos = app.with(|duels: &mut Duels, _| duels.combos(id)).unwrap_or_default().combos;
        duel_guide::block(name, &guide, &combos, *theirs, duel_guide::GUIDE_BUDGET, duel_guide::COMBO_BUDGET)
    });
    blocks.filter(|block| !kotlin::is_blank(block)).collect::<Vec<_>>().join("\n\n")
}

/// `duelGuide()`'s block for Ai at the table now; none where there is no table of its, or nothing is known of its deck.
pub(crate) fn guide(app: &mut App) -> Option<String> {
    app.held::<Duels>()?;
    let (_, decks) = duels(app, |d, app| d.guides(app))?;
    Some(guide_block(app, &decks)).filter(|block| !kotlin::is_blank(block))
}

fn duels<R>(app: &mut App, does: impl FnOnce(&mut Duels, &mut App) -> R) -> R {
    app.with(does)
}

fn running(app: &App) -> bool {
    app.held::<AiState>().is_some_and(AiState::running)
}

/// `said` sent in the duel's own conversation with what every cue carries, `ask` last: `asked` in their own words, or `handed` the move. Whether it went.
fn sent(app: &mut App, said: &str, ask: &str, (asked, handed): (bool, bool)) -> bool {
    let Some(Prepared { context, session, fresh, cursor }) = duels(app, |d, app| d.prepared(app, ask, said)) else {
        return false;
    };
    let guide = duels(app, |d, app| d.guides(app))
        .map(|(key, decks)| Guide { key, block: Box::new(move |app: &mut App| guide_block(app, &decks)) });
    let cued = Cued { words: said, context, session: session.as_deref(), fresh, asked, handed, guide };
    let Some(id) = AiState::at_the_table(app, cued) else { return false };
    duels(app, |d, _| d.cued(id, cursor));
    true
}

/// `cueAi(cue, words)`: Ai handed a cue, or it kept until Ai is free. Whether it went.
fn cue_ai(app: &mut App, cue: Cue, own: &str) -> bool {
    if !duels(app, |d, app| d.ai_at_table(app)) {
        return false;
    }
    if running(app) {
        duels(app, |d, _| d.ai.queued = Some((cue, own.to_string())));
        app.note(format!("{} will read that when it finishes.", ai_name(app)));
        return false;
    }
    let (shown, ask) = cue.both();
    let said = [own, shown, "(the table)"].into_iter().find(|words| !kotlin::is_blank(words)).unwrap_or_default();
    // The person's own words are coaching asked for: the answer is checked when it lands.
    let handed = !matches!(cue, Cue::Say | Cue::CatchUp);
    let went = sent(app, said, ask, (cue == Cue::Say && !kotlin::is_blank(own), handed));
    if went {
        duels(app, |d, _| {
            d.ai.responding = false;
            // On a table put back, a cue that hands Ai the move is the person asking it to go on; words and Catch up are not.
            if handed {
                d.go_on();
            }
        });
    }
    went
}

/// `askAiToPlay`: its seat's turn, or its move.
fn ask_to_play(app: &mut App) {
    if !app.settings().ai.enabled {
        app.note("Ai is off. Turn it on in Settings \u{203a} Assistant \u{203a} Connections.");
        return;
    }
    let Some(turn) = duels(app, |d, _| d.game.as_ref().map(|g| g.state.turn)) else { return };
    // Asked only once the cue went: a refused one is asked again when Ai is free.
    if cue_ai(app, Cue::YourMove, "") {
        duels(app, |d, _| d.ai.asked_turn = Some(turn));
    }
}

/// `cueTriggered`: Ai woken on its watches, what set them off and a short ask; the person's moves wait while it decides.
fn cue_triggered(app: &mut App) {
    let (hits, held, phase) = duels(app, |d, _| {
        let phase = d.state().map(|s| s.phase.label().to_string()).unwrap_or_default();
        (std::mem::take(&mut d.ai.answer.fired), d.ai.answer.held.is_some(), phase)
    });
    if hits.is_empty() {
        return;
    }
    let what = |hit: &Hit| {
        let note = &hit.watch.note;
        let note = if kotlin::is_blank(note) { String::new() } else { format!(" \u{2014} {note}") };
        format!("- watch #{} ({}{note}) fired on: {}", hit.watch.id, hit.watch.on.join(", "), hit.happening.words)
    };
    let what = hits.iter().map(what).collect::<Vec<_>>().join("\n");
    let waits = if held {
        format!("They are about to leave the {phase} Phase and wait on you; when you finish, the phase moves on. ")
    } else {
        "They wait on you before their next move. ".to_string()
    };
    let ask = format!(
        "Your watches fired:\n{what}\n{waits}Respond now only if it is worth it: your chain link or move with duel_act, your seat \
         only. If you let it pass, write nothing at all \u{2014} no words \u{2014} and end. Decide quickly. Then keep your watches \
         true to your hand with duel_watch (clear the ones you spent)."
    );
    let kinds: Vec<&str> = hits.iter().map(|hit| hit.happening.kind.words()).collect();
    let went = sent(app, &format!("(trigger) {}", kinds.join("; ")), &ask, (false, true));
    duels(app, |d, app| {
        // Where it would not start, the person is never left waiting.
        if went { d.ai.answer.going = true } else { d.dont_wait(app) }
    });
}

/// After an input: what was asked of Ai with the table in hand, and, with the page on show, what follows from Ai's answer and
/// from the table. Whether any of it is drawn.
pub(crate) fn mind(app: &mut App, on_show: bool) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    if app.held::<Duels>().is_none() {
        return false;
    }
    // Only the table's own conversation, and only while it answers: never what else the panel is at.
    if let Some(over) = duels(app, |d, _| d.ai.ends.take())
        && app
            .held::<AiState>()
            .is_some_and(|ai| ai.running() && ai.session().is_some_and(|s| s.id == over && s.mode == MODE_DUEL))
    {
        hands::stops(app);
    }
    let (moved, wants) = duels(app, |d, app| {
        d.follow_the_seat(app);
        (d.sits_across(app), std::mem::take(&mut d.ai.wants))
    });
    let mut any = moved || !wants.is_empty();
    for want in wants {
        match want {
            Want::Cue(cue) => drop(cue_ai(app, cue, "")),
            Want::Say(own) => drop(cue_ai(app, Cue::Say, &own)),
            Want::Turn => ask_to_play(app),
            Want::Stop => hands::stops(app),
            Want::Option(at) => hands::choose_option(app, at),
            Want::Picked => hands::answer(app),
        }
    }
    // Don't wait means that a late answer never lands on a table moved on.
    if duels(app, |d, _| std::mem::take(&mut d.ai.answer.stops)) && running(app) {
        hands::stops(app);
        any = true;
    }
    // What it does may be what it goes by next: a turn that opens may set a watch off.
    for _ in 0..4 {
        let keys = duels(app, |d, app| d.keys(app));
        let same = duels(app, |d, _| std::mem::replace(&mut d.ai.looked, keys.clone()) == keys);
        if !on_show {
            // Gone by once the page is on show again.
            duels(app, |d, _| d.ai.looked = None);
            break;
        }
        if same || keys.is_none_or(|keys| keys.running || keys.spectating) {
            break;
        }
        any = true;
        match duels(app, |d, app| d.settled(app)) {
            Next::Nothing => {}
            Next::Triggered => cue_triggered(app),
            Next::Queued => {
                if let Some((cue, own)) = duels(app, |d, _| d.ai.queued.take()) {
                    cue_ai(app, cue, &own);
                }
            }
            Next::Turn => ask_to_play(app),
        }
    }
    any
}

impl Duels {
    /// What Ai's watches wait for, by kind and never by card; none where that is not the person's to see, which is behind
    /// Thinking as the rest of its plans are.
    pub(super) fn watched_kinds(&self, app: &App) -> Option<String> {
        let prefs = &app.settings().duel;
        let turn = self.state()?.turn;
        let live = duel_triggers::alive(&self.ai.watches, turn);
        let shown = prefs.ai_thinking && prefs.ai_triggers && !live.is_empty();
        shown.then(|| kotlin::lowercase(&duel_triggers::kinds_words(&live)))
    }

    /// The person's own words said in the log, and to Ai: read when it finishes, where it is answering.
    pub(super) fn say_to_ai(&mut self, app: &App, words: &str) {
        self.say(app, words);
        self.ai.wants.push(Want::Say(words.to_string()));
    }
}
