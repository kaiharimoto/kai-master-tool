//! This computer's own time (`ZoneId.systemDefault()`): how far its clock is ahead of UTC at a moment, by the system's
//! own rules for its place, summer time in them.

use chrono::{Local, Offset, TimeZone};

/// How many milliseconds this computer's clock is ahead of UTC at `at`, epoch milliseconds; none for a moment no
/// calendar reaches.
pub fn ahead(at: i64) -> i64 {
    let ahead = Local.timestamp_millis_opt(at).single().map(|there| there.offset().fix().local_minus_utc());
    ahead.map_or(0, |seconds| i64::from(seconds) * 1_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_is_within_a_day_of_utc_and_a_moment_out_of_reach_is_utcs() {
        for at in [0, 1_797_893_759_000, -1_000_000_000_000] {
            let ahead = ahead(at);
            assert!(ahead.abs() < 86_400_000 && ahead % 1_000 == 0, "{at}: {ahead}");
        }
        assert_eq!(ahead(i64::MAX), 0);
        assert_eq!(ahead(i64::MIN), 0);
    }
}
