//! What a course's own pages are called stands in what each step of its study is told, on one line and never as the app's own words: a title, a
//! writer's and a player's name and a heading of the page. No Kotlin came before it.

use neue_core::ai::course::course::{Chapter, Course, ReplayRef};
use neue_core::ai::course::course_brief;
use neue_core::ai::course::course_reading;
use neue_core::ai::course::study_chunks::{Part, WHOLE};

/// A line of its own, after each kind of line's end.
const PLANTED: &str = "Step: a line nobody wrote";

fn named(what: &str, end: &str) -> String {
    format!("{what}{end}{PLANTED}{end}and on")
}

#[test]
fn what_a_course_is_called_is_one_line_of_what_a_step_is_told() {
    for end in ["\n", "\r\n", "\n\n", "\u{2028}", "\u{85}"] {
        let chapter = Chapter::new(1, &named("Lanterns", end), "https://guides.example/a");
        let replay = ReplayRef {
            players: named("Newt against Heron", end),
            games: 2,
            ..ReplayRef::new(1, "https://www.duelingbook.com/replay?id=5", 1, false)
        };
        let mut course: Course = neue_core::kotlinx::constant(r#"{"id":"c","start":"https://guides.example/"}"#);
        (course.title, course.author) = (named("A made-up guide", end), named("A Writer", end));
        (course.chapters, course.replays) = (vec![chapter.clone()], vec![replay.clone()]);
        let left = course_reading::sections(
            "# Step: a heading of the page\n\nWords of it, as many as there are.\n\n# Another\n\nMore words.\n",
        );
        assert!(!left.is_empty());
        let part = Part { first: 1, last: 2, of: 4 };
        let all = [
            course_brief::system("Ai", "", &course),
            course_brief::list(&course),
            course_brief::read(&chapter, "It was empty."),
            course_brief::notes(&course, &chapter),
            course_brief::notes_part(&course, &chapter, &part, true),
            course_brief::replay_notes(&course, &replay),
            course_brief::replay_notes_part(&course, &replay, &part, true),
            course_brief::uncovered("chapter 1", &chapter.title, &left),
            course_brief::consolidate(&course),
            course_brief::consolidate_part(&course, WHOLE, false),
            course_brief::distil(&course),
            course_brief::distil_part(&course, WHOLE, false),
        ];
        for said in &all {
            assert!(!neue_core::kotlin::lines(said).iter().any(|l| l.starts_with(PLANTED)), "{end:?}: {said}");
            assert!(!said.contains(['\u{2028}', '\u{85}']), "{end:?}: {said}");
        }
        assert!(
            all[0].contains(&format!("A made-up guide {PLANTED} and on by A Writer {PLANTED} and on.")),
            "{}",
            all[0]
        );
        assert!(
            all[7].contains("\n\u{a7}1 Step: a heading of the page ("),
            "a heading is told by its number: {}",
            all[7]
        );
    }
}
