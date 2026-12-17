//! The four-way + pad: one push button per direction, each pulling its pin LOW when pressed.

#[cfg(target_arch = "avr")]
use arduino_hal::port::{Pin, mode};

/// One direction of the + pad.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// SW3, wired to D4.
    Up,
    /// SW1, wired to D2.
    Down,
    /// SW2, wired to D3.
    Left,
    /// SW4, wired to D5.
    Right,
}

impl Button {
    /// All buttons, in the order [`Pad`] stores and reports them.
    pub const ALL: [Self; 4] = [Self::Up, Self::Down, Self::Left, Self::Right];

    /// Short uppercase label for the display and the serial log.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Up => "UP",
            Self::Down => "DOWN",
            Self::Left => "LEFT",
            Self::Right => "RIGHT",
        }
    }

    /// Bit of this button inside a [`Buttons`] mask.
    const fn mask(self) -> u8 {
        1 << self as u8
    }
}

/// Snapshot of which pad buttons are held down.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Buttons(u8);

impl Buttons {
    /// A snapshot with only `button` held down.
    #[must_use]
    pub const fn only(button: Button) -> Self {
        Self(button.mask())
    }

    /// Whether `button` is held down in this snapshot.
    #[must_use]
    pub const fn is_pressed(self, button: Button) -> bool {
        self.0 & button.mask() != 0
    }

    /// Buttons held in `self` that were not held in `previous`.
    #[must_use]
    pub const fn newly_pressed(self, previous: Self) -> Self {
        Self(self.0 & !previous.0)
    }

    /// Whether no button is held down.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// The + pad's input pins, configured with the internal pull-ups.
#[cfg(target_arch = "avr")]
pub struct Pad {
    /// One pin per button, indexed in [`Button::ALL`] order.
    pins: [Pin<mode::Input<mode::PullUp>>; 4],
}

#[cfg(target_arch = "avr")]
impl Pad {
    /// Takes the pad pins, in [`Button::ALL`] order: up (D4), down (D2), left (D3), right (D5).
    #[must_use]
    pub fn new(pins: [Pin<mode::Input<mode::PullUp>>; 4]) -> Self {
        Self { pins }
    }

    /// Reads all buttons once. No debouncing: callers poll slowly enough that bounce is harmless.
    #[must_use]
    pub fn read(&self) -> Buttons {
        let mut held = 0;
        for (button, pin) in Button::ALL.iter().zip(&self.pins) {
            if pin.is_low() {
                held |= button.mask();
            }
        }

        Buttons(held)
    }
}
