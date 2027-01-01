//! A speech model, asked of whisper.cpp's own repository on Hugging Face (`Voice.jvm.kt`'s `download`): the four files the desk
//! can write speech out with, and nothing else there. The site answers with where the file is kept, on hosts of its own, which is
//! asked for once more by hand: every other request still follows nothing.

use std::sync::OnceLock;
use std::time::Duration;

use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::ai::wire::unreachable;
use ureq::Agent;
use ureq::config::AutoHeaderValue;

use crate::NetError;

/// Where the files are kept: the site itself, and hosts under this name.
const KEPT: [&str; 2] = ["huggingface.co", ".hf.co"];

/// How often an answer may only say where to ask instead.
const HOPS: usize = 4;

/// How long it may say nothing: a model is hundreds of megabytes and is asked for from its beginning each time, so that one stall of a slow line
/// would throw an hour of it away.
const SILENCE: Duration = Duration::from_mins(5);

/// The longest a model may take: the largest is half a gigabyte, and a slow line takes an hour or two over it.
const LONGEST: Duration = Duration::from_hours(3);

/// Whether `url` is a speech model's own address.
fn models(url: &str) -> bool {
    VoiceModel::ALL.iter().any(|model| model.url() == url)
}

/// Whether `url` is on a host the files are kept on: asked only once a model's own address led there.
fn kept(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let authority = rest.split(['/', '?', '#', '\\']).next().unwrap_or_default();
    let plain = authority.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'));
    plain && (authority == KEPT[0] || authority.ends_with(KEPT[1]))
}

/// The address `to` stands for, said by an answer from `from`.
fn hop(from: &str, to: &str) -> String {
    let host = from.strip_prefix("https://").and_then(|rest| rest.split('/').next());
    match (to.strip_prefix('/'), host) {
        (Some(path), Some(host)) if !path.starts_with('/') => format!("https://{host}/{path}"),
        _ => to.to_string(),
    }
}

fn agent() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| crate::agent_for(LONGEST, SILENCE, AutoHeaderValue::None))
}

/// The most that is read of the model at `url`: a byte past its own length, which says that it is another.
fn ceiling(url: &str) -> u64 {
    VoiceModel::ALL.iter().find(|model| model.url() == url).map_or(0, |model| model.bytes() + 1)
}

/// Why a model did not come, for the person who asked: never how the request says it.
pub fn said(why: &NetError, url: &str) -> String {
    match why {
        NetError::Failed(words) => unreachable::say(url, Some(words), None),
        _ => why.to_string(),
    }
}

/// The speech model at `url`, handed to `piece` as it comes, until one is answered with false.
///
/// # Errors
///
/// When `url` is no speech model's, or it did not come.
pub fn model(url: &str, piece: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), NetError> {
    let mut listed: fn(&str) -> bool = models;
    let mut at = url.to_string();
    for _ in 0..HOPS {
        if !listed(&at) {
            return Err(NetError::Refused(at));
        }
        let taken = &mut |_: u64, bytes: &[u8]| if piece(bytes) { Ok(()) } else { Err(String::new()) };
        match crate::asked_by(agent(), ceiling(url), &at, (None, None), &mut crate::Said::default(), taken) {
            Ok(_) | Err(NetError::Stopped(_)) => return Ok(()),
            Err(NetError::Moved(to)) => (at, listed) = (hop(&at, &to), kept),
            Err(why) => return Err(why),
        }
    }
    Err(NetError::Failed("the address led only to others".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_speech_models_are_asked_for() {
        let mut none = |_: &[u8]| panic!("nothing is fetched");
        for url in [
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin",
            "https://huggingface.co/",
            "http://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin",
            "https://example.org/ggml-base.en.bin",
        ] {
            assert!(matches!(model(url, &mut none), Err(NetError::Refused(_))), "{url}");
        }
        assert!(!crate::allowed(&VoiceModel::Base.url()), "by no other door");
    }

    #[test]
    fn no_more_is_read_than_a_model_is_long() {
        for model in VoiceModel::ALL {
            assert_eq!(ceiling(&model.url()), model.bytes() + 1);
        }
        assert_eq!(ceiling("https://example.org/x"), 0);
    }

    #[test]
    fn an_answer_leads_only_to_where_the_files_are_kept() {
        let from = "https://huggingface.co/a/b";
        assert_eq!(hop(from, "/c/d?e"), "https://huggingface.co/c/d?e");
        for there in
            ["https://cdn-lfs-us-1.hf.co/x?y=https://z", "https://us.aws.cdn.hf.co/x", "https://huggingface.co/x"]
        {
            assert!(kept(&hop(from, there)), "{there}");
        }
        for elsewhere in [
            "",
            "x",
            "//example.org/x",
            "http://cdn.hf.co/x",
            "https://hf.co.example.org/x",
            "https://example.org/.hf.co",
            "https://example.org\\.hf.co",
            "https://someone@cdn.hf.co/x",
            "https://cdn.hf.co:8443/x",
            "https://evilhuggingface.co/x",
        ] {
            assert!(!kept(&hop(from, elsewhere)), "{elsewhere}");
        }
    }
}
