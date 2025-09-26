keybow2040-rs
=============

A rust firmware implementation for the Keybow 2040 by Pimoroni

The Keybow 2040 is a RP2040 with 2MB W25Q16JVUXIQ flash memory based 4x4 mechanical keyboard.


## Dependencies

1. Add RP2040 target (thumbv6m-none-eabi) target using rustup
- `rustup target add thumbv6m-none-eabi`

2. Install elf2uf2-rs
- `cargo install --locked elf2uf2-rs`


## Flashing

1. The Keybow2040 must be placed into the bootloader (?) mode which can through either of the following methods:
    - While the Keybow2040 is connected:

        a. Hold the BOOTSEL button (BOOTSEL is on the right when assembled)

        b. Press the RESET button for 1 second, then release (RESET is on the left when assembled)

        c. Release the BOOTSEL button

    - While the Keybow2040 is disconnected:

        a. Hold the BOOTSEL button

        b. Connect the Keybow2040's USB C connector

2. If the Keybow2040 entered bootloader mode correctly then it should show up as an external drive labelled "RPI-RP2"

3. `cargo run --release` will compile the binary, then run `elf2uf2-rs` with the `-d` flag to **automatically flash**.

## Debugging

The Keybow2040 provides pads for TX/RX, as well as SWCLK/SWDIO (SWC, and SWD respectively on Keybow2040).

We can choose to use just the TX/RX pads(UART0, serial comm), the SWCLK/SWDIO pads(SWD, allows programming/debugging), or both.

We can use a Raspberry Pi Pico as a debugger, following the steps provided [here](https://datasheets.raspberrypi.com/pico/getting-started-with-pico.pdf)

In order to do this, we'd need to utilize the pads given and solder on headers to the pads.
1. Solder on the headers to the pads (I used a 2-pin header for TX/RX, and a 4-pin header for SWCLK/SWDIO/3+/GND)
2. Connect the Pico to the Keybow2040 via the headers, using the following connections (in order from top to bottom relative to Keybow2040 with USB-C facing away)

| Pico  | Keybow2040 |
| ----- | ---------- |
| VSYS  | 3+         |
| SWDIO | SWD        |
| SWCLK | SWC        |
| GND   | GND        |
| RX    | TX         |
| TX    | RX         |

### RTT SWD
Flashing and attaching to RTT `probe-rs run --chip RP2040 ./target/thumbv6m-none-eabi/release/keybow2040-rs`

Connecting to RTT `probe-rs attach --chip RP2040 ./target/thumbv6m-none-eabi/release/keybow2040-rs`

### UART0 TX/RX
1. Flash the Keybow2040 firmware using `cargo run --release` while Keybow2040 is in bootloader mode
2. Connect to the Pico's COM port, using `minicom` or PuTTY on Windows

# Resources

- [rp2040-hal](https://github.com/rp-rs/rp-hal/tree/main/rp2040-hal)
- [is31fl3731](https://github.com/gleich/is31fl3731)
- [PMK-CircuitPython](https://github.com/pimoroni/pmk-circuitpython)
- [Keybow2040 Schematic](https://cdn.shopify.com/s/files/1/0174/1800/files/keybow_2040_schematic.pdf?v=1629994431)
