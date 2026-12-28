//! City blocks assembled from a modular architecture kit.
//!
//! * [`modules`]: the kit modules the generator knows, with their sizes.
//! * [`roman`]: the Roman block (insula) generator: a block's size, its
//!   street sides and a seed in, a list of placed modules out. No art is
//!   needed to run it.
//! * [`block`]: finds the blocks of a city, the rectangles of homes and
//!   shops between its streets.
//! * [`pack`]: the optional kit pack that holds the meshes and textures.
//!   It is built outside the repository from art its owner bought (see
//!   docs/ROMAN.md) and never ships with the source; without it the game
//!   draws its usual buildings.

pub mod block;
pub mod modules;
pub mod pack;
pub mod roman;

/// A small, fixed random number generator (SplitMix64), so a seed gives
/// the same block on every machine and with every version of the
/// dependencies.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0.0..1.0`.
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniform in `0..n` (0 when `n` is 0).
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// Mixes numbers into a seed (the seed of a block from the city's and the
/// block's place).
pub fn mix(a: u64, b: u64) -> u64 {
    Rng::new(a ^ b.wrapping_mul(0xD6E8_FEB8_6659_FD93)).next_u64()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_generator_is_fixed() {
        // These numbers must never change: saved cities keep their blocks.
        let mut r = Rng::new(42);
        assert_eq!([r.next_u64(), r.next_u64()], [2949826092126892291, 5139283748462763858]);
        assert!((0..1000).all(|_| (0.0..1.0).contains(&r.unit())));
        assert!((0..1000).all(|_| r.below(7) < 7));
    }
}
