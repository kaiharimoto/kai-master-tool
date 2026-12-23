
// ---- The critic's. ----

/// Keeps `siding` with the deck, as if it had been written before.
fn hold(window: &mut Window, deck: &str, siding: &DeckSiding) {
    window.hands.app.with(|webs: &mut Webs, app| webs.save_siding(app, deck, siding)).expect("kept");
    window.settled();
}

#[test]
fn critic_joining_a_name_the_field_has_with_a_plan_of_its_own() {
    for river_last in [false, true] {
        let mut window = field();
        let (first, web) = (window.ids()[0].clone(), window.web().id);
        let there = window.hands.app.with(|webs: &mut Webs, app| webs.expect(app, &web, "River Clock")).expect("a deck");
        window.settled();
        let mut siding = plans(&window, &first);
        let river = river(&window);
        let other = Matchup { id: "m-field".into(), name: "River Clock".into(), deck_id: Some(there.clone()), first: river.second.clone(), second: river.first.clone(), covers: Vec::new(), ..river.clone() };
        siding.matchups.push(other);
        if river_last { siding.matchups.reverse(); }
        hold(&mut window, &first, &siding);
        let before = plans(&window, &first).against(Some(&there), Some("River Clock")).map(|m| m.id.clone());
        window.click("siding:to:m:m-river");
        let (had, has) = (window.ids().len(), window.has("siding:join"));
        window.click("siding:join");
        window.settled();
        let after = plans(&window, &first);
        let same: Vec<_> = after.matchups.iter().filter(|m| m.deck_id.as_deref() == Some(&there)).map(|m| m.id.clone()).collect();
        println!("SAME NAME river_last={river_last}: join offered {has}; plan before {before:?}, after {:?}; against that deck {same:?}; decks {had}->{}; still loose river {} field {}",
            after.against(Some(&there), None).map(|m| m.id.clone()), window.ids().len(), window.has("siding:to:m:m-river"), window.has("siding:to:m:m-field"));
    }
}

#[test]
fn critic_a_mirror() {
    let mut window = field();
    let (first, mine) = (window.ids()[0].clone(), window.names()[0].clone());
    let mut siding = plans(&window, &first);
    for m in siding.matchups.iter_mut().filter(|m| m.id == "m-river") { m.name.clone_from(&mine); }
    hold(&mut window, &first, &siding);
    window.click("siding:to:m:m-river");
    window.click("siding:join");
    window.settled();
    println!("MIRROR join: against my own deck {}; decks {}; still loose {}; says it is in: {}", river(&window).deck_id.as_deref() == Some(&first), window.ids().len(), window.has("siding:to:m:m-river"), window.mentions(&format!("\u{201c}{mine}\u{201d} is in")));
    let count = window.ids().len();
    add(&mut window, &mine);
    println!("MIRROR new: decks {count}->{}; says vs mine {}; note {:?}", window.ids().len(), window.mentions(&format!("vs {mine}")), window.said().iter().filter(|s| s.contains("not added") || s.contains("is in")).collect::<Vec<_>>());
}

#[test]
fn critic_joined_then_taken_out_in_format() {
    let mut window = field();
    let first = window.ids()[0].clone();
    window.click("siding:to:m:m-river");
    let was = river(&window);
    window.click("siding:join");
    window.settled();
    let (joined, web) = (window.ids().last().cloned().expect("a deck"), window.web().id);
    window.hands.app.with(|webs: &mut Webs, app| webs.remove(app, &web, &joined)).expect("out");
    window.settled();
    side(&mut window, &first);
    let now = river(&window);
    println!("TAKEN OUT: listed {}; plans kept {}; cards kept {}", window.has("siding:to:m:m-river"), (&now.first, &now.second) == (&was.first, &was.second), now.covers == was.covers);
}

#[test]
fn critic_two_of_the_persons_decks_and_a_past_event() {
    let mut window = Window::desk(PageId::Format);
    window.keep("one", "One of mine", &[0, 0, 1], None);
    window.keep("old", "An old deck", &[2, 2, 3], None);
    let web = window.web().id;
    let event = format!(r#"{{"id":"e","name":"Winter Regional","date":"2020-01-04","deckId":"one","webId":"{web}"}}"#);
    window.prepare(neue_core::kotlinx::constant(&format!(r#"{{"events":[{event}],"active":"e"}}"#)));
    side(&mut window, "old");
    let had = window.ids().len();
    add(&mut window, "Made-up Lantern");
    println!("PAST EVENT: field shown {}; new opponent of another deck joined it {}", window.mentions("The field of Winter Regional"), window.ids().len() == had + 1);
}
