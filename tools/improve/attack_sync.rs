// Put these at the end of rust/crates/neue-pages/tests/sync.rs. The first fails at ee34efb95: a sign-in puts back what was set meanwhile.

// ---- critic A's ------------------------------------------------------------------------------------------------------

fn browser_out(desk: &mut Device) {
    sync::sign_in(desk.app());
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        sync::follow(desk.app());
        let asked = std::mem::take(&mut desk.app().asked);
        if asked.iter().any(|ask| matches!(ask, Ask::Browse(_))) {
            return;
        }
        assert!(Instant::now() < until, "no page");
    }
}

fn comes_back(desk: &mut Device) {
    *desk.back.lock().expect("its answer") = Some(format!("state={}&code=c", "r".repeat(24)));
    desk.rest();
}

#[test]
fn attack_what_is_set_while_the_browser_is_out_stays_set() {
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    desk.reached(true);
    browser_out(&mut desk);
    desk.app().update_settings(|s| (s.sync.device_name, s.sync.auto) = ("Upstairs".into(), false));
    comes_back(&mut desk);
    let p = desk.app().settings().sync.clone();
    assert_eq!((&*p.service, &*p.device_name, p.auto), ("gdrive", "Upstairs", false));
}

#[test]
fn attack_a_sign_out_while_another_sign_in_waits() {
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    desk.reached(true);
    browser_out(&mut desk);
    let folder = tempfile::tempdir().expect("a folder");
    sync::folder_chosen(desk.app(), folder.path().to_str().expect("its name"));
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until && sync::running(desk.app()) {
        sync::follow(desk.app());
    }
    comes_back(&mut desk);
    println!("after a folder was chosen meanwhile: {:?}", desk.app().settings().sync);
}

#[test]
fn attack_signed_out_as_the_sync_writes() {
    // Signed out with the sync still sending: nothing is put back, the settings stay off.
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    desk.reached(true);
    desk.window.keep("d1", "Lantern Parade", &[0], None);
    browser_out(&mut desk);
    *desk.back.lock().expect("its answer") = Some(format!("state={}&code=c", "r".repeat(24)));
    let until = Instant::now() + Duration::from_secs(20);
    while !sync::running(desk.app()) {
        sync::follow(desk.app());
        assert!(Instant::now() < until);
    }
    sync::sign_out(desk.app());
    desk.rest();
    later(400_000);
    sync::follow(desk.app());
    desk.rest();
    let secrets = Secrets::new(desk.app().folder.clone().expect("a folder"), None);
    assert_eq!(secrets.get("sync:gdrive"), None);
    assert_eq!(desk.status(), "Off.");
}
