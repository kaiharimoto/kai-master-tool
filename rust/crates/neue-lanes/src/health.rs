//! R7.14's lane, the app's own health, in the shapes `ParityHealth.kt` wrote Kotlin's answers: `frame-stats`.

use neue_core::motion::frame_stats::{self, FrameStats, Reading};
use serde_json::{Value, json};

use crate::course::{list, long, text};

/// `frame-stats`: the meter fed one time after another, and what it reads after each.
pub fn frame_stats(input: &Value) -> Value {
    if text(input, "op") == "fixed" {
        return json!([frame_stats::GAP_NS]);
    }
    let mut stats = if input["size"].is_null() {
        FrameStats::default()
    } else {
        FrameStats::new(usize::try_from(long(input, "size")).expect("a size"))
    };
    let bits = |x: f32| format!("{:08x}", x.to_bits());
    let said = |r: Reading| json!([bits(r.fps), bits(r.median_ms), bits(r.p95_ms), bits(r.worst_ms), r.frames]);
    let times = list(input, "times")[0].as_array().expect("times");
    let mut read = Vec::new();
    for (i, time) in times.iter().enumerate() {
        stats.feed(time.as_i64().expect("a time"));
        if times.len() <= 40 || i % 20 == 0 || i + 1 == times.len() {
            read.push(stats.reading().map(said));
        }
    }
    json!([read])
}
