#![no_std]
#![no_main]

use cortex_m::prelude::_embedded_hal_blocking_i2c_Write;
use panic_probe as _;

use core::convert::Infallible;
use defmt::*;
use defmt_rtt as _;
use embedded_hal::digital::InputPin;
use is31fl3731::IS31FL3731;
use rp2040_hal::{
    self as hal, Clock,
    fugit::RateExtU32,
    multicore::{Multicore, Stack},
    pac,
    uart::{DataBits, StopBits, UartConfig},
};

// Constants
const EXTERNAL_CRYSTAL_FREQ: u32 = 12_000_000_u32;
const NUM_KEYS: usize = 16;
static CORE1_STACK: Stack<4096> = Stack::new();
const CORE1_TASK_COMPLETE: u32 = 0xEE;
const DEBOUNCE_COUNT: u8 = 5;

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
        EXTERNAL_CRYSTAL_FREQ,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .ok()
    .unwrap();

    let mut sio = hal::Sio::new(pac.SIO);
    let pins = hal::gpio::Pins::new(
        pac.IO_BANK0,
        pac.PADS_BANK0,
        sio.gpio_bank0,
        &mut pac.RESETS,
    );
    //12MHz

    let mut delay = cortex_m::delay::Delay::new(core.SYST, clocks.system_clock.freq().to_Hz());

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

    let mut mc = Multicore::new(&mut pac.PSM, &mut pac.PPB, &mut sio.fifo);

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
    let cores = mc.cores();
    let core1 = &mut cores[1];

    // Spawn core1 with the LED driver
    core1
        .spawn(CORE1_STACK.take().unwrap(), move || {
            process_leds(clocks.system_clock.freq().to_Hz(), led_driver)
        })
        .unwrap();

    // Core 0: Scan
    // Set up keypad based on keybow2040.py from pmk-circuitpython
    let mut switches: [&mut dyn InputPin<Error = Infallible>; NUM_KEYS] = [
        &mut pins.gpio21.into_pull_up_input(), // SW0
        &mut pins.gpio20.into_pull_up_input(), // SW1
        &mut pins.gpio19.into_pull_up_input(), // SW2
        &mut pins.gpio18.into_pull_up_input(), // SW3
        &mut pins.gpio17.into_pull_up_input(), // SW4
        &mut pins.gpio16.into_pull_up_input(), // SW5
        &mut pins.gpio15.into_pull_up_input(), // SW6
        &mut pins.gpio14.into_pull_up_input(), // SW7
        &mut pins.gpio13.into_pull_up_input(), // SW8
        &mut pins.gpio12.into_pull_up_input(), // SW9
        &mut pins.gpio11.into_pull_up_input(), // SW10
        &mut pins.gpio10.into_pull_up_input(), // SW11
        &mut pins.gpio9.into_pull_up_input(),  // SW12
        &mut pins.gpio8.into_pull_up_input(),  // SW13
        &mut pins.gpio7.into_pull_up_input(),  // SW14
        &mut pins.gpio6.into_pull_up_input(),  // SW15
    ];

    let mut key_states: [KeyState; NUM_KEYS] = core::array::from_fn(|_| KeyState {
        pressed: false,
        debounce_counter: 0
    });

    uart.write_raw(b"Starting main loop\n").unwrap();
    info!("Starting core 0");
    loop {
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
                    
                    let led_index = match i {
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
                        _ => i as u8, // This shouldn't happen with NUM_KEYS = 16
                    } as u8;
                    
                    if state.pressed {
                        info!("Key pressed (ki:{}, li:{})", i, led_index);
                        let led_cmd = LedCommand::SetColor(led_index, 0x00, 0xFF, 0xFF);
                        sio.fifo.write_blocking(led_cmd.into_u32());
                    } else {
                        info!("Key released (ki:{}, li:{})", i, led_index);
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
        delay.delay_ms(1);
    }
}

#[derive(Clone, Copy)]
enum LedCommand {
    SetColor(u8, u8, u8, u8), // (led_index, r, g, b)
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

// Test LEDs sequentially
fn test_leds<SDA, SCL>(led_driver: &mut IS31FL3731<hal::I2C<hal::pac::I2C0, (SDA, SCL)>>) {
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

// Add state tracking structure
struct KeyState {
    pressed: bool,
    debounce_counter: u8,
}
