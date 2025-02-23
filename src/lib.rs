#![no_std]

use core::cmp::PartialEq;
use core::prelude::rust_2024::derive;

#[derive(PartialEq)]
pub enum SystemMode {
    Normal,
    Keyboard,
    Game,
}

impl defmt::Format for SystemMode {
    fn format(&self, f: defmt::Formatter) {
        defmt::write!(
            f,
            "{}",
            match self {
                SystemMode::Normal => "Normal",
                SystemMode::Keyboard => "Keyboard",
                SystemMode::Game => "Game",
            }
        );
    }
}
