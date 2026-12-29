//! Property tests: random user input, random sensor behaviour, check the safety rules every tick.

use proptest::prelude::*;
use thermo_core::*;

#[derive(Clone, Debug)]
struct Tick {
    dt: u64,
    mode: Mode,
    fan: FanMode,
    heat: f32,
    cool: f32,
    temp: Option<f32>,
    reading_age: u64,
    backup: Option<f32>,
}

fn mode() -> impl Strategy<Value = Mode> {
    prop_oneof![
        Just(Mode::Off),
        Just(Mode::Heat),
        Just(Mode::Cool),
        Just(Mode::Auto),
        Just(Mode::FanOnly)
    ]
}

fn tick() -> impl Strategy<Value = Tick> {
    (
        1u64..90,
        mode(),
        prop_oneof![Just(FanMode::Auto), Just(FanMode::On)],
        -10.0f32..45.0,
        -10.0f32..45.0,
        prop::option::weighted(0.95, prop_oneof![9 => 5.0f32..40.0, 1 => Just(f32::NAN)]),
        prop_oneof![9 => 0u64..60, 1 => 0u64..400],
        prop::option::weighted(0.9, 10.0f32..40.0),
    )
        .prop_map(
            |(dt, mode, fan, heat, cool, temp, reading_age, backup)| Tick {
                dt,
                mode,
                fan,
                heat,
                cool,
                temp,
                reading_age,
                backup,
            },
        )
}

proptest! {
    #![proptest_config(ProptestConfig { cases: std::env::var("PROPTEST_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(2000), ..ProptestConfig::default() })]

    #[test]
    fn safety_rules_hold(ticks in prop::collection::vec(tick(), 1..400), dead_from in prop_oneof![Just(usize::MAX), 0usize..200]) {
        let cfg = Config::default();
        let mut c = Controller::new(cfg, 0);
        let mut now = 0u64;
        let mut prev = Outputs::default();
        let mut y_on_at: Option<u64> = None;
        let mut y_off_at = 0u64; // power-up counts as off
        let mut w_off_at = 0u64;
        let mut w_on_at = 0u64;
        let mut dead_since: Option<u64> = None;
        for (n, t) in ticks.into_iter().enumerate() {
            now += t.dt;
            // From `dead_from` on the sensor never comes back: exercises the freeze guard.
            let reading = t.temp.filter(|_| n < dead_from).map(|temp_c| Reading { temp_c, at_s: now.saturating_sub(t.reading_age) });
            let inp = Inputs { mode: t.mode, fan: t.fan, heat_setpoint_c: t.heat, cool_setpoint_c: t.cool, reading, backup_c: t.backup };
            let o = c.step(&inp, now);

            prop_assert!(!(o.w1 && o.y1), "heat and cool together");
            prop_assert!(!(prev.w1 && o.y1) && !(prev.y1 && o.w1), "heat<->cool without passing idle");

            let usable = matches!(reading, Some(r) if r.temp_c.is_finite() && now - r.at_s <= cfg.stale_after_s);
            if !usable {
                let since = *dead_since.get_or_insert(now);
                prop_assert!(!o.y1 && !o.g, "cooling or fan without a usable reading");
                if o.w1 {
                    prop_assert_eq!(c.running(), Running::FreezeGuard);
                    prop_assert!(now - since >= cfg.guard_after_s, "guard heat too early");
                    prop_assert!(t.backup.is_some_and(|b| b < cfg.guard_max_backup_c), "guard heat while warm");
                    prop_assert!(matches!(t.mode, Mode::Heat | Mode::Auto), "guard heat not wanted");
                    prop_assert!((now - since - cfg.guard_after_s) % cfg.guard_period_s < cfg.guard_on_s);
                } else {
                    prop_assert_eq!(c.running(), Running::SensorFault);
                }
            } else {
                dead_since = None;
            }
            // A call may outlive its mode only until its minimum on-time.
            if o.y1 && !matches!(t.mode, Mode::Cool | Mode::Auto) { prop_assert!(now - y_on_at.unwrap_or(now) < cfg.min_on_s); }
            if o.w1 && !matches!(t.mode, Mode::Heat | Mode::Auto) { prop_assert!(now - w_on_at < cfg.min_on_s); }
            if o.y1 { prop_assert!(o.g, "compressor without fan"); }

            if o.y1 && !prev.y1 {
                prop_assert!(now - y_off_at >= cfg.min_off_s, "compressor restarted after {} s off", now - y_off_at);
                y_on_at = Some(now);
            }
            if !o.y1 && prev.y1 {
                let ran = now - y_on_at.unwrap();
                prop_assert!(ran >= cfg.min_on_s || !usable, "compressor stopped after {} s", ran);
                y_off_at = now;
            }
            if o.w1 && !prev.w1 { prop_assert!(now - w_off_at >= cfg.min_off_s); w_on_at = now; }
            if !o.w1 && prev.w1 {
                prop_assert!(now - w_on_at >= cfg.min_on_s || !usable, "furnace stopped after {} s", now - w_on_at);
                w_off_at = now;
            }

            let (h, k) = c.effective_setpoints(&inp);
            prop_assert!(h >= cfg.min_setpoint_c && k <= cfg.max_setpoint_c);
            if t.mode == Mode::Auto { prop_assert!(k - h >= cfg.auto_gap_c - 1e-4); }
            prev = o;
        }
    }
}
