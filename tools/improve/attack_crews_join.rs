// Put these at the end of rust/crates/neue-app/src/crews_tests.rs. Both pass at 464129888; four planted mistakes that its own tests let through fail them.

// ---- critic A's ------------------------------------------------------------------------------------------------------

/// A root that may only look, and only inside the app: it is offered nothing of the web, and what it calls all the same does
/// nothing.
#[test]
fn attack_a_look_only_root_reaches_nothing_else() {
    let (mut room, asked) = Room::new(|body| match body.matches("\"role\":\"tool\"").count() {
        0 => Says::Calls("memory", r#"{"action":"add","scope":"agent","text":"Lanterns hang in threes."}"#),
        1 => Says::Calls("web_fetch", r#"{"url":"https://lantern.example/"}"#),
        2 => Says::Calls("web_search", r#"{"query":"lanterns"}"#),
        3 => Says::Calls("set_setting", r#"{"key":"name","value":"Lamp"}"#),
        4 => Says::Calls("rulings", r#"{"card":"A Made-up Lantern"}"#),
        _ => Says::Words("Looked."),
    });
    let runs = room.runs.clone();
    let mut look = form("Look at the lanterns");
    look.preset = "look-only".into();
    look.inside_only = true;
    let start = thread::spawn(move || runs.start(&look));
    let talk = room.answered();
    start.join().expect("ended").expect("begun");
    let bodies = asked.lock().expect("held").clone();
    let offered = |name: &str| bodies.iter().any(|b| b.contains(&format!("\"name\":\"{name}\",\"description\"")));
    for tool in ["web_fetch", "web_search", "rulings"] {
        assert!(!offered(tool), "{tool} is offered");
    }
    assert!(offered("get_deck"));
    assert!(room.root.read("ai/MEMORY.md").is_err());
    assert!(room.runs.writes(&talk.id).is_empty());
    let results: Vec<_> = talk.turns.iter().flat_map(neue_core::ai::chat::ChatTurn::tool_results).collect();
    assert_eq!(results.len(), 5);
    assert!(results.iter().all(|r| r.is_error), "{results:#?}");
}

/// What a root read from outside stays with it, goes with its summary, and is on what it writes after.
#[test]
fn attack_what_was_read_outside_follows_the_root() {
    use neue_pages::tools::crews::{Crews as _, Read};
    let (mut room, _) = Room::new(|body| match body.matches("\"role\":\"tool\"").count() {
        0 => Says::Calls("memory", r#"{"action":"add","scope":"agent","text":"Lanterns hang in threes."}"#),
        _ => Says::Words("Written."),
    });
    let mut policy = crate::crew_tools::Policy::new(room.runs.clone());
    policy.read("before", "root", &Read::Outside("web_fetch lantern.example".into())).expect("kept");
    assert_eq!(policy.outside_of(&room.host.app, "before", "root").len(), 1);
    room.runs.carries("before", "after");
    assert_eq!(policy.outside_of(&room.host.app, "after", "root").len(), 1, "a fresh start carries it");
    let runs = room.runs.clone();
    let start = thread::spawn(move || runs.start(&form("Learn the lanterns")));
    let talk = room.answered();
    start.join().expect("ended").expect("begun");
    assert!(policy.outside_of(&room.host.app, &talk.id, "root").is_empty(), "nothing of another's is on it");
}
