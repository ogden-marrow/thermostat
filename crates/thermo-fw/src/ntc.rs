//! Room temperature from the 10k NTC divider on an ADC pin. The conversion lives in
//! [`thermo_core::ntc`]; this module oversamples the ADC and applies the fault rules (#91).
//!
//! Freeze guard: none. A faulted sensor reads as `None`, which turns every output off, heat
//! included, the same as before the NTC (#91). An open or shorted NTC therefore stops heating;
//! a backup from the ESP32-C6's internal temperature sensor would need its own issue.

use thermo_core::ntc::{self, Fault};

/// One calibrated ADC sample of the divider node, in mV. `None` if the read failed.
pub trait AdcMv {
    fn read_mv(&mut self) -> Option<u16>;
    /// The MCU's die temperature, °C, for the freeze guard.
    fn die_c(&mut self) -> Option<f32> {
        None
    }
}

/// Samples averaged per reading.
pub const OVERSAMPLE: u32 = 16;
/// Divider supply, mV.
pub const VDD_MV: f32 = 3300.0;
/// An oversampled sum that never changes for this long means a frozen ADC or pin (#91).
pub const STUCK_AFTER_S: u64 = 600;
/// A reading outside this range is a fault, not a temperature (#91).
pub const MIN_C: f32 = -40.0;
pub const MAX_C: f32 = 85.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Adc,
    Ntc(Fault),
}

pub struct Ntc<A> {
    adc: A,
    last_sum: Option<u32>,
    /// When `last_sum` last took a new value.
    changed_at_s: u64,
    /// Calibration added to every reading, °C (factory data).
    offset_c: f32,
}

impl<A: AdcMv> Ntc<A> {
    pub fn new(adc: A, offset_c: f32) -> Self {
        Self {
            adc,
            last_sum: None,
            changed_at_s: 0,
            offset_c,
        }
    }

    /// Sum of [`OVERSAMPLE`] samples, mV.
    fn sample_sum(&mut self) -> Result<u32, Error> {
        (0..OVERSAMPLE).try_fold(0u32, |s, _| {
            self.adc
                .read_mv()
                .map(|v| s + u32::from(v))
                .ok_or(Error::Adc)
        })
    }

    /// Temperature of one oversampled reading, without the stuck check.
    pub fn read(&mut self) -> Result<f32, Error> {
        let sum = self.sample_sum()?;
        to_c(sum)
    }
}

fn to_c(sum: u32) -> Result<f32, Error> {
    ntc::divider_to_c(sum as f32 / OVERSAMPLE as f32, VDD_MV).map_err(Error::Ntc)
}

impl<A: AdcMv> crate::control::Sensor for Ntc<A> {
    /// `None` means no usable reading: a failed ADC read, an open or shorted NTC, an oversampled
    /// sum unchanged for 10 min, or a value outside -40..85 °C.
    fn read_c(&mut self, now_s: u64) -> Option<f32> {
        let sum = self.sample_sum().ok()?;
        if self.last_sum != Some(sum) {
            self.last_sum = Some(sum);
            self.changed_at_s = now_s;
        }
        let t = to_c(sum).ok()?;
        if now_s.saturating_sub(self.changed_at_s) >= STUCK_AFTER_S || !(MIN_C..=MAX_C).contains(&t)
        {
            return None;
        }
        Some(t + self.offset_c)
    }

    fn backup_c(&mut self) -> Option<f32> {
        self.adc.die_c()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::Sensor;

    /// Returns `mv` every sample, or fails when `None`.
    struct Fake {
        mv: Option<u16>,
        reads: u32,
    }
    impl AdcMv for Fake {
        fn read_mv(&mut self) -> Option<u16> {
            self.reads += 1;
            self.mv
        }
    }
    fn ntc(mv: Option<u16>) -> Ntc<Fake> {
        Ntc::new(Fake { mv, reads: 0 }, 0.0)
    }

    #[test]
    fn midpoint_reads_25c_and_oversamples() {
        let mut s = ntc(Some(1650));
        assert!((s.read_c(0).unwrap() - 25.0).abs() < 0.01);
        assert_eq!(s.adc.reads, OVERSAMPLE);
    }

    #[test]
    fn offset_is_applied() {
        let mut s = Ntc::new(
            Fake {
                mv: Some(1650),
                reads: 0,
            },
            -1.5,
        );
        assert!((s.read_c(0).unwrap() - 23.5).abs() < 0.01);
    }

    #[test]
    fn warmer_reads_lower_voltage() {
        let cold = ntc(Some(2000)).read().unwrap();
        let warm = ntc(Some(1300)).read().unwrap();
        assert!(warm > cold);
    }

    #[test]
    fn adc_failure_is_none() {
        assert_eq!(ntc(None).read(), Err(Error::Adc));
        assert_eq!(ntc(None).read_c(0), None);
    }

    #[test]
    fn open_and_short_are_faults() {
        assert_eq!(ntc(Some(3300)).read(), Err(Error::Ntc(Fault::Open)));
        assert_eq!(ntc(Some(0)).read(), Err(Error::Ntc(Fault::Short)));
        assert_eq!(ntc(Some(3300)).read_c(0), None);
        assert_eq!(ntc(Some(0)).read_c(0), None);
    }

    #[test]
    fn out_of_range_is_none() {
        // ~95 °C: past MAX_C but not yet a short.
        assert_eq!(ntc(Some(250)).read_c(0), None);
        // ~-45 °C: past MIN_C but not yet open.
        assert_eq!(ntc(Some(3220)).read_c(0), None);
    }

    #[test]
    fn stuck_for_10_min_is_none_until_it_moves() {
        let mut s = ntc(Some(1650));
        assert!(s.read_c(0).is_some());
        assert!(s.read_c(STUCK_AFTER_S - 1).is_some());
        assert_eq!(s.read_c(STUCK_AFTER_S), None);
        s.adc.mv = Some(1651);
        assert!(s.read_c(STUCK_AFTER_S + 1).is_some());
    }
}
