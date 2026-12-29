//! Matter Thermostat (device type 0x0301, cluster 0x0201) mapped onto `thermo-core`.
//!
//! rs-matter 0.5 ships the Thermostat cluster handler; this crate supplies the device side
//! ([`ThermostatHooks`]) and the pure conversions between Matter attribute values and
//! [`thermo_core::Inputs`] / [`thermo_core::Running`]. No code generation is involved.
//!
//! Flow: Matter writes land in [`ThermoHooks::apply`] (mode and setpoints); the firmware loop
//! calls [`ThermoHooks::inputs`] each tick, runs [`thermo_core::Controller::step`], then reports
//! back with [`ThermoHooks::set_running`] and [`ThermoHooks::set_local_temperature`].
//!
//! Units: Matter temperatures are `i16` in 0.01 °C; thermo-core uses `f32` °C.

#![no_std]

use core::cell::RefCell;

use rs_matter::dm::Cluster;
use rs_matter::dm::clusters::app::thermostat::{
    ControlSequenceOfOperationEnum, OutOfBandMessage, RelayStateBitmap, SystemModeEnum,
    ThermostatHooks,
};
use rs_matter::dm::clusters::decl::thermostat as decl;
use rs_matter::utils::sync::Notification;
use rs_matter::utils::sync::blocking::Mutex;
use rs_matter::with;
use thermo_core::{FanMode, Inputs, Mode, Reading, Running};

pub use rs_matter::dm::clusters::app::thermostat as matter_thermostat;

/// Matter `SystemMode` to thermo-core `Mode`. Modes we cannot do (emergency heat, precooling,
/// dry, sleep) are `None`; the cluster's supported-mode check rejects them before they get here.
pub fn mode_from_matter(m: SystemModeEnum) -> Option<Mode> {
    Some(match m {
        SystemModeEnum::Off => Mode::Off,
        SystemModeEnum::Heat => Mode::Heat,
        SystemModeEnum::Cool => Mode::Cool,
        SystemModeEnum::Auto => Mode::Auto,
        SystemModeEnum::FanOnly => Mode::FanOnly,
        _ => return None,
    })
}

pub fn mode_to_matter(m: Mode) -> SystemModeEnum {
    match m {
        Mode::Off => SystemModeEnum::Off,
        Mode::Heat => SystemModeEnum::Heat,
        Mode::Cool => SystemModeEnum::Cool,
        Mode::Auto => SystemModeEnum::Auto,
        Mode::FanOnly => SystemModeEnum::FanOnly,
    }
}

/// 0.01 °C to °C.
pub fn centi_to_c(v: i16) -> f32 {
    f32::from(v) / 100.0
}

/// °C to 0.01 °C, rounded and saturated.
pub fn c_to_centi(c: f32) -> i16 {
    let v = c * 100.0;
    // `as` saturates for floats and maps NaN to 0.
    (if v >= 0.0 { v + 0.5 } else { v - 0.5 }) as i16
}

/// Which relays Matter should report as energised for a thermo-core state.
/// `Waiting` and `SensorFault` mean nothing is running.
pub fn running_to_relays(r: Running) -> RelayStateBitmap {
    match r {
        Running::Heating | Running::FreezeGuard => RelayStateBitmap::HEAT,
        Running::Cooling => RelayStateBitmap::COOL,
        Running::FanOnly => RelayStateBitmap::FAN,
        Running::Idle | Running::Waiting | Running::SensorFault => RelayStateBitmap::empty(),
    }
}

#[derive(Clone, Copy, Debug)]
struct State {
    local_centi: Option<i16>,
    reading_at_s: u64,
    mode: SystemModeEnum,
    heat_centi: i16,
    cool_centi: i16,
    fan: FanMode,
    running: Running,
}

/// Device side of the Thermostat cluster. Shared between the Matter task and the control loop.
pub struct ThermoHooks {
    state: Mutex<RefCell<State>>,
    /// Wakes [`ThermostatHooks::run`] so subscribers hear about LocalTemperature / RunningState.
    changed: Notification,
}

impl ThermoHooks {
    pub const fn new() -> Self {
        Self {
            changed: Notification::new(),
            state: Mutex::new(RefCell::new(State {
                local_centi: None,
                reading_at_s: 0,
                mode: SystemModeEnum::Off,
                heat_centi: 2000,
                cool_centi: 2400,
                fan: FanMode::Auto,
                running: Running::Idle,
            })),
        }
    }

    fn with_state<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        self.state.lock(|s| f(&mut s.borrow_mut()))
    }

    /// Record a new sensor reading taken at `now_s`.
    pub fn set_local_temperature(&self, temp_c: f32, now_s: u64) {
        self.with_state(|s| {
            s.local_centi = Some(c_to_centi(temp_c));
            s.reading_at_s = now_s;
        });
        self.changed.notify();
    }

    /// Forget the reading (sensor lost); Matter then reports LocalTemperature as null.
    pub fn clear_local_temperature(&self) {
        self.with_state(|s| s.local_centi = None);
        self.changed.notify();
    }

    pub fn set_fan(&self, fan: FanMode) {
        self.with_state(|s| s.fan = fan);
    }

    /// Publish what the controller is doing (ThermostatRunningState).
    pub fn set_running(&self, running: Running) {
        self.with_state(|s| s.running = running);
        self.changed.notify();
    }

    /// Current controller inputs from the Matter-side state.
    pub fn inputs(&self) -> Inputs {
        self.with_state(|s| Inputs {
            mode: mode_from_matter(s.mode).unwrap_or(Mode::Off),
            fan: s.fan,
            heat_setpoint_c: centi_to_c(s.heat_centi),
            cool_setpoint_c: centi_to_c(s.cool_centi),
            reading: s.local_centi.map(|c| Reading {
                temp_c: centi_to_c(c),
                at_s: s.reading_at_s,
            }),
            backup_c: None,
        })
    }
}

impl Default for ThermoHooks {
    fn default() -> Self {
        Self::new()
    }
}

impl ThermostatHooks for ThermoHooks {
    /// Heat + Cool + Auto. Supported modes follow from the features: Off, Heat, Cool, Auto
    /// (FanOnly is a thermo-core mode reserved for the Fan Control cluster in #19's follow-up).
    const CLUSTER: Cluster<'static> = decl::FULL_CLUSTER
        .with_revision(11)
        .with_features(
            decl::Feature::HEATING.bits()
                | decl::Feature::COOLING.bits()
                | decl::Feature::AUTO_MODE.bits(),
        )
        .with_attrs(with!(
            required;
            decl::AttributeId::AbsMinHeatSetpointLimit
                | decl::AttributeId::AbsMaxHeatSetpointLimit
                | decl::AttributeId::AbsMinCoolSetpointLimit
                | decl::AttributeId::AbsMaxCoolSetpointLimit
                | decl::AttributeId::OccupiedHeatingSetpoint
                | decl::AttributeId::OccupiedCoolingSetpoint
                | decl::AttributeId::MinHeatSetpointLimit
                | decl::AttributeId::MaxHeatSetpointLimit
                | decl::AttributeId::MinCoolSetpointLimit
                | decl::AttributeId::MaxCoolSetpointLimit
                | decl::AttributeId::MinSetpointDeadBand
                | decl::AttributeId::ThermostatRunningState
        ))
        .with_cmds(with!(decl::CommandId::SetpointRaiseLower))
        .with_events(with!());

    // thermo-core's Config::default() safe range (10..=32 °C). With Auto, Matter wants the heat limits 1.5 °C
    // (the Auto gap) below the cool ones; the cluster panics at startup otherwise, so it is checked below.
    const ABS_MIN_HEAT_SETPOINT: i16 = 1000;
    const ABS_MAX_HEAT_SETPOINT: i16 = 3050;
    const ABS_MIN_COOL_SETPOINT: i16 = 1150;
    const ABS_MAX_COOL_SETPOINT: i16 = 3200;
    const MIN_SETPOINT_DEAD_BAND: i8 = 15;
    const CONTROL_SEQUENCE_OF_OPERATION: ControlSequenceOfOperationEnum =
        ControlSequenceOfOperationEnum::CoolingAndHeating;
    const OCCUPIED_HEATING_SETPOINT: i16 = 2000;
    const OCCUPIED_COOLING_SETPOINT: i16 = 2400;
    const MIN_HEAT_SETPOINT_LIMIT: i16 = 1000;
    const MAX_HEAT_SETPOINT_LIMIT: i16 = 3050;
    const MIN_COOL_SETPOINT_LIMIT: i16 = 1150;
    const MAX_COOL_SETPOINT_LIMIT: i16 = 3200;

    fn local_temperature(&self) -> Option<i16> {
        self.with_state(|s| s.local_centi)
    }

    fn running_state(&self) -> RelayStateBitmap {
        self.with_state(|s| running_to_relays(s.running))
    }

    async fn run<F: Fn(OutOfBandMessage) + rs_matter::utils::sync::MaybeSend>(&self, notify: F) {
        loop {
            self.changed.wait().await;
            notify(OutOfBandMessage::Update);
        }
    }

    fn apply(&self, system_mode: SystemModeEnum, heating_setpoint: i16, cooling_setpoint: i16) {
        self.with_state(|s| {
            s.mode = system_mode;
            s.heat_centi = heating_setpoint;
            s.cool_centi = cooling_setpoint;
        });
    }
}

// The Auto dead-band rules, checked at build time.
const _: () = {
    type H = ThermoHooks;
    let gap = H::MIN_SETPOINT_DEAD_BAND as i16 * 10;
    assert!(H::ABS_MIN_HEAT_SETPOINT <= H::ABS_MIN_COOL_SETPOINT - gap);
    assert!(H::ABS_MAX_HEAT_SETPOINT <= H::ABS_MAX_COOL_SETPOINT - gap);
    assert!(H::MIN_HEAT_SETPOINT_LIMIT <= H::MIN_COOL_SETPOINT_LIMIT - gap);
    assert!(H::MAX_HEAT_SETPOINT_LIMIT <= H::MAX_COOL_SETPOINT_LIMIT - gap);
    assert!(H::OCCUPIED_HEATING_SETPOINT <= H::OCCUPIED_COOLING_SETPOINT - gap);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_round_trip() {
        for m in [Mode::Off, Mode::Heat, Mode::Cool, Mode::Auto, Mode::FanOnly] {
            assert_eq!(mode_from_matter(mode_to_matter(m)), Some(m));
        }
        assert_eq!(mode_from_matter(SystemModeEnum::EmergencyHeat), None);
        assert_eq!(mode_from_matter(SystemModeEnum::Dry), None);
    }

    #[test]
    fn centi_conversion() {
        assert_eq!(centi_to_c(2150), 21.5);
        assert_eq!(c_to_centi(21.5), 2150);
        assert_eq!(c_to_centi(-0.004), 0);
        assert_eq!(c_to_centi(-5.0), -500);
        assert_eq!(c_to_centi(1.0e9), i16::MAX);
        assert_eq!(c_to_centi(f32::NAN), 0);
        for c in -4000..4000i16 {
            assert_eq!(c_to_centi(centi_to_c(c)), c);
        }
    }

    #[test]
    fn running_maps_to_relays() {
        assert_eq!(running_to_relays(Running::Heating), RelayStateBitmap::HEAT);
        assert_eq!(running_to_relays(Running::Cooling), RelayStateBitmap::COOL);
        assert_eq!(running_to_relays(Running::FanOnly), RelayStateBitmap::FAN);
        for r in [Running::Idle, Running::Waiting, Running::SensorFault] {
            assert!(running_to_relays(r).is_empty());
        }
    }

    #[test]
    fn defaults_have_no_reading_and_are_off() {
        let h = ThermoHooks::new();
        let i = h.inputs();
        assert_eq!(i.mode, Mode::Off);
        assert_eq!(i.reading, None);
        assert_eq!(h.local_temperature(), None);
        assert!(h.running_state().is_empty());
    }

    #[test]
    fn apply_feeds_inputs() {
        let h = ThermoHooks::new();
        h.apply(SystemModeEnum::Auto, 2050, 2450);
        h.set_local_temperature(19.37, 42);
        h.set_fan(FanMode::On);
        let i = h.inputs();
        assert_eq!(i.mode, Mode::Auto);
        assert_eq!(i.fan, FanMode::On);
        assert_eq!(i.heat_setpoint_c, 20.5);
        assert_eq!(i.cool_setpoint_c, 24.5);
        let r = i.reading.unwrap();
        assert_eq!((r.at_s, h.local_temperature()), (42, Some(1937)));
        assert!((r.temp_c - 19.37).abs() < 1e-4);
    }

    #[test]
    fn unsupported_mode_falls_back_to_off() {
        let h = ThermoHooks::new();
        h.apply(SystemModeEnum::Sleep, 2000, 2400);
        assert_eq!(h.inputs().mode, Mode::Off);
    }

    #[test]
    fn controller_round_trip() {
        let h = ThermoHooks::new();
        let mut c = thermo_core::Controller::new(thermo_core::Config::default(), 0);
        h.apply(SystemModeEnum::Heat, 2200, 2600);
        h.set_local_temperature(18.0, 1000);
        let out = c.step(&h.inputs(), 1000);
        assert!(out.w1 && !out.y1);
        h.set_running(c.running());
        assert_eq!(h.running_state(), RelayStateBitmap::HEAT);
        h.clear_local_temperature();
        let out = c.step(&h.inputs(), 1001);
        assert_eq!(out, thermo_core::Outputs::default());
        h.set_running(c.running());
        assert!(h.running_state().is_empty());
        assert_eq!(h.local_temperature(), None);
    }

    #[test]
    fn cluster_is_thermostat() {
        assert_eq!(<ThermoHooks as ThermostatHooks>::CLUSTER.id, 0x0201);
    }
}
