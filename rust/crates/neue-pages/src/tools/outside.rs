//! Reading what is outside the app (`AiHarness.get`): on a thread of its own, one request at a time for the whole app, and what
//! was read of a source that asks for it kept a week in `ai/cache/`. How a page is asked for is the window's to hand over
//! ([`read_by`]); a scene and a test have none, and nothing is asked.

use std::fs;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::Poll;

use neue_core::ai::web::reply_cache::{self, Readable};
use neue_core::ai::wire::unreachable::Fault;
use neue_profile::DataRoot;

use super::Reply;
use crate::banlists::{Fetch, offline};
use crate::library::now;
use crate::shell::{App, Held};
use crate::work::{Asked, Came, Work};

/// Where replies are kept.
const CACHE: &str = "ai/cache";

/// The way out, held by the app.
#[derive(Default)]
pub(super) struct Way {
    fetch: Option<Fetch>,
    one_at_a_time: Arc<Mutex<()>>,
}

impl Held for Way {
    fn make(_: &App) -> Self {
        Way::default()
    }
}

/// From now on Ai's tools read pages by `fetch`, which refuses an address that is not a public page's, and follows no redirect
/// to one.
pub fn read_by(app: &mut App, fetch: Fetch) {
    app.with(|way: &mut Way, _| way.fetch = Some(fetch));
}

/// What a tool reads with, on its thread.
pub(super) struct Reader<'a> {
    way: Way,
    root: Option<DataRoot>,
    asked: &'a Asked,
}

/// `error(why)`: the app's own refusal.
pub(super) fn refusal(why: &str) -> Fault {
    Fault { kind: Some("IllegalStateException".into()), message: Some(why.into()), illegal_state: true, cause: None }
}

impl Reader<'_> {
    /// A page, asked for each time.
    pub fn page(&self, url: &str) -> Result<String, Fault> {
        let _one = self.way.one_at_a_time.lock().unwrap_or_else(PoisonError::into_inner);
        if self.asked.stopped() {
            return Err(refusal("Stopped."));
        }
        self.way.fetch.as_ref().map_or_else(|| Err(offline()), |fetch| fetch(url))
    }

    /// A reply kept a week, by its address's sum: only one `readable` reads is kept, and a kept one it cannot read is thrown
    /// away and asked for again. What came is given back either way, for the caller to fail on.
    pub fn kept(&self, url: &str, readable: Readable<'_>) -> Result<String, Fault> {
        let path = format!("{CACHE}/{}.txt", neue_core::ai::code::code_tools::hash(url));
        if let Some(root) = &self.root {
            let there = root.file_path(&path).ok().and_then(|p| fs::metadata(p).ok()).filter(fs::Metadata::is_file);
            if let Some(meta) = there {
                let kept = root.read(&path).ok().and_then(|bytes| String::from_utf8(bytes).ok());
                let at = meta.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok());
                let at = at.map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX));
                match kept {
                    Some(kept) if reply_cache::serve(&kept, now() - at, Some(readable)) => return Ok(kept),
                    Some(kept) if reply_cache::keep(&kept, Some(readable)) => {}
                    _ => {
                        let _ = root.remove_file(&path);
                    }
                }
            }
        }
        let body = self.page(url)?;
        if let Some(root) = &self.root
            && reply_cache::keep(&body, Some(readable))
        {
            // One that cannot be kept is asked for again.
            let _ = root.create_dir(CACHE).and_then(|()| root.write(&path, body.as_bytes()));
        }
        Ok(body)
    }
}

/// `reads` done away from the window, then `then` on it.
pub(super) fn away<T: Send + 'static>(
    app: &mut App,
    name: &str,
    reads: impl FnOnce(&Reader<'_>) -> T + Send + 'static,
    then: impl FnOnce(&mut App, T) -> Reply + 'static,
) -> Reply {
    let way = app.with(|way: &mut Way, _| Way { fetch: way.fetch.clone(), one_at_a_time: way.one_at_a_time.clone() });
    let root = app.folder.clone();
    let work = Work::begin(name, app.waker.clone(), move |asked, tell| {
        tell.say(reads(&Reader { way, root, asked }));
    });
    let work = match work {
        Ok(work) => work,
        Err(why) => return Reply::Threw(why),
    };
    let mut then = Some(then);
    Reply::Waits(Box::new(move |app| {
        Poll::Ready(match work.next() {
            None => return Poll::Pending,
            Some(Came::Found(found)) => match then.take() {
                Some(then) => then(app, found),
                None => return Poll::Pending,
            },
            Some(Came::Died(why)) => Reply::Threw(why),
            Some(Came::Over) => Reply::Threw("it ended without a word".into()),
        })
    }))
}
