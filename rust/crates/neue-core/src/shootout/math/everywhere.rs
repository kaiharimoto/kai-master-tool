//! `exp`, `ln`, `pow` and `cos` for all of `shootout`: the same number, to the last bit, on every system.
//!
//! The standard library asks each system's own, and those differ in the last bit. Which hand is asked about next can hang on
//! that bit: a pair of hands and the same pair the other way round are worth exactly as much to the picker, and an Intel Mac
//! chose the other way round from every other machine. These are the FreeBSD library's, in Rust alone (`libm`): sums, products
//! and bits, each of which every processor rounds alike. `sqrt` is one of those, and stays the standard library's.

/// `e` to the power `x`.
pub(crate) fn exp(x: f64) -> f64 {
    libm::exp(x)
}

/// The natural logarithm.
pub(crate) fn ln(x: f64) -> f64 {
    libm::log(x)
}

/// `x` to the power `y`.
pub(crate) fn pow(x: f64, y: f64) -> f64 {
    libm::pow(x, y)
}

/// The cosine.
pub(crate) fn cos(x: f64) -> f64 {
    libm::cos(x)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{cos, exp, ln, pow};

    /// Every system runs this, and has these bits and no others. All but the cosines are Java's `StrictMath`'s too.
    #[test]
    fn every_system_has_the_same_bits() {
        let at = [0.1, -0.7, 1.3, -2.9, 7.45, -13.2];
        let bits = |of: fn(f64) -> f64| at.map(|x| of(x).to_bits());
        assert_eq!(
            bits(exp),
            [
                0x3ff1_aec7_b35a_00d4,
                0x3fdf_c80d_b9dd_5542,
                0x400d_5ab8_3615_f8b4,
                0x3fac_2c00_e553_650e,
                0x409a_df73_dc61_a520,
                0x3ebf_0c45_88fd_75dd
            ]
        );
        assert_eq!(
            bits(|x| ln(x.abs())),
            [
                0xc002_6bb1_bbb5_5515,
                0xbfd6_d3c3_24e1_3f50,
                0x3fd0_ca93_7be1_b9dc,
                0x3ff1_090e_2031_5212,
                0x4000_10d2_84c3_eac9,
                0x4004_a448_b89d_80b3
            ]
        );
        assert_eq!(
            bits(|x| pow(0.55, x)),
            [
                0x3fee_249a_9e66_309d,
                0x3ff8_5085_d946_884e,
                0x3fdd_6bac_326c_6260,
                0x4016_a599_49ce_fd16,
                0x3f87_d32f_e432_34d8,
                0x40a4_e4a1_15f9_ed0b
            ]
        );
        assert_eq!(
            bits(cos),
            [
                0x3fef_d712_f9a8_17c1,
                0x3fe8_7996_529f_9d93,
                0x3fd1_1eb3_682a_4c5f,
                0xbfef_1216_dba3_40c9,
                0x3fd9_2843_cf85_b11b,
                0x3fe9_c9cd_274d_fa25
            ]
        );
    }

    fn files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).expect("the source") {
            let path = entry.expect("a file").path();
            if path.is_dir() { files(&path, out) } else { out.push(path) }
        }
    }

    /// No system's own comes back into `shootout`.
    #[test]
    fn nothing_here_asks_the_system() {
        const OWN: &[&str] = &[
            "exp", "exp2", "exp_m1", "ln", "ln_1p", "log2", "log10", "powf", "powi", "cbrt", "hypot", "sin", "cos",
            "tan", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "sin_cos",
        ];
        let mut all = Vec::new();
        files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shootout"), &mut all);
        assert!(all.len() > 20, "{all:?}");
        for path in all {
            let text = fs::read_to_string(&path).expect("text");
            for (at, line) in text.lines().enumerate() {
                let asks = |name: &&&str| line.contains(&format!(".{name}(")) || line.contains(&format!("f64::{name}"));
                let own = OWN.iter().find(asks);
                assert!(
                    own.is_none(),
                    "{}:{} asks the system for {own:?}: use math::everywhere",
                    path.display(),
                    at + 1
                );
            }
        }
    }
}
