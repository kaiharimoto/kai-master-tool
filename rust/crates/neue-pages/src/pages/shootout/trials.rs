//! The hands behind a number, listed (`TrialsDialog`): each as it was answered, by whom and why, and the way to change an
//! answer of one's own or erase a hand; the ratings are then read again.

use neue_core::shootout::bench::shootout_reasons as reasons;
use neue_core::shootout::bench::shootout_results::Behind;
use neue_core::shootout::bench::shootout_words as words;
use neue_core::shootout::model::trial::Stratum;
use neue_core::shootout::store::shootout_log::{AI, COMPARE, LEFT, PERSON, RIGHT, StoredTrial};
use neue_core::shootout::teach::agreement::{APPRENTICE, AUDIT, CALIBRATION, EXAM, SOLO, SUPERVISED};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::setup::READ;
use super::teach::sentence_of;
use super::{PLAIN, PRIMARY, card_name};
use crate::library;
use crate::shell::{After, App, Dialog, Stands};
use crate::shootout::{Listed, Shootouts};

/// `MAX_LISTED`.
const MOST: usize = 200;

/// A hand's own actions, by its place in the list; an answer by its place among those offered.
const CHANGE: &str = "trials:change:";
const ERASE: &str = "trials:erase:";
const KEEP: &str = "trials:keep:";
const GONE: &str = "trials:gone:";
const TO: &str = "trials:to:";

/// What is being done to a hand of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Doing {
    /// Its answers are offered.
    Changing(String),
    /// It is asked once before it goes.
    Erasing(String),
}

/// `TrialsDialog`. What it lists is [`Shootouts::behind`].
#[derive(Default)]
pub(super) struct Trials {
    doing: Vec<Doing>,
    /// The one hand it shows, for the last answer to be changed; it goes once that is done.
    only: Option<String>,
}

/// The person's last answer open to be changed, which the log keeps as an answer changed: the first one stays written beside it, and
/// what Ai said of the hand before stands. Whether there is one.
pub(super) fn last(app: &mut App) -> bool {
    app.with(|s: &mut Shootouts, app| {
        // Another deck's or another opponent's hands may be on the page since, and a hand may have been erased.
        let here = |id: &String| s.log.as_ref().is_some_and(|log| log.trials.iter().any(|t| t.id == *id));
        let Some(id) = s.last.clone().filter(here) else { return false };
        s.list(Behind::All);
        app.open_dialog(Trials { doing: vec![Doing::Changing(id.clone())], only: Some(id) });
        true
    })
}

/// The answers a hand was offered, best to worst, or a comparison's two hands: as kept, and in words.
fn options(t: &StoredTrial, alone: bool) -> Vec<(&'static str, &'static str)> {
    if t.kind == COMPARE {
        return vec![(LEFT, "The first"), (RIGHT, "The second")];
    }
    words::SCALE.iter().map(|a| (a.name(), words::label(*a, alone))).collect()
}

/// `verdictWords`: a rating's band, or which of a comparison's hands was chosen.
fn verdict(kind: &str, given: Option<&str>, alone: bool) -> String {
    if kind == COMPARE {
        return if given == Some(LEFT) { "Chose the first" } else { "Chose the second" }.to_string();
    }
    let answer = words::SCALE.into_iter().find(|a| Some(a.name()) == given);
    answer.map_or_else(|| given.unwrap_or_default().to_string(), |a| words::label(a, alone).to_string())
}

/// `modeWords`: how an answer was given.
fn mode_words(mode: &str) -> &str {
    match mode {
        CALIBRATION => "calibration set",
        EXAM => "exam",
        APPRENTICE => "apprentice",
        SUPERVISED => "supervised",
        AUDIT => "audit",
        mode => mode,
    }
}

/// The app's short date and time where the device is, `3 Oct, 23:46`: `zone` says how far that is ahead of UTC at a moment.
fn when(at: i64, zone: fn(i64) -> i64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let at = at.saturating_add(zone(at));
    let (_, month, day) = library::civil(at.div_euclid(86_400_000));
    let minutes = at.rem_euclid(86_400_000) / 60_000;
    let month = usize::try_from(month - 1).ok().and_then(|at| MONTHS.get(at)).copied().unwrap_or_default();
    format!("{day} {month}, {:02}:{:02}", minutes / 60, minutes % 60)
}

/// The number's own title.
fn title(app: &App, s: &Shootouts, listed: &Listed) -> String {
    let ai = app.assistant();
    let card = |id: i32| card_name(app, id).unwrap_or_else(|| id.to_string());
    let at = |of: &Stratum| words::stratum(*of);
    match &listed.behind {
        Behind::Card(id, of) => format!("{} · {}", card(*id), at(of)),
        Behind::Drawn(id, of) => format!("{} as your draw · {}", card(*id), at(of)),
        Behind::Pair(a, b, _) => format!("{} + {}", card(*a), card(*b)),
        Behind::WinRate(of) => format!("Every hand · {}", at(of)),
        Behind::Tagged(tag, of, held) => {
            let held =
                held.map(|(id, holding)| format!(" · {} {}", if holding { "holding" } else { "without" }, card(id)));
            format!("{}{} · {}", reasons::words(tag), held.unwrap_or_default(), at(of))
        }
        Behind::Deciding(id, of) => format!("{} decided it · {}", card(*id), at(of)),
        Behind::Pattern(key, of) => format!("{} · {}", listed.pattern.as_ref().unwrap_or(key), at(of)),
        Behind::Plan(of, _, false) => format!("Your plan · {}", at(of)),
        Behind::Plan(of, _, true) => format!("{}'s plan · {}", s.opponent_name().unwrap_or("Their"), at(of)),
        Behind::All => "Every hand".to_string(),
        Behind::Ai => format!("Every answer of {ai}'s"),
        Behind::Kind(key, true) => format!("Audits · {}", sentence_of(key)),
        Behind::Kind(key, false) => format!("{ai} beside you · {}", sentence_of(key)),
    }
}

/// A line of the list being drawn.
struct Line<'a> {
    kit: &'a Kit,
    app: &'a App,
    s: &'a Shootouts,
    alone: bool,
    ai: &'a str,
}

impl Line<'_> {
    fn words(&self, words: &str, quiet: bool, lines: usize) -> Node {
        let colour = if quiet { self.kit.colors.quiet } else { self.kit.colors.ink };
        self.kit.nu_text(words, Role::Text, colour, Some(lines), TextAlign::Left)
    }

    fn card(&self, id: i32) -> String {
        card_name(self.app, id).unwrap_or_else(|| id.to_string())
    }

    fn names(&self, ids: &[i32]) -> String {
        ids.iter().map(|id| self.card(*id)).collect::<Vec<_>>().join(", ")
    }

    /// How it was given, in a few words.
    fn marks(&self, t: &StoredTrial, older: bool) -> Vec<String> {
        let (of_ai, solo) = (t.judge == AI, t.mode.as_deref() == Some(SOLO));
        let first = t.first.as_deref().filter(|_| t.adjusted.is_some());
        let first = first.map(|was| {
            format!("changed from {}", neue_core::kotlin::lowercase(&verdict(&t.kind, Some(was), self.alone)))
        });
        [
            (t.reason == "plain" && t.judge == PERSON).then(|| "shuffled".to_string()),
            (t.reason == "repeat").then(|| "shown again".to_string()),
            t.saw_ai.then(|| format!("saw {} first", self.ai)),
            of_ai.then(|| if solo { format!("{} alone", self.ai) } else { self.ai.to_string() }),
            t.mode.as_deref().filter(|_| !solo).map(|mode| mode_words(mode).to_string()),
            older.then(|| "older plan".to_string()),
            first,
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// `TrialLine`.
    fn draw(&self, at: usize, (t, older): &(StoredTrial, bool), doing: Option<&Doing>) -> Node {
        let kit = self.kit;
        let of = Stratum::ENTRIES.into_iter().find(|of| of.name() == t.stratum);
        let given = verdict(&t.kind, t.given(), self.alone);
        let mut head = vec![
            kit.label(&if t.at > 0 { when(t.at, self.app.zone) } else { String::new() }, true),
            self.words(of.map_or(t.stratum.as_str(), |of| words::stratum(of)), true, 1),
            // What was answered has what the rest leaves, and with large letters its own room.
            if kit.large() { kit.label(&given, false) } else { kit.label(&given, false).weighted(1.0, true) },
        ];
        let marks = self.marks(t, *older);
        if !marks.is_empty() {
            head.push(self.words(&marks.join(" · "), true, 1));
        }
        let gap = kit.px((tokens().grid.unit * 2) as f32);
        let mut line = vec![kit.across(gap, head).with(Modifier::FillMaxWidth)];
        // Ai's own line: how sure it said it was, and why.
        if let Some(said) = t.ai.as_ref().filter(|_| t.judge == AI) {
            let sure = said.sure.map(|sure| words::certainty(sure).to_string());
            let why = said.why.as_ref().map(|why| format!("“{why}”"));
            let said: Vec<String> = [sure, why].into_iter().flatten().collect();
            line.push(self.words(&said.join(" · "), false, 2));
        }
        // Why, in the person's words, and whether the model was surprised.
        let tags: Vec<&str> = t.tags.iter().map(|tag| reasons::words(tag)).collect();
        let why = [
            (!tags.is_empty()).then(|| tags.join(", ")),
            t.decisive.map(|id| format!("decided by {}", self.card(id))),
            t.surprised.map(|chance| format!("the model gave it {}", words::chance(chance))),
        ];
        let why: Vec<String> = why.into_iter().flatten().collect();
        if !why.is_empty() {
            line.push(self.words(&format!("Why: {}", why.join(" · ")), false, 2));
        }
        let notes = self.s.log.iter().flat_map(|log| log.notes_on(&t.id));
        line.extend(notes.map(|note| self.words(&format!("Note: {}", note.text), false, 3)));
        if t.kind == COMPARE {
            line.push(self.words(&format!("First: {}", self.names(&t.left)), false, 2));
            line.push(self.words(&format!("Second: {}", self.names(&t.right)), false, 2));
        } else {
            line.push(self.words(&format!("Yours: {}", self.names(&t.hand)), false, 2));
        }
        line.extend(t.opponent.as_ref().map(|hand| self.words(&format!("Theirs: {}", self.names(hand)), true, 2)));
        line.push(self.edits(at, t, doing));
        Node::column(0, Bias::START, line).with(Modifier::FillMaxWidth)
    }

    /// `TrialEdits`: the person's answer changed in place, and any hand erased, asked once before it goes.
    fn edits(&self, at: usize, t: &StoredTrial, doing: Option<&Doing>) -> Node {
        let kit = self.kit;
        let act = |words: &str, style: ActionStyle, prefix: &str| {
            kit.action(words, style).pressing(Press::new(format!("{prefix}{at}")))
        };
        let mine = t.judge == PERSON;
        let row = match doing {
            Some(Doing::Erasing(_)) => {
                let (ask, gone) = if mine {
                    ("Erase this hand? Its notes, and any answer of Ai's to it, go too.", "Erase hand")
                } else {
                    ("Erase this answer?", "Erase answer")
                };
                let across = kit.px(tokens().grid.unit as f32);
                let ask = self.words(ask, false, 2).outside(vec![Modifier::Padding(across, 0, across, 0)]);
                vec![ask, act("Keep", PLAIN, KEEP), act(gone, PRIMARY, GONE)]
            }
            Some(Doing::Changing(_)) => {
                let one = |(i, (kept, words)): (usize, (&str, &str))| {
                    let style = ActionStyle { toggled: Some(Some(kept) == t.given()), ..PLAIN };
                    kit.action(words, style).pressing(Press::new(format!("{TO}{at}:{i}")))
                };
                let mut row: Vec<Node> = options(t, self.alone).into_iter().enumerate().map(one).collect();
                row.push(act("Cancel", PLAIN, KEEP));
                row
            }
            None => {
                let change = mine.then(|| act("Change answer", PLAIN, CHANGE));
                change.into_iter().chain([act("Erase", PLAIN, ERASE)]).collect()
            }
        };
        Node::flow(0, neue_kit::layout::Along::Start, 0, row).outside(vec![kit.flush_start()])
    }
}

impl Trials {
    fn doing(&self, id: &str) -> Option<&Doing> {
        self.doing.iter().find(|doing| match doing {
            Doing::Changing(of) | Doing::Erasing(of) => of == id,
        })
    }

    fn set(&mut self, id: &str, doing: Option<Doing>) {
        self.doing.retain(|was| !matches!(was, Doing::Changing(of) | Doing::Erasing(of) if of == id));
        self.doing.extend(doing);
    }
}

impl Dialog for Trials {
    fn stands(&self) -> Stands {
        Stands::Page
    }

    fn title(&self, app: &App) -> String {
        if self.only.is_some() {
            return "Your last answer".to_string();
        }
        let listed = app.held::<Shootouts>().and_then(|s| Some(title(app, s, s.behind.as_ref()?)));
        listed.unwrap_or_default()
    }

    fn describes(&self, app: &App) -> Option<String> {
        if self.only.is_some() {
            return Some("An answer before it is changed under Results, behind a card's number.".to_string());
        }
        let trials = app.held::<Shootouts>()?.behind.as_ref()?.trials.as_ref()?;
        // A hand that Ai answered too is listed with each answer, and is one hand, as the number's own count has it.
        let hands: std::collections::HashSet<&str> =
            trials.iter().map(|(t, _)| t.of.as_deref().unwrap_or(t.id.as_str())).collect();
        Some(format!(
            "{} behind this number, newest first. Change an answer you gave, or erase a hand: the ratings are read again.",
            words::hands(hands.len())
        ))
    }

    fn width(&self) -> f32 {
        READ
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let s = app.held::<Shootouts>()?;
        let Some(trials) = &s.behind.as_ref()?.trials else {
            return Some(kit.working("Reading every trial", None));
        };
        let alone = s.stand.as_ref().is_none_or(crate::shootout::Stand::alone);
        let line = Line { kit, app, s, alone, ai: app.assistant() };
        if let Some(only) = &self.only {
            let found = trials.iter().enumerate().find(|(_, t)| t.0.id == *only);
            return Some(found.map_or_else(
                || kit.words("That hand has been erased.", false, true),
                |(i, t)| line.draw(i, t, self.doing(only)),
            ));
        }
        let shown = trials.iter().take(MOST).enumerate();
        let mut lines: Vec<Node> = shown.map(|(i, t)| line.draw(i, t, self.doing(&t.0.id))).collect();
        if trials.len() > MOST {
            lines.push(kit.words(&format!("And {} older.", trials.len() - MOST), false, true));
        }
        Some(Node::column(kit.px(tokens().grid.line as f32), Bias::START, lines))
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        let place = |prefix: &str| name.strip_prefix(prefix);
        let what = [CHANGE, ERASE, KEEP, GONE, TO].into_iter().find_map(|p| Some((p, place(p)?)));
        let Some((what, rest)) = what else { return After::Stays };
        let (at, to) = rest.split_once(':').unwrap_or((rest, ""));
        let trial = app.held::<Shootouts>().and_then(|s| {
            let trials = s.behind.as_ref()?.trials.as_ref()?;
            let alone = s.stand.as_ref().is_none_or(crate::shootout::Stand::alone);
            Some((trials.get(at.parse::<usize>().ok()?)?.0.clone(), alone))
        });
        let Some((t, alone)) = trial else { return After::Stays };
        self.set(&t.id, None);
        match what {
            CHANGE => self.doing.push(Doing::Changing(t.id)),
            ERASE => self.doing.push(Doing::Erasing(t.id)),
            GONE => app.with(|s: &mut Shootouts, _| s.erase(&t)),
            TO => {
                let to = to.parse::<usize>().ok().and_then(|at| options(&t, alone).get(at).copied());
                if let Some((to, words)) = to.filter(|(to, _)| Some(*to) != t.given()) {
                    app.with(|s: &mut Shootouts, _| s.adjust(&t, to));
                    if self.only.is_some() {
                        app.note(format!("Your last answer is \u{201c}{words}\u{201d} now."));
                    }
                }
            }
            _ => {}
        }
        if self.only.is_some() && matches!(what, TO | KEEP | GONE) {
            return After::Closes;
        }
        After::Stays
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_said_as_a_short_date_and_a_time() {
        assert_eq!(when(1_797_975_000_000, |_| 0), "22 Dec, 21:30");
        assert_eq!(when(0, |_| 0), "1 Jan, 00:00");
        assert_eq!(when(1_788_220_799_000, |_| 0), "31 Aug, 23:59");
        // Ahead of it the next day, behind it the one before, and as the moment itself has it.
        assert_eq!(when(1_797_975_000_000, |_| 19_800_000), "23 Dec, 03:00");
        assert_eq!(when(0, |_| -18_000_000), "31 Dec, 19:00");
        let summer = |at| if at < 1_792_890_000_000 { 7_200_000 } else { 3_600_000 };
        assert_eq!(when(1_792_889_999_000, summer), "25 Oct, 02:59");
        assert_eq!(when(1_792_890_000_000, summer), "25 Oct, 02:00");
    }

    #[test]
    fn an_answer_is_said_as_it_was_offered() {
        assert_eq!(verdict("compare", Some(LEFT), true), "Chose the first");
        assert_eq!(verdict("compare", Some(RIGHT), true), "Chose the second");
        assert_eq!(verdict("rate", Some("CLEAR_WIN"), false), "Clear win");
        assert_eq!(verdict("rate", Some("SOME_NEW"), false), "SOME_NEW", "a later version's");
        assert_eq!(verdict("rate", None, false), "");
    }
}
