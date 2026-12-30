#!/bin/sh
# Builds the 6502 programs into asm/built/. Needs ca65 and ld65 from https://github.com/cc65/cc65 (made with V2.19).
# With --check, builds elsewhere and compares with asm/built/ instead.
set -eu
cd "$(dirname "$0")"

work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

for name in bios boot_test lantern_run; do
    config=cartridge.cfg
    [ "$name" = bios ] && config=bios.cfg
    ca65 -o "$work/$name.o" "$name.s"
    ld65 -C "$config" -o "$work/$name.bin" "$work/$name.o"
    if [ "$name" != bios ]; then
        cargo run --quiet --package cartshard-cli -- header "$work/$name.bin" "$work/$name.bin"
    fi
    if [ "${1:-}" = --check ]; then
        cmp "$work/$name.bin" "built/$name.bin"
        echo "$name.bin: same bytes"
    else
        cp "$work/$name.bin" built/
        echo "$name.bin: built"
    fi
done
