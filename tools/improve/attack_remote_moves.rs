fn zz_attack_the_feed_moves_under_the_press() {
    let (mut w, line, _) = desk();
    let other = made_up("desk", |feed| {
        let mut q = feed["questions"][0].clone();
        q["id"] = json!("q-9");
        q["title"] = json!("May it delete the deck?");
        feed["questions"].as_array_mut().unwrap().insert(0, q);
    });
    w.hands.app.with(|remote: &mut Remote, _| remote.feed = Some(other));
    w.click("ai:remote:no:0");
    let (RemoteMessage::Answer(said), _) = line.one() else { panic!("an answer") };
    assert_eq!(said.question, "q-1", "what was on screen");
}
