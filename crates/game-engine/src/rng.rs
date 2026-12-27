use serde::{Deserialize, Serialize};

/// SplitMix64, fixed v1 algorithm. State and calls never enter player observations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Rng {
    pub state: u64,
    pub calls: u64,
}
impl Rng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed,
            calls: 0,
        }
    }
    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        self.calls += 1;
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        assert!(n > 0);
        // Rejection sampling removes modulo bias.
        let n = n as u64;
        let threshold = n.wrapping_neg() % n;
        loop {
            let x = self.next();
            if x >= threshold {
                return (x % n) as usize;
            }
        }
    }
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i + 1);
            items.swap(i, j);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_splitmix64_seed_zero_vector() {
        let mut r = Rng::new(0);
        assert_eq!(r.next(), 0xe220a8397b1dcdaf);
        assert_eq!(r.next(), 0x6e789e6aa1b965f4);
        assert_eq!(r.next(), 0x06c45d188009454f);
        assert_eq!(r.calls, 3);
    }
}
