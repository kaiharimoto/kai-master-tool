//! Instruments as a window works it: a study chosen, its form filled in by hand, by its menus and by the deck's groups, run off
//! the frame's thread, answered under the form, stopped, and its pages and last runs opened.

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::quick::quick;
use common::window::Window;
use neue_core::kotlin;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::world::{EventKind, RunRecord, WorldEvent, YOU};
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::shell::{App, PageId};
use neue_pages::world::Worlds;

const RUN: &str = "world:study:run";

fn on<R>(w: &mut Window, does: impl FnOnce(&mut Worlds, &mut App) -> R) -> R {
    let done = w.hands.app.with(does);
    w.hands.lay_out();
    done
}

fn ended(w: &mut Window) {
    let end = Instant::now() + Duration::from_mins(1);
    while on(w, |x, _| x.running().is_some()) {
        assert!(Instant::now() < end, "it never ended");
        std::thread::sleep(Duration::from_millis(2));
        w.hands.dispatch(Input::Tick);
    }
    w.hands.dispatch(Input::Tick);
    w.settled();
}

fn show(w: &mut Window) {
    on(w, |x, _| {
        x.desk.open(&BuiltInApp::Instruments.app());
        let at = x.now();
        x.desk.apply(&DeskOp::ToggleMaximise { app: BuiltInApp::Instruments.id().into(), at });
    });
    w.settled();
}

/// The scene's deck on the builder, another in the library, a world open and Instruments as large as the desktop.
fn over(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut w = Window::bare(form, size, density);
    w.hands.app.update_settings(|s| (s.world.typing, s.world.follow) = (0, false));
    w.keep("d-a", "Kiln", &[0, 1], None);
    w.go(PageId::World);
    on(&mut w, |x, app| x.create(app, "Sums", None, YOU));
    show(&mut w);
    w
}

fn desk() -> Window {
    over(Form::Desk, (1920, 1400), 1.0)
}

/// What is typed in `field` is `words` and nothing else.
fn fills(w: &mut Window, field: &str, words: &str) {
    w.click(&format!("world:study:field:{field}"));
    w.key("end");
    for _ in 0..60 {
        w.key("backspace");
    }
    w.typed(words);
    w.settled();
}

fn pick(w: &mut Window, study: &str) {
    w.click(&format!("world:study:pick:{study}"));
    w.settled();
}

fn printed(w: &mut Window) -> Vec<String> {
    on(w, |x, _| x.terminal.iter().map(|l| l.text.clone()).collect())
}

#[test]
fn every_study_has_its_form_and_choosing_another_starts_it_afresh() {
    let mut w = desk();
    assert!(w.says("How often does the deck open what it needs?") && w.says("50000") && w.says("Sample hands"));
    fills(&mut w, "trials", "2000");
    assert!(w.says("2000"));
    // Itself chosen again keeps what is typed.
    pick(&mut w, "openings");
    assert!(w.says("2000"));
    for (study, field) in [
        ("ratios", "Or blanks to add"),
        ("optimize", "Roles"),
        ("draws", "Extra seen"),
        ("combos", "Combos"),
        ("siding", "Out"),
        ("card_web", "Include"),
        ("composition", "Deck"),
        ("matchups", "Field"),
        ("goldfish", "This line"),
    ] {
        pick(&mut w, study);
        assert!(w.says(field), "{study}: {:?}", w.said());
    }
    pick(&mut w, "openings");
    assert!(w.says("50000") && !w.says("2000"));
}

#[test]
fn a_study_runs_away_from_the_frame_and_answers_under_its_form() {
    let mut w = desk();
    assert!(!w.says("Last runs"));
    fills(&mut w, "trials", "0");
    w.click(RUN);
    assert!(on(&mut w, |x, _| x.running().is_some()), "it is on a thread of its own");
    assert_eq!(w.why_not(RUN).as_deref(), Some("Something is running"));
    ended(&mut w);
    assert!(w.why_not(RUN).is_none() && w.says("The answer") && w.says("Last runs"), "{:?}", w.said());
    let run = on(&mut w, |x, _| x.activity.iter().rev().find_map(|e| e.run.clone()).expect("a run"));
    assert_eq!((run.lang.as_str(), run.path.as_deref()), ("instrument", Some("openings")));
    let first = kotlin::trim(run.out.lines().find(|l| !kotlin::is_blank(l)).expect("a line")).to_string();
    assert!(w.says(&first), "{first}: {:?}", w.said());
    assert!(printed(&mut w).iter().any(|l| kotlin::trim(l) == first), "the Terminal has it too");
    assert!(run.boards.len() > 1 && w.mentions(&format!("{} pages", run.boards.len())));

    // Its pages open in tabs of its own, the first in front; the run itself in the page about it.
    let at = on(&mut w, |x, _| x.activity.iter().rev().find(|e| e.run.is_some()).expect("a run").t);
    w.click(&format!("world:study:pages:{at}"));
    let (tabs, front) = on(&mut w, |x, _| {
        let tabs = &x.desk.desk.tabs;
        let of = |id: &String| tabs.tabs.iter().any(|t| format!("{:?}", t.address).contains(id.as_str()));
        (run.boards.iter().filter(|b| of(b)).count(), x.desk.desk.front.clone())
    });
    assert_eq!((tabs, front.as_deref()), (run.boards.len(), Some("browser")));
}

#[test]
fn what_cannot_be_read_is_said_and_nothing_runs() {
    let mut w = desk();
    for (typed, why) in [("many", "Trials: a whole number"), ("1000001", "Trials: from 0 to 1000000")] {
        fills(&mut w, "trials", typed);
        w.click(RUN);
        assert!(w.says(why), "{:?}", w.said());
        assert!(on(&mut w, |x, _| x.running().is_none()));
    }
    // One that reads, and that the study refuses, says what the study says.
    fills(&mut w, "trials", "0");
    fills(&mut w, "conditions", "Nobody's cards>=1");
    w.click(RUN);
    ended(&mut w);
    assert!(w.mentions("Nobody's cards") && !w.says("Trials: a whole number"), "{:?}", w.said());
    // Run again as it should be, the reason is gone.
    fills(&mut w, "conditions", "");
    w.click(RUN);
    ended(&mut w);
    assert!(w.says("The answer"), "{:?}", w.said());
}

#[test]
fn a_stop_lets_go_of_a_study_at_once_and_another_may_begin() {
    quick(Duration::from_secs(2), stopped_study);
}

fn stopped_study() -> Duration {
    let mut w = desk();
    fills(&mut w, "trials", "1000000");
    w.click(RUN);
    assert!(on(&mut w, |x, _| x.running().is_some()));
    let begun = Instant::now();
    on(&mut w, |x, _| x.stop());
    w.hands.dispatch(Input::Tick);
    w.settled();
    assert!(on(&mut w, |x, _| x.running().is_none()));
    let took = begun.elapsed();
    assert!(w.says("Stopped.") && w.why_not(RUN).is_none(), "{:?}", w.said());
    pick(&mut w, "composition");
    w.click(RUN);
    ended(&mut w);
    let ran = on(&mut w, |x, _| x.activity.iter().rev().find_map(|e| e.run.clone()).expect("a run"));
    assert_eq!(ran.path.as_deref(), Some("composition"));
    assert!(w.says("The answer") && !w.says("Stopped."));
    took
}

#[test]
fn choices_switches_and_menus_put_their_values_in() {
    let mut w = desk();
    pick(&mut w, "goldfish");
    let set = |w: &Window, word: &str| w.set().into_iter().find(|s| s.ends_with(&format!(" {word}"))).expect("set");
    let (on_it, off_it) = (set(&w, "First"), set(&w, "Second"));
    assert_ne!(on_it.replace("First", ""), off_it.replace("Second", ""));
    w.click("world:study:choice:going:1");
    assert_eq!(set(&w, "Second").replace("Second", ""), on_it.replace("First", ""));

    // Each of what is included goes in and out, whole.
    pick(&mut w, "card_web");
    let include = |w: &Window| chosen(w, "world:study:choice:include");
    assert_eq!(include(&w), [true, true, false]);
    w.click("world:study:choice:include:0");
    w.click("world:study:choice:include:2");
    assert_eq!(include(&w), [false, true, true]);

    pick(&mut w, "ratios");
    assert_eq!(chosen(&w, "world:study:choice:keep_size"), [true]);
    w.click("world:study:choice:keep_size:0");
    assert_eq!(chosen(&w, "world:study:choice:keep_size"), [false]);

    w.click("world:study:choices:deck");
    assert!(w.menu()[0].starts_with("The open deck") && w.menu()[1] == "Kiln", "{:?}", w.menu());
    assert_eq!(w.chosen(), [w.menu()[0].clone()]);
    w.click("menu:study:1");
    w.settled();
    assert!(w.says("Kiln\u{2026}"), "{:?}", w.said());
}

/// Whether each of a row's words is on, as a screen reader is told.
fn chosen(w: &Window, of: &str) -> Vec<bool> {
    let mut all: Vec<(String, bool)> = w
        .hands
        .page
        .presses()
        .into_iter()
        .filter(|(p, _)| p.name.starts_with(of))
        .map(|(p, _)| (p.name.clone(), p.caption.as_deref() == Some("Turn off")))
        .collect();
    all.sort();
    all.into_iter().map(|(_, on)| on).collect()
}

#[test]
fn a_group_s_word_adds_its_clause() {
    let mut w = desk();
    on(&mut w, |_, app| assert!(app.builder.groups.groups.ordered().len() > 1));
    let names: Vec<String> = w.hands.app.builder.groups.groups.ordered().iter().map(|g| g.name.clone()).collect();
    w.click("world:study:group:conditions:0");
    w.click("world:study:group:conditions:1");
    let two = format!("\"{}\">=1\n\"{}\">=1", names[0], names[1]);
    assert!(w.says(&two), "a line each: {:?}", w.said());
    // Typed on where the word was put, not where the line was before it.
    w.click("world:study:field:conditions");
    w.key("end");
    w.click(&format!("world:study:group:conditions:{}", names.len() - 1)); // The last group has no card to draw.
    assert!(w.says(&format!("{two}\nUngrouped<=1")), "{:?}", w.said());
    pick(&mut w, "ratios");
    fills(&mut w, "condition", "Pond>=1  ");
    w.click("world:study:group:condition:0");
    assert!(w.says(&format!("Pond>=1 & \"{}\">=1", names[0])), "{:?}", w.said());
}

#[test]
fn on_a_phone_a_menu_chooses_the_study() {
    let mut w = over(Form::Phone { tall: true }, (1080, 2400), 2.625);
    assert!(!w.has("world:study:pick:ratios") && w.says("Openings\u{2026}"), "{:?}", w.said());
    w.tap("world:study:which");
    assert_eq!((w.menu().len(), w.chosen()), (10, vec!["Openings".to_string()]));
    w.tap("menu:study:composition");
    w.settled();
    assert!(w.says("What is the deck made of?") && w.says("Composition\u{2026}"), "{:?}", w.said());
}

#[test]
fn a_study_waits_for_a_script_and_a_closed_window_forgets_its_form() {
    let mut w = desk();
    fills(&mut w, "seed", "77");
    on(&mut w, |x, _| x.desk.close(BuiltInApp::Instruments.id()));
    show(&mut w);
    assert!(!w.says("77"));
    // Another's run in the way: the word is there and says why it does nothing.
    let args = neue_core::json::parse("{\"trials\":1000000}").expect("json");
    on(&mut w, |x, app| x.tool(app, "openings", args.as_object().expect("an object"), YOU).expect("it begins"));
    w.click(RUN);
    on(&mut w, |x, _| x.stop());
    w.hands.dispatch(Input::Tick);
    w.settled();
    // It was not this form that asked for it.
    assert!(!w.says("The answer") && !w.says("Stopped."), "{:?}", w.said());
}

#[test]
fn every_part_says_what_it_does() {
    let mut w = desk();
    let form = |w: &mut Window, study: &str| {
        pick(w, study);
        w.does("world:study:").into_iter().filter(|p| !p.starts_with("pick:")).collect::<Vec<_>>()
    };
    assert_eq!(
        form(&mut w, "optimize"),
        [
            "answers",
            "field:roles",
            "field:goal",
            "group:goal:0 | Add Made-up openers",
            "group:goal:1 | Add Made-up extenders",
            "group:goal:2 | Add Made-up answers",
            "group:goal:3 | Add Made-up toolbox",
            "group:goal:4 | Add Made-up siding",
            "field:versus",
            "group:versus:0 | Add Made-up openers",
            "group:versus:1 | Add Made-up extenders",
            "group:versus:2 | Add Made-up answers",
            "group:versus:3 | Add Made-up toolbox",
            "group:versus:4 | Add Made-up siding",
            "field:size",
            "choice:turn:0",
            "choice:turn:1",
            "choice:turn:2",
            "field:top",
            "choices:deck | Choose the deck",
            "run"
        ]
    );
    assert_eq!(
        form(&mut w, "card_web"),
        [
            "answers",
            "choices:deck | Choose the deck",
            "choice:include:0 | Turn off | called main",
            "choice:include:1 | Turn off | called extra",
            "choice:include:2 | Turn on | called side",
            "run"
        ]
    );
    assert_eq!(
        form(&mut w, "ratios"),
        [
            "answers",
            "choices:deck | Choose the deck",
            "field:condition",
            "group:condition:0 | Add Made-up openers",
            "group:condition:1 | Add Made-up extenders",
            "group:condition:2 | Add Made-up answers",
            "group:condition:3 | Add Made-up toolbox",
            "group:condition:4 | Add Ungrouped",
            "field:card",
            "field:group",
            "field:grow",
            "field:from",
            "field:to",
            "field:cut",
            "field:also",
            "group:also:0 | Add Made-up openers",
            "group:also:1 | Add Made-up extenders",
            "group:also:2 | Add Made-up answers",
            "group:also:3 | Add Made-up toolbox",
            "group:also:4 | Add Ungrouped",
            "choice:keep_size:0 | Turn off | called Keep the size",
            "own:groups:0 | Leave out | called Made-up openers 16",
            "own:groups:1 | Leave out | called Made-up extenders 10",
            "own:groups:2 | Leave out | called Made-up answers 4",
            "own:groups:3 | Leave out | called Made-up toolbox 2",
            "own:groups:4 | Put back | called Made-up siding 0",
            "write:groups",
            "run"
        ]
    );
    let picks = w.does("world:study:pick:");
    assert_eq!(picks[..3], ["openings | Choose", "ratios", "optimize | Choose"]);
}

#[test]
fn its_last_five_runs_are_there_and_each_leads_to_its_page() {
    let mut w = desk();
    on(&mut w, |x, _| {
        let event = |t: i64, path: &str, lang: &str, boards: usize| WorldEvent {
            t,
            kind: EventKind::Run,
            by: YOU.into(),
            run: Some(RunRecord {
                lang: lang.into(),
                path: Some(path.into()),
                ms: t,
                boards: (0..boards).map(|i| format!("p{i}")).collect(),
                ..neue_core::kotlinx::constant("{}")
            }),
            ..neue_core::kotlinx::constant("{}")
        };
        x.activity =
            (1..=7).map(|t| event(t, "openings", "instrument", usize::try_from(t % 3).expect("few"))).collect();
        x.activity.push(event(8, "ratios", "instrument", 0));
        x.activity.push(event(9, "openings", "js", 0));
        x.activity.push(WorldEvent { t: 10, kind: EventKind::Note, ..neue_core::kotlinx::constant("{}") });
    });
    let of = |w: &Window| w.said().into_iter().filter(|s| s.contains(" ms \u{b7}")).collect::<Vec<_>>();
    let last = [
        "7 ms \u{b7} 1 page",
        "6 ms \u{b7} 0 pages",
        "5 ms \u{b7} 2 pages",
        "4 ms \u{b7} 1 page",
        "3 ms \u{b7} 0 pages",
    ];
    assert_eq!(of(&w), last);
    assert!(!w.has("world:study:pages:6") && w.has("world:study:pages:7"), "there are none to open");
    w.click("world:study:ran:6");
    let page = |w: &mut Window| on(w, |x, _| x.tabs().current().expect("a tab").address.clone());
    assert_eq!(page(&mut w), WorldAddress::Run(6).format());
    on(&mut w, |x, _| x.desk.open(&BuiltInApp::Instruments.app()));
    // Its pages stand together, the first in view.
    w.click("world:study:pages:5");
    assert_eq!(page(&mut w), "world://boards/p0");
    let groups = on(&mut w, |x, _| x.tabs().tabs.iter().map(|t| t.group.clone()).collect::<Vec<_>>());
    assert_eq!(groups.iter().filter(|g| g.as_deref() == Some("run@5")).count(), 2, "{groups:?}");
    on(&mut w, |x, _| x.desk.open(&BuiltInApp::Instruments.app()));
    w.click("world:study:answers");
    assert_eq!(page(&mut w), "world://instruments/openings");
}

#[test]
fn with_no_world_open_nothing_runs_and_with_no_groups_none_are_offered() {
    let mut w = desk();
    on(&mut w, |x, app| {
        x.open = None;
        app.builder.groups.groups = neue_core::deck::deck_groups::DeckGroups::default();
    });
    assert_eq!(w.why_not(RUN).as_deref(), Some("Open a world first"));
    assert!(!w.mentions("+ "), "{:?}", w.said());
}

#[test]
fn the_decks_a_study_may_be_about_are_in_order_and_a_form_begins_at_its_top() {
    let mut w = desk();
    w.keep("d-b", "anvil", &[2], None);
    w.click("world:study:choices:deck");
    assert_eq!(w.menu()[1..], ["anvil".to_string(), "Kiln".to_string()]);
    w.hands.app.menu = None;
    w.settled();
    w.hands.app.scrolls.insert("scroll:world:study:form".into(), 40.0);
    pick(&mut w, "ratios");
    assert_eq!(w.hands.app.scrolls.get("scroll:world:study:form"), None);
}

#[test]
fn an_argument_is_worked_as_every_field_is_on_one_line_and_on_several() {
    let mut w = desk();
    let names: Vec<String> = w.hands.page.presses().into_iter().map(|(press, _)| press.name.clone()).collect();
    let fields: Vec<&String> = names.iter().filter(|name| name.starts_with("world:study:field:")).collect();
    assert!(fields.len() > 1, "{names:?}");
    for field in fields {
        w.works_as_a_field(field);
    }
}

/// In a window shorter than the form (B1725): what a study answers is seen as it comes, and the form is the hand's from there on.
#[test]
fn an_answer_below_the_window_s_edge_is_brought_into_sight_once() {
    const FORM: &str = "scroll:world:study:form";
    const ANSWER: &str = "world:study:answer";
    let mut w = over(Form::Desk, (1280, 560), 1.0);
    // Run is just in the window, and whatever it answers is past its edge.
    let in_sight = |w: &Window| w.hands.page.press_at(RUN).is_some_and(|r| r[3] - r[1] > 20.0);
    for by in 0_u16.. {
        w.hands.app.scrolls.insert(FORM.into(), f32::from(by) * 8.0);
        w.settled();
        if in_sight(&w) {
            break;
        }
    }
    fills(&mut w, "trials", "0");
    assert!(in_sight(&w));
    w.click(RUN);
    ended(&mut w);
    let [_, top, _, foot] = w.hands.page.whole(FORM).expect("the form");
    let seen = |w: &Window| {
        let [_, from, _, to] = w.hands.page.whole(ANSWER).expect("the answer");
        // All of it, or its beginning at the very top.
        (from >= top - 1.0 && to <= foot + 1.0) || ((from - top).abs() <= 1.0 && to > foot)
    };
    assert!(seen(&w));
    w.hands.app.scrolls.insert(FORM.into(), 0.0);
    w.settled();
    assert!(!seen(&w) && w.hands.app.scrolled(FORM) == 0, "it stands where the hand put it");
}

/// What is taken where nothing is written, said and not left to be guessed (LATER 94): the deck's groups, each a word that leaves it out.
#[test]
fn a_study_says_the_groups_it_takes_and_one_can_be_left_out() {
    const OWN: &str = "world:study:own:groups:";
    let mut w = desk();
    let names: Vec<String> = w.hands.app.builder.groups.groups.ordered().iter().map(|g| g.name.clone()).collect();
    assert!(
        w.says("The deck's own groups. Press one to leave it out.") && !w.has("world:study:field:groups"),
        "{:?}",
        w.said()
    );
    let out = |w: &mut Window| {
        w.click(RUN);
        ended(w);
        on(w, |x, _| x.activity.iter().rev().find_map(|e| e.run.clone()).expect("a run").out)
    };
    fills(&mut w, "trials", "0");
    let all = out(&mut w);
    assert!(all.contains(&names[0]) && all.contains(&names[1]), "{all}");
    w.click(&format!("{OWN}0"));
    w.settled();
    let rest = out(&mut w);
    assert!(!rest.contains(&names[0]) && rest.contains(&names[1]), "{rest}");

    // Written out it is what would have been sent, and it goes back to what it is by itself.
    w.click("world:study:write:groups");
    w.settled();
    let written = w.said().into_iter().find(|said| said.starts_with("{\"")).expect("the groups");
    assert!(!written.contains(&names[0]) && written.contains(&format!("\"{}\":[\"", names[1])), "{written}");
    assert_eq!(out(&mut w), rest, "the same study");
    w.click("world:study:write:groups");
    w.settled();
    assert!(!w.has("world:study:field:groups"));
    w.click(&format!("{OWN}0"));
    w.settled();
    assert_eq!(out(&mut w), all);
}

/// What a form says is left out, offers in a condition and sends are one thing: no press makes a study of a word it does not know.
#[test]
fn a_group_left_out_is_offered_nowhere_and_one_that_is_named_stays() {
    const OWN: &str = "world:study:own:groups:";
    let line = |w: &Window| w.said().into_iter().find(|said| said.starts_with("Left out"));
    let adds = |w: &Window| w.does("world:study:group:conditions:");
    let runs = |w: &mut Window| {
        w.click(RUN);
        ended(w);
        assert!(!w.mentions("is neither a group") && w.says("The answer"), "{:?}", w.said());
        on(w, |x, _| x.activity.iter().rev().find_map(|e| e.run.clone()).expect("a run").out)
    };
    let mut w = desk();
    fills(&mut w, "trials", "0");
    // None of the siding group is in the Main Deck: out from the start, and nothing is said of it until it is pressed.
    assert!(line(&w).is_none() && !adds(&w).iter().any(|add| add.contains("Made-up siding")), "{:?}", adds(&w));
    assert!(!runs(&mut w).contains("Made-up siding"));
    w.click(&format!("{OWN}4"));
    w.settled();
    assert!(line(&w).is_none() && adds(&w)[4].contains("Made-up siding"), "{:?}", adds(&w));
    w.click(&format!("{OWN}4"));
    w.click(&format!("{OWN}3"));
    w.settled();
    assert_eq!(line(&w).as_deref(), Some("Left out: Made-up toolbox, Made-up siding."));
    assert_eq!(adds(&w).last().map(String::as_str), Some("3 | Add Ungrouped"));

    // Written in a condition, one that was left out is in it again, and cannot be left out while it stands there.
    fills(&mut w, "conditions", "any(\"Made-up toolbox\", Made-up openers)>=1");
    assert_eq!(line(&w).as_deref(), Some("Left out: Made-up siding."));
    assert!(runs(&mut w).contains("Made-up toolbox"));
    w.click(&format!("{OWN}3"));
    w.settled();
    assert_eq!(line(&w).as_deref(), Some("Left out: Made-up siding."));
    fills(&mut w, "conditions", "");
    assert_eq!(line(&w).as_deref(), Some("Left out: Made-up toolbox, Made-up siding."));

    // Each word that is offered is one the study knows, also of groups that were written.
    for at in 0..4 {
        w.click(&format!("world:study:group:conditions:{at}"));
        w.settled();
    }
    runs(&mut w);
    fills(&mut w, "conditions", "");
    w.click("world:study:write:groups");
    w.settled();
    assert_eq!(adds(&w).len(), 4, "{:?}", adds(&w));

    // Optimize is asked over its roles.
    pick(&mut w, "optimize");
    fills(&mut w, "roles", r#"{"Bricks": [2, 3]}"#);
    assert_eq!(w.does("world:study:group:goal:"), ["0 | Add Bricks"]);
}

/// On a phone they go on in another line, and each can be reached.
#[test]
fn a_phone_shows_every_group() {
    let w = over(Form::Phone { tall: true }, (1080, 2400), 2.625);
    for at in 0..5 {
        let (x, _) = w.at(&format!("world:study:own:groups:{at}"));
        assert!((0.0..1080.0).contains(&x), "{at} is at {x}");
    }
    assert!(w.at("world:study:own:groups:4").1 > w.at("world:study:own:groups:0").1);
}

/// The groups a form offers are of the deck that it names, and not of the one on the builder (B1779).
#[test]
fn another_deck_s_groups_are_its_own() {
    let mut w = desk();
    let builder: Vec<String> = w.hands.app.builder.groups.groups.ordered().iter().map(|g| g.name.clone()).collect();
    let card = w.hands.app.builder.cards.cards()[2].id.0;
    let groups =
        format!(r#"{{"groups":{{"defs":[{{"id":"g","name":"Pond","color":0,"order":0}}],"cards":{{"{card}":"g"}}}}}}"#);
    w.keep("d-pond", "Reed", &[2, 2, 3], Some(&groups));
    let choose = |w: &mut Window, deck: &str| {
        w.click("world:study:choices:deck");
        let at = w.menu().iter().position(|row| row == deck).unwrap_or_else(|| panic!("no {deck}: {:?}", w.menu()));
        w.click(&format!("menu:study:{at}"));
        w.settled();
    };
    choose(&mut w, "Reed");
    assert!(w.says("+ Pond") && w.says("Pond 2"), "{:?}", w.said());
    assert!(builder.iter().all(|name| !w.says(&format!("+ {name}"))), "{:?}", w.said());
    w.click("world:study:group:conditions:0");
    assert!(w.says("\"Pond\">=1"), "{:?}", w.said());
    choose(&mut w, "Kiln");
    assert!(w.says("This deck has no groups") && !w.mentions("+ "), "{:?}", w.said());
}

#[test]
fn saved_combos_and_an_event_s_field_are_said_too() {
    use neue_core::duel::ai::combos::{self, Combo, ComboBook};
    let mut w = desk();
    let combo = |name: &str| {
        let text = format!(r#"{{"id":"{name}","name":"{name}","needs":["Lantern","Moss"]}}"#);
        neue_core::kotlinx::constant::<Combo>(Box::leak(text.into_boxed_str()))
    };
    let book = ComboBook { combos: vec![combo("First light"), combo("Low tide")], ..ComboBook::default() };
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("duel/combos").expect("a folder");
    root.write(&format!("duel/{}", combos::path("d-a")), book.encode().as_bytes()).expect("kept");
    pick(&mut w, "combos");
    w.click("world:study:choices:deck");
    let at = w.menu().iter().position(|row| row == "Kiln").expect("Kiln");
    w.click(&format!("menu:study:{at}"));
    w.settled();
    assert!(
        w.says("The deck's saved combos. Press one to leave it out.") && w.says("First light") && w.says("Low tide"),
        "{:?}",
        w.said()
    );
    w.click("world:study:own:combos:0");
    w.click("world:study:write:combos");
    w.settled();
    let written = r#"[{"name":"Low tide","needs":["Lantern","Moss"]}]"#;
    assert!(w.says(written), "{:?}", w.said());
    pick(&mut w, "matchups");
    assert!(w.says("No event has a field yet") || w.says("The event's field"), "{:?}", w.said());
}

/// Every group left out is a study of a deck with no groups, and not of its own after all.
#[test]
fn a_study_with_every_group_left_out_has_none() {
    let mut w = desk();
    let names: Vec<String> = w.hands.app.builder.groups.groups.ordered().iter().map(|g| g.name.clone()).collect();
    fills(&mut w, "trials", "0");
    // The last has no card in the Main Deck, and is out already.
    for i in 0..names.len() - 1 {
        w.click(&format!("world:study:own:groups:{i}"));
        w.settled();
    }
    w.click(RUN);
    ended(&mut w);
    assert!(w.mentions("the deck has no groups to guess from"), "{:?}", w.said());
    w.click("world:study:write:groups");
    w.settled();
    assert!(w.says("{}"), "{:?}", w.said());
}

/// A combo saved while the form stands open: a run takes it, so the form names it, and so does what is written out of it.
#[test]
fn a_combo_saved_since_the_form_was_opened_is_on_it() {
    use neue_core::duel::ai::combos::{self, Combo, ComboBook};
    let mut w = desk();
    let keeps = |w: &Window, names: &[&str]| {
        let combo = |name: &&str| {
            let text = format!(r#"{{"id":"{name}","name":"{name}","needs":["Made-up Lantern"]}}"#);
            neue_core::kotlinx::constant::<Combo>(Box::leak(text.into_boxed_str()))
        };
        let book = ComboBook { combos: names.iter().map(combo).collect(), ..ComboBook::default() };
        let root = w.hands.app.folder.clone().expect("a folder");
        root.create_dir("duel/combos").expect("a folder");
        let open = w.hands.app.builder.deck_id.clone().unwrap_or_else(|| "open".into());
        root.write(&format!("duel/{}", combos::path(&open)), book.encode().as_bytes()).expect("kept");
    };
    keeps(&w, &["First light"]);
    pick(&mut w, "combos");
    assert!(w.says("First light"), "{:?}", w.said());
    // As a tool of Ai's or a sync keeps one, the World still on show.
    keeps(&w, &["First light", "Low tide"]);
    w.settled();
    w.settled();
    w.click(RUN);
    ended(&mut w);
    let out = on(&mut w, |x, _| x.activity.iter().rev().find_map(|e| e.run.clone()).expect("a run").out);
    assert!(out.contains("Low tide"), "the run takes it: {out}");
    assert!(w.says("Low tide"), "and the form does not name it");
}
