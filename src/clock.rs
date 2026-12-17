//! A free-running time base on Timer1, read by polling: no interrupts, no shared state.

use arduino_hal::pac::TC1;

/// Clock ticks per second: 16 MHz CPU clock divided by the 1024 prescaler.
pub const TICKS_PER_SECOND: u32 = 15_625;

/// A point in time in clock ticks (64 µs each). Wraps every 2^16 ticks, about 4.2 s.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Instant(u16);

impl Instant {
    /// Ticks from `earlier` to `self`.
    ///
    /// Correct across one counter wrap, so only valid for spans shorter than about 4.2 s.
    #[must_use]
    pub const fn ticks_since(self, earlier: Self) -> u16 {
        self.0.wrapping_sub(earlier.0)
    }
}

/// Timer1 counting up at [`TICKS_PER_SECOND`], used only as a clock.
pub struct Clock {
    /// The timer; normal mode, never stopped once started.
    timer: TC1,
}

impl Clock {
    /// Starts Timer1 in normal mode with the 1024 prescaler.
    #[must_use]
    pub fn new(timer: TC1) -> Self {
        timer.tccr1a().reset();
        timer.tccr1b().write(|w| w.cs1().prescale_1024());

        Self { timer }
    }

    /// The current time.
    #[must_use]
    pub fn now(&self) -> Instant {
        Instant(self.timer.tcnt1().read().bits())
    }
}

/// Converts milliseconds to clock ticks, rounding down.
///
/// Spans above about 4.2 s do not fit the wrapping [`Instant`] and saturate at `u16::MAX`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "checked against u16::MAX first; TryFrom is not usable in const fn"
)]
#[must_use]
pub const fn ms_to_ticks(ms: u16) -> u16 {
    let ticks = ms as u32 * TICKS_PER_SECOND / 1000;
    if ticks > u16::MAX as u32 {
        u16::MAX
    } else {
        ticks as u16
    }
}
