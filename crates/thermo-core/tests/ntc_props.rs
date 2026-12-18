//! Property tests for the NTC conversion: monotonic, in range, and rails always faults.

use proptest::prelude::*;
use thermo_core::ntc::*;

const VDD: f32 = 3300.0;

proptest! {
    /// Lower node voltage means a lower NTC resistance means a warmer reading.
    #[test]
    fn monotonic(a in 0.0f32..VDD, b in 0.0f32..VDD) {
        let (lo, hi) = if a < b { (a, b) } else { (b, a) };
        if let (Ok(t_lo), Ok(t_hi)) = (divider_to_c(lo, VDD), divider_to_c(hi, VDD)) {
            prop_assert!(t_lo >= t_hi, "{lo} mV → {t_lo} °C, {hi} mV → {t_hi} °C");
        }
    }

    /// Every accepted voltage maps to a finite temperature inside what the fault limits allow.
    #[test]
    fn range(v in any::<f32>(), vdd in 1000.0f32..4000.0) {
        if let Ok(t) = divider_to_c(v, vdd) {
            prop_assert!(t.is_finite());
            prop_assert!(t >= resistance_to_c(R_OPEN) && t <= resistance_to_c(R_SHORT));
        }
    }

    /// Near either rail is always a fault, the right one.
    #[test]
    fn open_and_short(frac in 0.0f32..0.019) {
        prop_assert_eq!(divider_to_c(VDD * frac, VDD), Err(Fault::Short));
        prop_assert_eq!(divider_to_c(VDD * (1.0 - frac), VDD), Err(Fault::Open));
    }

    /// The room range the thermostat cares about converts without a fault and round-trips.
    #[test]
    fn room_round_trip(t in -40.0f32..85.0) {
        let r = R0 * libm::expf(BETA * (1.0 / (t + 273.15) - 1.0 / (T0_C + 273.15)));
        let v = VDD * r / (R_FIXED + r);
        let back = divider_to_c(v, VDD).unwrap();
        prop_assert!((back - t).abs() < 0.05, "{t} → {back}");
    }
}
