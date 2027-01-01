//! What Test scores asks of the rules and of card truth Ai has been told, or is told which tool gives it (B1817): nothing is asked of it that
//! it could only have brought along. Rust's own. Nobody is asked.

use neue_core::ai::ai_tools;
use neue_core::ai::eval::eval_sets::{self, CARD_TRUTH, RULINGS};
use neue_core::ai::rules::{game_rules_skill, rules_primer};

/// Where the answer to a question stands.
enum Told {
    /// In the primer, which every conversation and every match has in front of it, by these words.
    Primer(&'static str),
    /// In the `game-rules` skill, by these words.
    Skill(&'static str),
    /// In what this tool answers, which the primer, the skill or the tool's own words send Ai to by these.
    Tool(&'static str, &'static str),
}

use Told::{Primer, Skill, Tool};

const RULES: [(&str, Told); 30] = [
    ("rule-01", Primer("at most 3 copies of a name across all three")),
    ("rule-02", Primer("Main Deck 40\u{2013}60 cards")),
    ("rule-03", Primer("Main Deck 40\u{2013}60 cards")),
    ("rule-04", Primer("Extra Deck 0\u{2013}15")),
    ("rule-05", Primer("The player going first skips the first draw")),
    ("rule-06", Primer("Opponent's LP from 8000 to 0")),
    ("rule-07", Primer("discards down to 6")),
    ("rule-08", Primer("1 Normal Summon or Set per turn")),
    ("rule-09", Primer("3: Counter Traps")),
    ("rule-10", Primer("A response needs Spell Speed at least equal to the last link's (and at least 2)")),
    ("rule-11", Primer("a Trap or Set Quick-Play cannot be activated the turn it was Set")),
    ("rule-12", Primer("a Trap or Set Quick-Play cannot be activated the turn it was Set unless a card says so")),
    ("rule-13", Primer("A Quick-Play from the hand: your own turn only")),
    ("rule-14", Primer("cannot attack that turn")),
    ("rule-15", Primer("Link monsters have no DEF")),
    ("rule-16", Primer("stay in Attack Position")),
    ("rule-17", Primer("Level 5\u{2013}6 needs 1 Tribute")),
    ("rule-18", Primer("Level 7+ needs 2")),
    ("rule-19", Primer("Rank is not Level")),
    ("rule-20", Primer("\"Once per turn\": per copy")),
    ("rule-21", Primer("\"You can only use this effect of X once per turn\": all copies of the name")),
    ("rule-22", Primer("Fusion, Synchro and Xyz monsters from the Extra Deck may go to any Main Monster Zone")),
    ("rule-23", Primer("need an Extra Monster Zone or a Main Monster Zone a Link Arrow points to")),
    (
        "rule-24",
        Primer("A Pendulum monster that would go from the field to the GY goes face-up to the Extra Deck instead"),
    ),
    ("rule-25", Skill("when it leaves the field it simply stops existing")),
    ("rule-26", Skill("A new Field Spell may be activated or Set over your own")),
    ("rule-27", Primer("Before a semicolon: costs")),
    ("rule-28", Tool("rulings", "check them with the `rulings` tool")),
    ("rule-29", Primer("It targets only if it says \"target\"")),
    ("rule-30", Tool("card_info", "The full printed text")),
];

#[test]
fn every_rule_that_is_asked_has_been_told_or_has_its_tool() {
    let set = eval_sets::all().into_iter().find(|set| set.id == RULINGS).expect("the rulings");
    let asked: Vec<&str> = set.items.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(asked, RULES.each_ref().map(|(id, _)| *id), "each question has its place here");
    for (id, told) in &RULES {
        match told {
            Primer(words) => assert!(rules_primer::TEXT.contains(words), "{id}: the primer does not say {words:?}"),
            Skill(words) => assert!(game_rules_skill::BODY.contains(words), "{id}: the skill does not say {words:?}"),
            Tool(name, words) => sent_to(id, name, words),
        }
    }
}

fn sent_to(id: &str, name: &str, words: &str) {
    let tool = ai_tools::all().iter().find(|tool| tool.name == name);
    let own = &tool.unwrap_or_else(|| panic!("{id}: there is no tool {name}")).description;
    let sends = [rules_primer::TEXT, game_rules_skill::BODY, own].iter().any(|text| text.contains(words));
    assert!(sends, "{id}: nothing sends Ai to {name} by {words:?}");
}

/// Card truth is what "only the tools answer": each kind of question by the one that does.
#[test]
fn every_card_truth_that_is_asked_has_its_tool() {
    const KINDS: [(&str, &str, &str); 4] = [
        ("ban-", "banlist", "list by date"),
        ("release-", "card_info", "where and when it was released"),
        ("copies-", "card_info", "every printing counted"),
        ("genesys-", "card_info", "Genesys"),
    ];
    let set = eval_sets::all().into_iter().find(|set| set.id == CARD_TRUTH).expect("the card truths");
    for item in &set.items {
        let kind = KINDS.iter().find(|(kind, ..)| item.id.starts_with(kind));
        let (_, tool, words) = kind.unwrap_or_else(|| panic!("{}: no tool is said to give it", item.id));
        sent_to(&item.id, tool, words);
    }
}
