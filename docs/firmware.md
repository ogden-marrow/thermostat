# Firmware

`crates/thermo-fw` runs on the ESP32-C6. Two parts that cannot stall each other share only a small `Link` struct:

- **Control** (high-priority interrupt executor): once a second it reads the sensor, decides, drives the three switches and
  feeds the watchdog. It also scans the display. It starts before Matter and does not need it.
- **Matter** (main executor): Wi-Fi, Bluetooth pairing, Home Assistant.

## Build and flash

```bash
cargo build --profile firmware -p thermo-fw --features wifi --target riscv32imac-unknown-none-elf
```
```bash
espflash flash --monitor --partition-table crates/thermo-fw/partitions.csv target/riscv32imac-unknown-none-elf/firmware/thermo-fw
```

Without factory data (`fctry` partition, [label.md](label.md)) it uses Matter's public **test** pairing code. Flash real data before
installing a unit, or anyone in Bluetooth range can pair with it while it is unpaired.

## What it does when things go wrong

| Fault | Result |
|---|---|
| Sensor open, shorted or not converting | All off after 2 min; display `---`, fast LED blink. Recovers by itself |
| Reading frozen for 10 min | Same |
| Sensor dead 30 min, mode Heat or Auto, chip below 35 °C | Freeze guard: heat 15 min in every hour |
| Control loop stalls or panics | Watchdog resets the chip within 5 s; the outputs start low |
| Matter side hangs | Heating and cooling carry on; the chip resets after 2 min |
| Power cut | Comes back paired with its settings; heat and cool wait 5 min |
| Six quick power cycles (each under 10 s) | Factory reset: unpaired, mode Off |

A setting is saved 3 s after its last change, so a power cut within those 3 s loses that change.

Setpoint limits are heat 10–30.5 °C and cool 11.5–32 °C: Matter's Auto mode needs the two ranges 1.5 °C apart.

## Simulator

The `sim` image is the same firmware for [Espressif's QEMU](https://github.com/espressif/qemu/releases), with sensor values and faults
over a serial port, Ethernet in place of the radio, and 50 control ticks per second instead of one.

- `tools/sim/boot.sh [seconds]` builds it, boots it and leaves the logs in `target/sim`.
- `tools/sim/test.sh` pairs with it over Matter, drives heat and cool, and goes through every row of the table above. CI runs it too.

**Not covered**, so check on the first board: Wi-Fi, Bluetooth pairing, the analog converter, the display pins (QEMU lacks their
clock) and the real switches.
