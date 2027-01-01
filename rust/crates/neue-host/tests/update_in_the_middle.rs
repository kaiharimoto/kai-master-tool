//! An update on a phone in the middle of things: Android's own installer stands over the app, and its yes ends the process with no word.
//! Here a process of its own does a moment's work of every kind that needs no network, hands over to the installer, goes on for a little as the
//! prompt stands, and ends as Android ends it. What is there when the newer version opens is asked of the folder it left.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use neue_core::duel::log::DuelHeader;
use neue_core::model::card::CardId;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::ai::{face::hold_still, hands};
use neue_pages::backups;
use neue_pages::pages::duel::Duels;
use neue_pages::prep::Prep;
use neue_profile::DataRoot;
use neue_store::decks;

/// The folder the child works in, and how many milliseconds the prompt stands.
const FOLDER: &str = "NEUE_UPDATE_FOLDER";
const STANDS: &str = "NEUE_UPDATE_STANDS";

fn open(root: &DataRoot) -> Host {
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, Box::new(|_| {}));
    hold_still(&mut host.app, true);
    host.app.android = true;
    host.set_window(1080, 2400, 2.625);
    host
}

/// What the person was in the middle of, until Android ends it.
#[test]
#[ignore = "begun by the test below, in a process that is ended"]
fn in_the_middle_of_things() {
    let (Ok(folder), Ok(stands)) = (std::env::var(FOLDER), std::env::var(STANDS)) else { return };
    let root = DataRoot::open_at(Path::new(&folder)).expect("its folder");
    let mut host = open(&root);
    let app = &mut host.app;
    app.update_settings(|s| {
        s.auto_save_on = false;
        s.ai.connections = vec![neue_core::kotlinx::constant(
            r#"{"id":"one","provider":"compatible","label":"Paper Lamp","model":"lamp"}"#,
        )];
        s.ai.active = Some("one".into());
    });
    app.builder.deck.main.push(CardId(900_000_001));
    app.builder.dirty = true;
    app.with(|duels: &mut Duels, app| {
        duels.start(app, &DuelHeader::default());
        duels.say(app, "Good luck");
    });
    app.with(|prep: &mut Prep, app| {
        prep.new_event(app);
        prep.set_against("Glass Heron");
    });
    hands::set_open(app, true);
    hands::drafts(app, "Half a question");
    backups::back_up(app);
    host.before_the_installer();
    let until = std::time::Instant::now() + Duration::from_millis(stands.parse().expect("a number"));
    while std::time::Instant::now() < until {
        host.tick();
        std::thread::sleep(Duration::from_millis(1));
    }
    std::process::abort();
}

/// The backups that stand under their own names, and what is left half written beside them.
fn in_backups(root: &DataRoot) -> (Vec<String>, Vec<String>) {
    let all = root.files("backups").unwrap_or_default();
    all.into_iter().partition(|name| name.ends_with(".nmtbackup"))
}

#[test]
fn everything_is_there_when_the_newer_version_opens() {
    let mut cut_short = 0;
    for stands in [0, 1, 3, 6, 10, 20, 40, 80, 160, 2_000] {
        let dir = tempfile::tempdir().expect("a folder");
        let data = dir.path().join("data");
        let root = DataRoot::open_at(&data).expect("a data folder");
        let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
        seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
        // Enough of the person's own that a backup takes a while.
        for n in 0..60_u32 {
            let folder = format!("custom-art/{}", 900_000_001 + n);
            root.create_dir(&folder).expect("made");
            let noise: Vec<u8> =
                (0..200_000_u32).map(|i| (i.wrapping_mul(2_654_435_761) >> (n % 24)).to_le_bytes()[1]).collect();
            root.write(&format!("{folder}/own.png"), &noise).expect("written");
        }
        let before = open(&root);
        let (deck, id) = (before.app.builder.deck.clone(), before.app.builder.deck_id.clone().expect("a deck"));
        drop(before);
        let ended = Command::new(std::env::current_exe().expect("this program"))
            .args(["--ignored", "--exact", "in_the_middle_of_things"])
            .envs([(FOLDER, data.as_os_str()), (STANDS, stands.to_string().as_ref())])
            .output()
            .expect("it ran");
        assert!(!ended.status.success(), "{stands}: it was ended: {}", String::from_utf8_lossy(&ended.stdout));

        // Whatever was cut off, no half of a backup stands under a backup's name.
        let (whole, _) = in_backups(&root);
        cut_short += usize::from(whole.is_empty());
        let mut host = open(&root);
        let app = &mut host.app;
        let mut want = deck;
        want.main.push(CardId(900_000_001));
        assert_eq!(app.builder.deck, want, "{stands}: the deck, which nobody had saved");
        let kept = decks::by_id(app.library.as_deref().expect("a library"), &id).expect("read").expect("the deck");
        assert_eq!(kept.entry.deck, want, "{stands}: and in the library");
        app.with(|duels: &mut Duels, app| {
            duels.reload(app);
            let shown = duels.shown().expect("the duel");
            assert!(
                shown.played().iter().any(|e| format!("{:?}", e.action).contains("Good luck")),
                "{stands}: the duel"
            );
        });
        app.with(|prep: &mut Prep, _| {
            assert!(prep.active().is_some(), "{stands}: the event");
            assert_eq!(prep.against(), "Glass Heron", "{stands}: who is next");
        });
        let unsent = root.read("ai/run/unsent.json").expect("what was half written to Ai");
        assert!(String::from_utf8_lossy(&unsent).contains("Half a question"), "{stands}");
        // The backup is made by the newer version, where the older one's was cut short, and leaves nothing behind.
        backups::back_up(app);
        let until = std::time::Instant::now() + Duration::from_mins(1);
        while backups::working(&host.app).is_some() {
            assert!(std::time::Instant::now() < until, "{stands}: it is never done");
            host.tick();
            std::thread::sleep(Duration::from_millis(2));
        }
        let (now, beside) = in_backups(&root);
        assert_eq!(now.len(), whole.len() + 1, "{stands}: one more: {whole:?}, {now:?}");
        assert!(beside.is_empty(), "{stands}: nothing half written is left: {beside:?}");
        for name in &now {
            let bytes = root.read(name).expect("read");
            assert!(bytes.starts_with(b"PK") && bytes.len() > 100, "{stands}: {name}");
        }
    }
    assert!(cut_short > 0, "no backup was cut short, so nothing was asked of one");
}

/// Android's installer ends the app with no word, so what that would cut short is told before it opens, as on a desk, and waits for another
/// press. Changes to the deck are no such thing: they are saved first.
#[test]
fn what_an_update_would_cut_short_is_told_before_androids_installer_opens() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let mut host = open(&root);
    host.app.builder.prefs.auto_save = false;
    host.app.builder.deck.main.push(CardId(900_000_001));
    host.app.builder.dirty = true;
    assert!(!host.installer_waits(), "the deck is saved on the way");
    let note = |host: &Host| host.app.notes.said().map(|n| n.words().to_string()).unwrap_or_default();
    backups::back_up(&mut host.app);
    assert!(host.installer_waits() && note(&host).contains("waits, since it closes Neue"), "{}", note(&host));
    // Told in its own window where that is open, with what goes on and the word that is pressed there.
    let release = neue_core::update::release_track::Release { notes: "More lanterns.".into(), ..Default::default() };
    let update = neue_core::update::release_track::Update { version_name: "99.0.0".into(), release, installer: None };
    neue_pages::updates::offer(&mut host.app, update);
    neue_pages::updates::ask(&mut host.app);
    assert!(host.installer_waits());
    let said = host.lay_out().expect("a page").placed.readings();
    let told =
        said.iter().map(|r| r.value.clone()).find(|words| words.contains("ends what goes on")).expect("it is told");
    assert!(told.contains("a backup") && told.contains("Press Install to go on"), "{told}");
    assert!(!host.installer_waits(), "pressed again, it goes on");
}
