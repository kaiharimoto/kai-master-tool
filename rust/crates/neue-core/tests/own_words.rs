//! Which words of a guide are the person's own (`own_words`): noted as they are saved, theirs while they stand, and joined from two devices.

use neue_core::ai::deck_learning;
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::own_words::{self, OwnWords, Spot};
use neue_core::sync::sync::{self, ConflictRule};
use neue_core::sync::{sync_engine, sync_merges};

const GUIDE: &str = r#"{"title":"Lanterns","bigIdea":"Hold the light.","chapters":[
    {"id":"c1","title":"High water","summary":"How it is held.","sections":[
        {"id":"s1","title":"The tide","blocks":[
            {"type":"text","id":"b1","text":"I wait.","label":"Note"},
            {"type":"text","id":"b2","text":"Ai wrote this.","label":"Note"},
            {"type":"cards","id":"b3","cards":[{"card":"Made-up Heron","copies":2,"note":"Mine."},{"card":"Made-up Kiln","copies":1,"note":"Ai's."}]}]}]},
    {"id":"c2","title":"Low water","sections":[{"id":"s2","title":"The ebb","blocks":[{"type":"text","id":"b4","text":"Later."}]}]}]}"#;

fn guide(change: impl FnOnce(String) -> String) -> GuideBook {
    guide_book::read(Some(&change(GUIDE.to_string()))).expect("a guide")
}

fn own() -> OwnWords {
    let block = |id: &str| Spot::Block(id.into());
    OwnWords::default()
        .noted(&block("b1"), "I wait.", 1)
        .noted(&block("b3"), "Mine.", 2)
        .noted(&Spot::Section("s1".into()), "The tide", 3)
        .noted(&Spot::Chapter("c1".into()), "How it is held.", 4)
        .noted(&Spot::Cover, "Hold the light.", 5)
        .noted(&block("b2"), " ", 6)
        .noted(&block("gone"), "Of a block that is no more", 7)
}

fn keys(own: &OwnWords, book: &GuideBook) -> Vec<(String, Vec<String>)> {
    own.standing(book).into_iter().map(|w| (w.spot.key(), w.texts)).collect()
}

/// What `now` has no more of the person's: where it was, in which chapter, and what stands there.
fn gone(now: &GuideBook) -> Vec<(String, String, Option<String>)> {
    let gone = own().replaced(&guide(|g| g), now);
    gone.into_iter().map(|r| (r.was.spot.key(), r.was.chapter, r.now.map(|now| now.texts.join("/")))).collect()
}

#[test]
fn what_the_person_wrote_is_theirs_while_it_stands() {
    let said = |key: &str, text: &str| (key.to_string(), vec![text.to_string()]);
    let all = [
        said("cover", "Hold the light."),
        said("chapter:c1", "How it is held."),
        said("section:s1", "The tide"),
        said("block:b1", "I wait."),
        said("block:b3", "Mine."),
    ];
    assert_eq!(keys(&own(), &guide(|g| g)), all);
    assert!(keys(&OwnWords::default(), &guide(|g| g)).is_empty(), "nothing is guessed");
    let other = guide(|g| g.replace("I wait.", "I go.").replace("The tide", "Its tide"));
    assert_eq!(keys(&own(), &other).len(), 3, "given up, it is theirs no more");
}

#[test]
fn what_takes_their_words_away_is_told_and_what_moves_them_is_not() {
    assert!(gone(&guide(|g| g)).is_empty());
    // Ai's own words beside them, in the same block too; another order; the paragraph under another id.
    let beside = guide(|g| {
        g.replace("Ai wrote this.", "Anew.").replace("Ai's.", "Anew.").replace(r#""id":"b1""#, r#""id":"b9""#)
    });
    assert!(gone(&beside).is_empty());
    let mut turned = guide(|g| g);
    turned.chapters.reverse();
    turned.chapters[1].sections[0].blocks.0.reverse();
    assert!(gone(&turned).is_empty());
    let other = guide(|g| g.replace("I wait.", "I go.").replace("Mine.", "Ai's.").replace("The tide", "Its tide"));
    let told = |key: &str, now: &str| (key.to_string(), "High water".to_string(), Some(now.to_string()));
    assert_eq!(
        gone(&other),
        [
            told("section:s1", "Its tide"),
            told("block:b1", "I go./Note"),
            told("block:b3", "Made-up Heron/Ai's./Made-up Kiln/Ai's.")
        ]
    );
    let mut out = guide(|g| g.replace("Hold the light.", "Let it go."));
    out.chapters.remove(0);
    let told = gone(&out);
    assert_eq!(told.len(), 5);
    assert_eq!(told[0], ("cover".into(), String::new(), Some("Lanterns/Let it go.".into())));
    assert!(told[1..].iter().all(|(_, chapter, now)| chapter == "High water" && now.is_none()), "{told:?}");
    // What they wrote over themselves is nobody's loss.
    let since = own().noted(&Spot::Block("b1".into()), "I go.", 9);
    assert!(since.replaced(&guide(|g| g), &guide(|g| g.replace("I wait.", "I go."))).is_empty());
}

#[test]
fn two_devices_words_are_joined_and_a_few_wordings_of_a_place_are_kept() {
    let spot = Spot::Block("b1".into());
    let text = |own: &OwnWords| own_words::write(own).expect("written");
    let (desk, phone) = (own(), OwnWords::default().noted(&spot, "On the phone.", 8).noted(&spot, "I wait.", 9));
    let one = own_words::joined(&text(&desk), &text(&phone)).expect("joined");
    assert_eq!(own_words::joined(&text(&phone), &text(&desk)).as_deref(), Some(one.as_str()));
    assert_eq!(own_words::joined(&one, &text(&desk)).as_deref(), Some(one.as_str()));
    let read = own_words::read(Some(&one)).expect("reads");
    assert_eq!(read.texts["block:b1"].values().copied().collect::<std::collections::BTreeSet<_>>(), [8, 9].into());
    for phone in ["{", r#"{"version":2,"texts":{}}"#] {
        assert_eq!((own_words::read(Some(phone)), own_words::joined(&one, phone)), (None, None));
    }
    let many = (0..20).fold(OwnWords::default(), |own, n| own.noted(&spot, &format!("The {n}th."), n));
    assert_eq!(many.texts["block:b1"].values().min(), Some(&12));
    let both = own_words::joined(&text(&many), &one).and_then(|t| own_words::read(Some(&t))).expect("joined");
    assert_eq!(both.texts["block:b1"].len(), 8);
}

/// What they let go of is Ai's to change, on their other device too, and is theirs again once they write there.
#[test]
fn what_the_person_lets_go_of_stays_let_go() {
    let spot = Spot::Block("b1".into());
    let text = |own: &OwnWords| own_words::write(own).expect("written");
    let has = |own: &OwnWords| keys(own, &guide(|g| g)).iter().any(|(key, _)| key == "block:b1");
    // By a clock that was set back.
    let freed = own().freed(&spot, 0);
    assert!(has(&own()) && !has(&freed));
    assert!(freed.replaced(&guide(|g| g), &guide(|g| g.replace("I wait.", "I go."))).is_empty());
    for (one, other) in [(&freed, &own()), (&own(), &freed)] {
        let both = own_words::joined(&text(one), &text(other)).and_then(|t| own_words::read(Some(&t))).expect("joined");
        assert!(!has(&both));
    }
    assert!(has(&freed.noted(&spot, "I wait.", 0)));
    assert_eq!(own().freed(&Spot::Block("b2".into()), 5), own(), "nothing of theirs was there");
}

/// It goes where the guide goes, and no further: with the deck, its copy and its other devices.
#[test]
fn the_file_goes_where_the_guide_goes() {
    let at = own_words::path("a/b");
    assert_eq!(at, "guides/a_b.own.json");
    assert!(deck_learning::paths("a/b", &[]).contains(&at));
    assert!(deck_learning::carried("a/b", "c").contains(&(at.clone(), own_words::path("c"))));
    let at = format!("ai/{at}");
    assert_eq!(sync::rule(&at), ConflictRule::OwnWords);
    assert!(!sync_merges::reads(&at, ConflictRule::OwnWords, b"{\"texts\":"));
    let (mine, theirs) =
        (own_words::write(&own()).expect("written"), own_words::write(&OwnWords::default()).expect("written"));
    let both = sync_engine::joined(ConflictRule::OwnWords, None, theirs.as_bytes(), mine.as_bytes(), true);
    assert_eq!(both.expect("joined"), Some(mine.into_bytes()));
}
