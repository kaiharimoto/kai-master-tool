//! What of a page is told, where it is not plain from the page's own tests: what is cut off by the box it stands in, words
//! that nobody is to hear, and what a control is called.

use neue_kit::layout::{Bias, Constraints, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Does, Is, Said, What};

fn thing(name: &str) -> Node {
    Node::space().outside(vec![
        Modifier::Press(Press::labelled(name, name)),
        Modifier::Width(100),
        Modifier::Height(40),
    ])
}

fn said(page: &Node) -> Vec<Said> {
    measure(page, Constraints::fixed(400, 400)).said().inside
}

#[test]
fn what_its_box_cuts_off_is_not_told_and_what_it_cuts_into_is_where_it_is_seen() {
    let column = Node::column(0, Bias::START, vec![thing("one"), thing("two"), thing("three")]);
    let all = said(&column);
    assert_eq!(all.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["one", "two", "three"]);
    let window = vec![Modifier::Clip, Modifier::Width(60), Modifier::Height(60)];
    let window = Node::stack((Bias::START, Bias::START), vec![column]).outside(window);
    let cut = said(&Node::stack((Bias::START, Bias::START), vec![window]));
    let told: Vec<_> = cut.iter().map(|s| (s.name.as_str(), s.at)).collect();
    assert_eq!(told, [("one", [0.0, 0.0, 60.0, 40.0]), ("two", [0.0, 40.0, 60.0, 60.0])]);
}

#[test]
fn words_on_a_control_name_it_and_words_for_nobody_are_no_heading() {
    let page = |node: Node| said(&Node::stack((Bias::START, Bias::START), vec![node]));
    // What it is may be said round the press as well as in it.
    let switch = page(thing("Foil").is(Is::a(What::Switch).on(true)));
    assert_eq!((switch.len(), switch[0].what, switch[0].on), (1, What::Switch, Some(true)));
    assert_eq!((switch[0].name.as_str(), &switch[0].does), ("Foil", &Does::Press("Foil".into())));
    let named = page(thing("Original").outside(vec![Modifier::Describes("Card art".into())]));
    assert_eq!(named.len(), 1, "one thing, not its words beside it");
    assert_eq!((named[0].name.as_str(), &named[0].does), ("Card art, Original", &Does::Press("Original".into())));
    let silent = Node::space().outside(vec![Modifier::Width(10), Modifier::Height(10)]).is(Is::a(What::Heading));
    assert!(page(silent).is_empty());
}

#[test]
fn a_control_in_a_control_is_told_in_it() {
    let row =
        Node::row(0, Bias::CENTER, vec![Node::space().with(Modifier::Describes("A deck".into())), thing("Export")]);
    let row = row.outside(vec![Modifier::Press(Press::new("open")), Modifier::Height(40)]);
    let told = said(&Node::stack((Bias::START, Bias::START), vec![row]));
    assert_eq!((told.len(), told[0].name.as_str()), (1, "A deck"));
    let inside: Vec<_> = told[0].inside.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(inside, ["Export"]);
    assert!(told[0].inside[0].inside.is_empty());
}

#[test]
fn what_is_only_seen_is_no_part_of_a_name() {
    let shows = |words: &str| {
        let row = Node::row(0, Bias::START, vec![Node::space().with(Modifier::Describes(words.into()))]);
        row.outside(vec![Modifier::Press(Press::new("it")), Modifier::Width(100), Modifier::Height(40)])
    };
    let named = |words: &str| said(&Node::row(0, Bias::START, vec![shows(words)]))[0].name.clone();
    assert_eq!(named("Decks \u{2192}"), "Decks");
    assert_eq!(named("\u{2190} Winter Regional"), "Winter Regional");
    assert_eq!(named("Versions\u{2026}"), "Versions");
    assert_eq!(named("\u{2605} Lantern Parade"), "Lantern Parade, one of mine");
    assert_eq!(named("\u{2191}"), "\u{2191}", "nothing but a sign is what there is");
}

#[test]
fn what_is_painted_out_of_turn_is_read_in_its_place() {
    let read = |at: i32, words: &str| thing(words).outside(vec![Modifier::Read(at)]);
    let row = Node::row(0, Bias::START, vec![thing("last"), read(2, "second"), read(1, "first")]);
    let said = said(&row);
    let names: Vec<&str> = said.iter().map(|said| said.name.as_str()).collect();
    assert_eq!(names, ["first", "second", "last"]);
}

#[test]
fn a_row_that_is_one_switch_says_what_it_does_and_what_stands_in_it() {
    let words = |words: &str| Node::space().with(Modifier::Describes(words.into())).outside(vec![Modifier::Height(20)]);
    let controls = Node::row(0, Bias::CENTER, vec![thing("Sync now"), words("By itself"), thing("On")]);
    let row = |inside: Vec<Node>| {
        Node::column(0, Bias::START, inside).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Press(Press::new("auto")),
            Modifier::Is(Box::new(Is::a(What::Switch).called("Status").on(true))),
        ])
    };
    let page = |node: Node| said(&Node::stack((Bias::START, Bias::START), vec![node]));
    let list = controls.is(Is::a(What::List).called("Status"));
    let told = page(row(vec![words("Status"), words("Synced at 10:00."), words("With the tablet."), list]));
    assert_eq!((told.len(), told[0].what, told[0].on), (1, What::Switch, Some(true)));
    assert_eq!((told[0].name.as_str(), told[0].more.as_deref()), ("Status, Synced at 10:00., With the tablet.", None));
    assert_eq!(told[0].does, Does::Press("auto".into()));
    let inside: Vec<_> = told[0].all().iter().map(|s| (s.what, s.name.clone())).skip(1).collect();
    let names = ["Status", "Sync now", "By itself", "On"];
    assert_eq!(inside.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>(), names);
    // With nothing in it to press it is its words alone.
    let told = page(row(vec![words("Status"), words("Off.")]));
    assert_eq!((told[0].name.as_str(), told[0].inside.len()), ("Status, Off.", 0));
    assert_eq!(page(row(vec![words("Status")]))[0].name, "Status");
}

/// As the card viewer is: a list that scrolls, headed by a name, in something to press that is called by that name.
#[test]
fn a_heading_in_something_to_press_is_a_heading_still() {
    let name = Node::space().with(Modifier::Describes("Made-up Abacus".into())).outside(vec![Modifier::Height(20)]);
    let mut lines = vec![name.is(Is::a(What::Heading))];
    lines.extend((0..12).map(|n| thing(&format!("line {n}"))));
    let list =
        Node::column(0, Bias::START, lines).outside(vec![Modifier::VerticalScrolled(0, 0)]).named("words".to_string());
    let card = Node::column(0, Bias::START, vec![list]).outside(vec![Modifier::Press(Press::new("card"))]);
    let told = said(&Node::stack((Bias::START, Bias::START), vec![card]));
    assert_eq!((told.len(), told[0].what, told[0].name.as_str()), (1, What::Button, "Made-up Abacus"));
    let all = told[0].all();
    assert!(all.iter().any(|s| s.scrolled.is_some()), "it scrolls");
    let headings: Vec<_> = all.iter().filter(|s| s.what == What::Heading).map(|s| s.name.as_str()).collect();
    assert_eq!(headings, ["Made-up Abacus"]);
}

/// The veil under a dialog is nothing itself, also where the dialog stands in a list: `keeps` is carried out of it.
#[test]
fn a_veil_is_nothing_itself_wherever_what_it_lies_under_stands() {
    let dialog = Node::column(0, Bias::START, vec![thing("Close")]).is(Is::a(What::Dialog).called("Made up"));
    let words = Node::space().with(Modifier::Describes("behind".into())).outside(vec![Modifier::Height(20)]);
    let list = Node::column(0, Bias::START, vec![dialog]).is(Is::a(What::List).called("Dialogs"));
    let veil = Node::column(0, Bias::START, vec![words, list]).outside(vec![Modifier::Press(Press::new("veil"))]);
    let told = said(&Node::stack((Bias::START, Bias::START), vec![veil]));
    let all: Vec<_> = told.iter().flat_map(Said::all).collect();
    assert!(all.iter().any(|s| s.does == Does::Press("Close".into())), "the dialog is told");
    assert!(all.iter().all(|s| s.does != Does::Press("veil".into())), "and the veil is not");
}

/// As a board of the Mapper's is: a word on it says more under a pointer, and is no panel before a veil.
#[test]
fn a_word_that_says_more_under_a_pointer_leaves_its_button_a_button() {
    let words = |words: &str| {
        Node::space().with(Modifier::Describes(words.into())).outside(vec![Modifier::Width(80), Modifier::Height(20)])
    };
    let board = |mark: Press| {
        let mark = words("Unbeaten").outside(vec![Modifier::Press(mark)]);
        let board = Node::column(0, Bias::START, vec![words("Two lanterns"), mark]);
        let board = board.outside(vec![Modifier::Press(Press::new("open"))]);
        said(&Node::stack((Bias::START, Bias::START), vec![board]))
    };
    let more = "No board beats it";
    for mark in [Press::hold().caption(more), Press::hold().tip(more, None)] {
        let told = board(mark);
        assert_eq!((told.len(), told[0].what), (1, What::Button));
        assert_eq!((told[0].name.as_str(), &told[0].does), ("Two lanterns Unbeaten", &Does::Press("open".into())));
    }
    // One that says nothing holds a press off, and what lies behind it is nothing itself.
    let told = board(Press::hold());
    assert!(told.iter().all(|s| s.does == Does::Nothing), "{told:?}");
}

fn words(says: &str) -> Node {
    Node::space().with(Modifier::Describes(says.into()))
}

fn button(name: &str, says: &str) -> Node {
    Node::space().outside(vec![Modifier::Press(Press::labelled(name, says)), Modifier::Width(50), Modifier::Height(20)])
}

fn names(page: Node) -> Vec<String> {
    let all = said(&Node::stack((Bias::START, Bias::START), vec![page]));
    let all = all.iter().flat_map(Said::all).filter(|s| matches!(s.does, Does::Press(_)));
    all.map(|s| s.name.clone()).collect()
}

/// Controls called alike are told with what each stands by, in a row of its own or one after another, and those that nothing tells apart as
/// they were.
#[test]
fn controls_called_alike_say_what_they_stand_by() {
    let column = |all: Vec<Node>| Node::column(0, Bias::START, all);
    let row = |of: &str| {
        let does = Node::row(
            0,
            Bias::START,
            vec![button(&format!("keep:{of}"), "Keep"), button(&format!("undo:{of}"), "Undo")],
        );
        Node::row(0, Bias::START, vec![column(vec![words(of), words("Yesterday")]), does])
    };
    let rows = column(vec![words("What was written"), row("The note on Marsh"), row("The guide: its first page")]);
    let told = [
        "Keep, The note on Marsh",
        "Undo, The note on Marsh",
        "Keep, The guide: its first page",
        "Undo, The guide: its first page",
    ];
    assert_eq!(names(rows), told);
    // No box round each: what stands before it, as far back as before the others.
    let flat = |of: &str| [words(of), words("Each day"), button(&format!("stop:{of}"), "Stop")];
    let flat = column([words("Runs")].into_iter().chain(flat("The first")).chain(flat("The second")).collect());
    assert_eq!(names(flat), ["Stop, The first", "Stop, The second"]);
    // A choice says what of.
    let choice = |of: &str| {
        let each = ["Allow", "Off"]
            .map(|says| button(&format!("tier:{of}:{says}"), says).is(Is::a(What::Choice).on(says == "Off")));
        Node::row(0, Bias::START, vec![words(of), Node::row(0, Bias::START, each.into())])
    };
    let told = ["Allow, Changing", "Off, Changing", "Allow, Deleting", "Off, Deleting"];
    assert_eq!(names(column(vec![choice("Changing"), choice("Deleting")])), told);
    // In a row that is pressed itself.
    let whole = |of: &str| {
        let row = Node::row(0, Bias::START, vec![words(of), button(&format!("out:{of}"), "Delete")]);
        row.outside(vec![Modifier::Press(Press::new(format!("open:{of}")))])
    };
    assert_eq!(names(column(vec![whole("One"), whole("Two")])), ["One", "Delete, One", "Two", "Delete, Two"]);
    // What every row begins with tells none apart, and where a row has no words its first control's do.
    let state =
        |of: &str| Node::row(0, Bias::START, vec![words("Checked"), words(of), button(&format!("no:{of}"), "Never")]);
    assert_eq!(names(column(vec![state("A line"), state("A card")])), ["Never, A line", "Never, A card"]);
    let shown = |of: &str| {
        let switch = Node::row(0, Bias::START, vec![words(of)]).outside(vec![
            Modifier::Press(Press::new(format!("on:{of}"))),
            Modifier::Width(50),
            Modifier::Height(20),
        ]);
        Node::row(0, Bias::START, vec![switch, button(&format!("only:{of}"), "Only")])
    };
    assert_eq!(names(column(vec![shown("Lamp"), shown("Oven")])), ["Lamp", "Only, Lamp", "Oven", "Only, Oven"]);
    // Nothing to tell them by, a name of their own, and one alone.
    assert_eq!(names(column(vec![words("Here"), button("a", "Add"), button("b", "Add")])), ["Add", "Add"]);
    let own = |of: &str| {
        let press = Press::labelled(of, "Card").told("A card");
        Node::row(
            0,
            Bias::START,
            vec![
                words(of),
                Node::space().outside(vec![Modifier::Press(press), Modifier::Width(9), Modifier::Height(9)]),
            ],
        )
    };
    assert_eq!(names(column(vec![own("x"), own("y")])), ["A card", "A card"]);
    assert_eq!(names(column(vec![words("Here"), button("a", "Add")])), ["Add"]);
    // Alike by their first words, and by their second.
    let dated = |of: &str, day: &str| {
        Node::row(0, Bias::START, vec![words(of), words(day), button(&format!("out:{of}{day}"), "Delete")])
    };
    let three = column(vec![dated("A hand", "Monday"), dated("A hand", "Friday"), dated("Another", "Friday")]);
    assert_eq!(names(three), ["Delete, A hand, Monday", "Delete, A hand, Friday", "Delete, Another, Friday"]);
    // One word in two places is two things, and no row of the other's.
    let places =
        [button("bar:undo", "Undo"), Node::row(0, Bias::START, vec![words("Removed"), button("note", "Undo")])];
    assert_eq!(names(column(places.into())), ["Undo", "Undo"]);
    // Of a long one its beginning.
    let long = "Wrote that the second starter is worth a place in the deck where the other player goes first";
    let two = column(vec![row(long), row("Short")]);
    assert_eq!(names(two)[0], "Keep, Wrote that the second starter is worth a place in the deck");
}

/// What is still called alike is told of where somebody could mend it, and not where the rows say the very same.
#[test]
fn controls_with_nothing_to_tell_them_apart_are_found() {
    let left = |all: Vec<Node>| {
        let page = Node::column(0, Bias::START, all);
        let page = measure(&page, Constraints::fixed(400, 400));
        page.unsaid().into_iter().map(|(called, of)| format!("{called}: {}", of.join(" "))).collect::<Vec<_>>()
    };
    let row =
        |at: u32, of: &str| Node::row(0, Bias::START, vec![words(of), button(&format!("row:out:{at}"), "Delete")]);
    assert_eq!(left(vec![button("row:a", "Add"), button("row:b", "Add")]), ["Add: row:a row:b"]);
    assert!(left(vec![row(0, "One"), row(1, "Two")]).is_empty());
    assert!(left(vec![row(0, "A copy"), row(1, "A copy")]).is_empty());
}
