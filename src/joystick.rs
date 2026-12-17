//! The analog thumb stick: two potentiometers read through the ADC.
//!
//! Measured raw ranges (10-bit): X on A0 runs from about 91–105 (left) through about 540
//! (center) to about 1005–1016 (right). Y on A1 is inverted: about 33 (up), about 510
//! (center), about 1003–1010 (down). At rest the readings jitter by about ±15.
//! The stick's push switch (SW6) does not work on this board and is ignored.

use arduino_hal::Adc;
use arduino_hal::hal::port::{PC0, PC1};
use arduino_hal::port::{Pin, mode};

/// Smallest change in either raw axis value that counts as movement rather than ADC noise.
const NOISE: u16 = 16;

/// One raw reading of both axes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// Raw 10-bit X value from A0; grows to the right.
    pub x: u16,
    /// Raw 10-bit Y value from A1; grows downward.
    pub y: u16,
}

impl Position {
    /// Whether this reading differs from `other` by more than ADC noise on either axis.
    #[must_use]
    pub const fn moved_from(self, other: Self) -> bool {
        self.x.abs_diff(other.x) > NOISE || self.y.abs_diff(other.y) > NOISE
    }
}

/// The stick's two analog inputs.
pub struct Joystick {
    /// Horizontal axis, A0.
    x: Pin<mode::Analog, PC0>,
    /// Vertical axis, A1.
    y: Pin<mode::Analog, PC1>,
}

impl Joystick {
    /// Wraps the already-configured analog pins A0 (X) and A1 (Y).
    #[must_use]
    pub fn new(x: Pin<mode::Analog, PC0>, y: Pin<mode::Analog, PC1>) -> Self {
        Self { x, y }
    }

    /// Samples both axes once; blocks for two ADC conversions (about 0.2 ms).
    pub fn read(&self, adc: &mut Adc) -> Position {
        Position {
            x: self.x.analog_read(adc),
            y: self.y.analog_read(adc),
        }
    }
}
