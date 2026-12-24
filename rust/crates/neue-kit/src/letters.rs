//! How large Android sets letters when a person asks for larger ones: past a little, large words grow less than small ones.
//! Compose carries the table itself, so it is the same on every Android; the desktop multiplies.
//!
//! From Compose's `ui-unit` 1.11.2, `FontScaleConverterFactory` and `FontScaleConverterTable`, the version the APK has. A line's
//! height keeps its share of its letters' (`ui-text`, `resolveLineHeightInPx`), so a role needs only the one number.

/// The sizes the table is by, in sp.
const SIZES: [f32; 9] = [8.0, 10.0, 12.0, 14.0, 18.0, 20.0, 24.0, 30.0, 100.0];

/// What each size is, in dp, at the scales the table has, by a hundredth.
const TABLES: [(i32, [f32; 9]); 5] = [
    (115, [9.2, 11.5, 13.8, 16.4, 19.8, 21.8, 25.2, 30.0, 100.0]),
    (130, [10.4, 13.0, 15.6, 18.8, 21.6, 23.6, 26.4, 30.0, 100.0]),
    (150, [12.0, 15.0, 18.0, 22.0, 24.0, 26.0, 28.0, 30.0, 100.0]),
    (180, [14.4, 18.0, 21.6, 24.4, 27.6, 30.8, 32.8, 34.8, 100.0]),
    (200, [16.0, 20.0, 24.0, 26.0, 30.0, 34.0, 36.0, 38.0, 100.0]),
];

/// The least scale the table is used at.
const LEAST: f32 = 1.03;

/// `size` sp in dp with letters `scale` times their size (`TextUnit.toDp`).
#[must_use]
pub fn dp(size: f32, scale: f32) -> f32 {
    let key = (scale * 100.0) as i32;
    if scale < LEAST {
        return size * scale;
    }
    let above = TABLES.partition_point(|(k, _)| *k < key);
    match TABLES.get(above) {
        // Past the last, every size alike.
        None => size * scale,
        Some((k, table)) if *k == key => read(size, table),
        Some((k, table)) => {
            let (from, under) = above.checked_sub(1).map_or((100, &SIZES), |i| (TABLES[i].0, &TABLES[i].1));
            let (from, to) = (from as f32 / 100.0, *k as f32 / 100.0);
            let along = ((scale - from) / (to - from)).clamp(0.0, 1.0);
            let between: [f32; 9] = std::array::from_fn(|i| under[i] + (table[i] - under[i]) * along);
            read(size, &between)
        }
    }
}

/// `size` in a table of [`SIZES`]: its own place, or between the two about it.
fn read(size: f32, table: &[f32; 9]) -> f32 {
    let above = match SIZES.binary_search_by(|s| s.total_cmp(&size)) {
        Ok(at) => return table[at],
        Err(above) => above,
    };
    if above == SIZES.len() {
        return size * (table[8] / SIZES[8]);
    }
    let (from, under) = above.checked_sub(1).map_or((0.0, 0.0), |i| (SIZES[i], table[i]));
    under + (table[above] - under) * ((size - from) / (SIZES[above] - from))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) {
        assert!((a - b).abs() < 0.001, "{a}, not {b}");
    }

    /// The kit's three sizes at the scales Compose 1.11.2's table has, as its source writes them (`FontScaleConverterFactory`),
    /// a tablet's own 1.15 first. AOSP's own file has the same five from Android 14 (`android-14.0.0_r1`).
    #[test]
    fn the_kit_s_sizes_are_what_compose_s_table_says() {
        for (scale, label, text, title) in [
            (1.15, 13.8, 16.4, 21.8),
            (1.3, 15.6, 18.8, 23.6),
            (1.5, 18.0, 22.0, 26.0),
            (1.8, 21.6, 24.4, 30.8),
            (2.0, 24.0, 26.0, 34.0),
        ] {
            for (size, theirs) in [(12.0, label), (14.0, text), (20.0, title)] {
                near(dp(size, scale), theirs);
            }
        }
    }

    #[test]
    fn a_scale_and_a_size_between_two_of_the_table_s_stand_between_them() {
        // Half way from 1.8 to 2, a third from 1.15 to 1.3, and from no change to 1.15.
        near(dp(20.0, 1.9), 32.4);
        near(dp(14.0, 1.2), 17.2);
        near(dp(20.0, 1.075), 20.9);
        // Half way from 14 to 18, from nothing to 8, and past the last.
        near(dp(16.0, 2.0), 28.0);
        near(dp(4.0, 2.0), 8.0);
        near(dp(200.0, 2.0), 200.0);
    }

    #[test]
    fn small_and_very_large_scales_multiply() {
        for scale in [0.85, 1.0, 1.02, 2.1, 2.6] {
            near(dp(20.0, scale), 20.0 * scale);
        }
    }
}
