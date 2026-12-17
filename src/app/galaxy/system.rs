//! The galaxy generator: every star system unfolds from three 16-bit words.
//!
//! Each galaxy starts from its own seed; each system reads its position, economy,
//! government, tech level, population and name from bits of the seed, and two twists lead
//! to the next one. Nothing is stored: a system is recomputed whenever it is needed.

use handheld::display::Line;

use super::words::{self, word};

/// Systems per galaxy.
pub const SYSTEMS: u8 = 128;

/// Galaxies; the hyperdrive goes round in a circle.
pub const GALAXIES: u8 = 8;

/// Chart rows systems can sit on.
pub const CHART_HEIGHT: u8 = 52;

/// The seed of galaxy 1.
const ORIGIN: Seed = Seed([0x3E91, 0x71C4, 0x2B6D]);

/// Three words that the systems of a galaxy unfold from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Seed([u16; 3]);

impl Seed {
    /// The seed of the first system in galaxy `galaxy` (0-based).
    #[must_use]
    pub const fn galaxy(galaxy: u8) -> Self {
        let g = galaxy as u16;
        let [a, b, c] = ORIGIN.0;
        Self([
            a ^ g.wrapping_mul(0x1D3B),
            b.wrapping_add(g << 8),
            c.wrapping_add(g.wrapping_mul(0x6A09)),
        ])
    }

    /// The seed one step on.
    #[must_use]
    pub const fn twist(self) -> Self {
        let [a, b, c] = self.0;
        Self([b, c, (a.rotate_left(3) ^ b).wrapping_add(c)])
    }

    /// The seed of the next system: two steps on.
    #[must_use]
    #[inline(never)]
    pub const fn next(self) -> Self {
        self.twist().twist()
    }
}

/// A star system, as read from its seed.
#[derive(Clone, Copy)]
pub struct System {
    /// The seed it was read from; names and descriptions read more of it.
    seed: Seed,
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "every accessor reads a few bits of the seed on purpose"
)]
impl System {
    /// Reads the system with seed `seed`.
    #[must_use]
    pub const fn new(seed: Seed) -> Self {
        Self { seed }
    }

    /// Column on the chart, 0 to 127.
    #[must_use]
    pub const fn x(self) -> u8 {
        (self.seed.0[1] >> 8) as u8 & 127
    }

    /// Row on the chart, 0 to [`CHART_HEIGHT`] − 1.
    #[must_use]
    pub const fn y(self) -> u8 {
        (self.seed.0[0] >> 8) as u8 % CHART_HEIGHT
    }

    /// Kind of economy, 0 to 7; see [`words::ECONOMY`].
    const fn economy(self) -> u8 {
        self.seed.0[2] as u8 & 7
    }

    /// Kind of government, 0 to 7; see [`words::GOVERNMENT`].
    const fn government(self) -> u8 {
        (self.seed.0[1] >> 3) as u8 & 7
    }

    /// Tech level, 1 to 15.
    #[must_use]
    pub const fn tech(self) -> u8 {
        1 + (self.seed.0[0] as u8 & 7) + ((self.seed.0[2] >> 13) as u8 & 7)
    }

    /// Population in tenths of a billion, 1 to 70.
    #[must_use]
    pub const fn population(self) -> u8 {
        1 + self.tech() * 3 + self.government() + self.economy() * 2
    }

    /// The name of the economy.
    #[must_use]
    pub fn economy_name(self) -> words::Word {
        word(words::ECONOMY + self.economy())
    }

    /// The name of the government.
    #[must_use]
    pub fn government_name(self) -> words::Word {
        word(words::GOVERNMENT + self.government())
    }

    /// Writes the system's name: two or three syllables.
    pub fn write_name(self, line: &mut Line) {
        let [a, b, c] = self.seed.0;
        let picks = [(c >> 8) as u8, b as u8, (a >> 11) as u8];
        let syllables = if a & 0x40 == 0 { 2 } else { 3 };

        for pick in picks.into_iter().take(syllables) {
            line.push_bytes(word(words::SYLLABLE + (pick & 31)).as_bytes());
        }
    }

    /// The words of the description, as word numbers: how the world is thought of, the
    /// look of its landmark, the landmark, and its speciality.
    #[must_use]
    pub const fn description(self) -> [u8; 4] {
        let [a, b, c] = self.seed.twist().0;
        [
            pick(words::REPUTE, a),
            pick(words::LOOK, b >> 5),
            pick(words::LANDMARK, c >> 9),
            pick(words::SPECIALITY, a >> 12),
        ]
    }
}

/// Word `base` plus three bits of `bits`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "only the low three bits are kept"
)]
const fn pick(base: u8, bits: u16) -> u8 {
    base + (bits as u8 & 7)
}

/// Calls `visit` with the index and the system for every system of galaxy `galaxy`, in
/// order. Takes a `dyn` closure so the loop is compiled once for all callers.
#[inline(never)]
pub fn each_system(galaxy: u8, visit: &mut dyn FnMut(u8, System)) {
    let mut seed = Seed::galaxy(galaxy);
    for index in 0..SYSTEMS {
        visit(index, System::new(seed));
        seed = seed.next();
    }
}

/// System number `index` of galaxy `galaxy`.
#[must_use]
#[inline(never)]
pub fn system(galaxy: u8, index: u8) -> System {
    let mut found = System::new(ORIGIN);
    each_system(galaxy, &mut |at, system| {
        if at == index {
            found = system;
        }
    });

    found
}

const _: () = {
    let first = System::new(Seed::galaxy(0));
    assert!(
        first.y() < CHART_HEIGHT && first.x() < 128,
        "systems lie on the chart"
    );
    assert!(
        first.tech() >= 1 && first.tech() <= 15,
        "tech levels run 1 to 15"
    );
    assert!(
        Seed::galaxy(1).0[0] != Seed::galaxy(0).0[0],
        "galaxies start from different seeds"
    );
};
