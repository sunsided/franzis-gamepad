//! Game firmware for the FRANZIS handheld: splash screen, menu, and Volley.
//!
//! This file owns the hardware and runs the frame loop; the game itself lives in [`app`],
//! free of hardware.
//!
//! ```mermaid
//! flowchart LR
//!     i[read pad + stick] --> u[app.update]
//!     u --> e[play sound, save records, log]
//!     e --> r[render 8 bands]
//!     r --> w[wait for frame end, keep sound going]
//!     w --> i
//! ```

#![no_std]
#![no_main]

mod app;
mod art;

use arduino_hal::adc::AdcSettings;
use arduino_hal::prelude::*;
use arduino_hal::{Adc, Eeprom};
use handheld::buzzer::{Buzzer, Melody, Note};
use handheld::clock::{Clock, Instant, ms_to_ticks};
use handheld::display::Display;
use handheld::joystick::Joystick;
use handheld::pad::{Buttons, Pad};
use handheld::records::Records;
use panic_halt as _;
use ufmt::uwriteln;

use crate::app::{App, Events, Flick, Input, Sound};

/// Serial log baud rate.
const BAUD: u32 = 115_200;

/// I2C clock for the OLED in Hz; the SSD1306 supports fast mode.
const I2C_HZ: u32 = 400_000;

/// Target frame time: about 30 frames per second.
const FRAME_TICKS: u16 = ms_to_ticks(33);

/// Stick deflections smaller than this, in raw ADC steps, count as centered.
const DEAD_ZONE: i16 = 40;

/// Deflection, after the dead zone, that counts as a flick for menu navigation.
const FLICK_AT: i16 = 250;

/// Deflection the stick must return within before the next flick can fire.
const FLICK_REARM: i16 = 120;

/// C6: the lowest note used. Every tone stays between C6 and G6 (1.0–1.6 kHz), away from
/// the piezo's loud resonance near 2.7 kHz, which keeps the sound quiet. The square wave's
/// third harmonic also stays at or above 3.1 kHz.
const C6: u16 = 1047;

/// D6.
const D6: u16 = 1175;

/// E6.
const E6: u16 = 1319;

/// G6: the highest note used.
const G6: u16 = 1568;

/// Start-up jingle: a rising arpeggio.
const JINGLE: Melody = &[
    Note::tone(C6, 90),
    Note::tone(E6, 90),
    Note::tone(G6, 90),
    Note::rest(40),
    Note::tone(G6, 180),
];

/// Menu selection.
const SELECT: Melody = &[Note::tone(E6, 30), Note::tone(G6, 50)];

/// Ball off a hand.
const HIT: Melody = &[Note::tone(G6, 25)];

/// Ball off a wall.
const WALL: Melody = &[Note::tone(C6, 15)];

/// The player scored.
const POINT: Melody = &[Note::tone(E6, 70), Note::rest(20), Note::tone(G6, 120)];

/// The computer scored.
const MISS: Melody = &[Note::tone(E6, 90), Note::rest(20), Note::tone(C6, 160)];

/// The player won the match.
const WIN: Melody = &[
    Note::tone(C6, 100),
    Note::tone(E6, 100),
    Note::tone(G6, 100),
    Note::rest(40),
    Note::tone(G6, 300),
];

/// The computer won the match.
const LOSE: Melody = &[
    Note::tone(G6, 150),
    Note::tone(E6, 150),
    Note::tone(D6, 150),
    Note::tone(C6, 400),
];

/// The board's inputs and outputs.
struct Board {
    /// The + pad.
    pad: Pad,
    /// The analog stick.
    joystick: Joystick,
    /// The ADC the stick is read through.
    adc: Adc,
    /// Raw X reading of the stick at rest, measured at start-up.
    stick_rest_x: i16,
    /// Raw Y reading of the stick at rest, measured at start-up.
    stick_rest_y: i16,
    /// Whether the stick has returned toward center since the last flick.
    flick_armed: bool,
    /// The piezo on D6.
    buzzer: Buzzer,
    /// Time base for frames and sound.
    clock: Clock,
    /// The OLED.
    display: Display,
    /// Non-volatile storage for the records.
    eeprom: Eeprom,
}

/// Sets up the hardware, then runs the game loop forever.
#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().expect("peripherals are taken only here");
    let pins = arduino_hal::pins!(dp);
    let mut serial = arduino_hal::default_serial!(dp, pins, BAUD);
    let mut adc = Adc::new(dp.ADC, AdcSettings::default());
    let joystick = Joystick::new(
        pins.a0.into_analog_input(&mut adc),
        pins.a1.into_analog_input(&mut adc),
    );
    let rest = joystick.read(&mut adc);
    let stick_rest_x = i16::try_from(rest.x).unwrap_or(512);
    let stick_rest_y = i16::try_from(rest.y).unwrap_or(512);
    let i2c = arduino_hal::I2c::new(
        dp.TWI,
        pins.a4.into_pull_up_input(),
        pins.a5.into_pull_up_input(),
        I2C_HZ,
    );
    let mut board = Board {
        pad: Pad::new([
            pins.d4.into_pull_up_input().downgrade(),
            pins.d2.into_pull_up_input().downgrade(),
            pins.d3.into_pull_up_input().downgrade(),
            pins.d5.into_pull_up_input().downgrade(),
        ]),
        joystick,
        adc,
        stick_rest_x,
        stick_rest_y,
        flick_armed: true,
        buzzer: Buzzer::new(dp.TC0, pins.d6.into_output()),
        clock: Clock::new(dp.TC1),
        display: Display::new(i2c),
        eeprom: Eeprom::new(dp.EEPROM),
    };

    let mut app = App::new(Records::load(&board.eeprom));
    let mut held = Buttons::default();
    let mut previous = board.clock.now();
    uwriteln!(serial, "handheld ready\r").unwrap_infallible();

    loop {
        let start = board.clock.now();
        let mut input = read_input(&mut board, &mut held);
        input.elapsed = start.ticks_since(previous);
        previous = start;
        let entropy = start.ticks_since(Instant::default());
        let events = app.update(&input, entropy);

        if let Some(scene) = events.entered {
            uwriteln!(serial, "scene: {}\r", scene).unwrap_infallible();
        }
        carry_out(&mut board, &app, &events);

        board.display.render(&app);
        while board.clock.now().ticks_since(start) < FRAME_TICKS {
            board.buzzer.update(&board.clock);
        }
        board.buzzer.update(&board.clock);
    }
}

/// Reads pad and stick into an [`Input`]; `held` carries the previous frame's buttons.
fn read_input(board: &mut Board, held: &mut Buttons) -> Input {
    let now = board.pad.read();
    let pressed = now.newly_pressed(*held);
    *held = now;

    let stick = board.joystick.read(&mut board.adc);
    let stick_x = dead_zoned(stick.x, board.stick_rest_x);
    let stick_y = dead_zoned(stick.y, board.stick_rest_y);

    let flick = detect_flick(&mut board.flick_armed, stick_y);

    Input {
        pressed,
        elapsed: 0,
        stick_x,
        stick_y,
        flick,
    }
}

/// Deflection of a raw stick reading from its `rest` value, with [`DEAD_ZONE`] removed.
fn dead_zoned(raw: u16, rest: i16) -> i16 {
    let deflection = i16::try_from(raw).unwrap_or(rest) - rest;
    if deflection.abs() < DEAD_ZONE {
        0
    } else {
        deflection - deflection.signum() * DEAD_ZONE
    }
}

/// Turns stick deflection into one-shot flicks: fires past [`FLICK_AT`], then waits until the
/// stick is back within [`FLICK_REARM`], so holding it does not repeat.
fn detect_flick(armed: &mut bool, stick_y: i16) -> Flick {
    if stick_y.abs() < FLICK_REARM {
        *armed = true;
        return Flick::None;
    }

    if !*armed || stick_y.abs() < FLICK_AT {
        return Flick::None;
    }

    *armed = false;
    if stick_y < 0 { Flick::Up } else { Flick::Down }
}

/// Plays the requested sound and saves the records if they changed.
fn carry_out(board: &mut Board, app: &App, events: &Events) {
    if let Some(sound) = events.sound {
        board.buzzer.play(melody(sound), &board.clock);
    }

    if events.save {
        app.records().save(&mut board.eeprom);
    }
}

/// The melody for a sound.
fn melody(sound: Sound) -> Melody {
    match sound {
        Sound::Jingle => JINGLE,
        Sound::Select => SELECT,
        Sound::Hit => HIT,
        Sound::Wall => WALL,
        Sound::Point => POINT,
        Sound::Miss => MISS,
        Sound::Win => WIN,
        Sound::Lose => LOSE,
    }
}
