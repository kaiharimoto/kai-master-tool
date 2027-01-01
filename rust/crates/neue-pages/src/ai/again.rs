//! *Never again* on something Ai wrote (IMPROVEMENTS 132): the person says what of it was wrong, and a rule of theirs is made of it.
//! The narrowest is offered first, one card, since a rule on a whole exchange refuses that exchange alone. Theirs alone: nothing of
//! Ai's opens this or presses in it.

use neue_core::ai::drafts::Draft;
use neue_core::ai::lint::claim::{Claim, FIRST, Move, SECOND};
use neue_core::ai::lint::forms;
use neue_core::ai::lint::rule::{MOVE, Mistake, PROOF, SOURCE, Says, UNTRUE, WORDS};
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::search::card_index::CardIndex;
use neue_core::sync::sha256;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;

use super::hands;
use crate::drafts;
use crate::library::now;
use crate::lint::by_hand;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Field, Note};

/// Then the choice's place.
const PICK: &str = "again:pick:";
const AGAINST: &str = "again:against";
const TURNS: &str = "again:turns";
const DECKS: &str = "again:decks";
const WRONG: &str = "again:words";
const WHY: &str = "again:why";
const CANCEL: &str = "again:cancel";
const DONE: &str = "again:done";
/// The most cards, and the most sources, offered of one thing.
const MOST: usize = 6;

/// What of it was wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pick {
    /// A siding move, on the turn it was for.
    Move(Move),
    /// Something said of a card.
    Untrue(String),
    /// What is said of a card, with nothing behind it.
    Unproven(String),
    /// What it was taken from.
    Source(String),
    /// A phrase.
    Words,
}

impl Pick {
    fn label(&self) -> String {
        let one = |cards: &[String]| cards.concat();
        match self {
            Pick::Move(m) if m.into.is_empty() => format!("Never side out {}", one(&m.out)),
            Pick::Move(m) if m.out.is_empty() => format!("Never side in {}", one(&m.into)),
            Pick::Move(_) => "Never this whole exchange".into(),
            Pick::Untrue(card) => format!("Something it says of {card} is not true"),
            Pick::Unproven(card) => format!("What it says of {card} needs a ruling or a run of the app"),
            Pick::Source(source) => format!("\u{201c}{source}\u{201d} is no good source"),
            Pick::Words => "Some words are never to be written".into(),
        }
    }

    fn wants_words(&self) -> bool {
        matches!(self, Pick::Untrue(_) | Pick::Words)
    }
}

/// Something of Ai's being marked wrong.
pub(crate) struct Again {
    deck: String,
    claim: Claim,
    place: String,
    picks: Vec<Pick>,
    at: usize,
    /// Of a move: against everyone, and for both turns. Of anything else: in every deck.
    everyone: bool,
    both: bool,
    decks: bool,
    wrong: String,
    why: String,
    writing: Option<Writing>,
    /// Why no rule was made of it.
    said: Option<String>,
}

fn picks(claim: &Claim, cards: &CardIndex) -> Vec<Pick> {
    let mut all: Vec<Pick> = Vec::new();
    for plan in &claim.plans {
        // A plan's lines name a card with its copies: "2 Card".
        let named = |line: &String| forms::named(line, cards).into_iter().next();
        let (out, into): (Vec<_>, Vec<_>) =
            (plan.out.iter().filter_map(named).collect(), plan.into.iter().filter_map(named).collect());
        let one = |out: Vec<String>, into: Vec<String>| Pick::Move(Move { going: plan.going.clone(), out, into });
        all.extend(out.iter().map(|card| one(vec![card.clone()], Vec::new())));
        all.extend(into.iter().map(|card| one(Vec::new(), vec![card.clone()])));
        if !out.is_empty() && !into.is_empty() {
            all.push(one(out, into));
        }
    }
    let mut about: Vec<String> = claim.cards.iter().filter_map(|c| cards.by_name(c)).map(|c| c.name.clone()).collect();
    for card in claim.texts.iter().flat_map(|text| forms::named(text, cards)) {
        if !about.contains(&card) {
            about.push(card);
        }
    }
    if !claim.texts.is_empty() {
        about.truncate(MOST);
        all.extend(about.iter().cloned().map(Pick::Untrue));
        all.extend(about.into_iter().map(Pick::Unproven));
        all.extend(claim.sources.iter().take(MOST).cloned().map(Pick::Source));
        all.push(Pick::Words);
    }
    let mut once: Vec<Pick> = Vec::new();
    for pick in all {
        if !once.contains(&pick) {
            once.push(pick);
        }
    }
    once
}

impl Again {
    /// On `claim`, which Ai wrote at `place` for `deck`.
    pub fn new(app: &App, deck: &str, claim: Claim, place: &str) -> Self {
        let picks = picks(&claim, &app.builder.cards);
        let mut again = Self {
            deck: deck.into(),
            picks,
            claim,
            place: place.into(),
            at: 0,
            everyone: false,
            both: false,
            decks: false,
            wrong: String::new(),
            why: String::new(),
            writing: None,
            said: None,
        };
        // What was being written of it as the app was ended, of what was picked then.
        if let Some(had) = drafts::take(app, &again.kept_by()) {
            (again.wrong, again.why) = (had.over(WRONG, ""), had.over(WHY, ""));
            let on = had.words.get(PICK).map_or("", |word| &word.text);
            again.at = again.picks.iter().position(|pick| pick.label() == on).unwrap_or(0);
        }
        again
    }

    fn kept_by(&self) -> String {
        // Two plans of one deck are of one place, so what Ai wrote is asked as well.
        format!("again|{}|{}|{}", self.deck, self.place, sha256::hex_text(&format!("{:?}", self.claim)))
    }

    /// The rule as it would be made now, held to what is real as Ai's own drafts are.
    fn says(&self, app: &App) -> Result<Says, String> {
        let pick = self.picks.get(self.at).ok_or("Say what of it was wrong.")?;
        let mut draft = Object::default();
        let list = |all: &[String]| Element::Array(all.iter().map(Element::string).collect());
        let form = match pick {
            Pick::Move(m) => {
                draft.put("out", list(&m.out));
                draft.put("in", list(&m.into));
                if !self.everyone && !kotlin::is_blank(&self.claim.against) {
                    draft.put("against", Element::string(&self.claim.against));
                }
                if !self.both {
                    draft.put("going", Element::string(&m.going));
                }
                MOVE
            }
            Pick::Untrue(card) | Pick::Unproven(card) => {
                draft.put("cards", list(std::slice::from_ref(card)));
                if matches!(pick, Pick::Untrue(_)) { UNTRUE } else { PROOF }
            }
            Pick::Source(source) => {
                draft.put("words", Element::string(source));
                SOURCE
            }
            Pick::Words => WORDS,
        };
        draft.put("form", Element::string(form));
        if pick.wants_words() {
            draft.put("words", Element::string(&self.wrong));
        }
        let across = |_: &str| Some((self.claim.against_id.clone(), self.claim.against.clone()));
        forms::fill(&draft, &app.builder.cards, &across)
    }

    fn save(&mut self, app: &mut App) -> After {
        let mistake = Mistake {
            claim: self.claim.clone(),
            place: self.place.clone(),
            why: kotlin::trim(&self.why).to_string(),
            when: now(),
        };
        let made = self.says(app).and_then(|says| by_hand::make(app, &self.deck, says, mistake, self.decks));
        match made {
            Ok(said) => {
                let deck = self.deck.clone();
                app.notes.say(Note::new(said).with("See the rules", move |app| hands::open_rules(app, &deck)));
                After::Closes
            }
            Err(why) => {
                self.said = Some(why);
                After::Stays
            }
        }
    }

    fn label(&self) -> String {
        self.picks.get(self.at).map(Pick::label).unwrap_or_default()
    }

    fn write(&mut self, name: &str) {
        let (text, lines) = if name == WHY { (&self.why, true) } else { (&self.wrong, false) };
        self.writing = Some(Writing::new(name, text, lines));
    }

    fn wrote(&mut self, wrote: Wrote) -> bool {
        let Some(writing) = &self.writing else { return false };
        match wrote {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                let said = writing.field.text().to_string();
                *(if writing.name == WHY { &mut self.why } else { &mut self.wrong }) = said;
                self.said = None;
            }
        }
        true
    }

    /// Two words, one of them chosen: a press on either changes them over.
    fn either(kit: &Kit, name: &str, words: [&str; 2], second: bool) -> Node {
        let word = |i: usize| kit.chosen_word(words[i], (i == 1) == second, (i == 1) == second);
        let each =
            [0, 1].map(|i| if (i == 1) == second { word(i) } else { word(i).pressing(Press::new(name.to_string())) });
        Node::flow_across(0, Bias::CENTER, 0, each.into()).outside(vec![kit.flush_start()])
    }
}

impl Dialog for Again {
    fn title(&self, _: &App) -> String {
        "Never again".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let name = app.assistant();
        Some(format!(
            "What was wrong with it? {name} is refused the same from now on. What is written already stays until you change it."
        ))
    }

    fn width(&self) -> f32 {
        640.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let picks = self.picks.iter().enumerate().map(|(i, pick)| {
            let on = i == self.at;
            Node::row(
                0,
                Bias::START,
                vec![kit.chosen_word(&pick.label(), on, on).pressing(Press::new(format!("{PICK}{i}")))],
            )
            .outside(vec![kit.flush_start()])
        });
        let mut parts = vec![Node::column(0, Bias::START, picks.collect())];
        let pick = self.picks.get(self.at);
        if pick.is_some_and(Pick::wants_words) {
            let (said, caret) = parts::written(self.writing.as_ref(), WRONG, &self.wrong);
            let field =
                kit.field_typed(said, Some("The words, as they were written"), "can be used twice", caret, None);
            parts.push(field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(WRONG))]).named(WRONG));
        }
        match pick {
            Some(Pick::Move(m)) => {
                if !kotlin::is_blank(&self.claim.against) {
                    let against = format!("Against {}", self.claim.against);
                    parts.push(Self::either(kit, AGAINST, [&against, "Against everyone"], self.everyone));
                }
                if let Some(turn) = [(FIRST, "Going first"), (SECOND, "Going second")].iter().find(|t| t.0 == m.going) {
                    parts.push(Self::either(kit, TURNS, [turn.1, "Both turns"], self.both));
                }
            }
            Some(_) => parts.push(Self::either(kit, DECKS, ["This deck", "Every deck"], self.decks)),
            None => parts.push(kit.words("There is nothing in it a rule could be made of.", false, true)),
        }
        let why = parts::written(self.writing.as_ref(), WHY, &self.why);
        parts.push(parts::notes(kit, app, WHY, why, "Why, in your own words."));
        parts.extend(self.said.iter().map(|why| kit.words(why, false, false)));
        Some(Node::column(kit.px(14.0), Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let none = self.picks.is_empty();
        let bare = self.picks.get(self.at).is_some_and(Pick::wants_words) && kotlin::is_blank(&self.wrong);
        let style = ActionStyle { primary: true, disabled: none || bare, ..ActionStyle::default() };
        let why = if none { "There is nothing to make a rule of" } else { "Give the words first" };
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
            kit.action("Never again", style).pressing(Press::new(DONE).unless(none || bare, Some(why))),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        match name {
            WRONG | WHY => self.write(name),
            AGAINST => self.everyone = !self.everyone,
            TURNS => self.both = !self.both,
            DECKS => self.decks = !self.decks,
            CANCEL => return After::Closes,
            DONE => return self.save(app),
            _ => {
                if let Some(at) = name.strip_prefix(PICK).and_then(|n| n.parse().ok()) {
                    (self.at, self.said) = (at, None);
                }
            }
        }
        After::Stays
    }

    fn out_of_sight(&mut self, app: &mut App) {
        let draft = Draft::of(&self.deck).with(WRONG, &self.wrong, "").with(WHY, &self.why, "");
        // What is picked is a click to have again, and is kept with words alone.
        let draft = if draft.words.is_empty() { draft } else { draft.with(PICK, &self.label(), "") };
        drafts::put(app, &self.kept_by(), draft);
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(&crate::desk::Input::Typed(words)));
        self.wrote(wrote)
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        let input = crate::desk::Input::Key(key, false, false, false);
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(&input));
        self.wrote(wrote)
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(&crate::desk::Input::Query(words)));
        self.wrote(wrote)
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}
