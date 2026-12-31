//! A line's words read as cards, moves and places, in the wordings Kotlin's own cases (the lane `ai-line-read`) do not ask.

use neue_core::ai::playbook::line_read::{self, BoardCard, Cards, Read, Verb, Where};
use neue_core::ai::playbook::playbook::{Kind, Play, Step};

const WARDEN: i32 = 1;
const SNARE: i32 = 2;

fn read(steps: &[(&str, &str)], end_board: &str) -> Read {
    let deck = [(WARDEN, "Made-up Warden".to_string()), (SNARE, "Made-up Snare".to_string())];
    let step =
        |(card, action): &(&str, &str)| Step { card: (*card).into(), action: (*action).into(), result: String::new() };
    let play = Play {
        steps: steps.iter().map(step).collect(),
        end_board: end_board.into(),
        ..Play::new("line-1", Kind::Line, "Open")
    };
    line_read::read(&play, &Cards { deck: &deck, by_name: &|_| None, monster: &|c| c == WARDEN })
}

fn board(text: &str) -> Vec<(i32, Where, i32)> {
    let read = read(&[], text);
    assert_eq!(read.unread, Vec::<String>::new(), "{text}");
    read.board.iter().map(|BoardCard { card, place, n }| (*card, *place, *n)).collect()
}

#[test]
fn a_steps_verb_is_read_in_each_of_its_wordings() {
    for (action, verb) in [
        ("Normal Summon it", Verb::NormalSummon),
        ("Tribute Summon it", Verb::NormalSummon),
        ("Normal Summoned", Verb::NormalSummon),
        ("Link Summon it", Verb::Link),
        ("Synchro Summon it", Verb::Synchro),
        ("Xyz Summon it", Verb::Xyz),
        ("Ritual Summon it", Verb::Ritual),
        ("Fusion Summon it", Verb::Fusion),
        ("activating its effect", Verb::Activate),
        ("Set", Verb::Set),
        ("Set it", Verb::Set),
        ("Normal Set the monster", Verb::Set),
        ("then set it", Verb::Set),
        ("it is set face-down", Verb::Set),
    ] {
        assert_eq!(line_read::verb(action), Some(verb), "{action}");
    }
    for action in ["its set of cards", "abnormal settings", "Link Summon, then activate it", "send it", "a card is set"]
    {
        assert_eq!(line_read::verb(action), None, "{action}");
    }
}

#[test]
fn an_end_board_is_read_by_its_counts_and_places() {
    for (text, n) in [("one", 1), ("two", 2), ("three", 3), ("four", 4), ("five", 5), ("2", 2), ("12", 12)] {
        assert_eq!(board(&format!("{text} Made-up Warden on the field")), [(WARDEN, Where::Field, n)], "{text}");
    }
    for text in [
        "in a monster zone",
        "in the monster zones",
        "in the extra monster zone",
        "in the Extra Monster Zones",
        "face up",
    ] {
        let said = format!("Made-up Warden {text}, Made-up Snare set");
        assert_eq!(board(&said), [(WARDEN, Where::Field, 1), (SNARE, Where::Set, 1)], "{text}");
    }
    let both = [(WARDEN, Where::Gy, 1), (SNARE, Where::Gy, 1)];
    assert_eq!(board("Made-up Warden plus Made-up Snare in the GY"), both);
    assert_eq!(board("; Made-up Warden and Made-up Snare in GY."), both);
    assert_eq!(board("In GY: Made-up Warden, Made-up Snare; in GY Made-up Warden"), [(WARDEN, Where::Gy, 2), both[1]]);
    for text in [
        "123 Made-up Warden on the field",
        "2b Made-up Warden on the field",
        "Made-up Warden on the field and 2 negates",
    ] {
        assert!(read(&[], text).board.is_empty() && !read(&[], text).unread.is_empty(), "{text}");
    }
}

/// A Spell or Trap Set at the end and named by the board too is one said twice.
#[test]
fn what_is_set_at_the_end_is_counted_once() {
    let sets = [("Made-up Snare", "Set it"), ("Made-up Snare", "Set it")];
    let of = |steps: &[(&str, &str)], end: &str| {
        let read = read(steps, end);
        assert_eq!((read.set_at_end, read.steps.len()), (steps.len(), 0));
        read.board.iter().map(|b| (b.card, b.place, b.n)).collect::<Vec<_>>()
    };
    assert_eq!(of(&sets, ""), [(SNARE, Where::Set, 2)]);
    assert_eq!(of(&sets, "Made-up Snare set"), [(SNARE, Where::Set, 2)]);
    assert_eq!(of(&sets[..1], "3 Made-up Snare set"), [(SNARE, Where::Set, 3)]);
    assert_eq!(of(&sets[..1], "Made-up Snare in GY"), [(SNARE, Where::Gy, 1), (SNARE, Where::Set, 1)]);
}
