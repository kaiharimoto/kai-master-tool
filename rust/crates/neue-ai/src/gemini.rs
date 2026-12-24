//! Gemini, which watches a video for Ai whatever model the conversation runs on (`AiVideo.kt`): whether a key opens it.

use std::time::Duration;

use neue_core::ai::video::gemini_video;
use neue_core::ai::wire::unreachable;
use neue_net::live::{self, Ask, Got, Place, Stop};

use crate::secrets;

/// How long the list of models may take, and the most of it that is read.
const WAIT: Duration = Duration::from_mins(1);
const MOST: usize = 4 << 20;

/// Whether `key` opens Gemini, asked at `base` (`AiVideo.check`): the model videos will be watched with.
///
/// # Errors
///
/// Why it does not, in Gemini's words or the network's, and never with the key in them.
pub fn check(base: &str, key: &str, stop: &Stop) -> Result<String, String> {
    let mut ask = Ask::new(Place::Model, &format!("{base}/models?pageSize=200"));
    (ask.silence, ask.whole) = (WAIT, WAIT);
    ask.headers = vec![("x-goog-api-key".to_string(), key.to_string())];
    let mut live = live::ask(ask, stop);
    let answered = match live.got() {
        Got::Head(head) => {
            let status = i32::from(head.status);
            live.rest(MOST).map(|body| (status, body))
        }
        other => Err(other),
    };
    let read = match answered {
        Ok((200..=299, body)) => Ok(gemini_video::pick(&body)),
        // Its refusals are in words already.
        Ok((status, body)) => Err(gemini_video::read(status, &body).err().unwrap_or_default()),
        Err(Got::Failed(why)) if why.illegal_state => Err(why.message.unwrap_or_default()),
        Err(Got::Failed(why)) => Err(unreachable::say(base, why.message.as_deref(), why.kind.as_deref())),
        Err(_) => Err("Stopped.".to_string()),
    };
    read.map_err(|why| secrets::held_back(&why, [key]))
}
