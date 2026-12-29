#!/bin/sh
# Pair with the real firmware in QEMU over Matter, then simulate faults and power cuts (about 3 minutes).
# Same needs as boot.sh.
set -eu
cd "$(dirname "$0")/../.."
tools/sim/boot.sh 5
SIM_FLASH=$PWD/target/sim/flash.bin cargo test -p thermo-host --test firmware_sim -- --ignored --nocapture
