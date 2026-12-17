//! Sine and cosine without tables or floats, for the few directions needed per frame.
//!
//! Angles are `u16`, a full turn being 65 536; results are fixed point with 8 fractional bits
//! (256 = 1.0). Uses Bhaskara I's approximation, within about 0.2 % of the true value.

/// A half turn in angle units.
const HALF_TURN: u32 = 32_768;

/// A quarter turn in angle units.
pub const QUARTER_TURN: u16 = 16_384;

/// `sin(angle)` in 8.8 fixed point.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the quotient is at most 256; try_from is not const"
)]
pub const fn sin(angle: u16) -> i16 {
    let within_half = angle as u32 % HALF_TURN;
    // x(π − x) with π = 32768, scaled down by 2^12 to keep the products in 32 bits.
    let product = (within_half * (HALF_TURN - within_half)) >> 12;
    let numerator = 16 * product * 256;
    let denominator = 5 * ((HALF_TURN * HALF_TURN) >> 12) - 4 * product;
    let magnitude = (numerator / denominator) as i16;

    if angle as u32 >= HALF_TURN {
        -magnitude
    } else {
        magnitude
    }
}

/// `cos(angle)` in 8.8 fixed point.
#[must_use]
pub const fn cos(angle: u16) -> i16 {
    sin(angle.wrapping_add(QUARTER_TURN))
}

const _: () = {
    assert!(sin(0) == 0 && sin(QUARTER_TURN) == 256, "sin hits 0 and 1");
    assert!(
        sin(3 * QUARTER_TURN) == -256,
        "sin turns negative in the second half"
    );
    assert!(
        cos(0) == 256 && cos(2 * QUARTER_TURN) == -256,
        "cos is sin shifted"
    );
    assert!(
        sin(QUARTER_TURN / 3) > 126 && sin(QUARTER_TURN / 3) < 130,
        "sin(30°) is near 0.5"
    );
};
