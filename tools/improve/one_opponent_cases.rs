
// ---- The critic's, round 2, for the end of one_opponent.rs on a4daa99a; round 1's are tests there now. ----

#[test]
fn critic_rename_writes() {
    for (what, typed) in [("cards only", ""), ("a new name", " 2")] {
        let mut window = Window::desk(PageId::Format);
        window.keep("one", "One of mine", &[0, 0, 1], None);
        window.keep("two", "Another of mine", &[2, 2, 3], None);
        let web = window.web().id;
        event(&mut window, "", Some(&web));
        let id = window.hands.app.with(|webs: &mut Webs, app| webs.expect(app, &web, "Kettles", None)).expect("a deck");
        window.settled();
        let siding = DeckSiding { matchups: vec![Matchup { note: "kept".into(), ..named("Kettles") }], ..DeckSiding::default() };
        for d in ["one", "two"] { hold(&mut window, d, &siding); }
        side(&mut window, "one");
        let order = |w: &Window| w.hands.app.held::<Webs>().map(|x| x.saved().iter().map(|d| (d.entry.id.clone(), d.entry.updated_at)).collect::<Vec<_>>()).unwrap();
        let before = order(&window);
        std::thread::sleep(std::time::Duration::from_millis(1100));
        window.click(&format!("siding:to:{id}"));
        window.click("siding:edit");
        window.click("opponent:name");
        if !typed.is_empty() { window.typed(typed); }
        window.click("opponent:done");
        window.settled();
        let after = order(&window);
        let moved: Vec<_> = after.iter().filter(|a| !before.contains(a)).map(|(d, _)| if *d == id { "the opponent".into() } else { d.clone() }).collect();
        let linked: Vec<_> = ["one", "two"].iter().map(|d| plans(&window, d).matchups[0].deck_id.is_some()).collect();
        println!("RENAME {what}: files written {moved:?}; linked {linked:?}; newest {:?}", after.iter().max_by_key(|d| d.1).map(|d| &d.0));
    }
}

#[test]
fn critic_two_made_by_the_same_name() {
    let mut window = field();
    let first = window.ids()[0].clone();
    let mut siding = plans(&window, &first);
    let r = river(&window);
    siding.matchups.insert(0, Matchup { id: "m-twin".into(), note: "the twin".into(), ..r });
    hold(&mut window, &first, &siding);
    window.click("siding:to:m:m-river");
    let decks = window.ids().len();
    window.click("siding:join");
    window.settled();
    let of = |id: &str| plans(&window, &first).by_id(Some(id)).and_then(|m| m.deck_id.clone()).is_some();
    println!("TWINS: decks {decks}->{}; pressed one linked {}; other linked {}; refused {}", window.ids().len(), of("m-river"), of("m-twin"), window.mentions("Remove one of the two first"));
}
