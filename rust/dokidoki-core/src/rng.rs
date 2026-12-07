extern "C" {
    fn arc4random_buf(buf: *mut u8, nbytes: usize);
}

/// Fast, zero-dependency Xoshiro256++ PRNG seeded from macOS `arc4random_buf`.
#[derive(Clone, Debug)]
pub struct Xoshiro256PlusPlus {
    s: [u64; 4],
}

impl Xoshiro256PlusPlus {
    /// Creates a new generator seeded by the OS CSPRNG.
    pub fn from_os_entropy() -> Self {
        let mut bytes = [0u8; 32];
        unsafe {
            arc4random_buf(bytes.as_mut_ptr(), bytes.len());
        }
        let mut s = [0u64; 4];
        for (i, chunk) in bytes.chunks_exact(8).enumerate() {
            s[i] = u64::from_le_bytes(chunk.try_into().unwrap());
        }
        if s == [0; 4] {
            s = [
                0x9e37_79b9_7f4a_7c15,
                0xbf58_476d_1ce4_e5b9,
                0x94d0_49bb_1331_11eb,
                0x517c_c1b7_2722_0a95,
            ];
        }
        Self { s }
    }

    /// Creates a deterministic generator from a 64-bit seed (for unit tests).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn from_seed(seed: u64) -> Self {
        let mut x = seed;
        let mut next_splitmix = || {
            x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        };
        let mut s = [
            next_splitmix(),
            next_splitmix(),
            next_splitmix(),
            next_splitmix(),
        ];
        if s == [0; 4] {
            s[0] = 1;
        }
        Self { s }
    }

    /// Generates the next 64-bit unsigned integer.
    pub fn next_u64(&mut self) -> u64 {
        let result = self.s[0]
            .wrapping_add(self.s[3])
            .rotate_left(23)
            .wrapping_add(self.s[0]);

        let t = self.s[1] << 17;

        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];

        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);

        result
    }

    /// Generates a uniform `f64` in `[0.0, 1.0)`.
    pub fn next_f64(&mut self) -> f64 {
        let top53 = self.next_u64() >> 11;
        (top53 as f64) * (1.0 / ((1u64 << 53) as f64))
    }

    /// Generates a uniform `u32` in the inclusive range `[min, max]`.
    #[allow(dead_code)]
    pub fn gen_range_u32(&mut self, min: u32, max: u32) -> u32 {
        if min >= max {
            return min;
        }
        let span = (max - min) as u64 + 1;
        let offset = (self.next_f64() * (span as f64)) as u64;
        min + (offset.min(span - 1) as u32)
    }
}
