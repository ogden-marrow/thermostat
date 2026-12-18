//! 10k NTC thermistor in a divider: pure conversion from divider voltage to °C.
//!
//! Circuit (docs/schematic.md): VDD → fixed resistor [`R_FIXED`] → node → NTC → GND, node into an
//! ADC pin. The NTC sits at the bottom, so the node voltage falls as it warms. An open NTC pulls
//! the node to VDD and a shorted one to GND; both are reported as faults, never as temperatures.

/// Fixed (top) divider resistor, ohms.
pub const R_FIXED: f32 = 10_000.0;
/// NTC resistance at [`T0_C`], ohms.
pub const R0: f32 = 10_000.0;
pub const T0_C: f32 = 25.0;
/// Beta (B25/50) of the thermistor, kelvin.
pub const BETA: f32 = 3950.0;
/// Above this the NTC (or its trace) is open: far colder than -40 °C (~336 kΩ).
pub const R_OPEN: f32 = 500_000.0;
/// Below this the NTC is shorted: far hotter than 85 °C (~1.1 kΩ).
pub const R_SHORT: f32 = 200.0;

const KELVIN: f32 = 273.15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// Node at or near VDD: NTC missing or a broken trace.
    Open,
    /// Node at or near GND: NTC shorted.
    Short,
}

/// NTC resistance from the node voltage, both in the same unit as `vdd`.
pub fn resistance(v: f32, vdd: f32) -> Result<f32, Fault> {
    if !v.is_finite() || v >= vdd {
        return Err(Fault::Open);
    }
    if v <= 0.0 {
        return Err(Fault::Short);
    }
    let r = R_FIXED * v / (vdd - v);
    if r >= R_OPEN {
        Err(Fault::Open)
    } else if r <= R_SHORT {
        Err(Fault::Short)
    } else {
        Ok(r)
    }
}

/// Beta equation (one-term Steinhart–Hart): 1/T = 1/T0 + ln(R/R0)/B.
pub fn resistance_to_c(r: f32) -> f32 {
    1.0 / (1.0 / (T0_C + KELVIN) + libm::logf(r / R0) / BETA) - KELVIN
}

/// Temperature in °C from the node voltage (any unit, e.g. mV, shared with `vdd`).
pub fn divider_to_c(v: f32, vdd: f32) -> Result<f32, Fault> {
    resistance(v, vdd).map(resistance_to_c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midpoint_is_25c() {
        assert!((divider_to_c(1650.0, 3300.0).unwrap() - 25.0).abs() < 1e-3);
    }

    #[test]
    fn known_points() {
        // Beta 3950: ~33.6 kΩ at 0 °C, ~3.6 kΩ at 50 °C.
        assert!((resistance_to_c(33_620.0) - 0.0).abs() < 0.3);
        assert!((resistance_to_c(3_588.0) - 50.0).abs() < 0.3);
    }

    #[test]
    fn rails_are_faults() {
        assert_eq!(divider_to_c(3300.0, 3300.0), Err(Fault::Open));
        assert_eq!(divider_to_c(3295.0, 3300.0), Err(Fault::Open));
        assert_eq!(divider_to_c(0.0, 3300.0), Err(Fault::Short));
        assert_eq!(divider_to_c(50.0, 3300.0), Err(Fault::Short));
        assert_eq!(divider_to_c(f32::NAN, 3300.0), Err(Fault::Open));
    }
}
