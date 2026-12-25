//! Words an input method makes are drawn at the caret and are not the field's until they are made.

use std::path::PathBuf;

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

fn says(host: &Host) -> String {
    host.shell.field(&host.app).expect("a field").to_string()
}

/// The field's words, and where its caret is drawn.
fn stands(host: &mut Host) -> (String, i32) {
    let left = host.writes().expect("a caret").caret[0];
    (says(host), left.round() as i32)
}

#[test]
fn a_syllable_is_drawn_as_it_is_made_and_is_the_field_s_once_it_is_whole() {
    let mut host = scene();
    assert_eq!(host.writes(), None, "no field has the keys, and a key is an action");
    host.dispatch(Input::Key("slash", false, false, false));
    host.dispatch(Input::Typed("ab"));
    host.dispatch(Input::Key("left", false, false, false));
    let was = stands(&mut host);
    // As ibus tells of \u{d55c}: each letter in place of the last, nothing, and then the whole.
    for made in ["\u{314e}", "\u{d558}", "\u{d55c}"] {
        host.composes(made);
        assert!(host.is_making());
        let now = stands(&mut host);
        assert_eq!(now.0, "ab", "nothing is searched for by half a word");
        assert!(now.1 > was.1 + 8, "drawn, with the caret after it: {now:?}");
    }
    host.composes("");
    assert_eq!((stands(&mut host), host.is_making()), (was.clone(), false), "given up, it is as it was");
    host.composes("\u{d55c}");
    host.composed("\u{d55c}");
    let now = stands(&mut host);
    assert!(now.0 == "a\u{d55c}b" && now.1 > was.1);
    host.composed("\u{ae00}\u{c790}");
    assert_eq!(says(&host), "a\u{d55c}\u{ae00}\u{c790}b");
    // One step back for a word, as for a paste.
    host.dispatch(Input::Key("z", true, false, false));
    assert_eq!(says(&host), "a\u{d55c}b");
}

#[test]
fn it_stands_in_place_of_what_is_chosen_and_nothing_is_made_where_no_field_has_the_keys() {
    let mut host = scene();
    host.dispatch(Input::Key("slash", false, false, false));
    let empty = stands(&mut host).1;
    host.dispatch(Input::Typed("a long search"));
    host.dispatch(Input::Key("a", true, false, false));
    host.composes("\u{314e}");
    let now = stands(&mut host);
    assert!(now.0 == "a long search" && now.1 < empty + 24, "what was chosen is not drawn: {now:?}");
    host.composed("\u{d558}");
    assert_eq!(says(&host), "\u{d558}");
    host.composes("\u{3131}");
    host.dispatch(Input::Key("escape", false, false, false));
    host.dispatch(Input::Key("escape", false, false, false));
    assert_eq!((host.writes(), host.is_making()), (None, false), "the field was left");
    host.composes("\u{3131}");
    host.composed("\u{ae30}");
    assert!(!host.is_making() && host.app.builder.query == "\u{d558}");
}

/// The palette opened over a word half made in the search: the word is the search's, and nobody's now.
#[test]
fn half_a_word_does_not_follow_to_another_field() {
    let palette = |host: &mut Host| {
        *host = scene();
        host.dispatch(Input::Key("slash", false, false, false));
        host.composes("\u{3131}");
        let search = host.writes().expect("a caret").field;
        assert!(search.is_some() && host.is_making());
        host.dispatch(Input::Key("k", true, false, false));
        assert!(host.app.palette.is_some());
        search
    };
    let mut host = scene();
    palette(&mut host);
    host.composed("\u{ae30}");
    assert_eq!((says(&host), host.is_making()), (String::new(), false), "not the palette's");
    host.composed("\u{ae30}");
    assert_eq!(says(&host), "\u{ae30}", "what is made there is");

    palette(&mut host);
    host.composes("\u{ae30}");
    assert!(!host.is_making());

    let search = palette(&mut host);
    let now = host.writes().expect("the palette's caret").field;
    assert!(now.is_some() && now != search && !host.is_making(), "the window puts the method out and in by this");
    assert_eq!((says(&host), host.app.builder.query.as_str()), (String::new(), ""));
}
