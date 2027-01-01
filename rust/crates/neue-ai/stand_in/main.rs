//! What stands in for a command-line app in the tests. It does what the file `plan` beside it says, a line at a time, and
//! knows nothing of either app; it is found by the name it was started by, so that a link to it in a folder is one of its
//! own. What it notes goes in that folder too.
#![allow(clippy::disallowed_types)] // It asks the test's own server, on this device.

use std::fs;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{env, process, thread};

fn main() {
    let me = env::args_os().next().map(PathBuf::from).unwrap_or_default();
    let place = if cfg!(windows) { env::current_exe().unwrap_or(me.clone()) } else { me.clone() };
    let beside = place.parent().map(Path::to_path_buf).unwrap_or_default();
    // One begun by another, which stays until it is ended.
    if env::args().nth(1).as_deref() == Some("--child") {
        note(&beside, "child", &process::id().to_string());
        rest();
    }
    let plan = fs::read_to_string(beside.join("plan")).expect("a plan");
    for (at, line) in plan.lines().enumerate() {
        let (does, with) = line.split_once(' ').unwrap_or((line, ""));
        step(does, with, &beside, &me, at);
    }
}

fn note(beside: &Path, name: &str, words: &str) {
    // Whole or not there: whoever waits for it reads it at once.
    fs::write(beside.join(format!("{name}.part")), words).expect("noted");
    fs::rename(beside.join(format!("{name}.part")), beside.join(name)).expect("noted");
}

fn rest() -> ! {
    loop {
        thread::sleep(Duration::from_mins(1));
    }
}

fn say(words: &str) {
    let mut out = io::stdout();
    let _ = out.write_all(words.as_bytes()).and_then(|()| out.flush());
}

fn heard() -> String {
    let mut line = String::new();
    io::stdin().read_line(&mut line).expect("a line");
    line
}

fn step(does: &str, with: &str, beside: &Path, me: &Path, at: usize) {
    match does {
        "out" => say(&format!("{with}\n")),
        // Words with their ends written out, and none of its own.
        "part" => say(&with.replace("\\r", "\r").replace("\\n", "\n")),
        "bytes" => {
            let bytes: Vec<u8> = with.split(' ').map(|b| u8::from_str_radix(b, 16).expect("hex")).collect();
            io::stdout().write_all(&bytes).and_then(|()| io::stdout().flush()).expect("said");
        }
        "err" => eprintln!("{with}"),
        // A line of its input, noted under a name.
        "line" => note(beside, with, &heard()),
        // A line it noted said back, as Claude Code does as it takes it in.
        "back" => {
            let line = fs::read_to_string(beside.join(with)).expect("heard");
            let body = line.strip_suffix("}\n").expect("a line of JSON");
            say(&format!("{body},\"isReplay\":true}}\n"));
        }
        "all" => {
            let mut all = String::new();
            io::stdin().read_to_string(&mut all).expect("its input");
            note(beside, with, &all);
        }
        "args" => note(beside, with, &env::args().skip(1).collect::<Vec<_>>().join("\n")),
        "env" => {
            let all: Vec<String> = env::vars().map(|(name, value)| format!("{name}={value}")).collect();
            note(beside, with, &all.join("\n"));
        }
        // Where it is, and every file there with its words.
        "place" => {
            let here = env::current_dir().expect("somewhere");
            let mut all = format!("{}\n", here.display());
            for file in fs::read_dir(&here).expect("read").flatten() {
                let words = fs::read_to_string(file.path()).unwrap_or_default();
                all += &format!("{} {}\n", file.file_name().to_string_lossy(), words.replace('\n', " "));
            }
            note(beside, with, &all);
        }
        // How often it was started: a letter each time.
        "count" => note(beside, with, &(fs::read_to_string(beside.join(with)).unwrap_or_default() + "x")),
        // Who may read each file where it is, and the folder itself.
        #[cfg(unix)]
        "modes" => {
            use std::os::unix::fs::PermissionsExt;
            let here = env::current_dir().expect("somewhere");
            let files = fs::read_dir(&here).expect("read").flatten().map(|f| f.path());
            let modes = std::iter::once(here.clone())
                .chain(files)
                .map(|at| format!("{:o}", fs::metadata(at).expect("there").permissions().mode() & 0o777));
            note(beside, with, &modes.collect::<Vec<_>>().join(" "));
        }
        "pid" => note(beside, with, &process::id().to_string()),
        "child" => {
            drop(Command::new(me).arg("--child").spawn().expect("a child"));
            while !beside.join("child").exists() {
                thread::sleep(Duration::from_millis(5));
            }
        }
        "sleep" => thread::sleep(Duration::from_millis(with.parse().expect("a time"))),
        "rest" => rest(),
        // On and on, whoever listens: a line, or no end of one.
        "flood" => {
            let words = "x".repeat(1000) + if with == "lines" { "\n" } else { "" };
            while io::stdout().write_all(words.as_bytes()).is_ok() {}
        }
        // Goes on from here only when another conversation is begun.
        "resumed" => {
            if env::args().any(|a| a == "--resume") {
                eprintln!("{with}");
                process::exit(1);
            }
        }
        // One that carries a conversation on begins to answer, and hears what was queued.
        "queued" => {
            if env::args().any(|a| a == "--resume") {
                let _ = heard();
                say(&format!("{with}\n"));
                note(beside, "queued", &heard());
            }
        }
        "tool" => note(beside, with, &tool(at)),
        "exit" => process::exit(with.parse().expect("a code")),
        other => panic!("no step {other}"),
    }
}

/// One of the app's tools called over its server, as either app is told where it is.
fn tool(id: usize) -> String {
    let args: Vec<String> = env::args().collect();
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|at| args.get(at + 1));
    let (url, token) = if let Some(file) = after("--mcp-config") {
        let said = fs::read_to_string(file).expect("its configuration");
        let one = |key: &str| said.split(key).nth(1).and_then(|s| s.split('"').next()).expect(key).to_string();
        (one("\"url\":\""), one("Bearer "))
    } else {
        let url = args.iter().find_map(|a| a.strip_prefix("mcp_servers.neue.url=")).expect("the server");
        (url.to_string(), env::var("NEUE_MCP_TOKEN").expect("the token"))
    };
    let at = url.strip_prefix("http://").and_then(|u| u.strip_suffix("/mcp")).expect("an address");
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"made_up","arguments":{{"n":1}}}}}}"#
    );
    let mut server = TcpStream::connect(at).expect("the server");
    let ask = format!(
        "POST /mcp HTTP/1.1\r\nHost: {at}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    server.write_all(ask.as_bytes()).expect("asked");
    let mut said = String::new();
    let _ = server.read_to_string(&mut said);
    said
}
