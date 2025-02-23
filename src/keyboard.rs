use rp2040_hal as hal;

use cortex_m::prelude::_embedded_hal_timer_CountDown;
use critical_section::CriticalSection;
use defmt::debug;
use embedded_hal::digital::InputPin;
use frunk_core::hlist::{HCons, HNil};
use fugit::ExtU32;
use hal::{
    Timer,
    gpio::{DynPinId, FunctionSioInput, Pin, PullUp},
    timer::CountDown,
};

use usb_device::{
    bus::{UsbBus, UsbBusAllocator},
    device::{StringDescriptors, UsbDevice, UsbDeviceBuilder, UsbVidPid},
};
use usbd_human_interface_device::{
    UsbHidError,
    device::keyboard::{NKROBootKeyboard, NKROBootKeyboardConfig},
    page::Keyboard,
    prelude::{UsbHidClass, UsbHidClassBuilder},
};

/*
UsbHidClass<'a, B, HCons<Config::Allocated, Tail::Allocated>>
where
    // Bounds from impl:
    B: UsbBus,
    Tail: UsbAllocatable<'a, B>,
    Config: UsbAllocatable<'a, B>,
*/

// type KeyboardHidDevice<'a, B: UsbBus> = HCons<
//     NKROBootKeyboard<'a, B>,
//     HNil
// >;

pub struct KeyboardState<'a, B: UsbBus> {
    input_count_down: CountDown,
    tick_count_down: CountDown,
    keyboard: UsbHidClass<'a, B, HCons<NKROBootKeyboard<'a, B>, HNil>>,
    usb_dev: UsbDevice<'a, B>,
}

impl<'a, B: UsbBus> KeyboardState<'a, B> {
    pub fn new(usb_bus: &'a UsbBusAllocator<B>, timer: Timer) -> Self {
        let keyboard = UsbHidClassBuilder::new()
            .add_device(NKROBootKeyboardConfig::default())
            .build(usb_bus);

        let usb_dev = UsbDeviceBuilder::new(&usb_bus, UsbVidPid(0x16c0, 0x27db))
            .strings(&[StringDescriptors::default()
                .manufacturer("Rust HID")
                .product("Keybow2040")
                .serial_number("TEST")])
            .unwrap()
            .build();
        let mut input_count_down = timer.count_down();
        input_count_down.start(10.millis());
        let mut tick_count_down = timer.count_down();
        tick_count_down.start(1.millis());

        Self {
            input_count_down,
            tick_count_down,
            keyboard,
            usb_dev,
        }
    }

    fn check_exit_code(&self, keys: &mut [Pin<DynPinId, FunctionSioInput, PullUp>]) -> bool {
        // Check if keys 0, 3, 12, and 15 are pressed (outer corners)
        keys[0].is_low().unwrap()
            && keys[3].is_low().unwrap()
            && keys[12].is_low().unwrap()
            && keys[15].is_low().unwrap()
    }

    pub fn update(
        &mut self,
        keys: &mut [Pin<DynPinId, FunctionSioInput, PullUp>],
        _cs: &CriticalSection,
    ) {
        if self.check_exit_code(keys) {
            self.exit();
            return;
        }

        // Poll USB more frequently
        self.usb_dev.poll(&mut [&mut self.keyboard]);

        //Poll the keys every 10ms
        if self.input_count_down.wait().is_ok() {
            let keys = get_keys(keys);
            match self.keyboard.device().write_report(keys) {
                Err(UsbHidError::WouldBlock) => {}
                Err(UsbHidError::Duplicate) => {}
                Ok(_) => {}
                Err(_) => {
                    debug!("Failed to write keyboard report");
                }
            };

            // Poll again after writing
            self.usb_dev.poll(&mut [&mut self.keyboard]);
        }

        //Tick once per ms
        if self.tick_count_down.wait().is_ok() {
            match self.keyboard.tick() {
                Err(UsbHidError::WouldBlock) => {}
                Ok(_) => {}
                Err(_) => {
                    debug!("Failed to process keyboard tick");
                }
            };
        }
    }

    pub fn exit(&mut self) {
        // Clear all keys
        let clear: [Keyboard; 16] = [Keyboard::NoEventIndicated; 16];

        for _ in 0..5 {
            match self.keyboard.device().write_report(clear) {
                Ok(_) => {
                    break;
                }
                Err(UsbHidError::WouldBlock) => {
                    debug!("Keyboard write blocked, retrying...");
                    // Poll USB to try to clear the blocking state
                    self.usb_dev.poll(&mut [&mut self.keyboard]);
                }
                Err(UsbHidError::Duplicate) => {
                    // This is fine, means we're already in a clear state
                    break;
                }
                Err(e) => {
                    debug!("Failed to write keyboard report: {:?}", e);
                    break;
                }
            }

            // Give a small delay between attempts
            cortex_m::asm::delay(1000);
        }

        // Ensure any pending USB communications are handled
        self.usb_dev.poll(&mut [&mut self.keyboard]);
    }
}
fn get_keys(keys: &mut [Pin<DynPinId, FunctionSioInput, PullUp>]) -> [Keyboard; 16] {
    [
        if keys[0].is_low().unwrap() {
            Keyboard::Keypad0
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[1].is_low().unwrap() {
            Keyboard::Keypad1
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[2].is_low().unwrap() {
            Keyboard::Keypad2
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[3].is_low().unwrap() {
            Keyboard::Keypad3
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[4].is_low().unwrap() {
            Keyboard::Keypad4
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[5].is_low().unwrap() {
            Keyboard::Keypad5
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[6].is_low().unwrap() {
            Keyboard::Keypad6
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[7].is_low().unwrap() {
            Keyboard::Keypad7
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[8].is_low().unwrap() {
            Keyboard::Keypad8
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[9].is_low().unwrap() {
            Keyboard::Keypad9
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[10].is_low().unwrap() {
            Keyboard::A
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[11].is_low().unwrap() {
            Keyboard::B
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[12].is_low().unwrap() {
            Keyboard::C
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[13].is_low().unwrap() {
            Keyboard::D
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[14].is_low().unwrap() {
            Keyboard::E
        } else {
            Keyboard::NoEventIndicated
        },
        if keys[15].is_low().unwrap() {
            Keyboard::F
        } else {
            Keyboard::NoEventIndicated
        },
    ]
}
