//! What a fixture of `:neue`'s own holds, read: its cards, and its texts said the same on every run and every machine.

use std::collections::{BTreeMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use neue_core::deck::legality;
use neue_core::json::{self, Element, Object};
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::model::card::{Attribute, BanStatus, Card, CardId};
use neue_pages::library::{self, day};
use serde_json::Value;

/// As the exporter writes what is given.
pub const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

pub fn stored<T: Typed>(text: &str) -> T {
    kotlinx::decode(text, &JSON).unwrap_or_else(|why| panic!("{why:?} in {text}"))
}

pub fn text<'a>(of: &'a Value, key: &str) -> &'a str {
    of[key].as_str().unwrap_or_default()
}

pub fn string(of: &Value, key: &str) -> Option<String> {
    of[key].as_str().map(String::from)
}

pub fn number(of: &Value, key: &str) -> Option<i32> {
    of[key].as_i64().map(|n| i32::try_from(n).expect("a number"))
}

pub fn codes(of: &Value, key: &str) -> Vec<CardId> {
    let all = of[key].as_array().map(Vec::as_slice).unwrap_or_default();
    all.iter().map(|n| CardId(i32::try_from(n.as_i64().expect("a code")).expect("a code"))).collect()
}

/// `input` read again as the app reads it, its keys in their order.
pub fn object(value: &str) -> Object {
    match json::parse(value).expect("JSON") {
        Element::Object(o) => o,
        other => panic!("not an object: {other:?}"),
    }
}

/// The words of a list, none where there is no list.
pub fn strings(of: &Value, key: &str) -> Vec<String> {
    of[key].as_array().into_iter().flatten().filter_map(|w| Some(w.as_str()?.to_string())).collect()
}

pub fn card(of: &Value) -> Card {
    let status = |key| BanStatus::value_of(text(of, key)).expect("a status");
    Card {
        id: CardId(number(of, "id").expect("an id")),
        name: text(of, "name").into(),
        type_name: text(of, "type").into(),
        frame_type: text(of, "frame").into(),
        description: text(of, "text").into(),
        race: string(of, "race"),
        attribute: Attribute::from_api(of["attribute"].as_str()),
        atk: number(of, "atk"),
        def: number(of, "def"),
        level: number(of, "level"),
        link_value: number(of, "link"),
        link_markers: strings(of, "arrows"),
        pendulum_scale: number(of, "scale"),
        archetype: string(of, "archetype"),
        tcg_ban_status: status("tcg"),
        ocg_ban_status: status("ocg"),
        alternate_ids: codes(of, "alternates"),
        konami_id: number(of, "konami"),
        tcg_date: string(of, "tcgDate"),
        ocg_date: string(of, "ocgDate"),
        formats: of["formats"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().into()).collect(),
        genesys_points: number(of, "points"),
        ..Card::default()
    }
}

/// An id made as a call ran, a moment and today said the same whenever this runs, as the exporter says them.
pub struct Same {
    pub ids: Vec<String>,
    pub today: String,
    /// What a presentation, a slide and what is on it are called: a letter and eight more, as many a word is, so known by their
    /// files.
    pub own: HashSet<String>,
    /// The days near today, by what each is said as; none for a scene whose days are its own.
    pub near: Vec<(String, String)>,
}

/// `text` with `<ago 5000>` as the moment that long ago, and `<fill 9>` as that many letters.
pub fn filled(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('<') {
        out += before;
        let token = after.split_once('>').and_then(|(token, left)| {
            let (word, n) = token.split_once(' ')?;
            let n: i64 = n.parse().ok()?;
            match word {
                "ago" => Some(((library::now() - n).to_string(), left)),
                "fill" => Some(("x".repeat(usize::try_from(n).ok()?), left)),
                _ => None,
            }
        });
        let (said, left) = token.unwrap_or_else(|| ("<".into(), after));
        out += &said;
        rest = left;
    }
    out + rest
}

/// The day `n` days from today.
pub fn in_days(n: i64) -> String {
    day(library::now() + n * 86_400_000)
}

/// `does`, begun and ended on one day of the computer's: played again from its beginning where a midnight came into it, for what says
/// the days as they were when it began. What went wrong on a day that did not turn is said as ever.
pub fn in_one_day<R>(mut does: impl FnMut() -> R) -> R {
    loop {
        let begun = in_days(0);
        let came = catch_unwind(AssertUnwindSafe(&mut does));
        if in_days(0) == begun {
            return came.unwrap_or_else(|why| resume_unwind(why));
        }
    }
}

/// The days about today as a scene near it says them, written and read.
pub fn near() -> Vec<(String, String)> {
    let one = |n: i64| {
        let iso = in_days(n);
        let read = legality::readable(&iso);
        [(iso, format!("<today{n:+}>")), (read, format!("<the day{n:+}>"))]
    };
    (-60..=60).filter(|n| *n != 0).flat_map(one).collect()
}

/// `text` with every `from` that does not end a longer number said as `to`.
pub fn said(text: &str, from: &str, to: &str) -> String {
    let mut out = String::new();
    let mut last = 0;
    for (at, _) in text.match_indices(from) {
        if !text[..at].ends_with(|c: char| c.is_ascii_alphanumeric()) {
            out += &text[last..at];
            out += to;
            last = at + from.len();
        }
    }
    out + &text[last..]
}

/// `text`, which was said today, as a scene near any day says it: [`today`] the other way.
pub fn any_day(text: &str) -> String {
    let near = near().iter().fold(text.to_string(), |t, (day, token)| said(&t, day, token));
    said(&near, &in_days(0), "<today>")
}

/// A near scene's words as they are today.
pub fn today(text: &str) -> String {
    let filled = near()
        .iter()
        .filter(|(_, token)| text.contains(token))
        .fold(text.to_string(), |t, (day, token)| t.replace(token, day));
    filled.replace("<today>", &in_days(0))
}

impl Same {
    pub fn new(today: String, near: Vec<(String, String)>) -> Self {
        Self { ids: Vec::new(), today, own: HashSet::new(), near }
    }

    /// Every id the presentations kept in `state` hold.
    pub fn knows(&mut self, state: &BTreeMap<String, String>) {
        for text in state.iter().filter(|(key, _)| key.starts_with("file present/")).map(|(_, text)| text) {
            for (at, key) in ["\"id\":", "\"group\":"].iter().flat_map(|key| text.match_indices(key)) {
                let Some(id) =
                    neue_core::kotlin::trim_start(&text[at + key.len()..]).strip_prefix('"').and_then(|t| t.get(..10))
                else {
                    continue;
                };
                if id.ends_with('"') && owned(&id[..9]) {
                    self.own.insert(id[..9].to_string());
                }
            }
        }
    }

    /// A deck's rules, with the plans Ai saved in the order their matchups were first told of: the file has them by their ids, which are new
    /// each time.
    pub fn rules(&self, raw: &str) -> String {
        const WROTE: &str = "\"wrote\":{";
        let Some((before, plans)) = raw.split_once(WROTE) else { return raw.to_string() };
        let Some(plans) = plans.strip_suffix("}}") else { return raw.to_string() };
        let mut all: Vec<&str> = plans.split_inclusive('}').map(|one| one.trim_start_matches(',')).collect();
        let told = |one: &&str| self.ids.iter().position(|id| one[1..].starts_with(id.as_str())).unwrap_or(usize::MAX);
        all.sort_by_key(told);
        format!("{before}{WROTE}{}}}}}", all.join(","))
    }

    pub fn text(&mut self, raw: &str) -> String {
        let mut out = String::new();
        let mut rest = raw;
        let mut before = ' ';
        while let Some(c) = rest.chars().next() {
            let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
            let own = rest.get(..9).is_some_and(|id| self.own.contains(id)).then_some((9, false));
            let made = if word(before) { None } else { made(rest).or(own) };
            if let Some((len, moment)) = made
                && !rest[len..].starts_with(word)
            {
                if moment {
                    out += "<ms>";
                } else {
                    let id = &rest[..len];
                    let at = self.ids.iter().position(|have| have == id).unwrap_or_else(|| {
                        self.ids.push(id.to_string());
                        self.ids.len() - 1
                    });
                    out += &format!("<id {}>", at + 1);
                }
                before = '>';
                rest = &rest[len..];
                continue;
            }
            out.push(c);
            before = c;
            rest = &rest[c.len_utf8()..];
        }
        let out = took(&printed(&hashed(&out)))
            .replace(&self.today, "<today>")
            .replace(&legality::readable(&self.today), "<the day>");
        let out = weekday(&out);
        self.near.iter().filter(|(day, _)| out.contains(day)).fold(out.clone(), |t, (day, token)| said(&t, day, token))
    }
}

/// `text` with the day of the week beside today's date left out, as a conversation's context has it.
fn weekday(text: &str) -> String {
    const TODAY: &str = "<today> (";
    let mut parts = text.split(TODAY);
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        out += TODAY;
        let rest = part.split_once(')').filter(|(day, _)| {
            let letters = day.strip_suffix("day").unwrap_or_default();
            letters.starts_with(|c: char| c.is_ascii_uppercase())
                && letters[1..].bytes().all(|b| b.is_ascii_lowercase())
                && letters.len() > 1
        });
        match rest {
            Some((_, rest)) => out = out + "<weekday>)" + rest,
            None => out += part,
        }
    }
    out
}

/// `text` with the hashes Ai's packages are let in by left out: each is of a file that says when it was written.
fn hashed(text: &str) -> String {
    let mut parts = text.split('"');
    let mut out = parts.next().unwrap_or_default().to_string();
    let parts: Vec<&str> = parts.collect();
    for (at, part) in parts.iter().enumerate() {
        let opens = |part: &&str| part.strip_prefix(':').is_some_and(|rest| rest.trim_ascii() == "{");
        let of = parts.get(at + 1).is_some_and(opens) && parts.get(at + 2) == Some(&"gates");
        let hash = part.len() == 64 && part.bytes().all(|b| b.is_ascii_hexdigit());
        out.push('"');
        out += if of && hash { "<hash>" } else { part };
    }
    out
}

/// `text` with the prints of a skill's versions left out, in their files' names and beside them: each is of a file that says when it was written.
fn printed(text: &str) -> String {
    const NAME: &str = "/<ms>-";
    let hex = |s: &str| s.bytes().all(|b| b.is_ascii_hexdigit());
    let mut parts = text.split(NAME);
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        out += NAME;
        let whole = |rest: &str| rest.strip_prefix("\":\"").and_then(|hash| hash.get(..64)).is_some_and(hex);
        match part.split_once(".json") {
            Some((name, rest)) if name.len() == 12 && hex(name) => {
                out += "<print>.json";
                out += &if whole(rest) { format!("\":\"<print>{}", &rest[67..]) } else { rest.to_string() };
            }
            _ => out += part,
        }
    }
    out
}

/// `text` with the time put into each run a World keeps that says none: one of less than a millisecond is kept without it,
/// since that is the field's default, and whether a run is that quick is the computer's doing.
fn at_once(text: &str) -> String {
    let mut runs = text.split("\"run\":{");
    let mut out = runs.next().unwrap_or_default().to_string();
    for run in runs {
        // The fields that are written before the time.
        let mut from = 0;
        for field in ["\"lang\":\"", "\"path\":\""] {
            if let Some(end) = run[from..].strip_prefix(field).and_then(|rest| rest.find("\",")) {
                from += field.len() + end + 2;
            }
        }
        if run[from..].starts_with("\"ok\":false,") {
            from += "\"ok\":false,".len();
        }
        let (before, after) = run.split_at(from);
        let time = match after {
            _ if after.starts_with("\"ms\":") => "",
            _ if after.starts_with('}') => "\"ms\":0",
            _ => "\"ms\":0,",
        };
        out += &format!("\"run\":{{{before}{time}{after}");
    }
    out
}

/// `text` with how long a run took left out: a World's "in 12 ms", the Mapper's "engine moves in 0.6 s", `"ms":12`.
fn took(text: &str) -> String {
    let mut out = at_once(text);
    for (before, after) in [("in ", &[" ms"][..]), ("engine moves in ", &[" s"][..]), ("\"ms\":", &[",", "}"][..])] {
        let mut parts = out.split(before);
        let mut said = parts.next().unwrap_or_default().to_string();
        for part in parts {
            let number = |b: &u8| b.is_ascii_digit() || (*b == b'.' && before.starts_with("engine"));
            let digits = part.bytes().take_while(number).count();
            let took = digits > 0 && after.iter().any(|a| part[digits..].starts_with(a));
            said += before;
            said += if took { "<n>" } else { &part[..digits] };
            said += &part[digits..];
        }
        out = said;
    }
    out
}

/// Whether `id` is made as a presentation's are.
fn owned(id: &str) -> bool {
    let small = |b: u8| b.is_ascii_digit() || b.is_ascii_lowercase();
    id.len() == 9 && id.starts_with(|c: char| c.is_ascii_lowercase()) && id.bytes().all(small)
}

/// How long the made id or moment is that `text` begins with, and whether it is a moment.
pub fn made(text: &str) -> Option<(usize, bool)> {
    let b = text.as_bytes();
    let hex = |b: &u8| b.is_ascii_digit() || (b'a'..=b'f').contains(b);
    let small = |b: &u8| b.is_ascii_digit() || b.is_ascii_lowercase();
    if b.len() >= 36
        && b[..36].iter().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { *c == b'-' } else { hex(c) })
    {
        return Some((36, false));
    }
    for prefix in ["ev-", "g-"] {
        let Some(rest) = text.strip_prefix(prefix) else { continue };
        let r = rest.as_bytes();
        if r.len() > 9 && r[..8].iter().all(small) && r[8] == b'-' {
            let tail = r[9..].iter().take_while(|b| small(b)).count();
            if (1..=4).contains(&tail) {
                return Some((prefix.len() + 9 + tail, false));
            }
        }
    }
    if text.starts_with("p-") && b.len() >= 14 && b[2..10].iter().all(hex) && b[10] == b'-' && b[11..14].iter().all(hex)
    {
        return Some((14, false));
    }
    if text.starts_with("g-") && b.len() >= 10 && b[2..10].iter().all(hex) {
        return Some((10, false));
    }
    if text.starts_with("m-") {
        let tail = b[2..].iter().take_while(|b| small(b)).count();
        return (tail >= 7).then_some((2 + tail, false));
    }
    // A world's own, what a long run printed, and a board's: `b1-` and the end of the moment it was pinned.
    if text.starts_with("fxr-") && b.len() >= 12 && b[4..12].iter().all(small) {
        return Some((12, false));
    }
    if text.starts_with("wm") {
        let made = b.len() >= 9 && b[2..9].iter().all(small);
        let more = b.iter().skip(9).take_while(|b| **b == b'a').count();
        return made.then_some((9 + more, false));
    }
    if b.len() >= 12 && b[0] == b'm' && b[1..8].iter().all(small) && b[8..].starts_with(b".log") {
        return Some((8, false));
    }
    if text.starts_with('b') {
        let n = b[1..].iter().take_while(|b| b.is_ascii_digit()).count();
        let made = (1..=2).contains(&n) && b.len() >= n + 6 && b[n + 1] == b'-' && b[n + 2..n + 6].iter().all(small);
        return made.then_some((n + 6, false));
    }
    if text.starts_with("prop-") && b.len() > 14 && b[5..13].iter().all(small) && b[13] == b'-' {
        let tail = b[14..].iter().take_while(|b| small(b)).count();
        return (1..=3).contains(&tail).then_some((14 + tail, false));
    }
    if text.starts_with(['c', 'd', 'r'])
        && b.len() >= 14
        && b[1] == b'1'
        && (b'7'..=b'9').contains(&b[2])
        && b[3..14].iter().all(u8::is_ascii_digit)
    {
        return Some((14, false));
    }
    if text.starts_with("ai") && matches!(made(&text[2..]), Some((13, true))) {
        return Some((15, false));
    }
    let moment =
        b.len() >= 13 && b[0] == b'1' && (b'7'..=b'9').contains(&b[1]) && b[2..13].iter().all(u8::is_ascii_digit);
    moment.then_some((13, true))
}

/// `value`'s texts said the same whenever this runs, a long one by its sum.
pub fn plain(same: &mut Same, value: &Value) -> Value {
    match value {
        Value::String(s) => {
            let said = same.text(s);
            let length = said.encode_utf16().count();
            if length <= 1_200 {
                return Value::String(said);
            }
            let sha256 = neue_specimen::picture::sha256(said.as_bytes());
            if let Ok(out) = std::env::var("NEUE_TOOLS_WHOLE") {
                std::fs::write(std::path::Path::new(&out).join(format!("ours-{sha256}")), &said).expect("written");
            }
            serde_json::json!({ "sha256": sha256, "length": length })
        }
        Value::Array(all) => Value::Array(all.iter().map(|v| plain(same, v)).collect()),
        other => other.clone(),
    }
}
