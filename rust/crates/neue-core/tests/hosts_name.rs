//! What the host of a Lounge is called (`duel/lounge/hosts_name.rs`).

use neue_core::duel::lounge::hosts_name;
use neue_core::duel::lounge::lounge_rules::{self, LoungeAsk};
use neue_core::duel::lounge::rooms::Lounge;
use neue_core::kotlin;

#[test]
fn what_every_install_holds_is_no_name_and_whatever_was_typed_is_one() {
    for nothing in ["", "  ", "kai"] {
        assert_eq!(hosts_name::given(nothing), None);
    }
    for typed in ["kai", " kai ", "Rowan", "Kai", "Host"] {
        assert_eq!(hosts_name::given(&hosts_name::stored(typed)), Some(kotlin::trim(typed)), "{typed:?}");
    }
    assert_eq!((hosts_name::stored(" ").as_str(), hosts_name::stored("Rowan ").as_str()), ("kai", "Rowan"));
}

#[test]
fn a_host_with_no_name_is_the_host_whatever_number_tells_them_apart() {
    assert!(
        hosts_name::is_none(hosts_name::NONE)
            && hosts_name::is_none("Host 2")
            && !hosts_name::is_none("Hostess")
            && !hosts_name::is_none("Rowan")
    );
    let join = |l: &Lounge, id: &str, nick: &str, host| {
        lounge_rules::apply(l, &LoungeAsk::Join { id: id.into(), nick: nick.into(), host }).expect("in")
    };
    let friends = join(&Lounge::default(), "m1", "Ash", false);
    assert_eq!(hosts_name::of(&friends), "the host", "nobody is at the computer");
    assert_eq!(hosts_name::of(&join(&friends, "host", hosts_name::NONE, true)), "the host");
    assert_eq!(hosts_name::of(&join(&friends, "host", "Rowan", true)), "Rowan");
}
