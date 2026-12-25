//! `AiDesk.startMcp` and `AiState.ownMcp`: the app's own MCP server, on this device alone, which a command-line app reaches
//! the app's tools by. What is said is `neue-core`'s ([`McpServerCore`]), and the HTTP is [`neue_net::door`]'s; here are who
//! may come in, and the tools run between a question and its answer.
//!
//! - It listens on 127.0.0.1 and nowhere else, on a port the system gives, and only while [`McpHandle`] is held.
//! - Its token is its own, of the system's random numbers, and asked for before a word of a request is read. A page in a
//!   browser is refused by its `Origin`, and one that got here by a name of its own by its `Host`, which Kotlin does not ask.
//! - A tool may wait half an hour for the person; other requests are answered meanwhile, each call by a runner of its own.
//! - Letting go of it ends it: nobody more comes in, and no tool is begun for whoever was in.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::agent_loop::ToolRunner;
use neue_core::ai::mcp::mcp_server_core::{self as core, McpReply, McpServerCore, SESSION_HEADER, ServerWords, Step};
use neue_core::ai::tool_spec::ToolSpec;
use neue_net::door::{self, Answer, Bounds, Door, Head, Plain, Serves, There};

use crate::cli_backend::Reaches;

/// The tools offered now: a person may turn some off while it runs.
pub type Tools = Box<dyn Fn() -> Vec<ToolSpec> + Send + Sync>;
/// Who runs a call: made for each one, on the thread that waits for it.
pub type Runners = Box<dyn Fn() -> Box<dyn ToolRunner> + Send + Sync>;

/// `McpHandle`: the server while it runs. Letting go of it stops it.
pub struct McpHandle {
    door: Door,
    reaches: Reaches,
    over: Arc<AtomicBool>,
}

impl std::fmt::Debug for McpHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpHandle").field("reaches", &self.reaches).finish_non_exhaustive()
    }
}

impl McpHandle {
    /// Where it is, and its token.
    #[must_use]
    pub fn reaches(&self) -> &Reaches {
        &self.reaches
    }

    /// Where it listens: on this device alone.
    #[must_use]
    pub fn at(&self) -> SocketAddr {
        self.door.at()
    }

    /// `stop()`. A tool that still waits for the person is not told: whoever hands in the runners ends what they wait for.
    pub fn stop(&self) {
        self.over.store(true, Ordering::SeqCst);
        self.door.shut();
    }
}

impl Drop for McpHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

struct Desk {
    core: Mutex<McpServerCore>,
    token: String,
    port: Arc<Mutex<u16>>,
    tools: Tools,
    runners: Runners,
    over: Arc<AtomicBool>,
}

/// `ownMcp(tools, call)`: a server for one piece of work, with that work's tools alone.
///
/// # Errors
///
/// Why it could not be started.
pub fn own(version: &str, tools: Vec<ToolSpec>, runners: Runners) -> std::io::Result<McpHandle> {
    let said = ServerWords {
        version: version.to_string(),
        instructions: Some("The tools of Neue Master Tool for this piece of work only.".to_string()),
        ..ServerWords::default()
    };
    start(said, Box::new(move || tools.clone()), runners)
}

/// `startMcp(handle)`: a server that says `said` of itself.
///
/// # Errors
///
/// Why it could not be started.
pub fn start(said: ServerWords, tools: Tools, runners: Runners) -> std::io::Result<McpHandle> {
    let token = token()?;
    let (port, over) = (Arc::new(Mutex::new(0)), Arc::new(AtomicBool::new(false)));
    let desk = Desk {
        core: Mutex::new(McpServerCore::new(said)),
        token: token.clone(),
        port: Arc::clone(&port),
        tools,
        runners,
        over: Arc::clone(&over),
    };
    let here = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
    // Nobody is judged before the port is known: who comes first waits for it.
    let mut known = held(&port);
    let door = door::open(here, Bounds::default(), Plain, desk)?;
    *known = door.at().port();
    let url = format!("http://127.0.0.1:{known}/mcp");
    drop(known);
    Ok(McpHandle { door, reaches: Reaches { url, token }, over })
}

/// 24 bytes of the system's random numbers, in hex.
fn token() -> std::io::Result<String> {
    let mut bytes = [0; 24];
    getrandom::fill(&mut bytes).map_err(std::io::Error::other)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().concat())
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether a request's `Host` is this server, by one of this device's own names. A page led here by a name of its own, which
/// its author has point at this device, still says that name.
fn host_allowed(host: &str, port: u16) -> bool {
    let (name, said) = match host.rsplit_once(':') {
        Some((name, said)) if !said.contains(']') => (name, Some(said)),
        _ => (host, None),
    };
    let ours = ["127.0.0.1", "localhost", "[::1]"].iter().any(|own| own.eq_ignore_ascii_case(name));
    ours && said == Some(port.to_string().as_str())
}

impl Serves for Desk {
    fn judge(&self, head: &Head) -> Option<Answer> {
        // One of each and no more: which of two would be believed is anybody's guess.
        let twice = ["origin", "authorization", "host"].iter().any(|name| head.all(name).count() > 1);
        let port = *held(&self.port);
        if twice {
            Some(Answer::only(400))
        } else if !core::origin_allowed(head.header("origin"))
            || !head.header("host").is_some_and(|host| host_allowed(host, port))
        {
            Some(Answer::only(403))
        } else if !core::authorised(head.header("authorization"), &self.token) {
            Some(Answer::only(401))
        } else if head.path != "/mcp" {
            Some(Answer::only(404))
        } else if head.method == "DELETE" {
            held(&self.core).forget(head.header(SESSION_HEADER));
            Some(Answer::only(200))
        } else if head.method != "POST" {
            Some(Answer { headers: vec![("Allow".to_string(), "POST".to_string())], ..Answer::only(405) })
        } else {
            None
        }
    }

    fn answer(&self, head: &Head, body: Vec<u8>, _: &There) -> Answer {
        let body = neue_core::kotlin::decode_to_string(&body);
        let session = head.header(SESSION_HEADER);
        let mut step = held(&self.core).begin(&body, session, &(self.tools)(), fresh);
        drop(body);
        loop {
            match step {
                Step::Reply(reply) => return written(reply),
                // Whoever asked is let go of with the server: nothing is begun for them.
                Step::Call(..) if self.over.load(Ordering::SeqCst) => return Answer::only(503),
                Step::Call(call, waiting) => {
                    // Not held while it runs: others are answered meanwhile.
                    let Ok(answer) = (self.runners)().run(&call) else { return Answer::only(500) };
                    step = held(&self.core).answered(*waiting, &answer, &(self.tools)());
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
        let kind = if reply.events { "text/event-stream" } else { "application/json" };
        headers.push(("Content-Type".to_string(), kind.to_string()));
    }
    Answer { status: reply.status, headers, body: reply.body.unwrap_or_default().into_bytes() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_is_this_device_by_its_own_names_and_this_port() {
        for ours in ["127.0.0.1:81", "localhost:81", "LocalHost:81", "[::1]:81"] {
            assert!(host_allowed(ours, 81), "{ours}");
        }
        for not in
            ["", ":81", "127.0.0.1", "127.0.0.1:82", "127.0.0.1:081", "made-up.example:81", "127.0.0.1.example:81"]
        {
            assert!(!host_allowed(not, 81), "{not}");
        }
        for not in ["[::1]", "localhost:81:81", "user@localhost:81", "127.0.0.1:81 ", "0.0.0.0:81"] {
            assert!(!host_allowed(not, 81), "{not}");
        }
    }

    #[test]
    fn a_token_is_long_and_its_own() {
        let (one, other) = (token().expect("one"), token().expect("another"));
        assert!(one.len() == 48 && one.bytes().all(|b| b.is_ascii_hexdigit()) && one != other);
    }
}
