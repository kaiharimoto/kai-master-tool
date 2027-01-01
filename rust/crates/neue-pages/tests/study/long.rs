//! A made-up course of sixty chapters, studied from its address to its exam, and the app ended at any moment of it: nothing is lost, nothing
//! stands twice, and no more is paid for again than the one step that was under way.
//!
//! The app is ended as the system kills one: the files as they are at that moment are all that the next one has. (What a computer that
//! loses its power had not yet put on its disk is not tried.) A moment is any at which the study asks
//! a page, asks its model, or looks at the clock, which it does before each save.

use std::path::{Path, PathBuf};

use super::*;

/// Where an app is ended, and what there was then.
pub struct Ends {
    /// The app's folder, and the one it is kept in as it is at that moment.
    from: PathBuf,
    to: PathBuf,
    /// The moment, counted from one; none, to count them alone.
    at: Option<usize>,
    passed: usize,
    over: bool,
}

fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for file in std::fs::read_dir(from).expect("a folder").flatten() {
        let (from, to) = (file.path(), to.join(file.file_name()));
        if from.is_dir() {
            copied(&from, &to);
        } else {
            std::fs::copy(&from, &to).expect("copied");
        }
    }
}

/// One more moment of the study's, which may be the app's last.
pub fn passes(scene: &Scene) {
    let mut seen = scene.seen.lock().unwrap();
    let Some(ends) = seen.ends.as_mut().filter(|ends| !ends.over) else { return };
    ends.passed += 1;
    if ends.at == Some(ends.passed) {
        copied(&ends.from, &ends.to);
        ends.over = true;
        seen.reached = true;
    }
}

/// The number after `before` in `text`.
fn number_after(text: &str, before: &str) -> i32 {
    let rest = text.split(before).nth(1).unwrap_or_else(|| panic!("no {before} in {text}"));
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or_else(|_| panic!("no number after {before} in {text}"))
}

/// A model that does as its step says: it reads first, looks whether what it would write is there already, and writes what is not.
pub fn thinks(brief: &str, round: usize, request: &TurnRequest) -> Vec<Value> {
    let heard: String = request
        .history
        .iter()
        .flat_map(|turn| &turn.parts)
        .filter_map(|part| if let Part::ToolResult(r) = part { Some(r.content.as_str()) } else { None })
        .collect();
    let asks = |name: &str, input: Value| json!({ "name": name, "input": input });
    let unit = |tool: [&str; 2], key: &str, n: i32| {
        let cites = if key == "chapter" { format!("ch. {n}") } else { format!("replay {n}") };
        let (first, last) = (number_after(brief, "section "), number_after(brief, "through "));
        let title = format!("Lesson of {key} {n}, from section {first}");
        let note = |k: i32| format!("- What section {k} says: hold the ward ({cites} \u{a7}{k}).");
        let noted = |from: i32, to: i32| (from..=to).map(note).collect::<Vec<_>>().join("\n");
        let half = first + (last - first) / 2;
        match round {
            0 => vec![
                asks(tool[0], json!({ key: n, "section": first, "through": last })),
                asks("playbook_search", json!({ "query": title })),
            ],
            1 => vec![asks(tool[1], json!({ key: n, "notes": noted(first, half), "append": true }))],
            2 => {
                let mut all = Vec::new();
                if half < last {
                    all.push(asks(tool[1], json!({ key: n, "notes": noted(half + 1, last), "append": true })));
                }
                if !heard.contains(&title) {
                    let entry = json!({ "kind": "principle", "title": title, "body": format!("Hold the ward, as {cites} says."),
                        "cards": ["Lantern Warden"], "sources": [{ "ref": format!("{cites} \u{a7}{first}") }] });
                    all.push(asks("playbook_write", json!({ "op": "add", "entries": [entry] })));
                }
                all
            }
            _ => Vec::new(),
        }
    };
    let told = |line: String| match round {
        0 => vec![asks("memory_read", json!({ "scope": "guide" }))],
        1 if !heard.contains(&line) => vec![asks("memory", json!({ "action": "add", "scope": "guide", "text": line }))],
        _ => Vec::new(),
    };
    if brief.contains("Step: master chapter ") {
        unit(["course_read", "course_notes"], "chapter", number_after(brief, "master chapter "))
    } else if brief.contains("Step: notes on replay ") {
        unit(["replay_read", "replay_notes"], "replay", number_after(brief, "notes on replay "))
    } else if brief.contains("Step: the course is read and noted") {
        let part = brief.split("this part is the notes of ").nth(1).and_then(|rest| rest.split(" (").next());
        told(part.map_or_else(
            || "Sources: the whole of it (per Ann, Sixty lanterns).".to_string(),
            |part| format!("What {part} teach: hold the ward (per Ann, Sixty lanterns)."),
        ))
    } else if brief.contains("Position (replay ") && round == 0 {
        let plays = json!([{ "card": "Lantern Warden", "action": "Normal Summon" }, { "card": "Lantern Ward", "action": "Activate" }]);
        vec![asks("exam_answer", json!({ "plays": plays, "why": "It baits the answer." }))]
    } else {
        Vec::new()
    }
}

const START: &str = "https://guides.example/ann/sixty";

/// Its pages: so many lessons, some of two parts, some with a picture, a video or a replay.
fn course_of(chapters: i32) -> Value {
    let (_, short, _) = short(&[]);
    let one = &short["site"]["https://guides.example/ben/short/one"];
    let duel = &short["site"][format!("{REPLAY}41001-70037037")];
    let mut site = serde_json::Map::new();
    let links: Vec<Value> = (1..=chapters).map(|n| json!([format!("Lantern {n}"), format!("{START}/{n}")])).collect();
    let page = |title: &str, body: &str| {
        format!("<html><head><title>{title}</title></head><body><h1>{title}</h1>{body}</body></html>")
    };
    site.insert(
        START.into(),
        json!({ "title": "Sixty lanterns", "html": page("Sixty lanterns", "<p>By Ann.</p>"), "links": links }),
    );
    for n in 1..=chapters {
        let long = if n % 10 == 0 { 1_800 } else { 50 };
        let section = |k: i32| {
            let words = (0..long).map(|i| format!("ward{}", (i * 7 + k * n) % 97)).collect::<Vec<_>>().join(" ");
            format!("<h2>Why {n}.{k}</h2><p>{words}</p>")
        };
        let title = format!("Lantern {n}");
        let mut of = json!({ "title": title, "html": page(&title, &(1..=3).map(section).collect::<String>()) });
        if n % 12 == 0 {
            of["pictures"] = one["pictures"].clone();
        }
        if n % 15 == 0 {
            let mut shown = film(
                &json!({ "captions": [[0.0, heard_words(0, 120, "written")], [280.0, "And that is all of it."]] }),
            );
            shown["duration"] = 300.0.into();
            of["video"] = shown;
        }
        if n % 5 == 0 {
            let id = format!("{REPLAY}{}-{}", 61_000 + n, 7 * n);
            of["links"] = json!([["The duel", id]]);
            let mut duel = duel.clone();
            // Each against somebody else, so that one player is in the most of them.
            duel["sent"] = text(&duel, "sent").replace("\"Ben\"", &format!("\"Rival {n}\"")).into();
            site.insert(id, duel);
        }
        site.insert(format!("{START}/{n}"), of);
    }
    let mut given = short;
    (given["start"], given["site"], given["model"], given["thinks"]) =
        (START.into(), site.into(), json!([]), true.into());
    given
}

/// What a run came to.
struct Went {
    left: BTreeMap<String, Vec<String>>,
    /// How many times its model was asked, and how many pages it opened.
    asked: usize,
    opened: usize,
    passed: usize,
    course: course::Course,
    sat: Vec<ExamRun>,
}

fn counts(played: &Played) -> (usize, usize) {
    let seen = played.0.seen.lock().unwrap();
    let of = |what: &[&str]| seen.log.iter().filter(|l| what.iter().any(|w| l["did"] == *w)).count();
    (of(&["a step", "answered"]), of(&["opened", "received"]))
}

/// The study and its exam, to the end, from wherever they are.
fn to_the_end(w: &mut Window, played: &Played) {
    settle(w, played, "the end", |w| !runs(w));
    let its = course(w);
    assert_eq!(its.state, CourseState::Done, "{}", its.note);
    // The person asks for the exam where it was not finished.
    if studies(w, |s, _| s.exam_results("lantern-deck")).is_empty() {
        studies(w, |s, app| s.sit(app, &its, false));
        settle(w, played, "the exam's end", |w| !studies(w, |s, _| s.exam()).running);
    }
}

/// From the address to the exam; the app ended at its `at`th moment, where there is one, and another opened on what it left.
fn goes(cards: &CardIndex, given: &Value, at: Option<usize>) -> Went {
    let (played, mut w) = begun(cards, given, None);
    let kept = tempfile::tempdir().expect("a folder");
    let to = kept.path().join("data");
    let from = root_of(&w).file_path("ai").expect("its place").parent().expect("a folder").to_path_buf();
    played.0.seen.lock().unwrap().ends = Some(Ends { from, to: to.clone(), at, passed: 0, over: false });
    let over = |played: &Played| played.0.seen.lock().unwrap().reached;
    // As `begins`, but that the app may end before the login, or as it begins.
    assert!(studies(&mut w, |s, app| s.prepare(app, START)).is_some(), "not prepared");
    settle(&mut w, &played, "the login", |w| over(&played) || studies(w, |s, _| s.shown().awaiting_login));
    if !over(&played) {
        studies(&mut w, Studies::begin);
        settle(&mut w, &played, "the end of the study", |w| over(&played) || !runs(w));
    }
    if !over(&played) {
        let its = course(&mut w);
        studies(&mut w, |s, app| s.sit(app, &its, false));
        settle(&mut w, &played, "the exam's end", |w| over(&played) || !studies(w, |s, _| s.exam()).running);
    }
    let (mut asked, mut opened) = counts(&played);
    let passed = played.0.seen.lock().unwrap().ends.as_ref().expect("counted").passed;
    if over(&played) {
        study::shut(&mut w.hands.app);
        settle(&mut w, &played, "its end", |w| !runs(w) && !studies(w, |s, _| s.exam()).running);
        drop(w);
        // Another app, which knows what the disk does.
        let (next, mut again) = {
            let (next, bare) = begun(cards, given, None);
            drop(bare);
            let root = DataRoot::open_at(&to).expect("the app's folder");
            let again = opens(cards, &next, Some(root));
            (next, again)
        };
        studies(&mut again, Studies::reopen);
        goes_on(&mut again, &next);
        to_the_end(&mut again, &next);
        let more = counts(&next);
        (asked, opened) = (asked + more.0, opened + more.1);
        w = again;
    }
    let its = course(&mut w);
    let sat = studies(&mut w, |s, _| s.exam_results("lantern-deck"));
    Went { left: lines_of(&root_of(&w), &its.id), asked, opened, passed, course: its, sat }
}

/// Ended before the person had logged in and pressed Begin, it is theirs to press yet; and before there was a course, to give its address.
fn goes_on(w: &mut Window, played: &Played) {
    let Some(its) = studies(w, |s, _| s.courses().into_iter().next()) else {
        begins(w, played, START);
        return;
    };
    if its.state == CourseState::Paused {
        studies(w, Studies::resume);
        settle(w, played, "the login or the study", |w| runs(w) || studies(w, |s, _| s.shown().awaiting_login));
        // Begin is there only while a login is waited for.
        if studies(w, |s, _| s.shown().awaiting_login) {
            studies(w, Studies::begin);
        }
    }
}

/// Ai's files as they are, but for the course's own name and for what counts a run itself: when it was and what it spent.
fn lines_of(root: &DataRoot, id: &str) -> BTreeMap<String, Vec<String>> {
    let mut all = BTreeMap::new();
    for file in root.files("ai").expect("listed") {
        if file.starts_with("ai/traces/") || file.ends_with("pace.txt") {
            continue;
        }
        let read = root.read(&file).expect("read");
        let said = String::from_utf8(read).unwrap_or_else(|picture| sum(picture.as_bytes()));
        let said = said.replace(id, "<course>");
        let own = |line: &&str| !["\"spent\"", "\"loads"].iter().any(|own| line.contains(own));
        let lines = said.lines().filter(own).map(untimed).collect();
        all.insert(file.replace(id, "<course>"), lines);
    }
    all
}

/// A line with each time in milliseconds said the same.
fn untimed(line: &str) -> String {
    let mut out = String::new();
    for part in line.split_inclusive(|c: char| !c.is_ascii_digit()) {
        let digits = part.trim_end_matches(|c: char| !c.is_ascii_digit());
        out += if digits.len() == 13 { "<ms>" } else { digits };
        out += &part[digits.len()..];
    }
    out
}

/// What a run that was ended left otherwise than one that was not: a file, and its first line that differs.
fn lost(whole: &Went, ended: &Went) -> Vec<String> {
    let none = Vec::new();
    let paths: std::collections::BTreeSet<&String> = whole.left.keys().chain(ended.left.keys()).collect();
    let differs = |path: &&String| {
        let (a, b) = (whole.left.get(*path).unwrap_or(&none), ended.left.get(*path).unwrap_or(&none));
        let at = (0..a.len().max(b.len())).find(|i| a.get(*i) != b.get(*i))?;
        let line = |of: &Vec<String>| of.get(at).map(|line| line.chars().take(160).collect::<String>());
        Some(format!("{path}:{at} ({} lines, {})\n   whole {:?}\n   ended {:?}", a.len(), b.len(), line(a), line(b)))
    };
    paths.iter().filter_map(differs).collect()
}

/// The app ended at so many moments, spread over the whole of it: what each run lost, had twice or paid for again.
fn ended_at(chapters: i32, moments: usize) {
    let (cards, _) = scenes();
    let given = course_of(chapters);
    let began = Instant::now();
    let whole = goes(&cards, &given, None);
    println!(
        "{chapters} chapters: {} asked, {} opened, {} moments, {} sat, {:?}",
        whole.asked,
        whole.opened,
        whole.passed,
        whole.sat.len(),
        began.elapsed()
    );
    assert_eq!(whole.course.chapters.len(), usize::try_from(chapters).unwrap());
    assert!(whole.sat.len() == 1 && !whole.sat[0].answers.is_empty(), "{:?}", whole.sat);
    let moments = moments.min(whole.passed);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let wrong = Mutex::new(Vec::new());
    let most = std::env::var("NEUE_STUDY_AT").ok().and_then(|at| at.parse().ok());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from).min(4) {
            scope.spawn(|| {
                loop {
                    let n = next.fetch_add(1, Ordering::SeqCst);
                    if n >= moments {
                        return;
                    }
                    let at = most.unwrap_or(1 + (whole.passed - 1) * n / (moments - 1).max(1));
                    let ended = goes(&cards, &given, Some(at));
                    let (asked, opened) =
                        (ended.asked.saturating_sub(whole.asked), ended.opened.saturating_sub(whole.opened));
                    let mut found = lost(&whole, &ended);
                    // A step is four rounds at the most here, and a page is opened again with the browser.
                    if asked > 4 || opened > 2 {
                        found.push(format!("{asked} asked and {opened} opened once more"));
                    }
                    println!("at {at}: {asked} asked and {opened} opened once more, {} files differ", found.len());
                    if !found.is_empty() {
                        wrong.lock().unwrap().push(format!("== ended at {at}\n{}", found.join("\n")));
                    }
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{} of {moments}\n{}", wrong.len(), wrong.join("\n\n"));
}

#[test]
fn a_course_goes_on_wherever_the_app_was_ended() {
    ended_at(10, 24);
}

/// The same of sixty chapters and forty moments: some minutes, so by hand.
#[test]
#[ignore = "takes some minutes"]
fn a_course_of_sixty_chapters_goes_on_wherever_the_app_was_ended() {
    ended_at(60, 40);
}

/// Every moment there is of a short one.
#[test]
#[ignore = "takes some minutes"]
fn a_course_goes_on_from_every_moment() {
    ended_at(10, usize::MAX);
}
