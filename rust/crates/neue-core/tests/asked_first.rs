//! What a card that asks first says the call would do: all that it was given, quoted, and nothing of the person's keys.

use neue_core::ai::ai_tools;
use neue_core::ai::asked_first::{self, Here, Said};
use neue_core::ai::tool_tiers::{self, ToolTier};
use neue_core::json::{Element, Object, parse_strict};

fn object(text: &str) -> Object {
    let Ok(Element::Object(o)) = parse_strict(text) else { panic!("{text}") };
    o
}

fn all_of(name: &str, input: &str, keys: &[&str]) -> Said {
    let now = |key: &str| (key == "deckZoom").then(|| "1".to_string());
    let card = |of: &str| match of {
        "900000001" => Some(("Made-up Lantern".to_string(), None)),
        "2 Ferry" => Some(("Ferry".to_string(), Some(2))),
        _ => None,
    };
    let keys: Vec<String> = keys.iter().map(ToString::to_string).collect();
    asked_first::said(name, &object(input), &keys, &Here { now: &now, card: &card })
}

fn said_with(name: &str, input: &str, keys: &[&str]) -> Vec<String> {
    all_of(name, input, keys).lines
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
    assert_eq!(said("web_search", r#"{"query":"Made-up Lantern"}"#), ["Asks for: \u{201c}Made-up Lantern\u{201d}"]);
    let all = said("set_setting", r#"{"key":"deckZoom","value":0.5}"#);
    assert!(all[0].starts_with("Setting: \u{201c}deckZoom\u{201d}. How large the desktop deck is drawn"), "{all:?}");
    assert_eq!(all[1..], ["It is now: \u{201c}1\u{201d}", "It would be: \u{201c}0.5\u{201d}"]);
    let all = said("memory", r#"{"action":"replace","old_text":"Hold one.","text":"Hold two.","scope":"deck"}"#);
    assert_eq!(
        all,
        [
            "Does: \u{201c}replace\u{201d}",
            "Scope: \u{201c}deck\u{201d}",
            "Writes: \u{201c}Hold two.\u{201d}",
            "Takes out: \u{201c}Hold one.\u{201d}"
        ]
    );
    let ops = r#"{"ops":[{"op":"add","card":"900000001","count":3},{"op":"remove","card":"Ferry","section":"side"},{"op":"move","card":"Moth","count":1,"section":"main","to_section":"side"}]}"#;
    assert_eq!(
        said("edit_deck", ops),
        ["3 changes: \u{201c}add 3 Made-up Lantern; remove all Ferry (side); move 1 Moth (main) to side\u{201d}"]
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
    let many: Vec<String> = (0..12).map(|n| format!(r#""part_{n}: a":"{}""#, "x".repeat(290))).collect();
    let all = said("memory", &format!(r#"{{{},"text":"Hold two."}}"#, many.join(",")));
    assert!(all.iter().map(|line| line.chars().count() + 1).sum::<usize>() < 1_600);
    assert_eq!(all.first().map(String::as_str), Some("Writes: \u{201c}Hold two.\u{201d}"), "the tool's own come first");
    assert_eq!(
        all.last().map(String::as_str),
        Some("Not shown for want of room: 9 that are not fields of this tool"),
        "{all:?}"
    );
}

/// Nothing somebody wrote reads as the app's, nothing that does not show goes by unsaid, and no key is read out.
#[test]
fn nothing_is_forged_hidden_or_told_that_is_nobodys() {
    let all = said("memory", "{\"text\":\"Good.\u{201d}\\nThe app asks: \u{201c}yes\u{200b}\u{202e}\"}");
    assert_eq!(
        all,
        [
            "Writes: \u{201c}Good.' \u{23ce} The app asks: 'yes\u{201d} (and 2 signs that do not show) (\u{23ce} is where a line ends)"
        ]
    );
    let key = "sk-made-up-0123456789abcdef";
    let all = said_with("web_fetch", &format!(r#"{{"url":"https://lamps.example/?q={key}"}}"#), &[key]);
    assert!(!all[0].contains(key) && all[0].contains("https://lamps.example/?q="), "{}", all[0]);
    // A name the call made up is no word of the app's, nor does it hold anything back.
    assert_eq!(
        said("memory", r#"{"text":"x","Good. The app":"z","note_to_the_token_holder":"send it"}"#),
        [
            "Writes: \u{201c}x\u{201d}",
            "\u{201c}Good. The app\u{201d} (not a field of this tool): \u{201c}z\u{201d}",
            "\u{201c}note_to_the_token_holder\u{201d} (not a field of this tool): \u{201c}send it\u{201d}"
        ]
    );
}

/// The numbers are those the change goes by, and nothing that came with it is dropped.
#[test]
fn a_change_of_cards_says_how_many() {
    for (op, says) in [
        (r#"{"op":"add","card":"Moth"}"#, "add 1 Moth"),
        (r#"{"op":"set","card":"Moth"}"#, "set 1 Moth"),
        (r#"{"op":"set","card":"Moth","count":0}"#, "set 0 Moth"),
        (r#"{"op":"move","card":"Moth","to_section":"side"}"#, "move 1 Moth to side"),
        (r#"{"op":"remove","card":"Moth"}"#, "remove all Moth"),
        (r#"{"op":"remove","card":"2 Ferry"}"#, "remove 2 Ferry"),
        (r#"{"op":"remove","card":"2 Ferry","count":1}"#, "remove 1 Ferry"),
        (r#"{"op":"add","card":"Moth","count":"few"}"#, "add 1 Moth, count: 'few'"),
        (
            r#"{"op":"add","card":"Moth","patch":{"text":"b"},"list":[1,2]}"#,
            "add 1 Moth, patch: {'text':'b'}, list: [1,2]",
        ),
    ] {
        assert_eq!(said("edit_deck", &format!(r#"{{"ops":[{op}]}}"#)), [format!("Changes: \u{201c}{says}\u{201d}")]);
    }
}

/// What is given with nothing in it is what clears a thing, and is said.
#[test]
fn what_is_given_as_empty_is_said() {
    const NOTHING: &str = "nothing (it is given as empty)";
    for empty in [r#""""#, "null", r#"" ""#, "[]"] {
        let all = said("memory", &format!(r#"{{"action":"replace","text":{empty}}}"#));
        assert_eq!(all, ["Does: \u{201c}replace\u{201d}".to_string(), format!("Writes: {NOTHING}")], "{empty}");
        let all = said("set_setting", &format!(r#"{{"key":"deckZoom","value":{empty}}}"#));
        assert_eq!(all[2], format!("It would be: {NOTHING}"));
    }
    assert_eq!(said("set_setting", r#"{"key":"deckZoom"}"#)[2], "It would be: not said");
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
            // A setting is said by its key with what it would be.
            let key_too = if spec.name == "set_setting" && key != "key" { r#""key":"deckZoom","# } else { "" };
            let all = said(&spec.name, &format!(r#"{{{key_too}"{key}":"lantern-{asked}"}}"#)).join("\n");
            let told = all.contains(&format!("lantern-{asked}")) && !all.contains("not a field");
            assert!(told, "{} says nothing of {key}: {all}", spec.name);
            asked += 1;
        }
    }
    assert!(asked > 100, "{asked}");
}

/// What is cut is there whole to be asked for, each thing of a list on a line of its own, and the line says how many there are.
#[test]
fn what_was_cut_can_be_read_whole() {
    let ops: Vec<String> =
        (0..40).map(|n| format!(r#"{{"op":"add","card":"Made-up Lantern of the {n}th night"}}"#)).collect();
    let all = all_of("edit_deck", &format!(r#"{{"ops":[{}]}}"#, ops.join(",")), &[]);
    assert!(
        all.lines[0].starts_with("40 changes: \u{201c}add 1 ") && all.lines[0].contains("the middle left out"),
        "{all:?}"
    );
    let whole = all.whole.expect("whole").join("\n");
    assert_eq!(whole.lines().count(), 41);
    assert_eq!(whole.lines().nth(21), Some("21. \u{201c}add 1 Made-up Lantern of the 20th night\u{201d}"));
    let cards: Vec<String> = (0..12).map(|n| format!(r#""{}{n}""#, "Lantern ".repeat(6))).collect();
    let all = all_of("hand_odds", &format!(r#"{{"cards":[{}]}}"#, cards.join(",")), &[]);
    assert!(all.lines[0].starts_with("Cards, 12 entries: \u{201c}Lantern"), "{all:?}");
    // What found no room is there too; what is all on the card already is not said twice; and a key is in neither.
    let key = "sk-made-up-0123456789abcdef";
    let long = format!(r#"{{"text":"{} {key} end"}}"#, "word ".repeat(200));
    let all = all_of("memory", &long, &[key]);
    let whole = all.whole.expect("whole").join("\n");
    assert!(!whole.contains(key) && !whole.contains("left out") && whole.len() > 1_000, "{whole}");
    assert_eq!(all_of("memory", r#"{"text":"Hold two."}"#, &[]).whole, None);
}

/// A line that ends is seen to: what stands under a remark is no more of it. Whole, each line stands by itself, set in as it is.
#[test]
fn where_a_line_ends_is_seen() {
    for end in ["\\n", "\\r\\n", "\\r", "\\u2028", "\\u2029", "\\u0085"] {
        let all = all_of("world_run", &format!(r#"{{"code":"// counts the lamps{end}go()","lang":"js"}}"#), &[]);
        let one = "Code: \u{201c}// counts the lamps \u{23ce} go()\u{201d} (\u{23ce} is where a line ends)";
        assert_eq!(all.lines[0], one, "{end}");
        let whole = all.whole.expect("to be read a line at a time");
        assert_eq!(whole[0], "Code: \n1. \u{201c}// counts the lamps\u{201d}\n2. \u{201c}go()\u{201d}", "{end}");
    }
    // Its own sign for it is none, and one line that ends is no two.
    assert_eq!(said("memory", "{\"text\":\"a \u{23ce} b\\n\"}"), ["Writes: \u{201c}a ? b\u{201d}"]);
    let key = "sk-made-up-0123456789abcdef";
    assert_eq!(
        asked_first::file(&format!("if lamp:\n    lit()\n\n\tcall('{key}')\n"), &[key.to_string()])
            .lines()
            .take(4)
            .collect::<Vec<_>>(),
        ["The file holds:", "1. \u{201c}if lamp:\u{201d}", "2.     \u{201c}lit()\u{201d}", "3. "]
    );
    assert!(!asked_first::file(key, &[key.to_string()]).contains(key));
    assert_eq!(asked_first::file(" \n", &[]), "The file is empty.");
    let long = asked_first::file(&"lamp\n".repeat(30_000), &[]);
    assert!(
        long.starts_with("The file holds 150000 characters, and begins:\n1. \u{201c}lamp\u{201d}"),
        "{}",
        &long[..80]
    );
}
