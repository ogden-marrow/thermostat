//! The pins and peripherals behind the hardware-independent traits.

use embassy_time::Instant;
use esp_hal::gpio::Output;
use esp_hal::peripherals::TIMG1;
use esp_hal::timer::timg::Wdt;
use thermo_core::Outputs;
use thermo_fw::control::{Pins, Watchdog};
#[cfg(feature = "wifi")]
use thermo_fw::display::{DIGITS, Drive};
use thermo_fw::status;

#[cfg(feature = "sim")]
pub use crate::sim::{DisplayPins, SimAdc as BoardAdc};

pub struct HvacPins {
    pub heat: Output<'static>,
    pub cool: Output<'static>,
    pub fan: Output<'static>,
}
impl Pins for HvacPins {
    fn set(&mut self, o: Outputs) {
        self.heat.set_level(o.w1.into());
        self.cool.set_level(o.y1.into());
        self.fan.set_level(o.g.into());
    }
}

#[cfg(feature = "wifi")]
pub struct DisplayPins {
    pub seg: [Output<'static>; 8],
    pub dig: [Output<'static>; DIGITS],
}
#[cfg(feature = "wifi")]
impl DisplayPins {
    pub fn drive(&mut self, d: Drive) {
        for dig in &mut self.dig {
            dig.set_high(); // all digits off before the segments change: no ghosting
        }
        for (i, s) in self.seg.iter_mut().enumerate() {
            s.set_level((d.segments & (1 << i) != 0).into());
        }
        if let Some(i) = d.digit {
            self.dig[i].set_low();
        }
    }
}

/// Feeds the hardware watchdog only while the Matter side is alive too.
pub struct Mwdt(pub Wdt<TIMG1<'static>>);
impl Watchdog for Mwdt {
    fn feed(&mut self) {
        if status::matter_alive(Instant::now().as_secs(), crate::link(|l| l.beat_s)) {
            self.0.feed();
        }
    }
}

#[cfg(feature = "wifi")]
pub use adc::BoardAdc;
#[cfg(feature = "wifi")]
mod adc {
    use esp_hal::Blocking;
    use esp_hal::analog::adc::{Adc, AdcCalCurve, AdcConfig, AdcPin, Attenuation};
    use esp_hal::peripherals::{ADC1, GPIO2, TSENS};
    use esp_hal::tsens::{Config, TemperatureSensor};
    use thermo_fw::ntc::AdcMv;

    /// The room NTC on IO2, and the die temperature for the freeze guard.
    pub struct BoardAdc {
        adc: Adc<'static, ADC1<'static>, Blocking>,
        pin: AdcPin<GPIO2<'static>, ADC1<'static>, AdcCalCurve<ADC1<'static>>>,
        die: Option<TemperatureSensor<'static>>,
    }

    impl BoardAdc {
        pub fn new(adc: ADC1<'static>, pin: GPIO2<'static>, tsens: TSENS<'static>) -> Self {
            let mut cfg = AdcConfig::new();
            let pin = cfg
                .enable_pin_with_cal::<_, AdcCalCurve<ADC1>>(pin, Attenuation::_11dB)
                .unwrap();
            Self {
                adc: Adc::new(adc, cfg).unwrap(),
                pin,
                die: TemperatureSensor::new(tsens, Config::default()).ok(),
            }
        }
    }

    impl AdcMv for BoardAdc {
        fn read_mv(&mut self) -> Option<u16> {
            // A conversion takes ~25 us; a converter that never finishes is a fault, not a hang.
            for _ in 0..100_000 {
                match self.adc.read_oneshot(&mut self.pin) {
                    Ok(mv) => return Some(mv),
                    Err(nb::Error::WouldBlock) => {}
                    Err(nb::Error::Other(_)) => return None,
                }
            }
            None
        }

        fn die_c(&mut self) -> Option<f32> {
            self.die.as_mut()?.get_temperature().to_celsius()
        }
    }
}
