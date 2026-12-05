//! The random stream every rule draws from (`simrandom.js`): a seeded 32-bit generator that counts its draws, its
//! state kept and set by saves. The reference holds one for the page, seeded from `Math.random`; each room holds its
//! own, seeded by its host, so every machine draws the same numbers.

/// The first three words of the state before any draw; the fourth is the seed (`seedSim`).
const START: [u32; 3] = [0x9e37_79b9, 0x243f_6a88, 0xb7e1_5162];
/// Draws passed over once seeded, uncounted, so that seeds near each other part at once.
const WARM_UP: usize = 15;
const TWO_TO_THE_32: f64 = 4_294_967_296.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Random {
    state: [u32; 4],
    draws: u64,
    seed: u32,
}

impl Random {
    /// A stream from its seed (`seedSim`).
    #[must_use]
    pub fn seeded(seed: u32) -> Self {
        let mut random = Self { state: [START[0], START[1], START[2], seed], draws: 0, seed };
        for _ in 0..WARM_UP {
            random.draw();
        }
        random.draws = 0;
        random
    }

    /// The next number, from 0 up to but not 1, in steps of 2⁻³² (`simRandom`).
    pub fn draw(&mut self) -> f64 {
        // The reference's a, b, c and d; the fourth only counts.
        let [first, second, third, counter] = self.state;
        self.draws += 1;
        let drawn = first.wrapping_add(second).wrapping_add(counter);
        let mixed = third.rotate_left(21).wrapping_add(drawn);
        self.state = [second ^ (second >> 9), third.wrapping_add(third << 3), mixed, counter.wrapping_add(1)];
        f64::from(drawn) / TWO_TO_THE_32
    }

    /// The four words the next draw starts from (`simRandomState`).
    #[must_use]
    pub const fn state(&self) -> [u32; 4] {
        self.state
    }

    /// Sets where the stream stands, as a save restores it, leaving its count and seed (`setSimRandomState`).
    pub const fn set_state(&mut self, state: [u32; 4]) {
        self.state = state;
    }

    /// The numbers drawn since seeding (`simRandomDraws`).
    #[must_use]
    pub const fn draws(&self) -> u64 {
        self.draws
    }

    #[must_use]
    pub const fn seed(&self) -> u32 {
        self.seed
    }
}
