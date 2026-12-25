//! How long the window takes to answer a hand, written down for whoever measures it (`tools/rewrite/ten-minutes.py`):
//! `NEUE_PREVIEW_TIMES=<file>` has every press, key and turn of the wheel that asks for a frame leave a line there, once the frame
//! it asked for is on the screen. Without it nothing is counted.

use std::fs::File;
use std::io::Write;
use std::time::{Duration, Instant};

use winit::event::{ElementState, WindowEvent};

const FILE: &str = "NEUE_PREVIEW_TIMES";

/// One input under way.
struct Under {
    began: Instant,
    /// The page it was made on, and what it was.
    page: &'static str,
    what: String,
    /// How long it took to be done, the page laid out in it included where that was owed.
    done: Duration,
}

/// The file, and the input whose frame is not drawn yet.
pub struct Times {
    file: File,
    under: Option<Under>,
    /// Whether a frame was asked for since it began.
    asked: bool,
}

impl Times {
    /// None where nobody asked.
    pub fn asked() -> Option<Self> {
        let file = File::options().create(true).append(true).open(std::env::var_os(FILE)?).ok()?;
        Some(Times { file, under: None, asked: false })
    }

    /// `event` begins, on `page`. A pointer that only moves is not a press.
    pub fn begins(&mut self, event: &WindowEvent, page: &'static str) {
        self.asked = false;
        let what = match event {
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } if event.state == ElementState::Pressed => {
                format!("key {:?}", event.physical_key)
            }
            WindowEvent::MouseInput { state, button, .. } => format!("{button:?} {state:?}"),
            WindowEvent::MouseWheel { .. } => "wheel".to_string(),
            _ => return,
        };
        self.under = Some(Under { began: Instant::now(), page, what, done: Duration::ZERO });
    }

    /// A frame was asked for.
    pub fn asks(&mut self) {
        self.asked = true;
    }

    /// The event is done. One that asked for no frame changed nothing, and is not counted.
    pub fn done(&mut self) {
        let first = |under: &Under| under.done.is_zero();
        if let Some(under) = self.under.as_mut().filter(|under| first(under)) {
            under.done = under.began.elapsed().max(Duration::from_nanos(1));
            if !self.asked {
                self.under = None;
            }
        }
    }

    /// A frame is on the screen, begun at `began`, laid out by `laid` and painted and handed over by now; the page is `page` now.
    pub fn drawn(&mut self, began: Instant, laid: Instant, page: &'static str) {
        let Some(under) = self.under.take() else { return };
        let ms = |of: Duration| of.as_secs_f64() * 1_000.0;
        let (all, done) = (ms(under.began.elapsed()), ms(under.done));
        let (lays, paints) = (ms(laid - began), ms(laid.elapsed()));
        // A line that cannot be written is one less to read.
        let _ =
            writeln!(self.file, "{}\t{page}\t{}\t{done:.2}\t{lays:.2}\t{paints:.2}\t{all:.2}", under.page, under.what);
    }
}
