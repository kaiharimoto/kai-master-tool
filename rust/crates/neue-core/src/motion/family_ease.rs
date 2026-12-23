//! `core/motion/FamilyEase.kt`: the family's one easing, `cubic-bezier(0.2, 0, 0, 1)`.
//!
//! Parity lane: `world-path`.

/// `FamilyEase.ease(t)`.
#[must_use]
pub fn ease(t: f32) -> f32 {
    let p = t.clamp(0.0, 1.0);
    let mut u = p;
    for _ in 0..8 {
        let x = bez(u, 0.2, 0.0) - p;
        let dx = bez_d(u, 0.2, 0.0);
        // Kotlin's `return@repeat` ends this round alone; `u` is the same in the next, so it ends them all.
        if dx.abs() < 1e-6 {
            break;
        }
        u = (u - x / dx).clamp(0.0, 1.0);
    }
    bez(u, 0.0, 1.0)
}

fn bez(u: f32, p1: f32, p2: f32) -> f32 {
    let v = 1.0 - u;
    3.0 * v * v * u * p1 + 3.0 * v * u * u * p2 + u * u * u
}

fn bez_d(u: f32, p1: f32, p2: f32) -> f32 {
    let v = 1.0 - u;
    3.0 * v * v * p1 + 6.0 * v * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)
}
