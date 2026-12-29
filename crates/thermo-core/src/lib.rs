//! Thermostat control core.
//!
//! Pure and `no_std`: the caller feeds [`Inputs`] and the current monotonic time in seconds to
//! [`Controller::step`], and drives the three HVAC outputs from the returned [`Outputs`].
//! There is no I/O and no clock, so the same code runs in firmware, in the simulator and in tests.
//!
//! Safety rules, always enforced:
//! - Heat (W1) and cool (Y1) are never on together, and switching between them passes through idle.
//! - Every call (heat or cool) stays off at least its minimum off-time (including after power-up)
//!   and, once started, runs at least its minimum on-time, even if the user switches modes or turns
//!   it off. Only a sensor failure cuts a call short. This stops automations that flap the mode from
//!   short-cycling the equipment (issue #67).
//! - A missing or stale temperature turns every output off at once.
//! - Freeze guard: if the room sensor stays dead for [`Config::guard_after_s`] in Heat or Auto, heat runs
//!   on a short fixed duty cycle, but only while an independent backup temperature says the house is cold.
//!   No backup reading, or a warm one, means no heat.
//! - Setpoints are clamped to a safe range, and Auto keeps a minimum gap between them.

#![no_std]

pub mod ntc;

/// What the user asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    Heat,
    Cool,
    Auto,
    FanOnly,
}

/// Fan request: `Auto` runs it only with heating or cooling; `On` runs it continuously.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FanMode {
    Auto,
    On,
}

/// Tunables. `Default` gives sensible values for a single-stage furnace and AC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// Half-width of the hysteresis band, °C. Heat starts at `sp - band` and stops at `sp + band`.
    pub band_c: f32,
    /// Once started, heat or cool runs at least this long (unless the sensor fails).
    pub min_on_s: u64,
    /// After stopping (and after power-up), heat or cool stays off at least this long.
    pub min_off_s: u64,
    /// The thermostat runs the fan with heat (HE). `false` (HG) lets the furnace control its own fan.
    pub fan_with_heat: bool,
    /// A reading older than this counts as a sensor failure.
    pub stale_after_s: u64,
    pub min_setpoint_c: f32,
    pub max_setpoint_c: f32,
    /// Minimum cool − heat setpoint gap in Auto.
    pub auto_gap_c: f32,
    /// Freeze guard: how long the sensor must be dead before it may run heat.
    pub guard_after_s: u64,
    /// Freeze guard duty cycle: heat for `guard_on_s` out of every `guard_period_s`.
    pub guard_on_s: u64,
    pub guard_period_s: u64,
    /// Freeze guard only heats while the backup temperature is below this. The backup is the MCU's own
    /// die sensor, which reads well above room temperature, so 35 °C there is roughly a 10-20 °C room.
    pub guard_max_backup_c: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            band_c: 0.5,
            min_on_s: 180,
            min_off_s: 300,
            fan_with_heat: false,
            stale_after_s: 120,
            min_setpoint_c: 10.0,
            max_setpoint_c: 32.0,
            auto_gap_c: 1.5,
            guard_after_s: 1800,
            guard_on_s: 900,
            guard_period_s: 3600,
            guard_max_backup_c: 35.0,
        }
    }
}

/// One control tick's inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inputs {
    pub mode: Mode,
    pub fan: FanMode,
    pub heat_setpoint_c: f32,
    pub cool_setpoint_c: f32,
    /// Latest reading and the time it was taken (same clock as `now_s`). `None` if no reading yet.
    pub reading: Option<Reading>,
    /// Independent, coarse temperature used only by the freeze guard. `None` disables it.
    pub backup_c: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub temp_c: f32,
    pub at_s: u64,
}

/// The three HVAC switches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outputs {
    /// Heat call (W1, switched from Rh).
    pub w1: bool,
    /// Compressor call (Y1, switched from Rc).
    pub y1: bool,
    /// Fan call (G, switched from Rc).
    pub g: bool,
}

/// What the system is doing; maps onto Matter's ThermostatRunningState.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Running {
    Idle,
    Heating,
    Cooling,
    FanOnly,
    /// Wants to heat or cool but a minimum-off timer is holding it back.
    Waiting,
    /// No usable temperature, so everything is off.
    SensorFault,
    /// No usable temperature; heating on the freeze guard's duty cycle.
    FreezeGuard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    None,
    Heat,
    Cool,
}

/// The controller. Create it with the time it powers up.
#[derive(Clone, Debug)]
pub struct Controller {
    cfg: Config,
    call: Call,
    /// When the current call started (valid while `call != None`).
    on_since: u64,
    heat_off_since: u64,
    cool_off_since: u64,
    running: Running,
    /// When the sensor was lost (`None` while it works).
    fault_since: Option<u64>,
}

impl Controller {
    /// `now_s` is power-up time: both minimum-off timers start here, so a power blip can't
    /// short-cycle the compressor.
    pub fn new(cfg: Config, now_s: u64) -> Self {
        Self {
            cfg,
            call: Call::None,
            on_since: now_s,
            heat_off_since: now_s,
            cool_off_since: now_s,
            running: Running::Idle,
            fault_since: None,
        }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    pub fn running(&self) -> Running {
        self.running
    }

    /// Clamp setpoints into range; in Auto, push them apart to keep `auto_gap_c`.
    pub fn effective_setpoints(&self, inp: &Inputs) -> (f32, f32) {
        let (lo, hi) = (self.cfg.min_setpoint_c, self.cfg.max_setpoint_c);
        let mut heat = clamp(inp.heat_setpoint_c, lo, hi);
        let mut cool = clamp(inp.cool_setpoint_c, lo, hi);
        if inp.mode == Mode::Auto && cool - heat < self.cfg.auto_gap_c {
            // Keep the heat setpoint, raise cool; if that hits the ceiling, lower heat instead.
            cool = heat + self.cfg.auto_gap_c;
            if cool > hi {
                cool = hi;
                heat = hi - self.cfg.auto_gap_c;
            }
        }
        (heat, cool)
    }

    /// Advance the controller to `now_s` and return the outputs to apply.
    pub fn step(&mut self, inp: &Inputs, now_s: u64) -> Outputs {
        let temp = match inp.reading {
            Some(r)
                if now_s.saturating_sub(r.at_s) <= self.cfg.stale_after_s
                    && r.temp_c.is_finite() =>
            {
                Some(r.temp_c)
            }
            _ => None,
        };

        let Some(t) = temp else {
            return self.step_without_sensor(inp, now_s);
        };
        self.fault_since = None;

        let (heat_sp, cool_sp) = self.effective_setpoints(inp);
        let b = self.cfg.band_c;
        let heat_allowed = matches!(inp.mode, Mode::Heat | Mode::Auto);
        let cool_allowed = matches!(inp.mode, Mode::Cool | Mode::Auto);

        let had_call = self.call != Call::None;

        // 1. Stop once the minimum on-time has passed, when the mode no longer allows the call or
        //    the room is satisfied.
        let min_on_done = self.elapsed(now_s) >= self.cfg.min_on_s;
        let done = match self.call {
            Call::Heat => !heat_allowed || t >= heat_sp + b,
            Call::Cool => !cool_allowed || t <= cool_sp - b,
            Call::None => false,
        };
        if done && min_on_done {
            self.stop(now_s);
        }

        // 3. Idle: start a call if one is wanted and its minimum off-time has passed.
        //    A call that ended this tick leaves one idle tick before anything starts.
        let mut waiting = false;
        if self.call == Call::None && !had_call {
            if heat_allowed && t <= heat_sp - b {
                if now_s.saturating_sub(self.heat_off_since) >= self.cfg.min_off_s {
                    self.start(Call::Heat, now_s);
                } else {
                    waiting = true;
                }
            } else if cool_allowed && t >= cool_sp + b {
                if now_s.saturating_sub(self.cool_off_since) >= self.cfg.min_off_s {
                    self.start(Call::Cool, now_s);
                } else {
                    waiting = true;
                }
            }
        }

        let w1 = self.call == Call::Heat;
        let y1 = self.call == Call::Cool;
        let g = y1
            || (w1 && self.cfg.fan_with_heat)
            || inp.fan == FanMode::On
            || inp.mode == Mode::FanOnly;
        debug_assert!(!(w1 && y1));

        self.running = if w1 {
            Running::Heating
        } else if y1 {
            Running::Cooling
        } else if waiting {
            Running::Waiting
        } else if g {
            Running::FanOnly
        } else {
            Running::Idle
        };
        Outputs { w1, y1, g }
    }

    /// No usable temperature: everything off, except the freeze guard's bounded heat.
    fn step_without_sensor(&mut self, inp: &Inputs, now_s: u64) -> Outputs {
        let cfg = self.cfg;
        let dead_s = match self.fault_since {
            Some(t) => now_s.saturating_sub(t),
            None => {
                self.fault_since = Some(now_s);
                self.stop(now_s);
                0
            }
        };
        let cold = inp
            .backup_c
            .is_some_and(|b| b.is_finite() && b < cfg.guard_max_backup_c);
        let on_phase = dead_s
            .checked_sub(cfg.guard_after_s)
            .is_some_and(|d| d % cfg.guard_period_s.max(1) < cfg.guard_on_s);
        let want = on_phase && cold && matches!(inp.mode, Mode::Heat | Mode::Auto);
        if !want {
            self.stop(now_s);
        } else if self.call == Call::None
            && now_s.saturating_sub(self.heat_off_since) >= cfg.min_off_s
        {
            self.start(Call::Heat, now_s);
        }
        let w1 = self.call == Call::Heat;
        self.running = if w1 {
            Running::FreezeGuard
        } else {
            Running::SensorFault
        };
        Outputs {
            w1,
            y1: false,
            g: w1 && cfg.fan_with_heat,
        }
    }

    fn elapsed(&self, now_s: u64) -> u64 {
        now_s.saturating_sub(self.on_since)
    }

    fn start(&mut self, call: Call, now_s: u64) {
        self.call = call;
        self.on_since = now_s;
    }

    fn stop(&mut self, now_s: u64) {
        match self.call {
            Call::Heat => self.heat_off_since = now_s,
            Call::Cool => self.cool_off_since = now_s,
            Call::None => {}
        }
        self.call = Call::None;
    }
}

fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if v.is_nan() { lo } else { v.clamp(lo, hi) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inp(mode: Mode, t: f32, at: u64) -> Inputs {
        Inputs {
            mode,
            fan: FanMode::Auto,
            heat_setpoint_c: 20.0,
            cool_setpoint_c: 24.0,
            reading: Some(Reading {
                temp_c: t,
                at_s: at,
            }),
            backup_c: None,
        }
    }

    #[test]
    fn heats_when_cold_after_power_up_delay() {
        let mut c = Controller::new(Config::default(), 0);
        assert_eq!(c.step(&inp(Mode::Heat, 18.0, 10), 10), Outputs::default());
        assert_eq!(c.running(), Running::Waiting);
        let o = c.step(&inp(Mode::Heat, 18.0, 300), 300);
        assert!(o.w1 && !o.y1 && !o.g);
    }

    #[test]
    fn compressor_respects_min_off_after_power_up() {
        let mut c = Controller::new(Config::default(), 0);
        assert!(!c.step(&inp(Mode::Cool, 27.0, 299), 299).y1);
        let o = c.step(&inp(Mode::Cool, 27.0, 300), 300);
        assert!(o.y1 && o.g, "cooling always runs the fan");
    }

    #[test]
    fn min_on_holds_through_satisfaction_and_user_off() {
        let mut c = Controller::new(Config::default(), 0);
        assert!(c.step(&inp(Mode::Cool, 27.0, 300), 300).y1);
        assert!(c.step(&inp(Mode::Cool, 20.0, 360), 360).y1, "min-on 180 s");
        assert!(!c.step(&inp(Mode::Cool, 20.0, 480), 480).y1);
        let mut c = Controller::new(Config::default(), 0);
        c.step(&inp(Mode::Cool, 27.0, 300), 300);
        assert!(
            c.step(&inp(Mode::Off, 27.0, 310), 310).y1,
            "user off waits for min-on"
        );
        assert!(!c.step(&inp(Mode::Off, 27.0, 480), 480).y1, "then stops");
    }

    #[test]
    fn stale_or_missing_reading_turns_everything_off() {
        let mut c = Controller::new(Config::default(), 0);
        assert!(c.step(&inp(Mode::Heat, 15.0, 300), 300).w1);
        assert_eq!(c.step(&inp(Mode::Heat, 15.0, 300), 500), Outputs::default());
        assert_eq!(c.running(), Running::SensorFault);
        let mut none = inp(Mode::Heat, 15.0, 0);
        none.reading = None;
        assert_eq!(c.step(&none, 501), Outputs::default());
    }

    /// Seconds of heat over `hours` with a dead sensor.
    fn guard_heat_s(mode: Mode, backup_c: Option<f32>, hours: u64) -> u64 {
        let mut c = Controller::new(Config::default(), 0);
        let mut i = inp(mode, 0.0, 0);
        i.reading = None;
        i.backup_c = backup_c;
        (0..hours * 3600)
            .filter(|&s| {
                let o = c.step(&i, s);
                assert!(!o.y1);
                assert!(!(o.w1 && s < 1800), "guard must wait 30 min");
                o.w1
            })
            .count() as u64
    }

    #[test]
    fn freeze_guard_heats_only_when_cold_and_wanted() {
        assert_eq!(guard_heat_s(Mode::Heat, Some(20.0), 10), 10 * 900);
        assert_eq!(guard_heat_s(Mode::Auto, Some(20.0), 10), 10 * 900);
        for (mode, backup) in [
            (Mode::Off, Some(5.0)),
            (Mode::Cool, Some(5.0)),
            (Mode::FanOnly, Some(5.0)),
            (Mode::Heat, Some(35.0)),
            (Mode::Heat, Some(f32::NAN)),
            (Mode::Heat, None),
        ] {
            assert_eq!(guard_heat_s(mode, backup, 10), 0, "{mode:?} {backup:?}");
        }
    }

    #[test]
    fn freeze_guard_stops_at_once_when_it_warms_up() {
        let mut c = Controller::new(Config::default(), 0);
        let mut i = inp(Mode::Heat, 0.0, 0);
        i.reading = None;
        i.backup_c = Some(20.0);
        c.step(&i, 0);
        assert!(c.step(&i, 1800).w1);
        assert_eq!(c.running(), Running::FreezeGuard);
        i.backup_c = Some(40.0);
        assert!(!c.step(&i, 1801).w1);
    }

    #[test]
    fn auto_never_jumps_straight_from_heat_to_cool() {
        let mut c = Controller::new(Config::default(), 0);
        assert!(c.step(&inp(Mode::Auto, 15.0, 400), 400).w1);
        let o = c.step(&inp(Mode::Auto, 30.0, 401), 401);
        assert!(o.w1 && !o.y1, "heat holds min-on");
        let o = c.step(&inp(Mode::Auto, 30.0, 580), 580);
        assert_eq!(
            o,
            Outputs::default(),
            "heat stops after min-on; one idle tick"
        );
        let o = c.step(&inp(Mode::Auto, 30.0, 581), 581);
        assert!(
            o.y1,
            "then cool from idle (compressor min-off already elapsed)"
        );
    }

    #[test]
    fn fan_modes() {
        let cfg = Config {
            fan_with_heat: true,
            ..Config::default()
        };
        let mut c = Controller::new(cfg, 0);
        let o = c.step(&inp(Mode::Heat, 15.0, 300), 300);
        assert!(o.w1 && o.g);
        let mut c = Controller::new(Config::default(), 0);
        assert!(c.step(&inp(Mode::FanOnly, 20.0, 1), 1).g);
        let mut on = inp(Mode::Off, 20.0, 1);
        on.fan = FanMode::On;
        assert_eq!(
            c.step(&on, 2),
            Outputs {
                w1: false,
                y1: false,
                g: true
            }
        );
    }

    #[test]
    fn setpoints_clamped_and_auto_gap_kept() {
        let c = Controller::new(Config::default(), 0);
        let mut i = inp(Mode::Auto, 20.0, 0);
        i.heat_setpoint_c = 23.5;
        i.cool_setpoint_c = 23.0;
        assert_eq!(c.effective_setpoints(&i), (23.5, 25.0));
        i.heat_setpoint_c = 40.0;
        i.cool_setpoint_c = 40.0;
        assert_eq!(c.effective_setpoints(&i), (30.5, 32.0));
        i.mode = Mode::Heat;
        i.heat_setpoint_c = f32::NAN;
        assert_eq!(c.effective_setpoints(&i).0, 10.0);
    }
}
