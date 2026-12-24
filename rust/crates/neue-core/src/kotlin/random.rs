//! `kotlin.random.Random(seed: Long)`, bit for bit: the duel's chance comes from it (`DuelRandom`), so a seed deals
//! the same hand, shuffles the same deck and throws the same die here as in the app.
//!
//! Kotlin's seeded `Random` is `XorWowRandom(seed.toInt(), (seed shr 32).toInt())` on every platform. What it draws
//! is the stdlib's own arithmetic on top, ported here as it reads, with its surprises:
//!
//! - `nextLong()` is `nextInt().toLong().shl(32) + nextInt()`: the second half is sign-extended and **added**, so a
//!   negative low half borrows from the high one.
//! - `nextInt(until)` for a power of two takes the top bits of one draw; otherwise it draws again while the
//!   remainder would be biased.
//! - `nextDouble()` takes 26 bits from one draw and 27 from the next.
//!
//! Parity lane: `duel-log` (the draws themselves, through `DuelRandom.forEntry`).

/// Kotlin's seeded `Random`: `XorWowRandom`.
#[derive(Debug, Clone)]
pub struct Random {
    x: i32,
    y: i32,
    z: i32,
    w: i32,
    v: i32,
    addend: i32,
}

/// `Long.toInt()`: the low 32 bits, as a two's-complement Int.
fn low_int(value: i64) -> i32 {
    let low = u32::try_from(value.cast_unsigned() & 0xffff_ffff).expect("32 bits");
    low.cast_signed()
}

/// `Int ushr n`, with the JVM's shift distance taken mod 32.
fn ushr(value: i32, distance: i32) -> i32 {
    let by = u32::try_from(distance & 31).expect("masked to five bits");
    (value.cast_unsigned() >> by).cast_signed()
}

impl Random {
    /// `Random(seed)`.
    #[must_use]
    pub fn new(seed: i64) -> Self {
        let seed1 = low_int(seed);
        let seed2 = low_int(seed >> 32);
        let mut random = Self { x: seed1, y: seed2, z: 0, w: 0, v: !seed1, addend: (seed1 << 10) ^ ushr(seed2, 4) };
        // Some trivial seeds give several values with zeroes in the upper bits, so the first 64 are thrown away.
        for _ in 0..64 {
            random.next_int();
        }
        random
    }

    /// `nextInt()`.
    pub fn next_int(&mut self) -> i32 {
        let mut t = self.x;
        t ^= ushr(t, 2);
        self.x = self.y;
        self.y = self.z;
        self.z = self.w;
        let v0 = self.v;
        self.w = v0;
        t = (t ^ (t << 1)) ^ v0 ^ (v0 << 4);
        self.v = t;
        self.addend = self.addend.wrapping_add(362_437);
        t.wrapping_add(self.addend)
    }

    /// `nextBits(bitCount)`: the upper `bit_count` bits of one draw (none for 0).
    fn next_bits(&mut self, bit_count: i32) -> i32 {
        let r = self.next_int();
        ushr(r, 32 - bit_count) & ((-bit_count) >> 31)
    }

    /// `nextInt(until)`: `nextInt(0, until)`.
    ///
    /// # Panics
    ///
    /// `until` is not above 0, where Kotlin throws.
    pub fn next_int_until(&mut self, until: i32) -> i32 {
        self.next_int_range(0, until)
    }

    /// `nextInt(from, until)`.
    ///
    /// # Panics
    ///
    /// `until` is not above `from`, where Kotlin throws. Every caller in the port asks with a range it has checked.
    pub fn next_int_range(&mut self, from: i32, until: i32) -> i32 {
        assert!(until > from, "Random range is empty: [{from}, {until})");
        let n = until.wrapping_sub(from);
        if n > 0 || n == i32::MIN {
            let rnd = if n & n.wrapping_neg() == n {
                let bit_count = 31 - i32::try_from(n.leading_zeros()).expect("at most 32");
                self.next_bits(bit_count)
            } else {
                loop {
                    let bits = ushr(self.next_int(), 1);
                    let v = bits % n;
                    if bits.wrapping_sub(v).wrapping_add(n - 1) >= 0 {
                        break v;
                    }
                }
            };
            from.wrapping_add(rnd)
        } else {
            loop {
                let rnd = self.next_int();
                if (from..until).contains(&rnd) {
                    break rnd;
                }
            }
        }
    }

    /// `nextLong()`: `nextInt().toLong().shl(32) + nextInt()`.
    pub fn next_long(&mut self) -> i64 {
        let high = i64::from(self.next_int()) << 32;
        high.wrapping_add(i64::from(self.next_int()))
    }

    /// `nextBoolean()`: one bit.
    pub fn next_boolean(&mut self) -> bool {
        self.next_bits(1) != 0
    }

    /// `nextDouble()`: 26 bits and 27 bits, over 2^53.
    pub fn next_double(&mut self) -> f64 {
        let hi = i64::from(self.next_bits(26));
        let lo = i64::from(self.next_bits(27));
        let whole = (hi << 27) + lo;
        // Below 2^53, so the conversion is exact, as `Long.toDouble()` is there.
        let exact = u32::try_from(whole >> 32).map(f64::from).expect("53 bits") * 4_294_967_296.0
            + f64::from(u32::try_from(whole & 0xffff_ffff).expect("32 bits"));
        exact / 9_007_199_254_740_992.0
    }

    /// `nextFloat()`: 24 bits over 2^24, so every answer is a float exactly.
    pub fn next_float(&mut self) -> f32 {
        let bits = self.next_bits(24);
        let (high, low) = (bits >> 8, bits & 0xff);
        let part = |n: i32| f32::from(u16::try_from(n).unwrap_or_default());
        (part(high) * 256.0 + part(low)) / 16_777_216.0
    }

    /// `nextDouble(from, until)`: [`Random::next_double`] of the way along, never `until` itself. No caller's range is
    /// too wide for a double.
    pub fn next_double_range(&mut self, from: f64, until: f64) -> f64 {
        let r = from + self.next_double() * (until - from);
        if r >= until { until.next_down() } else { r }
    }

    /// `Iterable.shuffled(random)`: a copy shuffled by `MutableList.shuffle(random)`, which swaps each place from the
    /// last down to the second with one at or before it. Not `DuelRandom.riffle`, which also draws for the first.
    pub fn shuffled<T: Clone>(&mut self, list: &[T]) -> Vec<T> {
        let mut out = list.to_vec();
        for i in (1..out.len()).rev() {
            let bound = i32::try_from(i + 1).expect("a list the size of an Int");
            let j = usize::try_from(self.next_int_until(bound)).expect("not below 0");
            out.swap(i, j);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_halves_of_a_seed() {
        assert_eq!(low_int(0x1_0000_0002), 2);
        assert_eq!(low_int(-1), -1);
        assert_eq!(low_int(0xffff_ffff), -1);
        assert_eq!(ushr(-1, 28), 15);
        assert_eq!(ushr(-1, 32), -1, "a shift of 32 is a shift of 0");
    }

    #[test]
    fn a_double_is_below_one() {
        let mut r = Random::new(7);
        for _ in 0..1000 {
            let d = r.next_double();
            assert!((0.0..1.0).contains(&d));
        }
    }
}
