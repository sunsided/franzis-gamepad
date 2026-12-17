//! Input mapping demo for the FRANZIS "Spiele Programmieren mit KI" handheld (`ATmega328P`).
//!
//! Shows the + pad buttons and the raw joystick axes on the OLED, beeps on every new button
//! press, and logs each change over serial at 115200 baud.
//!
//! ```mermaid
//! flowchart LR
//!     poll[read pad + stick] --> buttons{buttons changed?}
//!     buttons -- yes --> rb[beep, log, redraw rows 4-7]
//!     buttons -- no --> stick{stick moved?}
//!     rb --> stick
//!     stick -- yes --> rs[log, redraw rows 1-2]
//!     stick -- no --> wait[sleep POLL_MS]
//!     rs --> wait
//!     wait --> poll
//! ```

#![no_std]
#![no_main]

mod buzzer;
mod joystick;
mod pad;
mod screen;

use core::convert::Infallible;

use arduino_hal::Adc;
use arduino_hal::adc::AdcSettings;
use arduino_hal::prelude::*;
use panic_halt as _;
use ufmt::{uWrite, uwrite, uwriteln};

use crate::buzzer::Buzzer;
use crate::joystick::{Joystick, Position};
use crate::pad::{Button, Buttons, Pad};
use crate::screen::Screen;

/// Serial log baud rate.
const BAUD: u32 = 115_200;

/// I2C clock for the OLED in Hz; the SSD1306 supports fast mode.
const I2C_HZ: u32 = 400_000;

/// Pause between input polls in milliseconds; also long enough to ride out button bounce.
const POLL_MS: u32 = 10;

/// First screen row of the button list; one row per button.
const BUTTON_ROW: u8 = 4;

/// Screen column where a button's state is drawn, after its name.
const STATE_COLUMN: u8 = 7;

/// The board's inputs and outputs, apart from the serial log.
struct Io {
    /// The + pad.
    pad: Pad,
    /// The analog stick.
    joystick: Joystick,
    /// The piezo on D6.
    buzzer: Buzzer,
    /// The OLED.
    screen: Screen,
}

/// What the demo last reported, used to detect changes.
#[derive(Clone, Copy)]
struct Reported {
    /// Buttons held at the last report.
    buttons: Buttons,
    /// Stick position at the last report. Starts out of range so the first reading is reported.
    stick: Position,
}

/// Sets up the hardware, then polls the inputs forever.
#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().expect("peripherals are taken only here");
    let pins = arduino_hal::pins!(dp);
    let mut serial = arduino_hal::default_serial!(dp, pins, BAUD);
    let mut adc = Adc::new(dp.ADC, AdcSettings::default());
    let i2c = arduino_hal::I2c::new(
        dp.TWI,
        pins.a4.into_pull_up_input(),
        pins.a5.into_pull_up_input(),
        I2C_HZ,
    );
    let mut io = Io {
        pad: Pad::new([
            pins.d4.into_pull_up_input().downgrade(),
            pins.d2.into_pull_up_input().downgrade(),
            pins.d3.into_pull_up_input().downgrade(),
            pins.d5.into_pull_up_input().downgrade(),
        ]),
        joystick: Joystick::new(
            pins.a0.into_analog_input(&mut adc),
            pins.a1.into_analog_input(&mut adc),
        ),
        buzzer: Buzzer::new(pins.d6.into_output()),
        screen: Screen::new(i2c),
    };

    draw_labels(&mut io.screen);
    uwriteln!(serial, "input-map ready\r").unwrap_infallible();

    let mut reported = Reported {
        buttons: Buttons::default(),
        stick: Position {
            x: u16::MAX,
            y: u16::MAX,
        },
    };
    loop {
        reported = poll(&mut io, &mut adc, &mut serial, reported);
        arduino_hal::delay_ms(POLL_MS);
    }
}

/// Reads all inputs once and reports whatever changed since `reported`.
///
/// Returns the new reported state. The stick position only advances when a move is reported,
/// so a slow drift still adds up to a report.
fn poll<W>(io: &mut Io, adc: &mut Adc, log: &mut W, reported: Reported) -> Reported
where
    W: uWrite<Error = Infallible>,
{
    let buttons = io.pad.read();
    let stick = io.joystick.read(adc);

    if buttons != reported.buttons {
        report_buttons(io, log, buttons, reported.buttons);
    }

    if !stick.moved_from(reported.stick) {
        return Reported {
            buttons,
            ..reported
        };
    }

    report_stick(&mut io.screen, log, stick);

    Reported { buttons, stick }
}

/// Beeps on new presses, logs each button that changed, and redraws the button list.
fn report_buttons<W>(io: &mut Io, log: &mut W, now: Buttons, before: Buttons)
where
    W: uWrite<Error = Infallible>,
{
    if !now.newly_pressed(before).is_empty() {
        io.buzzer.beep();
    }

    for (row, button) in (BUTTON_ROW..).zip(Button::ALL) {
        let pressed = now.is_pressed(button);
        if pressed != before.is_pressed(button) {
            let verb = if pressed { "pressed" } else { "released" };
            uwriteln!(log, "{} {}\r", button.name(), verb).unwrap_infallible();
        }

        io.screen.go_to(STATE_COLUMN, row);
        let state = if pressed { "##" } else { "--" };
        uwrite!(io.screen, "{}", state).unwrap_infallible();
    }
}

/// Logs a stick move and redraws the X and Y rows.
fn report_stick<W>(screen: &mut Screen, log: &mut W, stick: Position)
where
    W: uWrite<Error = Infallible>,
{
    uwriteln!(log, "X={} Y={}\r", stick.x, stick.y).unwrap_infallible();

    // Trailing spaces wipe digits left over from a longer previous value.
    screen.go_to(0, 1);
    uwrite!(screen, "X {}    ", stick.x).unwrap_infallible();
    screen.go_to(0, 2);
    uwrite!(screen, "Y {}    ", stick.y).unwrap_infallible();
}

/// Draws the static parts of the screen: the title and the button names with released state.
fn draw_labels(screen: &mut Screen) {
    screen.go_to(0, 0);
    uwrite!(screen, "INPUT MAP").unwrap_infallible();

    for (row, button) in (BUTTON_ROW..).zip(Button::ALL) {
        screen.go_to(0, row);
        uwrite!(screen, "{}", button.name()).unwrap_infallible();
        screen.go_to(STATE_COLUMN, row);
        uwrite!(screen, "--").unwrap_infallible();
    }
}
