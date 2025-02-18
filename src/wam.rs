use critical_section::CriticalSection;
use defmt::*;
use defmt_rtt as _;
use rand_core::RngCore;
use rp2040_hal::{self as hal};

use crate::{KeyState, LedCommand, get_key_index};

pub enum SystemMode {
    Normal,
    Game,
}

pub struct GameState {
    last_spawn: u64,
    current_mole: Option<u8>,
    score: u32,
    rng: hal::rosc::RingOscillator<hal::rosc::Enabled>,
}

impl GameState {
    pub fn new(rng: hal::rosc::RingOscillator<hal::rosc::Enabled>) -> Self {
        Self {
            last_spawn: 0,
            current_mole: None,
            score: 0,
            rng,
        }
    }

    pub fn update(
        &mut self,
        fifo: &mut hal::sio::SioFifo,
        now: u64,
        key_states: &[KeyState],
        _cs: &CriticalSection,
    ) {
        const SPAWN_INTERVAL: u64 = 420;

        // Spawn new mole if needed
        if now - self.last_spawn > SPAWN_INTERVAL {
            if let Some(old_mole) = self.current_mole {
                // Turn off previous mole
                fifo.write_blocking(LedCommand::SetColor(old_mole, 0, 0, 0).into_u32());
            }

            // Use RingOscillator & rand_core for rand
            let rand = self.rng.next_u32();
            let new_mole = (rand & 0xF) as u8;
            //debug!("Generated rand: {}, mole: {}", rand, new_mole);

            fifo.write_blocking(LedCommand::SetColor(new_mole, 0, 0xFF, 0).into_u32());
            self.current_mole = Some(new_mole);
            self.last_spawn = now;
        }

        // Check for hits
        if let Some(mole) = self.current_mole {
            let key_index = get_key_index(mole);
            if key_states[key_index].pressed {
                self.score += 1;
                info!("Score: {}", self.score);
                fifo.write_blocking(LedCommand::SetColor(mole, 0, 0, 0).into_u32());
                self.current_mole = None;
            }
        }
    }
}
