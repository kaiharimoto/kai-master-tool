A test that fails at hunt/pages 43a0a6a04 (B1112 with B1111): on a tablet 600 dp wide Ai's panel has the whole page, and two fingers
tapped on it take back the duel's last move, out of sight. It goes at the end of rust/crates/neue-pages/tests/duel_corners.rs.

#[test]
fn two_fingers_on_ai_s_panel_take_back_nothing_of_the_duel_it_covers() {
    let mut t = Table::new(Form::Tablet, (600, 960), 1.0);
    let connection = r#"{"id":"one","provider":"anthropic","model":"made-up"}"#;
    t.window.hands.app.update_settings(|s| {
        (s.ai.enabled, s.ai.panel_open, s.ai.active) = (true, true, Some("one".into()));
        s.ai.connections = vec![neue_core::kotlinx::constant(connection)];
    });
    let uid = t.hand(0)[0];
    t.put(uid, common::table::onto(0, PileKind::Gy));
    t.still();
    let clock = t.window.hands.clock;
    for (phase, at) in [(FingerPhase::Down, 0), (FingerPhase::Up, 60)] {
        t.window.hands.clock = clock + at;
        for id in 0..2 {
            t.window.hands.finger(id, phase, (300.0 + 80.0 * id as f32, 500.0));
        }
    }
    t.still();
    assert_eq!(t.pile(0, PileKind::Gy), [uid]);
}
