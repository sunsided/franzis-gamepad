//! The 128x64 SSD1306 OLED, used as a 16x8 character terminal.
//!
//! Terminal mode keeps no frame buffer, which matters with 2 KiB of RAM.

use core::convert::Infallible;

use ssd1306::mode::TerminalMode;
use ssd1306::prelude::*;
use ssd1306::{I2CDisplayInterface, Ssd1306};

/// The display driver type for this board: I2C at address `0x3C`.
type Display = Ssd1306<I2CInterface<arduino_hal::I2c>, DisplaySize128x64, TerminalMode>;

/// Text screen on the OLED.
///
/// Display errors are dropped: the screen is output-only, and the serial log still reports
/// everything, so a flaky display must not stop the program.
pub struct Screen {
    /// The underlying driver.
    display: Display,
}

impl Screen {
    /// Initializes the display on `i2c` and clears it.
    pub fn new(i2c: arduino_hal::I2c) -> Self {
        let interface = I2CDisplayInterface::new(i2c);
        let mut display = Ssd1306::new(interface, DisplaySize128x64, DisplayRotation::Rotate0)
            .into_terminal_mode();
        let _ = display.init();
        let _ = display.clear();

        Self { display }
    }

    /// Moves the cursor to `column` (0–15) and `row` (0–7).
    pub fn go_to(&mut self, column: u8, row: u8) {
        let _ = self.display.set_position(column, row);
    }
}

impl ufmt::uWrite for Screen {
    type Error = Infallible;

    /// Writes `text` at the cursor; characters the font lacks are skipped.
    fn write_str(&mut self, text: &str) -> Result<(), Infallible> {
        for c in text.chars() {
            let _ = self.display.print_char(c);
        }

        Ok(())
    }
}
