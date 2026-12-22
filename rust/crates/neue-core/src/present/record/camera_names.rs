//! `core/present/record/CameraNames.kt`: the cameras a system has, read off what `FFmpeg` prints when it is asked to list
//! them on Windows and on a Mac, and off `/sys/class/video4linux` on Linux.
//!
//! Parity lane: `take-media`.

use std::sync::LazyLock;

use crate::kotlin::{self, regex::Regex};
use crate::present::{distinct, not_blank};

/// `Device`: a camera's name as the person sees it, and what `FFmpeg` is asked to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// The name.
    pub name: String,
    /// What is opened.
    pub input: String,
}

/// The `[dshow @ 0x...]` `FFmpeg` puts before each line.
static PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[[^\]]*@\s*[0-9a-fA-Fx]+\]\s?", false));
static TAGGED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^\s*"(.+)"\s*\((video|audio|none|video,audio|audio,video)\)\s*$"#, false));
static BARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^\s*"(.+)"\s*$"#, false));
static ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[(\d+)\]\s+(.+)$", false));

fn lines(log: &str) -> Vec<String> {
    let bare = |line: &str| match PREFIX.find(line) {
        Some(found) => kotlin::trim_end(line.strip_prefix(found.value()).unwrap_or(line)).to_string(),
        None => kotlin::trim_end(line).to_string(),
    };
    kotlin::lines(log).into_iter().map(bare).collect()
}

/// `String.startsWith(prefix, ignoreCase = true)`.
fn begins(line: &str, with: &str) -> bool {
    kotlin::equals_ignore_case(&crate::ai::take(line, kotlin::length(with)), with)
}

/// `dshow(log, audio)`: `DirectShow`'s cameras or microphones, in either way `FFmpeg` has printed them.
#[must_use]
pub fn dshow(log: &str, audio: bool) -> Vec<Device> {
    let wanted = if audio { "audio" } else { "video" };
    let mut out = Vec::new();
    let mut section = "";
    for raw in lines(log) {
        let line = kotlin::trim(&raw);
        if begins(line, "DirectShow video devices") {
            section = "video";
        } else if begins(line, "DirectShow audio devices") {
            section = "audio";
        } else if begins(line, "Alternative name") {
        } else if let Some(tagged) = TAGGED.find(&raw) {
            if tagged.group(2).contains(wanted) {
                out.push(tagged.group(1).to_string());
            }
        } else if let Some(bare) = BARE.find(&raw).filter(|_| section == wanted) {
            out.push(bare.group(1).to_string());
        }
    }
    distinct(out).into_iter().map(|name| Device { input: format!("{wanted}={name}"), name }).collect()
}

/// `avfoundation(log)`: a Mac's cameras, without the screens it offers beside them, opened by number.
#[must_use]
pub fn avfoundation(log: &str) -> Vec<Device> {
    let mut out = Vec::new();
    let mut video = false;
    for raw in lines(log) {
        let line = kotlin::trim(&raw);
        if begins(line, "AVFoundation video devices") {
            video = true;
        } else if begins(line, "AVFoundation audio devices") {
            video = false;
        } else if let Some(item) = ITEM.find(line).filter(|_| video) {
            let name = kotlin::trim(item.group(2));
            if !begins(name, "Capture screen") {
                out.push(Device { name: name.to_string(), input: format!("{}:none", item.group(1)) });
            }
        }
    }
    out
}

/// `video4linux(nodes)`: Linux's, each `videoN` with its name; of two by one name, the picture and its metadata, the
/// first is kept.
#[must_use]
pub fn video4linux(nodes: &[(String, String)]) -> Vec<Device> {
    let mut nodes: Vec<&(String, String)> = nodes.iter().collect();
    let number = |node: &str| kotlin::to_int_or_null(node.strip_prefix("video").unwrap_or(node)).unwrap_or(i32::MAX);
    nodes.sort_by_key(|(node, _)| number(node));
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for (node, name) in nodes {
        let name = kotlin::trim(name);
        if seen.contains(&name) {
            continue;
        }
        seen.push(name);
        out.push(Device { name: not_blank(name).unwrap_or(node).to_string(), input: format!("/dev/{node}") });
    }
    out
}

/// `choose(devices, wanted)`: by name, else the first: a camera unplugged since falls back, never fails.
#[must_use]
pub fn choose<'a>(devices: &'a [Device], wanted: Option<&str>) -> Option<&'a Device> {
    devices.iter().find(|d| Some(d.name.as_str()) == wanted).or(devices.first())
}
