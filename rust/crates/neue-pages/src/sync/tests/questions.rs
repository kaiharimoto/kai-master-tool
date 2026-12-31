//! The question tray on two devices (IMPROVEMENTS 126): what either asked and what either was told is on both.

use super::*;
use neue_core::ai::questions::asking::{self, Ask, Held, Here};
use neue_core::ai::questions::tray::{self, Asker, State, Tray};

const AT: &str = "ai/questions/d1.json";

fn at(device: &Device) -> Tray {
    device.read(AT).map_or_else(|| Tray::of("d1"), |text| tray::read(&text).expect("a tray"))
}

fn asks(device: &Device, claim: &str, now: i64) -> Held {
    let ask = Ask {
        claim: claim.into(),
        why: "It lost twice.".into(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: "It goes last.".into(),
        does: None,
        by: Asker { who: "ai".into(), run: String::new(), task: String::new() },
        outside: Vec::new(),
        unlike: String::new(),
    };
    let held = asking::hold(&at(device), &ask, now);
    if let Held::New(tray, _) | Held::Waits(tray, ..) = &held {
        device.write(AT, &tray::encode(tray).expect("written"));
    }
    held
}

fn says(device: &Device, claim: &str, yes: bool, now: i64) {
    let (tray, id) = (at(device), tray::id(claim, None));
    let print = tray.get(&id).expect("there").print();
    let tray = asking::answer(&tray, &id, &print, yes, "", &Here { now, on: "one", via: "desk" }).expect("taken");
    device.write(AT, &tray::encode(&tray).expect("written"));
}

#[test]
fn a_no_said_on_one_device_holds_on_the_other_whatever_that_asked_meanwhile() {
    let pair = Pair::new();
    asks(&pair.desk, "The Harbour goes", 1);
    asks(&pair.desk, "The Moth stays", 2);
    pair.settle();
    says(&pair.phone, "The Harbour goes", false, 10);
    says(&pair.desk, "The Moth stays", true, 11);
    asks(&pair.desk, "Nobody plays the Well", 12);
    pair.sync(&pair.phone);
    pair.sync(&pair.desk);
    pair.settle();
    for device in [&pair.desk, &pair.phone] {
        let tray = at(device);
        let state = |claim: &str| tray.get(&tray::id(claim, None)).map(neue_core::ai::questions::tray::Question::state);
        assert_eq!(state("The Harbour goes"), Some(State::No));
        assert_eq!(state("The Moth stays"), Some(State::Yes));
        assert_eq!(state("Nobody plays the Well"), Some(State::Open));
        assert!(matches!(asks(device, "the harbour goes!", 20), Held::Answered(State::No, _)));
    }
}
