//! `core/duel/mapper/train/HardwarePlan.kt`: the network's size, the batch and the workers a machine can carry, from what the
//! trainer's probe says of it. What the person set is never replaced.
//!
//! Parity lane: `train-words`.

use crate::kotlin;
use crate::kotlinx::{self, Config};
pub use crate::stored::generated::{HardwarePlan, HardwareProbe, ModelTier};

/// `HardwarePlan.SLOW_STEPS`: a GPU no faster than this stays at the smallest network.
pub const SLOW_STEPS: f64 = 20.0;
/// `HardwarePlan.PHONE_INT8`: a phone runs the desk's weights at 8 bits, and never trains.
pub const PHONE_INT8: bool = true;

const GIB: i64 = 1 << 30;

/// `HardwareProbe.parse(text)`: none when it is no probe.
#[must_use]
pub fn parse(text: &str) -> Option<HardwareProbe> {
    kotlinx::decode(kotlin::trim(text), &Config { ignore_unknown_keys: true, ..Config::DEFAULT }).ok()
}

/// `HardwareProbe.gpu`.
#[must_use]
pub fn gpu(p: &HardwareProbe) -> bool {
    matches!(p.device.as_str(), "cuda" | "rocm" | "mps")
}

/// `plan.next(probed)`: the plan once the machine was probed again, or Ai proposed one.
#[must_use]
pub fn next(plan: &HardwarePlan, probed: &HardwarePlan) -> HardwarePlan {
    if plan.personal { plan.clone() } else { HardwarePlan { personal: false, ..probed.clone() } }
}

/// `HardwarePlan.of(p, cores)`.
#[must_use]
pub fn of(p: &HardwareProbe, cores: i32) -> HardwarePlan {
    let gpu = gpu(p);
    let mem = p.memory_bytes;
    let slow = p.steps_per_s > 0.0 && p.steps_per_s <= SLOW_STEPS;
    // Apple's memory is the whole machine's, so more of it is asked for.
    let (large, middle) = if p.device == "mps" { (64, 32) } else { (12, 6) };
    let tier = if !gpu || slow || mem < middle * GIB {
        ModelTier::S
    } else if mem >= large * GIB {
        ModelTier::L
    } else {
        ModelTier::M
    };
    let batch = match tier {
        ModelTier::S if gpu => 256,
        ModelTier::M => 128,
        ModelTier::L if mem >= 20 * GIB => 128,
        ModelTier::S | ModelTier::L => 64,
    };
    let spare = cores.wrapping_sub(1).max(1);
    let workers = if gpu { spare } else { (spare / 2).max(1) };
    let on = if gpu {
        let name = if kotlin::is_blank(&p.device_name) { kotlin::uppercase(&p.device) } else { p.device_name.clone() };
        format!("{name}, {} GiB", mem / GIB)
    } else {
        format!("the CPU ({} cores)", p.cpu_cores)
    };
    let why = format!("Tier {} on {on}: the engine maps on {workers} workers.", tier.serial_name());
    let mixed = matches!(p.device.as_str(), "cuda" | "rocm");
    HardwarePlan { tier, batch, workers, minutes: 30, mixed, why, personal: false }
}
