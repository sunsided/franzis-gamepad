//! Ball physics in fixed point: positions and speeds in sixteenths of a pixel, per frame.
//!
//! Pure `const fn`s, checked at compile time by the assertions at the bottom.

use crate::art::{BALL_SIZE, HAND_HEIGHT};

/// Fixed-point units per pixel.
pub const SUB: i16 = 16;

/// Topmost screen row the ball and hands may occupy; the wall line is the row above.
pub const FIELD_TOP: i16 = 10;

/// Screen row of the bottom wall line; nothing moves into it.
pub const FIELD_BOTTOM: i16 = 63;

/// Lowest top-edge position of the ball, in fixed point.
const BALL_MAX_Y: i16 = (FIELD_BOTTOM - BALL_SIZE) * SUB;

/// Highest top-edge position of the ball, in fixed point.
const BALL_MIN_Y: i16 = FIELD_TOP * SUB;

/// Horizontal speed of a serve: 1.5 px per frame.
pub const SERVE_SPEED: i16 = 24;

/// Horizontal speed cap: 4 px per frame, below the hands' 5-pixel catch window, so the ball
/// can never jump past a hand between two frames.
pub const MAX_SPEED: i16 = 64;

/// Half the vertical span over which ball and hand overlap, in pixels: the largest possible
/// offset between their centers at contact.
const CONTACT_HALF_SPAN: i16 = HAND_HEIGHT.midpoint(BALL_SIZE);

/// Converts a fixed-point coordinate to whole pixels, rounding toward negative infinity.
pub const fn to_pixels(fixed: i16) -> i16 {
    fixed >> 4
}

/// Bounces a ball moving to top edge `y` with vertical speed `vy` off the walls.
///
/// Returns the corrected position and speed, and whether a wall was hit.
pub const fn bounce(y: i16, vy: i16) -> (i16, i16, bool) {
    if y < BALL_MIN_Y {
        (2 * BALL_MIN_Y - y, -vy, true)
    } else if y > BALL_MAX_Y {
        (2 * BALL_MAX_Y - y, -vy, true)
    } else {
        (y, vy, false)
    }
}

/// The horizontal speed after a return: about 6 % faster, at least one unit, capped.
pub const fn speed_up(speed: i16) -> i16 {
    let faster = speed + speed / 16 + 1;
    if faster > MAX_SPEED {
        MAX_SPEED
    } else {
        faster
    }
}

/// The vertical speed after a hand hit, from `offset`: ball center minus hand center in pixels.
///
/// Hits near the hand's middle fly flat; hits near its ends leave at up to 45°.
pub const fn deflect(offset: i16, speed: i16) -> i16 {
    let clamped = if offset > CONTACT_HALF_SPAN {
        CONTACT_HALF_SPAN
    } else if offset < -CONTACT_HALF_SPAN {
        -CONTACT_HALF_SPAN
    } else {
        offset
    };

    clamped * speed / CONTACT_HALF_SPAN
}

const _: () = {
    assert!(
        bounce(BALL_MIN_Y - 5, -20).0 == BALL_MIN_Y + 5,
        "top wall mirrors the overshoot"
    );
    assert!(
        bounce(BALL_MIN_Y - 5, -20).1 == 20,
        "top wall reverses vertical speed"
    );
    assert!(
        bounce(BALL_MAX_Y + 3, 20).0 == BALL_MAX_Y - 3,
        "bottom wall mirrors the overshoot"
    );
    assert!(!bounce(BALL_MIN_Y + 1, 5).2, "no bounce inside the field");
    assert!(
        speed_up(SERVE_SPEED) > SERVE_SPEED,
        "returns speed the ball up"
    );
    assert!(speed_up(MAX_SPEED) == MAX_SPEED, "speed is capped");
    assert!(deflect(0, 40) == 0, "a center hit flies flat");
    assert!(
        deflect(CONTACT_HALF_SPAN, 40) == 40,
        "an edge hit leaves at 45 degrees"
    );
    assert!(deflect(-100, 40) == -40, "offsets beyond contact clamp");
    assert!(
        to_pixels(-1) == -1 && to_pixels(SUB) == 1,
        "pixel conversion floors"
    );
};
