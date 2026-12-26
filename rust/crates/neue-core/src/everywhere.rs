//! `exp`, `ln`, `pow` and their kind, the same number to the last bit on every system: for whatever is decided, dealt, rated or
//! put in an order.
//!
//! The standard library asks each system's own, and those differ in the last bit. A choice can hang on that bit. To
//! Shootout's picker a pair of hands and the same pair the other way round are worth exactly as much, and an Intel Mac chose
//! the other way round from every other machine; two devices in sync would each show their own. These are the FreeBSD
//! library's, in Rust alone (`libm`): sums, products and bits, each of which every processor rounds alike. `sqrt` is one of
//! those, and stays the standard library's.
//!
//! What only draws, moves or sounds keeps the system's own, and is named in the law below.

/// `e` to the power `x`.
#[must_use]
pub fn exp(x: f64) -> f64 {
    libm::exp(x)
}

/// The natural logarithm.
#[must_use]
pub fn ln(x: f64) -> f64 {
    libm::log(x)
}

/// The logarithm to ten.
#[must_use]
pub fn log10(x: f64) -> f64 {
    libm::log10(x)
}

/// `x` to the power `y`.
#[must_use]
pub fn pow(x: f64, y: f64) -> f64 {
    libm::pow(x, y)
}

/// The sine.
#[must_use]
pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

/// The cosine.
#[must_use]
pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{cos, exp, ln, log10, pow, sin};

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
            bits(sin),
            [
                0x3fb9_8eae_cb8b_cb2c,
                0xbfe4_9d6e_6946_19b8,
                0x3fee_d577_f9c5_1e4b,
                0xbfce_9fb8_d648_30e3,
                0x3fed_6c91_ec98_1d38,
                0xbfe2_f244_27cf_d97b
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

    /// The logarithm of a whole power of ten is that power: the digits of a number are counted by it.
    #[test]
    fn a_power_of_ten_is_a_whole_number() {
        for power in -20_i32..=20 {
            let x: f64 = format!("1e{power}").parse().expect("a number");
            assert_eq!(log10(x).to_bits(), f64::from(power).to_bits(), "{power}");
        }
    }

    /// What may ask the system, by the start of its path: nothing here chooses, rates or puts in an order.
    const LEFT: &[(&str, &str)] = &[
        ("ai/avatar/", "Ai's face as it is drawn"),
        ("ai/chessy/", "Chessy as she is drawn and moves"),
        ("audio/", "sounds"),
        ("input/triangle_cursor.rs", "the cursor as it is drawn"),
        ("kotlin/floats.rs", "Kotlin's own for Float, which the faces draw with"),
        (
            "layout/mod.rs",
            "Kotlin's own for Float: it chooses a Fitted layout, but narrowed to 32 bits, where a last bit of 64 is gone",
        ),
        ("look/", "the grounds as they are drawn"),
        ("motion/", "how cards move"),
        ("present/", "a slide as it is drawn"),
        ("world/desk/", "how Ai's sign breathes"),
        (
            "world/graph_layout.rs",
            "a graph as it is drawn, which is the Kotlin app's to the pixel by the same circle to begin on",
        ),
    ];

    /// The same in `neue-pages`: what draws, and what a hand did on the one screen it did it on.
    const LEFT_IN_PAGES: &[(&str, &str)] = &[
        ("art_crop.rs", "a picture turned to by a wheel or two fingers"),
        ("chessy/", "Chessy as she is drawn, moves and is petted"),
        ("companion/hands.rs", "how far a finger went"),
        ("fingers.rs", "how far a finger went"),
        ("foil.rs", "the foil as it is drawn"),
        ("markers.rs", "a group's colours as they are drawn"),
        ("pages/duel/", "dice, arrows and cards as they are drawn, and how far a hand went"),
        ("pages/present/", "words turned on a slide, and how far a hand went"),
        ("pages/shootout/mod.rs", "how far a swipe went"),
        ("pages/world/avatar.rs", "Ai as it is drawn on its desktop"),
        ("pages/world/hands.rs", "how far a hand went"),
        ("present/", "a slide as it is drawn"),
        ("reader/drawing.rs", "a guide's colours as they are drawn"),
        ("shell/", "how far a hand went"),
        ("zen.rs", "how far a hand went"),
    ];

    /// Nothing else in the core or in its pages asks the system for one.
    #[test]
    fn what_decides_never_asks_the_system() {
        const OWN: &[&str] = &[
            "exp", "exp2", "exp_m1", "ln", "ln_1p", "log2", "log10", "powf", "cbrt", "hypot", "sin", "cos", "tan",
            "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "sin_cos",
        ];
        let crates = Path::new(env!("CARGO_MANIFEST_DIR"));
        for (source, least, left) in
            [(crates.join("src"), 400, LEFT), (crates.join("../neue-pages/src"), 300, LEFT_IN_PAGES)]
        {
            asks_only_where_it_is_named(OWN, &source, least, left);
        }
    }

    fn asks_only_where_it_is_named(own: &[&str], source: &Path, least: usize, left_to: &[(&str, &str)]) {
        let mut all = Vec::new();
        files(source, &mut all);
        assert!(all.len() > least, "{} files", all.len());
        let mut used = vec![false; left_to.len()];
        for path in all {
            let name = path.strip_prefix(source).expect("under it").to_string_lossy().replace('\\', "/");
            let text = fs::read_to_string(&path).expect("text");
            let asks = |line: &str| {
                let has = |name: &&&str| line.contains(&format!(".{name}(")) || line.contains(&format!("f64::{name}"));
                own.iter().find(has).filter(|_| !line.trim_ascii_start().starts_with("//")).copied()
            };
            let Some((at, own)) = text.lines().enumerate().find_map(|(at, line)| Some((at + 1, asks(line)?))) else {
                continue;
            };
            let left = left_to.iter().position(|(start, _)| name.starts_with(start));
            assert!(left.is_some() || name == "everywhere.rs", "{name}:{at} asks the system for {own}: use everywhere");
            if let Some(left) = left {
                used[left] = true;
            }
        }
        let idle: Vec<&str> =
            left_to.iter().zip(used).filter(|(_, used)| !used).map(|((start, _), _)| *start).collect();
        assert!(idle.is_empty(), "named and asking for nothing: {idle:?}");
    }
}
