#![no_std]
#![no_main]

mod keyboard;
mod wam; // Whack-a-mole

use defmt_rtt as _;
use keybow2040_rs::SystemMode;
use panic_probe as _;

use cortex_m::prelude::_embedded_hal_blocking_i2c_Write;
use critical_section::CriticalSection;
use defmt::*;
use embedded_hal::digital::InputPin;
use is31fl3731::IS31FL3731;
use keyboard::KeyboardState;
use rp2040_hal::{
    self as hal, Clock,
    fugit::RateExtU32,
    gpio::{DynPinId, FunctionSioInput, Pin, PullUp},
    multicore::{Multicore, Stack},
    pac::{self},
    rosc::RingOscillator,
    uart::{DataBits, StopBits, UartConfig},
};
use usb_device::bus::UsbBusAllocator;
use wam::GameState;

// Constants
const EXTERNAL_CRYASTAL_FREQ: u32 = 12_000_000_u32;
const NUM_KEYS: usize = 16;
static CORE1_STACK: Stack<4096> = Stack::new();
const CORE1_TASK_COMPLETE: u32 = 0xEE;
const DEBOUNCE_COUNT: u8 = 5;
const CENTER_KEYS: [u8; 4] = [5, 6, 9, 10]; // SW5, SW6, SW9, SW10 (ki)
const OUTER_KEYS: [u8; 4] = [0, 3, 12, 15]; // SW0, SW3, SW12, SW15 (ki)
const HOLD_DURATION_MS: u64 = 1000;

//
#[defmt::panic_handler]
fn panic() -> ! {
    cortex_m::asm::udf()
}

#[unsafe(link_section = ".boot2")]
#[used]
pub static BOOT2: [u8; 256] = rp2040_boot2::BOOT_LOADER_W25Q080;

//

#[cortex_m_rt::entry]
fn main() -> ! {
    info!("Starting main");
    let mut pac = hal::pac::Peripherals::take().unwrap();
    let core = pac::CorePeripherals::take().unwrap();
    let mut watchdog = hal::Watchdog::new(pac.WATCHDOG);
    let clocks = hal::clocks::init_clocks_and_plls(
        EXTERNAL_CRYASTAL_FREQ,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .ok()
    .unwrap();
    let sys_freq = clocks.system_clock.freq().to_Hz();

    let mut sio = hal::Sio::new(pac.SIO);
    let pins = hal::gpio::Pins::new(
        pac.IO_BANK0,
        pac.PADS_BANK0,
        sio.gpio_bank0,
        &mut pac.RESETS,
    );

    let mut delay = cortex_m::delay::Delay::new(core.SYST, sys_freq);

    // Setup UART for debug
    let uart_pins = (
        pins.gpio0.into_function::<hal::gpio::FunctionUart>(), // TX
        pins.gpio1.into_function::<hal::gpio::FunctionUart>(), // RX
    );

    let uart = hal::uart::UartPeripheral::new(pac.UART0, uart_pins, &mut pac.RESETS)
        .enable(
            UartConfig::new(115200.Hz(), DataBits::Eight, None, StopBits::One),
            clocks.peripheral_clock.freq(),
        )
        .unwrap();

    // Add a startup message with newline
    uart.write_full_blocking(b"Keybow2040 starting up...\r\n");

    // Setup I2C for LED before spawning core1
    let sda_pin = pins
        .gpio4
        .into_pull_up_input()
        .into_function::<hal::gpio::FunctionI2C>();
    let scl_pin = pins
        .gpio5
        .into_pull_up_input()
        .into_function::<hal::gpio::FunctionI2C>();

    let i2c = hal::I2C::i2c0(
        pac.I2C0,
        sda_pin,
        scl_pin,
        400.kHz(),
        &mut pac.RESETS,
        clocks.peripheral_clock.freq(),
    );

    // Initialize LED driver
    let mut led_driver: IS31FL3731<
        rp2040_hal::I2C<
            pac::I2C0,
            (
                rp2040_hal::gpio::Pin<
                    rp2040_hal::gpio::bank0::Gpio4,
                    rp2040_hal::gpio::FunctionI2c,
                    rp2040_hal::gpio::PullUp,
                >,
                rp2040_hal::gpio::Pin<
                    rp2040_hal::gpio::bank0::Gpio5,
                    rp2040_hal::gpio::FunctionI2c,
                    rp2040_hal::gpio::PullUp,
                >,
            ),
        >,
    > = is31fl3731::devices::Keybow2040::configure(i2c);
    led_driver.setup(&mut delay).unwrap();

    // Create a message channel for LED commands
    let mut mc = Multicore::new(&mut pac.PSM, &mut pac.PPB, &mut sio.fifo);
    let cores = mc.cores();
    let core1 = &mut cores[1];

    // Spawn core1 with the LED driver
    core1
        .spawn(CORE1_STACK.take().unwrap(), move || {
            process_leds(sys_freq, led_driver)
        })
        .unwrap();

    // Core 0: Scan
    // Set up keypad based on keybow2040.py from pmk-circuitpython
    let mut switches: [Pin<DynPinId, FunctionSioInput, PullUp>; NUM_KEYS] = [
        pins.gpio21.into_pull_up_input().into_dyn_pin(), // SW0
        pins.gpio20.into_pull_up_input().into_dyn_pin(), // SW1
        pins.gpio19.into_pull_up_input().into_dyn_pin(), // SW2
        pins.gpio18.into_pull_up_input().into_dyn_pin(), // SW3
        pins.gpio17.into_pull_up_input().into_dyn_pin(), // SW4
        pins.gpio16.into_pull_up_input().into_dyn_pin(), // SW5
        pins.gpio15.into_pull_up_input().into_dyn_pin(), // SW6
        pins.gpio14.into_pull_up_input().into_dyn_pin(), // SW7
        pins.gpio13.into_pull_up_input().into_dyn_pin(), // SW8
        pins.gpio12.into_pull_up_input().into_dyn_pin(), // SW9
        pins.gpio11.into_pull_up_input().into_dyn_pin(), // SW10
        pins.gpio10.into_pull_up_input().into_dyn_pin(), // SW11
        pins.gpio9.into_pull_up_input().into_dyn_pin(),  // SW12
        pins.gpio8.into_pull_up_input().into_dyn_pin(),  // SW13
        pins.gpio7.into_pull_up_input().into_dyn_pin(),  // SW14
        pins.gpio6.into_pull_up_input().into_dyn_pin(),  // SW15
    ];

    let mut key_states: [KeyState; NUM_KEYS] = core::array::from_fn(|_| KeyState {
        pressed: false,
        debounce_counter: 0,
    });

    let mut center_state = GroupState {
        active: false,
        triggered: false,
        start_time: 0,
    };
    let mut outer_state = GroupState {
        active: false,
        triggered: false,
        start_time: 0,
    };

    let timer = hal::Timer::new(pac.TIMER, &mut pac.RESETS, &clocks);

    uart.write_raw(b"Starting main loop\n").unwrap();
    info!("Starting core 0");

    // Setup rand using RingOscillator, must have rand_core 0.6.4 afaik
    let rng = RingOscillator::new(pac.ROSC).initialize();
    let mut system_mode = SystemMode::Normal;
    let mut game_state = GameState::new(rng);

    // Setup USB
    let usb_bus = UsbBusAllocator::new(hal::usb::UsbBus::new(
        pac.USBCTRL_REGS,
        pac.USBCTRL_DPRAM,
        clocks.usb_clock,
        true,
        &mut pac.RESETS,
    ));

    let mut keyboard_state: KeyboardState<'_, rp2040_hal::usb::UsbBus> =
        KeyboardState::new(&usb_bus, timer);

    loop {
        let center_active = check_key_group(&key_states, &CENTER_KEYS);
        let outer_active = check_key_group(&key_states, &OUTER_KEYS);

        let now = timer.get_counter().duration_since_epoch().to_millis();

        // Scan switches
        for (i, switch) in switches.iter_mut().enumerate() {
            let current_state = switch.is_low().unwrap();
            let state = &mut key_states[i];

            // Debounce logic
            if current_state != state.pressed {
                state.debounce_counter += 1;
                if state.debounce_counter >= DEBOUNCE_COUNT {
                    state.pressed = current_state;
                    state.debounce_counter = 0;
                    let led_index = get_led_index(i);
                    if state.pressed {
                        trace!("Key pressed (ki:{}, li:{})", i, led_index);
                        let led_cmd = LedCommand::SetColor(led_index, 0x00, 0xFF, 0xFF);
                        sio.fifo.write_blocking(led_cmd.into_u32());
                    } else {
                        trace!("Key released (ki:{}, li:{})", i, led_index);
                        let led_cmd = LedCommand::SetColor(led_index, 0x00, 0x00, 0x00);
                        sio.fifo.write_blocking(led_cmd.into_u32());
                    }

                    // Wait for confirmation
                    while sio.fifo.read().is_none() {}
                }
            } else {
                state.debounce_counter = 0;
            }
        }

        // Modified outer group handling
        if outer_active {
            if !outer_state.active {
                outer_state.active = true;
                outer_state.triggered = false;
                outer_state.start_time = now;
                trace!("Initial outer press");
                if system_mode == SystemMode::Keyboard {
                    info!("Exiting keyboard mode");
                    keyboard_state.exit();
                    system_mode = SystemMode::Normal;
                }
            }

            if !outer_state.triggered {
                let elapsed = now - outer_state.start_time;
                let progress = (elapsed as f32 / HOLD_DURATION_MS as f32).min(1.0);
                let brightness = (255.0 * progress) as u8;

                // Visual feedback for mode switching
                CENTER_KEYS.iter().for_each(|li| {
                    sio.fifo.write_blocking(
                        LedCommand::SetColor(*li as u8, brightness, brightness, 0).into_u32(),
                    );
                });

                if elapsed >= HOLD_DURATION_MS {
                    outer_state.triggered = true;
                    // Toggle system mode
                    system_mode = match system_mode {
                        SystemMode::Normal => {
                            info!("Entering keyboard mode!");
                            SystemMode::Keyboard
                        }
                        SystemMode::Keyboard => {
                            info!("Entering game mode!");
                            SystemMode::Game
                        }
                        SystemMode::Game => {
                            info!("Normal");
                            SystemMode::Normal
                        }
                    };
                    // Clear feedback LEDs

                    CENTER_KEYS.iter().for_each(|li| {
                        sio.fifo
                            .write_blocking(LedCommand::SetColor(*li, 0, 0, 0).into_u32());
                    });
                }
            }
        } else if outer_state.active {
            outer_state.active = false;
            outer_state.triggered = false;
            CENTER_KEYS.iter().for_each(|li| {
                sio.fifo
                    .write_blocking(LedCommand::SetColor(*li, 0, 0, 0).into_u32());
            });
        }
        delay.delay_ms(10);
        // Handle current mode
        match system_mode {
            SystemMode::Normal => {
                if center_active {
                    if !center_state.active {
                        center_state.active = true;
                        center_state.triggered = false;
                        center_state.start_time = now;
                        info!("Center group activated");
                    }

                    // Check hold duration if not yet triggered
                    if !center_state.triggered {
                        let elapsed = now - center_state.start_time;

                        // Update visual feedback
                        let progress = (elapsed as f32 / HOLD_DURATION_MS as f32).min(1.0);
                        let brightness = (255.0 * progress) as u8;
                        [12, 8, 4, 0, 1, 2, 3, 7, 11, 15, 14, 13, 12]
                            .iter()
                            .for_each(|li| {
                                // Outer leds
                                sio.fifo.write_blocking(
                                    LedCommand::SetColor(*li, brightness, 0, brightness).into_u32(),
                                );
                            });

                        // Trigger after duration
                        if elapsed >= HOLD_DURATION_MS {
                            // Clear LEDs
                            [12, 8, 4, 0, 1, 2, 3, 7, 11, 15, 14, 13, 12]
                                .iter()
                                .for_each(|li| {
                                    sio.fifo.write_blocking(
                                        LedCommand::SetColor(*li, 0, 0, 0).into_u32(),
                                    );
                                });
                            center_state.triggered = true;
                            info!("Center held for 1s");
                        }
                    }
                } else if center_state.active {
                    // Released before completing hold
                    center_state.active = false;
                    center_state.triggered = false;
                    OUTER_KEYS.iter().for_each(|li| {
                        // Outer leds
                        sio.fifo
                            .write_blocking(LedCommand::SetColor(*li, 0, 0, 0).into_u32());
                    });
                    info!("Center group released early");
                }
            }
            // "Game" mode, whack a mole
            SystemMode::Game => {
                let cs = unsafe { CriticalSection::new() };
                game_state.update(&mut sio.fifo, now, &key_states, &cs);
            }
            // "Keyboard" mode, captures key presses into HID keyboard report
            SystemMode::Keyboard => {
                let cs = unsafe { CriticalSection::new() };
                keyboard_state.update(&mut switches, &cs);
            }
        }

        delay.delay_ms(1);
    }
}

// Core 1: Process LED commands
fn process_leds<I2C>(sys_freq: u32, mut led_driver: IS31FL3731<I2C>) -> !
where
    I2C: _embedded_hal_blocking_i2c_Write,
    I2C::Error: core::fmt::Debug + embedded_hal::i2c::Error,
{
    let core = unsafe { pac::CorePeripherals::steal() };
    let pac = unsafe { pac::Peripherals::steal() };
    let mut sio = hal::Sio::new(pac.SIO);

    let _delay = cortex_m::delay::Delay::new(core.SYST, sys_freq);

    info!("Core 1 starting");
    loop {
        if let Some(cmd_word) = sio.fifo.read() {
            let cmd = LedCommand::from_u32(cmd_word);
            match cmd {
                LedCommand::SetColor(idx, r, g, b) => {
                    led_driver.pixel(idx, 0, r).unwrap();
                    led_driver.pixel(idx, 1, g).unwrap();
                    led_driver.pixel(idx, 2, b).unwrap();
                }
            }
            // Confirm command completion
            sio.fifo.write(CORE1_TASK_COMPLETE);
        }
    }
}

pub struct KeyState {
    pressed: bool,
    debounce_counter: u8,
}
pub struct GroupState {
    active: bool,
    triggered: bool,
    start_time: u64,
}
pub enum LedCommand {
    SetColor(u8, u8, u8, u8), // (led_index, r, g, b)
}

// Check if all keys in the group are pressed
fn check_key_group(key_states: &[KeyState], keys: &[u8]) -> bool {
    keys.iter().all(|&ki| key_states[ki as usize].pressed)
}

impl LedCommand {
    fn into_u32(self) -> u32 {
        match self {
            LedCommand::SetColor(idx, r, g, b) => {
                ((idx as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
            }
        }
    }

    fn from_u32(value: u32) -> Self {
        let idx = ((value >> 24) & 0xFF) as u8;
        let r = ((value >> 16) & 0xFF) as u8;
        let g = ((value >> 8) & 0xFF) as u8;
        let b = (value & 0xFF) as u8;
        LedCommand::SetColor(idx, r, g, b)
    }
}

// Get the led index for the given key index
fn get_led_index(key_index: usize) -> u8 {
    match key_index {
        0 => 12,
        1 => 8,
        2 => 4,
        3 => 0,
        4 => 13,
        5 => 9,
        6 => 5,
        7 => 1,
        8 => 14,
        9 => 10,
        10 => 6,
        11 => 2,
        12 => 15,
        13 => 11,
        14 => 7,
        15 => 3,
        _ => key_index as u8, // This shouldn't happen with NUM_KEYS = 16
    }
}

// Get the key index for the given led index
fn get_key_index(led_index: u8) -> usize {
    match led_index {
        12 => 0,
        8 => 1,
        4 => 2,
        0 => 3,
        13 => 4,
        9 => 5,
        5 => 6,
        1 => 7,
        14 => 8,
        10 => 9,
        6 => 10,
        2 => 11,
        15 => 12,
        11 => 13,
        7 => 14,
        3 => 15,
        _ => 0,
    }
}

// Test LEDs sequentially, rgb individually
fn _test_leds<SDA, SCL>(led_driver: &mut IS31FL3731<hal::I2C<hal::pac::I2C0, (SDA, SCL)>>) {
    for led_num in 0..16 {
        info!("Setting LED {}", led_num);
        led_driver.pixel(led_num, 0, 0xFF).unwrap(); // Red
        led_driver.pixel(led_num, 1, 0x00).unwrap(); // No Green
        led_driver.pixel(led_num, 2, 0x00).unwrap(); // No Blue
        cortex_m::asm::delay(10_000_000);

        led_driver.pixel(led_num, 0, 0x00).unwrap(); // No Red
        led_driver.pixel(led_num, 1, 0xFF).unwrap(); // Green
        led_driver.pixel(led_num, 2, 0x00).unwrap(); // No Blue
        cortex_m::asm::delay(10_000_000);

        led_driver.pixel(led_num, 0, 0x00).unwrap(); // No Red
        led_driver.pixel(led_num, 1, 0x00).unwrap(); // No Green
        led_driver.pixel(led_num, 2, 0xFF).unwrap(); // Blue
        cortex_m::asm::delay(10_000_000);

        // Turn off
        led_driver.pixel(led_num, 0, 0x00).unwrap();
        led_driver.pixel(led_num, 1, 0x00).unwrap();
        led_driver.pixel(led_num, 2, 0x00).unwrap();
    }
}
