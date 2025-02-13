MEMORY {
    BOOT2 : ORIGIN = 0x10000000, LENGTH = 0x100
    /* 2MB Flash */
    FLASH : ORIGIN = 0x10000100, LENGTH = 2048K - 0x100
    /* Main RAM */
    RAM   : ORIGIN = 0x20000000, LENGTH = 256K
    /* Direct-mapped RAM banks */
    SRAM4 : ORIGIN = 0x20040000, LENGTH = 4K
    SRAM5 : ORIGIN = 0x20041000, LENGTH = 4K
}

/* The boot loader should be included in the binary */
EXTERN(BOOT2_FIRMWARE)

/* Vector table goes at the start of flash after boot2 */
_stext = ORIGIN(FLASH);

/* Boot loader section */
SECTIONS {
    .boot2 ORIGIN(BOOT2) :
    {
        KEEP(*(.boot2));
    } > BOOT2
} INSERT BEFORE .text;

/* Boot ROM info section */
SECTIONS {
    .boot_info : ALIGN(4)
    {
        KEEP(*(.boot_info));
    } > FLASH
} INSERT AFTER .vector_table;

/* Update text section start after boot info */
_stext = ADDR(.boot_info) + SIZEOF(.boot_info);

/* Binary info entries section */
SECTIONS {
    .bi_entries : ALIGN(4)
    {
        __bi_entries_start = .;
        KEEP(*(.bi_entries));
        . = ALIGN(4);
        __bi_entries_end = .;
    } > FLASH
} INSERT AFTER .text;