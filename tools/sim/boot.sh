#!/bin/sh
# Boot the firmware in Espressif's QEMU:  tools/sim/boot.sh [seconds]
# Needs qemu-system-riscv32 (github.com/espressif/qemu releases) and espflash on PATH, or set QEMU / ESPFLASH.
# Logs: target/sim/u0.log (firmware log), u1.log (one status line per control tick). Matter: UDP 127.0.0.1:15540.
set -eu
cd "$(dirname "$0")/../.."
T=riscv32imac-unknown-none-elf; D=target/sim; mkdir -p $D
cargo build --profile firmware -p thermo-fw --features sim --target $T --target-dir target/fw-sim
# DOUT: QEMU's flash returns ROM reads one byte late in DIO mode. The board keeps DIO.
"${ESPFLASH:-espflash}" save-image --chip esp32c6 --merge --flash-size 8mb --flash-mode dout \
  --partition-table crates/thermo-fw/partitions.csv target/fw-sim/$T/firmware/thermo-fw $D/flash.bin
timeout "${1:-20}" "${QEMU:-qemu-system-riscv32}" -M esp32c6 -display none -drive file=$D/flash.bin,if=mtd,format=raw \
  -nic user,model=open_eth,hostfwd=udp:127.0.0.1:15540-:5540 -serial file:$D/u0.log -serial file:$D/u1.log \
  -monitor none -no-reboot || [ $? = 124 ]
