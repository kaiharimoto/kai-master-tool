//! The frame meter (`shell/FrameMeter.kt`), from the palette's "Show frame times": how fast the window is drawing, read off
//! the frames themselves: frames a second, the typical frame, the slow one in twenty and the worst of the last few seconds.
//! In the corner, written twice a second. It asks for every frame while it is shown, since a meter has to, so it is for looking
//! at the app and never left on; nothing about it is stored.

use neue_core::motion::frame_stats::{FrameStats, Reading};
use neue_kit::grounds::Ground;
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};

use super::App;
use super::palette::Command;

/// How often its line is written, in nanoseconds.
const EVERY_NS: i64 = 500_000_000;

/// The meter, while it is shown.
#[derive(Debug, Clone)]
pub struct FrameMeter {
    stats: FrameStats,
    line: String,
    written: i64,
}

impl Default for FrameMeter {
    fn default() -> Self {
        Self { stats: FrameStats::default(), line: "\u{2014}".to_string(), written: 0 }
    }
}

impl FrameMeter {
    /// A frame was drawn at `now`, in nanoseconds on a clock that never stands at nothing. Whether its line says something
    /// else now.
    pub fn drew(&mut self, now: i64) -> bool {
        self.stats.feed(now);
        if now - self.written < EVERY_NS {
            return false;
        }
        self.written = now;
        let Some(reading) = self.stats.reading() else { return false };
        let line = said(&reading);
        std::mem::replace(&mut self.line, line) != self.line
    }

    /// What it says.
    pub fn line(&self) -> &str {
        &self.line
    }
}

fn said(r: &Reading) -> String {
    let (median, p95, worst) = (ms(r.median_ms), ms(r.p95_ms), ms(r.worst_ms));
    format!("{} fps \u{b7} {median} \u{b7} p95 {p95} \u{b7} worst {worst}", r.fps as i32)
}

fn ms(v: f32) -> String {
    let tenths = (v * 10.0 + 0.5) as i32;
    format!("{}.{} ms", tenths / 10, tenths % 10)
}

/// The palette's row that shows it, or puts it away.
pub(super) fn command(app: &App) -> Command {
    let words = if app.meter.is_some() { "Hide frame times" } else { "Show frame times" };
    Command::new("App", words, |app: &mut App| {
        app.meter = if app.meter.is_some() { None } else { Some(FrameMeter::default()) };
    })
}

/// The meter over the window's bottom left corner, while it is shown.
pub(super) fn draw(kit: &Kit, app: &App) -> Option<Node> {
    let meter = app.meter.as_ref()?;
    let (across, down) = (kit.px(8.0), kit.px(4.0));
    let line = kit.label(&meter.line, false).with(Modifier::Padding(across, down, across, down));
    let held = line.outside(vec![Modifier::Ground(Ground::Paper(kit.colors.paper))]).named("frame times");
    let edge = kit.px(12.0);
    Some(
        Node::stack((Bias::START, Bias::END), vec![held])
            .with(Modifier::FillMaxSize)
            .with(Modifier::Padding(edge, 0, 0, edge)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_line_is_written_twice_a_second_from_what_the_frames_took() {
        let mut meter = FrameMeter::default();
        assert_eq!(meter.line(), "\u{2014}");
        let frame = 16_666_667;
        assert!(!meter.drew(EVERY_NS), "one frame is no interval");
        let written: Vec<i64> = (1..=60).filter(|n| meter.drew(EVERY_NS + n * frame)).collect();
        assert_eq!(written, [30], "the second time it says the same");
        assert_eq!(meter.line(), "60 fps \u{b7} 16.7 ms \u{b7} p95 16.7 ms \u{b7} worst 16.7 ms");
        // Half a second hidden is a frame; a second and more is none, and the line stands.
        assert!(meter.drew(EVERY_NS + 90 * frame));
        assert!(meter.line().ends_with("worst 500.0 ms"), "{}", meter.line());
        let stood = meter.line().to_string();
        assert!(!meter.drew(10 * EVERY_NS));
        assert_eq!(meter.line(), stood);
        assert_eq!([ms(0.0), ms(0.04), ms(0.05), ms(16.96)], ["0.0 ms", "0.0 ms", "0.1 ms", "17.0 ms"]);
    }
}
