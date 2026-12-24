// Put this at the end of rust/crates/neue-host/tests/drive.rs. It fails at 4c1c92ede.
/// The drive was used on another computer while it was away: what was made there is newer than what this app still holds.
#[test]
fn attack_what_was_made_elsewhere_meanwhile_is_not_written_over() {
    for kind in ["deck", "settings"] {
        let mut desk = Desk::new();
        let main = desk.host.app.builder.deck.main.len();
        desk.goes();
        if kind == "deck" { desk.changes(); }
        desk.host.app.update_settings(|s| s.scale = 1.25);
        desk.host.dispatch(Input::Tick);
        desk.host.keep_settings();
        desk.comes_back();
        // Elsewhere: thirty cards more, and another look.
        let (mut other, _) = opened(&desk.at("drive/data"));
        for _ in 0..30 { other.app.builder.deck.main.push(CardId(900_000_002)); }
        other.app.builder.dirty = true;
        other.save();
        other.app.update_settings(|s| s.theme = neue_core::stored::generated::NeueTheme::Ink);
        other.dispatch(Input::Tick);
        other.keep_settings();
        drop(other);
        desk.host.save();
        desk.host.keep_settings();
        let data = desk.at("drive/data");
        let words = desk.said.borrow().join("; ");
        drop(desk.host);
        let (host, _) = opened(&data);
        let root = DataRoot::open_at(&data).unwrap();
        let all = neue_store::decks::all(&neue_store::open(&root).unwrap()).unwrap();
        assert!(all.iter().any(|d| d.entry.deck.main.len() >= main + 30), "{kind}: what was made elsewhere is gone");
        assert_eq!(host.app.settings().theme, neue_core::stored::generated::NeueTheme::Ink, "{kind}: and its look");
        println!("{kind}: was {main}, now {} cards, scale {}, theme {:?}, decks {:?}; {words}", host.app.builder.deck.main.len(), host.app.settings().scale, host.app.settings().theme, all.iter().map(|d| (d.entry.name.clone(), d.entry.deck.main.len())).collect::<Vec<_>>());
    }
}
