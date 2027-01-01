//! Which words of a guide are the person's own (`own_words`): noted as they are saved, theirs while they stand, and joined from two devices.

use neue_core::ai::deck_learning;
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::guide_quoted::Quoted;
use neue_core::ai::report::book::own_kept;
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
    // What they wrote over themselves is nobody's loss, between two states of a run; written by Ai it is.
    let since = own().noted(&Spot::Block("b1".into()), "I go.", 9);
    assert_eq!(since.taken(&guide(|g| g), &guide(|g| g.replace("I wait.", "I go."))).len(), 1);
    assert!(since.replaced(&guide(|g| g), &guide(|g| g.replace("I wait.", "I go."))).is_empty());
}

/// The same words at a place of another kind are not where they stood: a heading of theirs that became a chapter's title is gone.
#[test]
fn words_at_another_kind_of_place_are_not_moved() {
    let next = guide(|g| g.replace("The tide", "Its tide").replace("High water", "The tide"));
    assert_eq!(gone(&next).iter().map(|(key, ..)| key.as_str()).collect::<Vec<_>>(), ["section:s1"]);
    let next = guide(|g| g.replace("The tide", "Its tide").replace("The ebb", "The tide"));
    assert!(gone(&next).is_empty(), "over another section they stand");
}

/// Two things of theirs at one place, and the same words at two: what is gone of them is told text by text.
#[test]
fn one_of_two_texts_at_a_place_is_missed_too() {
    let spots = [Spot::Block("b3".into()), Spot::Chapter("c1".into()), Spot::Cover];
    let all = spots.iter().fold(OwnWords::default(), |own, spot| own.claimed(&guide(|g| g), spot, 5));
    for (one, other, key) in [
        ("Ai's.", "Anew.", "block:b3"),
        ("How it is held.", "Held.", "chapter:c1"),
        ("Hold the light.", "Let go.", "cover"),
    ] {
        let gone = all.replaced(&guide(|g| g), &guide(|g| g.replace(one, other)));
        assert_eq!(gone.len(), 1, "{one}: {gone:?}");
        assert_eq!((gone[0].was.spot.key().as_str(), &*gone[0].was.texts), (key, &[one.to_string()][..]));
        // Changed by themselves, nothing is missed.
        let since = all.clone().noted(&Spot::of(key).expect("a place"), other, 9);
        assert!(since.replaced(&guide(|g| g), &guide(|g| g.replace(one, other))).is_empty());
    }
    let twice = |g: String| g.replace("Later.", "I wait.");
    let own = own().noted(&Spot::Block("b4".into()), "I wait.", 5);
    let one = guide(|g| twice(g).replace(r#""text":"I wait.","label""#, r#""text":"I go.","label""#));
    let gone = own.replaced(&guide(twice), &one);
    assert_eq!(gone.iter().map(|r| r.was.spot.key()).collect::<Vec<_>>(), ["block:b1"]);
}

/// A chapter or a section whole, for a guide written before any of this.
#[test]
fn a_whole_chapter_is_marked_by_one_word() {
    let book = guide(|g| g);
    for (key, n) in [("chapter:c1", 5), ("section:s1", 4), ("section:s2", 2), ("block:b2", 1)] {
        let all = Spot::of(key).expect("a place").and_within(&book);
        assert_eq!(all.len(), n, "{key}");
        let own = all.iter().fold(OwnWords::default(), |own, spot| own.claimed(&book, spot, 5));
        assert!(own.has_all(&book, &all) && !OwnWords::default().has_all(&book, &all));
        assert_eq!(keys(&own, &book).len(), n);
        let freed = all.iter().fold(own, |own, spot| own.freed(spot, 6));
        assert!(!freed.has_all(&book, &all) && keys(&freed, &book).is_empty());
    }
    assert!(!own().has_all(&book, &[]));
    // All of a long table, and of another device's.
    let cells: Vec<String> = (0..30).map(|n| format!(r#"["Row {n}","Cell {n}"]"#)).collect();
    let table = format!(r#"{{"type":"table","id":"b2","header":["A","B"],"rows":[{}]}}"#, cells.join(","));
    let book = guide(|g| g.replace(r#"{"type":"text","id":"b2","text":"Ai wrote this.","label":"Note"}"#, &table));
    let spot = Spot::Block("b2".into());
    let own = OwnWords::default().claimed(&book, &spot, 5);
    assert_eq!(own.standing(&book)[0].texts.len(), 62);
    let text = own_words::write(&own).expect("written");
    let both = own_words::joined(&text, &text).and_then(|t| own_words::read(Some(&t))).expect("joined");
    assert!(both.has_all(&book, &[spot]));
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

/// They may say so of any passage, whoever wrote it, and let go of it again.
#[test]
fn a_passage_is_marked_as_theirs_by_their_word() {
    for key in ["cover", "chapter:c2", "section:s2", "block:b2"] {
        let spot = Spot::of(key).expect("a place");
        assert_eq!(spot.key(), key);
        let mine = OwnWords::default().claimed(&guide(|g| g), &spot, 5);
        assert_eq!(keys(&mine, &guide(|g| g)).into_iter().map(|(k, _)| k).collect::<Vec<_>>(), [key]);
        assert!(keys(&mine.freed(&spot, 1), &guide(|g| g)).is_empty());
    }
    assert!([Spot::of("covers"), Spot::of("card:x")].iter().all(Option::is_none));
}

/// What Ai is told of them: of the guide, or of one chapter by its id or its title; nothing where there is nothing.
#[test]
fn ai_is_told_which_words_are_the_persons() {
    let told = |chapter: Option<&str>| own_words::told(&own(), &guide(|g| g), chapter);
    let all = told(None);
    assert!(all.starts_with("The person wrote these words themselves."), "{all}");
    for line in [
        "- [cover] \u{201c}Hold the light.\u{201d}",
        "- [c1] \u{201c}How it is held.\u{201d}",
        "- [s1] ",
        "- [b1] ",
        "- [b3] ",
    ] {
        assert!(all.contains(line), "{line}: {all}");
    }
    assert_eq!((told(Some("c1")).lines().count(), told(Some(" high water "))), (5, told(Some("c1"))));
    assert!(told(Some("c2")).is_empty() && own_words::told(&OwnWords::default(), &guide(|g| g), None).is_empty());
}

/// Quoted outside the guide a passage reads as in it: a reference by the name it has there, by the one it had where its place is gone, and no marks.
#[test]
fn a_passage_is_quoted_as_it_reads() {
    let figure = |chart: &str| {
        guide(|g| {
            let figure = format!(
                r#"{{"type":"text","id":"b4","text":"Later."}},{{"type":"caption","id":"cap","text":"The odds.","ref":"{chart}"}}"#
            );
            g.replace(r#"{"type":"text","id":"b4","text":"Later."}"#, &figure)
        })
    };
    let (now, was) = (figure("other"), figure("chart"));
    let reads = Quoted::by(&now, &was.chapters);
    for (text, said) in [
        (
            "**Hold** [[Made-up Heron]]. See [[#chart]].",
            "Hold Made-up Heron. See \u{201c}The ebb\u{201d}, which is gone.",
        ),
        ("[[#other]], [[#c2]] and [[#s1]]", "Figure 2.1, Chapter 2 and The tide"),
        ("See [[#nowhere]].", "See a part that is gone."),
        ("Cut [[short", "Cut [[short"),
        ("An [aside] on [[Made-up Heron]] [there]", "An [aside] on Made-up Heron [there]"),
        ("", ""),
    ] {
        assert_eq!(reads.said(text), said);
    }
    let mut less = now.clone();
    let out = less.chapters.remove(1);
    for (name, said) in [("#c2", "Low water"), ("#s2", "The ebb"), ("#b4", "The ebb"), ("#other", "The ebb")] {
        let said = format!("\u{201c}{said}\u{201d}, which is gone");
        assert_eq!(Quoted::by(&less, [&out]).said(&format!("[[{name}]]")), said);
    }
    // So a question shows it, and keeps the words themselves as they are.
    let pointing = guide(|g| g.replace("I wait.", "**I wait**, as [[#s2]] says."));
    let mine = OwnWords::default().claimed(&pointing, &Spot::Block("b1".into()), 5);
    let (_, held) =
        own_kept::keep(&mine, (&pointing, &guide(|g| g.replace("I wait.", "I go: [[#c2]].")))).expect("kept");
    assert_eq!(
        (held[0].was.shown.as_str(), held[0].now.shown.as_str()),
        ("I wait, as The ebb says.", "I go: Chapter 2.")
    );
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

mod kept {
    use super::{GUIDE, OwnWords, Spot, guide, own};
    use neue_core::ai::report::book::guide_book::GuideBook;
    use neue_core::ai::report::book::own_kept::{self, Done, Held};

    fn keep(next: &GuideBook) -> (GuideBook, Vec<Held>) {
        own_kept::keep(&own(), (&guide(|g| g), next)).expect("kept")
    }

    /// Each held change turned into the book as a yes does it, and back as the answer is taken back.
    fn turns(book: &GuideBook, held: &[Held]) -> GuideBook {
        let mut all = book.clone();
        for one in held {
            let deed = one.deed().expect("a deed");
            assert_eq!((deed.kind.as_str(), Held::of(&deed).as_ref()), (own_kept::KIND, Some(one)));
            let Done::Changed(next) = own_kept::turn(&all, &one.was, &one.now).expect("turned") else {
                panic!("{one:?}")
            };
            assert_eq!(own_kept::turn(&next, &one.was, &one.now).expect("turned"), Done::Stands);
            assert_eq!(
                own_kept::turn(&next, &one.now, &one.was).expect("turned"),
                Done::Changed(Box::new(all.clone()))
            );
            all = *next;
        }
        all
    }

    /// A chapter written again under the same ids: the person's words stand, and the rest of it is Ai's.
    #[test]
    fn a_rewrite_leaves_the_persons_words_and_asks() {
        let next = guide(|g| {
            g.replace("I wait.", "I go.")
                .replace("Ai wrote this.", "Anew.")
                .replace("The tide", "Its tide")
                .replace("How it is held.", "Held.")
                .replace("High water", "Higher water")
                .replace("Hold the light.", "Let go.")
                .replace("Lanterns", "Lamps")
        });
        let (book, held) = keep(&next);
        let all = guide(|g| {
            g.replace("Ai wrote this.", "Anew.").replace("High water", "Higher water").replace("Lanterns", "Lamps")
        });
        assert_eq!(book, all.with_ids());
        let said: Vec<(&str, &str, String)> =
            held.iter().map(|h| (h.was.what.as_str(), h.was.id.as_str(), h.new_words())).collect();
        let is = [
            (own_kept::COVER, "", "Let go."),
            ("chapter", "c1", "Held."),
            ("section", "s1", "Its tide"),
            ("block", "b1", "I go."),
        ];
        assert_eq!(said, is.map(|(what, id, words)| (what, id, words.to_string())));
        assert_eq!(
            (held[3].was.own.as_slice(), held[3].was.called.as_str()),
            (&["I wait.".to_string()][..], "High water")
        );
        assert_eq!(turns(&book, &held), next.with_ids(), "each yes gives Ai's own");
    }

    /// Critic A's: where two things at a place are theirs and Ai changes one, that one is held and the other is as it was.
    #[test]
    fn one_of_two_texts_at_a_place_is_held() {
        let was = guide(|g| g).with_ids();
        for (one, other, key) in [
            ("Ai's.", "Anew.", "block:b3"),
            ("How it is held.", "Held.", "chapter:c1"),
            ("Hold the light.", "Let go.", "cover"),
        ] {
            let mine = OwnWords::default().claimed(&was, &Spot::of(key).expect("a place"), 5);
            let next = guide(|g| g.replace(one, other));
            let (book, held) = own_kept::keep(&mine, (&was, &next)).expect("kept");
            assert_eq!((&book, held.len()), (&was, 1), "{key}");
            assert_eq!((held[0].new_words().as_str(), &*held[0].was.own), (other, &[one.to_string()][..]));
            assert_eq!(turns(&book, &held), next.with_ids());
            let since = mine.noted(&Spot::of(key).expect("a place"), other, 9);
            let (book, held) = own_kept::keep(&since, (&was, &next)).expect("kept");
            // Reviewer B's: an older wording of their own, brought back by Ai, takes the newest as any other words do.
            assert_eq!((&book, held.len()), (&was, 1), "{key}: an older wording");
        }
    }

    /// Left out, they are put back where they stood; a chapter taken out stays whole; and a yes takes them out.
    #[test]
    fn what_ai_takes_out_goes_back_where_it_stood() {
        let was = guide(|g| g);
        let mut next = was.clone();
        next.chapters[0].sections[0].blocks.0.remove(2);
        next.chapters[0].sections[0].blocks.0.remove(0);
        let (book, held) = keep(&next);
        assert_eq!((&book, held.len()), (&was.with_ids(), 2));
        assert_eq!(turns(&book, &held), next.with_ids());
        // The section gone with them, and its other words in no other place.
        let mut next = was.clone();
        next.chapters[0].sections[0] = next.chapters[1].sections[0].clone();
        next.chapters[1].sections.clear();
        let (book, held) = keep(&next);
        assert!(held.iter().any(|h| h.was.what == "part" && h.now.text.is_empty()), "{held:?}");
        let stand = own().standing(&book);
        assert_eq!(stand, own().standing(&was), "every word of theirs, each where it was");
        // A chapter taken out, and the same where the person asked for it.
        let mut next = was.clone();
        next.chapters.remove(0);
        let (book, held) = keep(&next);
        assert_eq!((&book, held.len(), held[0].was.own.len()), (&was.with_ids(), 1, 4));
        assert_eq!(held[0].was.what, own_kept::WHOLE);
        assert_eq!(turns(&book, &held), next.with_ids());
        // A section made into another by another id: the heading goes over that one.
        let next = guide(|g| g.replace(r#""id":"s1","title":"The tide""#, r#""id":"s9","title":"Its tide""#));
        let (book, held) = keep(&next);
        assert_eq!(
            (held.len(), held[0].was.id.as_str(), book.chapters[0].sections[0].title.as_str()),
            (1, "s9", "The tide")
        );
    }

    /// Between two others, each goes back to its own place, and a yes takes out the section it leaves empty.
    #[test]
    fn what_goes_back_goes_between_its_neighbours() {
        let was = guide(|g| {
            let more = r#"{"id":"s3","title":"The turn","blocks":[{"type":"text","id":"b5","text":"Turning."}]},
                {"id":"s4","title":"The end","blocks":[{"type":"text","id":"b6","text":"At last."}]}"#;
            let third = r#"{"id":"c3","title":"No water","sections":[{"id":"s5","title":"Dry","blocks":[{"type":"text","id":"b7","text":"Sand."}]}]}"#;
            let all = g.replace(r#""text":"Later."}]}"#, &format!(r#""text":"Later."}}]}},{more}"#));
            format!("{},{third}]}}", all.strip_suffix("]}").expect("the chapters' end"))
        });
        let was = was.with_ids();
        let mine = |keys: &[&str]| {
            let spots = keys.iter().map(|key| Spot::of(key).expect("a place"));
            spots.fold(OwnWords::default(), |own, spot| own.claimed(&was, &spot, 5))
        };
        for (key, what) in [("section:s3", "part"), ("chapter:c2", own_kept::WHOLE)] {
            let mut next = was.clone();
            if what == "part" {
                next.chapters[1].sections.remove(1);
            } else {
                next.chapters.remove(1);
            }
            let (book, held) = own_kept::keep(&mine(&[key]), (&was, &next)).expect("kept");
            assert_eq!((&book, held.len(), held[0].was.what.as_str()), (&was, 1, what));
            assert_eq!(turns(&book, &held), next);
        }
        // A passage whose section is gone: the section is begun again for it, under its own heading, and goes with it.
        let mut next = was.clone();
        next.chapters[1].sections.remove(2);
        let (book, held) = own_kept::keep(&mine(&["block:b6"]), (&was, &next)).expect("kept");
        assert_eq!((&book, held.len(), held[0].was.what.as_str()), (&was, 1, "block"));
        assert_eq!(turns(&book, &held), next);
    }

    /// Whoever says yes is told of all that goes with it: other words there, and numbers.
    #[test]
    fn what_goes_with_a_yes_is_told() {
        let (_, held) = keep(&guide(|g| g.replace("I wait.", "I go.")));
        assert_eq!((held[0].gone_words().as_str(), held[0].figures()), ("", false));
        let other = guide(|g| {
            g.replace("Mine.", "Anew.")
                .replace("Ai's.", "")
                .replace(r#""Made-up Kiln","copies":1"#, r#""Made-up Kiln","copies":3"#)
        });
        let (_, held) = keep(&other);
        assert_eq!(
            (held[0].new_words(), held[0].gone_words(), held[0].figures()),
            ("Anew.".into(), "Ai's.".into(), true)
        );
    }

    /// What was changed there since they were asked is left; what no one wrote themselves is never held.
    #[test]
    fn a_yes_changes_only_what_it_was_shown() {
        let next = guide(|g| g.replace("I wait.", "I go."));
        let (_, held) = keep(&next);
        let since = guide(|g| g.replace("I wait.", "I wait longer."));
        assert_eq!(own_kept::turn(&since, &held[0].was, &held[0].now).expect("turned"), Done::Another);
        let gone = guide(|g| g.replace(r#""id":"b1""#, r#""id":"b7""#));
        assert_eq!(own_kept::turn(&gone, &held[0].was, &held[0].now).expect("turned"), Done::Another);
        let free = guide(|g| g.replace("Ai wrote this.", "Anew.").replace("The ebb", "Ebb"));
        assert_eq!(keep(&free), (free.with_ids(), Vec::new()));
        assert!(GUIDE.contains("I wait."));
    }
}
