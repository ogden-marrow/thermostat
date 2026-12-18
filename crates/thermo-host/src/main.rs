//! `thermo-host`: run the simulated thermostat as a Matter node on this machine.
//!
//! ```text
//! thermo-host [--passcode N] [--discriminator N] [--indoor C] [--outdoor C] [--store DIR]
//! ```

use core::pin::pin;
use std::time::{Duration, Instant};

use rand::SeedableRng;
use rand::rngs::StdRng;
use rs_matter::clusters::basic_info::BasicInfoConfig;
use rs_matter::crypto::{Crypto, default_crypto};
use rs_matter::dm::devices::test::{DAC_PRIVKEY, TEST_DEV_ATT, TEST_PID, TEST_VID};
use rs_matter::dm::endpoints::ROOT_ENDPOINT_ID;
use rs_matter::dm::networks::SysNetifs;
use rs_matter::dm::networks::eth::EthNetwork;
use rs_matter::dm::{Async, EmptyHandler};
use rs_matter::error::Error;
use rs_matter::pairing::Spake2pVerifierPassword;
use rs_matter::persist::DirKvBlobStore;
use rs_matter::stack::MatterStack;
use rs_matter::stack::eth::PreexistingEthernet;
use rs_matter::stack::net::std::StdNetStack;
use rs_matter::transport::network::mdns::builtin::BuiltinMdns;
use rs_matter::utils::init::InitMaybeUninit;
use rs_matter::{BasicCommData, DevCommData};
use static_cell::StaticCell;
use thermo_host::{House, data_model, thermostat_handler};
use thermo_matter::ThermoHooks;

const BUMP_SIZE: usize = 32 * 1024;
static STACK: StaticCell<MatterStack<BUMP_SIZE, EthNetwork>> = StaticCell::new();

fn arg<T: std::str::FromStr>(name: &str, default: T) -> T {
    let mut it = std::env::args();
    while let Some(a) = it.next() {
        if a == name {
            return it
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or_else(|| panic!("{name} needs a valid value"));
        }
    }
    default
}

fn main() -> Result<(), Error> {
    env_logger::init_from_env(env_logger::Env::default().filter_or("RUST_LOG", "info"));

    let passcode: u32 = arg("--passcode", 20202021);
    let discriminator: u16 = arg("--discriminator", 3840);
    let indoor: f64 = arg("--indoor", 20.0);
    let outdoor: f64 = arg("--outdoor", 5.0);
    let store_dir: String = arg("--store", String::new());

    let onboarding = thermo_label::Onboarding::new(TEST_VID, TEST_PID, passcode, discriminator)
        .unwrap_or_else(|e| panic!("bad onboarding data: {e:?}"));
    println!("Manual pairing code: {}", onboarding.manual_code(false));
    println!("QR payload:          {}", onboarding.qr_payload());

    let pass_bytes: &'static [u8; 4] = Box::leak(Box::new(passcode.to_le_bytes()));
    let comm = DevCommData::Passcode(BasicCommData {
        password: Spake2pVerifierPassword::new_from_ref(
            rs_matter::pairing::Spake2pVerifierPasswordRef::new(pass_bytes),
        ),
        discriminator,
    });
    let info: &'static BasicInfoConfig = Box::leak(Box::new(BasicInfoConfig {
        vendor_name: "thermostat",
        product_name: "DIY Thermostat (host sim)",
        device_name: "Thermostat",
        vid: TEST_VID,
        pid: TEST_PID,
        ..rs_matter::dm::devices::test::TEST_DEV_DET
    }));

    let stack = STACK
        .uninit()
        .init_with(MatterStack::init(info, comm, &TEST_DEV_ATT));

    let mut store = if store_dir.is_empty() {
        DirKvBlobStore::new_default()
    } else {
        DirKvBlobStore::new(store_dir.into())
    };
    let crypto = default_crypto(StdRng::from_rng(&mut rand::rng()), DAC_PRIVKEY);
    let rand = crypto.rand()?;

    futures_lite::future::block_on(stack.startup(&crypto, &mut store))?;
    let kv = stack.kv(store);

    let hooks = ThermoHooks::new();
    let handler = thermostat_handler(rand, &hooks);

    // The simulated house runs on its own thread: one tick per second.
    let sim_hooks = &hooks;
    std::thread::scope(|scope| {
        scope.spawn(move || {
            let mut house = House::new(indoor, outdoor);
            let start = Instant::now();
            let mut now = 0u64;
            loop {
                house.tick(sim_hooks, now);
                if now.is_multiple_of(60) {
                    log::info!(
                        "t={now}s indoor={:.2}C outdoor={:.1}C relays={:?}",
                        house.plant.indoor_c,
                        house.outdoor_c,
                        house.outputs()
                    );
                }
                now += 1;
                std::thread::sleep(
                    (start + Duration::from_secs(now)).saturating_duration_since(Instant::now()),
                );
            }
        });

        let matter = pin!(stack.run_eth(
            PreexistingEthernet::new(StdNetStack::new(), SysNetifs, &(), BuiltinMdns::new()),
            &crypto,
            data_model(
                EmptyHandler.chain(
                    |e, _| e == ROOT_ENDPOINT_ID,
                    Async(MatterStack::<0, EthNetwork>::root_handler(
                        stack.matter(),
                        &(),
                        rand,
                    )),
                ),
                rand,
                &handler,
            ),
            kv,
            (),
        ));
        futures_lite::future::block_on(matter)
    })
}
