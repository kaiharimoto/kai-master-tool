//! "Ai and combos" (`DuelAi.kt`'s `DuelAiDialog`): who plays Ai's seat and how. The app's own search plays it here
//! ([`super::search_seat`]); Ai itself at the table is R7.8's, and the combos under them R7.3d's.

use neue_core::duel::ai::brief;
use neue_core::duel::search::search_player::Strength;
use neue_core::duel::text::words;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::duels::Duels;
use super::library::ai_name;
use super::search_seat::SEARCH;
use crate::shell::{After, App, Dialog};

const TITLE: &str = "Ai and combos";
const PLAYS: &str = "duel:ai:seat:";
const PLAYER: &str = "duel:ai:player:";
const KNOWS: &str = "duel:ai:knows:";
const STRENGTH: &str = "duel:ai:strength:";
const PACE: &str = "duel:ai:pace:";
const ITSELF: &str = "duel:ai:itself";
const DRAWS: &str = "duel:ai:draws";
const TURN: &str = "duel:ai:turn";

/// `DuelPrefs.MODEL`: Ai's own connection.
const MODEL: &str = "model";
/// Each kept word, what it is called and what it means.
const EYES: [(&str, &str, &str); 3] = [
    (brief::SELF, "Its seat's eyes", "Only what that player could see: the honest opponent."),
    (
        brief::AUTO,
        "Auto",
        "Its own seat's eyes, and a peek when it judges a hidden card would change its play \u{2014} every peek written in \
         the log with its reason.",
    ),
    (brief::FULL, "Everything", "Every card, the decks' order aside: for testing a line, not for a fair duel."),
];
const STRENGTHS: [(&str, &str, &str); 3] = [
    ("fast", "Fast", "Answers quickly, thinking lightly: for casual play."),
    (
        "strong",
        "Strong",
        "Thinks hard and checks its playbook before moving: turns take longer, and it plays its best.",
    ),
    ("max", "Max", "Thinks as hard as the model can and reads more before each move: slowest, costs the most."),
];
const PACES: [(i32, &str); 4] = [(0, "At once"), (250, "Quick"), (450, "Watchable"), (900, "Slow")];

/// The dialog.
pub(super) struct AtTheTable;

/// Opens it.
pub(super) fn open(app: &mut App) {
    app.open_dialog(AtTheTable);
}

fn labelled(kit: &Kit, label: &str, held: Vec<Node>) -> Node {
    let mut said = vec![kit.label(label, false)];
    said.extend(held);
    Node::column(0, Bias::START, said)
}

fn choices<'a>(kit: &Kit, name: &str, now: Option<usize>, options: impl Iterator<Item = &'a str>) -> Node {
    let words = options.enumerate().map(|(i, words)| {
        let on = now == Some(i);
        kit.chosen_word(words, on, on).pressing(Press::new(format!("{name}{i}")))
    });
    Node::row(0, Bias::CENTER, words.collect()).outside(vec![kit.flush_start()])
}

fn toggle(kit: &Kit, name: &str, label: &str, on: bool) -> Node {
    let caption = if on { "Turn off" } else { "Turn on" };
    kit.toggle(on, label, false).outside(vec![
        kit.flush_start(),
        Modifier::Describes(label.to_string()),
        Modifier::Press(Press::new(name).caption(caption)),
    ])
}

/// A whole number with its thousands apart.
fn thousands(n: i32) -> String {
    let digits = n.unsigned_abs().to_string();
    let first = digits.len() % 3;
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && i % 3 == first {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// Ai's part: whose seat, who plays it and how, and this turn played now.
fn seat(kit: &Kit, app: &App, duels: &Duels) -> Vec<Node> {
    let Some(g) = &duels.game else { return Vec::new() };
    let (prefs, ai, quiet) = (&app.settings().duel, ai_name(app), |words: &str| kit.words(words, false, true));
    let searches = prefs.ai_player == SEARCH;
    let mut parts = vec![kit.words(&format!("{ai} at the table"), true, false)];
    if !g.state.solo {
        let seats = [0, 1].map(|i| words::seat_name(&g.state, i));
        let now = usize::try_from(prefs.ai_seat).ok();
        parts.push(labelled(kit, "Plays", vec![choices(kit, PLAYS, now, seats.iter().map(String::as_str))]));
        let player = choices(kit, PLAYER, Some(usize::from(searches)), [ai, "Search"].into_iter());
        parts.push(labelled(kit, "Player", vec![player]));
        parts.push(if searches {
            let st = Strength::of(&prefs.ai_strength);
            quiet(&format!(
                "The app's own search plays the seat: no key and no tokens. It searches every line the written effects allow \
                 \u{2014} {}: {} engine moves over {} guesses at your hand a decision \u{2014} and a card with no written \
                 effect plays only by its printed facts. A choice its effect gives you is asked in the Shortcut window.",
                st.label(),
                thousands(st.moves()),
                st.worlds()
            ))
        } else {
            quiet(&format!("{ai} itself at the table is not in this version yet. Search plays the seat without it."))
        });
    }
    let of = |table: &[(&str, &str, &str)], kept: &str| table.iter().position(|(key, ..)| *key == kept);
    let knows = of(&EYES, &prefs.ai_knowledge);
    // Kotlin's words for anything else kept there are the last's.
    let eyes = quiet(EYES[knows.unwrap_or(EYES.len() - 1)].2);
    parts.push(labelled(kit, "Knows", vec![choices(kit, KNOWS, knows, EYES.iter().map(|e| e.1)), eyes]));
    let strength = of(&STRENGTHS, &prefs.ai_strength);
    let means = quiet(STRENGTHS[strength.unwrap_or(1)].2);
    let row = choices(kit, STRENGTH, strength, STRENGTHS.iter().map(|s| s.1));
    parts.push(labelled(kit, "Strength", vec![row, means]));
    let pace = PACES.iter().position(|(ms, _)| *ms == prefs.ai_pace);
    parts.push(labelled(kit, "Pace", vec![choices(kit, PACE, pace, PACES.iter().map(|p| p.1))]));
    if !g.state.solo {
        let label = "Takes its seat's turns by itself";
        parts.push(labelled(kit, label, vec![toggle(kit, ITSELF, label, prefs.ai_plays)]));
    }
    let primary = ActionStyle { primary: true, ..ActionStyle::default() };
    let player = if searches { "Search" } else { ai };
    let turn = kit.action(&format!("Play this turn, {player}"), primary).pressing(Press::new(TURN));
    parts.extend([turn.outside(vec![kit.flush_start()]), Node::space()]);
    parts
}

/// How each turn opens: a table setting, here because it decides who draws for that seat.
fn turns(kit: &Kit, app: &App) -> Vec<Node> {
    let settings = app.settings();
    let on = settings.duel.auto_draw;
    let words = if on {
        let mut words = "After End Turn the table draws one card for the next player \u{2014} never on the first turn \
                         \u{2014} and the turn waits in the Draw Phase: move on (N) through the Standby Phase to Main Phase 1 \
                         yourself."
            .to_string();
        if settings.ai.enabled {
            let ai = ai_name(app);
            words = format!(
                "{words} A response {ai} is watching for in the Draw Phase pauses the draw until {ai} has answered."
            );
        }
        words
    } else {
        "Each turn starts in the Draw Phase with nothing drawn: draw (D) and move on (N) yourself.".to_string()
    };
    let label = "Draw for each turn's player";
    vec![
        kit.words("Turns", true, false),
        labelled(kit, label, vec![toggle(kit, DRAWS, label, on), kit.words(&words, false, true)]),
        Node::space(),
    ]
}

/// The deck's combos, which are R7.3d's to put here.
fn combos(kit: &Kit) -> Vec<Node> {
    vec![kit.words("Combos", true, false), kit.words("Combos are not in this version yet.", false, true)]
}

impl Dialog for AtTheTable {
    fn title(&self, _: &App) -> String {
        TITLE.into()
    }

    fn width(&self) -> f32 {
        600.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let duels = app.held::<Duels>().filter(|_| app.settings().ai.enabled);
        let mut parts = duels.map(|d| seat(kit, app, d)).unwrap_or_default();
        parts.extend(turns(kit, app));
        parts.extend(combos(kit));
        let gap = kit.px(tokens().grid.line as f32);
        Some(Node::column(gap, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, _: &Kit, _: &App) -> Vec<Node> {
        Vec::new()
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        let at = |from: &str| name.strip_prefix(from).and_then(|i| i.parse::<usize>().ok());
        if let Some(i) = at(PLAYS) {
            app.update_settings(|s| s.duel.ai_seat = i32::from(i == 1));
        } else if let Some(i) = at(PLAYER) {
            app.update_settings(|s| s.duel.ai_player = if i == 1 { SEARCH } else { MODEL }.into());
        } else if let Some((key, ..)) = at(KNOWS).and_then(|i| EYES.get(i)) {
            app.update_settings(|s| s.duel.ai_knowledge = (*key).into());
        } else if let Some((key, ..)) = at(STRENGTH).and_then(|i| STRENGTHS.get(i)) {
            app.update_settings(|s| s.duel.ai_strength = (*key).into());
        } else if let Some((ms, _)) = at(PACE).and_then(|i| PACES.get(i)) {
            app.update_settings(|s| s.duel.ai_pace = *ms);
        } else if name == ITSELF {
            app.update_settings(|s| s.duel.ai_plays = !s.duel.ai_plays);
        } else if name == DRAWS {
            app.update_settings(|s| s.duel.auto_draw = !s.duel.auto_draw);
        } else if name == TURN {
            if app.settings().duel.ai_player == SEARCH {
                app.with(|duels: &mut Duels, app| duels.poke_the_search(app, true));
            } else {
                app.missing(&format!("{} at the table", ai_name(app)));
            }
            return After::Closes;
        }
        After::Stays
    }
}

#[cfg(test)]
mod tests {
    use super::thousands;

    #[test]
    fn a_number_is_read_with_its_thousands_apart() {
        let said = [0, 7, 999, 1_000, 12_000, 150_000, 1_234_567].map(thousands);
        assert_eq!(said, ["0", "7", "999", "1,000", "12,000", "150,000", "1,234,567"]);
    }
}
