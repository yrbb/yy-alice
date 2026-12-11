#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
target=thumbv7em-none-eabihf
bootloader="$root/bootloader"
firmware="$root/firmware"
dist="$firmware/dist"

sh "$root/scripts/setup-rmk.sh"
(
    cd "$bootloader"
    cargo +1.95.0 build --locked --release --target "$target" \
        --features nrf52840,embassy-nrf/nfc-pins-as-gpio
)
cmp "$bootloader/rmk-nrf52840-memory.x" "$firmware/memory.x"
(
    cd "$firmware"
    cargo +1.95.0 build --locked --release
)

mkdir -p "$dist"
arm-none-eabi-objcopy -O ihex "$bootloader/target/$target/release/rmk-boot" \
    "$dist/rmk-boot-nrf52840-v0.9.0.hex"
arm-none-eabi-objcopy -O ihex "$firmware/target/$target/release/alice-pcb1" "$dist/alice-pcb1.hex"
arm-none-eabi-objcopy -O binary "$firmware/target/$target/release/alice-pcb1" "$dist/alice-pcb1-dfu.bin"
