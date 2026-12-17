# 0005: Matter stack: rs-matter 0.5 provides the Thermostat cluster
Status: accepted (spike #18, 2026-12-17)

## Question
Can rs-matter expose device type 0x0301 with the Thermostat cluster 0x0201 (LocalTemperature,
OccupiedHeating/CoolingSetpoint, SystemMode, ControlSequenceOfOperation, ThermostatRunningState),
how much code generation does that need, and does it build for `riscv32imac-unknown-none-elf`?

## Findings (evidence)
- **Device type:** `rs-matter-dm-core 0.5.1` defines `DEV_TYPE_THERMOSTAT` (0x0301, revision 6).
- **Cluster:** `rs-matter-dm 0.5.1` ships a full Thermostat handler
  (`rs_matter::dm::clusters::app::thermostat`, cluster revision 11). It serves any mix of
  HEAT, COOL and AUTO (and LTNE), and all the attributes listed above, plus
  SetpointRaiseLower, clamping to the setpoint limits, persistence, and dead-band checks.
  The device supplies a `ThermostatHooks` impl (`local_temperature`, `running_state`, `apply`
  plus consts for limits and `ControlSequenceOfOperation`). Matter leaves the control algorithm to the
  device, which is exactly the `thermo-core` boundary.
- **Not implemented upstream:** occupancy and unoccupied setpoints, schedules/presets/suggestions
  (`MSCH`, `PRES`, `TSUGGEST`), deprecated `SB`. We need none of them. Events (`TEVT`) are
  provisional and left off.
- **Code generation: none.** The cluster definition, enums and `FULL_CLUSTER` metadata are already
  generated and published inside rs-matter. We only write a hooks impl. (rs-matter does
  have an IDL codegen crate, `rs-matter-codegen`, if a cluster is ever missing.)
- **Build:** `crates/thermo-matter` depends on `rs-matter 0.5.1` with `default-features = false`
  and builds with `cargo build -p thermo-matter --target riscv32imac-unknown-none-elf` (now a CI
  step). Its unit tests run on the host.
- **Other clusters (for #14 and the Fan/RH follow-ups):** `fan_control` ships in the same
  module tree (`clusters::app::fan_control`). A relative-humidity-measurement handler was not
  found in `rs-matter-dm 0.5.1`'s `app` modules (only `measurement.rs` helpers exist); treat RH as
  possible custom-cluster work, and it is optional for the product.
- **Wi-Fi + BLE on ESP32-C6:** the crates.io `rs-matter-embassy 0.0.0` is an empty name
  reservation. The real crate is the git repo `sysgrok/rs-matter-embassy` (README lists BLE
  commissioning via `trouble` or NimBLE, Wi-Fi and Thread transports, ESP32-C6 examples; it tracks
  rs-matter `main`). `rs-matter-stack 0.5.1` is on crates.io. Not built here: that needs the
  esp-hal toolchain and belongs to the firmware/M2 cards.

## Decision
Use rs-matter's own Thermostat handler. `thermo-matter` is a thin `no_std` mapping layer:
Matter SystemMode / setpoints (0.01 °C `i16`) to `thermo_core::Inputs`, and
`thermo_core::Running` to `ThermostatRunningState` relay bits. No fallback is needed for the
Thermostat cluster itself.

## Risks and alternatives
- Firmware integration needs `rs-matter-embassy` from git (rs-matter `main`), which may drift from
  the 0.5.1 API used here. Pin a git rev when the firmware crate lands; if the drift is too
  costly, fall back to `rs-matter-stack` + `esp-idf-matter` (ESP-IDF, std) at the cost of C
  dependencies and ADR 0002 friction.
- If RH has no upstream handler, either write one against `rs-matter-codegen` output or ship without
  RH (Home Assistant can show a separate sensor).
