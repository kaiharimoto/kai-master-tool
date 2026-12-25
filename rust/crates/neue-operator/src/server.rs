//! `OperatorServer`: the operator's own server, on 127.0.0.1 alone, at `/mcp`. The HTTP is [`neue_net::door`]'s and what is
//! said [`McpServerCore`]'s; here is who may come in, how often, and what is written down of it.
//!
//! In this order, before a word of a body is read: a method that is not the protocol's is answered and counted for nothing,
//! so a page's `<img>` can never lock anybody out; every other is counted under its address, the visitor's own when the
//! tunnel names one, in one of two budgets, so a flood through the tunnel never starves this computer's own door; then
//! [`operator_door::knock`] asks where it is from, its `Origin` and its token.
//!
//! Where it is not Kotlin's: a request that says its `Origin`, its token or its visitor twice is refused, since which of the
//! two would be believed is a guess; and how many are open at once is counted from when a request has been read whole, as the
//! door itself bounds the ones that have not ([`Bounds`]).
//!
//! Settings' Test knocks at an address of its own (`/probe-neue-desk`), which answers its number and nothing else.

use neue_core::edition::SWITCHED;
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::ai::mcp::mcp_server_core::{McpReply, McpServerCore, SESSION_HEADER, ServerWords, Step};
use neue_core::ai::remote::door_throttle::{DoorThrottle, Limits};
use neue_core::ai::tool_spec;
use neue_core::duel::lounge::lounge_gate;
use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_core::operator::operator_door::{self, Knock, TokenLockout, Way};
use neue_core::operator::operator_log::{self, OperatorCall, RefusalTally};
use neue_core::operator::operator_probe;
use neue_core::operator::{operator_codes, operator_lock, operator_tools};
use neue_net::door::{self, Answer, Bounds, Door, Head, Plain, Serves};

use crate::desk::Desk;
use crate::life::Handle;
use crate::tools::{Tools, Who};
use crate::words::take;
use crate::{icons, tools};

/// What the server calls itself: the app's own name where this is the app, and never in the preview, which does not take its place.
pub const NAME: &str = if SWITCHED { "neue-desk" } else { "neue-desk-preview" };
/// `MAX_BODY`.
pub const MAX_BODY: usize = 1024 * 1024;
/// `MAX_SESSION`: the longest session id kept; a longer header is cut, never trusted.
pub const MAX_SESSION: usize = 128;
const WHERE: &str = "/mcp";
/// This computer's own budget, and the tunnel's.
const HERE: Limits = Limits { per_address: 600, total: 600, open: 16, open_per_address: 16 };
const TUNNEL: Limits = Limits { per_address: 240, total: 600, open: 16, open_per_address: 8 };

/// How often, and how long apart, a port that is being let go of is asked for again.
const CLOSING: usize = 5;
const MOMENT: Duration = Duration::from_millis(20);

/// What the preview says of itself before Kotlin's own instructions, which are written for a server that does all of it.
pub const PREVIEW: &str = "This is the Rust preview of Neue Master Tool, a separate app with a data folder of its own, not the \
                           one kai uses every day. Of the tools that operate it has desk_action, desk_ai_tool, desk_set_prefs, \
                           desk_note and desk_crew's keep and undo; crews, Heavy Swarm, the lab, updating and restarting are \
                           not in it yet, so what is said of those below is not true of this server.\n\n";

struct Counts {
    here: DoorThrottle,
    tunnel: DoorThrottle,
    lockout: TokenLockout,
    tally: RefusalTally,
}

impl Counts {
    fn throttle(&mut self, way: Way) -> &mut DoorThrottle {
        match way {
            Way::Here => &mut self.here,
            Way::Tunnel => &mut self.tunnel,
        }
    }
}

struct Inner {
    desk: Arc<dyn Desk>,
    tools: Tools,
    core: Mutex<McpServerCore>,
    counts: Mutex<Counts>,
    /// Calls being answered now, by the door and the address they are counted under.
    open: Mutex<Vec<(Way, String)>>,
    over: Arc<AtomicBool>,
}

/// `OperatorServer`, open. Letting go of it stops it: nobody more comes in, no tool is begun, and whoever waits is let go.
pub struct Server {
    door: Door,
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server").field("at", &self.door.at()).finish_non_exhaustive()
    }
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `start(port)`: opened for `desk`, on a port the system gives when that is 0.
///
/// # Errors
///
/// Why it could not.
pub fn start(desk: Arc<dyn Desk>, port: u16) -> Result<Server, String> {
    let over = Arc::new(AtomicBool::new(false));
    let said = ServerWords {
        name: NAME.to_string(),
        version: desk.version().to_string(),
        instructions: Some(format!("{}{}", if SWITCHED { "" } else { PREVIEW }, operator_tools::INSTRUCTIONS)),
        pictures: true,
        icons: icons::all(),
        sessions: true,
    };
    let inner = Arc::new(Inner {
        tools: Tools::new(Arc::clone(&desk), Arc::clone(&over)),
        core: Mutex::new(McpServerCore::new(said)),
        counts: Mutex::new(Counts {
            here: DoorThrottle::new(HERE),
            tunnel: DoorThrottle::new(TUNNEL),
            lockout: TokenLockout::default(),
            tally: RefusalTally::default(),
        }),
        open: Mutex::default(),
        over,
        desk,
    });
    // Loopback alone: the tunnel dials this computer's own address, and nothing on the network reaches it.
    let at = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let bounds = Bounds { body: MAX_BODY, ..Bounds::default() };
    let open = || door::open(at, bounds, Plain, Serving(Arc::clone(&inner)));
    let mut opened = open();
    // One of this app's own that has just been shut lets go of its port a moment after.
    for _ in 0..CLOSING {
        if !opened.as_ref().is_err_and(|why| why.kind() == ErrorKind::AddrInUse) {
            break;
        }
        thread::sleep(MOMENT);
        opened = open();
    }
    let door = opened.map_err(|why| match why.kind() {
        ErrorKind::AddrInUse => "another app has it".to_string(),
        _ => why.to_string(),
    })?;
    Ok(Server { door, inner })
}

impl Handle for Server {
    fn port(&self) -> u16 {
        self.door.at().port()
    }
}

impl Server {
    /// Where it listens.
    pub fn at(&self) -> SocketAddr {
        self.door.at()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.inner.over.store(true, Ordering::SeqCst);
        self.inner.desk.closing();
        self.door.shut();
        if let Some(inbox) = self.inner.desk.inbox() {
            inbox.nudge();
        }
        let rows = held(&self.inner.counts).tally.all();
        if !rows.is_empty() {
            self.inner.desk.refused(&rows);
        }
    }
}

struct Serving(Arc<Inner>);

/// Who knocked, by what the head says: the socket is this computer's always, since the server listens nowhere else.
fn who(head: &Head) -> (Way, String) {
    let forwarded = head.header(lounge_gate::HEADER);
    let way = if forwarded.is_some_and(|h| !kotlin::is_blank(h)) { Way::Tunnel } else { Way::Here };
    (way, lounge_gate::counted_as(LOOPBACK, forwarded))
}

const LOOPBACK: &str = "127.0.0.1";

fn session(head: &Head) -> Option<String> {
    head.header(SESSION_HEADER).map(|s| take(s, MAX_SESSION))
}

impl Inner {
    /// `refuse(now, way, address, why)`: counted, never a line each; the minutes before this one written.
    fn refuse(&self, now: i64, way: Way, address: &str, why: &str) {
        let due = held(&self.counts).tally.add(now, way.word(), address, why);
        if !due.is_empty() {
            self.desk.refused(&due);
        }
    }

    /// `admitted(…)`: why a request that was counted goes no further.
    fn asked(&self, head: &Head, now: i64) -> Result<(), Answer> {
        let twice = ["origin", "authorization", lounge_gate::HEADER].iter().any(|name| head.all(name).count() > 1);
        if twice {
            let (way, address) = who(head);
            self.refuse(now, way, &address, "A header said twice");
            return Err(Answer::only(400));
        }
        let knock = Knock {
            peer: LOOPBACK,
            forwarded: head.header(lounge_gate::HEADER),
            origin: head.header("Origin"),
            authorization: head.header("Authorization"),
        };
        let (token, prefs) = (self.desk.token(), self.desk.prefs());
        let mut counts = held(&self.counts);
        let v = operator_door::knock(&knock, token.as_deref(), &prefs, |a| counts.lockout.wait_ms(a, now));
        if v.open() {
            return Ok(());
        }
        if v.bad_token() {
            counts.lockout.failed(&v.address, now);
        }
        drop(counts);
        let why = v.why.filter(|w| !kotlin::is_blank(w)).unwrap_or_else(|| format!("refused ({})", v.status));
        self.refuse(now, v.way, &v.address, &why);
        let headers = if v.status == 401 { vec![header("WWW-Authenticate", "Bearer")] } else { Vec::new() };
        Err(Answer { headers, ..Answer::only(u16::try_from(v.status).unwrap_or(403)) })
    }

    /// `probe(ex)`: Settings' Test, its own number alone, through the tunnel only and only while the door is open.
    fn probed(&self, head: &Head) -> Answer {
        let through = head.header(lounge_gate::HEADER).is_some_and(|h| !kotlin::is_blank(h));
        let asked = head.query.as_deref().unwrap_or_default().split('&').find_map(|part| part.strip_prefix("n="));
        let pending = self.desk.probe_nonce();
        let mine = pending.zip(asked).filter(|(mine, asked)| operator_door::same(asked, mine));
        let Some((nonce, _)) = mine.filter(|_| through && head.method == "GET") else { return Answer::only(404) };
        let (status, words) = if self.desk.prefs().door {
            (200, operator_probe::answer(&nonce))
        } else {
            (403, operator_probe::CLOSED.to_string())
        };
        Answer { status, headers: vec![header("Content-Type", "text/plain")], body: words.into_bytes() }
    }

    /// `called(use)`: a tool run, and written down with what came of it.
    fn called(&self, call: &ToolUse, who: &Who, client: &str) -> ToolResult {
        let began = self.desk.now();
        let result = self.tools.call(call, who);
        let failed = result.is_error;
        let mut line = OperatorCall::new(began, who.way.word(), &who.address, &call.name);
        // What was asked may hold a key as what was answered may, and this is kept.
        // Taken out before it is cut short, or a key's beginning would be left.
        let asked = self.tools.scrub(&json::to_text(&Element::Object(call.input.clone())));
        if let Ok(Element::Object(asked)) = json::parse_strict(&asked) {
            line.input = operator_log::input_for(&call.name, &asked);
        }
        line.ok = !failed;
        line.ms = self.desk.now() - began;
        line.client = client.to_string();
        if failed {
            // Every key is out of it already.
            line.why = take(&result.content, 200);
            line.code = operator_codes::of(&result.content).to_string();
        } else {
            let said = |key| tool_spec::string(&call.input, key);
            line.reads = operator_lock::read_targets(&call.name, said("id"), said("path"));
        }
        if operator_tools::operate().iter().any(|t| t.name == call.name) {
            line.reach = kotlin::lowercase(operator_lock::reach_of(&call.name, &call.input).name());
        }
        self.desk.called(line);
        result
    }
}

fn header(name: &str, value: &str) -> (String, String) {
    (name.to_string(), value.to_string())
}

/// `methods(body)`: what a body asks for, one message or a batch.
fn methods(body: &str) -> Vec<String> {
    let one = |e: &Element| match e {
        Element::Object(o) => tool_spec::string(o, "method").map(str::to_string),
        _ => None,
    };
    match json::parse_strict(body) {
        Ok(Element::Array(all)) => all.iter().filter_map(one).collect(),
        Ok(e) => one(&e).into_iter().collect(),
        Err(_) => Vec::new(),
    }
}

/// The most calls in one message: a batch of them is one knock at the door. Rust's own.
pub const MOST_CALLS: usize = 50;

/// A call being answered, counted while this is held.
struct Open<'a>(&'a Inner, (Way, String));

impl<'a> Open<'a> {
    /// `throttle.admit`'s other half: none where too many are open at once, through this door or from this address.
    fn new(inner: &'a Inner, who: (Way, String)) -> Result<Self, &'static str> {
        let limits = if who.0 == Way::Tunnel { TUNNEL } else { HERE };
        let mut open = held(&inner.open);
        if open.iter().filter(|(way, _)| *way == who.0).count() >= limits.open {
            return Err("too many connections at once");
        }
        if open.iter().filter(|w| **w == who).count() >= limits.open_per_address {
            return Err("too many connections at once from this address");
        }
        open.push(who.clone());
        Ok(Self(inner, who))
    }
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        let mut open = held(&self.0.open);
        if let Some(at) = open.iter().position(|w| *w == self.1) {
            open.swap_remove(at);
        }
    }
}

impl Serves for Serving {
    fn judge(&self, head: &Head) -> Option<Answer> {
        let inner = &self.0;
        if head.path == operator_probe::PATH {
            return Some(inner.probed(head));
        }
        if head.path != WHERE {
            return Some(Answer::only(404));
        }
        if head.method != "POST" && head.method != "DELETE" {
            return Some(Answer { headers: vec![header("Allow", "POST, DELETE")], ..Answer::only(405) });
        }
        let now = inner.desk.now();
        let (way, address) = who(head);
        let busy = {
            let mut counts = held(&inner.counts);
            let throttle = counts.throttle(way);
            let busy = throttle.admit(&address, now);
            if busy.is_none() {
                throttle.release(&address);
            }
            busy
        };
        if let Some(why) = busy {
            inner.refuse(now, way, &address, why);
            return Some(Answer::only(429));
        }
        if let Err(answer) = inner.asked(head, now) {
            return Some(answer);
        }
        let due = held(&inner.counts).tally.due(now);
        if !due.is_empty() {
            inner.desk.refused(&due);
        }
        (head.method == "DELETE").then(|| {
            held(&inner.core).forget(session(head).as_deref());
            Answer::only(200)
        })
    }

    fn answer(&self, head: &Head, body: Vec<u8>) -> Answer {
        let inner = &self.0;
        let (now, (way, counted)) = (inner.desk.now(), who(head));
        let _open = match Open::new(inner, (way, counted.clone())) {
            Ok(open) => open,
            Err(why) => {
                inner.refuse(now, way, &counted, why);
                return Answer::only(429);
            }
        };
        let (body, session) = (kotlin::decode_to_string(&body), session(head));
        let client = take(&inner.tools.scrub(head.header("User-Agent").unwrap_or_default()), 80);
        let who = Who { way, address: counted };
        let methods = methods(&body);
        // One knock may not stand for thousands: each call is written down, and may ask the window for its picture.
        if methods.len() > MOST_CALLS {
            inner.refuse(now, way, &who.address, "too many calls in one message");
            return Answer {
                body: format!("At most {MOST_CALLS} calls in one message.").into_bytes(),
                ..Answer::only(413)
            };
        }
        for method in methods.iter().filter(|m| *m != "tools/call" && !m.starts_with("notifications/")) {
            let mut line = OperatorCall::new(now, way.word(), &who.address, &inner.tools.scrub(method));
            line.client.clone_from(&client);
            inner.desk.called(line);
        }
        let mut step = held(&inner.core).begin(&body, session.as_deref(), &tools::served(), fresh);
        loop {
            match step {
                Step::Reply(reply) => return written(reply),
                Step::Call(..) if inner.over.load(Ordering::SeqCst) => return Answer::only(503),
                Step::Call(call, waiting) => {
                    // Not held while it runs: others are answered meanwhile.
                    let answer = inner.called(&call, &who, &client);
                    step = held(&inner.core).answered(*waiting, &answer, &tools::served());
                }
            }
        }
    }
}

/// A session's own half of its id. One the system could not give is only the same as another's.
fn fresh() -> u64 {
    getrandom::u64().unwrap_or_default()
}

fn written(reply: McpReply) -> Answer {
    let mut headers = reply.headers;
    if reply.body.is_some() {
        headers.push(header("Content-Type", if reply.events { "text/event-stream" } else { "application/json" }));
    }
    Answer { status: reply.status, headers, body: reply.body.unwrap_or_default().into_bytes() }
}
