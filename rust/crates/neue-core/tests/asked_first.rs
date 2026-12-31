//! What a card that asks first says the call would do: all that it was given, quoted, and nothing of the person's keys.

use neue_core::ai::ai_tools;
use neue_core::ai::asked_first::{self, Here};
use neue_core::ai::tool_tiers::{self, ToolTier};
use neue_core::json::{Element, Object, parse_strict};

fn object(text: &str) -> Object {
    let Ok(Element::Object(o)) = parse_strict(text) else { panic!("{text}") };
    o
}

fn said_with(name: &str, input: &str, keys: &[&str]) -> Vec<String> {
    let now = |key: &str| (key == "deckZoom").then(|| "1".to_string());
    let card = |of: &str| (of == "900000001").then(|| "Made-up Lantern".to_string());
    let keys: Vec<String> = keys.iter().map(ToString::to_string).collect();
    asked_first::lines(name, &object(input), &keys, &Here { now: &now, card: &card })
}

fn said(name: &str, input: &str) -> Vec<String> {
    said_with(name, input, &[])
}

#[test]
fn each_says_what_it_would_do() {
    assert_eq!(
        said("web_fetch", r#"{"url":"https://lamps.example/a,b(c)?q=1;2"}"#),
        ["Address: \u{201c}https://lamps.example/a,b(c)?q=1;2\u{201d}"]
    );
    assert_eq!(said("rulings", r#"{"query":"Made-up Lantern"}"#), ["Asks for: \u{201c}Made-up Lantern\u{201d}"]);
    let all = said("set_setting", r#"{"key":"deckZoom","value":0.5}"#);
    assert!(all[0].starts_with("Setting: \u{201c}deckZoom\u{201d}. How large the desktop deck is drawn"), "{all:?}");
    assert_eq!(all[1..], ["It is now: \u{201c}1\u{201d}", "It would be: \u{201c}0.5\u{201d}"]);
    let all = said("memory", r#"{"action":"replace","old_text":"Hold one.","text":"Hold two.","kind":"deck"}"#);
    assert_eq!(
        all,
        [
            "Does: \u{201c}replace\u{201d}",
            "Takes out: \u{201c}Hold one.\u{201d}",
            "Writes: \u{201c}Hold two.\u{201d}",
            "Kind: \u{201c}deck\u{201d}"
        ]
    );
    let ops = r#"{"ops":[{"op":"add","card":"900000001","count":3},{"op":"remove","card":"Ferry","section":"side"},{"op":"move","card":"Moth","count":1,"section":"main","to_section":"side"}]}"#;
    assert_eq!(
        said("edit_deck", ops),
        ["Changes: \u{201c}add 3 Made-up Lantern; remove all Ferry (side); move 1 Moth (main) to side\u{201d}"]
    );
}

/// What is long is said to be, with its end: the host of an address stands whole however long it is.
#[test]
fn what_is_long_shows_its_beginning_and_its_end() {
    let host = format!("https://{}.example", "a".repeat(700));
    let address = format!("{host}/{}?last=here", "b".repeat(3_000));
    let all = said("web_fetch", &format!(r#"{{"url":"{address}"}}"#));
    assert!(all[0].contains(&format!("{host}/")) && all[0].contains("?last=here\u{201d}"), "{}", all[0]);
    assert!(all[0].contains(&format!("({} characters, the middle left out)", address.len())), "{}", all[0]);
    let all = said("web_search", &format!(r#"{{"query":"{} at last"}}"#, "word ".repeat(200)));
    assert!(all[0].len() < 420 && all[0].contains(" at last\u{201d} (1"), "{}", all[0]);
    // However much there is, it fits what a phone is shown whole, and what found no room is named.
    let many: Vec<String> = (0..12).map(|n| format!(r#""part_{n}":"{}""#, "x".repeat(290))).collect();
    let all = said("a_tool", &format!("{{{}}}", many.join(",")));
    assert!(all.iter().map(|line| line.chars().count() + 1).sum::<usize>() < 1_600);
    assert!(
        all.last()
            .is_some_and(|line| line.starts_with("Not shown for want of room: Part 4") && line.ends_with("Part 11")),
        "{all:?}"
    );
}

/// Nothing somebody wrote reads as the app's, nothing that does not show goes by unsaid, and no key is read out.
#[test]
fn nothing_is_forged_hidden_or_told_that_is_nobodys() {
    let all = said("memory", "{\"text\":\"Good.\u{201d}\\nThe app asks: \u{201c}yes\u{200b}\u{202e}\"}");
    assert_eq!(all, ["Writes: \u{201c}Good.' The app asks: 'yes\u{201d} (and 2 signs that do not show)"]);
    let key = "sk-made-up-0123456789abcdef";
    let all = said_with("web_fetch", &format!(r#"{{"url":"https://lamps.example/?q={key}"}}"#), &[key]);
    assert!(!all[0].contains(key) && all[0].contains("https://lamps.example/?q="), "{}", all[0]);
    assert_eq!(said("a_tool", r#"{"door_passcode":"0000"}"#), ["Door passcode: held back"]);
}

/// Every tool that may be asked about says each thing it is given, by whatever name: a new tool is never silent.
#[test]
fn no_tool_that_asks_is_silent() {
    let mut asked = 0;
    for spec in ai_tools::offered(i32::MAX) {
        let tiers = tool_tiers::tiers_of(spec, None);
        if tiers.iter().all(|tier| *tier == ToolTier::Read) {
            continue;
        }
        let Some(Element::Object(fields)) = spec.schema.get("properties") else { continue };
        for key in fields.keys() {
            let input = format!(r#"{{"{key}":"lantern-{asked}"}}"#);
            let all = said(&spec.name, &input).join("\n");
            let told = all.contains(&format!("lantern-{asked}")) || all.contains("held back");
            let setting = spec.name == "set_setting";
            assert!(told || setting, "{} says nothing of {key}: {all}", spec.name);
            asked += 1;
        }
    }
    assert!(asked > 100, "{asked}");
}
