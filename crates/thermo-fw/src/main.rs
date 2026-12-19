//! ESP32-C6 firmware entry point. Pin map (docs/schematic.md): HEAT IO20, COOL IO18, FAN IO19,
//! NTC divider IO2 (ADC1_CH2), status LED IO21, BOOT IO9 (unused for now).
//! Display DS1: segments a..g, dp on IO0 IO1 IO3 IO4 IO5 IO6 IO7 IO10 (high = on), digits 1..3 on
//! IO11 IO22 IO23 (low = on).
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
    display::{self, DIGITS, Drive, Mux, Unit},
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

/// A reading older than this shows `---`.
const DISPLAY_STALE_S: u64 = 10;
/// Display multiplex step; 24 steps per frame = 12 ms (83 Hz).
const MUX_STEP: Duration = Duration::from_micros(500);

struct DisplayPins {
    seg: [Output<'static>; 8],
    dig: [Output<'static>; DIGITS],
}
impl DisplayPins {
    fn drive(&mut self, d: Drive) {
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

    let mut disp = DisplayPins {
        seg: [
            Output::new(p.GPIO0, Level::Low, out),
            Output::new(p.GPIO1, Level::Low, out),
            Output::new(p.GPIO3, Level::Low, out),
            Output::new(p.GPIO4, Level::Low, out),
            Output::new(p.GPIO5, Level::Low, out),
            Output::new(p.GPIO6, Level::Low, out),
            Output::new(p.GPIO7, Level::Low, out),
            Output::new(p.GPIO10, Level::Low, out),
        ],
        dig: [
            Output::new(p.GPIO11, Level::High, out),
            Output::new(p.GPIO22, Level::High, out),
            Output::new(p.GPIO23, Level::High, out),
        ],
    };
    let mut mux = Mux::new();
    let unit = Unit::default(); // Matter (#26) will make this a user setting

    let mut task = ControlTask::new(sensor, pins, Mwdt(wdt), Config::default(), 0);
    let mut next_tick = Instant::now() + Duration::from_secs(1);
    loop {
        // the display scan runs in the gaps of the 1 s control tick
        Timer::after(MUX_STEP).await;
        disp.drive(mux.step());
        let now = Instant::now();
        if now >= next_tick {
            next_tick += Duration::from_secs(1);
            let now_s = now.as_secs();
            task.tick(now_s);
            let fresh = task
                .last_reading()
                .filter(|r| now_s.saturating_sub(r.at_s) <= DISPLAY_STALE_S);
            mux.show(display::render(fresh.map(|r| r.temp_c), unit));
        }
    }
}
