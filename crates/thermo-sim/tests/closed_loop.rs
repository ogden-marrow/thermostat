//! Closed-loop acceptance: every scenario tracks its setpoint and never violates a safety rule.

use thermo_core::Config;
use thermo_sim::{Room, run, scenarios};

fn settled(r: &thermo_sim::Report) -> (f64, f64) {
    r.samples
        .iter()
        .skip(r.samples.len() / 4)
        .map(|s| s.indoor_c)
        .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)))
}

#[test]
fn all_scenarios_safe() {
    let cfg = Config::default();
    for sc in scenarios() {
        let r = run(&Room::default(), cfg, &sc);
        assert!(!r.both_on_ever, "{}: heat and cool together", sc.name);
        assert_eq!(
            r.on_during_fault_s, 0,
            "{}: output on during sensor fault",
            sc.name
        );
        if let Some(off) = r.shortest_cool_off_s {
            assert!(
                off >= cfg.min_off_cool_s,
                "{}: compressor short-cycled ({off} s off)",
                sc.name
            );
        }
    }
}

#[test]
fn tracks_setpoints() {
    let cfg = Config::default();
    let by = |n: &str| scenarios().into_iter().find(|s| s.name == n).unwrap();
    // Heat at 20.5: hold within the band plus overshoot from lag and furnace ramp.
    let (lo, hi) = settled(&run(&Room::default(), cfg, &by("winter-heat")));
    assert!(lo > 19.5 && hi < 21.8, "winter {lo:.2}..{hi:.2}");
    let (lo, hi) = settled(&run(&Room::default(), cfg, &by("summer-cool")));
    assert!(lo > 22.3 && hi < 24.5, "summer {lo:.2}..{hi:.2}");
    let (lo, hi) = settled(&run(&Room::default(), cfg, &by("spring-auto")));
    assert!(lo > 19.0 && hi < 24.8, "auto {lo:.2}..{hi:.2}");
}

#[test]
fn reasonable_cycle_rate() {
    let r = run(&Room::default(), Config::default(), &scenarios()[0]);
    // Under ~3 heat cycles per hour across a cold day.
    assert!(r.heat_cycles <= 72, "{} cycles/day", r.heat_cycles);
}
