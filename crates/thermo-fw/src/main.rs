//! ESP32-C6 firmware entry point. Pin map (docs/schematic.md): HEAT IO20, COOL IO18, FAN IO19,
//! NTC divider IO2 (ADC1_CH2), status LED IO21, BOOT IO9 (unused for now).
#![no_std]
#![no_main]

use embassy_time::{Duration, Instant, Timer};
use esp_backtrace as _;
use esp_hal::{
    Blocking,
    analog::adc::{Adc, AdcCalCurve, AdcConfig, AdcPin, Attenuation},
    gpio::{Level, Output, OutputConfig},
    peripherals::{ADC1, GPIO2},
    timer::timg::{MwdtStage, MwdtStageAction, TimerGroup, Wdt},
};
use thermo_core::{Config, Outputs};
use thermo_fw::{
    control::{ControlTask, Pins, Watchdog},
    ntc::{AdcMv, Ntc},
};

esp_bootloader_esp_idf::esp_app_desc!();

/// The loop ticks every second; if it misses this long the chip resets and the outputs fall low.
const WATCHDOG_TIMEOUT: esp_hal::time::Duration = esp_hal::time::Duration::from_secs(5);

struct HvacPins {
    heat: Output<'static>,
    cool: Output<'static>,
    fan: Output<'static>,
}
impl Pins for HvacPins {
    fn set(&mut self, o: Outputs) {
        self.heat.set_level(o.w1.into());
        self.cool.set_level(o.y1.into());
        self.fan.set_level(o.g.into());
    }
}

struct NtcAdc {
    adc: Adc<'static, ADC1<'static>, Blocking>,
    pin: AdcPin<GPIO2<'static>, ADC1<'static>, AdcCalCurve<ADC1<'static>>>,
}
impl AdcMv for NtcAdc {
    fn read_mv(&mut self) -> Option<u16> {
        loop {
            match self.adc.read_oneshot(&mut self.pin) {
                Ok(mv) => return Some(mv),
                Err(nb::Error::WouldBlock) => {}
                Err(nb::Error::Other(_)) => return None,
            }
        }
    }
}

struct Mwdt(Wdt<esp_hal::peripherals::TIMG1<'static>>);
impl Watchdog for Mwdt {
    fn feed(&mut self) {
        self.0.feed();
    }
}

#[esp_rtos::main]
async fn main(_spawner: embassy_executor::Spawner) {
    let p = esp_hal::init(esp_hal::Config::default());

    // Outputs first: low before anything else runs.
    let out = OutputConfig::default();
    let pins = HvacPins {
        heat: Output::new(p.GPIO20, Level::Low, out),
        cool: Output::new(p.GPIO18, Level::Low, out),
        fan: Output::new(p.GPIO19, Level::Low, out),
    };

    let timg0 = TimerGroup::new(p.TIMG0);
    esp_rtos::start(timg0.timer0);

    let mut wdt = TimerGroup::new(p.TIMG1).wdt;
    wdt.set_timeout(MwdtStage::Stage0, WATCHDOG_TIMEOUT);
    wdt.set_stage_action(MwdtStage::Stage0, MwdtStageAction::ResetSystem);
    wdt.enable();

    let mut adc_cfg = AdcConfig::new();
    let pin = adc_cfg
        .enable_pin_with_cal::<_, AdcCalCurve<ADC1>>(p.GPIO2, Attenuation::_11dB)
        .unwrap();
    let adc = Adc::new(p.ADC1, adc_cfg).unwrap();
    let sensor = Ntc::new(NtcAdc { adc, pin });

    let mut task = ControlTask::new(sensor, pins, Mwdt(wdt), Config::default(), 0);
    loop {
        Timer::after(Duration::from_secs(1)).await;
        task.tick(Instant::now().as_secs());
    }
}
