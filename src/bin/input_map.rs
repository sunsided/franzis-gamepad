//! Input mapping demo for the FRANZIS "Spiele programmieren mit KI" handheld (`ATmega328P`).
//!
//! Shows the + pad buttons and the raw joystick axes on the OLED, beeps on every new button
//! press, and logs each change over serial at 115200 baud.
//!
//! ```mermaid
//! flowchart LR
//!     poll[end finished beep, read pad + stick] --> buttons{buttons changed?}
//!     buttons -- yes --> rb[start beep, log]
//!     buttons -- no --> stick{stick moved?}
//!     rb --> stick
//!     stick -- yes --> rs[log]
//!     rs --> redraw[redraw screen]
//!     stick -- no --> changed{anything changed?}
//!     changed -- yes --> redraw
//!     changed -- no --> wait[sleep POLL_MS]
//!     redraw --> wait
//!     wait --> poll
//! ```

#![no_std]
#![no_main]

use core::convert::Infallible;

use arduino_hal::Adc;
use arduino_hal::adc::AdcSettings;
use arduino_hal::prelude::*;
use handheld::buzzer::Buzzer;
use handheld::clock::Clock;
use handheld::display::{Band, Display, Line, Scene};
use handheld::joystick::{Joystick, Position};
use handheld::pad::{Button, Buttons, Pad};
use panic_halt as _;
use ufmt::{uWrite, uwrite, uwriteln};

/// Serial log baud rate.
const BAUD: u32 = 115_200;

/// I2C clock for the OLED in Hz; the SSD1306 supports fast mode.
const I2C_HZ: u32 = 400_000;

/// Pause between input polls in milliseconds; also long enough to ride out button bounce.
const POLL_MS: u32 = 10;

/// Screen row of the first button line; one 10-pixel line per button below it.
const BUTTON_TOP: i16 = 24;

/// Screen column where a button's state is drawn, after its name.
const STATE_X: i16 = 48;

/// The board's inputs and outputs, apart from the serial log.
struct Io {
    /// The + pad.
    pad: Pad,
    /// The analog stick.
    joystick: Joystick,
    /// The piezo on D6.
    buzzer: Buzzer,
    /// Time base for ending beeps.
    clock: Clock,
    /// The OLED.
    display: Display,
}

/// What the demo last reported, used to detect changes; also what the screen shows.
#[derive(Clone, Copy)]
struct Reported {
    /// Buttons held at the last report.
    buttons: Buttons,
    /// Stick position at the last report. Starts out of range so the first reading is reported.
    stick: Position,
}

impl Scene for Reported {
    fn draw(&self, band: &mut Band<'_>) {
        band.text("INPUT MAP", 0, 0);

        let mut axes = Line::default();
        uwrite!(axes, "X {}  Y {}", self.stick.x, self.stick.y).unwrap_infallible();
        band.text(axes.as_bytes(), 0, 12);

        for (y, button) in (0..).map(|row: i16| BUTTON_TOP + row * 10).zip(Button::ALL) {
            band.text(button.name(), 0, y);
            let state = if self.buttons.is_pressed(button) {
                "##"
            } else {
                "--"
            };
            band.text(state, STATE_X, y);
        }
    }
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
        buzzer: Buzzer::new(dp.TC0, pins.d6.into_output()),
        clock: Clock::new(dp.TC1),
        display: Display::new(i2c),
    };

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

/// Reads all inputs once, reports whatever changed since `reported`, and redraws on change.
///
/// Returns the new reported state. The stick position only advances when a move is reported,
/// so a slow drift still adds up to a report.
fn poll<W>(io: &mut Io, adc: &mut Adc, log: &mut W, reported: Reported) -> Reported
where
    W: uWrite<Error = Infallible>,
{
    io.buzzer.update(&io.clock);

    let buttons = io.pad.read();
    let mut stick = io.joystick.read(adc);
    let buttons_changed = buttons != reported.buttons;
    let stick_moved = stick.moved_from(reported.stick);

    if buttons_changed {
        report_buttons(io, log, buttons, reported.buttons);
    }

    if stick_moved {
        uwriteln!(log, "X={} Y={}\r", stick.x, stick.y).unwrap_infallible();
    } else {
        stick = reported.stick;
    }

    let now = Reported { buttons, stick };
    if buttons_changed || stick_moved {
        io.display.render(&now);
    }

    now
}

/// Beeps on new presses and logs each button that changed.
fn report_buttons<W>(io: &mut Io, log: &mut W, now: Buttons, before: Buttons)
where
    W: uWrite<Error = Infallible>,
{
    if !now.newly_pressed(before).is_empty() {
        io.buzzer.beep(&io.clock);
    }

    for button in Button::ALL {
        let pressed = now.is_pressed(button);
        if pressed != before.is_pressed(button) {
            let verb = if pressed { "pressed" } else { "released" };
            uwriteln!(log, "{} {}\r", button.name(), verb).unwrap_infallible();
        }
    }
}
