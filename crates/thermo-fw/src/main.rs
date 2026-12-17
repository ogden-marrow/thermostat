//! ESP32-C6 firmware entry point. Pin map (docs/schematic.md): HEAT IO18, COOL IO19, FAN IO20,
//! AHT20 SDA IO22 / SCL IO23, status LED IO21, BOOT IO9 (unused for now).
#![no_std]
#![no_main]

use embassy_time::{Duration, Instant, Timer};
use esp_backtrace as _;
use esp_hal::{
    gpio::{Level, Output, OutputConfig},
    i2c::master::{Config as I2cConfig, I2c},
    time::Rate,
    timer::timg::{MwdtStage, MwdtStageAction, TimerGroup, Wdt},
};
use thermo_core::{Config, Outputs};
use thermo_fw::{
    aht20::Aht20,
    control::{ControlTask, Pins, Watchdog},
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
        heat: Output::new(p.GPIO18, Level::Low, out),
        cool: Output::new(p.GPIO19, Level::Low, out),
        fan: Output::new(p.GPIO20, Level::Low, out),
    };

    let timg0 = TimerGroup::new(p.TIMG0);
    esp_rtos::start(timg0.timer0);

    let mut wdt = TimerGroup::new(p.TIMG1).wdt;
    wdt.set_timeout(MwdtStage::Stage0, WATCHDOG_TIMEOUT);
    wdt.set_stage_action(MwdtStage::Stage0, MwdtStageAction::ResetSystem);
    wdt.enable();

    let i2c = I2c::new(
        p.I2C0,
        I2cConfig::default().with_frequency(Rate::from_khz(100)),
    )
    .unwrap()
    .with_sda(p.GPIO22)
    .with_scl(p.GPIO23);
    let mut sensor = Aht20::new(i2c);
    Timer::after(Duration::from_millis(100)).await; // AHT20 power-up
    let _ = sensor.init();

    let mut task = ControlTask::new(sensor, pins, Mwdt(wdt), Config::default(), 0);
    loop {
        Timer::after(Duration::from_secs(1)).await;
        task.tick(Instant::now().as_secs());
    }
}
