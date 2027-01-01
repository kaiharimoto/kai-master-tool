//! Good samples made bad: from one seed the same bad ones each time, so what is found is found again.
//!
//! A few of each door's run with the other tests. The long run is by hand, with another seed and as many as there is time
//! for: `NEUE_HURT_SEED=7 NEUE_HURT_CASES=20000 cargo test --release -p neue-pages --test lounge_host hurt`, and of every
//! lane's own samples `cargo test --release -p neue-lanes --test hurt -- --ignored --nocapture`. The first run's seeds were
//! 1 to 4 (2026-12-24).

/// `NEUE_HURT_SEED`: what the bad ones are made from.
#[must_use]
pub fn seed() -> u64 {
    named("NEUE_HURT_SEED").unwrap_or(1)
}

/// `NEUE_HURT_CASES`: how many of them, and `few` where nobody says.
#[must_use]
pub fn cases(few: usize) -> usize {
    named("NEUE_HURT_CASES").and_then(|n| usize::try_from(n).ok()).unwrap_or(few)
}

fn named(name: &str) -> Option<u64> {
    std::env::var(name).ok()?.parse().ok()
}

/// The texts of a lane's samples that are documents: every one that begins as JSON does, or is longer than a line.
///
/// # Panics
///
/// When the committed fixtures do not read.
#[must_use]
pub fn documents(lane: &str) -> Vec<String> {
    fn within(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::String(s) if s.starts_with(['{', '[']) || s.contains('\n') => out.push(s.clone()),
            serde_json::Value::Array(all) => all.iter().for_each(|v| within(v, out)),
            serde_json::Value::Object(all) => all.values().for_each(|v| within(v, out)),
            _ => {}
        }
    }
    let dir = crate::committed_dir();
    let manifest = crate::read_manifest(&dir).expect("the fixtures' list");
    let lane = crate::load_lane(&dir, &manifest, lane).expect("a lane");
    let mut out = Vec::new();
    lane.cases.iter().for_each(|case| within(&case.input, &mut out));
    out
}

/// `SplitMix64`: no draw of it is anybody's secret.
#[derive(Debug, Clone)]
pub struct Dice(pub u64);

impl Dice {
    /// The next of its numbers.
    pub fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// One of `n`; nought of none.
    pub fn of(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { usize::try_from(self.draw() % n as u64).unwrap_or(0) }
    }

    /// One of `of`, which holds one.
    pub fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.of(of.len())]
    }
}

/// How deep a nest is made: past any stack.
const DEEP: usize = 100_000;
/// How often a part is said again.
const MANY: usize = 2_000;

/// Numbers at their ends, and what is no number.
const NUMBERS: &[&str] = &[
    "0",
    "-0",
    "-1",
    "1",
    "255",
    "256",
    "65535",
    "65536",
    "2147483647",
    "2147483648",
    "-2147483648",
    "-2147483649",
    "4294967295",
    "4294967296",
    "9223372036854775807",
    "9223372036854775808",
    "-9223372036854775808",
    "18446744073709551615",
    "99999999999999999999999999",
    "0.5",
    "-0.0",
    "1e308",
    "1e400",
    "-1e400",
    "1e-400",
    "1e9",
    "NaN",
    "Infinity",
    "-Infinity",
    "0x7fffffff",
    "1000000000",
];

/// Values in the place of a value.
const VALUES: &[&str] = &["null", "true", "[]", "{}", "\"\"", "[null]", "{\"\":null}", "\"x\"", "[[]]", "nul", "\"1\""];

/// Words that mean something to somebody.
const WORDS: &[&str] = &[
    "\\ud800",
    "\\udc00",
    "\\ud800\\ud800",
    "\\u0000",
    "\\n",
    "../",
    "..\\\\",
    "/etc/passwd",
    "C:\\\\",
    "\u{202e}",
    "\u{feff}",
    "e\u{301}",
    "\u{1f468}\u{200d}\u{1f469}",
    "\u{130}",
    "\u{df}",
    "\u{fb03}",
    "%s%n",
    "%00",
    "&#x110000;",
    "&#0;",
    "```",
    "[[",
    "]]",
    "{{",
    "\u{7f}",
    "\u{85}",
    "\u{2028}",
    "'",
    "\\\"",
    "<script>",
    "$1",
    "\\\\",
    "\u{0}",
    "\r",
    "#main",
    "!side",
    "--",
    ";",
    "|",
    ":",
];

/// Where a number is written in `text`, or a value of JSON begins after a colon, a comma or a bracket.
fn numbers(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let (mut out, mut at) = (Vec::new(), 0);
    while at < bytes.len() && out.len() < 4_000 {
        if bytes[at].is_ascii_digit() {
            let from = at;
            while at < bytes.len() && (bytes[at].is_ascii_digit() || bytes[at] == b'.') {
                at += 1;
            }
            out.push((if from > 0 && bytes[from - 1] == b'-' { from - 1 } else { from }, at));
        } else {
            at += 1;
        }
    }
    out
}

/// Where a value of JSON stands: from after its colon, comma or bracket to its end.
fn values(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let (mut starts, mut out, mut at) = (Vec::new(), Vec::new(), 0);
    while at < bytes.len() && out.len() < 4_000 {
        match bytes[at] {
            b'"' => {
                let from = at;
                at += 1;
                while at < bytes.len() && bytes[at] != b'"' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
                at = (at + 1).min(bytes.len());
                if bytes.get(at) != Some(&b':') {
                    out.push((from, at));
                }
                continue;
            }
            b'{' | b'[' => starts.push(at),
            b'}' | b']' => {
                if let Some(from) = starts.pop() {
                    out.push((from, at + 1));
                }
            }
            c if c.is_ascii_alphanumeric() || c == b'-' => {
                let from = at;
                while at < bytes.len() && !b",}] \n\r\t\"".contains(&bytes[at]) {
                    at += 1;
                }
                out.push((from, at));
                continue;
            }
            _ => {}
        }
        at += 1;
    }
    out
}

fn floor(text: &str, mut at: usize) -> usize {
    at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn put(text: &str, (from, to): (usize, usize), new: &str) -> String {
    let (from, to) = (floor(text, from), floor(text, to));
    format!("{}{new}{}", &text[..from], &text[to.max(from)..])
}

/// `text` changed in one way; `other` is another good one, of whom a part may be put into it.
fn once(d: &mut Dice, text: &str, other: &str) -> String {
    let at = floor(text, d.of(text.len() + 1));
    let (values, numbers) = (values(text), numbers(text));
    match d.of(22) {
        0 | 1 if !numbers.is_empty() => put(text, *d.pick(&numbers), d.pick(NUMBERS)),
        2..=5 if !values.is_empty() => {
            let new = if d.of(2) == 0 { d.pick(NUMBERS) } else { d.pick(VALUES) };
            put(text, *d.pick(&values), new)
        }
        // A value out of one place in another's.
        6 | 7 if !values.is_empty() => {
            let theirs = self::values(other);
            let from =
                if theirs.is_empty() || d.of(2) == 0 { (text, *d.pick(&values)) } else { (other, *d.pick(&theirs)) };
            let new = from.0.get(from.1.0..from.1.1).unwrap_or("null").to_string();
            put(text, *d.pick(&values), &new)
        }
        // A value said twice, and gone.
        8 if !values.is_empty() => {
            let v = *d.pick(&values);
            let own = text.get(v.0..v.1).unwrap_or("0").to_string();
            put(text, v, &format!("{own},{own}"))
        }
        9 if !values.is_empty() => put(text, *d.pick(&values), ""),
        10 | 11 => put(text, (at, at), d.pick(WORDS)),
        12 => {
            let to = floor(text, at + d.of(40));
            put(text, (at, to), "")
        }
        13 => text[..at].to_string(),
        14 => {
            let to = floor(text, at + 1 + d.of(60));
            let part = text[at..to].to_string();
            put(text, (at, at), &part)
        }
        15 => {
            let c = char::from_u32(u32::try_from(d.of(0x300)).unwrap_or(0)).unwrap_or('?');
            put(text, (at, at + 1), &c.to_string())
        }
        16 => {
            let theirs = floor(other, d.of(other.len() + 1));
            format!("{}{}", &text[..at], &other[theirs..])
        }
        17 => text.replace('\n', if d.of(2) == 0 { "\r\n" } else { "" }),
        18 => {
            let (from, to) = (floor(text, d.of(text.len() + 1)), at);
            let part = text[from.min(to)..from.max(to)].to_string();
            put(text, (at, at), &part)
        }
        _ => put(text, (at, at), d.pick(NUMBERS)),
    }
}

/// `text` changed a few times over.
pub fn bad(d: &mut Dice, text: &str, other: &str) -> String {
    let mut out = text.to_string();
    for _ in 0..=d.of(3) {
        out = once(d, &out, other);
    }
    out
}

/// The large ones: nested past any stack, a part said thousands of times over, a word without an end, and thousands of keys.
pub fn large(d: &mut Dice, text: &str) -> String {
    let values = values(text);
    let at = if values.is_empty() { (0, text.len()) } else { *d.pick(&values) };
    let own = text.get(at.0..at.1).filter(|own| own.len() < 400).unwrap_or("0").to_string();
    // Nested past any stack only where JSON is read.
    let deep = if text.starts_with(['{', '[']) { DEEP } else { 5_000 };
    let new = match d.of(9) {
        0 => "[".repeat(deep),
        1 => format!("{}{}", "[".repeat(deep), "]".repeat(deep)),
        2 => "{\"a\":".repeat(deep),
        3 => format!("[{own}{}]", format!(",{own}").repeat(MANY.min(4_000_000 / (own.len() + 1)))),
        4 => format!(
            "\"{}\"",
            d.pick(&["a", "a ", "\u{e9}", "[", "*", "(", "`", "\\n", "1", "#", "|", "- ", "\u{1f600}", "<", "&", "]"])
                .repeat(20_000)
        ),
        5 => {
            let keys: Vec<String> =
                (0..MANY * 5).map(|i| format!("\"k{i}\":{}", if own.len() < 20 { &own } else { "0" })).collect();
            format!("{{{}}}", keys.join(","))
        }
        // Outside of JSON: a line, a mark or a word of it over and over.
        6 => {
            return format!(
                "{text}{}",
                d.pick(&[
                    "\n", "a", " ", "1\n", "#\n", "[", "(", "*", "_", "`", "|", ">", "- a\n", "<a ", "&", "\\", "\"",
                    "1,"
                ])
                .repeat(20_000)
            );
        }
        7 => {
            let line =
                text.lines().nth(d.of(text.lines().count())).filter(|l| l.len() < 200).unwrap_or("a").to_string();
            return format!("{text}\n{}", format!("{line}\n").repeat(MANY));
        }
        _ => d.pick(&["(", "-", "!", "a(", "{", "sqrt(", "<", "[[", "1+"]).repeat(deep),
    };
    put(text, at, &new)
}

/// `file` made bad in a few of its bytes: some turned, a piece gone or said twice, its end cut off, and the lengths it tells
/// of itself told as far more than is there.
///
/// # Panics
///
/// Never.
#[must_use]
pub fn bytes(d: &mut Dice, file: &[u8]) -> Vec<u8> {
    let mut out = file.to_vec();
    for _ in 0..=d.of(3) {
        let (at, more) = (d.of(out.len() + 1), d.of(64));
        let to = (at + more).min(out.len());
        match d.of(9) {
            0 | 1 => {
                if let Some(byte) = out.get_mut(at) {
                    *byte ^= 1 << d.of(8);
                }
            }
            2 => out.truncate(at),
            3 => drop(out.drain(at..to)),
            4 => {
                let piece = out[at..to].to_vec();
                out.splice(at..at, piece);
            }
            // A length, near a mark the file has: a zip's own, or a picture's.
            5..=7 => {
                let marks: [&[u8]; 8] = [b"PK", b"IHDR", b"IDAT", b"\xff\xc0", b"\xff\xda", b"RIFF", b"VP8", b"GIF8"];
                let mark = *d.pick(&marks);
                let found: Vec<usize> =
                    out.windows(mark.len()).enumerate().filter(|(_, w)| *w == mark).map(|(i, _)| i).collect();
                let from = if found.is_empty() { at } else { *d.pick(&found) + mark.len() + d.of(46) };
                let lie = [&[0xff; 4][..], &[0; 4], &[0x7f, 0xff, 0xff, 0xff], &[0xff, 0xff], &[0, 0, 0x40, 0]];
                for (i, byte) in d.pick(&lie).iter().enumerate() {
                    if let Some(there) = out.get_mut(from + i) {
                        *there = *byte;
                    }
                }
            }
            _ => out
                .splice(at..to, (0..more).map(|_| u8::try_from(d.of(256)).unwrap_or(0)).collect::<Vec<_>>())
                .for_each(drop),
        }
    }
    out
}

/// One of the `good` documents made bad, a large one of every twelve.
#[must_use]
pub fn spoilt(d: &mut Dice, good: &[String]) -> String {
    let (one, other) = (d.pick(good).clone(), d.pick(good).clone());
    if d.of(12) == 0 { large(d, &one) } else { bad(d, &one, &other) }
}

/// What a number is told as in its place: fewer than none, far more than is there, and the ends of what a number is kept in.
const TOLD: [i64; 6] = [-1, 100_000, 10_000_000, 2_147_483_647, -2_147_483_648, i64::MAX];

/// `document` with each number in it, or the place of one, told as something else: one at a time, and one of each kind, by the
/// names that lead to it. Each with those names. Whoever wrote it may tell of anything; nobody has to believe it.
#[must_use]
pub fn told(document: &str) -> Vec<(String, String)> {
    fn within(v: &serde_json::Value, at: &str, kind: &str, out: &mut Vec<(String, String)>) {
        match v {
            serde_json::Value::Number(_) | serde_json::Value::Null => {
                if out.iter().all(|(_, known)| known != kind) {
                    out.push((at.to_string(), kind.to_string()));
                }
            }
            serde_json::Value::Array(all) => {
                all.iter().enumerate().for_each(|(i, v)| within(v, &format!("{at}/{i}"), &format!("{kind}/"), out));
            }
            serde_json::Value::Object(all) => all.iter().for_each(|(k, v)| {
                let named = if k.parse::<i64>().is_ok() { "#" } else { k };
                let step = k.replace('~', "~0").replace('/', "~1");
                within(v, &format!("{at}/{step}"), &format!("{kind}/{named}"), out);
            }),
            _ => {}
        }
    }
    let Ok(whole) = serde_json::from_str::<serde_json::Value>(document) else { return Vec::new() };
    let mut places = Vec::new();
    within(&whole, "", "", &mut places);
    let mut out = Vec::new();
    for (at, kind) in places {
        for told in TOLD {
            let mut other = whole.clone();
            if let Some(place) = other.pointer_mut(&at) {
                *place = told.into();
                out.push((format!("{kind} = {told}"), other.to_string()));
            }
        }
    }
    out
}

/// How many of a list or a text a model says that says anything.
const SAID: usize = 100_000;

/// `input` with one thing in it as nobody would say it, by the tool's own `schema`: each number told as another, and each text
/// and list of a hundred thousand. Each with the way to it.
#[must_use]
pub fn too_far(schema: &serde_json::Value, input: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
    far(schema, input, true)
}

/// The numbers of [`too_far`] alone: its texts and lists of a hundred thousand take longer to make than most calls to answer.
#[must_use]
pub fn numbers_too_far(schema: &serde_json::Value, input: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
    far(schema, input, false)
}

fn far(schema: &serde_json::Value, input: &serde_json::Value, long: bool) -> Vec<(String, serde_json::Value)> {
    let mut out = Vec::new();
    let kind = schema["type"].as_str().unwrap_or_default();
    match kind {
        "integer" | "number" => out.extend(TOLD.iter().map(|n| (format!(" = {n}"), serde_json::Value::from(*n)))),
        "string" if long && schema["enum"].is_null() => {
            let word = input.as_str().filter(|s| !s.is_empty() && s.len() < 60).unwrap_or("Lantern Warden");
            out.push((" long".into(), format!("{word}\n").repeat(SAID).into()));
            out.push((" one word".into(), "a".repeat(SAID).into()));
        }
        "array" => {
            let first = input.get(0).cloned().unwrap_or_else(|| made(&schema["items"]));
            for (at, one) in far(&schema["items"], &first, long) {
                let mut all = input.as_array().cloned().unwrap_or_default();
                if all.is_empty() {
                    all.push(one);
                } else {
                    all[0] = one;
                }
                out.push((format!("/{at}"), all.into()));
            }
            if long {
                out.push((" many".into(), vec![first; SAID].into()));
            }
        }
        "object" => {
            for (key, of) in schema["properties"].as_object().into_iter().flatten() {
                for (at, one) in far(of, &input[key], long) {
                    let mut whole = input.as_object().cloned().unwrap_or_default();
                    whole.insert(key.clone(), one);
                    out.push((format!("/{key}{at}"), whole.into()));
                }
            }
        }
        _ => {}
    }
    out
}

/// [`too_far`], of a schema and an input as they are written.
///
/// # Panics
///
/// One is not JSON.
#[must_use]
pub fn too_far_written(schema: &str, input: &str) -> Vec<(String, String)> {
    let read = |text: &str| serde_json::from_str::<serde_json::Value>(text).expect("JSON");
    too_far(&read(schema), &read(input)).into_iter().map(|(at, input)| (at, input.to_string())).collect()
}

/// The least a schema takes.
fn made(schema: &serde_json::Value) -> serde_json::Value {
    match schema["type"].as_str().unwrap_or_default() {
        "integer" | "number" => 1.into(),
        "boolean" => true.into(),
        "array" => serde_json::Value::Array(Vec::new()),
        "object" => {
            let of = schema["properties"].as_object().into_iter().flatten();
            serde_json::Value::Object(of.map(|(key, of)| (key.clone(), made(of))).collect())
        }
        _ => schema["enum"][0].as_str().unwrap_or("Lantern Warden").into(),
    }
}

/// What the system says of this process's memory, in megabytes, where it does.
fn held(what: &str) -> u64 {
    let told = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = told.lines().find(|l| l.starts_with(what)).unwrap_or_default();
    line.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1024
}

/// Whether [`weighed`] can say anything of memory here.
#[must_use]
pub fn weighs() -> bool {
    held("VmHWM") > 0
}

/// What `does` came to, how long it took, and how many megabytes more than before the whole process held at its most.
pub fn weighed<T>(does: impl FnOnce() -> T) -> (T, std::time::Duration, u64) {
    let before = held("VmRSS");
    // The most held is counted from now on.
    let _ = std::fs::write("/proc/self/clear_refs", "5");
    let begun = std::time::Instant::now();
    let came = does();
    let took = begun.elapsed();
    (came, took, held("VmHWM").saturating_sub(before))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_number_is_told_as_every_other() {
        let of = told(r#"{"a":[{"n":1},{"n":2,"m":null}],"b":{"7":3,"8":4},"c":"5"}"#);
        let kinds: Vec<_> = of.iter().step_by(TOLD.len()).map(|(kind, _)| kind.as_str()).collect();
        assert_eq!(kinds, ["/a//n = -1", "/a//m = -1", "/b/# = -1"]);
        assert_eq!(of[1].1, r#"{"a":[{"n":100000},{"m":null,"n":2}],"b":{"7":3,"8":4},"c":"5"}"#);
        assert!(told("no document").is_empty());
    }

    #[test]
    fn a_tool_is_asked_too_much_of_everything_it_takes() {
        let of: &str = r#"{"type":"object","properties":{"n":{"type":"integer"},"of":{"type":"string","enum":["a"]},
            "ops":{"type":"array","items":{"type":"object","properties":{"word":{"type":"string"}}}}}}"#;
        let all = too_far(&serde_json::from_str(of).expect("JSON"), &serde_json::json!({"of":"a"}));
        let ways: Vec<_> = all.iter().map(|(at, _)| at.as_str()).filter(|at| !at.contains(" = ")).collect();
        assert_eq!(ways, ["/ops//word long", "/ops//word one word", "/ops many"]);
        assert_eq!(all.len(), 3 + TOLD.len());
        assert!(all.iter().all(|(_, input)| input["of"] == "a"));
        assert_eq!(all.last().expect("one").1["ops"].as_array().expect("a list").len(), SAID);
        let numbers = numbers_too_far(&serde_json::from_str(of).expect("JSON"), &serde_json::json!({"of":"a"}));
        assert_eq!(numbers, all.into_iter().filter(|(at, _)| at.contains(" = ")).collect::<Vec<_>>());
    }

    #[test]
    fn what_takes_much_memory_is_seen_to() {
        let (long, _, more) = weighed(|| vec![1_u8; 200 << 20].len());
        assert!(long == 200 << 20 && (!weighs() || more > 100), "{more} MB");
    }
}
