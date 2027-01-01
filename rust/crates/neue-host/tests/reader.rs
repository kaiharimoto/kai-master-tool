//! The page as the system's own accessibility is handed it, and what a screen reader asks through it.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use accesskit::{Action, ActionData, ActionRequest, Live, Node, NodeId, Role, Toggled, TreeId, TreeUpdate};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_pages::desk::Input;

fn scene() -> Host {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let loaded =
        builder::load(&builder::Source::Scene(folder.display().to_string())).unwrap_or_else(|why| panic!("{why}"));
    let mut host = Host::new(Fonts::new().expect("the fonts"), loaded, None, Box::new(|_| {}));
    host.set_window(1600, 900, 1.0);
    host.set_focused(true);
    host.lay_out();
    host
}

/// What stands on the page with `role`, by the start of its name.
fn found(page: &TreeUpdate, role: Role, name: &str) -> (NodeId, Node) {
    let there = page.nodes.iter().find(|(_, node)| {
        node.role() == role && node.label().or(node.value()).is_some_and(|label| label.starts_with(name))
    });
    let names = || page.nodes.iter().map(|(_, node)| (node.role(), node.label().or(node.value()))).collect::<Vec<_>>();
    there.unwrap_or_else(|| panic!("no {role:?} called {name}: {:?}", names())).clone()
}

fn ask(host: &mut Host, target_node: NodeId, action: Action, data: Option<ActionData>) {
    host.asked_by_reader(&ActionRequest { action, target_tree: TreeId::ROOT, target_node, data });
    host.lay_out();
}

#[test]
fn a_page_is_told_when_it_changes_and_only_to_a_reader_that_listens() {
    let mut host = scene();
    assert!(host.telling().is_none(), "nobody listens");
    host.listens(true);
    let page = host.telling().expect("the page");
    assert!(host.telling().is_none(), "the same page twice");
    let root = page.tree.as_ref().expect("a tree").root;
    let window = &page.nodes.iter().find(|(id, _)| *id == root).expect("its root").1;
    assert_eq!((window.role(), window.label()), (Role::Window, Some("Builder")));
    assert_eq!(page.focus, root, "the keys are on nothing yet");
    // Every node is some other's child once, and every child is told.
    let mut children: Vec<NodeId> = page.nodes.iter().flat_map(|(_, node)| node.children().to_vec()).collect();
    let told = children.len();
    children.sort_by_key(|id| id.0);
    children.dedup();
    assert_eq!((told, children.len()), (page.nodes.len() - 1, page.nodes.len() - 1));
    assert!(children.iter().all(|id| page.nodes.iter().any(|(own, _)| own == id)));
    host.dispatch(Input::Key("tab", false, false, false));
    let after = host.telling().expect("the keys moved");
    assert_ne!(after.focus, root);
    assert!(after.nodes.iter().any(|(id, _)| *id == after.focus));
    host.listens(false);
    host.dispatch(Input::Key("tab", false, false, false));
    assert!(host.telling().is_none(), "the reader left");
}

/// A dialog that stands there as a reader begins has the keys once the reader has looked at the window, and no sooner (B1507); a key
/// that goes to something is told of at once. Where the page alone took longer to be made than the reader was to have, it is asked again
/// with more time.
#[test]
fn a_dialog_that_was_there_first_is_gone_to_once_the_reader_has_settled() {
    const TIMES: [u64; 4] = [300, 1_200, 5_000, 20_000];
    for time in TIMES {
        let mut host = scene();
        host.dispatch(Input::Key("f1", false, false, false));
        let settled = Instant::now() + Duration::from_millis(time);
        host.listens_from(true, settled);
        let page = host.telling().expect("the page");
        let again = host.telling();
        if Instant::now() >= settled && time != TIMES[3] {
            println!("the page took longer than {time} ms");
            continue;
        }
        let (dialog, _) = found(&page, Role::Dialog, "Keyboard and mouse");
        assert_eq!(page.focus, page.tree.as_ref().expect("a tree").root, "not gone to yet");
        assert!(again.is_none(), "told once");
        assert!(host.tick().is_some_and(|at| at <= settled), "the window wakes for it");
        std::thread::sleep(settled.saturating_duration_since(Instant::now()));
        assert_eq!(host.telling().expect("told again").focus, dialog);
        assert!(host.telling().is_none(), "and no more");
        host.listens_from(true, Instant::now() + Duration::from_mins(1));
        host.dispatch(Input::Key("escape", false, false, false));
        host.dispatch(Input::Key("tab", false, false, false));
        let after = host.telling().expect("the keys moved");
        assert_ne!(after.focus, after.tree.as_ref().expect("a tree").root);
        return;
    }
}

/// On Android a keeper of passwords asks for the page as a screen reader does: it is told, and whoever has one goes on by eye, with zen
/// coming by itself and a mouse's reach.
#[test]
fn a_page_is_told_to_what_reads_it_though_no_person_listens() {
    let mut host = scene();
    host.tells(true);
    assert!(host.telling().is_some() && !host.app.listened);
    host.tells(false);
    host.listens(true);
    assert!(host.telling().is_some() && host.app.listened);
}

#[test]
fn a_card_a_switch_a_field_and_a_list_are_said_and_answer() {
    let mut host = scene();
    host.listens(true);
    let page = host.telling().expect("the page");
    let (list, node) = page
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::ListBox && node.supports_action(Action::ScrollDown))
        .expect("a list there is more of")
        .clone();
    assert!(node.size_of_set().is_some_and(|of| of > node.children().len()), "it says how many there are of it all");
    assert_eq!((node.scroll_y(), node.supports_action(Action::ScrollUp)), (Some(0.0), false));
    let first = &page.nodes.iter().find(|(id, _)| *id == node.children()[0]).expect("its first").1;
    assert_eq!(
        (first.role(), first.position_in_set()),
        (Role::ListBoxOption, Some(0)),
        "counted from 0, as AccessKit counts"
    );
    // What a right-click does is an action of its own, by its name.
    assert!(first.supports_action(Action::CustomAction) && !first.custom_actions()[0].description.is_empty());
    let cards = |host: &Host| host.app.builder.deck.main.len() + host.app.builder.deck.extra.len();
    let had = cards(&host);
    // Looked at, a card is not picked out: only a press does that.
    assert!(!first.supports_action(Action::ScrollIntoView));
    ask(&mut host, node.children()[0], Action::Focus, None);
    assert!(host.app.builder.selection.is_none() && host.app.builder.inspected().is_none());
    ask(&mut host, node.children()[0], Action::CustomAction, Some(ActionData::CustomAction(9)));
    assert_eq!(cards(&host), had, "no such action");
    ask(&mut host, node.children()[0], Action::CustomAction, Some(ActionData::CustomAction(1)));
    assert_eq!(cards(&host), had + 1, "a right-click adds it");

    ask(&mut host, list, Action::ScrollDown, None);
    let moved = host.telling().expect("the list moved");
    let node = &moved.nodes.iter().find(|(id, _)| *id == list).expect("the list").1;
    assert!(node.scroll_y() > Some(0.0) && node.supports_action(Action::ScrollUp));
    ask(&mut host, list, Action::ScrollUp, None);
    let node = host.tell().nodes.into_iter().find(|(id, _)| *id == list).expect("the list").1;
    assert_eq!(node.scroll_y(), Some(0.0));

    let (field, node) = found(&moved, Role::TextInput, "Search");
    assert!(node.supports_action(Action::SetValue));
    ask(&mut host, field, Action::SetValue, Some(ActionData::Value("zzzz".into())));
    assert_eq!(host.app.builder.query, "zzzz");
    let page = host.tell();
    assert_eq!((page.focus, found(&page, Role::TextInput, "Search").1.value()), (field, Some("zzzz")));

    let (groups, node) = found(&page, Role::Switch, "Groups");
    assert_eq!(node.toggled(), Some(Toggled::False));
    ask(&mut host, groups, Action::Click, None);
    assert_eq!(found(&host.tell(), Role::Switch, "Groups").1.toggled(), Some(Toggled::True));
}

#[test]
fn a_menu_stands_alone_and_what_is_off_is_not_done() {
    let mut host = scene();
    host.listens(true);
    let (export, node) = found(&host.telling().expect("the page"), Role::Button, "Export");
    assert!(node.has_popup().is_some() && !node.is_disabled());
    assert!(node.supports_action(Action::ScrollIntoView) && !node.supports_action(Action::SetValue));
    ask(&mut host, export, Action::Click, None);
    let page = host.tell();
    let menu = page.nodes.iter().find(|(_, node)| node.role() == Role::Menu).expect("a menu");
    assert!(menu.1.is_modal());
    assert!(page.nodes.iter().all(|(id, _)| *id != export), "nothing under it is told");
    ask(&mut host, export, Action::Click, None);
    assert!(host.tell().nodes.iter().any(|(_, node)| node.role() == Role::Menu), "nor heard");
    host.dispatch(Input::Key("escape", false, false, false));
    host.lay_out();
    let page = host.tell();
    let (id, off) = found(&page, Role::Button, "Redo");
    assert!(off.is_disabled(), "nothing was undone yet");
    assert!(!off.supports_action(Action::Click), "{:?}", off.label());
    let was = host.app.builder.deck.clone();
    ask(&mut host, id, Action::Click, None);
    assert_eq!(host.app.builder.deck, was);
}

#[test]
fn the_companion_is_told_and_kept_by_a_reader_alone() {
    let mut host = scene();
    host.set_window(824, 1680, 2.0);
    host.app.builder.form = neue_pages::builder::Form::Phone { tall: true };
    host.listens(true);
    host.telling();
    host.open_companion();
    let page = host.telling().expect("the companion, once it covers the page");
    let window = page.nodes.iter().find(|(id, _)| Some(*id) == page.tree.as_ref().map(|tree| tree.root));
    assert_eq!(window.expect("its root").1.label(), Some("Duel Companion"));
    let names: Vec<_> =
        page.nodes.iter().filter(|(_, n)| n.supports_action(Action::Click)).map(|(_, n)| n.label()).collect();
    assert!(names.iter().all(|name| name.is_some_and(|name| !name.is_empty())), "{names:?}");
    // The clock's dialog, by its words.
    let (timer, _) = found(&page, Role::Button, "Time");
    ask(&mut host, timer, Action::Click, None);
    let page = host.telling().expect("a dialog");
    let dialog = page.nodes.iter().find(|(_, node)| node.role() == Role::Dialog).expect("a dialog");
    assert!(dialog.1.is_modal() && page.nodes.iter().all(|(id, _)| *id != timer), "it keeps the reader inside it");
    let (minutes, node) = found(&page, Role::TextInput, "");
    assert_eq!(node.value(), Some("50"));
    ask(&mut host, minutes, Action::SetValue, Some(ActionData::Value("40".into())));
    assert_eq!(host.companion.as_ref().map(|open| open.minutes.as_str()), Some("40"));
    let page = host.telling().expect("the field's words");
    assert_eq!((page.focus, found(&page, Role::TextInput, "").1.value()), (minutes, Some("40")));
}

/// What is written in a field is a line of letters under it with the caret in it, which Linux's readers have nothing else to read
/// it by, and every reader follows the typing by.
#[test]
fn a_field_s_words_are_read_letter_by_letter_and_the_caret_followed() {
    let mut host = scene();
    host.listens(true);
    let page = host.telling().expect("the page");
    let (name, field) = found(&page, Role::TextInput, "Deck name");
    let run = |page: &TreeUpdate, field: &Node| {
        let id = field.children()[0];
        (id, page.nodes.iter().find(|(own, _)| *own == id).expect("its line").1.clone())
    };
    let (_, line) = run(&page, &field);
    assert_eq!(
        (line.role(), line.value(), line.character_lengths()),
        (Role::TextRun, field.value(), &[1, 1, 1, 1][..])
    );
    assert!(field.text_selection().is_none(), "nobody writes in it");
    ask(&mut host, name, Action::Click, None);
    host.dispatch(Input::Key("end", false, false, false));
    host.dispatch(Input::Typed("s \u{e9}"));
    let page = host.telling().expect("written in");
    let (id, field) = found(&page, Role::TextInput, "Deck name");
    let (at, line) = run(&page, &field);
    assert_eq!(page.focus, id, "the keys are in it");
    assert_eq!((line.value(), line.character_lengths()), (Some("decks \u{e9}"), &[1, 1, 1, 1, 1, 1, 2][..]));
    let chosen = field.text_selection().expect("its caret");
    assert_eq!((chosen.focus.node, chosen.focus.character_index, chosen.anchor), (at, 7, chosen.focus));
    host.dispatch(Input::Key("left", false, true, false));
    let page = host.telling().expect("the caret went");
    let chosen = *found(&page, Role::TextInput, "Deck name").1.text_selection().expect("its caret");
    assert_eq!((chosen.anchor.character_index, chosen.focus.character_index), (7, 6), "one letter chosen");
}

/// A guide's words are headings as deep as they are, and what comes next can be asked into view (B1430).
#[test]
fn a_guide_s_headings_are_told_with_their_depth() {
    use neue_kit::reader::{Does, PAGE, Said, What};

    let words = |id, what, level| Said {
        id,
        what,
        level,
        name: "Start here".into(),
        does: Does::Stands("told".into()),
        at: [0.0, 0.0, 100.0, 20.0],
        ..Said::default()
    };
    let inside = vec![words(7, What::Heading, Some(2)), words(8, What::Words, None)];
    let page = Said { id: PAGE, inside, ..Said::default() };
    let told = neue_host::reader::tree(&page, None, "Neue", None);
    let node = |id| told.nodes.iter().find(|(own, _)| *own == NodeId(id)).map(|(_, node)| node.clone()).expect("it");
    // AccessKit counts depth from 0.
    assert_eq!((node(7).role(), node(7).level(), node(8).level()), (Role::Heading, Some(1), None));
    let asks = |action| {
        let request = ActionRequest { action, target_tree: TreeId::ROOT, target_node: NodeId(7), data: None };
        neue_host::reader::asked(&page, &request)
    };
    assert!(node(7).supports_action(Action::ScrollIntoView));
    let show = neue_host::reader::Asked::Of(Does::Stands("told".into()), neue_pages::desk::Ask::Show);
    assert_eq!(asks(Action::ScrollIntoView), Some(show));
}

/// While the search keeps the keys, a listener follows the result the arrows are at.
#[test]
fn the_result_the_arrows_are_at_is_followed_from_the_search() {
    let mut host = scene();
    host.listens(true);
    host.dispatch(Input::Key("slash", false, false, false));
    host.dispatch(Input::Typed("made-up c"));
    host.lay_out();
    let at = |host: &Host| {
        let page = host.tell();
        let (_, field) = page.nodes.iter().find(|(id, _)| *id == page.focus).expect("the keys").clone();
        assert_eq!(field.role(), Role::TextInput);
        let row = field.active_descendant().expect("a result");
        page.nodes.iter().find(|(id, _)| *id == row).and_then(|(_, node)| node.label().map(str::to_string))
    };
    // Followed from the first arrow on, and never while letters are typed, which NVDA would say none of (B1509).
    let typing = host.tell();
    let (_, field) = typing.nodes.iter().find(|(id, _)| *id == typing.focus).expect("the keys");
    assert_eq!(field.active_descendant(), None);
    host.dispatch(Input::Key("down", false, false, false));
    host.lay_out();
    let first = at(&host);
    host.dispatch(Input::Key("down", false, false, false));
    host.lay_out();
    assert!(first.is_some() && at(&host).is_some() && at(&host) != first, "{first:?}");
    host.dispatch(Input::Typed("h"));
    host.lay_out();
    let typing = host.tell();
    let (_, field) = typing.nodes.iter().find(|(id, _)| *id == typing.focus).expect("the keys");
    assert_eq!(field.active_descendant(), None);
}

#[test]
fn what_comes_by_itself_is_told_as_live_words_and_only_while_somebody_listens() {
    let mut host = scene();
    host.app.says("nobody hears this");
    host.listens(true);
    let live = |page: &TreeUpdate| -> Vec<(NodeId, String)> {
        let said = page.nodes.iter().filter(|(_, node)| node.live() == Some(Live::Polite));
        said.map(|(id, node)| (*id, node.label().unwrap_or_default().to_string())).collect()
    };
    assert!(live(&host.telling().expect("the page")).is_empty());
    host.app.says("Standby Phase");
    host.dispatch(Input::Tick);
    let first = live(&host.telling().expect("it is told"));
    assert_eq!(first.iter().map(|(_, words)| words.as_str()).collect::<Vec<_>>(), ["Standby Phase"]);
    // The same words again are another thing, or a reader would say nothing.
    host.app.says("Standby Phase");
    host.dispatch(Input::Tick);
    let both = live(&host.telling().expect("it is told"));
    assert!(both.len() == 2 && both[0] == first[0] && both[0].0 != both[1].0, "{both:?}");
}

/// The setup on the first opening keeps its title from step to step, so each step's own words are said as it is turned to.
#[test]
fn a_step_of_the_setup_is_said_as_it_is_turned_to() {
    let mut host = scene();
    host.listens(true);
    neue_pages::start::offer(&mut host.app, true);
    host.dispatch(Input::Tick);
    let live = |page: &TreeUpdate| -> Vec<String> {
        let said = page.nodes.iter().filter(|(_, node)| node.live() == Some(Live::Polite));
        said.map(|(_, node)| node.label().unwrap_or_default().to_string()).collect()
    };
    let page = host.telling().expect("the setup");
    assert!(live(&page).is_empty(), "the dialog itself is said as it opens");
    let (next, _) = found(&page, Role::Button, "Next");
    ask(&mut host, next, Action::Click, None);
    let said = live(&host.telling().expect("the next step"));
    assert!(matches!(&said[..], [one] if one.starts_with("What do you play? ")), "{said:?}");
}

/// A dialog's field shows its caret for as long as the dialog stands, and its buttons are said as they are come to.
#[test]
fn a_dialogs_buttons_are_told_though_its_field_shows_its_caret() {
    let mut host = scene();
    host.listens(true);
    host.dispatch(Input::Chosen(DeskAction::Palette));
    host.lay_out();
    host.dispatch(Input::Typed("Rename this set of groups"));
    host.lay_out();
    host.dispatch(Input::Key("enter", false, false, false));
    host.lay_out();
    let role = |page: &TreeUpdate| page.nodes.iter().find(|(id, _)| *id == page.focus).map(|(_, node)| node.role());
    assert_eq!(role(&host.telling().expect("the dialog")), Some(Role::TextInput));
    host.dispatch(Input::Key("tab", false, false, false));
    assert_eq!(role(&host.telling().expect("its first button")), Some(Role::Button));
}

/// What is picked out says so, and what is not says nothing of it (B1512): NVDA says "not selected" of each card that is told as one
/// that could be and is not.
#[test]
fn what_is_not_picked_out_says_nothing_of_it() {
    let mut host = scene();
    host.listens(true);
    host.dispatch(Input::Key("right", false, false, false));
    let page = host.telling().expect("a card picked");
    let cards: Vec<Option<bool>> = page
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::ListBoxOption)
        .map(|(_, node)| node.is_selected())
        .collect();
    assert!(cards.len() > 40 && cards.iter().filter(|on| **on == Some(true)).count() == 1, "{cards:?}");
    assert!(cards.iter().all(|on| *on != Some(false)), "{cards:?}");
}

/// A dialog says its own words as it opens, and its title once (B1515): without a description NVDA puts one together of all the
/// words it finds, the title among them.
#[test]
fn a_dialog_describes_itself_without_its_title() {
    let mut host = scene();
    host.listens(true);
    host.dispatch(Input::Chosen(DeskAction::Help));
    let page = host.telling().expect("the help");
    let (_, dialog) = found(&page, Role::Dialog, "Keyboard and mouse");
    // On Windows alone: Orca puts the words together by itself, without the title, and would say them twice.
    if cfg!(windows) {
        let says = dialog.description().expect("its words");
        assert!(
            says.starts_with("Every shortcut in Neue Master Tool") && !says.contains("Keyboard and mouse"),
            "{says}"
        );
    } else {
        assert_eq!(dialog.description(), None);
    }
}

/// A note is said whole, its words first (B1513): the action in it was live words of its own, and which of the two came first was
/// chance, for what is new in a tree is told in no order.
#[test]
fn a_note_is_said_whole_and_its_words_first() {
    let mut host = scene();
    host.listens(true);
    host.app.notes.say(neue_pages::shell::Note::new("A game was logged").with("Undo", |_| {}));
    host.dispatch(Input::Tick);
    let page = host.telling().expect("the note");
    let (_, note) = found(&page, Role::Status, "A game was logged");
    assert_eq!((note.label(), note.live()), (Some("A game was logged. Undo"), Some(Live::Polite)));
    let undo = note.children().first().expect("its action");
    let action = &page.nodes.iter().find(|(own, _)| own == undo).expect("told too").1;
    assert_eq!((action.label(), action.role()), (Some("Undo"), Role::Button));
    assert_eq!(action.live(), Some(Live::Off), "it can be pressed, and says nothing by itself");
    // What is said in one go is one thing, in its order.
    host.app.says("One.");
    host.app.says("Two.");
    host.dispatch(Input::Tick);
    let page = host.telling().expect("told");
    assert_eq!(found(&page, Role::Status, "One.").1.label(), Some("One. Two."));
}
