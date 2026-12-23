//! `core/ai/remote/RemoteNotices.kt`: what a phone is told while the remote is out of sight: a question the desk now asks, a run
//! that has just finished, read off the feed before and the feed now. The first feed says nothing: it was no news.
//!
//! Parity lane: `remote-feed`.

use super::remote_feed::{Crew, RemoteFeed};
use crate::ai::take;
use crate::kotlin;

/// `RemoteNotices.Notice`: a later one of the same key takes its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// One a question or a run.
    pub key: String,
    /// Its title.
    pub title: String,
    /// Its line.
    pub line: String,
}

/// `RemoteNotices.between(before, after)`.
#[must_use]
pub fn between(before: Option<&RemoteFeed>, after: &RemoteFeed) -> Vec<Notice> {
    let Some(before) = before else { return Vec::new() };
    let asked = |id: &str| before.questions.iter().any(|q| q.id == id);
    let mut out: Vec<Notice> = after
        .questions
        .iter()
        .filter(|q| !asked(&q.id))
        .map(|q| {
            let who = if kotlin::is_blank(&q.who) { String::new() } else { format!(" ({})", take(&q.who, 40)) };
            Notice { key: format!("q:{}", q.id), title: format!("Your desk asks{who}"), line: take(&q.title, 160) }
        })
        .collect();
    let ran = |c: &Crew| before.crews.iter().any(|b| !b.over && b.conversation == c.conversation);
    out.extend(after.crews.iter().filter(|c| c.over && ran(c)).map(|c| {
        let said = c.tasks.iter().rev().find(|t| !kotlin::is_blank(&t.report)).map(|t| take(&t.report, 200));
        let line = said.unwrap_or_else(|| {
            if kotlin::is_blank(&c.limit) { "Open the remote for its review.".to_string() } else { c.limit.clone() }
        });
        Notice {
            key: format!("run:{}", c.conversation),
            title: format!("A run finished: {}", take(&c.title, 80)),
            line,
        }
    }));
    out
}

/// `RemoteNotices.going(feed)`: whether the phone should keep following: a run not over, or a question waiting.
#[must_use]
pub fn going(feed: Option<&RemoteFeed>) -> bool {
    feed.is_some_and(|f| f.crews.iter().any(|c| !c.over) || !f.questions.is_empty())
}
