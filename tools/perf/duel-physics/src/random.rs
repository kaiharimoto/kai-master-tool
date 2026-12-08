//! Kotlin's `Random(seed: Long)`: `XorWowRandom(seed.toInt(), (seed shr 32).toInt())`, and its `nextInt(until)`, bit for bit,
//! so a shuffle's riffle (`DuelRandom.riffle`) deals the same order as the app's.

pub struct KRandom {
    x: i32,
    y: i32,
    z: i32,
    w: i32,
    v: i32,
    addend: i32,
}

impl KRandom {
    pub fn new(seed: i64) -> KRandom {
        let seed1 = seed as i32;
        let seed2 = (seed >> 32) as i32;
        let mut r = KRandom { x: seed1, y: seed2, z: 0, w: 0, v: !seed1, addend: (seed1 << 10) ^ ((seed2 as u32) >> 4) as i32 };
        for _ in 0..64 {
            r.next_int();
        }
        r
    }

    pub fn next_int(&mut self) -> i32 {
        let mut t = self.x;
        t ^= ((t as u32) >> 2) as i32;
        self.x = self.y;
        self.y = self.z;
        self.z = self.w;
        let v0 = self.v;
        self.w = v0;
        t = (t ^ (t << 1)) ^ v0 ^ (v0 << 4);
        self.v = t;
        self.addend = self.addend.wrapping_add(362437);
        t.wrapping_add(self.addend)
    }

    fn next_bits(&mut self, bit_count: i32) -> i32 {
        let r = self.next_int();
        // The JVM masks a shift's distance to five bits: `ushr(32)` is `ushr(0)`.
        (((r as u32).wrapping_shr((32 - bit_count) as u32)) as i32) & ((-bit_count) >> 31)
    }

    /// `Random.nextInt(until)`: `nextInt(0, until)`.
    pub fn next_int_until(&mut self, until: i32) -> i32 {
        let n = until;
        assert!(n > 0);
        if n & n.wrapping_neg() == n {
            let bit_count = 31 - n.leading_zeros() as i32;
            self.next_bits(bit_count)
        } else {
            loop {
                let bits = ((self.next_int() as u32) >> 1) as i32;
                let v = bits % n;
                if bits.wrapping_sub(v).wrapping_add(n - 1) >= 0 {
                    return v;
                }
            }
        }
    }
}
