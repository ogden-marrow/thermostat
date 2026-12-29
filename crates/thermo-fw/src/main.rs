//! ESP32-C6 firmware entry point. Pin map (docs/schematic.md): HEAT IO20, COOL IO18, FAN IO19,
//! NTC divider IO2 (ADC1_CH2), status LED IO21. Display DS1: segments a..g, dp on IO0 IO1 IO3 IO4 IO5
//! IO6 IO7 IO10 (high = on), digits 1..3 on IO11 IO22 IO23 (low = on).
//!
//! Two parts that cannot stall each other (docs/firmware.md):
//! - `control`: sensor, controller, relays, display and watchdog, on a high-priority interrupt executor.
//! - `main`: the Matter stack. If it hangs, `control` stops feeding the watchdog and the chip restarts.
//!
//! They only share [`Link`], copied inside a critical section.
#![no_std]
#![no_main]
#![recursion_limit = "256"]

extern crate alloc;

mod board;
#[cfg(feature = "sim")]
mod sim;

#[cfg(all(feature = "wifi", feature = "sim"))]
compile_error!("pick one of the features `wifi` and `sim`");
#[cfg(not(any(feature = "wifi", feature = "sim")))]
compile_error!("pick one of the features `wifi` (the board) and `sim` (QEMU)");

use core::cell::RefCell;
use core::pin::pin;

use critical_section::Mutex;
use embassy_embedded_hal::adapter::BlockingAsync;
use embassy_time::{Duration, Instant, Timer};
use esp_alloc::heap_allocator;
use esp_backtrace as _;
use esp_bootloader_esp_idf::partitions::{
    DataPartitionSubType, PARTITION_TABLE_MAX_LEN, PartitionType, read_partition_table,
};
use esp_hal::{
    flash::Flash,
    gpio::{Level, Output, OutputConfig},
    interrupt::Priority,
    ram,
    timer::timg::{MwdtStage, MwdtStageAction, TimerGroup},
};
use esp_rtos::embassy::InterruptExecutor;
use log::{info, warn};
use rs_matter_embassy::enet::net::StaticPool;
use rs_matter_embassy::matter::crypto::{Crypto, default_crypto};
use rs_matter_embassy::matter::dm::clusters::app::thermostat::{
    HandlerAdaptor, ThermostatHandler, ThermostatHooks,
};
use rs_matter_embassy::matter::dm::clusters::basic_info::BasicInfoConfig;
use rs_matter_embassy::matter::dm::clusters::desc::{self, ClusterHandler as _};
use rs_matter_embassy::matter::dm::devices::DEV_TYPE_THERMOSTAT;
use rs_matter_embassy::matter::dm::devices::test::{
    DAC_PRIVKEY, TEST_DEV_ATT, TEST_DEV_DET, TEST_PID, TEST_VID,
};
use rs_matter_embassy::matter::dm::endpoints::ROOT_ENDPOINT_ID;
use rs_matter_embassy::matter::dm::{Async, Dataver, EmptyHandler, Endpoint, Node};
use rs_matter_embassy::matter::pairing::{Spake2pVerifierPassword, Spake2pVerifierPasswordRef};
use rs_matter_embassy::matter::persist::{KvBlobStore, VENDOR_KEYS_START};
use rs_matter_embassy::matter::utils::futures::{Either, select};
use rs_matter_embassy::matter::utils::init::InitMaybeUninit;
use rs_matter_embassy::matter::{BasicCommData, DevCommData, clusters, devices};
use rs_matter_embassy::persist::SeqMapKvBlobStore;
use rs_matter_embassy::rand::{ChaCha12Rng, rand_core::SeedableRng};
use rs_matter_embassy::stack::MatterStack;
use static_cell::{ConstStaticCell, StaticCell};
use thermo_core::{Config, FanMode, Mode, Reading, Running};
use thermo_fw::control::ControlTask;
use thermo_fw::display::{self, Mux, Unit};
use thermo_fw::factory::{self, Factory};
use thermo_fw::ntc::Ntc;
use thermo_fw::status;
use thermo_matter::ThermoHooks;
use tinyrlibc as _;

use board::{BoardAdc, DisplayPins, HvacPins, Mwdt};

esp_bootloader_esp_idf::esp_app_desc!();

/// The control tick must come round at least this often or the chip resets and the outputs fall low.
const WATCHDOG_TIMEOUT: esp_hal::time::Duration = esp_hal::time::Duration::from_secs(5);
/// A reading older than this shows `---`.
const DISPLAY_STALE_S: u64 = 10;
/// Display multiplex step; 24 steps per frame = 12 ms (83 Hz).
const MUX_STEP: Duration = Duration::from_micros(500);
/// One control tick. The emulator runs the same ticks 50x faster to fit hours into minutes.
#[cfg(feature = "wifi")]
const TICK: Duration = Duration::from_secs(1);
#[cfg(feature = "sim")]
const TICK: Duration = Duration::from_millis(20);

/// Used when the `fctry` partition is blank: Matter's public test codes, no calibration.
const TEST_FACTORY: Factory = Factory {
    discriminator: 3840,
    passcode: 20202021,
    temp_offset_c: 0.0,
};

/// What the two halves tell each other.
#[derive(Clone, Copy)]
struct Link {
    // Matter -> control
    mode: Mode,
    fan: FanMode,
    heat_c: f32,
    cool_c: f32,
    paired: bool,
    /// Uptime, s, when the Matter side last ran.
    beat_s: u64,
    // control -> Matter
    temp_c: Option<f32>,
    running: Running,
}

static LINK: Mutex<RefCell<Link>> = Mutex::new(RefCell::new(Link {
    mode: Mode::Off,
    fan: FanMode::Auto,
    heat_c: 20.0,
    cool_c: 24.0,
    paired: false,
    beat_s: 0,
    temp_c: None,
    running: Running::Idle,
}));

fn link<R>(f: impl FnOnce(&mut Link) -> R) -> R {
    critical_section::with(|cs| f(&mut LINK.borrow_ref_mut(cs)))
}

#[embassy_executor::task]
async fn control(
    mut task: ControlTask<Ntc<BoardAdc>, HvacPins, Mwdt>,
    mut disp: DisplayPins,
    mut led: Output<'static>,
) {
    let unit = Unit::default();
    let mut mux = Mux::new();
    let mut now_s = 0u64;
    let start = Instant::now();
    let mut next_tick = start + TICK;
    loop {
        // The display scan runs in the gaps of the control tick. A fixed gap, not a `Ticker`: one that falls
        // behind catches up without sleeping, and at this priority that starves Matter.
        Timer::after(MUX_STEP).await;
        disp.drive(mux.step());
        let now = Instant::now();
        if now < next_tick {
            continue;
        }
        next_tick += TICK;
        now_s += 1;
        if now > next_tick + TICK {
            // Held up (flash erase, long critical section): count the lost time, don't replay it.
            let lost = (now - next_tick).as_ticks() / TICK.as_ticks();
            now_s += lost;
            next_tick += TICK * lost as u32;
        }

        let l = link(|l| *l);
        task.mode = l.mode;
        task.fan = l.fan;
        task.heat_setpoint_c = l.heat_c;
        task.cool_setpoint_c = l.cool_c;
        let _out = task.tick(now_s);
        let running = task.controller().running();
        let fresh = task
            .last_reading()
            .filter(|r: &Reading| now_s.saturating_sub(r.at_s) <= DISPLAY_STALE_S);
        let frame = display::render(fresh.map(|r| r.temp_c), unit);
        mux.show(frame);
        led.set_level(status::led(running, l.paired, now.as_millis()).into());
        link(|l| {
            l.running = running;
            l.temp_c = fresh.map(|r| r.temp_c);
        });
        #[cfg(feature = "sim")]
        sim::report(now_s, _out, running, frame);
    }
}

/// Copies between [`Link`] and the Matter hooks, and proves the Matter side is alive.
async fn bridge(hooks: &ThermoHooks, paired: impl Fn() -> bool) -> ! {
    let mut sent_temp = None::<f32>;
    let mut sent_at = Instant::MIN;
    let mut sent_running = None;
    loop {
        #[cfg(feature = "sim")]
        sim::maybe_hang();
        let now = Instant::now();
        let i = hooks.inputs();
        let paired = paired();
        let (temp, running) = link(|l| {
            l.mode = i.mode;
            l.fan = i.fan;
            l.heat_c = i.heat_setpoint_c;
            l.cool_c = i.cool_setpoint_c;
            l.paired = paired;
            l.beat_s = now.as_secs();
            (l.temp_c, l.running)
        });
        // Report a new temperature when it moved, not on every noisy sample.
        let moved = match (temp, sent_temp) {
            (Some(a), Some(b)) => {
                let d = a - b;
                !(-0.05..=0.05).contains(&d) || now - sent_at > Duration::from_secs(60)
            }
            (a, b) => a.is_some() != b.is_some(),
        };
        if moved {
            match temp {
                Some(t) => hooks.set_local_temperature(t, now.as_secs()),
                None => hooks.clear_local_temperature(),
            }
            sent_temp = temp;
            sent_at = now;
        }
        if sent_running != Some(running) {
            hooks.set_running(running);
            sent_running = Some(running);
        }
        Timer::after_millis(250).await;
    }
}

const THERMOSTAT_EP: u16 = 1;
const KEY_THERMOSTAT: u16 = VENDOR_KEYS_START + 0x20;
const KEY_BOOTS: u16 = VENDOR_KEYS_START + 0x21;

const NODE: Node<'static> = Node {
    endpoints: &[
        net::ROOT,
        Endpoint::new(
            THERMOSTAT_EP,
            devices!(DEV_TYPE_THERMOSTAT),
            clusters!(
                desc::DescHandler::CLUSTER,
                <&ThermoHooks as ThermostatHooks>::CLUSTER
            ),
        ),
    ],
};

/// Everything that differs between the radio and the emulated Ethernet.
#[cfg(feature = "wifi")]
mod net {
    use super::*;
    use rs_matter_embassy::stack::wireless::BTP_BUMP_SIZE;
    pub use rs_matter_embassy::wireless::EmbassyWifiNetwork as Network;
    pub const BUMP: usize = 22000 + BTP_BUMP_SIZE;
    pub const ROOT: Endpoint<'static> = MatterStack::<0, Network>::wifi_root_endpoint();
}
#[cfg(feature = "sim")]
mod net {
    use super::*;
    pub use rs_matter_embassy::eth::EmbassyEthNetwork as Network;
    use rs_matter_embassy::matter::root_endpoint;
    pub const BUMP: usize = 22000;
    pub const ROOT: Endpoint<'static> =
        root_endpoint!(eth, eth_diag(carrier_detect, packet_counts));
}

const HEAP_SIZE: usize = 100 * 1024;
const RECLAIMED_RAM: usize = esp_bootloader_esp_idf::RECLAIMED_MEMORY_SIZE;
static POOL: ConstStaticCell<StaticPool> = ConstStaticCell::new(StaticPool::new());
static STACK: StaticCell<MatterStack<{ net::BUMP }, net::Network>> = StaticCell::new();
static HOOKS: StaticCell<ThermoHooks> = StaticCell::new();
static EXECUTOR: StaticCell<InterruptExecutor<2>> = StaticCell::new();

#[esp_rtos::main]
async fn main(_spawner: embassy_executor::Spawner) {
    let mut p = esp_hal::init(esp_hal::Config::default());

    // Outputs first: low before anything else runs.
    let out = OutputConfig::default();
    let pins = HvacPins {
        heat: Output::new(p.GPIO20, Level::Low, out),
        cool: Output::new(p.GPIO18, Level::Low, out),
        fan: Output::new(p.GPIO19, Level::Low, out),
    };

    esp_println::logger::init_logger_from_env();
    info!("reset reason: {:?}", esp_hal::system::reset_reason());
    heap_allocator!(size: HEAP_SIZE - RECLAIMED_RAM);
    heap_allocator!(#[ram(reclaimed)] size: RECLAIMED_RAM);

    let mut wdt = TimerGroup::new(p.TIMG1).wdt;
    wdt.set_timeout(MwdtStage::Stage0, WATCHDOG_TIMEOUT);
    wdt.set_stage_action(MwdtStage::Stage0, MwdtStageAction::ResetSystem);
    wdt.enable();

    let timg0 = TimerGroup::new(p.TIMG0);
    esp_rtos::start(timg0.timer0);

    // Seed the crypto generator from the hardware's true random source, then give the ADC it borrows
    // back: the C6 has one ADC and the room sensor needs it.
    let mut seed = [0u8; 32];
    {
        let _source = esp_hal::rng::TrngSource::new(p.RNG, p.ADC1.reborrow());
        esp_hal::rng::Trng::try_new().unwrap().read(&mut seed);
    }
    let crypto = default_crypto(ChaCha12Rng::from_seed(seed), DAC_PRIVKEY);
    let mut rand = crypto.weak_rand().unwrap();

    let mut pt_buf = [0u8; PARTITION_TABLE_MAX_LEN];
    let mut flash = Flash::new(p.FLASH, Default::default()).unwrap();
    let unit = read_factory(&mut flash, &mut pt_buf).unwrap_or_else(|| {
        warn!("no factory data: using Matter's public TEST pairing code");
        TEST_FACTORY
    });

    #[cfg(feature = "wifi")]
    let adc = BoardAdc::new(p.ADC1, p.GPIO2, p.TSENS);
    #[cfg(feature = "sim")]
    let adc = BoardAdc::new(p.UART1, p.GPIO16, p.GPIO17);

    #[cfg(feature = "sim")]
    let disp = DisplayPins;
    #[cfg(feature = "wifi")]
    let disp = DisplayPins {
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
    let led = Output::new(p.GPIO21, Level::Low, out);

    // The control loop starts before Matter and does not depend on it.
    let sensor = Ntc::new(adc, unit.temp_offset_c);
    let task = ControlTask::new(sensor, pins, Mwdt(wdt), Config::default(), 0);
    EXECUTOR
        .init(InterruptExecutor::new(p.FROM_CPU_INTR2))
        .start(Priority::Priority2)
        .spawn(control(task, disp, led).unwrap());

    // Matter.
    static PASS: StaticCell<[u8; 4]> = StaticCell::new();
    let comm = DevCommData::Passcode(BasicCommData {
        password: Spake2pVerifierPassword::new_from_ref(Spake2pVerifierPasswordRef::new(
            PASS.init(unit.passcode.to_le_bytes()),
        )),
        discriminator: unit.discriminator,
    });
    static INFO: BasicInfoConfig<'static> = BasicInfoConfig {
        vendor_name: "thermostat",
        product_name: "DIY Thermostat",
        device_name: "Thermostat",
        vid: TEST_VID,
        pid: TEST_PID,
        ..TEST_DEV_DET
    };
    let stack = STACK
        .uninit()
        .init_with(MatterStack::init(&INFO, comm, &TEST_DEV_ATT));

    let mut store = settings_store(&mut flash, &mut pt_buf);
    let mut scratch = alloc::vec![0u8; 4096];
    let stored = store
        .load(KEY_BOOTS, &mut scratch)
        .ok()
        .flatten()
        .and_then(|b| b.first().copied());
    let (boots, factory_reset) = status::on_boot(stored);
    if store.store(KEY_BOOTS, &[boots], &mut scratch).is_err() {
        warn!("could not save the boot counter");
    }
    drop(scratch);

    let hooks: &'static ThermoHooks = HOOKS.init(ThermoHooks::new());
    let thermostat = ThermostatHandler::new(
        Dataver::new_rand(&mut rand),
        THERMOSTAT_EP,
        KEY_THERMOSTAT,
        hooks,
    );
    let handler = EmptyHandler
        .chain(
            |e, _| e == ROOT_ENDPOINT_ID,
            Async(MatterStack::<0, net::Network>::root_handler(
                stack.matter(),
                &(),
                &mut rand,
            )),
        )
        .chain(
            |e, c| e == THERMOSTAT_EP && c == <&ThermoHooks as ThermostatHooks>::CLUSTER.id,
            Async(HandlerAdaptor(&thermostat)),
        )
        .chain(
            |e, c| e == THERMOSTAT_EP && c == desc::DescHandler::CLUSTER.id,
            Async(desc::DescHandler::new(Dataver::new_rand(&mut rand)).adapt()),
        );

    stack.startup(&crypto, &mut store).await.unwrap();
    if factory_reset {
        warn!("{} quick power cycles: factory reset", status::RESET_BOOTS);
        stack.reset(&crypto, (NODE, &handler), store).await.unwrap();
        esp_hal::system::software_reset();
    }

    {
        let kv = stack.matter().kv(&mut store);
        #[cfg(feature = "wifi")]
        let mut matter = pin!(stack.run_wifi(
            rs_matter_embassy::wireless::EmbassyWifi::new(
                rs_matter_embassy::wireless::esp::EspWifiRadio::new(p.WIFI, p.BT),
                POOL.take(),
                rand,
                true, // random BLE address
                stack,
            ),
            &crypto,
            (NODE, &handler),
            &kv,
            (),
        ));
        #[cfg(feature = "sim")]
        let mut matter = pin!(stack.run_eth(
            rs_matter_embassy::eth::EmbassyEthernet::new(
                rs_matter_embassy::enet::EnetLegacyDriver::new(sim::OpenEth::new()),
                POOL.take(),
                rand,
                stack,
            ),
            &crypto,
            (NODE, &handler),
            &kv,
            (),
        ));
        let mut side = pin!(async {
            let settle = async {
                Timer::after_secs(status::QUICK_BOOT_S).await;
                use rs_matter_embassy::matter::persist::KvBlobStoreAccess;
                let saved = kv.access(|s, buf| s.store(KEY_BOOTS, &[0], buf));
                if saved.is_err() {
                    warn!("could not clear the boot counter");
                }
                core::future::pending::<()>().await
            };
            select(
                pin!(bridge(hooks, || stack.matter().has_fabrics())),
                pin!(settle),
            )
            .await;
        });
        if let Either::First(r) = select(&mut matter, &mut side).await {
            log::error!("Matter stopped: {r:?}; restarting");
        }
    }
    Timer::after_secs(1).await;
    esp_hal::system::software_reset()
}

fn read_factory(flash: &mut Flash<'static, esp_hal::Blocking>, buf: &mut [u8]) -> Option<Factory> {
    let pt = read_partition_table(flash, buf).ok()?;
    let part = pt.iter().find(|p| p.label_as_str() == "fctry")?;
    let mut words = [0u32; factory::MAX_LEN / 4];
    flash.read(part.offset(), &mut words).ok()?;
    let mut raw = [0u8; factory::MAX_LEN];
    for (b, w) in raw.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *b = w.to_le_bytes();
    }
    factory::parse(&raw)
}

/// Pairing, Wi-Fi credentials and thermostat settings live in the `nvs` partition.
fn settings_store<'a>(
    flash: &'a mut Flash<'static, esp_hal::Blocking>,
    buf: &'a mut [u8],
) -> impl KvBlobStore + 'a {
    let pt = read_partition_table(flash, buf).unwrap();
    let nvs = pt
        .find_partition(PartitionType::Data(DataPartitionSubType::Nvs))
        .unwrap()
        .expect("no nvs partition: flash with crates/thermo-fw/partitions.csv");
    let len = nvs.len();
    let region = nvs.as_flash_region(flash).unwrap();
    SeqMapKvBlobStore::new(BlockingAsync::new(region), 0..len)
}
