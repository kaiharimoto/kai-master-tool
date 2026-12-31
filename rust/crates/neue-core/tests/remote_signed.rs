//! What the phone's owner signs holds the whole of what the desk then does: of every kind of message, each field changed in
//! turn is another approval. And whichever of them says what is done is in the words its prompt shows. All made up.

use neue_core::ai::remote::remote_messages::{approves, decode, words};
use neue_core::json::{self, Element};

/// One of every kind that is signed, whole, and which of its fields say what is done.
const ALL: &[(&str, &[&str])] = &[
    (r#"{"type":"answer","conversation":"s1","question":"q1","reply":"yes","print":"p"}"#, &[]),
    (
        r#"{"type":"start","profile":"study","brief":"look","minutes":30,"deck":"d1","deckName":"One","insideOnly":true}"#,
        &["profile", "brief", "minutes", "deckName", "insideOnly"],
    ),
    (r#"{"type":"review","conversation":"s1","change":"1","keep":true,"print":"p"}"#, &["keep"]),
    (r#"{"type":"feedback","conversation":"s1","change":"1","kind":"good","print":"p"}"#, &["kind"]),
    (r#"{"type":"schedule","id":"x","op":"pause","print":"p"}"#, &["op"]),
    (
        r#"{"type":"swarm-reverse","campaign":"c","n":1,"to":"keep","why":"because","print":"p","sampled":true}"#,
        &["to"],
    ),
    (
        r#"{"type":"swarm-reverse-batch","campaign":"c","ns":[1,2],"to":"keep","why":"because","print":"p","sampled":[1]}"#,
        &["ns", "to"],
    ),
    (
        r#"{"type":"swarm-steer","campaign":"c","deck":"d","target":"t","mark":"DEEPER","words":"more","print":"p"}"#,
        &["target", "mark", "words"],
    ),
    (r#"{"type":"swarm-route","campaign":"c","order":"o","print":"p"}"#, &["order"]),
    (r#"{"type":"swarm-class","campaign":"c","cls":"k","op":"pause","print":"p"}"#, &["cls", "op"]),
    (r#"{"type":"swarm-start","campaign":"c","op":"pause","print":"p"}"#, &["op"]),
    (
        r#"{"type":"decide","deck":"d","id":"q1","yes":true,"why":"because","print":"p","parts":["q1/a","q2/b"]}"#,
        &["yes"],
    ),
];

/// `value`, and something else in its place that its field may hold.
fn other(key: &str, value: &Element) -> Element {
    let next = match (key, value.content()) {
        ("op", _) => Element::string("stop".to_string()),
        ("to", _) => Element::string("undo".to_string()),
        ("kind", _) => Element::string("not_good".to_string()),
        ("mark", _) => Element::string("WRONG".to_string()),
        ("parts", _) => json::parse_strict(r#"["q1/a","q2/c"]"#).expect("a list"),
        (_, None) => json::parse_strict("[1,2,3]").expect("a list"),
        (_, Some("true")) => Element::literal("false".to_string()),
        (_, Some(was)) if matches!(value, Element::Primitive { is_string: false, .. }) => {
            Element::literal(format!("{was}1"))
        }
        (_, Some(was)) => Element::string(format!("{was}x")),
    };
    assert_ne!(json::to_text(&next), json::to_text(value), "{key}");
    next
}

#[test]
fn no_field_of_a_message_is_left_out_of_what_is_signed_nor_a_deed_out_of_what_is_shown() {
    let mut seen = 0;
    for (text, deeds) in ALL {
        let whole = decode(text).unwrap_or_else(|| panic!("{text}"));
        let (signed, shown) = (approves(&whole).expect(text), words(&whole, "Ai", "it").expect(text));
        let Ok(Element::Object(fields)) = json::parse_strict(text) else { panic!("{text}") };
        for key in fields.keys().filter(|key| *key != "type") {
            let value = fields.get(key).expect("its value");
            let mut changed = fields.clone();
            changed.put(key.to_string(), other(key, value));
            let changed = json::to_text(&Element::Object(changed));
            // A reply other than yes grants nothing, and nothing is signed for it.
            let changed = decode(&changed).unwrap_or_else(|| panic!("{changed}"));
            // A deck's name is only shown: the deck itself is what is signed and what the desk holds to.
            assert_eq!(approves(&changed).as_ref() == Some(&signed), key == "deckName", "{key} of {text}");
            let says = words(&changed, "Ai", "it").as_ref() != Some(&shown);
            assert!(says || !deeds.contains(&key), "{key} of {text} is not in what is shown");
            seen += 1;
        }
    }
    // As many as these classes have, but for a Stop's two: a field that is added is held here too.
    let source = include_str!("../src/ai/remote/remote_messages.rs");
    let classes = source.split_once("\nmessages! {").expect("the kinds").0;
    let fields = classes.lines().filter(|l| l.contains("\" => pub ") && !l.contains("\"approval\"")).count();
    assert_eq!(seen, fields - 2);
}

/// The kinds this holds are all there are, but for a Stop, which grants nothing.
#[test]
fn every_kind_that_is_signed_is_held_here() {
    let source = include_str!("../src/ai/remote/remote_messages.rs");
    let begun = source.split_once("\nmessages! {").expect("the kinds").1.split_once("\n}").expect("their end").0;
    let kinds: Vec<&str> = begun.lines().filter_map(|l| l.split_once(" = \"")?.1.split('"').next()).collect();
    let held: Vec<String> = ALL.iter().map(|(text, _)| text.split('"').nth(3).expect("a kind").to_string()).collect();
    assert_eq!(kinds.into_iter().filter(|kind| *kind != "stop").collect::<Vec<_>>(), held);
    assert!(approves(&decode(r#"{"type":"stop","conversation":"s1"}"#).expect("a stop")).is_none());
}
