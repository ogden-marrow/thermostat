//! Lumped room thermal model driven in closed loop by `thermo-core`.
//!
//! One thermal mass (air + furnishings) exchanges heat with the outdoors through an envelope
//! conductance; the furnace and AC inject or remove heat with a first-order ramp (heat exchanger
//! warm-up). The sensor reads with a lag and quantization like the NTC reading. Time steps are 1 s.

use thermo_core::{Config, Controller, FanMode, Inputs, Mode, Outputs, Reading, Running};

#[derive(Clone, Copy, Debug)]
pub struct Room {
    /// Heat capacity, J/K. A ~150 m² house with furniture is ~5 MJ/K for the fast air node.
    pub capacity_j_k: f64,
    /// Envelope conductance to outdoors, W/K.
    pub ua_w_k: f64,
    pub furnace_w: f64,
    pub ac_w: f64,
    /// Time constant of the equipment ramping to full output, s.
    pub ramp_s: f64,
    /// Sensor first-order lag, s.
    pub sensor_lag_s: f64,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            capacity_j_k: 5.0e6,
            ua_w_k: 250.0,
            furnace_w: 18_000.0,
            ac_w: 9_000.0,
            ramp_s: 90.0,
            sensor_lag_s: 60.0,
        }
    }
}

/// Outdoor temperature over time and the user's requests.
pub struct Scenario {
    pub name: &'static str,
    pub duration_s: u64,
    pub outdoor_c: Box<dyn Fn(u64) -> f64>,
    pub start_indoor_c: f64,
    pub inputs: Box<dyn Fn(u64) -> (Mode, FanMode, f32, f32)>,
    /// Times (s) the sensor stops reporting, as [from, to).
    pub sensor_dropout: Option<(u64, u64)>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub t_s: u64,
    pub indoor_c: f64,
    pub sensed_c: f64,
    pub outdoor_c: f64,
    pub out: Outputs,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub samples: Vec<Sample>,
    pub heat_cycles: u32,
    pub cool_cycles: u32,
    pub heat_on_s: u64,
    pub cool_on_s: u64,
    pub shortest_cool_off_s: Option<u64>,
    pub shortest_cool_on_s: Option<u64>,
    pub both_on_ever: bool,
    pub on_during_fault_s: u64,
}

/// The room's state, advanced one second at a time. [`run`] and `thermo-host` both use it.
#[derive(Clone, Copy, Debug)]
pub struct Plant {
    pub room: Room,
    pub indoor_c: f64,
    pub sensed_c: f64,
    heat_frac: f64,
    cool_frac: f64,
}

impl Plant {
    pub fn new(room: Room, start_indoor_c: f64) -> Self {
        Self {
            room,
            indoor_c: start_indoor_c,
            sensed_c: start_indoor_c,
            heat_frac: 0.0,
            cool_frac: 0.0,
        }
    }

    /// Move the sensor's lagged reading one second toward the room; returns it.
    pub fn sense(&mut self) -> f64 {
        self.sensed_c += (self.indoor_c - self.sensed_c) / sc_lag(&self.room);
        self.sensed_c
    }

    /// Physics for one second with the given relays and outdoor temperature.
    /// 1 s explicit Euler (stable: dt << C/UA).
    pub fn advance(&mut self, out: Outputs, t_out: f64) {
        let room = &self.room;
        let k = 1.0 / room.ramp_s;
        self.heat_frac += ((out.w1 as u8 as f64) - self.heat_frac) * k;
        self.cool_frac += ((out.y1 as u8 as f64) - self.cool_frac) * k;
        let q = room.ua_w_k * (t_out - self.indoor_c) + room.furnace_w * self.heat_frac
            - room.ac_w * self.cool_frac;
        self.indoor_c += q / room.capacity_j_k;
    }
}

pub fn run(room: &Room, cfg: Config, sc: &Scenario) -> Report {
    let mut ctl = Controller::new(cfg, 0);
    let mut plant = Plant::new(*room, sc.start_indoor_c);
    let mut last_read: Option<Reading> = None;
    let mut prev = Outputs::default();
    let mut r = Report::default();
    let (mut cool_on_at, mut cool_off_at) = (None::<u64>, Some(0u64));

    for now in 0..sc.duration_s {
        // Sensor sample every 10 s with 0.01 °C quantization, unless dropped out.
        let sensed = plant.sense();
        let dropped = sc.sensor_dropout.is_some_and(|(a, b)| now >= a && now < b);
        if now % 10 == 0 && !dropped {
            last_read = Some(Reading {
                temp_c: ((sensed * 100.0).round() / 100.0) as f32,
                at_s: now,
            });
        }
        let (mode, fan, hsp, csp) = (sc.inputs)(now);
        let inp = Inputs {
            mode,
            fan,
            heat_setpoint_c: hsp,
            cool_setpoint_c: csp,
            reading: last_read,
            backup_c: None,
        };
        let out = ctl.step(&inp, now);

        if out.w1 && out.y1 {
            r.both_on_ever = true;
        }
        if ctl.running() == Running::SensorFault && (out.w1 || out.y1) {
            r.on_during_fault_s += 1;
        }
        if out.w1 && !prev.w1 {
            r.heat_cycles += 1;
        }
        if out.y1 && !prev.y1 {
            r.cool_cycles += 1;
            if let Some(off) = cool_off_at {
                let d = now - off;
                r.shortest_cool_off_s = Some(r.shortest_cool_off_s.map_or(d, |m| m.min(d)));
            }
            cool_on_at = Some(now);
        }
        if !out.y1 && prev.y1 {
            if let Some(on) = cool_on_at {
                let d = now - on;
                r.shortest_cool_on_s = Some(r.shortest_cool_on_s.map_or(d, |m| m.min(d)));
            }
            cool_off_at = Some(now);
        }
        r.heat_on_s += out.w1 as u64;
        r.cool_on_s += out.y1 as u64;

        let t_out = (sc.outdoor_c)(now);
        plant.advance(out, t_out);

        if now % 60 == 0 {
            r.samples.push(Sample {
                t_s: now,
                indoor_c: plant.indoor_c,
                sensed_c: sensed,
                outdoor_c: t_out,
                out,
            });
        }
        prev = out;
    }
    r
}

fn sc_lag(room: &Room) -> f64 {
    room.sensor_lag_s.max(1.0)
}

/// Day/night sinusoid around `mean` with `amp` swing; coldest at 05:00.
pub fn diurnal(t: u64, mean: f64, amp: f64) -> f64 {
    let h = (t as f64 / 3600.0) % 24.0;
    mean - amp * (core::f64::consts::TAU * (h - 5.0) / 24.0).cos()
}

pub fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "winter-heat",
            duration_s: 86_400,
            outdoor_c: Box::new(|t| diurnal(t, -5.0, 6.0)),
            start_indoor_c: 17.0,
            inputs: Box::new(|_| (Mode::Heat, FanMode::Auto, 20.5, 25.0)),
            sensor_dropout: None,
        },
        Scenario {
            name: "summer-cool",
            duration_s: 86_400,
            outdoor_c: Box::new(|t| diurnal(t, 30.0, 6.0)),
            start_indoor_c: 27.0,
            inputs: Box::new(|_| (Mode::Cool, FanMode::Auto, 18.0, 23.5)),
            sensor_dropout: None,
        },
        Scenario {
            name: "spring-auto",
            duration_s: 2 * 86_400,
            outdoor_c: Box::new(|t| diurnal(t, 16.0, 10.0)),
            start_indoor_c: 21.0,
            inputs: Box::new(|_| (Mode::Auto, FanMode::Auto, 20.0, 24.0)),
            sensor_dropout: None,
        },
        Scenario {
            name: "sensor-dropout",
            duration_s: 43_200,
            outdoor_c: Box::new(|t| diurnal(t, 0.0, 4.0)),
            start_indoor_c: 19.0,
            inputs: Box::new(|_| (Mode::Heat, FanMode::Auto, 21.0, 25.0)),
            sensor_dropout: Some((10_000, 14_000)),
        },
        Scenario {
            name: "user-toggling",
            duration_s: 21_600,
            outdoor_c: Box::new(|_| 33.0),
            start_indoor_c: 26.0,
            // Flip Cool/Off every 7 minutes: the compressor must still never short-cycle.
            inputs: Box::new(|t| {
                (
                    if (t / 420) % 2 == 0 {
                        Mode::Cool
                    } else {
                        Mode::Off
                    },
                    FanMode::Auto,
                    18.0,
                    22.0,
                )
            }),
            sensor_dropout: None,
        },
    ]
}
