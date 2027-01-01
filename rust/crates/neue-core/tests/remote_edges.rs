//! The phone remote at its edges, where the lanes' cases do not come: found by trying every small mistake in `ai/remote`
//! (tools/mistakes). All made up.

use neue_core::ai::remote::remote_devices::{self, RemoteDevice};
use neue_core::ai::remote::remote_feed::{self, Ask, ITEM_MOST, RemoteFeed};
use neue_core::ai::remote::remote_mail::{self, Letter};
use neue_core::ai::remote::remote_messages::{Decide, RemoteMessage, approves, shape, words};
use neue_core::sync::sha256::hex_text as hash;
use neue_core::ydk::deck_exports::base64;

fn refused(message: &RemoteMessage) -> Option<String> {
    shape(message, &["study".to_string()])
}

fn answered(yes: bool, id: &str, why: &str, parts: &[&str]) -> RemoteMessage {
    let (deck, id, why, print) = ("d".to_string(), id.to_string(), why.to_string(), "p".to_string());
    let parts = parts.iter().map(ToString::to_string).collect();
    RemoteMessage::Decide(Decide { deck, id, yes, why, print, approval: None, parts })
}

fn decide(yes: bool, id: &str, parts: &[&str]) -> RemoteMessage {
    answered(yes, id, "because", parts)
}

/// The desk and the phone each work these out, and may be of two versions: to the letter, or no yes of one is good at the other.
#[test]
fn a_yes_to_a_question_is_signed_and_said_to_the_letter() {
    let signed = |m: RemoteMessage| approves(&m).expect("signed");
    let (deck, why) = (hash("d"), hash("because"));
    assert_eq!(signed(decide(true, "q1", &[])), ("decide", format!("{deck}/q1/yes/p/{why}")));
    assert_eq!(signed(decide(false, "q1", &[])), ("decide", format!("{deck}/q1/no/p/{why}")));
    let list = hash("q1/a\nq2/b");
    assert_eq!(
        signed(decide(true, "@", &["q1/a", "q2/b"])),
        ("decide", format!("{deck}/@/yes/p/{why}/several:{list}"))
    );
    let says = |yes, asked: &str| words(&decide(yes, "q1", &[]), "Ai", asked);
    assert_eq!(says(true, " Is it so? \n").as_deref(), Some("Say yes to this?\nIs it so?"));
    assert_eq!(says(false, "Is it so?").as_deref(), Some("Say no to this?\nIs it so?"));
    assert_eq!(says(true, &"x".repeat(1_601)), Some(format!("Say yes to this?\n{}", "x".repeat(1_600))));
}

/// What several are named by is joined a line each where it is signed, so that no name holds a line break, nor is empty.
#[test]
fn an_answer_names_each_thing_whole() {
    let names = "an answer to several names each as the phone showed it";
    for bad in ["q1/a\nb", "q\n1/a", "q1/", "q1/ ", " /a", "/a", "q1", "q1/a/b"] {
        assert_eq!(refused(&decide(true, "@", &[bad])).as_deref(), Some(names), "{bad:?}");
    }
    assert_eq!(refused(&decide(true, "@", &["q1/a"; 30])), None);
    assert_eq!(refused(&decide(true, "@", &["q1/a"; 31])).as_deref(), Some(names));
    let shown = "a yes or a no is signed as the phone showed the question";
    assert_eq!(refused(&decide(true, " ", &[])).as_deref(), Some(shown));
    assert_eq!(refused(&answered(true, "q1", &"x".repeat(2_000), &[])), None);
    let long = answered(true, "q1", &"x".repeat(2_001), &[]);
    assert_eq!(refused(&long).as_deref(), Some("your words with an answer are at most 2,000 characters"));
}

/// What a phone is sent of `feed`, no more of each than fits.
fn sent(feed: &str) -> RemoteFeed {
    let feed = remote_feed::decode(feed).expect("a feed");
    remote_feed::decode(&remote_feed::encode(&feed).expect("written")).expect("read")
}

fn ask(n: usize, why: &str) -> String {
    let (name, claim) = ("n".repeat(100), "c".repeat(200));
    let question = format!(r#"{{"id":"q{n}","at":1,"claim":"{claim}","why":"{why}"}}"#);
    let rest = r#""title":"In the guide","change":"in: 3","earlier":["No."]"#;
    format!(r#"{{"deck":"deck-1","deckName":"{name}",{rest},"question":{question}}}"#)
}

/// What is too long to show whole is a glance of itself, and carries nothing that a yes could be signed over.
#[test]
fn what_is_too_long_for_a_phone_has_nothing_to_sign() {
    let long = "x".repeat(ITEM_MOST);
    let question = r#""conversation":"s","id":"t","who":"Ai","title":"Allow it?","print":"p""#;
    let review = r#""conversation":"s","n":"1","who":"Ai","on":"guide","summary":"+1","print":"p""#;
    let there = sent(&format!(
        r#"{{"asks":[{}],"questions":[{{{question},"detail":"{long}"}}],"reviews":[{{{review},"words":"{long}"}}]}}"#,
        ask(1, &long)
    ));
    let glance = Ask {
        deck: "deck-1".into(),
        deck_name: "n".repeat(80),
        question: None,
        change: String::new(),
        earlier: Vec::new(),
        title: "c".repeat(160),
        too_long: true,
        parts: Vec::new(),
        proved: 0,
        over: 0,
        mixed: false,
    };
    assert_eq!(there.asks, [glance]);
    let (q, r) = (&there.questions[0], &there.reviews[0]);
    assert_eq!((q.too_long, q.detail.as_str(), q.print.as_str()), (true, "", ""));
    assert_eq!((r.too_long, r.words.as_str(), r.print.as_str()), (true, "", ""));
    // Where every one of several is too long there is no list to answer, only their number.
    let two = [ask(1, &long), ask(2, &long)].join(",");
    let there = sent(&format!(r#"{{"asks":[{{"deck":"deck-1","deckName":"One","parts":[{two}]}}]}}"#));
    assert_eq!(there.asks.len(), 1);
    assert!(there.asks[0].too_long && there.asks[0].title == "2 things a swarm wrote", "{}", there.asks[0].title);
    // And no more of them than of anything else.
    let many: Vec<String> = (0..remote_feed::MOST + 5).map(|n| ask(n, "")).collect();
    assert_eq!(sent(&format!(r#"{{"asks":[{}]}}"#, many.join(","))).asks.len(), remote_feed::MOST);
}

/// A Start is good to the end of its day; whatever becomes of it, its number is spent.
#[test]
fn a_start_is_good_to_the_end_of_its_day() {
    const DAY: i64 = 24 * 3_600_000;
    let phone = RemoteDevice {
        name: "One".into(),
        fingerprint: "ab".into(),
        approval_key: base64(b"key"),
        paired_at: 0,
        last_seen: 0,
    };
    let come = |text: &str, age: i64| {
        let letter = Letter {
            v: 1,
            phone: "ab".into(),
            seq: 7,
            at: 5 * DAY - age,
            message: text.into(),
            signature: base64(b"signed"),
        };
        let seen = remote_mail::read_seen(None);
        let (letters, phones, profiles) = ([letter], [phone.clone()], ["study".to_string()]);
        let (judged, next) = remote_mail::judge(&letters, &phones, &seen, &profiles, 5 * DAY, &|_, _, _| true);
        assert!(remote_mail::write_seen(&next).expect("written").contains('7'));
        judged[0].came.clone().err()
    };
    let start = r#"{"type":"start","profile":"study","brief":"look","minutes":30}"#;
    assert_eq!(come(start, DAY), None);
    let late = "this Start was signed more than a day ago. Send it again if you still want it";
    assert_eq!(come(start, DAY + 1).as_deref(), Some(late));
    assert_eq!(come(r#"{"type":"stop","conversation":"s1"}"#, DAY + 1), None);
}

/// A phone gives its own name: it is said as one short line, and never as nothing.
#[test]
fn a_phones_own_name_is_one_short_line() {
    assert_eq!(remote_devices::shown(&"n".repeat(41)).chars().filter(|c| *c == 'n').count(), 40);
    assert_eq!((remote_devices::shown(""), remote_devices::shown(" \n ")), ("A phone".into(), "A phone".into()));
    let said = "A phone was paired just now: \u{201c}My phone\u{201d}. If it is not yours, unpair it.";
    assert_eq!(remote_devices::paired("My\nphone"), said);
}
