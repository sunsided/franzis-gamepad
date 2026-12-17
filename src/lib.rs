//! Board support for the FRANZIS "Spiele Programmieren mit KI" handheld (`ATmega328P`).
//!
//! One module per part of the board, shared by the firmware binaries:
//! the game firmware (`src/main.rs`) and the input-map diagnostic (`src/bin/input_map.rs`).

#![no_std]

pub mod buzzer;
pub mod clock;
pub mod display;
pub mod font;
pub mod joystick;
pub mod pad;
pub mod records;
