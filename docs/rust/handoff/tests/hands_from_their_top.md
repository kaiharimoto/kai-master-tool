For the end of rust/crates/neue-pages/tests/shootout.rs (B1194, over r72a 97262465c). It passes there, and fails where the hands keep one
scroll for every hand (`HANDS_UP` without the count of hands judged).

/// Their side starts from its top with each new hand, however far the one before was drawn up (B1194).
#[test]
fn the_hands_of_a_phone_lying_down_start_from_their_top_with_each_new_hand() {
    let mut window = Window::over(Form::Phone { tall: false }, (640, 360), 1.0, PageId::Builder);
    window.hands.app.font_scale = 2.0;
    let mut window = on(window, Some(1));
    run(&mut window, DeskAction::ShootoutStart);
    wait(&mut window);
    let drawn = |window: &Window| window.hands.app.scrolls.iter().filter(|(name, by)| name.contains("shootout:hands") && **by > 0.0).count();
    let top = |window: &Window| {
        let cards = window.hands.page.presses().into_iter().filter(|(press, _)| press.name.starts_with("shootout:card:"));
        cards.filter_map(|(press, _)| window.hands.page.whole(&press.name)).map(|all| all[1]).fold(f32::MAX, f32::min)
    };
    let stood = top(&window);
    let at = (128.0, 250.0);
    window.hands.finger(0, FingerPhase::Down, at);
    for step in 1..=6 {
        window.hands.clock += 16;
        window.hands.finger(0, FingerPhase::Moved, (at.0, at.1 - 15.0 * step as f32));
    }
    window.hands.clock += 200;
    window.hands.finger(0, FingerPhase::Up, (at.0, at.1 - 90.0));
    window.settled();
    assert!(top(&window) < stood && drawn(&window) == 1, "it is drawn up");
    let was = log(&window).trials.len();
    run(&mut window, DeskAction::ShootoutAnswer1);
    wait(&mut window);
    assert_eq!(log(&window).trials.len(), was + 1);
    if s(&window).asking.is_some() {
        window.key("escape");
        wait(&mut window);
    }
    assert!(s(&window).asking.is_none());
    let now = top(&window);
    assert!((now - stood).abs() < 1.0, "{now}, and the first stood at {stood}");
}
