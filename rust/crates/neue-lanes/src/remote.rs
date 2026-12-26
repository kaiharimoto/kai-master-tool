//! R6.5b's lanes of the phone remote, in the shapes `ParityRemote.kt` wrote Kotlin's answers: `remote-messages`,
//! `remote-mail`, `remote-feed`, `remote-door` and `lounge-auth`.

use crate::sums::hex as sha256;
use neue_core::ai::remote::approval_key_plan;
use neue_core::ai::remote::door_throttle::{self, DoorThrottle, Limits};
use neue_core::ai::remote::remote_approval::{self, Asked, Nonces};
use neue_core::ai::remote::remote_devices::{self, RemoteDevice};
use neue_core::ai::remote::remote_feed::{self, Change, Crew, Question, RemoteFeed, Task};
use neue_core::ai::remote::remote_mail;
use neue_core::ai::remote::remote_messages::{self, RemoteMessage};
use neue_core::ai::remote::remote_notices;
use neue_core::ai::remote::remote_pairing::{self, Outcome};
use neue_core::ai::remote::slots::{Admit, Slots};
use neue_core::ai::swarm::swarm_feed::{self, CampaignCard, DraftStatus, Row, SwarmFeed};
use neue_core::duel::lounge::lounge_auth::{self, Lockouts};
use serde_json::{Value, json};

use crate::course::{field, flag, int, list, long, maybe, size, text, word, words};
use crate::swarm::{each, from_text, held, plain, unasked, whole};

fn hex(bytes: &[u8]) -> String {
    let text: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
    text.concat()
}

fn unhex(text: &str) -> Vec<u8> {
    let byte = |i: usize| u8::from_str_radix(&text[i..i + 2], 16).expect("hex");
    (0..text.len()).step_by(2).map(byte).collect()
}

/// Stands in for the platform's signature: the hash of the key and what is signed.
fn check(key: &[u8], data: &[u8], signature: &[u8]) -> bool {
    sha256(&[key, data].concat()).as_bytes() == signature
}

/// What the platform's secure random gives, made up from a number.
fn bytes(n: i64) -> impl Fn(usize) -> Vec<u8> {
    move |size| (0..size).map(|i| (n * 31 + i64::try_from(i).expect("few") * 7).to_le_bytes()[0]).collect()
}

fn yes(v: &Value) -> bool {
    *v == json!(true)
}

// ---- remote-messages -------------------------------------------------------------------------------------------------

fn message(input: &Value) -> Value {
    let t = text(input, "text");
    let m = remote_messages::decode(t);
    let profiles = ["study".to_string(), "look/only".to_string()];
    let said = m.as_ref().map(|m| {
        let asked: Vec<Option<String>> =
            words(input, "asked").iter().map(|a| remote_messages::words(m, "Ada", a)).collect();
        json!([
            remote_messages::words(m, "Ai", ""),
            asked,
            remote_messages::approves(m),
            remote_messages::ambiguity(m),
            remote_messages::shape(m, &profiles),
        ])
    });
    let written = m.as_ref().map(|m| remote_messages::encode(m).expect("written"));
    json!([written, remote_messages::unreadable(t), said])
}

fn desk(input: &Value) -> Value {
    let mut nonces = Nonces::new(1_000);
    let profiles = ["study".to_string()];
    list(input, "steps")
        .iter()
        .map(|s| {
            let on = word(&s[1]);
            match word(&s[0]).as_str() {
                "issue" => json!(nonces.issue(&on, whole(&s[2]), bytes(whole(&s[3])))),
                "take" => json!(nonces.consume(&on, &word(&s[2]), whole(&s[3]))),
                "gone" => {
                    nonces.forget(&on);
                    json!("")
                }
                "revoked" => {
                    nonces.forget_phone(&on);
                    json!("")
                }
                _ => {
                    let m = remote_messages::decode(&on).expect("a message");
                    let device = word(&s[2]);
                    let asked = Asked { device: &device, public_key: b"key", now: whole(&s[3]), check: &check };
                    json!(remote_messages::refusal(&m, &profiles, &mut nonces, &asked))
                }
            }
        })
        .collect()
}

fn prints() -> Value {
    let q: Question =
        from_text(r#"{"conversation":"chat-1","id":"t1","who":"Ai","title":"Allow it?","detail":"All of it."}"#);
    let c: Change = from_text(
        r#"{"conversation":"chat-1","n":"3","who":"worker t1","on":"playbook:d1","words":"Added a line","summary":"+1"}"#,
    );
    let print = remote_messages::print_question(&q);
    let answer = |reply: &str, print: &str| remote_messages::Answer {
        conversation: "chat-1".to_string(),
        question: "t1".to_string(),
        reply: reply.to_string(),
        approval: None,
        print: print.to_string(),
    };
    let shown = |reply, print| remote_messages::not_as_shown(&answer(reply, print), &q);
    json!([
        print,
        remote_messages::print_change(&c),
        remote_messages::print_change(&Change { outside: true, ..c.clone() }),
        shown(remote_messages::YES, &print),
        shown(remote_messages::YES, "x"),
        shown(remote_messages::NO, ""),
    ])
}

fn devices_text(xs: &[RemoteDevice]) -> String {
    remote_devices::write(xs).expect("written")
}

fn message_words() -> Value {
    let mut out: Vec<String> = vec![
        remote_messages::UNKNOWN_KIND.to_string(),
        remote_devices::PATH.to_string(),
        remote_approval::connection("ph", 7),
    ];
    let sets = [
        remote_messages::REPLIES,
        remote_messages::SCHEDULE_OPS,
        remote_messages::SWARM_TO,
        remote_messages::STEER_MARKS,
        remote_messages::CLASS_OPS,
        remote_messages::CAMPAIGN_OPS,
    ];
    out.extend(sets.iter().flat_map(|s| s.iter().map(ToString::to_string)));
    json!(out)
}

fn remote_messages_values() -> Value {
    json!([
        [remote_messages::ASSUME, remote_messages::INSIDE_ONLY],
        [remote_messages::SWARM_BATCH, remote_messages::MOST, remote_devices::MOST, remote_approval::MOST],
        [remote_approval::TTL_MS, remote_approval::SKEW_MS],
    ])
}

/// `remote-messages`: what a phone may send, what it signs, and what the desk checks.
pub fn remote_messages(input: &Value) -> Value {
    match text(input, "op") {
        "message" => message(input),
        "desk" => desk(input),
        "deck" => {
            let m = remote_messages::decode(r#"{"type":"start","profile":"study","brief":"x","deck":"d1"}"#);
            let Some(RemoteMessage::Start(m)) = m else { panic!("a start") };
            json!(remote_messages::deck_refusal(&m, text(input, "open")))
        }
        "prints" => prints(),
        "signed" => {
            let p = words(input, "parts");
            let signed = remote_approval::signed(&p[0], &p[1], &p[2], long(input, "at"));
            json!(signed.map_or_else(|_| "no".to_string(), |b| String::from_utf8(b).expect("text")))
        }
        "devices" => json!(devices_text(&remote_devices::read(maybe(input, "text")))),
        "pin" => {
            let xs: Vec<RemoteDevice> = each(input, "list");
            let d = &each::<RemoteDevice>(input, "one")[0];
            let pinned = remote_devices::pin(&xs, d).map(|p| devices_text(&p));
            let left = devices_text(&remote_devices::revoke(&xs, &d.fingerprint));
            json!([pinned, left, remote_devices::of(&xs, &d.fingerprint).map(|d| d.name.as_str())])
        }
        "log-line" => {
            let d = maybe(input, "name").map(|name| RemoteDevice {
                name: name.to_string(),
                fingerprint: String::new(),
                approval_key: String::new(),
                paired_at: 0,
                last_seen: 0,
            });
            json!(remote_devices::log_line(d.as_ref(), flag(input, "ok"), text(input, "why")))
        }
        "words" => message_words(),
        "values" => remote_messages_values(),
        op => unasked(op),
    }
}

// ---- remote-mail -----------------------------------------------------------------------------------------------------

fn judge(input: &Value) -> Value {
    let letters: Vec<remote_mail::Letter> = each(input, "letters");
    let seen = remote_mail::read_seen(maybe(input, "seen"));
    let profiles = ["study".to_string()];
    let paired: Vec<RemoteDevice> = each(input, "devices");
    let (judged, next) = remote_mail::judge(&letters, &paired, &seen, &profiles, long(input, "now"), &check);
    let judged = judged.iter().map(|j| {
        let message = j.came.as_ref().ok().map(|m| remote_messages::encode(m).expect("written"));
        json!([j.letter.phone, j.letter.seq, message, j.came.as_ref().err()])
    });
    json!([judged.collect::<Vec<_>>(), remote_mail::write_seen(&next).expect("written")])
}

fn remote_mail_values() -> Value {
    json!([remote_mail::MAX_AGE_MS, remote_mail::MOST, remote_mail::HOUR_MS])
}

/// `remote-mail`: a phone's letters through sync.
pub fn remote_mail(input: &Value) -> Value {
    match text(input, "op") {
        "paths" => {
            let p = text(input, "phone");
            json!([remote_mail::folder(p), remote_mail::path(p, 7), remote_mail::replies(p)])
        }
        "stands" => {
            json!(remote_mail::feed_stands(maybe(input, "was"), text(input, "next"), long(input, "now")))
        }
        "rests" => {
            json!(remote_mail::feed_rests(maybe(input, "was"), text(input, "next"), long(input, "now")))
        }
        "to-read" => json!(remote_mail::to_read(&words(input, "names"), long(input, "after"))),
        "letter" => {
            json!(remote_mail::read(maybe(input, "text")).map(|l| remote_mail::write(&l).expect("written")))
        }
        "sealed" => json!(
            remote_mail::read_sealed(maybe(input, "text")).map(|s| remote_mail::write_sealed(&s).expect("written"))
        ),
        "bytes" => {
            let text = |b: Vec<u8>| String::from_utf8(b).expect("text");
            json!([
                text(remote_mail::sealed_bytes("mail/desk/feed.json", "p\u{e9}")),
                text(remote_mail::signed("ab", -3, 5, "m\nn")),
                remote_mail::FEED,
                remote_mail::SEEN,
                remote_mail::SEQ,
                remote_mail::LETTER_BYTES.to_string(),
            ])
        }
        "replies" => {
            let read = remote_mail::read_replies(maybe(input, "text"));
            json!(remote_mail::write_replies(&read).expect("written"))
        }
        "seen" => {
            json!(remote_mail::write_seen(&remote_mail::read_seen(maybe(input, "text"))).expect("written"))
        }
        "judge" => judge(input),
        "values" => remote_mail_values(),
        op => unasked(op),
    }
}

// ---- remote-feed -----------------------------------------------------------------------------------------------------

fn large(input: &Value) -> Value {
    let crew = |i: usize| Crew {
        conversation: format!("chat-{i}"),
        title: "T".to_string(),
        tasks: vec![from_text::<Task>(r#"{"id":"t1","role":"scout","state":"done"}"#)],
        over: false,
        limit: "l".repeat(size(input, "limit")),
    };
    let f = RemoteFeed { crews: (0..size(input, "crews")).map(crew).collect(), ..RemoteFeed::default() };
    json!(held(&remote_feed::encode(&f).expect("written")))
}

fn swarm_large(input: &Value) -> Value {
    let row: Row = from_text(text(input, "row"));
    let card = |i: i32| CampaignCard {
        id: format!("c{i}"),
        ..from_text(r#"{"id":"c","name":"n","deck":"d","state":"running"}"#)
    };
    let f = SwarmFeed {
        at: 1,
        campaigns: (0..11).map(card).collect(),
        journal: (0..int(input, "rows"))
            .map(|i| Row { n: (i * 7) % 71, why: "w".repeat(size(input, "why")), ..row.clone() })
            .collect(),
        drafts: (0..int(input, "drafts"))
            .map(|i| DraftStatus {
                draft: format!("u{i}"),
                ..from_text(r#"{"campaign":"c1","draft":"u","title":"t","outcome":"held"}"#)
            })
            .collect(),
        ..SwarmFeed::default()
    };
    json!(held(&swarm_feed::encode(&f).expect("written")))
}

fn swarm(input: &Value) -> Value {
    let f = swarm_feed::decode(maybe(input, "text"));
    let f = f.as_ref();
    json!([
        f.map(|f| swarm_feed::encode(f).expect("written")),
        f.map(|f| f.campaigns.iter().map(swarm_feed::print_campaign).collect::<Vec<_>>()),
        f.map(|f| f.classes.iter().map(swarm_feed::print_class).collect::<Vec<_>>()),
        f.map(|f| f.journal.iter().map(swarm_feed::print_row).collect::<Vec<_>>()),
        f.map(|f| swarm_feed::batch_print(&f.journal)),
    ])
}

fn remote_feed_values() -> Value {
    json!([
        [remote_feed::MOST, remote_feed::ITEM_MOST, remote_feed::BYTES_MOST],
        [
            swarm_feed::MOST_ROWS,
            swarm_feed::MOST_DRAFTS,
            swarm_feed::BYTES_MOST,
            swarm_feed::REASON_CHARS,
            swarm_feed::PAGE,
            swarm_feed::PAGES
        ],
    ])
}

/// `remote-feed`: what a phone is shown.
pub fn remote_feed(input: &Value) -> Value {
    match text(input, "op") {
        "feed" => {
            let f = remote_feed::decode(text(input, "text"));
            let written = f.as_ref().map(|f| remote_feed::encode(f).expect("written"));
            json!([written, f.as_ref().map(|f| plain(&f.clipped(1))), remote_notices::going(f.as_ref())])
        }
        "large" => large(input),
        "swarm" => swarm(input),
        "swarm-large" => swarm_large(input),
        "wide" => {
            let t = format!(
                r#"{{"crews":[{{"conversation":"c","title":"T","tasks":[]}}],"profiles":[{{"name":"{}","minutes":30}}]}}"#,
                "n".repeat(size(input, "name"))
            );
            json!(held(&remote_feed::encode(&from_text(&t)).expect("written")))
        }
        "wide-swarm" => {
            let t = format!(
                r#"{{"at":1,"drafts":[{{"campaign":"c1","draft":"u1","title":"t","outcome":"held"}}],"orders":["{}"]}}"#,
                "n".repeat(size(input, "name"))
            );
            json!(held(&swarm_feed::encode(&from_text(&t)).expect("written")))
        }
        "pages" => {
            let row: Row = from_text(text(input, "row"));
            let rows: Vec<Row> = (0..int(input, "rows")).map(|n| Row { n, ..row.clone() }).collect();
            let pages = swarm_feed::pages(&rows);
            let each =
                pages.iter().map(|p| json!([p.len(), p[0].n, held(&swarm_feed::encode_page(p).expect("written"))]));
            json!([pages.len(), each.collect::<Vec<_>>()])
        }
        "page" => {
            let rows = swarm_feed::decode_page(maybe(input, "text"));
            json!(swarm_feed::encode_page(&rows).expect("written"))
        }
        "page-path" => json!(swarm_feed::page_path(text(input, "id"), 2)),
        "notices" => {
            let before = maybe(input, "before").map(|t| remote_feed::decode(t).expect("a feed"));
            let after = remote_feed::decode(text(input, "after")).expect("a feed");
            let said = remote_notices::between(before.as_ref(), &after);
            let said: Vec<Value> = said.iter().map(|n| json!([n.key, n.title, n.line])).collect();
            json!([said, remote_notices::going(before.as_ref())])
        }
        "values" => remote_feed_values(),
        op => unasked(op),
    }
}

// ---- remote-door -----------------------------------------------------------------------------------------------------

fn throttle(input: &Value) -> Value {
    let l: Vec<usize> = list(input, "limits").iter().map(|n| usize::try_from(whole(n)).expect("a size")).collect();
    let limits = match l[..] {
        [per_address, total, open, open_per_address] => Limits { per_address, total, open, open_per_address },
        _ => Limits::default(),
    };
    let mut d = DoorThrottle::new(limits);
    let mut one = |s: &Value| {
        let (who, now) = (word(&s[0]), whole(&s[1]));
        if now < 0 {
            d.release(&who);
            json!("")
        } else {
            json!(d.admit(&who, now))
        }
    };
    list(input, "steps").iter().map(&mut one).collect()
}

fn slots(input: &Value) -> Value {
    let mut s: Slots<String> = Slots::new(size(input, "most"), size(input, "each"));
    let mut one = |x: &Value| {
        let c = word(&x[1]);
        match word(&x[0]).as_str() {
            "in" => match s.admit(c, &word(&x[2])) {
                Admit::In(evicted) => json!(["in", evicted, s.size()]),
                Admit::Refused => json!(["no", null, s.size()]),
            },
            "proved" => {
                s.prove(&c);
                json!([s.is_proved(&c), s.size()])
            }
            _ => {
                s.ended(&c);
                json!([s.is_proved(&c), s.size()])
            }
        }
    };
    list(input, "steps").iter().map(&mut one).collect()
}

fn window(input: &Value) -> Value {
    let mut w = remote_pairing::open(1_000, bytes(3)).expect("a window");
    let known = ["b".repeat(64)];
    let told = |o: Outcome| match o {
        Outcome::Paired(print) => json!(["paired", print]),
        Outcome::Refused { why, closed } => json!([why, closed]),
    };
    let mut one = |x: &Value| {
        let now = whole(&x[1]);
        match word(&x[0]).as_str() {
            "try" => {
                let print = word(&x[2]);
                let secret = if yes(&x[3]) { w.secret.clone() } else { bytes(4)(16) };
                let proof = remote_pairing::proof(&secret, &print);
                told(remote_pairing::attempt(Some(&mut w), now, &print, &proof, &known))
            }
            "short" => told(remote_pairing::attempt(Some(&mut w), now, &"a".repeat(64), &[1, 2], &[])),
            "fail" => {
                w.fail();
                json!([w.failures, w.closed])
            }
            _ => json!([w.open(now), w.seconds_left(now), w.failures, w.used, w.closed]),
        }
    };
    list(input, "steps").iter().map(&mut one).collect()
}

fn remote_door_values() -> Value {
    json!([
        [approval_key_plan::NO_LOCK, approval_key_plan::INVALIDATED, approval_key_plan::UNREADABLE],
        approval_key_plan::VALIDITY_SECONDS,
        door_throttle::MINUTE,
        door_throttle::PATH,
        remote_pairing::WINDOW_MS,
        [remote_pairing::SECRET_BYTES, remote_pairing::MOST],
        remote_pairing::MOST_FAILURES,
    ])
}

/// `remote-door`: a phone's pairing, and its places at the desk.
pub fn remote_door(input: &Value) -> Value {
    match text(input, "op") {
        "throttle" => throttle(input),
        "slots" => slots(input),
        "url" => json!(door_throttle::url(text(input, "address"))),
        "window" => window(input),
        "no-window" => match remote_pairing::attempt(None, 5, &"a1".repeat(32), &[], &[]) {
            Outcome::Refused { why, closed } => json!([why, closed]),
            Outcome::Paired(_) => panic!("paired with no window"),
        },
        "code" => json!(remote_pairing::read(text(input, "text")).map(|c| json!([
            c.address,
            c.port,
            hex(&c.secret),
            c.desk_fingerprint
        ]))),
        "qr" => {
            let print = "A1".repeat(32);
            json!([
                remote_pairing::qr("192.168.0.9", 4711, &bytes(3)(16), &print),
                hex(&remote_pairing::proof(&bytes(3)(16), &print)),
            ])
        }
        "request" => {
            json!(remote_pairing::request(text(input, "text")).map(|r| remote_pairing::encode(&r).expect("written")))
        }
        "open" => match remote_pairing::open(5, |_| bytes(3)(size(input, "bytes"))) {
            Ok(w) => json!([hex(&w.secret), w.opened_at, w.until]),
            Err(why) => json!(["no", why]),
        },
        "plan" => {
            let (api, lock, bio) = (int(input, "api"), field(input, "lock").as_bool(), field(input, "bio").as_bool());
            let (plan, why) = approval_key_plan::read(api, || lock, || bio);
            let of = approval_key_plan::of(api, lock.unwrap_or(false), bio.unwrap_or(false));
            json!([plan.name(), why, of.name()])
        }
        "values" => remote_door_values(),
        op => unasked(op),
    }
}

// ---- lounge-auth -----------------------------------------------------------------------------------------------------

fn lockouts(input: &Value) -> Value {
    let l: Vec<i64> = list(input, "limits").iter().map(whole).collect();
    let mut locked = match l[..] {
        [free, first, most, cap] => {
            Lockouts::new(i32::try_from(free).expect("an Int"), first, most, usize::try_from(cap).expect("a size"))
        }
        _ => Lockouts::default(),
    };
    let mut one = |s: &Value| {
        let (who, now) = (word(&s[1]), whole(&s[2]));
        match word(&s[0]).as_str() {
            "wrong" => {
                let x = locked.failed(&who, now);
                json!([x.failures, x.until, locked.size(), x.waiting(x.until), x.waiting(x.until - 1)])
            }
            "right" => {
                locked.passed(&who);
                json!([locked.size()])
            }
            _ => json!([locked.wait_ms(&who, now)]),
        }
    };
    list(input, "steps").iter().map(&mut one).collect()
}

fn lounge_auth_values() -> Value {
    json!([
        lounge_auth::MIN_LENGTH,
        lounge_auth::ITERATIONS,
        [
            i64::from(lounge_auth::FREE),
            lounge_auth::FIRST_WAIT_MS,
            lounge_auth::MAX_WAIT_MS,
            i64::try_from(lounge_auth::CAP).expect("small")
        ],
    ])
}

/// `lounge-auth`: the Lounge's passcode, and who is made to wait.
pub fn lounge_auth(input: &Value) -> Value {
    match text(input, "op") {
        "hash" => {
            let n = u32::try_from(int(input, "n")).expect("a count");
            json!(lounge_auth::hash(text(input, "code"), &unhex(text(input, "salt")), n))
        }
        "verify" => json!(lounge_auth::verify(text(input, "code"), text(input, "stored"))),
        "hmac" => {
            json!(hex(&lounge_auth::hmac_sha256(&unhex(text(input, "key")), &unhex(text(input, "message")))))
        }
        "pbkdf2" => json!(hex(&lounge_auth::pbkdf2(b"password", b"salt", 2, size(input, "length")))),
        "lockouts" => lockouts(input),
        "values" => lounge_auth_values(),
        op => unasked(op),
    }
}
