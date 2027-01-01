//! The name nobody but the host of a Lounge goes by (`duel/lounge/hosts_name.rs`).

use neue_core::duel::lounge::lounge_rules::{self, LoungeAsk};
use neue_core::duel::lounge::rooms::{Lounge, NAMELESS};
use neue_core::duel::lounge::{hosts_name, lounge_auth, lounge_words};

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

/// Nor under the app's own: what they say in the talk would read as Neue's.
#[test]
fn no_guest_speaks_as_the_app() {
    let join = |l: &Lounge, nick: &str, host| {
        lounge_rules::apply(l, &LoungeAsk::Join { id: "m2".into(), nick: nick.into(), host })
    };
    for nick in ["Neue", "neue", "N.e.u.e", "NEUE 2", "Neue Master Tool", "-neue-master-tool-"] {
        assert!(hosts_name::reads_as_app(nick), "{nick}");
        let why = join(&Lounge::default(), nick, false).expect_err(nick);
        assert_eq!(why, "That name is the app's own: choose another", "{nick}");
        // One let in under it before comes back under another, and whose Lounge it is goes by what they like.
        let again = lounge_rules::again(&Lounge::default(), "m2", nick);
        join(&Lounge::default(), &again, false).expect(&again);
        join(&Lounge::default(), nick, true).expect(nick);
    }
    for nick in ["Neuer", "Ai", "Neue Freundin"] {
        join(&Lounge::default(), nick, false).expect(nick);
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

/// Whoever comes back under a name that is let through no more has the first number nobody else has, and keeps it.
#[test]
fn a_name_given_for_another_is_nobody_elses() {
    let join = |l: &Lounge, id: &str, nick: &str| {
        lounge_rules::apply(l, &LoungeAsk::Join { id: id.into(), nick: nick.into(), host: false }).expect(nick)
    };
    let two = join(&join(&Lounge::default(), "m1", "guest 2"), "m2", "Guest 3");
    for (id, raw, given) in [
        ("m3", "Host", "Guest 4"),
        ("m3", " ", "Guest 4"),
        ("m1", "Host", "Guest 2"),
        ("m2", "Host", "Guest 3"),
        ("m3", "The table", "The table 2"),
        ("m3", "Rowan", "Rowan"),
    ] {
        assert_eq!(lounge_rules::again(&two, id, raw), given, "{id}: {raw:?}");
    }
}

/// A passcode's hash with no rounds, or more than anybody waits for, is damaged, and lets nobody in.
#[test]
fn a_damaged_hash_lets_nobody_in() {
    let kept = lounge_auth::hash("made-up", &[7; 16], 1);
    assert!(lounge_auth::verify("made-up", &kept) && !lounge_auth::verify("made up", &kept));
    for rounds in ["0", "", "+1", "-1", " 1", "1 ", "99999999999"] {
        let other = kept.replacen("$1$", &format!("${rounds}$"), 1);
        assert!(other != kept && !lounge_auth::verify("made-up", &other), "{rounds:?}");
    }
}

/// Signs that only join others are no name, with a blank between them either.
#[test]
fn a_name_nobody_can_see_is_none() {
    for unseen in ["\u{200d}", "\u{200d} \u{200d}", " \u{200d} ", "   "] {
        assert_eq!(lounge_words::plain(unseen), "", "{unseen:?}");
    }
    assert_eq!(lounge_words::plain(" Zo\u{eb}  M. "), "Zo\u{eb} M.");
}
