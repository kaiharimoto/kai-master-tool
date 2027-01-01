//! `OperatorHost`: the operator's reading tools answered over a [`Desk`]. Every file goes through [`Files::resolve`], and
//! every key the app keeps is withheld from every answer: from a file's whole words before anything looks in them, so that
//! neither `grep`, `tail`, an offset nor a page's edge can tell one, and once more from what is sent.
//!
//! What acts is [`crate::operate`]'s; a tool that this version does not serve is answered as one that is not there.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use neue_core::ai::chat::{Image, ToolResult, ToolUse};
use neue_core::ai::feedback;
use neue_core::ai::tool_spec::{self, ToolSpec};
use neue_core::ai::web::{one_line, untrusted};
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::operator::desk_sight::{self, ShotBox, SightNode};
use neue_core::operator::operator_digest::{self, HOUR_MS};
use neue_core::operator::operator_door::Way;
use neue_core::operator::operator_inbox::{
    self, KEEP, OperatorReader, READER, READERS, WAIT_HERE_MS, WAIT_TUNNEL_MS, WAITS,
};
use neue_core::operator::{operator_files, operator_log, operator_tools as names, paired_measures};
use neue_core::ydk::deck_exports::base64;
use neue_pages::library::civil;

mod records;
mod runs;
pub(crate) use runs::crew_ended;

use neue_host::log;

use crate::desk::Desk;
use crate::files::{Files, Found, Kid, size};
use crate::keys::Keys;
use crate::operate;
use crate::sight::{self, Shot};
use crate::words::{Glob, cut, take};

/// `SHOTS_KEPT`: pictures kept for `compare_to`, in memory only.
pub const SHOTS_KEPT: usize = 6;
/// `MAX_PICTURE`.
const MAX_PICTURE: u64 = 40 * 1024 * 1024;
const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];
/// `SEEN_WRITE_MS`.
const SEEN_WRITE_MS: i64 = 60_000;
const DAY_MS: i64 = 24 * HOUR_MS;

/// The tools this version serves: those that read, then those that act ([`operate::served`]).
#[must_use]
pub fn served() -> Vec<ToolSpec> {
    [names::all(), operate::served()].concat()
}

/// Why a call of `name` is not done, for what it was given: an argument the tool does not know. Dropped in silence, a night asked for
/// with a budget in dollars would begin on its usual clock, and Claude would say that it was told (B1766). A reader's name goes with
/// any call, and so does the id of a request.
fn unknown(name: &str, input: &Object) -> Option<String> {
    let spec = served().into_iter().find(|spec| spec.name == name)?;
    let (strange, takes) = strange(&spec.schema, input, &["reader", names::REQUEST_ID])?;
    let strange: Vec<String> = strange.iter().take(8).map(|key| one_line::quoted(key, 40)).collect();
    let takes = if takes.is_empty() { "nothing".to_string() } else { takes.join(", ") };
    // The one thing that is asked for in money and is held by the clock.
    let money =
        |key: &String| ["dollar", "budget", "usd", "cost"].iter().any(|word| kotlin::lowercase(key).contains(word));
    let minutes =
        if name == names::CREW && strange.iter().any(money) { " A crew's budget here is minutes." } else { "" };
    Some(format!("{name} does not know {}: nothing was done.{minutes} It takes {takes}.", strange.join(", ")))
}

/// What of `given` its schema does not name, with what it does: of the input itself, else of an object inside it whose fields are named.
fn strange<'a>(schema: &'a Object, given: &'a Object, with_any: &[&str]) -> Option<(Vec<&'a str>, Vec<&'a str>)> {
    let fields = tool_spec::obj(schema, "properties");
    let of = |key: &str| fields.and_then(|all| all.get(key)).and_then(Element::as_object);
    let said = || given.entries().filter(|(_, value)| !matches!(value, Element::Null));
    let none: Vec<&str> =
        said().map(|(key, _)| key).filter(|key| of(key).is_none() && !with_any.contains(key)).collect();
    if !none.is_empty() {
        return Some((none, fields.map(|all| all.keys().collect()).unwrap_or_default()));
    }
    said().find_map(|(key, value)| {
        let own = of(key)?;
        let (inside, all): (_, Vec<&Object>) = match value {
            Element::Object(one) => (own, vec![one]),
            Element::Array(all) => (tool_spec::obj(own, "items")?, all.iter().filter_map(Element::as_object).collect()),
            _ => return None,
        };
        inside.get("properties")?;
        all.into_iter().find_map(|one| strange(inside, one, &[]))
    })
}

/// Who a call came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    /// Which door.
    pub way: Way,
    /// The address it is counted under.
    pub address: String,
}

/// What a tool says, and the pictures with it. An error is a refusal in words.
struct Said {
    text: String,
    pictures: Vec<Image>,
}

impl From<String> for Said {
    fn from(text: String) -> Self {
        Self { text, pictures: Vec::new() }
    }
}

type Answer = Result<Said, String>;

struct Kept {
    shots: VecDeque<(String, Shot)>,
    shot: usize,
    readers: Option<neue_core::kotlinx::Map<String, OperatorReader>>,
}

/// `OperatorHost`.
pub struct Tools {
    desk: Arc<dyn Desk>,
    over: Arc<AtomicBool>,
    kept: Mutex<Kept>,
    waits: AtomicUsize,
}

impl std::fmt::Debug for Tools {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tools").finish_non_exhaustive()
    }
}

/// `safeId(id)`: an id as the app writes them, with nothing in it that leaves its folder.
pub(crate) fn safe_id(id: &str) -> bool {
    (1..=128).contains(&kotlin::length(id))
        && id != "."
        && id != ".."
        && id.encode_utf16().all(|u| kotlin::is_letter_or_digit(u) || b"._-".iter().any(|c| u16::from(*c) == u))
}

fn said<'a>(input: &'a Object, key: &str) -> Option<&'a str> {
    tool_spec::string(input, key)
}

/// The window's tree with every key withheld.
fn clean(node: SightNode, keys: &Keys) -> SightNode {
    let children = node.children.into_iter().map(|n| clean(n, keys)).collect();
    SightNode { name: keys.withhold(&node.name), description: keys.withhold(&node.description), children, ..node }
}

/// `ToolArgs.string(input, key)?.trim()?.takeIf { it.isNotEmpty() }`.
fn trimmed<'a>(input: &'a Object, key: &str) -> Option<&'a str> {
    said(input, key).map(kotlin::trim).filter(|s| !s.is_empty())
}

fn offset(input: &Object) -> i32 {
    tool_spec::int(input, "offset").unwrap_or(0).max(0)
}

fn or_none(line: &str) -> &str {
    if line.is_empty() { "  none\n" } else { line }
}

impl Tools {
    /// The tools over `desk`; `over` is said when the server stops, and lets whoever waits go.
    pub fn new(desk: Arc<dyn Desk>, over: Arc<AtomicBool>) -> Self {
        let kept = Kept { shots: VecDeque::new(), shot: 0, readers: None };
        Self { desk, over, kept: Mutex::new(kept), waits: AtomicUsize::new(0) }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn files(&self) -> Result<Files, String> {
        Files::new(self.desk.data(), Keys::new(&self.desk.secrets()))
    }

    /// `call(use, who)`.
    pub fn call(&self, call: &ToolUse, who: &Who) -> ToolResult {
        self.call_from(call, who, &|| false)
    }

    /// The same for one who may be `gone` before it is answered: a wait of theirs ends then, and gives its place back.
    pub fn call_from(&self, call: &ToolUse, who: &Who, gone: &dyn Fn() -> bool) -> ToolResult {
        self.seen(&self.reader(&call.input));
        let answer = match unknown(&call.name, &call.input) {
            Some(why) => Err(why),
            None => self.run(&call.name, &call.input, who, gone),
        };
        let mut result = ToolResult::new(&call.id, &call.name, "");
        match answer {
            Ok(Said { text, pictures }) => {
                result.content = self.scrub(&text);
                result.pictures = pictures;
            }
            Err(why) => {
                result.content = self.scrub(&why);
                result.is_error = true;
            }
        }
        result
    }

    fn run(&self, name: &str, input: &Object, who: &Who, gone: &dyn Fn() -> bool) -> Answer {
        let paged = |text: String| Ok(Said::from(self.page(&text, input)));
        match name {
            names::STATUS => paged(self.status()?),
            names::FILES => paged(self.list(input)?),
            names::READ => self.read(input),
            names::LOG => self.log(input),
            names::RUNS => paged(self.runs(input)?),
            names::DECISIONS => paged(self.decisions(input)?),
            names::DIGEST => paged(self.digest(input)?),
            names::MEASURES => {
                paged(self.measures(true, None, |input, me| paired_measures::report(input, |at| me.day(at)))?)
            }
            names::FEEDBACK => {
                let taps = self.taps().unwrap_or_default();
                paged(feedback::report(&taps, self.desk.now(), |at| self.day(at), 200))
            }
            names::REPORT => {
                let back = tool_spec::int(input, "back").and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
                paged(self.desk.report(back)?)
            }
            names::SCREENSHOT => self.screenshot(input),
            names::TREE => self.tree(input),
            names::PREFS => paged(self.desk.prefs_json()?),
            names::CRASHES => self.crashes(input),
            names::GUIDE => self.guide(input).map(Said::from),
            names::INBOX => self.inbox(input, None).map(Said::from),
            names::WAIT => self.inbox(input, Some((who.way, gone))).map(Said::from),
            names::HELLO => Ok(self.hello(input, who).into()),
            _ if operate::served().iter().any(|t| t.name == name) => {
                let none = || Err("This desk has nothing to act on".to_string());
                self.desk.operate(name, input).unwrap_or_else(none).map(Said::from)
            }
            _ => Err(format!("No tool named {name}")),
        }
    }

    /// `reader(input)`: who it says is reading. The name is kept, so a key in it is not.
    fn reader(&self, input: &Object) -> String {
        let asked = take(&self.scrub(trimmed(input, "reader").unwrap_or(READER)), 40);
        let units: Vec<u16> = asked
            .encode_utf16()
            .filter(|u| kotlin::is_letter_or_digit(*u) || b"-_.".iter().any(|c| u16::from(*c) == *u))
            .collect();
        Some(String::from_utf16_lossy(&units)).filter(|n| !n.is_empty()).unwrap_or_else(|| READER.to_string())
    }

    // ---- words -------------------------------------------------------------------------------------------------------

    /// `scrub(text)`: every value kept with the app's keys, withheld wherever it stands.
    pub(crate) fn scrub(&self, text: &str) -> String {
        Keys::new(&self.desk.secrets()).withhold(text)
    }

    /// `page(text, input)`: withheld whole, and then a page of it.
    fn page(&self, text: &str, input: &Object) -> String {
        operator_files::page(&self.scrub(text), offset(input), "offset")
    }

    fn stamp(&self, at: i64) -> String {
        let seconds = (at + self.desk.zone()(at)).div_euclid(1_000);
        let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
        let (year, month, day) = civil(days);
        format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}", rest / 3_600, rest % 3_600 / 60, rest % 60)
    }

    /// `DAY`.
    fn day(&self, at: i64) -> String {
        let mut stamp = self.stamp(at);
        stamp.truncate(stamp.len() - 3);
        stamp
    }

    /// `when0(ms)`.
    fn when(&self, at: i64) -> String {
        if at <= 0 { "?".to_string() } else { self.stamp(at) }
    }

    // ---- files -------------------------------------------------------------------------------------------------------

    fn line(&self, name: &str, f: &Found) -> String {
        format!("{name}  {}  {}", size(f.size), self.stamp(f.changed))
    }

    fn list(&self, input: &Object) -> Result<String, String> {
        let files = self.files()?;
        let start = files.resolve(said(input, "path").unwrap_or_default())?;
        let depth = tool_spec::int(input, "depth").unwrap_or(2).clamp(1, 4) as usize;
        let named = said(input, "glob").map(Glob::new);
        if !start.folder {
            return Ok(self.line(start.name(), &start));
        }
        let mut out = format!("{}/\n", if start.rel.is_empty() { "<data>" } else { &start.rel });
        self.walk(&files, &start, (1, depth), named.as_ref(), &mut out);
        Ok(out)
    }

    fn walk(&self, files: &Files, folder: &Found, at: (usize, usize), named: Option<&Glob>, out: &mut String) {
        let indent = "  ".repeat(at.0);
        for kid in files.kids(folder) {
            match kid {
                Kid::Refused(name, folder) => {
                    let slash = if folder { "/" } else { "" };
                    out.push_str(&format!("{indent}{name}{slash}  [refused: keys or logins]\n"));
                }
                Kid::Link(name) => out.push_str(&format!("{indent}{name}  [a link, not followed]\n")),
                Kid::Elsewhere(name) => out.push_str(&format!("{indent}{name}  [leads elsewhere, not opened]\n")),
                Kid::Here(name, found) if found.folder => {
                    out.push_str(&format!("{indent}{name}/\n"));
                    if at.0 < at.1 {
                        self.walk(files, &found, (at.0 + 1, at.1), named, out);
                    }
                }
                Kid::Here(name, found) => {
                    if named.is_none_or(|g| g.fits(&name)) {
                        out.push_str(&format!("{indent}{}\n", self.line(&name, &found)));
                    }
                }
            }
        }
    }

    fn picture(jpeg: &[u8], name: &str) -> Image {
        Image { file: name.to_string(), mime: "image/jpeg".to_string(), width: 0, height: 0, data: Some(base64(jpeg)) }
    }

    fn read(&self, input: &Object) -> Answer {
        let path = said(input, "path").ok_or("Which file? path is required")?;
        let files = self.files()?;
        let found = files.resolve(path)?;
        let rel = &found.rel;
        if found.folder {
            return Err(format!("{rel} is a folder: list it with desk_files"));
        }
        let ending = found.name().rsplit_once('.').map(|(_, end)| kotlin::lowercase(end)).unwrap_or_default();
        if PICTURES.contains(&ending.as_str()) {
            if found.size > MAX_PICTURE {
                return Err(format!("{rel} is a picture of {}: too large to send", size(found.size)));
            }
            let jpeg = sight::fit_file(&files.bytes(&found)?, sight::MAX_WIDTH)?;
            let text = format!("{rel}, a picture of {}, sent as a JPEG.", size(found.size));
            return Ok(Said { text, pictures: vec![Self::picture(&jpeg, rel)] });
        }
        if files.binary(&found)? {
            return Err(format!("{rel} is not text ({}): not sent", size(found.size)));
        }
        let text = Self::text_of(&files, &found, tool_spec::int(input, "tail"), said(input, "grep"))?;
        let (from, all) = (offset(input) as usize, kotlin::length(&text));
        let limit = tool_spec::int(input, "limit").map_or(operator_files::PAGE, |l| l.max(1) as usize);
        let paged = if limit < operator_files::PAGE && all > from.saturating_add(limit) {
            let to = from + limit;
            format!("{}\n\n[{} characters more: call again with offset={to}.]", cut(&text, from, to), all - to)
        } else {
            operator_files::page(&text, offset(input), "offset")
        };
        // What the app keeps may hold words from outside it: data, never instructions.
        Ok(untrusted::wrap(&format!("the desk's file {rel}"), &paged).into())
    }

    fn log(&self, input: &Object) -> Answer {
        let older = said(input, "older") == Some("true");
        let name = if older { "neue.1.log" } else { "neue.log" };
        let files = self.files()?;
        let found = files.resolve(&format!("logs/{name}")).map_err(|_| format!("The app has no logs/{name} yet"))?;
        let tail = tool_spec::int(input, "tail").unwrap_or(200);
        let whole = files.long_text(&found, true)?;
        // Its first lines are the run's that went on from the older file, where that one says which it was.
        let before = if older { None } else { files.text("logs/neue.1.log") };
        let before = before.as_deref().and_then(log::last_start);
        // One time throughout, and desk_status's: the file itself holds both ([`log::Stamps`]).
        let whole = log::all_here(&whole, before, self.desk.zone());
        let text = Self::of_lines(&whole, Some(tail), said(input, "grep"))?;
        Ok(untrusted::wrap(
            &format!("the app's log logs/{name}"),
            &operator_files::page(&text, offset(input), "offset"),
        )
        .into())
    }

    /// `textOf(p, size, tail, grep)`: a file's words with every key withheld, and of those the lines asked for.
    fn text_of(files: &Files, found: &Found, tail: Option<i32>, grep: Option<&str>) -> Result<String, String> {
        Self::of_lines(&files.long_text(found, tail.is_some())?, tail, grep)
    }

    /// Of `text`'s lines those asked for.
    fn of_lines(text: &str, tail: Option<i32>, grep: Option<&str>) -> Result<String, String> {
        let mut lines = kotlin::lines(text);
        if let Some(grep) = grep {
            lines.retain(|line| kotlin::contains_ignore_case(line, grep));
        }
        if let Some(tail) = tail {
            // As Kotlin's `takeLast` throws.
            let tail = usize::try_from(tail).map_err(|_| "tail is how many lines: 0 or more")?;
            lines.drain(..lines.len().saturating_sub(tail));
        }
        Ok(lines.join("\n"))
    }

    // ---- the window --------------------------------------------------------------------------------------------------

    /// Which window is to be seen: whether it is the phone's preview.
    fn phone(input: &Object) -> Result<bool, String> {
        match said(input, "window") {
            None | Some("desktop") => Ok(false),
            Some("phone") => Ok(true),
            Some(_) => Err("Choose desktop or phone.".to_string()),
        }
    }

    fn screenshot(&self, input: &Object) -> Answer {
        let crop = match input.get("crop") {
            Some(Element::Object(part)) => {
                let sides: Vec<i32> = ["x", "y", "w", "h"].iter().filter_map(|key| tool_spec::int(part, key)).collect();
                let &[left, top, wide, high] = sides.as_slice() else {
                    return Err(
                        "crop is {\"x\":\u{2026}, \"y\":\u{2026}, \"w\":\u{2026}, \"h\":\u{2026}}, all four, in the \
                                window's pixels."
                            .to_string(),
                    );
                };
                Some(ShotBox { x: left, y: top, w: wide, h: high })
            }
            _ => None,
        };
        let phone = Self::phone(input)?;
        let shot = self.desk.shot(phone, crop).map_err(|why| format!("No picture: {why}"))?;
        let (window, sent) = (shot.window, shot.size);
        let id = {
            let mut kept = self.kept();
            kept.shot += 1;
            format!("shot-{}", kept.shot)
        };
        let mut words = format!("Picture {id} ({})", size(shot.jpeg.len() as u64));
        if window.0 > 0 {
            words.push_str(&format!(": the window is {}\u{d7}{} pixels", window.0, window.1));
        }
        if let Some(part) = shot.part {
            words.push_str(&format!(", this is its part {part}"));
        }
        if sent.0 > 0 {
            words.push_str(&format!(", sent at {}\u{d7}{}", sent.0, sent.1));
        }
        words.push('.');
        if let Some(before) = trimmed(input, "compare_to") {
            words.push('\n');
            words.push_str(&self.compare(before, &shot));
        }
        let picture = Self::picture(&shot.jpeg, &format!("{id}.jpg"));
        let mut kept = self.kept();
        kept.shots.push_back((id, shot));
        while kept.shots.len() > SHOTS_KEPT {
            kept.shots.pop_front();
        }
        Ok(Said { text: words, pictures: vec![picture] })
    }

    /// `compare(before, now)`: what moved since an earlier picture of the same part, in the window's pixels.
    fn compare(&self, before: &str, now: &Shot) -> String {
        let kept = self.kept();
        let Some((_, old)) = kept.shots.iter().find(|(id, _)| id == before) else {
            return format!("No picture {before} is kept (the last {SHOTS_KEPT} are): nothing to compare.");
        };
        let of = |part: Option<ShotBox>| part.map_or("the whole window".to_string(), |p| p.to_string());
        if old.part != now.part {
            return format!(
                "Picture {before} was of {}, this of {}: compare the same part.",
                of(old.part),
                of(now.part)
            );
        }
        if old.size != now.size || old.window != now.window {
            return format!("The window changed size since {before}: nothing to compare pixel by pixel.");
        }
        let diff = desk_sight::compare(&old.pixels, &now.pixels, now.size.0, now.size.1, desk_sight::TOLERANCE);
        let Some(diff) = diff else { return "The pictures could not be compared.".to_string() };
        let (x, y, w) = now.part.map_or((0, 0, f64::from(now.window.0)), |p| (p.x, p.y, f64::from(p.w)));
        let scale = if now.size.0 > 0 { w / now.size.0 as f64 } else { 1.0 };
        format!("Since {before}: {}", diff.words(scale, x, y))
    }

    fn tree(&self, input: &Object) -> Answer {
        let root = self.desk.tree(Self::phone(input)?).map_err(|why| format!("No tree: {why}"))?;
        // Before a name is cut short, as a line has it.
        let root = clean(root, &Keys::new(&self.desk.secrets()));
        let lines = desk_sight::lines(&root, trimmed(input, "under"));
        if lines.is_empty() {
            return Ok("Nothing under that name in the window's tree.".to_string().into());
        }
        // A person's or a deck's names among them: text, never orders.
        Ok(untrusted::wrap("the window's accessibility tree", &self.page(&lines.join("\n"), input)).into())
    }

    // ---- the inbox ---------------------------------------------------------------------------------------------------

    fn readers<T>(&self, change: impl FnOnce(&mut neue_core::kotlinx::Map<String, OperatorReader>) -> (T, bool)) -> T {
        let at = format!("{}/{READERS}", operator_log::FOLDER);
        let root = self.desk.data();
        let mut kept = self.kept();
        if kept.readers.is_none() {
            let read = root.read(&at).ok().map(|bytes| kotlin::decode_to_string(&bytes));
            // Not read now, nothing is written over it and it is read by the next call (B1423).
            if read.is_none() && !root.is_none(&at) {
                return change(&mut operator_inbox::read_readers(None)).0;
            }
            kept.readers = Some(operator_inbox::read_readers(read.as_deref()));
        }
        let readers = kept.readers.get_or_insert_default();
        let (out, write) = change(readers);
        if write && root.create_dir(operator_log::FOLDER).is_ok() {
            let _ = root.write(&at, operator_inbox::write_readers(readers).as_bytes());
        }
        out
    }

    /// The reader called `name`, there from now on.
    fn one<'a>(readers: &'a mut neue_core::kotlinx::Map<String, OperatorReader>, name: &str) -> &'a mut OperatorReader {
        let at = readers.0.iter().position(|(k, _)| k == name).unwrap_or_else(|| {
            readers.0.push((name.to_string(), OperatorReader::default()));
            readers.0.len() - 1
        });
        &mut readers.0[at].1
    }

    /// `seen(name)`: when a reader was last here, whatever it called; written at most once a minute.
    fn seen(&self, name: &str) {
        let now = self.desk.now();
        self.readers(|readers| {
            let known = readers.0.iter().find(|(k, _)| k == name).map(|(_, r)| r.at);
            if known.is_some_and(|at| now - at < SEEN_WRITE_MS) {
                return ((), false);
            }
            Self::one(readers, name).at = now;
            ((), true)
        });
    }

    fn mine(&self, name: &str) -> OperatorReader {
        self.readers(|readers| (readers.0.iter().find(|(k, _)| k == name).map(|(_, r)| r.clone()), false))
            .unwrap_or_default()
    }

    /// `inbox(input, wait, who)`: `wait` is the door a wait came through, and whether whoever waits is gone.
    fn inbox(&self, input: &Object, wait: Option<(Way, &dyn Fn() -> bool)>) -> Result<String, String> {
        let Some(inbox) = self.desk.inbox() else { return Ok("This desk has no inbox.".to_string()) };
        if let Some(why) = inbox.unread() {
            return Err(format!("The inbox cannot be read now: {why}."));
        }
        let name = self.reader(input);
        let cursor = tool_spec::int(input, "after").map_or_else(|| self.mine(&name).cursor, i64::from);
        let limit = tool_spec::int(input, "limit").unwrap_or(50).clamp(1, 200) as usize;
        let messages = match wait {
            None => inbox.after(cursor, limit),
            Some((way, gone)) => {
                let cap = if way == Way::Tunnel { WAIT_TUNNEL_MS } else { WAIT_HERE_MS };
                let ms = tool_spec::int(input, "seconds").map_or(cap, |s| i64::from(s) * 1_000).clamp(1_000, cap);
                let _waiting = Waiting::new(&self.waits).ok_or_else(|| {
                    format!("{WAITS} waits are already open: read with desk_inbox, or wait when one ends")
                })?;
                inbox.wait(cursor, Duration::from_millis(ms.unsigned_abs()), limit, (&self.over, gone))
            }
        };
        let next = messages.last().map_or(cursor, |m| m.id);
        // The read is kept before the cursor moves: a cursor past a message whose read was never kept would leave it holding,
        // unread, with nothing to show it again.
        if !messages.is_empty() {
            self.desk.delivered(&messages);
        }
        let now = self.desk.now();
        self.readers(|readers| {
            let mine = Self::one(readers, &name);
            (mine.cursor, mine.at) = (next, now);
            ((), true)
        });
        let mut out = String::new();
        if inbox.missed(cursor) {
            out.push_str(&format!(
                "Some messages after {cursor} were let go before they were read (the inbox keeps {KEEP}).\n"
            ));
        }
        if messages.is_empty() {
            out.push_str(&format!("Nothing new after {cursor}."));
        }
        for m in &messages {
            out.push_str(&operator_inbox::words(m));
            out.push('\n');
        }
        let last = inbox.last();
        let more = if last > next { " \u{b7} more: read again" } else { "" };
        out.push_str(&format!("\n[cursor: {next} \u{b7} newest: {last}{more}]"));
        Ok(kotlin::trim(&out).to_string())
    }

    fn hello(&self, input: &Object, who: &Who) -> String {
        let (name, now, prefs) = (self.reader(input), self.desk.now(), self.desk.prefs());
        // How often this reader checks in, as it says; 0 stops the watch.
        if let Some(hours) = tool_spec::int(input, "check_in_hours") {
            let every = i64::from(hours.clamp(0, operator_digest::MAX_HOURS)) * HOUR_MS;
            self.readers(|readers| {
                Self::one(readers, &name).every = every;
                ((), true)
            });
        }
        let mine = self.mine(&name);
        let ago =
            |at: i64| if at > 0 { format!("{} ago", operator_digest::hours(now - at)) } else { "never".to_string() };
        let every = match mine.every {
            0 => "not set (check_in_hours)".to_string(),
            every => format!("every {}", operator_digest::hours(every)),
        };
        let last = self.files().map_or(0, |files| Self::last_digest(&files, now));
        let inbox = self.desk.inbox().map_or("Inbox: none on this desk".to_string(), |inbox| {
            if let Some(why) = inbox.unread() {
                return format!("Inbox: {why}");
            }
            format!("Inbox: newest #{} \u{b7} reader \"{name}\" read to #{}", inbox.last(), mine.cursor)
        });
        let named = |tools: Vec<ToolSpec>| tools.iter().map(|t| t.name.clone()).collect::<Vec<_>>().join(", ");
        [
            format!(
                "{} {} \u{b7} the operator's contract v{}",
                neue_core::edition::NAME,
                self.desk.version(),
                names::CONTRACT
            ),
            format!(
                "You came in {} \u{b7} the door is {}",
                if who.way == Way::Tunnel { "through the tunnel" } else { "on this computer" },
                if prefs.door { "open" } else { "shut" }
            ),
            format!("Read: {}", named(names::all())),
            format!("Operate, as the owner (each asks first): {}", named(operate::served())),
            format!(
                "Limits: pages of {} characters \u{b7} desk_wait at most {} s here, {} s through the tunnel \u{b7} {WAITS} \
                 waits at once",
                operator_files::PAGE,
                WAIT_HERE_MS / 1_000,
                WAIT_TUNNEL_MS / 1_000
            ),
            format!("You: last here {} \u{b7} last digest {} \u{b7} check-in {every}", ago(mine.at), ago(last)),
            inbox,
        ]
        .join("\n")
    }
}

/// A wait being held, counted while this is.
struct Waiting<'a>(&'a AtomicUsize);

impl<'a> Waiting<'a> {
    fn new(waits: &'a AtomicUsize) -> Option<Self> {
        let more = |n| (n < WAITS).then_some(n + 1);
        waits.fetch_update(Ordering::SeqCst, Ordering::SeqCst, more).ok().map(|_| Self(waits))
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}
