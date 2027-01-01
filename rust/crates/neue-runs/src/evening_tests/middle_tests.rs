//! What each kind of connection does in the middle of an answer: cut off at each of its lines and inside each, by a line that closes and by one
//! that breaks, answered with nothing, with the same call twice, refused on the way. The conversation holds: nothing is sent after it that a
//! provider refuses, no tool is run twice for one call, no call is run that was not whole, and an answer that came whole is kept.

use std::collections::BTreeMap;

use super::*;

/// How a line ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ends {
    /// As a server that has said all it has to say.
    Closes,
    /// Before all it promised was sent.
    Breaks,
    /// It is left open, and nothing more comes.
    StaysOpen,
}

fn sent(body: &str, ends: Ends) -> Vec<u8> {
    let more = match ends {
        Ends::Closes => "Connection: close\r\n".to_string(),
        Ends::Breaks | Ends::StaysOpen => format!("Connection: close\r\nContent-Length: {}\r\n", body.len() + 100),
    };
    format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n{more}\r\n{body}").into_bytes()
}

/// The `n`th answer from here on is `of` what it would have been, and `ends` so.
fn bends(models: &Models, n: usize, ends: Ends, of: impl Fn(&str) -> String + Send + Sync + 'static) {
    let left = AtomicI64::new(i64::try_from(n).expect("few"));
    let bend = move |stream: &str| {
        (left.fetch_sub(1, Ordering::SeqCst) == 0).then(|| (sent(&of(stream), ends), ends == Ends::StaysOpen))
    };
    *models.bends.lock().expect("held") = Some(Arc::new(bend));
}

/// A question, and the three things the model does for it: reads, writes a note of its own, and says so.
fn notes() -> Mind {
    Arc::new(|body, tools| {
        let asked = body.matches("How many lanterns, time ").count();
        match tools {
            0 => call("get_deck", json!({})),
            1 => call(
                "memory",
                json!({ "action": "add", "scope": "agent", "text": format!("Lantern {asked} hangs by the door.") }),
            ),
            _ => words("There are three, and a fourth by the door."),
        }
    })
}

fn rests(app: &mut App) {
    app.until("it is over", |app| app.ai(|ai| (!ai.running() && ai.waiting().is_empty()).then_some(())));
}

/// Of `talk`: each call was answered once, and one that ran had its words whole.
fn holds(talk: &AiSession) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut results: BTreeMap<(usize, String), usize> = BTreeMap::new();
    for (n, turn) in talk.turns.iter().enumerate() {
        for call in turn.tool_uses() {
            let answers = talk.turns.iter().skip(n + 1).take(1).flat_map(ChatTurn::tool_results);
            let answers: Vec<_> = answers.filter(|r| r.id == call.id).collect();
            let last = n + 1 == talk.turns.len();
            if answers.len() != usize::from(!last) {
                wrong.push(format!("turn {n}: {} has {} answers", call.name, answers.len()));
            }
            let whole = call.name != "memory" || call.input.get("text").is_some();
            if answers.iter().any(|r| !r.is_error) && !whole {
                wrong.push(format!("turn {n}: {} was run without its words", call.name));
            }
            *results.entry((n, call.id.clone())).or_default() += 1;
        }
    }
    wrong.extend(results.iter().filter(|(_, n)| **n > 1).map(|(at, _)| format!("two calls by one id: {at:?}")));
    wrong
}

fn on_each(then: impl Fn(&str, &mut App, &Models)) {
    for on in ["like", "wire", "advised"] {
        let models = Models::serve(notes());
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        if on == "advised" {
            app.host.app.update_settings(|s| {
                let mut advised = s.ai.connections[1].clone();
                (advised.id, advised.label, advised.model) =
                    ("advised".into(), "advised".into(), "claude-sonnet-4-6".into());
                advised.advisor = "claude-opus-4-6".into();
                s.ai.connections.push(advised);
            });
            Secrets::new(folder.root().clone(), None).put(&secret_name("advised"), "sk-planted-4d1b").expect("kept");
        }
        hands::use_connection(&mut app.host.app, on);
        then(on, &mut app, &models);
    }
}

/// Every place an answer can be cut at: after each line of it, and in the middle of each.
fn places(stream: &str) -> Vec<usize> {
    let mut out = vec![0];
    let mut from = 0;
    for line in stream.split_inclusive('\n') {
        if line.trim().len() > 1 {
            out.push(stream.floor_char_boundary(from + line.len() / 2));
        }
        from += line.len();
        out.push(from);
    }
    // The last is no cut.
    out.pop();
    out
}

/// Cut off anywhere, by a line that closes and by one that breaks: the person goes on, and it is as if nothing had been.
///
/// Every seventh place, each time from another on; `NEUE_CUTS` asks for all of them, which takes some minutes.
#[test]
fn an_answer_cut_off_anywhere_spoils_nothing() {
    let step = if std::env::var_os("NEUE_CUTS").is_some() { 1 } else { 7 };
    on_each(|on, app, models| {
        let mut wrong = Vec::new();
        for (at, (nth, ends)) in (0..3).flat_map(|n| [(n, Ends::Closes), (n, Ends::Breaks)]).enumerate() {
            let at = if step == 1 { 0 } else { at };
            let through = Arc::new(AtomicI64::new(-1));
            for place in (at..).step_by(step) {
                let all = through.clone();
                bends(models, nth, ends, move |stream| {
                    let places = places(stream);
                    all.store(i64::try_from(places.len()).expect("few"), Ordering::SeqCst);
                    stream[..places[place.min(places.len() - 1)]].to_string()
                });
                hands::new_chat(&mut app.host.app);
                app.says(&format!("How many lanterns, time {place}?"));
                rests(app);
                app.says("Go on");
                let talk = app.answered();
                let at = format!("{on}, answer {nth}, place {place}, {ends:?}");
                wrong.extend(holds(&talk).into_iter().map(|w| format!("{at}: {w}")));
                wrong.extend(
                    models.wrong.lock().expect("held").drain(..).map(|w| format!("{at}: refused: {}", take(&w, 300))),
                );
                let said = talk
                    .turns
                    .iter()
                    .filter(|t| t.person_words().iter().any(|w| w.contains("How many lanterns")))
                    .count();
                if said != 1 {
                    wrong.push(format!("{at}: what the person said is there {said} times"));
                }
                if i64::try_from(place + step).expect("few") >= through.load(Ordering::SeqCst) {
                    println!("{on}, answer {nth}, {ends:?}: of {} places", through.load(Ordering::SeqCst));
                    break;
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    });
}

/// All of it came, and then the line broke, or was left open: it is an answer like any other, and asked for once.
#[test]
fn an_answer_that_came_whole_is_kept_however_its_line_ends() {
    on_each(|on, app, models| {
        for (nth, ends) in (0..3).flat_map(|n| [(n, Ends::Breaks), (n, Ends::StaysOpen)]) {
            let asked = models.asked.lock().expect("asked").len();
            // Some say why an answer ended, and not that it did.
            let ending = if ends == Ends::Breaks { "data: [DONE]\n\n" } else { "nothing" };
            bends(models, nth, ends, move |stream| stream.replace(ending, ""));
            hands::new_chat(&mut app.host.app);
            let began = Instant::now();
            app.says("How many lanterns, time 1?");
            rests(app);
            let (talk, why) = app.ai(|ai| (ai.session().cloned().expect("it"), ai.wrong().map(String::from)));
            let at = format!("{on}, answer {nth}, {ends:?}");
            assert_eq!(why, None, "{at}");
            assert_eq!(
                talk.turns.last().map(ChatTurn::text).as_deref(),
                Some("There are three, and a fourth by the door."),
                "{at}"
            );
            assert_eq!(models.asked.lock().expect("asked").len() - asked, 3, "{at}");
            assert!(began.elapsed() < Duration::from_secs(5), "{at}: {:?}", began.elapsed());
            assert_eq!(holds(&talk), Vec::<String>::new(), "{at}");
        }
    });
}

fn events(of: &[(&str, Value)]) -> String {
    let all = of.iter().map(|(kind, of)| {
        let mut of = of.clone();
        of["type"] = json!(kind);
        format!("event: {kind}\ndata: {of}\n\n")
    });
    all.collect()
}

fn begun() -> (&'static str, Value) {
    let message = json!({ "id": "m", "type": "message", "role": "assistant", "model": "lamp", "content": [], "usage": { "input_tokens": 9, "output_tokens": 0 } });
    ("message_start", json!({ "message": message }))
}

fn ended(why: &str) -> [(&'static str, Value); 2] {
    [
        ("message_delta", json!({ "delta": { "stop_reason": why }, "usage": { "output_tokens": 5 } })),
        ("message_stop", json!({})),
    ]
}

fn block(n: usize, of: &Value, delta: Option<Value>) -> Vec<(&'static str, Value)> {
    let mut out = vec![("content_block_start", json!({ "index": n, "content_block": of }))];
    out.extend(delta.map(|delta| ("content_block_delta", json!({ "index": n, "delta": delta }))));
    out.push(("content_block_stop", json!({ "index": n })));
    out
}

fn a_note(id: &str, n: usize) -> Vec<(&'static str, Value)> {
    let words = json!({ "action": "add", "scope": "agent", "text": "Said twice." }).to_string();
    block(
        n,
        &json!({ "type": "tool_use", "id": id, "name": "memory", "input": {} }),
        Some(json!({ "type": "input_json_delta", "partial_json": words })),
    )
}

fn said(n: usize, text: &str) -> Vec<(&'static str, Value)> {
    block(n, &json!({ "type": "text", "text": "" }), Some(json!({ "type": "text_delta", "text": text })))
}

/// Answers no server should give, and some do: each by its name, for Anthropic's wire and for the others'.
#[allow(clippy::too_many_lines)] // One after another.
fn odd() -> Vec<(&'static str, String, String)> {
    let anthropic = |blocks: Vec<Vec<(&'static str, Value)>>, why: &str| {
        let all: Vec<_> = [begun()].into_iter().chain(blocks.into_iter().flatten()).chain(ended(why)).collect();
        events(&all)
    };
    let openai = |deltas: &[Value], why: Value| {
        let mut out = deltas.iter().fold(String::new(), |out, delta| {
            out + &format!("data: {}\n\n", json!({ "choices": [{ "delta": delta }] }))
        });
        out += &format!(
            "data: {}\n\ndata: [DONE]\n\n",
            json!({ "choices": [{ "delta": {}, "finish_reason": why }], "usage": { "prompt_tokens": 9, "completion_tokens": 5 } })
        );
        out
    };
    let note = |id: &str, n: usize| {
        let words = json!({ "action": "add", "scope": "agent", "text": "Said twice." }).to_string();
        json!({ "index": n, "id": id, "function": { "name": "memory", "arguments": words } })
    };
    let calls = |all: Vec<Value>| json!({ "tool_calls": all });
    let word = |text: &str| json!({ "content": text });
    vec![
        ("nothing at all", String::new(), String::new()),
        ("no block", anthropic(vec![], "end_turn"), openai(&[], json!("stop"))),
        ("an empty word", anthropic(vec![said(0, "")], "end_turn"), openai(&[word("")], json!("stop"))),
        ("a blank word", anthropic(vec![said(0, "  \n")], "end_turn"), openai(&[word("  \n")], json!("stop"))),
        (
            "one call twice",
            anthropic(vec![a_note("t1", 0), a_note("t2", 1)], "tool_use"),
            openai(&[calls(vec![note("c1", 0), note("c2", 1)])], json!("tool_calls")),
        ),
        (
            // Anthropic names each call for itself; some of the others do not.
            "one call twice by one id",
            anthropic(vec![a_note("t1", 0), a_note("t2", 1)], "tool_use"),
            openai(&[calls(vec![note("c1", 0), note("c1", 1)])], json!("tool_calls")),
        ),
        (
            "a call without a name",
            anthropic(
                vec![block(
                    0,
                    &json!({ "type": "tool_use", "id": "t1", "name": "", "input": {} }),
                    Some(json!({ "type": "input_json_delta", "partial_json": "{}" })),
                )],
                "tool_use",
            ),
            openai(
                &[calls(vec![json!({ "index": 0, "id": "c1", "function": { "name": "", "arguments": "{}" } })])],
                json!("tool_calls"),
            ),
        ),
        (
            // Others than Anthropic say of a call that the answer ends there.
            "calls, and that it has ended",
            anthropic(vec![a_note("t1", 0)], "tool_use"),
            openai(&[calls(vec![note("c1", 0)])], json!("stop")),
        ),
        (
            "too long in a call",
            anthropic(vec![said(0, "First"), a_note("t1", 1)], "max_tokens"),
            openai(&[word("First"), calls(vec![note("c1", 0)])], json!("length")),
        ),
        ("refused with nothing said", anthropic(vec![], "refusal"), openai(&[], json!("content_filter"))),
        (
            "refused with an empty word",
            anthropic(vec![said(0, "")], "refusal"),
            openai(&[word("")], json!("content_filter")),
        ),
        (
            "refused in the middle",
            anthropic(vec![said(0, "The lanterns")], "refusal"),
            openai(&[word("The lanterns")], json!("content_filter")),
        ),
        (
            "refused in a call",
            anthropic(vec![said(0, "The lanterns"), a_note("t1", 1)], "refusal"),
            openai(&[word("The lanterns"), calls(vec![note("c1", 0)])], json!("content_filter")),
        ),
        (
            "a reason nobody knows",
            anthropic(vec![said(0, "Three.")], "because"),
            openai(&[word("Three.")], json!("because")),
        ),
        (
            "an error in the middle",
            events(
                &[begun()]
                    .into_iter()
                    .chain(said(0, "The"))
                    .chain([("error", json!({ "error": { "type": "overloaded_error", "message": "busy" } }))])
                    .collect::<Vec<_>>(),
            ),
            format!(
                "data: {}\n\ndata: {}\n\n",
                json!({ "choices": [{ "delta": { "content": "The" } }] }),
                json!({ "error": { "message": "busy", "type": "server_error", "code": 503 } })
            ),
        ),
        (
            "an error before a word",
            events(&[("error", json!({ "error": { "type": "invalid_request_error", "message": "no" } }))]),
            format!("data: {}\n\n", json!({ "error": { "message": "no", "code": 400 } })),
        ),
        (
            "a page of the web",
            "<html><head><title>Sign in</title></head></html>".into(),
            "<html><head><title>Sign in</title></head></html>".into(),
        ),
    ]
}

/// The person is told something, what they said is there once, and the conversation goes on.
#[test]
fn an_answer_no_server_should_give_spoils_nothing() {
    on_each(|on, app, models| {
        let mut wrong = Vec::new();
        for (what, anthropic, openai) in odd() {
            let odd = if on == "like" { openai } else { anthropic };
            bends(models, 0, Ends::Closes, move |_| odd.clone());
            hands::new_chat(&mut app.host.app);
            app.says("How many lanterns, time 1?");
            rests(app);
            let (talk, why, notice) = app.ai(|ai| {
                (ai.session().cloned().expect("it"), ai.wrong().map(String::from), ai.notice().map(String::from))
            });
            let last = talk.turns.last().map(ChatTurn::text).unwrap_or_default();
            println!("{on}: {what}: {} turns, {last:?}, wrong {why:?}, notice {notice:?}", talk.turns.len());
            if what.starts_with("refused with") && (last != "I can't help with that one." || notice.is_some()) {
                wrong.push(format!("{on}: {what}: {last:?}, {notice:?}"));
            }
            if last.trim().is_empty() && why.is_none() && notice.is_none() {
                wrong.push(format!("{on}: {what}: nobody is told"));
            }
            app.says("Go on");
            let talk = app.answered();
            wrong.extend(holds(&talk).into_iter().map(|w| format!("{on}: {what}: {w}")));
            wrong.extend(
                models
                    .wrong
                    .lock()
                    .expect("held")
                    .drain(..)
                    .map(|w| format!("{on}: {what}: refused: {}", take(&w, 300))),
            );
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    });
}

/// Where the day's clock is, in nanoseconds more than it should be: for the process whose clock it is.
#[cfg(target_os = "linux")]
const PLACES: [i64; 6] = [0, 3_600, -3_600, 0, 86_400, -3_600];

/// The app whose clock is put forward and back while it asks: three questions, each with a note and an agent of its own.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "begun by the test that turns its clock"]
fn the_app_whose_clock_is_turned() {
    let (Ok(folder), Ok(at), Ok(on)) = (std::env::var(FOLDER), std::env::var(MODELS), std::env::var(SCENE)) else {
        return;
    };
    let mut app = App::opens(&DataRoot::open_at(Path::new(&folder)).expect("its folder"), &at);
    if std::env::var(PLANS).is_err() {
        hands::use_connection(&mut app.host.app, &on);
    }
    for n in 0..3 {
        app.says(&format!("How many lanterns, time {n}?"));
        let talk = app.answered();
        let said =
            talk.turns.iter().filter(|t| t.person_words().iter().any(|w| w.contains("How many lanterns"))).count();
        assert_eq!((holds(&talk), said), (Vec::new(), n + 1));
        println!("tokens {}", talk.usage.input + talk.usage.output);
    }
    app.nobody_is_left_at_work();
    let crew = app.crew_logs("");
    assert!(crew.iter().flat_map(|c| &c.tasks).all(|t| t.state == TaskState::Done), "{crew:#?}");
    app.runs.crews().settle();
    // Each run's trace has a time it can have taken.
    app.until("the traces written", |app| (app.traced() > 0).then_some(()));
    println!("traced {}", app.traced());
    app.closes();
    println!("over");
}

/// The computer's clock is put an hour forward, back, and a day forward, as often as a model is asked: no answer is lost or given up on, no agent
/// is taken for one that stands still, and what it cost is what it was.
#[cfg(target_os = "linux")]
#[test]
fn a_clock_that_is_put_right_in_an_answer_spoils_nothing() {
    use std::os::unix::fs::FileExt;
    let tools = tempfile::tempdir().expect("a folder");
    let warp = tools.path().join("clock.so");
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools/rewrite/walk_clock.c");
    let cc = Command::new("cc").args(["-shared", "-fPIC", "-O1", "-o"]).arg(&warp).arg(from).arg("-ldl").status();
    if !cc.is_ok_and(|s| s.success()) {
        return;
    }
    for on in ["like", "wire", "claude-code", "codex"] {
        let turned = tools.path().join(on);
        std::fs::write(&turned, 0_i64.to_ne_bytes()).expect("written");
        let file = std::fs::OpenOptions::new().write(true).open(&turned).expect("there");
        let (asked, by_day) = (AtomicI64::new(0), evening());
        let models = Models::serve(Arc::new(move |body, tools| {
            let n = usize::try_from(asked.fetch_add(1, Ordering::SeqCst)).expect("few");
            let to = PLACES[n % PLACES.len()] * 1_000_000_000;
            file.write_all_at(&to.to_ne_bytes(), 0).expect("turned");
            by_day(body, tools)
        }));
        let mut home = Home::new();
        let plans = plans::Plans::installed(&models);
        if on.starts_with('c') {
            home.plan = Some((plans.base().to_path_buf(), on.to_string()));
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("a clock").as_nanos().to_string();
        let out = Command::new(std::env::current_exe().expect("this program"))
            .args(["evening_tests::middle_tests::the_app_whose_clock_is_turned", "--exact", "--ignored", "--nocapture"])
            .env(FOLDER, &home.at)
            .env(MODELS, &models.at)
            .env(SCENE, on)
            .envs(home.planned())
            .env("LD_PRELOAD", &warp)
            .env("WALK_CLOCK_WALL", &now)
            .env("WALK_CLOCK_BEGINS", &now)
            .env("WALK_CLOCK_TURNED", &turned)
            .output()
            .expect("begun");
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success() && said.contains("over"), "{on}: {said}");
        models.refused_nothing();
        let gave = models.gave.load(Ordering::SeqCst);
        assert!(said.contains(&format!("traced {gave}\n")), "{on}: {gave} were given: {said}");
    }
}
