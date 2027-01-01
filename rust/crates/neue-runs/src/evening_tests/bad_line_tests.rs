//! An evening with Ai over a bad line, by both wires: a third of the answers is cut, comes twice, is garbled, or is somebody else's page. The model
//! writes three things down for each question. None is written twice, no question is lost or asked twice, nothing is sent that a provider
//! refuses, and where an answer did not come whole the person is told.
//!
//! A longer one: `NEUE_EVENINGS=20 cargo test -p neue-runs --lib bad_line`.

use super::*;

/// How many of a hundred answers go wrong while the line is bad.
const BAD: usize = 35;
const HEAD: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";

/// Numbers that are the same for the same seed.
struct Dice(u64);

impl Dice {
    fn up_to(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 20).expect("a number") % most.max(1)
    }
}

/// Two things are written down at once, then a third, and then it is said.
fn writes_down() -> Mind {
    Arc::new(|body, _| {
        let asked = body.rfind("Lamp number ").unwrap_or_default();
        let since = &body[asked..];
        let lamp: String = since.chars().filter(char::is_ascii_digit).take(3).collect();
        let answered = since.matches("tool_call_id").count() + since.matches("tool_use_id").count();
        let note = |n: usize| {
            let text = format!("Lamp {lamp} hangs on hook {n} in the hall");
            json!({ "name": "memory", "input": { "action": "add", "scope": "agent", "text": text } })
        };
        match answered {
            0 => vec![json!({ "text": "I write two down." }), note(0), note(1)],
            1 | 2 => vec![note(2)],
            _ => words(&format!("Written down, {lamp}.")),
        }
    })
}

/// What the line makes of `stream`, by the dice; nothing where it comes as it was sent.
fn spoilt(dice: &mut Dice, bad: usize, stream: &str) -> Option<Vec<u8>> {
    let (wrong, kind, cut) = (dice.up_to(100) < bad, dice.up_to(9), dice.up_to(stream.len()));
    let cut = (0..=cut).rev().find(|at| stream.is_char_boundary(*at)).unwrap_or_default();
    let (before, after) = stream.split_at(cut);
    let said = match kind {
        _ if !wrong => return None,
        0..=2 => format!("{HEAD}{before}"),
        3 => format!("{HEAD}{stream}{stream}"),
        4 => "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n<html>Sign in to this network</html>".into(),
        5 => "HTTP/1.1 503 Service Unavailable\r\nRetry-After: 0\r\nConnection: close\r\n\r\n<html>busy</html>".into(),
        6 => format!("{HEAD}{before}data: {{\"half\":\n\n{after}"),
        7 => String::new(),
        _ => {
            let long = stream.len();
            format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {long}\r\nConnection: close\r\n\r\n{before}")
        }
    };
    Some(said.into_bytes())
}

/// What went wrong in the evening `seed` on the connection `on`.
fn evening_of(seed: u64, on: &str) -> Vec<String> {
    let (models, folder) = (Models::serve(writes_down()), DataRoot::scratch().expect("a folder"));
    let (dice, bad) = (Mutex::new(Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)), Arc::new(AtomicI64::new(0)));
    let line = Arc::clone(&bad);
    let bend = move |stream: &str| {
        let bad = usize::try_from(line.load(Ordering::SeqCst)).expect("few");
        spoilt(&mut dice.lock().expect("held"), bad, stream).map(|said| (said, false))
    };
    *models.bends.lock().expect("held") = Some(Arc::new(bend));
    let mut app = App::opens(folder.root(), &models.at);
    hands::use_connection(&mut app.host.app, on);
    let mut wrong = Vec::new();
    for round in 0..10 {
        bad.store(i64::try_from(BAD).expect("few"), Ordering::SeqCst);
        app.says(&format!("Lamp number {round:03}"));
        app.until("it is over", |app| app.ai(|ai| (!ai.running() && ai.waiting().is_empty()).then_some(())));
        bad.store(0, Ordering::SeqCst);
        let memory = app.root.read("ai/MEMORY.md").unwrap_or_default();
        let memory = String::from_utf8(memory).expect("words");
        let written = [0, 1, 2].map(|n| memory.matches(&format!("Lamp {round:03} hangs on hook {n} ")).count());
        if written.iter().any(|times| *times > 1) {
            wrong.push(format!("round {round}: written down {written:?} times"));
        }
        // An answer that did not come whole is said to be so; one that did says all there was.
        let (told, last) = app.ai(|ai| {
            let last = ai.session().and_then(|talk| talk.turns.last().map(ChatTurn::text)).unwrap_or_default();
            (ai.wrong().is_some() || ai.notice().is_some(), last)
        });
        if !told && last == "I write two down." {
            wrong.push(format!("round {round}: it ends in its middle with nothing said"));
        }
        if app.ai(|ai| ai.wrong().is_some()) {
            app.says("Go on");
            app.answered();
        }
        let turns = app.ai(|ai| ai.session().expect("a conversation").turns.clone());
        for n in 0..=round {
            let asked = format!("Lamp number {n:03}");
            let holds = |turn: &&ChatTurn| turn.person_words().iter().any(|words| words.contains(&asked));
            let times = turns.iter().filter(holds).count();
            if times != 1 {
                wrong.push(format!("round {round}: {asked} is there {times} times"));
            }
        }
    }
    wrong.extend(models.wrong.lock().expect("wrong").iter().map(|why| format!("a provider refuses: {why}")));
    wrong.into_iter().map(|why| format!("evening {seed} on {on}, {why}")).collect()
}

#[test]
fn nothing_is_done_twice_or_lost_by_an_evening_over_a_bad_line() {
    let many = std::env::var("NEUE_EVENINGS").ok().and_then(|many| many.parse().ok()).unwrap_or(1);
    let wrong: Vec<String> =
        (1..=many).flat_map(|seed| ["like", "wire"].map(|on| evening_of(seed, on))).flatten().collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
