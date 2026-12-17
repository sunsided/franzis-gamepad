//! Board support for the FRANZIS "Spiele Programmieren mit KI" handheld (`ATmega328P`).
//!
//! One module per part of the board, shared by the firmware binaries:
//! the game firmware (`src/main.rs`) and the input-map diagnostic (`src/bin/input_map.rs`).
//! Modules that touch hardware exist only on AVR; the rest (drawing, input types, record
//! encoding) also builds on the PC, for rendering screenshots.

#![no_std]

#[cfg(target_arch = "avr")]
pub mod buzzer;
#[cfg(target_arch = "avr")]
pub mod clock;
pub mod display;
pub mod font;
#[cfg(target_arch = "avr")]
pub mod joystick;
pub mod pad;
pub mod records;
