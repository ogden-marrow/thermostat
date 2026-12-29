//! The 1 s control tick, independent of the hardware behind it.
//!
//! Safety design: outputs are low at reset (pin default, then set low again first thing in
//! `main`). Every tick ends by feeding the hardware watchdog; if the loop stalls or panics the
//! watchdog resets the chip and the pins return to their low reset state. A failed or stale
//! sensor read reaches [`Controller::step`] as a missing reading, which turns everything off.

use thermo_core::{Config, Controller, FanMode, Inputs, Mode, Outputs, Reading};

/// Latest temperature in °C, or `None` if the sensor has no usable reading. Called once per tick.
pub trait Sensor {
    fn read_c(&mut self, now_s: u64) -> Option<f32>;
    /// Coarse independent temperature (the MCU's die sensor) for the freeze guard.
    fn backup_c(&mut self) -> Option<f32> {
        None
    }
}

/// The three HVAC switches (HEAT, COOL, FAN PhotoMOS LEDs).
pub trait Pins {
    fn set(&mut self, out: Outputs);
}

pub trait Watchdog {
    fn feed(&mut self);
}

pub struct ControlTask<S, P, W> {
    sensor: S,
    pins: P,
    wdt: W,
    ctl: Controller,
    last: Option<Reading>,
    /// User settings; Matter (#26) will write these. Until then the thermostat is off.
    pub mode: Mode,
    pub fan: FanMode,
    pub heat_setpoint_c: f32,
    pub cool_setpoint_c: f32,
}

impl<S: Sensor, P: Pins, W: Watchdog> ControlTask<S, P, W> {
    /// Drives every output low before returning.
    pub fn new(sensor: S, mut pins: P, wdt: W, cfg: Config, now_s: u64) -> Self {
        pins.set(Outputs::default());
        Self {
            sensor,
            pins,
            wdt,
            ctl: Controller::new(cfg, now_s),
            last: None,
            mode: Mode::Off,
            fan: FanMode::Auto,
            heat_setpoint_c: 20.0,
            cool_setpoint_c: 25.0,
        }
    }

    pub fn controller(&self) -> &Controller {
        &self.ctl
    }

    /// Latest good sensor reading, if any (it may be stale: compare `at_s`).
    pub fn last_reading(&self) -> Option<Reading> {
        self.last
    }

    /// One tick: sample, decide, drive the pins, then feed the watchdog.
    pub fn tick(&mut self, now_s: u64) -> Outputs {
        if let Some(temp_c) = self.sensor.read_c(now_s) {
            self.last = Some(Reading {
                temp_c,
                at_s: now_s,
            });
        }
        let out = self.ctl.step(
            &Inputs {
                mode: self.mode,
                fan: self.fan,
                heat_setpoint_c: self.heat_setpoint_c,
                cool_setpoint_c: self.cool_setpoint_c,
                reading: self.last,
                backup_c: self.sensor.backup_c(),
            },
            now_s,
        );
        self.pins.set(out);
        self.wdt.feed();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::Cell;
    use std::rc::Rc;

    struct FakeSensor(Rc<Cell<Option<f32>>>);
    impl Sensor for FakeSensor {
        fn read_c(&mut self, _now_s: u64) -> Option<f32> {
            self.0.get()
        }
    }
    struct FakePins(Rc<Cell<Outputs>>);
    impl Pins for FakePins {
        fn set(&mut self, out: Outputs) {
            self.0.set(out);
        }
    }
    struct FakeWdt(Rc<Cell<u32>>);
    impl Watchdog for FakeWdt {
        fn feed(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    type Rig = (
        ControlTask<FakeSensor, FakePins, FakeWdt>,
        Rc<Cell<Option<f32>>>,
        Rc<Cell<Outputs>>,
        Rc<Cell<u32>>,
    );

    fn rig() -> Rig {
        let t = Rc::new(Cell::new(Some(15.0)));
        let o = Rc::new(Cell::new(Outputs {
            w1: true,
            y1: true,
            g: true,
        }));
        let f = Rc::new(Cell::new(0));
        let cfg = Config {
            min_off_s: 0,
            ..Config::default()
        };
        let task = ControlTask::new(
            FakeSensor(t.clone()),
            FakePins(o.clone()),
            FakeWdt(f.clone()),
            cfg,
            0,
        );
        (task, t, o, f)
    }

    #[test]
    fn outputs_are_low_before_the_first_tick() {
        let (_task, _t, pins, feeds) = rig();
        assert_eq!(pins.get(), Outputs::default());
        assert_eq!(feeds.get(), 0);
    }

    #[test]
    fn heats_when_cold_and_feeds_watchdog_each_tick() {
        let (mut task, _t, pins, feeds) = rig();
        task.mode = Mode::Heat;
        for s in 1..=3 {
            task.tick(s);
        }
        assert!(pins.get().w1 && !pins.get().y1);
        assert_eq!(feeds.get(), 3);
    }

    #[test]
    fn sensor_failure_drops_everything_even_mid_call() {
        let (mut task, temp, pins, _f) = rig();
        task.mode = Mode::Heat;
        task.tick(1);
        assert!(pins.get().w1);
        temp.set(None);
        // Last good reading is kept until it goes stale, then all outputs drop.
        let stale = task.controller().config().stale_after_s;
        task.tick(1 + stale + 1);
        assert_eq!(pins.get(), Outputs::default());
    }

    #[test]
    fn no_reading_ever_means_all_off() {
        let (mut task, temp, pins, _f) = rig();
        temp.set(None);
        task.mode = Mode::Heat;
        task.tick(1);
        assert_eq!(pins.get(), Outputs::default());
    }
}
