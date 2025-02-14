#![no_std]
#![no_main]

use panic_probe as _;

use core::convert::Infallible;

use defmt::*;
use defmt_rtt as _;
use embedded_hal::digital::InputPin;
use is31fl3731::IS31FL3731;
use rp2040_hal::{
    self as hal, Clock,
    fugit::RateExtU32,
    pac,
    uart::{DataBits, StopBits, UartConfig},
};

// Constants
const EXTERNAL_CRYSTAL_FREQ: u32 = 12_000_000_u32;
const NUM_KEYS: usize = 16;

//

#[unsafe(link_section = ".boot2")]
#[used]
pub static BOOT2: [u8; 256] = rp2040_boot2::BOOT_LOADER_W25Q080;

#[defmt::panic_handler]
fn panic() -> ! {
    cortex_m::asm::udf()
}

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

    let sio = hal::Sio::new(pac.SIO);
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

    let mut uart = hal::uart::UartPeripheral::new(pac.UART0, uart_pins, &mut pac.RESETS)
        .enable(
            UartConfig::new(115200.Hz(), DataBits::Eight, None, StopBits::One),
            clocks.peripheral_clock.freq(),
        )
        .unwrap();

    // Add a startup message with newline
    uart.write_full_blocking(b"Keybow2040 starting up...\r\n");

    // Setup I2C for LED
    let sda_pin = pins
        .gpio4
        .into_pull_up_input()
        .into_function::<hal::gpio::FunctionI2C>();
    let scl_pin = pins
        .gpio5
        .into_pull_up_input()
        .into_function::<hal::gpio::FunctionI2C>();

    // let sda_pin: Pin<_, FunctionI2C, _> = pins.gpio4.reconfigure();
    // let scl_pin: Pin<_, FunctionI2C, _> = pins.gpio5.reconfigure();

    let i2c = hal::I2C::i2c0(
        pac.I2C0,
        sda_pin,
        scl_pin,
        400.kHz(),
        &mut pac.RESETS,
        &clocks.system_clock,
    );

    let mut led_driver = is31fl3731::devices::Keybow2040::configure(i2c);

    // Initialize the LED driver with setup() method
    led_driver.setup(&mut delay).unwrap();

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
    uart.write_raw(b"Starting LED test...\n").unwrap();
    info!("Starting LED test...");
    loop {
        for (i, switch) in switches.iter_mut().enumerate() {
            if switch.is_low().unwrap() {
                info!("test");
                uart.write_full_blocking(b"Switch pressed (ind: ");
                let num_str = [(i / 10) as u8 + b'0', (i % 10) as u8 + b'0'];
                uart.write_full_blocking(&num_str);
                uart.write_full_blocking(b", GPIO: ");
                let gpio_num = i + 6;
                let gpio_str = [
                    (gpio_num / 10) as u8 + b'0',
                    (gpio_num % 10) as u8 + b'0'
                ];
                uart.write_full_blocking(&gpio_str);
                uart.write_full_blocking(b")\r\n");

                let led_index = match i {
                    0 => 12,  1 => 8,   2 => 4,   3 => 0,
                    4 => 13,  5 => 9,   6 => 5,   7 => 1,
                    8 => 14,  9 => 10, 10 => 6,  11 => 2,
                    12 => 15, 13 => 11, 14 => 7,  15 => 3,
                    _ => i as u8, // This shouldn't happen with NUM_KEYS = 16
                } as u8;

                // Set rgb (255, 255, 255)
                led_driver.pixel(led_index, 0, 0xFF).unwrap(); // Full Red
                led_driver.pixel(led_index, 1, 0xFF).unwrap(); // Full Green
                led_driver.pixel(led_index, 2, 0xFF).unwrap(); // Full Blue

                // debug via uart (tx/rx)
                uart.write_full_blocking(b" - Setting LED: ");
                let led_str = [(led_index / 10) as u8 + b'0', (led_index % 10) as u8 + b'0'];
                uart.write_full_blocking(&led_str);
                uart.write_full_blocking(b"\r\n");

                // Delay 1 second just for testing atm
                delay.delay_ms(100_u32);

                // Turn off
                led_driver.pixel(led_index, 0, 0x00).unwrap();
                led_driver.pixel(led_index, 1, 0x00).unwrap();
                led_driver.pixel(led_index, 2, 0x00).unwrap();
            }
        }
        //test_leds(&mut led_driver);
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
