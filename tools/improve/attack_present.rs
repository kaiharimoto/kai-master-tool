// Put this at the end of rust/crates/neue-pages/tests/present_tools.rs. It prints: the person's words stand when creator is 'The person'
// and chosen is true, both times. At f69e89f6c each is lost once.

/// Critic: what the person does to the open talk while a profile is being made is not taken back by the batch.
#[test]
fn critic_an_edit_of_the_persons_while_a_profile_is_made_stands() {
    for fails in [true, false] {
        let mut w = window();
        w.keep("deck-a", "A deck", &[0, 0, 0], None);
        let chapters = if fails { r#","guide_chapters":["none-such"]"# } else { "" };
        let ops = format!(r#"{{"ops":[{{"action":"set_props","name":"Ai's"}},{{"action":"create","guide_profile":true,"deck_id":"deck-a"{chapters}}}]}}"#);
        let calls = w.hands.app.with(|host: &mut Host, _| host.calls());
        let call = ToolUse { id: "call".into(), name: "present_edit".into(), input: input(&ops), extra: None, extra_from: String::new() };
        let waiting = calls.ask(call, Caller::default);
        let mut done = false;
        let mut result = None;
        for _ in 0..5_000 {
            w.settled();
            if let Some(r) = waiting.now() { result = Some(r); break; }
            let named = w.hands.app.with(|p: &mut Presentations, _| p.open().map(|o| (o.id.clone(), o.name.clone())));
            if !done && named == Some(("talk-a".into(), "Ai's".into())) {
                done = true;
                w.hands.app.with(|p: &mut Presentations, _| p.edit("Mine", None, |o, _| Presentation { creator: "The person".into(), ..o }));
                w.hands.app.update_settings(|s| s.present.theme_chosen = !s.present.theme_chosen);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let chosen = w.hands.app.settings().present.theme_chosen;
        let kept = w.hands.app.with(|p: &mut Presentations, _| p.library.iter().find(|p| p.id == "talk-a").unwrap().creator.clone());
        println!("fails {fails} done {done} creator {kept:?} chosen {chosen} said {:?}", result.map(|r| r.content));
    }
}
