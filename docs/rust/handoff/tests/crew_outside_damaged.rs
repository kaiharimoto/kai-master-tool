/// A record that is damaged says nothing of who read what, and so everybody in it had read outside: cut off anywhere, or with
/// a part in it that is no JSON, whichever task the part is under.
#[test]
fn a_damaged_record_is_read_as_tainted_for_all() {
    let room = Room::new();
    let all = r#"{"@desk":[],"t1":["https://reeds.example"],"t2":[]}"#;
    let says = |text: &str| {
        room.put("s/outside.json", text);
        let outside = Outside::new(Arc::new(AiFiles::new(room.root.clone())));
        ["t1", "t2", "root"].map(|task| outside.of("s", task))
    };
    assert_eq!(says(all), [vec!["https://reeds.example".to_string()], Vec::new(), Vec::new()], "as it is written");
    let unknown = vec![taint::UNREADABLE.to_string()];
    let tainted = |text: &str| {
        assert!(says(text).iter().all(|read| *read == unknown), "{text}: {:?}", says(text));
    };
    for end in 1..all.len() {
        tainted(&all[..end]);
    }
    for part in ["{1 2}", "[1 2]", "[1,,]", "{}", "null", "\"https://reeds.example\"", "[null]", "[[]]", "[{1 2}]"] {
        tainted(&format!(r#"{{"@desk":[],"t1":{part},"t2":[]}}"#));
        tainted(&format!(r#"{{"@desk":[],"t1":["https://reeds.example"],"t9":{part}}}"#));
    }
    for text in ["[]", "null", "7", "{} {}", r#"{t1:[]}"#, r#"{"t1":[] "t2":[]}"#] {
        tainted(text);
    }
}
