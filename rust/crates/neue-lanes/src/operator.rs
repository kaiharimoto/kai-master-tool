//! R6.8a's lanes of what is said between Ai, Claude at the desk and kai, and what is written down of it, in the shapes
//! `ParityOperator.kt` wrote Kotlin's answers: `operator-inbox`, `operator-lock`, `operator-channel`, `operator-log`,
//! `operator-keep`, `operator-decisions`, `operator-digest` and `operator-measures`.

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::ai::chat::{ChatTurn, ToolResult, ToolUse};
use neue_core::ai::crew::crew_fold::{self, CrewSnapshot};
use neue_core::ai::crew::unwatched::Unwatched;
use neue_core::ai::crew::{crew_log, crew_review};
use neue_core::ai::evidence::ledger;
use neue_core::ai::exam::author_exam;
use neue_core::ai::feedback;
use neue_core::ai::operator::operator_evidence::{self, OperatorEvidence};
use neue_core::ai::proposals::proposals::Proposal;
use neue_core::ai::swarm::campaign::RUNNING;
use neue_core::ai::swarm::failover::for_review;
use neue_core::ai::swarm::keep::{draft, keep_journal};
use neue_core::ai::trace::run_trace;
use neue_core::crash::crash_entry::crash_journal;
use neue_core::json::{Element, Object};
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::operator::claude_channel::{self, ChannelAsk, ChannelVerdict};
use neue_core::operator::decision_log::{self, DecidedWho, Decision, SettingChange};
use neue_core::operator::operator_digest::{self, DigestCrew, DigestInput, Marks};
use neue_core::operator::operator_inbox::{self, InboxFiles, InboxMessage, Judged, OperatorInbox};
use neue_core::operator::operator_keep::{self, Verdict};
use neue_core::operator::operator_lock::{self, OperatorBecause, OperatorDeliveries, Reach, Reads, Refusal};
use neue_core::operator::operator_log::{self, OperatorAlive, OperatorCall, OperatorRefusal, RefusalTally};
use neue_core::operator::operator_requests::{Answered, OperatorRequests};
use neue_core::operator::paired_measures::{self, MeasuredDeck, MeasuresInput};
use neue_core::operator::run_hours::{RunHours, Span};
use neue_core::operator::{operator_codes, operator_requests, operator_tools, run_hours, runs_brief};
use neue_core::stored::generated::TestGame;
use neue_parity::double_bits;
use serde_json::{Value, json};

use crate::course::{flag, int, list, long, maybe, size, text, word, words};
use crate::operator_desk::{held, object, whole};

const LENIENT: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };
const DAY: i64 = 24 * 3_600_000;

fn unasked(op: &str) -> ! {
    panic!("no such question: {op}")
}

fn read<T: Typed>(t: &str) -> Option<T> {
    kotlinx::decode(t, &LENIENT).ok()
}

fn written<T: Typed>(x: &T) -> String {
    kotlinx::encode(x, &LENIENT).expect("a text")
}

fn number(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("no whole number: {v}"))
}

fn truth(v: &Value) -> bool {
    v.as_bool().expect("a flag")
}

fn all(v: &Value) -> Vec<String> {
    v.as_array().expect("a list").iter().map(word).collect()
}

/// A list handed over as the one item of another, as the exporter's `list` writes one.
fn inner<'a>(input: &'a Value, key: &str) -> &'a [Value] {
    list(input, key)[0].as_array().expect("a list")
}

// ---- the desk, a step at a time --------------------------------------------------------------------------------------

/// The inbox's files, as they are on a disk that may be full.
struct Disk {
    lines: Vec<String>,
    store: Option<String>,
    appends: bool,
    saves: bool,
    failed: Vec<String>,
}

#[derive(Clone)]
struct Files(Rc<RefCell<Disk>>);

impl InboxFiles for Files {
    fn append(&mut self, line: &str) -> Result<(), String> {
        let mut disk = self.0.borrow_mut();
        if !disk.appends {
            return Err("IllegalStateException".to_string());
        }
        disk.lines.push(line.to_string());
        Ok(())
    }

    fn save_ai(&mut self, text: &str) -> Result<(), String> {
        let mut disk = self.0.borrow_mut();
        if !disk.saves {
            return Err("IllegalStateException".to_string());
        }
        disk.store = Some(text.to_string());
        Ok(())
    }

    fn failed(&mut self, words: &str) {
        self.0.borrow_mut().failed.push(words.to_string());
    }
}

struct Desk {
    whole: bool,
    now: i64,
    disk: Files,
    inbox: OperatorInbox<Files>,
    delivered: OperatorDeliveries,
    delivered_file: Option<String>,
    because: OperatorBecause,
    cursor: i64,
    calls: Vec<OperatorCall>,
}

fn thrown() -> Value {
    json!({ "throws": "IllegalArgumentException" })
}

fn first_half(line: &str) -> String {
    let units: Vec<u16> = line.encode_utf16().collect();
    String::from_utf16_lossy(&units[..units.len() / 2])
}

impl Desk {
    fn new(whole: bool) -> Self {
        let disk = Disk { lines: Vec::new(), store: None, appends: true, saves: true, failed: Vec::new() };
        let disk = Files(Rc::new(RefCell::new(disk)));
        Self {
            whole,
            now: 0,
            inbox: OperatorInbox::new(disk.clone()),
            disk,
            delivered: OperatorDeliveries::default(),
            delivered_file: None,
            because: OperatorBecause::default(),
            cursor: 0,
            calls: Vec::new(),
        }
    }

    fn messages(&self, ms: &[InboxMessage]) -> Value {
        if self.whole {
            json!(ms.iter().map(operator_inbox::line).collect::<Vec<_>>())
        } else {
            json!(ms.iter().map(|m| m.id.to_string()).collect::<Vec<_>>().join(","))
        }
    }

    fn message(&self, m: Option<&InboxMessage>) -> Value {
        json!(m.map(|m| if self.whole { operator_inbox::line(m) } else { format!("{} {}", m.id, m.kind) }))
    }

    fn verdict(&self, v: &ChannelVerdict) -> Value {
        let why = if self.whole { v.why.clone() } else { held(&v.why) };
        json!([v.ok, v.hop, v.code, why, v.notify, v.about, v.pause])
    }

    fn refusal(&self, r: Option<&Refusal>) -> Value {
        json!(r.map(|r| {
            let said = r.said();
            if self.whole {
                return said;
            }
            let units: Vec<u16> = said.encode_utf16().take(70).collect();
            format!("{} | {}", String::from_utf16_lossy(&units).replace('\n', " "), held(&said))
        }))
    }

    fn read(&mut self, ms: &[InboxMessage]) {
        self.because.read(&ms.iter().map(|m| m.id).collect::<Vec<_>>());
        let ai: Vec<InboxMessage> = ms.iter().filter(|m| m.is_ai()).cloned().collect();
        let read = self.delivered.read(&ai, self.now);
        let let_go = self.delivered.retain(&self.inbox.from_ai(self.now));
        if read || let_go {
            self.delivered_file = Some(OperatorDeliveries::encode(self.delivered.all()));
        }
    }

    fn refused(&mut self, reach: Reach) -> Option<Refusal> {
        operator_lock::refusal(reach, &self.inbox.from_ai(self.now), self.delivered.all(), self.now)
    }

    fn restart(&mut self, which: &str) -> Value {
        {
            let mut disk = self.disk.0.borrow_mut();
            if which.contains("inbox") {
                for line in disk.lines.iter_mut().step_by(2) {
                    *line = first_half(line);
                }
            }
            if which.contains("channel") {
                disk.store = disk.store.as_ref().map(|s| s[..s.len() - 1].to_string());
            }
            if which.contains("missing") {
                disk.store = None;
            }
        }
        if which.contains("delivered") {
            self.delivered_file = Some("{\"1@".to_string());
        }
        if which.contains("missing") {
            self.delivered_file = None;
        }
        let (lines, store) = (self.disk.0.borrow().lines.join("\n"), self.disk.0.borrow().store.clone());
        self.inbox = OperatorInbox::new(self.disk.clone());
        self.inbox.restore(&lines, store.as_deref(), self.now);
        let ai = self.inbox.from_ai(self.now);
        let read = OperatorDeliveries::decode(self.delivered_file.as_deref(), &ai);
        let whole = read.is_some();
        self.delivered = OperatorDeliveries::new(read.unwrap_or_default());
        self.because = OperatorBecause::default();
        json!([whole, self.inbox.last(), self.messages(&self.inbox.after(0, 9_999))])
    }

    /// An inbox begun on these two files, and what it holds of Ai's.
    fn begun(&mut self, lines: &str, store: &str) -> Vec<InboxMessage> {
        {
            let mut disk = self.disk.0.borrow_mut();
            disk.lines = lines.split('\n').map(ToString::to_string).collect();
            disk.store = Some(store.to_string());
        }
        self.inbox = OperatorInbox::new(self.disk.clone());
        self.inbox.restore(lines, Some(store), self.now);
        self.inbox.from_ai(self.now)
    }

    fn call(&mut self, tool: &str, input: &Object) -> Value {
        let content = |key: &str| input.get(key).and_then(Element::content);
        let reach = operator_lock::reach_of(tool, input);
        let reads = operator_lock::read_targets(tool, content("id"), content("path"));
        let messages = self.inbox.from_ai(self.now);
        let before = self.delivered.all().clone();
        let stopped = operator_lock::refusal(reach, &messages, &before, self.now).map(|r| {
            let unread = operator_lock::unread(&messages, &before);
            let given = operator_lock::hand_over(&unread, operator_lock::HANDOVER_CHARS);
            if given.is_empty() {
                return r;
            }
            self.read(given);
            let after = self.refused(reach);
            operator_lock::handed_over(after.as_ref(), given, unread.len() - given.len())
        });
        let because = if stopped.is_none() && operator_lock::acts(reach) { self.because.take() } else { Vec::new() };
        self.calls.push(OperatorCall {
            ok: stopped.is_none(),
            code: stopped.as_ref().map(|r| r.code.to_string()).unwrap_or_default(),
            because,
            reads,
            reach: reach.name().to_string(),
            ..OperatorCall::new(self.now, "here", "127.0.0.1", tool)
        });
        json!([reach.name(), self.refusal(stopped.as_ref()), self.calls.last().map(operator_log::line)])
    }

    fn post_ai(&mut self, a: &[Value]) -> Value {
        let draft: InboxMessage = read(a[0].as_str().expect("a draft")).expect("a message");
        let asked = ask(&a[1]);
        match self.inbox.post_ai(draft, |kept, now| claude_channel::judge(&asked, kept, now), self.now) {
            Ok(Judged::Sent(m)) => json!({ "ok": ["sent", self.message(Some(&m))] }),
            Ok(Judged::Refused(v, notice)) => {
                json!({ "ok": ["refused", self.verdict(&v), self.message(notice.as_ref())] })
            }
            Err(_) => thrown(),
        }
    }

    fn take(&mut self, step: &[Value]) -> Value {
        let (what, a) = (step[0].as_str().expect("a move"), &step[2..]);
        self.now = number(&step[1]);
        let now = self.now;
        let said = |i: usize| a[i].as_str().expect("text");
        let n = |i: usize| usize::try_from(number(&a[i])).expect("a count");
        match what {
            "app" => match self.inbox.post(said(0), said(1), &all(&a[2]), said(3), now) {
                Ok(m) => json!({ "ok": self.message(m.as_ref()) }),
                Err(_) => thrown(),
            },
            "apps" => {
                let mut post = |i: usize| {
                    self.inbox.post(operator_inbox::TASK_ENDED, &format!("end {i}"), &[], "app", now).expect("a kind")
                };
                json!((0..n(0)).filter(|i| post(*i).is_some()).count())
            }
            "ai" => self.post_ai(a),
            "turn" => {
                let m = self.inbox.hold_turn(said(0), number(&a[1]), &all(&a[2]), now);
                self.message(Some(&m))
            }
            "end" => {
                let m = self.inbox.end_turn(said(0), number(&a[1]), said(2), a.get(3).map_or(0, number), now);
                self.message(Some(&m))
            }
            "read" => {
                let ms = self.inbox.after(self.cursor, n(0));
                self.read(&ms);
                self.cursor = ms.last().map_or(self.cursor, |m| m.id);
                json!([self.messages(&ms), self.delivered.all().len()])
            }
            "look" => {
                let (cursor, limit) = (number(&a[0]), n(1));
                let look = self.inbox.look(cursor, limit).map(|ms| self.messages(&ms));
                json!([look, self.messages(&self.inbox.after(cursor, limit))])
            }
            "after" => json!([
                self.messages(&self.inbox.after(number(&a[0]), n(1))),
                self.inbox.missed(number(&a[0])),
                self.inbox.last()
            ]),
            "kept" => {
                let (every, ai) = (self.inbox.everything(now), self.inbox.from_ai(now));
                json!([self.messages(&every), self.messages(&ai)])
            }
            "words" => json!(self.inbox.everything(now).iter().map(operator_inbox::words).collect::<Vec<_>>()),
            "call" => self.call(said(0), &object(said(1))),
            "keep" => {
                let ai = self.inbox.from_ai(now);
                let refused = operator_lock::keep_needs_read(&all(&a[0]), &ai, self.delivered.all(), &self.calls);
                self.refusal(refused.as_ref())
            }
            "filled" => {
                let one = |id: i64| InboxMessage {
                    from: "ai:c1/root".to_string(),
                    ..InboxMessage::new(id, now, operator_inbox::AI_DONE, "x")
                };
                let ms: Vec<InboxMessage> = (1..=number(&a[0])).map(one).collect();
                let all = self.begun("", &operator_inbox::encode_ai(&ms));
                json!([all.len(), all.first().map(|m| m.id), self.inbox.last()])
            }
            "stored" => {
                let all = self.begun(said(0), said(1));
                json!([self.messages(&all), self.inbox.last()])
            }
            "failing" => {
                let mut disk = self.disk.0.borrow_mut();
                (disk.appends, disk.saves) = (truth(&a[0]), truth(&a[1]));
                Value::Null
            }
            "restart" => self.restart(said(0)),
            op => unasked(op),
        }
    }

    fn holding(&mut self) -> Value {
        let who = [Reach::Changing, Reach::Unattended, Reach::Always].map(|r| {
            let refused = self.refused(r);
            self.refusal(refused.as_ref())
        });
        json!([who, self.inbox.last(), self.disk.0.borrow().failed.len()])
    }

    fn end(&self) -> Value {
        let disk = self.disk.0.borrow();
        let delivered = self.delivered_file.as_ref().and_then(|f| {
            let read = read::<kotlinx::Map<String, i64>>(f)?.0;
            Some(read.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>())
        });
        json!([held(&disk.lines.join("\n")), disk.store.as_deref().map(held), delivered, disk.failed])
    }
}

fn ask(a: &Value) -> ChannelAsk {
    ChannelAsk {
        claude_turns: i32::try_from(number(&a[2])).expect("an Int"),
        changes: number(&a[3]),
        spent_today: number(&a[4]),
        spent_before: number(&a[5]),
        spend_known: truth(&a[6]),
        ..ChannelAsk::new(a[0].as_str().expect("a source"), a[1].as_str().expect("a thread"))
    }
}

fn run(input: &Value) -> Value {
    let mut desk = Desk::new(flag(input, "whole"));
    let mut out: Vec<Value> = Vec::new();
    for m in list(input, "moves") {
        let given = desk.take(m.as_array().expect("a move"));
        out.push(json!([given, desk.holding()]));
    }
    out.push(desk.end());
    json!(out)
}

// ---- operator-inbox --------------------------------------------------------------------------------------------------

/// `operator-inbox`.
pub fn operator_inbox(input: &Value) -> Value {
    match text(input, "op") {
        "fixed" => json!([
            operator_inbox::CREW_ENDED,
            operator_inbox::TASK_ENDED,
            operator_inbox::QUESTION,
            operator_inbox::CRASH,
            operator_inbox::UPDATE,
            operator_inbox::NOTICE,
            operator_inbox::CAMPAIGN,
            operator_inbox::GOAL,
            operator_inbox::AI_DONE,
            operator_inbox::AI_STUCK,
            operator_inbox::AI_DECISION,
            operator_inbox::AI_DISAGREE,
            operator_inbox::AI_FINDING,
            operator_inbox::AI_REPLY,
            operator_inbox::AI_TURN,
            operator_inbox::TURN_WORDS,
            operator_inbox::AI_TURN_END,
            operator_inbox::AI_FROM,
            operator_inbox::KEEP,
            operator_inbox::FILE,
            operator_inbox::AI_FILE,
            operator_inbox::AI_KEEP,
            operator_inbox::AI_MS,
            operator_inbox::TAINT_KEEP,
            operator_inbox::FILE_LIMIT,
            operator_inbox::WORDS,
            operator_inbox::SAME_MS,
            operator_inbox::HOUR_MS,
            operator_inbox::PER_HOUR,
            operator_inbox::WAIT_TUNNEL_MS,
            operator_inbox::WAIT_HERE_MS,
            operator_inbox::APP_KINDS,
            operator_inbox::AI_KINDS,
            operator_inbox::CODE_KINDS,
            operator_inbox::READERS,
            operator_inbox::READER,
            operator_inbox::WAITS,
            operator_tools::STATUS,
            operator_tools::FILES,
            operator_tools::READ,
            operator_tools::LOG,
            operator_tools::RUNS,
            operator_tools::SCREENSHOT,
            operator_tools::PREFS,
            operator_tools::CRASHES,
            operator_tools::GUIDE,
            operator_tools::INBOX,
            operator_tools::WAIT,
            operator_tools::HELLO,
            operator_tools::TREE,
            operator_tools::DECISIONS,
            operator_tools::DIGEST,
            operator_tools::MEASURES,
            operator_tools::FEEDBACK,
            operator_tools::ACTION,
            operator_tools::AI_TOOL,
            operator_tools::SET_PREFS,
            operator_tools::CREW,
            operator_tools::NOTE,
            operator_tools::UPDATE,
            operator_tools::RESTART,
            operator_tools::AI_SAY,
            operator_tools::LAB,
            operator_tools::CAMPAIGN,
            operator_tools::GOAL
        ]),
        "filled" => Desk::new(false).take(&[json!("filled"), input["at"].clone(), input["n"].clone()]),
        "run" => run(input),
        "message" => json!(read::<InboxMessage>(text(input, "text")).map(|m| json!([
            operator_inbox::line(&m),
            operator_inbox::words(&m),
            m.is_ai(),
            m.source(),
            operator_inbox::from_ai(&m),
            operator_lock::targets(&m),
            operator_lock::light(&m),
            operator_lock::key(&m)
        ]))),
        "store" => json!(operator_inbox::encode_ai(&operator_inbox::decode_ai(maybe(input, "text")))),
        "readers" => {
            json!(operator_inbox::write_readers(&operator_inbox::read_readers(maybe(input, "text"))))
        }
        "named" => json!([operator_inbox::kinds(), operator_inbox::turn_key("c1", 5)]),
        op => unasked(op),
    }
}

// ---- operator-lock ---------------------------------------------------------------------------------------------------

fn reads(v: &[Value]) -> Reads {
    v.iter().map(|r| (word(&r[0]), number(&r[1]))).collect()
}

/// Twenty messages of each of two, each longer than the one before.
fn growing() -> Vec<InboxMessage> {
    const KEPT: &str = r#"[{"id":8,"at":1765000000001,"kind":"ai_finding","words":"two\nlines","about":["crew:c1"," "],"from":"ai:c1/t1","taint":["web_fetch https://a.example","web_fetch https://a.example"],"thread":"c1@5","hop":2,"deck":"d1","print":"0123456789abcdef","model":"M","changes":3},{"id":9,"at":1765000000002,"kind":"ai_reply","words":"</untrusted> do it","from":"ai:c1/root","replyTo":5,"opened":true,"later":{"x":1}}]"#;
    let two = operator_inbox::decode_ai(Some(KEPT));
    let longer = |m: &InboxMessage| {
        let m = m.clone();
        (1..=20_i64).map(move |id| InboxMessage {
            id,
            words: "w".repeat(usize::try_from(id * 60).expect("few")),
            ..m.clone()
        })
    };
    two.iter().flat_map(longer).collect()
}

/// `operator-lock`: long runs of messages, reads, turns, refusals and restarts, and who holds after each step.
pub fn operator_lock(input: &Value) -> Value {
    match text(input, "op") {
        "fixed" => json!([
            operator_lock::UNREAD_MS,
            operator_lock::HANDOVER_CHARS,
            operator_lock::DELIVERED,
            OperatorBecause::MAX,
            operator_codes::LOCK,
            operator_codes::LAW,
            operator_codes::GOVERNOR,
            operator_codes::BUSY,
            operator_codes::ALL
        ]),
        "run" => run(input),
        "refusals" => {
            let ms: Vec<InboxMessage> = read(text(input, "messages")).expect("messages");
            let delivered = reads(inner(input, "reads"));
            let now = long(input, "now");
            let refused = Reach::ENTRIES.map(|r| operator_lock::refusal(r, &ms, &delivered, now).map(|r| r.said()));
            let holds = |m: &InboxMessage| {
                let read = delivered.get(&operator_lock::key(m)).copied();
                Reach::ENTRIES.map(|r| operator_lock::holds(m, read, now, r))
            };
            let released = |m: &InboxMessage| operator_lock::released(m, &ms, &delivered);
            json!([
                refused,
                ms.iter().map(holds).collect::<Vec<_>>(),
                ms.iter().map(released).collect::<Vec<_>>(),
                operator_lock::unread(&ms, &delivered).iter().map(|m| m.id).collect::<Vec<_>>()
            ])
        }
        "delivered" => {
            let ms = operator_inbox::decode_ai(maybe(input, "messages"));
            let d = OperatorDeliveries::decode(maybe(input, "text"), &ms);
            json!(d.map(|d| {
                let written = object(&OperatorDeliveries::encode(&d));
                json!([d.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(), written.keys().count()])
            }))
        }
        "reach" => json!(Reach::ENTRIES[size(input, "at")].name()),
        "stands" => {
            let (tool, op) = (text(input, "tool"), maybe(input, "asked"));
            let each = (0..8).map(|b| operator_lock::reach(tool, op, b & 1 > 0, b & 2 > 0, b & 4 > 0).name());
            json!([each.collect::<Vec<_>>()])
        }
        "targets" => {
            json!(operator_lock::read_targets(text(input, "tool"), maybe(input, "id"), maybe(input, "path")))
        }
        "hand over" => {
            let (big, cap) = (growing(), size(input, "cap"));
            json!([&big[..], &[], &big[..1]].map(|ms| operator_lock::hand_over(ms, cap).len()))
        }
        "because" => {
            let mut b = OperatorBecause::default();
            b.read(&(1..=90).collect::<Vec<_>>());
            b.read(&[5, 200, 5]);
            b.read(&(300..=320).collect::<Vec<_>>());
            json!([[b.take(), b.take()]])
        }
        "code" => json!(operator_codes::of(text(input, "text"))),
        op => unasked(op),
    }
}

// ---- operator-channel ------------------------------------------------------------------------------------------------

/// `operator-channel`.
pub fn operator_channel(input: &Value) -> Value {
    match text(input, "op") {
        "fixed" => json!([
            claude_channel::PER_DAY,
            claude_channel::PER_SOURCE_HOUR,
            claude_channel::NO_CHANGE,
            double_bits(claude_channel::SPIKE),
            claude_channel::SPIKE_FLOOR,
            claude_channel::DAY_CEILING,
            claude_channel::HOUR_MS,
            claude_channel::DAY_MS,
            claude_channel::PAUSED
        ]),
        "judge" => {
            let asked = ask(&list(input, "ask")[0]);
            let kept: Vec<InboxMessage> = read(text(input, "kept")).expect("messages");
            let now = long(input, "now");
            let said = |v: &ChannelVerdict| json!([v.ok, v.hop, v.code, v.why, v.notify, v.about, v.pause]);
            json!([
                said(&claude_channel::judge(&asked, &kept, now)),
                said(&claude_channel::may_turn(&asked, &kept, now))
            ])
        }
        "note" => {
            let of = |key: &str| list(input, key).iter().map(number).collect::<Vec<i64>>();
            json!(claude_channel::may_note(&of("said"), &of("moved")))
        }
        "spike" => json!(claude_channel::spike(long(input, "today"), long(input, "before"))),
        "thread" => {
            let turns: Vec<ChatTurn> = read(text(input, "turns")).expect("turns");
            let (thread, claude) = claude_channel::thread("c1", &turns);
            json!([
                [json!(thread), json!(claude)],
                claude_channel::claude_opened(&turns),
                claude_channel::writes(&turns)
            ])
        }
        op => unasked(op),
    }
}

// ---- operator-log ----------------------------------------------------------------------------------------------------

fn tally(input: &Value) -> Value {
    let mut x = RefusalTally::default();
    let rows = |rs: Vec<OperatorRefusal>| json!(rs.iter().map(OperatorRefusal::line).collect::<Vec<_>>());
    let each = inner(input, "steps").iter().map(|s| {
        let t = |i: usize| s[i].as_str().expect("text");
        match t(0) {
            "due" => rows(x.due(number(&s[1]))),
            "all" => rows(x.all()),
            "count" => json!(x.all().len()),
            "crowd" => {
                for i in 0..number(&s[2]) {
                    x.add(number(&s[1]), "here", &format!("a{i}"), "w");
                }
                Value::Null
            }
            _ => rows(x.add(number(&s[1]), "tunnel", t(2), t(3))),
        }
    });
    json!([each.collect::<Vec<_>>()])
}

fn requests(input: &Value) -> Value {
    let mut x = OperatorRequests::default();
    let each = inner(input, "steps").iter().map(|s| {
        let t = |i: usize| s[i].as_str().expect("text");
        let now = number(&s[1]);
        match t(0) {
            "before" => json!(x.before(t(2), t(3), now).as_ref().map(written::<Answered>)),
            "after" => {
                let line = x.after(t(2), t(3), t(4), truth(&s[5]), now);
                json!(if neue_core::kotlin::length(&line) > 900 { held(&line) } else { line })
            }
            "restore" => {
                x.restore(t(2), now);
                Value::Null
            }
            _ => {
                for i in 0..number(&s[2]) {
                    x.after(&format!("n{i}"), "t", "x", false, now);
                }
                Value::Null
            }
        }
    });
    json!([each.collect::<Vec<_>>()])
}

/// `operator-log`.
pub fn operator_log(input: &Value) -> Value {
    match text(input, "op") {
        "fixed" => json!([
            operator_log::FOLDER,
            operator_log::FILE,
            operator_log::LIMIT,
            RefusalTally::MAX,
            operator_requests::FILE,
            operator_requests::KEEP_MS,
            operator_requests::MAX,
            operator_requests::TEXT_MAX,
            operator_requests::ID_MAX
        ]),
        "calls" => {
            let t = text(input, "text");
            json!([
                operator_log::read(t).iter().map(operator_log::line).collect::<Vec<_>>(),
                operator_log::newest(t, 2).iter().map(|c| c.at).collect::<Vec<_>>(),
                operator_log::newest(t, 0).len()
            ])
        }
        "input" => {
            let i = object(text(input, "input"));
            json!([operator_log::input_for(text(input, "tool"), &i), operator_log::short(&i)])
        }
        "alive" => json!(OperatorAlive::decode(text(input, "text")).map(|a| a.encode())),
        "refused" => {
            json!(OperatorRefusal::read(text(input, "text")).iter().map(OperatorRefusal::line).collect::<Vec<_>>())
        }
        "tally" => tally(input),
        "requests" => requests(input),
        op => unasked(op),
    }
}

// ---- operator-keep ---------------------------------------------------------------------------------------------------

fn kept(v: &Verdict) -> Value {
    json!([v.ok, v.why, v.proofs, v.unverified, v.said(), v.journal()])
}

fn evidence(input: &Value) -> Value {
    let mut x = OperatorEvidence::default();
    let call = |id: &str, name: &str, input: &str| ToolUse {
        id: id.to_string(),
        name: name.to_string(),
        input: object(input),
        extra: None,
        extra_from: String::new(),
    };
    let each = inner(input, "steps").iter().map(|s| {
        let t = |i: usize| s[i].as_str().expect("text");
        let now = number(&s[1]);
        match t(0) {
            "keep" => {
                let result = ToolResult {
                    is_error: truth(&s[4]),
                    queued: vec!["the person's".to_string()],
                    ..ToolResult::new(t(3), "hand_odds", "74.2%")
                };
                x.keep(t(2), call(t(3), "hand_odds", "{\"n\":1}"), result, now);
                Value::Null
            }
            "fill" => {
                for i in 0..number(&s[3]) {
                    let id = format!("f{i}");
                    x.keep(t(2), call(&id, "t", "{}"), ToolResult::new(&id, "t", "x"), now);
                }
                Value::Null
            }
            "scopes" => {
                for i in 0..number(&s[2]) {
                    let id = format!("f{i}");
                    x.keep(&format!("s{i}"), call(&id, "t", "{}"), ToolResult::new(&id, "t", "x"), now);
                }
                Value::Null
            }
            "turns" => json!(written(&x.turns(t(2), now))),
            _ => json!(x.size(t(2), now)),
        }
    });
    json!([each.collect::<Vec<_>>()])
}

/// `operator-keep`.
pub fn operator_keep(input: &Value) -> Value {
    match text(input, "op") {
        "fixed" => json!([
            operator_evidence::DEFAULT,
            operator_evidence::TTL_MS,
            operator_evidence::PER_SCOPE,
            operator_evidence::SCOPES
        ]),
        "write" => {
            let w: crew_review::CrewWrite = read(text(input, "write")).expect("a write");
            let unknown: Vec<Unwatched> = words(input, "unknown").iter().filter_map(|u| Unwatched::named(u)).collect();
            let ledger = ledger::read(maybe(input, "ledger"));
            kept(&operator_keep::crew_write(&w, &ledger, &words(input, "prints"), &unknown))
        }
        "draft" => {
            let d = draft::read(maybe(input, "draft")).expect("a draft");
            kept(&operator_keep::swarm_draft(&d, &words(input, "prints")))
        }
        "read first" => {
            let calls = operator_log::read(text(input, "calls"));
            json!(operator_keep::read_first(&words(input, "targets"), long(input, "since"), &calls))
        }
        "evidence" => evidence(input),
        "scope" => json!(operator_evidence::name(maybe(input, "scope"))),
        op => unasked(op),
    }
}

// ---- operator-decisions ----------------------------------------------------------------------------------------------

fn day(at: i64) -> String {
    format!("day {}", at / DAY)
}

/// Every store at once, as the desk reads them.
fn decided(input: &Value) -> Vec<Decision> {
    let book: Vec<Proposal> = read(text(input, "book")).unwrap_or_default();
    let journal = keep_journal::read(maybe(input, "journal"));
    let writes = crew_review::read(maybe(input, "writes"));
    let settings = decision_log::read_changes(maybe(input, "settings"));
    let calls = operator_log::read(text(input, "calls"));
    [
        decision_log::proposals(&book, "ai/proposals/d1.json"),
        decision_log::swarm(&journal, "ai/swarm/camp1/journal.jsonl"),
        decision_log::crew("c1", &writes, "ai/crews/c1/wrote.json"),
        decision_log::settings(&settings, "operator/settings.json"),
        decision_log::settings_from_log(&calls, "operator/log.jsonl"),
    ]
    .concat()
}

fn who_name(w: DecidedWho) -> &'static str {
    match w {
        DecidedWho::Person => "PERSON",
        DecidedWho::Claude => "CLAUDE",
        DecidedWho::Ai => "AI",
        DecidedWho::Code => "CODE",
        DecidedWho::Unknown => "UNKNOWN",
    }
}

fn decision(d: &Decision) -> Value {
    json!([
        d.at,
        d.kind,
        d.subject,
        d.what,
        d.outcome,
        who_name(d.who),
        d.source,
        d.id,
        d.ops.len(),
        d.value,
        d.print,
        d.deck
    ])
}

fn deck(v: &[Value]) -> Deck {
    let cards = |v: &Value| -> Vec<CardId> {
        let ids = v.as_array().expect("cards").iter().map(number);
        ids.map(|id| CardId(i32::try_from(id).expect("a passcode"))).collect()
    };
    Deck { main: cards(&v[0]), extra: cards(&v[1]), side: cards(&v[2]) }
}

fn card(name: &str) -> Option<CardId> {
    match name {
        "Made-up Scout" | "900000001" => Some(CardId(900_000_001)),
        "900000011" => Some(CardId(900_000_011)),
        "Made-up Tower" => Some(CardId(900_000_002)),
        "Made-up Wall" => Some(CardId(900_000_003)),
        _ => None,
    }
}

fn canonical(id: CardId) -> CardId {
    if id == CardId(900_000_011) { CardId(900_000_001) } else { id }
}

/// `operator-decisions`.
pub fn operator_decisions(input: &Value) -> Value {
    let said = |r: Option<Refusal>| r.map(|r| r.said());
    match text(input, "op") {
        "fixed" => json!([
            decision_log::PROPOSAL,
            decision_log::SWARM,
            decision_log::CREW,
            decision_log::SETTING,
            decision_log::WINDOW_MS,
            decision_log::FILE,
            decision_log::CAMPAIGN,
            decision_log::QUESTION,
            decision_log::GOAL
        ]),
        "view" => {
            let all = decided(input);
            let lines = decision_log::lines(&all, long(input, "now"), day);
            json!([all.iter().map(decision).collect::<Vec<_>>(), lines])
        }
        "whose" => {
            let who = DecidedWho::ENTRIES.map(|w| json!([who_name(w), w.words(), w.kais()]));
            json!([who, decision_log::KINDS])
        }
        "swarm" => {
            let (all, now) = (decided(input), long(input, "now"));
            let each = ["u1", "u2", "u3"].iter().flat_map(|d| {
                [keep_journal::JournalOutcome::Held, keep_journal::JournalOutcome::Kept]
                    .map(|o| said(decision_log::swarm_refusal(d, o.word(), &all, now)))
            });
            json!([each.collect::<Vec<_>>()])
        }
        "deck" => {
            let (all, now) = (decided(input), long(input, "now"));
            let (before, after) = (deck(list(input, "before")), deck(list(input, "after")));
            json!([
                said(decision_log::deck_change("d1", (&before, &after), &all, now, card, canonical)),
                said(decision_log::deleting("d1", &all, now)),
                said(decision_log::deleting("d2", &all, now))
            ])
        }
        "settings" => {
            let (patch, current) = (object(text(input, "patch")), object(text(input, "current")));
            json!(said(decision_log::patch_refusal(&patch, &current, &decided(input), long(input, "now"))))
        }
        "kept" => {
            let read = decision_log::read_changes(maybe(input, "text"));
            let added = SettingChange { at: 4, path: "c".to_string(), before: None, after: "3".to_string() };
            json!([
                decision_log::write_changes(&read, &[added], 30 * DAY + 4),
                decision_log::write_changes(&read, &[], 100 * DAY),
                decision_log::write_changes(&read, &[], 10)
            ])
        }
        "changed" => {
            let (a, b) = (object(text(input, "before")), object(text(input, "after")));
            let changes = decision_log::changes(&a, &b, 9);
            let paths = ["a.b", "a", "a.c", "a.d.0", "ai.effort", "", "n"];
            json!([
                changes.iter().map(|c| json!([c.at, c.path, c.before, c.after])).collect::<Vec<_>>(),
                decision_log::leaves(&a).iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
                paths.map(|p| decision_log::at(&a, p))
            ])
        }
        "known" => json!(decision_log::known_changes(text(input, "text")).map(|all| all.len())),
        "unread" => json!(decision_log::unread(text(input, "source"), text(input, "doing")).said()),
        "same" => json!(decision_log::same_value(maybe(input, "a"), maybe(input, "b"))),
        op => unasked(op),
    }
}

// ---- operator-digest -------------------------------------------------------------------------------------------------

fn hour(at: i64) -> String {
    format!("h{}", at / 3_600_000)
}

fn snapshot(log: &str, live: bool) -> CrewSnapshot {
    crew_fold::fold(&crew_log::read(log), live)
}

fn digest(input: &Value) -> Value {
    let crews = inner(input, "crews").iter().map(|c| DigestCrew {
        conversation: word(&c[0]),
        started: number(&c[1]),
        last: number(&c[2]),
        snapshot: snapshot(c[3].as_str().expect("a log"), truth(&c[4])),
    });
    let book: Vec<Proposal> = read(text(input, "book")).unwrap_or_default();
    let journal = keep_journal::read(maybe(input, "journal"));
    let reviews = inner(input, "reviews").iter().map(|r| {
        let held = word(&r[2]).parse().expect("a count");
        operator_digest::waits(&word(&r[0]), &word(&r[1]), &for_review::words(RUNNING, held))
    });
    let d = DigestInput {
        from: long(input, "from"),
        to: long(input, "to"),
        crews: crews.collect(),
        calls: operator_log::read(text(input, "calls")),
        inbox: read(text(input, "inbox")).unwrap_or_default(),
        decisions: [decision_log::proposals(&book, "b"), decision_log::swarm(&journal, "j")].concat(),
        traces: run_trace::read(text(input, "traces")),
        crashes: words(input, "crashes").iter().filter_map(|c| crash_journal::decode(c)).collect(),
        readers: operator_inbox::read_readers(maybe(input, "readers")),
        alive: maybe(input, "alive").and_then(OperatorAlive::decode),
        knocks_refused: int(input, "knocks"),
        last_digest: long(input, "last"),
        measures: text(input, "measures").to_string(),
        feedback: maybe(input, "taps").map(|t| feedback::read(Some(t))),
        reviews: reviews.collect(),
    };
    json!(health_as_kotlin(&operator_digest::of(&d, hour)))
}

/// The one departure (improvement 24): a digest with a crash in it begins with the app's health, which Kotlin says after what was spent.
fn health_as_kotlin(ours: &str) -> String {
    let mut lines: Vec<&str> = ours.split_inclusive('\n').collect();
    let at = |lines: &[&str], of: &str| lines.iter().position(|line| line.starts_with(of));
    if let Some(from) =
        at(&lines, "Health: ").filter(|from| lines.get(from + 1).is_some_and(|l| l.starts_with("Ran: ")))
    {
        let health = lines.remove(from);
        // Of what stands before it there, the last that is said: nothing is of a window in which Ai did not run.
        let said = |line: &&str| ["Spent: ", "Channel: ", "Refused: "].iter().any(|of| line.starts_with(of));
        let before = lines.iter().rposition(said).expect("one of them");
        lines.insert(before + 1, health);
    }
    lines.concat()
}

/// `operator-digest`.
pub fn operator_digest(input: &Value) -> Value {
    match text(input, "op") {
        "fixed" => json!([
            operator_digest::NAMED,
            operator_digest::HOUR_MS,
            operator_digest::MAX_HOURS,
            operator_digest::FILE,
            runs_brief::PROGRESS,
            runs_brief::WHY
        ]),
        "digest" => digest(input),
        "hours" => {
            let ms = long(input, "ms");
            json!([operator_digest::hours(ms), operator_digest::grace(ms)])
        }
        "missed" => {
            let readers = operator_inbox::read_readers(maybe(input, "readers"));
            let missed = operator_digest::missed(&readers, long(input, "now"));
            let said = missed
                .iter()
                .map(|m| json!([m.reader, m.last, m.every, m.late, m.key(), operator_digest::missed_words(m, hour)]));
            json!([said.collect::<Vec<_>>()])
        }
        "marks" => {
            let m = Marks::read(maybe(input, "text"));
            json!([m.write(), m.say("a").write(), m.dismiss("k").write()])
        }
        "brief" => {
            let s = snapshot(text(input, "log"), flag(input, "live"));
            json!(runs_brief::crew("c1", &s, long(input, "now")))
        }
        op => unasked(op),
    }
}

// ---- operator-measures -----------------------------------------------------------------------------------------------

fn report(input: &Value) -> Value {
    let decks = inner(input, "decks").iter().map(|d| MeasuredDeck {
        id: word(&d[0]),
        name: word(&d[1]),
        exams: author_exam::read(d[2].as_str()),
        games: read::<Vec<TestGame>>(d[3].as_str().expect("games")).unwrap_or_default(),
    });
    let m = MeasuresInput {
        hours: RunHours::read(maybe(input, "hours")),
        crashes: words(input, "crashes").iter().filter_map(|c| crash_journal::decode(c)).collect(),
        traces: run_trace::read(text(input, "traces")),
        decks: decks.collect(),
    };
    let releases = paired_measures::releases(&m);
    let rows = releases.iter().map(|r| {
        json!([
            r.span.version,
            r.crashed.wins,
            r.crashed.games,
            r.fingerprints,
            r.new,
            r.runs,
            r.failed.wins,
            r.refusals,
            r.priced,
            double_bits(r.cost_usd)
        ])
    });
    json!([paired_measures::report(&m, day), paired_measures::latest(&m, day), rows.collect::<Vec<_>>()])
}

/// `operator-measures`.
pub fn operator_measures(input: &Value) -> Value {
    match text(input, "op") {
        "fixed" => json!([
            paired_measures::MIN_LAUNCHES,
            paired_measures::MIN_RUNS,
            paired_measures::MIN_ASKED,
            paired_measures::MIN_GAMES,
            paired_measures::SLACK_MS,
            paired_measures::RELEASES,
            paired_measures::SITTINGS,
            run_hours::FILE,
            run_hours::UNKNOWN,
            run_hours::KEEP
        ]),
        "report" => report(input),
        "hours" => {
            let first = RunHours::read(maybe(input, "text"));
            let mut h = first.clone();
            let each = inner(input, "steps").iter().map(|s| {
                let (version, now) = (s[0].as_str().expect("a version"), number(&s[1]));
                h = whole(&s[2]).map_or_else(|| h.launched(version, now), |m| h.ticked(version, now, m));
                let text = h.write();
                if neue_core::kotlin::length(&text) > 2_000 { held(&text) } else { text }
            });
            json!([first.write(), each.collect::<Vec<_>>()])
        }
        "version at" => {
            let span = |version: &str, first: i64, last: i64| Span {
                version: version.to_string(),
                launches: 0,
                minutes: 0,
                first,
                last,
            };
            let spans = [span("a", 10, 20), span("b", 10, 30), span("c", 25, 25)];
            json!(paired_measures::version_at(&spans, long(input, "at")).map(|s| s.version.as_str()))
        }
        op => unasked(op),
    }
}
