//! When the app plays its nights ([`nights`](super::nights)): while nobody uses it and the computer has room, and never beside
//! something heavy of the person's. Light work beside it is no reason to stop: a run is one thread, and slow by nature.
//!
//! Only what other programs take of the processor is looked at. A game that asks more of the graphics chip than of the processor
//! is not seen, and nor is a full screen.

/// How long nobody has touched the app before a run begins or goes on.
pub const IDLE_MS: i64 = 10 * 60_000;
/// How long between two looks at the computer.
pub const LOOK_MS: i64 = 5_000;
/// Looks in a row that something heavy has to be there for: one program starting is none.
const HEAVY_LOOKS: u32 = 3;
/// Looks in a row without it before a run goes on: some three minutes.
const LIGHT_LOOKS: u32 = 36;
/// What other programs take together, in processors, to be heavy.
const HEAVY_CORES: f64 = 2.0;
/// Or as a share of all the computer has, where it has few.
const HEAVY_SHARE: f64 = 0.35;

/// What the computer is at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Load {
    /// What every program but this one takes of the processor, in whole processors: 1.5 is one and a half of them.
    pub others: f64,
    /// How many it has.
    pub cores: i32,
}

impl Load {
    /// Whether that is something heavy.
    #[must_use]
    pub fn heavy(&self) -> bool {
        self.others >= HEAVY_CORES.min(HEAVY_SHARE * f64::from(self.cores.max(1)))
    }
}

/// Whether a run plays or waits, look by look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rest {
    heavy: u32,
    light: u32,
    waits: bool,
}

impl Rest {
    /// A look taken. Whether the run waits from now on.
    pub fn looks(&mut self, load: Load) -> bool {
        if load.heavy() {
            (self.heavy, self.light) = (self.heavy.saturating_add(1), 0);
        } else {
            (self.heavy, self.light) = (0, self.light.saturating_add(1));
        }
        self.waits = if self.waits { self.light < LIGHT_LOOKS } else { self.heavy >= HEAVY_LOOKS };
        self.waits
    }

    /// A look that told nothing: taken for something heavy, since the computer is the person's. Whether the run waits.
    pub fn unread(&mut self) -> bool {
        self.looks(Load { others: f64::INFINITY, cores: 1 })
    }

    /// Whether it waits.
    #[must_use]
    pub fn waits(&self) -> bool {
        self.waits
    }
}
