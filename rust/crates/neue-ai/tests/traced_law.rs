//! Every run of Ai's that is traced has its model's calls counted though they are stopped (LATER 39): whoever begins a trace hands the
//! model it asks to `counted` or `counts`, or a call that was cut off would be in no trace again.

use std::fs;
use std::path::Path;

/// How a trace is begun, and how a model is counted, with the white space gone.
const BEGINS: &str = "races.begin(";
const COUNTS: [&str; 2] = [".counted(", ".counts("];

fn files(folder: &Path, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&path).expect("a source");
            let code: String = text.lines().filter(|l| !neue_core::kotlin::trim(l).starts_with("//")).collect();
            out.push((path.display().to_string(), code.split_whitespace().collect()));
        }
    }
}

/// What asks a model for something, with the white space gone: a turn of one, a loop round one, a request on a key.
const ASKS: [&str; 6] = [
    ".turn(&request,",
    ".turn(request,",
    ".turn_with(request,",
    "gent.run(&mut",
    "run.run(&mut",
    "Ask::new(Place::Model,",
];

/// How what a file asks of a model comes to be counted.
enum Is {
    /// It begins the trace.
    Begins,
    /// It is given one, or what it stands round is traced by whoever asked for it.
    Given(&'static str),
    /// It is in none, and why.
    Not(&'static str),
}

/// Every file that asks a model for anything on a key or a plan of the person's, in how many places, and how that comes into the traces, which *What Ai has cost*
/// and the day's count are read from.
const ALL: &[(&str, usize, Is)] = &[
    ("neue-ai/src/talk.rs", 4, Is::Begins),
    ("neue-ai/src/crews/agent.rs", 1, Is::Begins),
    ("neue-ai/src/helper.rs", 2, Is::Begins),
    ("neue-ai/src/helping.rs", 3, Is::Begins),
    ("neue-ai/src/asking.rs", 1, Is::Begins),
    ("neue-ai/src/scores.rs", 2, Is::Begins),
    ("neue-pages/src/lab/run.rs", 2, Is::Given("Ways::model hands it one with its model")),
    ("neue-pages/src/study/step.rs", 1, Is::Given("Ways::model hands it one with its model")),
    ("neue-pages/src/pages/duel/matches.rs", 3, Is::Given("Connect::traces, a cue a run: a match, a table's seat")),
    ("neue-pages/src/lounge/speaker.rs", 1, Is::Given("Reach::traces, a word a run")),
    ("neue-ai/src/counted.rs", 3, Is::Given("it stands round a model for whoever traces it")),
    ("neue-ai/src/crews/beside.rs", 1, Is::Given("it stands round one that helping.rs or a check traces")),
    (
        "neue-ai/src/anthropic.rs",
        1,
        Is::Given(
            "the wire, which whoever holds it traces; a batch of it is sleep/deep.rs's as its answers are read: one nobody reads again, its deck deleted or its key gone, was paid for and is in no trace",
        ),
    ),
    ("neue-ai/src/open_ai.rs", 1, Is::Given("the wire, which whoever holds it traces")),
    (
        "neue-ai/src/offers.rs",
        1,
        Is::Not("one ping, before the connection is there to count it on: some hundred tokens"),
    ),
    ("neue-ai/src/gemini.rs", 1, Is::Not("a list of models, which costs nothing")),
];

/// Whoever asks a model for something is traced, or stands in [`ALL`] with why not.
#[test]
fn whatever_is_paid_for_is_in_the_traces() {
    let mut all = Vec::new();
    for of in ["neue-ai", "neue-runs", "neue-pages", "neue-operator", "neue-app", "neue-android", "neue-host"] {
        files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(of).join("src"), &mut all);
    }
    all.retain(|(name, _)| !name.contains("tests"));
    let asks = |code: &String| ASKS.iter().any(|a| code.contains(a));
    let unnamed: Vec<_> = all
        .iter()
        .filter(|(name, code)| asks(code) && !ALL.iter().any(|(of, ..)| name.replace('\\', "/").ends_with(of)))
        .map(|(name, _)| name)
        .collect();
    assert!(unnamed.is_empty(), "these ask a model, and nothing says how that is counted: {unnamed:#?}");
    for (of, places, is) in ALL {
        let (_, code) = all.iter().find(|(name, _)| name.replace('\\', "/").ends_with(of)).expect(of);
        let now: usize = ASKS.iter().map(|a| code.matches(a).count()).sum();
        assert_eq!(now, *places, "{of} asks a model in so many places: is each of them counted?");
        match is {
            Is::Begins => assert!(code.contains(BEGINS), "{of} begins no trace"),
            Is::Given(how) | Is::Not(how) => assert!(how.len() > 10 && !code.contains(BEGINS), "{of}: {how}"),
        }
    }
    let (_, batch) = all.iter().find(|(name, _)| name.replace('\\', "/").ends_with("sleep/deep.rs")).expect("it");
    assert!(batch.contains(".results(") && batch.contains("traces().begin("), "what a batch answered is traced");
}

#[test]
fn whoever_traces_a_run_counts_its_calls() {
    let mut all = Vec::new();
    for of in ["neue-ai", "neue-runs", "neue-pages", "neue-operator", "neue-app"] {
        files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(of).join("src"), &mut all);
    }
    let begins: Vec<_> = all.iter().filter(|(_, code)| code.contains(BEGINS)).collect();
    assert!(begins.len() >= 8, "it still finds them: {}", begins.len());
    let lets_go: Vec<_> = begins.iter().filter(|(_, code)| !COUNTS.iter().any(|c| code.contains(c))).collect();
    assert!(lets_go.is_empty(), "{:?}", lets_go.iter().map(|(name, _)| name).collect::<Vec<_>>());
}
