//! A speech model, asked of whisper.cpp's own repository on Hugging Face (`Voice.jvm.kt`'s `download`): the four files the desk
//! can write speech out with, and nothing else there. The site answers with where the file is kept, on hosts of its own, which is
//! asked for once more by hand: every other request still follows nothing.

use std::io::Read;
use std::sync::OnceLock;
use std::time::Duration;

use neue_core::ai::voice::voice_model::VoiceModel;
use ureq::Agent;

use crate::{CHUNK, NetError};

/// Where the files are kept: the site itself, and hosts under this name.
const KEPT: [&str; 2] = ["huggingface.co", ".hf.co"];

/// How often an answer may only say where to ask instead.
const HOPS: usize = 4;

/// The longest a model may take: the largest is half a gigabyte, and a slow line takes an hour or two over it.
const LONGEST: Duration = Duration::from_hours(3);

/// The address `to` stands for, said by an answer from `from`; none when it is no host the files are kept on.
fn hop(from: &str, to: &str) -> Option<String> {
    let whole = match to.strip_prefix('/') {
        Some(path) if !path.starts_with('/') => {
            let host = from.strip_prefix("https://")?.split('/').next()?;
            format!("https://{host}/{path}")
        }
        _ => to.to_string(),
    };
    let authority = whole.strip_prefix("https://")?.split(['/', '?', '#', '\\']).next()?;
    let plain = authority.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'));
    (plain && (authority == KEPT[0] || authority.ends_with(KEPT[1]))).then_some(whole)
}

fn agent() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| crate::agent_for(LONGEST))
}

/// The speech model at `url`, handed to `piece` as it comes, until one is answered with false.
///
/// # Errors
///
/// When `url` is no speech model's, or it did not come.
pub fn model(url: &str, piece: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), NetError> {
    if !VoiceModel::ALL.iter().any(|model| model.url() == url) {
        return Err(NetError::Refused(url.to_string()));
    }
    let mut at = url.to_string();
    for _ in 0..HOPS {
        let response = agent().get(&at).call().map_err(|e| match e {
            ureq::Error::StatusCode(code) => NetError::Status(code),
            other => NetError::Failed(other.to_string()),
        })?;
        let status = response.status();
        if status.is_redirection() {
            let to = response.headers().get("location").and_then(|to| to.to_str().ok()).unwrap_or_default();
            at = hop(&at, to).ok_or_else(|| NetError::Refused(to.to_string()))?;
            continue;
        }
        if !status.is_success() {
            return Err(NetError::Status(status.as_u16()));
        }
        let mut reader = response.into_body().into_with_config().limit(u64::MAX).reader();
        let mut chunk = vec![0; CHUNK];
        loop {
            let n = reader.read(&mut chunk).map_err(|e| NetError::Failed(e.to_string()))?;
            if n == 0 || !piece(&chunk[..n]) {
                return Ok(());
            }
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
    fn an_answer_leads_only_to_where_the_files_are_kept() {
        let from = "https://huggingface.co/a/b";
        assert_eq!(hop(from, "/c/d?e").as_deref(), Some("https://huggingface.co/c/d?e"));
        for kept in
            ["https://cdn-lfs-us-1.hf.co/x?y=https://z", "https://us.aws.cdn.hf.co/x", "https://huggingface.co/x"]
        {
            assert_eq!(hop(from, kept).as_deref(), Some(kept));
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
            assert_eq!(hop(from, elsewhere), None, "{elsewhere}");
        }
    }
}
