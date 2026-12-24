//! Ai's rows of "Ai and combos" (`DuelAi.kt`'s `DuelAiDialog`, whose others are [`super::combos`]'s): who plays Ai's seat
//! and how: Ai itself ([`super::at_table`]), or the app's own search ([`super::search_seat`]).

use neue_core::duel::ai::brief;
use neue_core::duel::search::search_player::Strength;
use neue_core::duel::text::words;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;

use super::at_table::Want;
use super::combos::{labelled, switch};
use super::duels::Duels;
use super::library::ai_name;
use super::search_seat::SEARCH;
use crate::shell::{After, App};

const PLAYS: &str = "duel:ai:seat:";
const PLAYER: &str = "duel:ai:player:";
const KNOWS: &str = "duel:ai:knows:";
const STRENGTH: &str = "duel:ai:strength:";
const PACE: &str = "duel:ai:pace:";
const ITSELF: &str = "duel:ai:itself:";
const TURN: &str = "duel:ai:turn";
const YOURS: &str = "duel:ai:yours:";
const WATCHES: &str = "duel:ai:watches:";
const CLEAR: &str = "duel:ai:unwatch";
const YOURS_TOO: &str = "May move your cards too";
const RESPONDS: &str = "Responds by itself";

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

fn choices<'a>(kit: &Kit, name: &str, now: Option<usize>, options: impl Iterator<Item = &'a str>) -> Node {
    let words = options.enumerate().map(|(i, words)| {
        let on = now == Some(i);
        kit.chosen_word(words, on, on).pressing(Press::new(format!("{name}{i}")))
    });
    Node::row(0, Bias::CENTER, words.collect()).outside(vec![kit.flush_start()])
}

/// A whole number with its thousands apart.
pub(super) fn thousands(n: i32) -> String {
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
pub(super) fn seat(kit: &Kit, app: &App, duels: &Duels) -> Vec<Node> {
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
            Node::space()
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
        parts.push(labelled(kit, label, vec![switch(kit, prefs.ai_plays, label, ITSELF)]));
        if !searches {
            let means = if prefs.ai_both_seats {
                format!("{ai} may move either seat's cards, when you ask it to.")
            } else {
                format!("{ai} moves only its own seat's cards; on your turn it asks you to move the phase on.")
            };
            let both = switch(kit, prefs.ai_both_seats, YOURS_TOO, YOURS);
            parts.push(labelled(kit, YOURS_TOO, vec![both, quiet(&means)]));
            let means = if prefs.ai_triggers {
                format!(
                    "{ai} leaves watches for what its hand could answer \u{2014} a Summon, an activation, leaving a phase \u{2014} \
                     and the table wakes it on those alone; your move waits for its answer."
                )
            } else {
                format!("{ai} reads the table only when you cue it.")
            };
            let answers = switch(kit, prefs.ai_triggers, RESPONDS, WATCHES);
            parts.push(labelled(kit, RESPONDS, vec![answers, quiet(&means)]));
        }
        // Behind Thinking, as in the log: what Ai waits for tells what it holds.
        if let Some(kinds) = duels.watched_kinds(app) {
            let clear = kit.action("Clear", ActionStyle::default()).pressing(Press::new(CLEAR));
            let words = kit.words(&format!("Watching for {kinds}"), false, false).weighted(1.0, true);
            parts.push(Node::row(kit.px(8.0), Bias::CENTER, vec![words, clear]).with(Modifier::FillMaxWidth));
        }
    }
    let primary = ActionStyle { primary: true, ..ActionStyle::default() };
    let player = if searches { "Search" } else { ai };
    let turn = kit.action(&format!("Play this turn, {player}"), primary).pressing(Press::new(TURN));
    parts.extend([turn.outside(vec![kit.flush_start()]), Node::space()]);
    parts
}

/// One of these rows pressed. None when it is no press of theirs.
pub(super) fn chose(app: &mut App, name: &str) -> Option<After> {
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
    } else if let Some(way) = name.strip_prefix(ITSELF) {
        let on = way == "on";
        app.update_settings(|s| s.duel.ai_plays = on);
    } else if let Some(way) = name.strip_prefix(YOURS) {
        let on = way == "on";
        app.update_settings(|s| s.duel.ai_both_seats = on);
    } else if let Some(way) = name.strip_prefix(WATCHES) {
        let on = way == "on";
        app.update_settings(|s| s.duel.ai_triggers = on);
    } else if name == CLEAR {
        app.with(|duels: &mut Duels, _| duels.unwatch(None));
    } else if name == TURN {
        if app.settings().duel.ai_player == SEARCH {
            app.with(|duels: &mut Duels, app| duels.poke_the_search(app, true));
        } else {
            app.with(|duels: &mut Duels, _| duels.ai.wants.push(Want::Turn));
        }
        return Some(After::Closes);
    } else {
        return None;
    }
    Some(After::Stays)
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
