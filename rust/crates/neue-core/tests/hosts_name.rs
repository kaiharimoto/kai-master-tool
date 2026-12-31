//! The name nobody but the host of a Lounge goes by (`duel/lounge/hosts_name.rs`).

use neue_core::duel::lounge::hosts_name;
use neue_core::duel::lounge::lounge_rules::{self, LoungeAsk};
use neue_core::duel::lounge::rooms::{Lounge, NAMELESS};

/// Nobody else is let in under a name that would pass for that of a host who has said none.
#[test]
fn no_guest_is_let_in_under_the_hosts_name() {
    let join = |l: &Lounge, id: &str, nick: &str, host| {
        lounge_rules::apply(l, &LoungeAsk::Join { id: id.into(), nick: nick.into(), host })
    };
    let hosted = join(&Lounge::default(), "host", NAMELESS, true).expect("in");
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

/// Whatever the host typed, they are let into their own Lounge by what is kept of it.
#[test]
fn a_host_is_let_in_whatever_name_they_typed() {
    let long = "A name of more than twenty letters";
    for (typed, kept) in [
        ("Rowan", "Rowan"),
        ("O'Brien", "OBrien"),
        (" Jo! ", "Jo"),
        ("Zo\u{eb} \u{1f98a} M.", "Zo\u{eb} M."),
        ("\u{96ea}", "\u{96ea}"),
        (long, "A name of more than"),
        ("The table", ""),
        ("the ta!ble", ""),
        ("!?", ""),
        ("", ""),
    ] {
        let name = hosts_name::fitting(typed);
        assert_eq!((name.as_str(), hosts_name::fitting(&name)), (kept, kept.to_string()), "{typed:?}");
        let nick = if name.is_empty() { NAMELESS.to_string() } else { name };
        let ask = LoungeAsk::Join { id: "host".into(), nick, host: true };
        lounge_rules::apply(&Lounge::default(), &ask).expect(typed);
    }
}
