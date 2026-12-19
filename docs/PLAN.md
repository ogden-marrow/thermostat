# Thermostat v1 — Plan

## Goal
The cheapest, simplest smart thermostat that:
- mounts on **its own printed wall plate** that lines up with the existing wall screws or anchors, with tool-free push-in terminals for R C W Y G (Rev D, [ADR 0006](adr/0006-own-wall-plate-and-display.md))
- shows the room temperature on a small display; control is entirely through Home Assistant over **Matter (Wi-Fi)**
- is **fully assembled by JLCPCB**: no soldering, case printed by JLC
- has **all source code in Rust**, and every piece is **simulated** before hardware is ordered

Work is tracked on the Kanban board (GitHub Project "Thermostat"). Every task is an issue.

## The house (from owner photos, 2026-12-17)
| Plate terminal | Wire | Function |
|---|---|---|
| Rh | blue | 24 VAC hot, heat side |
| Rc | red | 24 VAC hot, cool side |
| W1 | white | heat call |
| Y1 | yellow | compressor call |
| G | green | fan call |
| C | light blue | 24 VAC common |
| O, B, W2 | — | unused (conventional system, single stage) |

Old thermostat: Braeburn 2020NC set to CONV. The body plugs into the plate with a 9-pin row
(C B O W2 W1/E G Y1 Rc Rh) that seats in the terminal blocks' front sockets.

## Architecture
```
 wall plate (existing) ──9 pins──► PCB
                                   ├─ 24VAC (Rc–C) → bridge → buck → 3V3
                                   ├─ ESP32-C6 module (Wi-Fi + BLE commissioning, Matter)
                                   ├─ 10k NTC thermistor → ADC (IO2), at the board edge away from heat
                                   ├─ 3× AC solid-state switch: Rh→W1, Rc→Y1, Rc→G
                                   └─ 1 LED + 1 button (commission / factory reset)
```

### Software (Rust workspace)
| Crate | Target | Role |
|---|---|---|
| `thermo-core` | `no_std` | Control state machine: modes, hysteresis, min on/off timers, heat/cool interlock, fan-with-heat flag. Pure, no I/O. |
| `thermo-sim` | host | Room + HVAC thermal model driving `thermo-core`; property tests; long-run simulations. |
| `thermo-matter` | `no_std` | Matter Thermostat device (0x0301): Thermostat + Fan Control + Humidity clusters on `rs-matter`, mapped to `thermo-core`. |
| `thermo-host` | host (Linux) | Runs the full Matter device on a PC with a simulated room, so Home Assistant can commission it **before hardware exists**. |
| `thermo-fw` | `riscv32imac-unknown-none-elf` | esp-hal + embassy + rs-matter-embassy: drivers, Wi-Fi, BLE, flash storage, watchdog. |
| `thermo-label` | host | Generates each unit's Matter pairing code and QR label. |

### Simulation ladder
1. `thermo-sim`: control logic against a thermal model (fast, CI)
2. `thermo-host`: the real Matter stack on Linux, commissioned into the real Home Assistant
3. Wokwi: the real `thermo-fw` binary on a simulated ESP32-C6 (sensor + relay outputs)
4. ngspice on the 24 VAC power and switch stages; KiCad ERC/DRC in CI
5. Dev-kit prototype (ESP32-C6 DevKit + breakout boards, plug-in jumpers, no solder) before ordering the PCB

## Decisions
See `docs/adr/`.

## Risks
| Risk | Mitigation |
|---|---|
| Pin pitch/position wrong → won't seat | Photogrammetry against the AAA, plus a printed fit-test jig before ordering the PCB |
| Self-heating skews temperature reading | Sensor on a slotted PCB tongue, vented case, firmware offset; verify on dev kit |
| AC switch leakage holds HVAC relays on | Prefer PhotoMOS (no snubber leakage) over triac + snubber; simulate in ngspice |
| `rs-matter` maturity on ESP32-C6 | Prove on `thermo-host` first, then the dev kit; fallback is the esp-idf Matter SDK via Rust bindings (still Rust source) |
| Short-cycling the compressor | `thermo-core` enforces min off/on times; property tests in CI |
| Thermostat down = no heat | Hardware watchdog → all outputs off; HA alert if the device goes unavailable |
