//! `core/world/GraphLayout.kt`: where a web's nodes stand, by Fruchterman and Reingold's springs from a seed, so the same
//! web is always drawn the same way.
//!
//! Parity lane: `world-layout`.

use crate::ai::count;
use crate::everywhere::{cos, sin};
use crate::kotlin::random::Random;
use crate::shootout::{max_of, min_of};

use super::desk::geometry::at_least;

/// `GraphLayout.MARGIN`.
pub const MARGIN: f64 = 0.06;

/// `GraphLayout.force(nodes, edges, seed, iterations)`: each node with its place in the unit square. A node named twice
/// is given once, where its last stands.
#[must_use]
#[allow(clippy::many_single_char_names)] // Kotlin's own names.
pub fn force(nodes: &[String], edges: &[(String, String)], seed: i64, iterations: i32) -> Vec<(String, (f64, f64))> {
    let n = nodes.len();
    match nodes {
        [] => return Vec::new(),
        [one] => return vec![(one.clone(), (0.5, 0.5))],
        _ => {}
    }
    let index = |id: &String| nodes.iter().rposition(|x| x == id);
    let mut links: Vec<(usize, usize)> = Vec::new();
    for (a, b) in edges {
        if let (Some(i), Some(j)) = (index(a), index(b))
            && i != j
            && !links.contains(&(i, j))
        {
            links.push((i, j));
        }
    }
    let mut random = Random::new(seed);
    let mut round = |turn: fn(f64) -> f64| -> Vec<f64> {
        let mut at = |i: usize| {
            let angle = 2.0 * std::f64::consts::PI * count(i) / count(n);
            0.5 + 0.4 * turn(angle) + (random.next_double() - 0.5) * 0.01
        };
        (0..n).map(&mut at).collect()
    };
    let mut x = round(cos);
    let mut y = round(sin);
    let k = (1.0 / count(n)).sqrt();
    let steps = iterations.clamp(1, 1000);
    for step in 0..steps {
        let temperature = 0.1 * (1.0 - f64::from(step) / f64::from(steps));
        let mut dx = vec![0.0; n];
        let mut dy = vec![0.0; n];
        for i in 0..n {
            for j in i + 1..n {
                let mut ex: f64 = x[i] - x[j];
                let mut ey: f64 = y[i] - y[j];
                let mut d2 = ex * ex + ey * ey;
                if d2 < 1e-9 {
                    // Two on one spot are parted along their indices, so the result never depends on luck.
                    ex = 1e-3 * (count(i) - count(j));
                    ey = 1e-3;
                    d2 = ex * ex + ey * ey;
                }
                let f = k * k / d2;
                dx[i] += ex * f;
                dy[i] += ey * f;
                dx[j] -= ex * f;
                dy[j] -= ey * f;
            }
        }
        for (i, j) in &links {
            let (i, j) = (*i, *j);
            let ex = x[i] - x[j];
            let ey = y[i] - y[j];
            let d = at_least((ex * ex + ey * ey).sqrt(), 1e-6);
            let f = d / k;
            dx[i] -= ex * f;
            dy[i] -= ey * f;
            dx[j] += ex * f;
            dy[j] += ey * f;
        }
        // A gentle pull to the middle keeps loose pieces of the web on the page.
        for i in 0..n {
            dx[i] += (0.5 - x[i]) * 0.05;
            dy[i] += (0.5 - y[i]) * 0.05;
            let len = (dx[i] * dx[i] + dy[i] * dy[i]).sqrt();
            if len > 0.0 {
                let by = min_of(len, temperature);
                x[i] = (x[i] + dx[i] / len * by).clamp(0.0, 1.0);
                y[i] = (y[i] + dy[i] / len * by).clamp(0.0, 1.0);
            }
        }
    }
    let place = fitted(&x, &y);
    let mut out: Vec<(String, (f64, f64))> = Vec::new();
    for (i, id) in nodes.iter().enumerate() {
        match out.iter_mut().find(|(k, _)| k == id) {
            Some((_, at)) => *at = place(i),
            None => out.push((id.clone(), place(i))),
        }
    }
    out
}

/// Fitted to the square, keeping its shape.
fn fitted(x: &[f64], y: &[f64]) -> impl Fn(usize) -> (f64, f64) {
    let least = |v: &[f64]| v.iter().copied().reduce(min_of).unwrap_or(0.0);
    let most = |v: &[f64]| v.iter().copied().reduce(max_of).unwrap_or(0.0);
    let (min_x, min_y) = (least(x), least(y));
    let (wide, tall) = (most(x) - min_x, most(y) - min_y);
    let room = 1.0 - 2.0 * MARGIN;
    let scale = room / at_least(max_of(wide, tall), 1e-9);
    let off_x = MARGIN + (room - wide * scale) / 2.0;
    let off_y = MARGIN + (room - tall * scale) / 2.0;
    move |i| (off_x + (x[i] - min_x) * scale, off_y + (y[i] - min_y) * scale)
}
