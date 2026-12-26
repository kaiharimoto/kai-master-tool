//! The Effects app over the studio's own three scripts (`EffectsStudio.kt`): one that stands, one with a warning, one broken.

use std::sync::OnceLock;
use std::time::Duration;

use neue_core::duel::effects::goldfish::end_board::EndBoard;
use neue_core::duel::effects::goldfish::goldfish::{self, GoldfishSetup, Pool};
use neue_core::duel::effects::goldfish::goldfish_browse::HandPick;
use neue_core::duel::effects::goldfish::goldfish_result::{self, GoldfishDoc, GoldfishResult, HandEnd};
use neue_core::duel::effects::goldfish::target_draft::{BoardPlace, NeedKind, Needed, TargetDraft};
use neue_core::stored::generated::AiConnection;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::desk_model::DeskOp;
use neue_pages::effects::goldfish::{Editing, GoldfishRuns, Shown};
use neue_pages::effects::{Effects, Shelf, Tab, goldfish_deck};
use neue_pages::shell::{App, PageId};
use neue_pages::world::Worlds;

use super::decks::{DAY, Shot, folder_of, settle};
use super::frame::Framed;
use super::window::Window;

/// The card the studio's end boards want on the field.
const LANTERN: i32 = 900_000_001;

/// Every file of `folder` under the page's fixtures put in the library of effects.
pub fn stock(app: &mut App, folder: &str) {
    let root = app.folder.clone().expect("a folder");
    root.create_dir("effects").expect("a folder");
    for file in std::fs::read_dir(folder_of("effects").join(folder)).expect("the scripts").flatten() {
        let name = file.file_name().into_string().expect("a name");
        root.write(&format!("effects/{name}"), &std::fs::read(file.path()).expect("a script")).expect("written");
    }
}

/// World turned to, and the app's window open on its desktop, as large as that is.
pub fn open(w: &mut Window) {
    w.go(PageId::World);
    on_the_desk(&mut w.hands.app);
    w.settled();
}

/// Its window over World's desktop, as large as that is where there is more than one.
fn on_the_desk(app: &mut App) {
    let key = BuiltInApp::Effects.id().to_string();
    let phone = app.builder.form.phone();
    app.with(|worlds: &mut Worlds, _| {
        worlds.desk.open(&BuiltInApp::Effects.app());
        if !phone {
            worlds.desk.apply(&DeskOp::ToggleMaximise { app: key, at: 0 });
        }
    });
}

/// The library read here and now.
pub fn read(app: &mut App) {
    let shelf = Shelf::read(app.folder.as_ref(), &app.builder.cards);
    app.with(|e: &mut Effects, _| e.give(shelf));
}

/// The connection the studio offers to write with.
pub fn connection() -> AiConnection {
    AiConnection {
        id: "demo".into(),
        provider: "anthropic".into(),
        model: "claude-sonnet-5-5".into(),
        ..neue_core::kotlinx::constant(r#"{"id":"","provider":""}"#)
    }
}

/// `studioEffects`.
pub fn demo(app: &mut App, shot: &Shot) {
    let Some(how) = shot.arg("effects") else { return };
    app.update_settings(|s| (s.ai.enabled, s.ai.connections) = (true, vec![connection()]));
    // The note that the deck was saved has gone by the time the studio's picture is made.
    app.builder.toast = None;
    stock(app, "library");
    if how.starts_with("goldfish") {
        stock(app, "scripts");
        read(app);
        fish(app, how);
    } else {
        read(app);
    }
}

/// The card the studio's end boards want on the field, with something else.
fn boards(deck: &str) -> [EndBoard; 3] {
    let name = |c: i32| if c == LANTERN { "Made-up Lantern".to_string() } else { format!("#{c}") };
    let two = Needed::Kind(NeedKind::Monster);
    let two = TargetDraft { name: "Two monsters on the field".into(), ..TargetDraft::default() }
        .add(BoardPlace::Field, &two)
        .count(BoardPlace::Field, &two, 2);
    let on = |rest: &str| {
        let draft = TargetDraft { name: format!("Made-up Lantern + {rest}"), ..TargetDraft::default() };
        draft.add(BoardPlace::Field, &Needed::Card(LANTERN))
    };
    let ai = TargetDraft { interruptions: 1, ..on("an interruption") };
    let set = TargetDraft { set: 1, ..on("a set card") };
    [
        two.board("t-two", deck, "person", DAY, &name),
        ai.board("t-ai", deck, "ai", DAY - 60_000, &name),
        set.board("t-set", deck, "person", DAY + 1, &name),
    ]
}

/// The studio's run of its last board, going first or second, dealt once for every shot of it: an unoptimised engine takes its
/// time over it.
fn run(app: &App, first: bool) -> Shown {
    static RAN: [OnceLock<GoldfishResult>; 2] = [const { OnceLock::new() }; 2];
    let deck = app.builder.deck_id.clone().expect("a deck of the library's");
    let [_, _, target] = boards(&deck);
    let (hands, seed) = if first { (500, 7) } else { (200, 3) };
    let setup = GoldfishSetup { first, hands, seed, ..GoldfishSetup::new(goldfish_deck(app), target.clone()) };
    let ran = RAN[usize::from(first)].get_or_init(|| {
        let recipe = app.held::<Effects>().expect("read").recipe(app);
        let make = || recipe.kit();
        let workers = std::thread::available_parallelism().map_or(1, usize::from);
        let pool = Pool { workers, kit: &make, stop: &|| false };
        goldfish::run(&setup, &recipe.kit(), &pool, &mut |_| (), DAY).expect("runs").expect("to its end")
    });
    let result = GoldfishResult { deck_id: Some(deck.clone()), target, ..ran.clone() };
    Shown { result, setup: Ok(setup), kept: false, deck_id: Some(deck) }
}

/// `studioGoldfish`: three end boards kept, and a run of the last of them when the shot shows one.
fn fish(app: &mut App, how: &str) {
    let deck = app.builder.deck_id.clone().expect("a deck of the library's");
    let doc = GoldfishDoc { deck: deck.clone(), ..GoldfishDoc::default() };
    let doc = boards(&deck).iter().fold(doc, |doc, board| doc.put_target(board));
    let doc = if how == "goldfish-result" { doc.keep(&run(app, false).result) } else { doc };
    let root = app.folder.clone().expect("a folder");
    root.create_dir("effects/goldfish").expect("a folder");
    root.write(&format!("effects/{}", goldfish_result::path(&deck)), doc.encode().expect("written").as_bytes())
        .expect("written");
    app.with(|e: &mut Effects, _| e.pane.tab = Tab::Goldfish);
}

/// What the studio does once World's page is on show: the app's window opened, and with the goldfish a board opened, or a run seen through and its hands listed.
pub fn over_page(framed: &mut Framed, shot: &Shot) {
    let Some(how) = shot.arg("effects") else { return };
    settle(framed);
    on_the_desk(&mut framed.app);
    settle(framed);
    if !how.starts_with("goldfish") {
        return;
    }
    while !framed.app.held::<GoldfishRuns>().is_some_and(GoldfishRuns::read) {
        std::thread::sleep(Duration::from_millis(2));
        settle(framed);
        framed.app.follow_rules();
    }
    let [_, _, set] = boards(&framed.app.builder.deck_id.clone().expect("a deck of the library's"));
    let shown = (how == "goldfish-result").then(|| run(&framed.app, true));
    let listed = shown.is_some();
    framed.app.with(|g: &mut GoldfishRuns, _| {
        g.target_id = Some(set.id.clone());
        g.seed_text = "7".into();
        if how == "goldfish-target" {
            let picking = Some(BoardPlace::Field);
            g.editing =
                Some(Editing { id: Some(set.id.clone()), draft: TargetDraft::of(&set), by: "person".into(), picking });
        }
        if let Some(shown) = shown {
            g.put(shown);
        }
    });
    settle(framed);
    let pick = match shot.arg("goldfish-pick") {
        Some("line") => HandPick::Line(0),
        Some("reached") => HandPick::End(HandEnd::Reached),
        Some("inert") => HandPick::HeldUnknown,
        _ => return,
    };
    assert!(listed, "hands of a run");
    framed.app.with(|g: &mut GoldfishRuns, _| g.pick(Some(pick)));
    settle(framed);
}
