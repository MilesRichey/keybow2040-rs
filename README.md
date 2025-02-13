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


# Resources

- [rp2040-hal](https://github.com/rp-rs/rp-hal/tree/main/rp2040-hal)
- [is31fl3731](https://github.com/gleich/is31fl3731)
- [PMK-CircuitPython](https://github.com/pimoroni/pmk-circuitpython)
- [Keybow2040 Schematic](https://cdn.shopify.com/s/files/1/0174/1800/files/keybow_2040_schematic.pdf?v=1629994431)
