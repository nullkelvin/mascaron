//! Numbers that look random, but are the same every time. This is PCG64 as NumPy has it, down to the last digit, so faces
//! get the dots that they always got.

use crate::math::{exp, ln};

pub struct Chance {
    state: u128,
    step: u128,
    kept: Option<u32>,
}

const TIMES: u128 = 0x2360_ed05_1fc6_5da4_4385_df64_9fcc_f645;

impl Chance {
    pub fn new(seed: u32) -> Self {
        // spread the seed over a pool of four numbers, and draw the start from it
        let mut k = 0x43b0_d7e5u32;
        let mut hash = |v: u32| {
            let v = v ^ k;
            k = k.wrapping_mul(0x931e_8875);
            let v = v.wrapping_mul(k);
            v ^ v >> 16
        };
        let mix = |x: u32, y: u32| {
            let v = x.wrapping_mul(0xca01_f9dd).wrapping_sub(y.wrapping_mul(0x4973_f715));
            v ^ v >> 16
        };
        let mut pool = [seed, 0, 0, 0].map(&mut hash);
        for from in 0..4 {
            for to in 0..4 {
                if from != to {
                    pool[to] = mix(pool[to], hash(pool[from]));
                }
            }
        }
        let mut k = 0x8b51_f9ddu32;
        let mut words = [0u64; 8];
        for (i, w) in words.iter_mut().enumerate() {
            let v = pool[i % 4] ^ k;
            k = k.wrapping_mul(0x58f3_8ded);
            let v = v.wrapping_mul(k);
            *w = (v ^ v >> 16) as u64;
        }
        let long = |i: usize| (words[i] | words[i + 1] << 32) as u128;
        let (start, step) = (long(0) << 64 | long(2), (long(4) << 64 | long(6)) << 1 | 1);
        let mut c = Chance { state: 0, step, kept: None };
        c.go();
        c.state = c.state.wrapping_add(start);
        c.go();
        c
    }

    fn go(&mut self) {
        self.state = self.state.wrapping_mul(TIMES).wrapping_add(self.step);
    }

    fn long(&mut self) -> u64 {
        self.go();
        ((self.state >> 64) as u64 ^ self.state as u64).rotate_right((self.state >> 122) as u32)
    }

    fn short(&mut self) -> u32 {
        if let Some(v) = self.kept.take() {
            return v;
        }
        let v = self.long();
        self.kept = Some((v >> 32) as u32);
        v as u32
    }

    /// From 0 up to, but not including, 1.
    pub fn part(&mut self) -> f64 {
        (self.long() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }

    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.part()
    }

    #[inline(never)]
    pub fn parts(&mut self, n: usize) -> Vec<f64> {
        (0..n).map(|_| self.part()).collect()
    }

    /// `n` numbers of places in a list, each as often as its weight says.
    #[inline(never)]
    pub fn choose(&mut self, weights: impl Iterator<Item = f64>, n: usize) -> Vec<usize> {
        let mut sum = 0.0;
        let sums: Vec<f64> = weights
            .map(|w| {
                sum += w;
                sum
            })
            .collect();
        (0..n)
            .map(|_| {
                let v = self.part() * sum;
                sums.partition_point(|&s| s <= v).min(sums.len() - 1)
            })
            .collect()
    }

    /// The numbers from 0 to n - 1 in any order.
    pub fn shuffled(&mut self, n: usize) -> Vec<usize> {
        let mut v: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let range = i as u32 + 1;
            let mut m = self.short() as u64 * range as u64;
            if (m as u32) < range {
                let least = (u32::MAX - i as u32) % range;
                while (m as u32) < least {
                    m = self.short() as u64 * range as u64;
                }
            }
            v.swap(i, (m >> 32) as usize);
        }
        v
    }
}

/// Numbers around 0, spread like most things in nature (Marsaglia and Tsang's ziggurat).
pub struct Bell {
    x: [f64; 257],
    f: [f64; 257],
}

const END: f64 = 3.654_152_885_361_009;
const FULL: f64 = 4_503_599_627_370_496.0; // 2^52

impl Bell {
    pub fn new() -> Self {
        let f = |x: f64| exp(-0.5 * x * x);
        let area = 0.004_928_673_233_992_336;
        // x[i]: how wide layer i is, the widest first; layer 0 also has the tail
        let (mut x, mut g) = ([0.0; 257], [0.0; 257]);
        (x[0], x[1]) = (area / f(END), END);
        for i in 2..256 {
            x[i] = (-2.0 * ln(area / x[i - 1] + f(x[i - 1]))).sqrt();
        }
        for i in 0..257 {
            g[i] = f(x[i]);
        }
        Bell { x, f: g }
    }

    #[inline(never)]
    pub fn draw(&self, c: &mut Chance) -> f64 {
        loop {
            let r = c.long();
            // NumPy counts its layers from the narrowest one, except for the tail
            let layer = (r & 255) as usize;
            let i = if layer == 0 { 0 } else { 256 - layer };
            let minus = r >> 8 & 1 == 1;
            let part = r >> 9 & 0x000f_ffff_ffff_ffff;
            let x = part as f64 / FULL * self.x[i];
            let sign = |x: f64| if minus { -x } else { x };
            if x < self.x[i + 1] {
                return sign(x);
            }
            if i == 0 {
                loop {
                    let a = -ln(1.0 - c.part()) / END;
                    let b = -ln(1.0 - c.part());
                    if b + b > a * a {
                        return if part >> 8 & 1 == 1 { -(END + a) } else { END + a };
                    }
                }
            }
            if self.f[i] + (self.f[i + 1] - self.f[i]) * c.part() < exp(-0.5 * x * x) {
                return sign(x);
            }
        }
    }
}
