//! `core/duel/mapper/train/TrainerLink.kt`, borrowed: `TrainConfig.LIMITS`, the bounds in words that `train_tune`'s
//! description says. The config itself is R7's.

/// `TrainConfig.LIMITS`.
pub(crate) const LIMITS: &str = "lr 1e-6–1e-2, batch 8–1024, epochs 1–50, weight decay 0–0.3, warmup 0–10,000 steps, value and policy weights 0–10, at most 24 hours a round, validation 5–50 %.";
