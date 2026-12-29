//! System-level stress: random houses, climates, setpoints, user behaviour and sensor dropouts.
//! Every run must stay safe; runs whose equipment can carry the load must also hold temperature.

use proptest::prelude::*;
use thermo_core::{Config, FanMode, Mode};
use thermo_sim::{Room, Scenario, diurnal, run};

#[derive(Clone, Debug)]
struct Case {
    room: Room,
    out_mean: f64,
    out_amp: f64,
    mode: Mode,
    heat_sp: f32,
    cool_sp: f32,
    toggle_every_s: Option<u64>,
    dropout: Option<(u64, u64)>,
}

fn case() -> impl Strategy<Value = Case> {
    (
        (
            1.0e6..20.0e6,
            50.0..800.0,
            5_000.0..30_000.0,
            3_000.0..15_000.0,
            10.0..300.0,
            1.0..300.0,
        ),
        (-25.0..40.0, 0.0..12.0),
        prop_oneof![Just(Mode::Heat), Just(Mode::Cool), Just(Mode::Auto)],
        (15.0f32..25.0, 0.0f32..6.0),
        prop::option::weighted(0.2, 60u64..1200),
        prop::option::weighted(0.2, (0u64..150_000, 60u64..20_000)),
    )
        .prop_map(
            |((c, ua, f, ac, ramp, lag), (out_mean, out_amp), mode, (h, gap), toggle, drop)| Case {
                room: Room {
                    capacity_j_k: c,
                    ua_w_k: ua,
                    furnace_w: f,
                    ac_w: ac,
                    ramp_s: ramp,
                    sensor_lag_s: lag,
                },
                out_mean,
                out_amp,
                mode,
                heat_sp: h,
                cool_sp: h + gap,
                toggle_every_s: toggle,
                dropout: drop.map(|(a, d)| (a, a + d)),
            },
        )
}

fn scenario(k: &Case) -> Scenario {
    let (m, a) = (k.out_mean, k.out_amp);
    let (mode, h, c, tog) = (k.mode, k.heat_sp, k.cool_sp, k.toggle_every_s);
    Scenario {
        name: "stress",
        duration_s: 2 * 86_400,
        outdoor_c: Box::new(move |t| diurnal(t, m, a)),
        start_indoor_c: 20.0,
        inputs: Box::new(move |t| {
            let on = tog.is_none_or(|p| (t / p) % 2 == 0);
            (if on { mode } else { Mode::Off }, FanMode::Auto, h, c)
        }),
        sensor_dropout: k.dropout,
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: std::env::var("PROPTEST_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(48), ..ProptestConfig::default() })]

    #[test]
    fn closed_loop_is_safe_and_holds_temperature(k in case()) {
        let cfg = Config::default();
        let r = run(&k.room, cfg, &scenario(&k));

        prop_assert!(!r.both_on_ever);
        prop_assert_eq!(r.on_during_fault_s, 0);
        if let Some(off) = r.shortest_cool_off_s { prop_assert!(off >= cfg.min_off_s, "compressor off only {off} s"); }
        if let (None, Some(on)) = (k.dropout, r.shortest_cool_on_s) { prop_assert!(on >= cfg.min_on_s, "compressor ran only {on} s"); }
        // Even a mode-flapping automation can't beat the timers: at most one start per (min_on + min_off).
        let cap = 2 * 86_400 / (cfg.min_on_s + cfg.min_off_s) + 1;
        prop_assert!(r.heat_cycles + r.cool_cycles <= cap as u32, "{} starts in 48 h (cap {cap})", r.heat_cycles + r.cool_cycles);

        // Comfort: only for steady runs whose equipment has 30% margin over the worst-hour load.
        if k.toggle_every_s.is_some() || k.dropout.is_some() { return Ok(()); }
        let (cold, hot) = (k.out_mean - k.out_amp, k.out_mean + k.out_amp);
        let heat_ok = matches!(k.mode, Mode::Heat | Mode::Auto) && k.room.furnace_w > 1.3 * k.room.ua_w_k * (k.heat_sp as f64 - cold).max(0.0);
        let cool_ok = matches!(k.mode, Mode::Cool | Mode::Auto) && k.room.ac_w > 1.3 * k.room.ua_w_k * (hot - k.cool_sp as f64).max(0.0);
        let (h, c) = thermo_core::Controller::new(cfg, 0).effective_setpoints(&thermo_core::Inputs {
            mode: k.mode, fan: FanMode::Auto, heat_setpoint_c: k.heat_sp, cool_setpoint_c: k.cool_sp, reading: None, backup_c: None });
        // Allowance = band + what sensor lag and ramp cost + the drift the house can do while the
        // min-off timer forbids a restart (physics, not controller error).
        let worst_dt = (k.heat_sp as f64 - cold).abs().max((hot - k.cool_sp as f64).abs());
        let drift = k.room.ua_w_k * worst_dt * cfg.min_off_s as f64 / k.room.capacity_j_k;
        let slop = 1.0 + (k.room.sensor_lag_s + k.room.ramp_s) / 150.0 + drift;
        for s in r.samples.iter().skip(r.samples.len() / 2) {
            if heat_ok { prop_assert!(s.indoor_c > h as f64 - slop, "too cold {:.2} vs heat sp {h} (slop {slop:.2})", s.indoor_c); }
            if cool_ok { prop_assert!(s.indoor_c < c as f64 + slop, "too hot {:.2} vs cool sp {c} (slop {slop:.2})", s.indoor_c); }
        }
    }
}
