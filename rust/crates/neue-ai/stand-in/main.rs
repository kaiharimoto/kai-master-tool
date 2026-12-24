//! Plays Claude Code and Codex in the tests of `neue-ai` (`CliQueueTest.kt`'s fixture): what it does is said by the file
//! `mode` beside it, and what it was given it writes beside that. It asks nobody anything.

use std::io::{BufRead, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio, exit};
use std::time::Duration;
use std::{env, fs, thread};

const BEGUN: &str =
    r#"{"type":"system","subtype":"init","session_id":"s1","model":"claude-fable-5-2","mcp_servers":[]}"#;
const NOTED: &str =
    r#"{"type":"assistant","message":{"model":"claude-fable-5-2","content":[{"type":"text","text":"Noted."}]}}"#;
const RESULT: &str =
    r#"{"type":"result","subtype":"success","result":"Noted.","usage":{"input_tokens":1,"output_tokens":1}}"#;

fn main() {
    let me = env::current_exe().expect("where it is");
    let beside = me.parent().expect("its folder");
    let args: Vec<String> = env::args().skip(1).collect();
    let mode = fs::read_to_string(beside.join("mode")).unwrap_or_default();
    // One begun by another of itself is told what to be by its first word.
    match args.first().map(String::as_str) {
        Some("--sleep") => {
            fs::write(beside.join(&args[1]), std::process::id().to_string()).expect("written");
            thread::sleep(Duration::from_mins(5));
        }
        _ => play(&mode, &me, beside, &args),
    }
}

fn say(line: &str) {
    println!("{line}");
    std::io::stdout().flush().expect("said");
}

fn line() -> String {
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).expect("a line");
    line
}

fn all() -> String {
    let mut all = String::new();
    std::io::stdin().read_to_string(&mut all).expect("its words");
    all
}

#[allow(clippy::zombie_processes)] // What it leaves is what is tested.
fn child(me: &Path, name: &str) {
    // Its own words go nowhere, or to ours, so that what it holds open is what is tested.
    let mut begun = Command::new(me);
    begun.args(["--sleep", name]).stdin(Stdio::null());
    if name != "holds" {
        begun.stdout(Stdio::null()).stderr(Stdio::null());
    }
    let _left = begun.spawn().expect("a child");
    while !me.with_file_name(name).exists() {
        thread::sleep(Duration::from_millis(5));
    }
}

fn play(mode: &str, me: &Path, beside: &Path, args: &[String]) {
    let kept = |name: &str, what: &str| fs::write(beside.join(name), what).expect("written");
    let of = |flag: &str| args.iter().position(|a| a == flag).and_then(|at| args.get(at + 1));
    kept("args", &args.join("\n"));
    kept("env", &["PATH", "NEUE_MCP_TOKEN"].map(|name| env::var(name).unwrap_or_default()).join("\n"));
    kept("folder", &env::current_dir().expect("a folder").display().to_string());
    for (flag, name) in [("--system-prompt-file", "system"), ("--mcp-config", "mcp")] {
        if let Some(file) = of(flag) {
            kept(name, &fs::read_to_string(file).expect("its file"));
        }
    }
    match mode {
        "queue" => {
            line();
            say(BEGUN);
            let queued = line();
            kept("queued", &queued);
            say(NOTED);
            say(RESULT);
            // It goes on until its input is shut.
            kept("left", &all());
        }
        "auth" => {
            line();
            say(BEGUN);
            eprintln!("Invalid API key \u{b7} Please run /login");
            exit(1);
        }
        "plain" => {
            kept("stdin", &all());
            say(BEGUN);
            say(RESULT);
        }
        "codex" => {
            kept("stdin", &all());
            say(r#"{"type":"thread.started","thread_id":"t1"}"#);
            say(r#"{"type":"item.completed","item":{"id":"i","type":"agent_message","text":"Noted."}}"#);
            say(r#"{"type":"turn.completed","usage":{"input_tokens":3,"output_tokens":2}}"#);
        }
        // Its conversation was another folder's.
        "lost" if of("--resume").is_some() => {
            eprintln!("No conversation found with session ID: s0");
            exit(1);
        }
        "lost" => {
            kept("stdin", &all());
            say(BEGUN);
            say(NOTED);
            say(RESULT);
        }
        "silent" => exit(7),
        "echo" => {
            eprintln!("bad token {}", env::var("NEUE_MCP_TOKEN").unwrap_or_default());
            exit(2);
        }
        "works" => {
            say(BEGUN);
            child(me, "child");
            say(NOTED);
            thread::sleep(Duration::from_mins(5));
        }
        "stubborn" => {
            say(BEGUN);
            child(me, "child");
            say(NOTED);
            loop {
                thread::sleep(Duration::from_mins(5));
            }
        }
        "leaves" | "holds" => {
            child(me, mode);
            say("done");
        }
        "talks" => {
            for n in 0..20_000 {
                println!("{n} caf\u{e9}");
            }
            for n in 0..50 {
                eprintln!("wrong {n}");
            }
            kept("stdin", &all());
            exit(3);
        }
        other => panic!("no such part: {other}"),
    }
}
