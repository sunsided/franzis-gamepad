//! Game firmware for the FRANZIS handheld: splash screen, menu, Volley, Dungeon and Galaxy.
//!
//! The game itself lives in [`app`], free of hardware. Built for the board, this binary is
//! the firmware ([`firmware`]); built for the PC, it renders the game's screens to PNG files
//! instead (`screenshots`), through the same drawing code.

#![cfg_attr(target_arch = "avr", no_std, no_main)]

mod app;
mod art;
#[cfg(target_arch = "avr")]
mod firmware;
#[cfg(not(target_arch = "avr"))]
mod screenshots;

/// Renders the screenshots into the directory given as the first argument (default `docs`).
#[cfg(not(target_arch = "avr"))]
fn main() -> std::io::Result<()> {
    let directory = std::env::args().nth(1).unwrap_or_else(|| "docs".into());
    screenshots::render_all(std::path::Path::new(&directory))
}
