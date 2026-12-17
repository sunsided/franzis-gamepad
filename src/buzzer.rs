//! The piezo buzzer on D6, driven by toggling the pin in software.

use arduino_hal::hal::port::PD6;
use arduino_hal::port::{Pin, mode};

/// Half period of the beep tone in microseconds: about 2.7 kHz, the piezo's loudest frequency.
const HALF_PERIOD_US: u32 = 185;

/// Full tone periods per beep: about 25 ms.
const BEEP_PERIODS: u16 = 68;

/// The piezo buzzer.
pub struct Buzzer {
    /// D6, driven directly; idles LOW.
    pin: Pin<mode::Output, PD6>,
}

impl Buzzer {
    /// Takes D6, already configured as an output.
    pub fn new(pin: Pin<mode::Output, PD6>) -> Self {
        Self { pin }
    }

    /// Plays a short click-like beep.
    ///
    /// shortcut: blocks the CPU for about 25 ms; move to a timer-driven tone once games need
    /// sound while drawing.
    pub fn beep(&mut self) {
        for _ in 0..BEEP_PERIODS {
            self.pin.set_high();
            arduino_hal::delay_us(HALF_PERIOD_US);
            self.pin.set_low();
            arduino_hal::delay_us(HALF_PERIOD_US);
        }
    }
}
