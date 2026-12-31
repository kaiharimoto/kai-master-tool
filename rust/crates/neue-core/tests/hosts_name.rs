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
fn a_host_with_no_name_is_the_host() {
    assert!(hosts_name::is_none(hosts_name::NONE) && !hosts_name::is_none("Host 2") && !hosts_name::is_none("Rowan"));
    let join = |l: &Lounge, id: &str, nick: &str, host| {
        lounge_rules::apply(l, &LoungeAsk::Join { id: id.into(), nick: nick.into(), host }).expect("in")
    };
    let friends = join(&Lounge::default(), "m1", "Ash", false);
    assert_eq!(hosts_name::of(&friends), "the host", "nobody is at the computer");
    assert_eq!(hosts_name::of(&join(&friends, "host", hosts_name::NONE, true)), "the host");
    assert_eq!(hosts_name::of(&join(&friends, "host", "Rowan", true)), "Rowan");
}

/// A host who gave no name bears no mark in the list: nobody else is let in under a name that would pass for theirs.
#[test]
fn no_guest_is_let_in_under_the_hosts_name() {
    let join = |l: &Lounge, id: &str, nick: &str, host| {
        lounge_rules::apply(l, &LoungeAsk::Join { id: id.into(), nick: nick.into(), host })
    };
    let hosted = join(&Lounge::default(), "host", hosts_name::NONE, true).expect("in");
    let friends = join(&hosted, "m1", "Ash", false).expect("in");
    for nick in ["Host", "host", "HOST 2", "The Host", "-Host-", "h.o.s.t", "Host2"] {
        assert!(hosts_name::reads_as_host(nick), "{nick}");
        // Whether the host is there yet or not, and whether they gave a name or not.
        for l in [&Lounge::default(), &friends] {
            let why = join(l, "m2", nick, false).expect_err(nick);
            assert_eq!(why, "That name is the host's own: choose another", "{nick}");
        }
        assert!(join(&friends, "m1", nick, false).is_err(), "nor does one who is in take it: {nick}");
        // One let in under it before keeps their seat and their decks, under another.
        let again = lounge_rules::again(&friends, "m2", nick);
        assert_eq!(again, "Guest 2");
        join(&friends, "m2", &again, false).expect("in");
    }
    for nick in ["Hostess", "Ghost", "Rowan", "Host Rowan"] {
        assert!(!hosts_name::reads_as_host(nick), "{nick}");
        join(&friends, "m2", nick, false).expect(nick);
    }
}
