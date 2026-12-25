//! `core/shootout/math/Matrix.kt`: a small dense square matrix, row-major, and the Cholesky factor of one (Phase S
//! §2). Newton's step and the Laplace covariance both come from the factor.
//!
//! Only `+`, `-`, `*`, `/` and `sqrt`, each correctly rounded on every system, in Kotlin's order: the lanes hold these
//! bit for bit.
//!
//! Parity lane: `shootout-math`.

use crate::shootout::{Thrown, double_of, max_of};

/// `Matrix`: a small dense square matrix, row-major.
#[derive(Debug, Clone, PartialEq)]
pub struct Matrix {
    /// Rows and columns.
    pub n: usize,
    /// The entries, row after row.
    pub data: Vec<f64>,
}

impl Matrix {
    /// `Matrix(n)`: all zeroes.
    pub fn zero(n: usize) -> Self {
        Self { n, data: vec![0.0; n * n] }
    }

    /// `Matrix(n, data)`: Kotlin requires `n × n` entries.
    pub fn of(n: usize, data: Vec<f64>) -> Result<Self, Thrown> {
        if data.len() != n * n {
            return Err(Thrown::argument(format!("a {n}\u{d7}{n} matrix needs {} entries, not {}", n * n, data.len())));
        }
        Ok(Self { n, data })
    }

    /// `get(i, j)`.
    pub fn get(&self, i: usize, j: usize) -> f64 {
        self.data[i * self.n + j]
    }

    /// `set(i, j, v)`.
    pub fn set(&mut self, i: usize, j: usize, v: f64) {
        self.data[i * self.n + j] = v;
    }

    /// `add`: adds `v` at (i, j); the fit builds its curvature one trial at a time this way.
    pub fn add(&mut self, i: usize, j: usize, v: f64) {
        self.data[i * self.n + j] += v;
    }

    /// `times`: this matrix times `v`.
    pub fn times(&self, v: &[f64]) -> Vec<f64> {
        let n = self.n;
        let mut out = vec![0.0; n];
        for (i, slot) in out.iter_mut().enumerate() {
            let mut s = 0.0;
            let row = i * n;
            for j in 0..n {
                s += self.data[row + j] * v[j];
            }
            *slot = s;
        }
        out
    }

    /// `quadratic`: vᵀ M v, a row skipped where `v` is zero.
    pub fn quadratic(&self, v: &[f64]) -> f64 {
        let n = self.n;
        let mut s = 0.0;
        for i in 0..n {
            let vi = v[i];
            if vi == 0.0 {
                continue;
            }
            let row = i * n;
            let mut r = 0.0;
            for j in 0..n {
                r += self.data[row + j] * v[j];
            }
            s += vi * r;
        }
        s
    }

    /// `sparseQuadratic`: xᵀ M x for an x given by its nonzero entries.
    pub fn sparse_quadratic(&self, index: &[usize], value: &[f64]) -> f64 {
        let mut s = 0.0;
        for a in 0..index.len() {
            let row = index[a] * self.n;
            let mut r = 0.0;
            for b in 0..index.len() {
                r += self.data[row + index[b]] * value[b];
            }
            s += value[a] * r;
        }
        s
    }

    /// `maxDiagonal`: the largest diagonal entry's size, by `maxOf` (a NaN wins).
    pub fn max_diagonal(&self) -> f64 {
        let mut m = 0.0;
        for i in 0..self.n {
            m = max_of(m, self.get(i, i).abs());
        }
        m
    }

    /// `largestRow`: the largest sum of a row's sizes, read as [`Cholesky::of`] reads a symmetric matrix: from its lower
    /// triangle.
    fn largest_row(&self) -> f64 {
        let mut m = 0.0;
        for i in 0..self.n {
            let mut row = 0.0;
            for j in 0..self.n {
                row += if j <= i { self.get(i, j) } else { self.get(j, i) }.abs();
            }
            m = max_of(m, row);
        }
        m
    }
}

/// `Cholesky`: the factor L of a symmetric positive-definite matrix (A = L Lᵀ), with the jitter that had to be added
/// to its diagonal to make it one.
#[derive(Debug, Clone, PartialEq)]
pub struct Cholesky {
    /// Rows and columns.
    pub n: usize,
    l: Vec<f64>,
    /// What was added to the diagonal.
    pub jitter: f64,
}

impl Cholesky {
    /// `solve`: x with A x = `b`.
    pub fn solve(&self, b: &[f64]) -> Vec<f64> {
        let (n, l) = (self.n, &self.l);
        let mut y = vec![0.0; n];
        for i in 0..n {
            let mut s = b[i];
            let row = i * n;
            for k in 0..i {
                s -= l[row + k] * y[k];
            }
            y[i] = s / l[row + i];
        }
        let mut x = vec![0.0; n];
        for i in (0..n).rev() {
            let mut s = y[i];
            for k in i + 1..n {
                s -= l[k * n + i] * x[k];
            }
            x[i] = s / l[i * n + i];
        }
        x
    }

    /// `inverse`: A⁻¹, symmetric. L⁻¹ by forward substitution, then A⁻¹ = L⁻ᵀ L⁻¹.
    pub fn inverse(&self) -> Matrix {
        let (n, l) = (self.n, &self.l);
        let mut inv = vec![0.0; n * n];
        for j in 0..n {
            inv[j * n + j] = 1.0 / l[j * n + j];
            for i in j + 1..n {
                let mut s = 0.0;
                let row = i * n;
                for k in j..i {
                    s -= l[row + k] * inv[k * n + j];
                }
                inv[row + j] = s / l[row + i];
            }
        }
        let mut out = Matrix::zero(n);
        for i in 0..n {
            for j in 0..=i {
                let mut s = 0.0;
                for k in i..n {
                    s += inv[k * n + i] * inv[k * n + j];
                }
                out.set(i, j, s);
                out.set(j, i, s);
            }
        }
        out
    }

    /// `of`: the factor of `a` plus `jitter` on its diagonal, or `None` when that is not positive definite. Only the
    /// lower triangle is read.
    pub fn of(a: &Matrix, jitter: f64) -> Option<Self> {
        let n = a.n;
        let mut l = vec![0.0; n * n];
        for i in 0..n {
            let row_i = i * n;
            for j in 0..=i {
                let row_j = j * n;
                let mut s = a.get(i, j) + if i == j { jitter } else { 0.0 };
                for k in 0..j {
                    s -= l[row_i + k] * l[row_j + k];
                }
                if i == j {
                    // `!(s > 0.0) || s.isNaN()`: a NaN is refused.
                    #[allow(clippy::neg_cmp_op_on_partial_ord)]
                    if !(s > 0.0) || s.is_nan() {
                        return None;
                    }
                    l[row_i + i] = s.sqrt();
                } else {
                    l[row_i + j] = s / l[row_j + j];
                }
            }
        }
        Some(Self { n, l, jitter })
    }

    /// `robust`: the factor of `a`, adding the smallest jitter (from a millionth of a millionth of its largest diagonal
    /// entry, tenfold each try) that makes it positive definite. Kotlin's `error` where even the last try, a jitter
    /// larger than every row put together (B36), fails: a NaN or an infinity in the lower triangle, the only part read.
    pub fn robust(a: &Matrix) -> Result<Self, Thrown> {
        if let Some(it) = Self::of(a, 0.0) {
            return Ok(it);
        }
        let scale = max_of(a.max_diagonal(), 1e-12);
        let mut jitter = scale * 1e-12;
        while jitter < scale * 1e4 {
            if let Some(it) = Self::of(a, jitter) {
                return Ok(it);
            }
            jitter *= 10.0;
        }
        if let Some(it) = Self::of(a, scale * 1e4 + double_of(a.n) * scale) {
            return Ok(it);
        }
        // The diagonal is small beside what is off it: twice the largest row outweighs that row and its diagonal both.
        let enough = 2.0 * a.largest_row();
        while jitter < enough {
            if let Some(it) = Self::of(a, jitter) {
                return Ok(it);
            }
            jitter *= 10.0;
        }
        Self::of(a, enough)
            .ok_or_else(|| Thrown::state("the matrix holds a NaN or an infinity; no jitter makes it positive definite"))
    }
}
