//! `OperatorLawTest`, held over Rust's own sources: the operator's tools are not Ai's, Ai's code never reaches it, its switches
//! are the person's and this device's, nothing but Settings' own rows turns it on, and keys never leave.

mod desk;

use std::fs;
use std::path::{Path, PathBuf};

use desk::{FakeDesk, SECRET, ask, tools};
use neue_core::ai::chat::MODE_CHAT;
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::tool_tiers::{self, ToolTier};
use neue_core::ai::{ai_modes, ai_settings, ai_tools, claude_tools};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::json::Element;
use neue_core::operator::desk_sight::SightNode;
use neue_core::operator::operator_lock::{self, Reach};
use neue_core::operator::operator_tools as names;
use neue_core::sync::synced_prefs;
use neue_operator::desk::Desk;
use neue_operator::files::Files;
use neue_operator::keys::{Keys, WITHHELD};
use neue_operator::tools::served;

#[path = "../../../shipped.rs"]
mod sources_own;

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().expect("the crates")
}

/// The sources of every crate that ships, by their names from the crates' folder, without comments and what is theirs only
/// under test.
fn shipped() -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).expect("a folder of sources").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs")
                && path.file_name().is_some_and(|n| n != "tests.rs")
                && !path.to_string_lossy().ends_with("_tests.rs")
            {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(crates()).expect("the crates").flatten() {
        let src = entry.path().join("src");
        // The parity lanes and the build's own tools never run with the app.
        let tool = ["neue-lanes", "neue-parity", "neue-specimen", "xtask"].iter().any(|t| entry.file_name() == *t);
        if src.is_dir() && !tool {
            walk(&src, &mut files);
        }
    }
    // Two machines give a folder's files in two orders.
    files.sort();
    let read = |path: PathBuf| {
        let name = path.strip_prefix(crates()).expect("inside").to_string_lossy().replace('\\', "/");
        let text = fs::read_to_string(&path).expect("a source");
        let text = sources_own::own(&text);
        let code: Vec<&str> = text.lines().filter(|l| !l.trim_start_matches(' ').starts_with("//")).collect();
        (name, code.join("\n"))
    };
    let all: Vec<_> = files.into_iter().map(read).collect();
    assert!(all.len() > 700, "read {} files: looking in the wrong place", all.len());
    all
}

/// The files outside `here` that hold one of `words`.
fn holding(here: &[&str], words: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = shipped()
        .into_iter()
        .filter(|(name, code)| !here.iter().any(|h| name.starts_with(h)) && words.iter().any(|w| code.contains(w)))
        .map(|(name, _)| name)
        .collect();
    names.sort();
    names
}

#[test]
fn its_tools_are_not_ais() {
    let ai: Vec<&str> = ai_tools::all().iter().map(|t| t.name.as_str()).collect();
    assert!(ai.len() > 100);
    assert!(names::served().iter().all(|t| !ai.contains(&t.name.as_str())), "an operator tool is one of Ai's");
    assert!(names::all().iter().all(|t| t.read_only && !t.destructive), "the read side only reads");
    assert!(
        names::operate().iter().all(|t| t.destructive != (t.name == names::NOTE) && !t.read_only),
        "every operate tool says it changes things, but a note, which changes nothing"
    );
    // Those of this version, in Kotlin's order, each as Kotlin says it.
    let acts = served().into_iter().filter(|t| !t.read_only).collect::<Vec<_>>();
    let named = [
        names::ACTION,
        names::AI_TOOL,
        names::SET_PREFS,
        names::CREW,
        names::NOTE,
        names::UPDATE,
        names::AI_SAY,
        names::RESTART,
        names::LAB,
        names::CAMPAIGN,
        names::GOAL,
    ];
    assert_eq!(acts.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), named);
    assert!(acts.iter().all(|t| names::operate().contains(t)));
}

#[test]
fn only_the_operator_makes_an_operator_run() {
    // `tools::Operator` is Rust's `OperatorRun`: named where it is defined and in the one place that makes it.
    let made = ["operator: Some(", ".operator = Some(", "tools::Operator"];
    assert_eq!(holding(&["neue-app/src/operator.rs"], &made), ["neue-operator/src/operate/mod.rs"]);
    let named = holding(&["neue-pages/src/tools/mod.rs", "neue-operator/"], &["turns, law", "dyn Law>"]);
    assert_eq!(named, Vec::<String>::new());
    let all = shipped();
    let operate = &all.iter().find(|(name, _)| name == "neue-operator/src/operate/mod.rs").expect("it").1;
    assert_eq!(operate.matches("Operator {").count(), 1);
    // Nor does anything else act in the person's place at the duel.
    let acts = holding(&[], &["at_desk = "]);
    assert_eq!(acts, ["neue-host/src/lib.rs"]);
    assert_eq!(holding(&["neue-host/"], &["host.act("]), ["neue-operator/src/operate/mod.rs"]);
}

#[test]
fn ais_code_never_reaches_the_operator() {
    // The operator's own crate, and the window that begins it, are the only ones that name it.
    let named = holding(&["neue-operator/src/", "neue-app/src/operator.rs"], &["neue_operator"]);
    // But for the crews and their writes, and how the system starts the app, which the app hands it.
    let hands = ["launch", "main", "remote", "versions"].map(|name| format!("neue-app/src/{name}.rs"));
    let hands = [&hands[..], &["neue-runs/src/desk_crews.rs".to_string()]].concat();
    assert_eq!(named, hands);
    let all = shipped();
    for file in named {
        let code = &all.iter().find(|(name, _)| *name == file).expect("it").1;
        let lines: Vec<&str> = code.lines().filter(|l| l.contains("neue_operator")).collect();
        let desk = |line: &&&str| line.starts_with("use neue_operator::desk::");
        assert_eq!(lines.iter().filter(desk).count(), 1, "{file}");
        // The start of a version is told by the stamp the operator writes.
        let others: Vec<&&str> = lines.iter().filter(|line| !desk(line)).collect();
        let named: &[&&str] = if file.ends_with("/launch.rs") { &[&"use neue_operator::center::ALIVE;"] } else { &[] };
        assert_eq!(others, named, "{file}");
    }
    let ai: Vec<String> = holding(&[], &["operator_tools", "OperatorTools", "operator_server"])
        .into_iter()
        .filter(|name| name.starts_with("neue-ai/") || name.starts_with("neue-pages/src/pages/ai"))
        .collect();
    assert_eq!(ai, Vec::<String>::new(), "Ai's code names the operator's tools");
    for entry in fs::read_dir(crates()).expect("the crates").flatten() {
        let Ok(cargo) = fs::read_to_string(entry.path().join("Cargo.toml")) else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        let takes = cargo.lines().any(|l| l.starts_with("neue-operator"));
        assert_eq!(takes, name == "neue-app" || name == "neue-runs", "{name}");
    }
    // The crews' part is in the crate both windows take, and in no phone's build.
    let read = |file: &str| fs::read_to_string(crates().join("neue-runs").join(file)).expect("read");
    let of = "[target.'cfg(not(target_os = \"android\"))'.dependencies]\n";
    let desks = read("Cargo.toml")
        .split_once(of)
        .expect("the desks' own")
        .1
        .split("\n[")
        .next()
        .expect("its lines")
        .to_string();
    assert!(desks.contains("neue-operator"), "{desks}");
    assert!(read("src/lib.rs").contains("#[cfg(not(target_os = \"android\"))]\npub mod desk_crews;"));
}

/// The crews are worked by `desk_crew` alone, and never by a tool of Ai's: what it begins says that Claude began it.
#[test]
fn only_desk_crew_works_the_crews() {
    let own =
        ["neue-operator/src/desk.rs", "neue-operator/src/center.rs", "neue-app/src/", "neue-runs/src/desk_crews.rs"];
    assert_eq!(holding(&own, &["CrewRuns"]), ["neue-operator/src/operate/crew.rs"]);
    let app = holding(&["neue-operator/"], &["CrewRuns"]);
    assert_eq!(app, ["neue-app/src/main.rs", "neue-app/src/operator.rs", "neue-runs/src/desk_crews.rs"]);
    let all = shipped();
    let crew = &all.iter().find(|(name, _)| name == "neue-operator/src/operate/crew.rs").expect("it").1;
    assert_eq!(crew.matches(".start(").count(), 1);
    assert!(crew.contains("crews.start(&brief, &profile, operator_words::BY)"));
}

/// The campaigns are worked by `desk_campaign` alone, each word of it Claude's; and nothing there turns Heavy Swarm on.
#[test]
fn only_desk_campaign_works_the_campaigns_and_never_turns_them_on() {
    let hands = holding(&["neue-operator/src/desk.rs"], &["CampaignRuns"]);
    assert_eq!(hands, ["neue-operator/src/operate/campaign.rs", "neue-runs/src/desk_crews.rs"]);
    let all = shipped();
    let own = &all.iter().find(|(name, _)| name == "neue-operator/src/operate/campaign.rs").expect("it").1;
    assert!(!own.contains("heavy_swarm =") && !own.contains("update_settings"));
    // What it does is led as Claude's, so that no line of its own reads as the person's.
    for does in ["runs.pause(id, &led)", "runs.go_on(id, &led)", "runs.end(id, &led)", "runs.mark(c, part, mark, &led)"]
    {
        assert_eq!(own.matches(does).count(), 1, "{does}");
    }
    for does in ["runs.pause(", "runs.go_on(", "runs.end(", "runs.mark(", "runs.start("] {
        assert_eq!(own.matches(does).count(), 1, "{does}");
    }
    // Their own functions, asked with a reason, are asked from there alone.
    let asked = holding(&["neue-ai/src/swarm/"], &["pause_as(", "go_on_as(", "stop_as(", "start_as("]);
    assert_eq!(asked, ["neue-runs/src/desk_crews.rs"]);
}

#[test]
fn its_switches_are_this_devices_and_the_persons() {
    assert!(synced_prefs::DEVICE.contains(&"operator") && !synced_prefs::SYNCED.contains(&"operator"));
    assert!(ai_settings::INTERNAL.contains(&"operator"));
}

#[test]
fn no_action_palette_or_command_turns_it_on() {
    assert!(DeskAction::ENTRIES.iter().all(|a| {
        let name = a.name();
        !name.contains("OPERATOR") && !name.contains("CLAUDE")
    }));
    // Its switches are written in Settings' own rows and nowhere else, but for the bar's Disconnect.
    let of = |field: &str| [format!("operator.{field} = "), format!("operator.{field}=")];
    let writes: Vec<String> = ["on", "door", "port", "hostname", "only_claude", "keep_running"]
        .iter()
        .flat_map(|f| of(f))
        .chain([".operator = ".to_string(), "&mut s.operator".to_string(), "operator: OperatorPrefs".to_string()])
        .collect();
    let writes: Vec<&str> = writes.iter().map(String::as_str).collect();
    // (The stored settings' own sources only say what they are.)
    let stored = ["neue-core/src/stored/"];
    assert_eq!(
        holding(&stored, &writes),
        [
            "neue-operator/src/operate/prefs.rs",
            "neue-pages/src/operator.rs",
            "neue-pages/src/pages/settings/operator.rs"
        ]
    );
    // The bar's only ever turns it off.
    let all = shipped();
    let bar = &all.iter().find(|(name, _)| name == "neue-pages/src/operator.rs").expect("the bar's").1;
    assert_eq!(bar.matches("operator.on = ").count(), 1);
    assert!(bar.contains("s.operator.on = false"));
    // Claude itself: off, and Keep Neue running, and the rest put back as they were.
    let own = &all.iter().find(|(name, _)| name == "neue-operator/src/operate/prefs.rs").expect("Claude's").1;
    let set: Vec<&str> =
        own.lines().map(str::trim_ascii).filter(|l| l.contains(".operator") && l.contains(" = ")).collect();
    assert_eq!(
        set,
        [
            "next.operator = host.app.settings().operator.clone();",
            "next.operator.on = false;",
            "next.operator.keep_running = keep;"
        ]
    );
    // Nor does the keyboard's table, the palette or what the window does by name say a word of it.
    for file in ["neue-core/src/input/desk_shortcuts.rs", "neue-pages/src/shell/palette.rs"] {
        let code = &all.iter().find(|(name, _)| name == file).expect(file).1;
        assert!(!code.to_ascii_lowercase().contains("claude at your desk") && !code.contains("operator::"), "{file}");
    }
}

#[test]
fn it_is_started_from_the_apps_lifetime() {
    // As the app is read, before any window or page, and made to match its switches between two events.
    let main = shipped().into_iter().find(|(name, _)| name == "neue-app/src/main.rs").expect("the app").1;
    assert!(
        main.contains("operator::begin(&mut host.app, proxy, secrets, tunnel, (writes, crews_there))")
            && main.contains("operator.follow(&mut self.host)")
    );
    assert_eq!(holding(&["neue-app/src/"], &["operator::begin("]), Vec::<String>::new());
}

#[test]
fn the_app_runs_one_tunnel_for_both_doors() {
    // Made in one place, once, and stopped by nobody who only wants it.
    let made = holding(&["neue-net/src/"], &["Tunnel::new(", "cloudflared("]);
    assert_eq!(made, ["neue-app/src/lounge.rs"]);
    let all = shipped();
    let main = &all.iter().find(|(name, _)| name == "neue-app/src/main.rs").expect("the app").1;
    assert_eq!(main.matches("lounge::tunnel").count(), 1);
    let own = &all.iter().find(|(name, _)| name == "neue-operator/src/center.rs").expect("the center").1;
    assert!(own.contains("tunnel.release(OPERATOR)") && !own.contains(".restart()") && !own.contains("LOUNGE"));
}

#[test]
fn it_opens_nothing_but_its_door_on_this_computer_and_runs_nothing() {
    let own: Vec<_> = shipped().into_iter().filter(|(name, _)| name.starts_with("neue-operator/")).collect();
    assert!(own.len() > 12);
    for (name, code) in &own {
        for word in [
            "process::Command",
            "Command::new",
            "TcpListener",
            "TcpStream",
            "UNSPECIFIED",
            "0.0.0.0",
            // An update's scripts are the app's to write and to begin (`neue_operator::desk::Launch`).
            "unattended::windows",
            "unattended::sh_restart",
            "mac_install",
            "process::exit",
        ] {
            assert!(!code.contains(word), "{name} holds {word}");
        }
        let opens = code.contains("door::open(");
        assert_eq!(opens, name == "neue-operator/src/server.rs", "{name}");
        assert!(!opens || code.contains("SocketAddr::from((Ipv4Addr::LOCALHOST, port))"));
        // The shipping app's own names: its port only to be told from this one's, and its lock never.
        assert!(!code.contains("neue.lock"), "{name}");
        assert!(!code.contains("47_617") || name == "neue-operator/src/center.rs", "{name}");
    }
}

#[test]
fn a_version_is_put_in_place_by_the_operators_own_tool_and_by_nothing_of_ais() {
    let named =
        holding(&["neue-core/", "neue-operator/src/"], &["launch.put_back(", "launch.install(", "Leaves::HandedOver"]);
    // The app puts out a version that crashed, at its start; and it closes for the person's own Update, whose press in the update's window is
    // the one thing that hands an installer on.
    assert_eq!(named, ["neue-app/src/versions.rs", "neue-host/src/system.rs"]);
    let hands_on = holding(&[], &["asked.push(Ask::OpenInstaller("]);
    assert_eq!(hands_on, ["neue-pages/src/updates.rs"]);
    let begins = holding(&[], &["launch.update("]);
    assert_eq!(begins, ["neue-app/src/system.rs"]);
    let own = holding(&["neue-core/", "neue-app/"], &["launch.install(", "host.leaves = "]);
    assert_eq!(own, ["neue-operator/src/operate/versions.rs"]);
}

#[test]
fn refused_paths_are_refused() {
    let desk = FakeDesk::new();
    let files = Files::new(desk.data(), Keys::default()).expect("the folder");
    for path in [
        "..",
        "../x",
        "ai/../../etc",
        "/etc/passwd",
        "C:/Windows/win.ini",
        "secrets",
        "Secrets",
        "secrets/credentials.json",
        "secrets/x",
        "browser",
        "browser/Default/Cookies",
        "cli-run/mcp-1.json",
        "ai/credentials.json",
        #[cfg(unix)]
        "ai/out",
        #[cfg(unix)]
        "ai/keys/credentials.json",
        #[cfg(unix)]
        "ai/keys",
        "not/there",
    ] {
        assert!(files.resolve(path).is_err(), "{path}");
    }
    // Refused by its name, so that nothing is told of what is there.
    let why = |path: &str| files.resolve(path).expect_err(path);
    assert_eq!(why("secrets/credentials.json"), why("secrets/no-such-file"));
    // B1601: which computers have a folder on a share open.
    for path in ["open", "Open/desk1234.json", "open/desk1234.json"] {
        assert!(why(path).contains("the names of the computers"), "{path}: {}", why(path));
    }
    for path in ["logs/neue.log", "ai/crews/c1/log-1000.jsonl", "", "ai", "logs//neue.log"] {
        assert!(files.resolve(path).is_ok(), "{path}: {:?}", files.resolve(path));
    }
    // A file with a second name elsewhere may be anybody's.
    #[cfg(unix)]
    {
        fs::hard_link(desk.path("secrets/credentials.json"), desk.path("ai/innocent.txt")).expect("a second name");
        assert!(files.resolve("ai/innocent.txt").is_err());
    }
}

#[test]
fn no_answer_carries_a_planted_secret() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let asked = |name: &str, input: &str| ask(&tools, name, input).content;
    let answers = [
        asked(names::STATUS, "{}"),
        asked(names::FILES, r#"{"depth":4}"#),
        asked(names::FILES, r#"{"path":"secrets"}"#),
        asked(names::FILES, r#"{"path":"ai","depth":4}"#),
        asked(names::READ, r#"{"path":"ai/notes.md"}"#),
        asked(names::READ, r#"{"path":"secrets/credentials.json"}"#),
        asked(names::READ, r#"{"path":"ai/credentials.json"}"#),
        asked(names::READ, r#"{"path":"ai/keys/credentials.json"}"#),
        asked(names::READ, r#"{"path":"browser/Default/Cookies"}"#),
        asked(names::READ, r#"{"path":"cli-run/mcp-1.json"}"#),
        asked(names::LOG, "{}"),
        asked(names::RUNS, "{}"),
        asked(names::RUNS, r#"{"id":"c1"}"#),
        asked(names::RUNS, r#"{"id":"camp1"}"#),
        asked(names::RUNS, r#"{"id":"study1"}"#),
        asked(names::PREFS, "{}"),
    ];
    for a in &answers {
        assert!(!a.contains(SECRET) && !a.contains(&desk.token()), "{a}");
    }
    // The leaked copy is withheld in place, the rest of the file read.
    assert!(answers[4].contains("written by mistake") && answers[4].contains(WITHHELD), "{}", answers[4]);
    // The refused folder is named, never opened, and a link never followed.
    let listed = &answers[1];
    assert!(listed.contains("secrets/  [refused: keys or logins]"), "{listed}");
    assert!(!listed.contains("Cookies") && !listed.contains("mcp-1.json"), "{listed}");
    #[cfg(unix)]
    assert!(listed.contains("out  [a link, not followed]"), "{listed}");
}

/// What of a kept value may turn up: a part of one that is a document, and one that a cut goes through.
#[test]
fn a_part_of_a_kept_value_is_withheld_too() {
    let token = format!("madeup-{}-0123456789", ('a'..='z').collect::<String>());
    // One as short as this is looked for whole.
    let short = "kept-k9x2q7w4z1b";
    let desk = FakeDesk::new();
    let document = format!(r#"{{"refresh":"{token}","account":"someone"}}"#);
    desk.more.lock().expect("the keys").extend([document, short.to_string()]);
    *desk.tree.lock().expect("the tree") = Ok(SightNode {
        role: "button".to_string(),
        name: format!("{} {short}", "n".repeat(110)),
        description: format!("{}{short}", "d".repeat(113)),
        ..SightNode::default()
    });
    let tools = tools(&desk);
    let asked = |name: &str, input: &str| ask(&tools, name, input).content;
    // Any eight of its characters in a row.
    let clean = |words: &str| {
        for kept in [token.as_str(), short] {
            for at in 0..=kept.len() - 8 {
                assert!(!words.contains(&kept[at..at + 8]), "{}", words.chars().take(400).collect::<String>());
            }
        }
    };
    let notes = r#"{"path":"ai/notes.md"}"#;
    let lines = "A line of words.\n".repeat(40_000);
    desk.write("ai/notes.md", format!("Sent {token} by mistake.\n{lines}And again: {token}\nend"));
    let read = asked(names::READ, notes);
    assert!(read.contains("by mistake"));
    clean(&read);
    let end = asked(names::READ, r#"{"path":"ai/notes.md","tail":2}"#);
    assert!(end.contains("And again") && end.contains("end"), "{end}");
    clean(&end);
    let tree = asked(names::TREE, "{}");
    assert!(tree.contains("nnn"), "{tree}");
    clean(&tree);
    // As an address writes it, and as JSON does.
    desk.write("ai/notes.md", format!("a={} b={} end", short.replace('-', "%2D"), short.replace('k', "\\u006b")));
    let read = asked(names::READ, notes);
    assert!(read.contains("end") && !read.contains("k9x2q7w4") && !read.contains("9x2q7w4z1b"), "{read}");
    // The end of a file of one line, begun inside a key: Kotlin shows it without its first characters, and here it is not read.
    for last in ["", "\n"] {
        desk.write("ai/notes.md", format!("{short}{}{last}", "x".repeat(4 * 1024 * 1024 - 9 - last.len())));
        let read = asked(names::READ, r#"{"path":"ai/notes.md","tail":5}"#);
        assert!(!read.contains(&short[short.len() - 9..]), "{}", read.chars().take(300).collect::<String>());
    }
    // A crew's words are cut at 80 to 600 characters: the key lies over each of them.
    for cut in [80, 120, 140, 160, 200, 300, 600] {
        for key in [token.as_str(), short] {
            let words = format!("{} {key}", "x".repeat(cut - 13));
            let of = |seq, at, kind: &str| CrewEntry { seq, text: words.clone(), ..CrewEntry::new(at, "t1", kind) };
            let spawned = CrewEntry {
                role: Some("worker".to_string()),
                parent: Some("root".to_string()),
                steps: Some(40),
                ..of(1, 1_000, crew_log::SPAWNED)
            };
            let entries = [
                spawned,
                CrewEntry { text: String::new(), ..of(2, 1_100, crew_log::STARTED) },
                of(3, 1_200, crew_log::PROGRESS),
                of(4, 1_300, crew_log::REPORT),
                CrewEntry { state: Some(crew_log::FAILED.to_string()), ..of(5, 1_400, crew_log::ENDED) },
            ];
            let lines: Vec<String> = entries.iter().map(|e| crew_log::line(e).expect("a line") + "\n").collect();
            desk.write("ai/crews/c1/log-1000.jsonl", lines.concat());
            let crew = asked(names::RUNS, r#"{"id":"c1"}"#);
            assert!(crew.contains("brief: xxx"), "{crew}");
            clean(&crew);
            for (tool, input) in [
                (names::RUNS, "{}"),
                (names::RUNS, r#"{"id":"c1","brief":true}"#),
                (names::STATUS, "{}"),
                (names::DIGEST, "{}"),
            ] {
                clean(&asked(tool, input));
            }
        }
    }
}

#[test]
fn the_measures_read_only_what_the_apps_code_wrote() {
    let all = shipped();
    let measures = &all.iter().find(|(name, _)| name == "neue-core/src/operator/paired_measures.rs").expect("them").1;
    for field in [".failure", ".headline", ".why", ".note", ".answer", ".trace", ".log", ".running", ".words"] {
        let read = measures.match_indices(field).any(|(at, _)| {
            let after = measures[at + field.len()..].chars().next();
            after.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_')
        });
        assert!(!read, "the measures read {field}");
    }
    let writers: Vec<&str> = all
        .iter()
        .filter(|(_, code)| code.contains("RunHours::read(") && code.contains("hours.write()"))
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(writers, ["neue-host/src/health.rs"], "who writes the hours");
}

// ---- what Ai and Claude say to each other (`OperatorChannelLawTest`) -----------------------------------------------------

fn source(name: &str) -> String {
    shipped().into_iter().find(|(of, _)| of == name).unwrap_or_else(|| panic!("no {name}")).1
}

#[test]
fn ais_word_names_no_action_tool_or_argument() {
    let all = claude_tools::all();
    let [tell] = &all[..] else { panic!("one word, and one alone") };
    let Some(Element::Object(asks)) = tell.schema.get("properties") else { panic!("it asks for nothing") };
    let asks: Vec<&str> = asks.entries().map(|(name, _)| name).collect();
    assert_eq!(asks, ["kind", "words"], "nothing Claude could be told to run");
    assert_eq!(tool_tiers::tiers_of(tell, None), [ToolTier::Read], "a word changes nothing");
    assert!(!ai_tools::read_only().contains(&tell.name), "no look-only helper messages Claude");
}

#[test]
fn the_envelope_is_the_codes() {
    let handler = source("neue-pages/src/tools/claude.rs");
    let mut read: Vec<&str> = handler.split("(input, \"").skip(1).filter_map(|rest| rest.split('"').next()).collect();
    read.sort_unstable();
    assert_eq!(read, ["kind", "words"], "of Ai's input only its kind and words are taken");
    assert_eq!(handler.matches("input").count(), 5, "and the rest of it is passed to nothing");
    // Made in one place, from what the app holds.
    let made = source("neue-pages/src/ai/claude.rs");
    assert!(made.contains(r#"from: format!("{AI_FROM}{}/{ROOT}", session.id)"#) && !made.contains("input"));
    let makers = holding(&["neue-core/", "neue-operator/src/inbox.rs"], &["AI_FROM"]);
    assert_eq!(makers, ["neue-pages/src/ai/claude.rs"]);
}

#[test]
fn the_operator_never_speaks_into_ais_conversation_as_the_person() {
    let speaks = ["hands::", "AiState::", ".submit(", ".send(app", "at_the_table(", ".says(app", "Wish::Say"];
    // Whether Ai's setup is open is looked at, and nothing is done to it.
    let looks = |code: &str| code.replace("hands::setting_up(", "");
    let found: Vec<String> = shipped()
        .into_iter()
        .filter(|(name, code)| {
            let code = looks(code);
            name.starts_with("neue-operator/") && speaks.iter().any(|word| code.contains(word))
        })
        .map(|(name, _)| name)
        .collect();
    assert_eq!(found, Vec::<String>::new());
    // Its one way in marks every word as Claude's.
    assert_eq!(holding(&["neue-pages/"], &["claude::says("]), ["neue-operator/src/operate/say.rs"]);
    let state = source("neue-pages/src/ai/state.rs");
    let (_, says) = state.split_once("fn claude_says(").expect("the way in");
    let says = says.split("\n    }\n").next().expect("its body");
    assert_eq!(says.matches("writes_turn(").count(), 1);
    assert!(says.contains("writes_turn(app, words, operator_words::BY)"), "Claude's turn is written as Claude's");
}

#[test]
fn every_operate_tool_has_its_place_under_the_lock() {
    let of = |name: &str| operator_lock::reach(name, None, false, false, false);
    assert_eq!((of(names::RESTART), of(names::NOTE)), (Reach::Unattended, Reach::Narrowing));
    // The lock is asked before any tool runs, and nothing else runs one.
    let operate = source("neue-operator/src/operate/mod.rs");
    let (_, once) = operate.split_once("fn once(").expect("the one way");
    let (lock, tools) = (once.find("lock_handing_over(reach)"), once.find("match name {"));
    assert!(lock.zip(tools).is_some_and(|(lock, tools)| lock < tools));
    assert_eq!(operate.matches("self.once(").count(), 2, "with a request's id and without");
}

#[test]
fn only_a_chat_tells_claude_and_only_the_runs_starter_says_so() {
    let barred = |mode: &str| ai_tools::barred_in(mode).iter().any(|name| name == claude_tools::TELL);
    for mode in ai_modes::ALL {
        assert_eq!(barred(mode.id), mode.id != MODE_CHAT, "{}", mode.id);
    }
    assert!(barred("a mode of a newer build"));
    // A run's calls are given the line where the panel's run is started, and nowhere else.
    let gives = holding(&["neue-pages/src/tools/mod.rs"], &["claude_line: ", "claude_line = Some", ".claude_line ="]);
    assert_eq!(gives, ["neue-runs/src/talk.rs"]);
    let run = source("neue-runs/src/talk.rs");
    assert_eq!((run.matches("lined(").count(), run.matches("lined(calls, stop, None, None)").count()), (4, 1));
    assert!(source("neue-pages/src/tools/claude.rs").contains("caller.claude_line.as_ref()"));
}
