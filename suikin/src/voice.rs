//! What a drop is made of.

/// Times are in seconds.
pub struct Voice {
    /// Until it is at its loudest.
    pub attack: f64,
    /// How far from its note it begins, as a share of it.
    pub bend: f64,
    /// How fast it comes to the note.
    pub glide: f64,
    /// How fast it dies away.
    pub last: f64,
    /// Its octave.
    pub second: f64,
    /// The small bubble that rises after it, and when.
    pub wet: f64,
    pub after: f64,
    /// The touch on the water: a breath of noise at its very start, below `dark` Hz.
    pub touch: f64,
    /// The same noise for as long as the drop.
    pub air: f64,
    pub dark: f64,
    /// Above this many Hz there is little of anything.
    pub soft: f64,
    /// 1: what pours slides from one note to the other. 0: a drop falls on each of the two instead, and nothing slides.
    pub flow: f64,
}

/// The sets one can choose from. They play the same score. The first is the default.
pub const SETS: [(&str, Voice); 3] = [
    // Creamy water: a small clean drop, on its note at once. A drop that slides to its note says "boing", so in this one
    // nothing slides: a panel, a workspace, a bubble and a splash are single drops too. What makes it water is the touch
    // and an octave that is gone before the note is.
    (
        "dew",
        Voice {
            attack: 0.005,
            bend: -0.06,
            glide: 0.004,
            last: 0.034,
            second: 0.75,
            wet: 0.0,
            after: 0.0,
            touch: 0.10,
            air: 0.0,
            dark: 1200.0,
            soft: 3400.0,
            flow: 0.0,
        },
    ),
    // Clear water: shorter and brighter, for a small speaker or a loud room.
    (
        "drop",
        Voice {
            attack: 0.009,
            bend: -0.42,
            glide: 0.013,
            last: 0.027,
            second: 0.12,
            wet: 0.22,
            after: 0.024,
            touch: 0.0,
            air: 0.08,
            dark: 900.0,
            soft: 3000.0,
            flow: 1.0,
        },
    ),
    // Dew that pours: a panel, a workspace, a bubble and a splash slide from one note to another.
    (
        "cream",
        Voice {
            attack: 0.005,
            bend: -0.12,
            glide: 0.005,
            last: 0.034,
            second: 0.75,
            wet: 0.0,
            after: 0.0,
            touch: 0.10,
            air: 0.0,
            dark: 1200.0,
            soft: 3400.0,
            flow: 1.0,
        },
    ),
];

/// No drop begins below this, in Hz, or it would be a thump.
pub const LOW: f64 = 236.0;

/// No two drops of real water are alike. These are the most a drop differs from what is written.
pub struct Drift {
    /// Its note, in cents: too little to be another one.
    pub cents: f64,
    /// How far it glides, and how long it lasts: from the first number to the second, times what is written.
    pub deep: (f64, f64),
    pub long: (f64, f64),
}
pub const DRIFT: Drift = Drift { cents: 6.0, deep: (0.84, 1.18), long: (0.93, 1.08) };

/// Chance, from a small generator (xorshift). Without a seed it always gives the middle.
#[derive(Clone, Copy)]
pub struct Luck(u64);
impl Luck {
    pub fn new(seed: u64) -> Luck {
        // Seeds that are close to each other would begin alike.
        Luck(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    pub fn none() -> Luck {
        Luck(0)
    }
    /// From -1 to 1.
    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        if self.0 == 0 { 0.0 } else { (self.0 >> 11) as f64 / (1u64 << 52) as f64 - 1.0 }
    }
    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * (0.5 + 0.5 * self.next())
    }
    /// The seed for a noise of its own, which is never without one.
    pub fn seed(&mut self) -> Luck {
        self.next();
        Luck::new(self.0 | 2)
    }
}
