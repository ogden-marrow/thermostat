//! In-process round trip: a real rs-matter node (the thermostat) and a real rs-matter
//! controller commission over UDP on this machine, then read and write Thermostat attributes
//! over the CASE session while `House` drives the sensor and relays.
//!
//! The setup follows rs-matter's own `tests/commissioning.rs` (its helpers are not published, so
//! the small parts we need are repeated here). mDNS is stubbed, as there: device and controller
//! share one host's port 5353.

use core::pin::pin;
use std::net::UdpSocket;

use rs_matter::Matter;
use rs_matter::crypto::{Crypto, test_only_crypto};
use rs_matter::dm::clusters::app::thermostat::{RelayStateBitmap, SystemModeEnum};
use rs_matter::dm::clusters::decl::thermostat::ThermostatClient;
use rs_matter::dm::devices::test::{TEST_DEV_ATT, TEST_DEV_COMM, TEST_DEV_DET};
use rs_matter::dm::endpoints::EthSysHandlerBuilder;
use rs_matter::dm::networks::SysNetifs;
use rs_matter::error::Error;
use rs_matter::im::subscriptions::DEFAULT_MAX_SUBSCRIPTIONS;
use rs_matter::im::{InteractionModel, InteractionModelState};
use rs_matter::persist::DummyKvBlobStore;
use rs_matter::respond::DefaultResponder;
use rs_matter::sc::ExchangeInitiator as _;
use rs_matter::sc::pase::MAX_COMM_WINDOW_TIMEOUT_SECS;
use rs_matter::transport::MatterBuffers;
use rs_matter::transport::network::{NoNetwork, SocketAddrV6};
use rs_matter::utils::futures::{Coalesce, Either, select, select4};
use rs_matter::utils::init::InitMaybeUninit;
use static_cell::StaticCell;
use thermo_host::{House, THERMOSTAT_EP, data_model, thermostat_handler};
use thermo_matter::ThermoHooks;

mod common;
use common::commission;

static DEVICE: StaticCell<Matter> = StaticCell::new();
static BUFFERS: StaticCell<MatterBuffers> = StaticCell::new();
static STATE: StaticCell<InteractionModelState<DEFAULT_MAX_SUBSCRIPTIONS, 0>> = StaticCell::new();
static CONTROLLER: StaticCell<Matter> = StaticCell::new();

#[test]
fn commission_then_read_write_round_trip() {
    // Debug-build futures are large.
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| futures_lite::future::block_on(run()).unwrap())
        .unwrap()
        .join()
        .unwrap();
}

async fn run() -> Result<(), Error> {
    let _ = env_logger::try_init_from_env(env_logger::Env::default().default_filter_or("warn"));

    let socket = async_io::Async::<UdpSocket>::bind(SocketAddrV6::new(
        std::net::Ipv6Addr::UNSPECIFIED,
        0,
        0,
        0,
    ))?;
    let port = socket.get_ref().local_addr()?.port();

    let device = DEVICE.uninit().init_with(Matter::init(
        &TEST_DEV_DET,
        TEST_DEV_COMM,
        &TEST_DEV_ATT,
        port,
    ));
    let crypto = test_only_crypto();
    let rand = crypto.rand()?;
    let buffers = BUFFERS.uninit().init_with(MatterBuffers::init());
    let state = STATE.init(InteractionModelState::new());

    let hooks = ThermoHooks::new();
    let handler = thermostat_handler(rand, &hooks);
    let kv = device.kv(DummyKvBlobStore);
    let dm = InteractionModel::new(
        device,
        &crypto,
        buffers,
        data_model(
            EthSysHandlerBuilder::new()
                .netif_diag(&SysNetifs)
                .build(device, rand),
            rand,
            &handler,
        ),
        &kv,
        state,
    );
    device.open_basic_comm_window(MAX_COMM_WINDOW_TIMEOUT_SECS, &crypto, &())?;
    let responder = DefaultResponder::new(&dm);

    let device_fut = async {
        select4(
            device.run(&crypto, &socket, &socket, NoNetwork),
            core::future::pending::<Result<(), Error>>(),
            responder.run::<4, 4>(),
            dm.run(),
        )
        .coalesce()
        .await
    };

    let controller =
        CONTROLLER
            .uninit()
            .init_with(Matter::init(&TEST_DEV_DET, TEST_DEV_COMM, &TEST_DEV_ATT, 0));
    let ctrl_crypto = test_only_crypto();
    let ctrl_socket = async_io::Async::<UdpSocket>::bind(SocketAddrV6::new(
        std::net::Ipv6Addr::UNSPECIFIED,
        0,
        0,
        0,
    ))?;
    let ctrl_net = select(
        controller.run(&ctrl_crypto, &ctrl_socket, &ctrl_socket, NoNetwork),
        core::future::pending::<Result<(), Error>>(),
    );

    let peer = SocketAddrV6::new(std::net::Ipv4Addr::LOCALHOST.to_ipv6_mapped(), port, 0, 0);
    let flow = flow(controller, &ctrl_crypto, peer, &hooks);

    let mut device_fut = pin!(device_fut);
    let mut ctrl_net = pin!(ctrl_net);
    let mut flow = pin!(flow);
    let mut both = pin!(select(&mut device_fut, &mut ctrl_net));
    match select(&mut both, &mut flow).await {
        Either::First(_) => panic!("device or controller stack exited early"),
        Either::Second(r) => r,
    }
}

async fn flow<C: Crypto>(
    matter: &Matter<'_>,
    crypto: &C,
    peer: SocketAddrV6,
    hooks: &ThermoHooks,
) -> Result<(), Error> {
    let fab_idx = commission(matter, crypto, peer).await?;
    let mut house = House::new(18.0, 5.0);
    let mut now = 0u64;

    // First sensor publish, then read it back over Matter: 18.00 °C = 1800.
    house.tick(hooks, now);
    let t = io!(matter, fab_idx, |ex| ex
        .thermostat()
        .local_temperature_read(THERMOSTAT_EP));
    assert_eq!(t.into_option(), Some(1800));

    // Write: mode Heat and a 21 °C setpoint, then read both back.
    io!(matter, fab_idx, |ex| ex
        .thermostat()
        .system_mode_write(THERMOSTAT_EP, SystemModeEnum::Heat));
    io!(matter, fab_idx, |ex| ex
        .thermostat()
        .occupied_heating_setpoint_write(THERMOSTAT_EP, 2100));
    let mode = io!(matter, fab_idx, |ex| ex
        .thermostat()
        .system_mode_read(THERMOSTAT_EP));
    assert_eq!(mode, SystemModeEnum::Heat);
    let sp = io!(matter, fab_idx, |ex| ex
        .thermostat()
        .occupied_heating_setpoint_read(THERMOSTAT_EP));
    assert_eq!(sp, 2100);

    // The write reached the controller: the furnace comes on and Matter reports it.
    let mut heating = false;
    for _ in 0..600 {
        now += 1;
        house.tick(hooks, now);
        if house.outputs().w1 {
            heating = true;
            break;
        }
    }
    assert!(
        heating,
        "furnace never started after Heat / 21 °C was written"
    );
    let running = io!(matter, fab_idx, |ex| ex
        .thermostat()
        .thermostat_running_state_read(THERMOSTAT_EP));
    assert!(running.contains(RelayStateBitmap::HEAT));

    // Turn it off: the relay drops (after min-on) and RunningState empties.
    io!(matter, fab_idx, |ex| ex
        .thermostat()
        .system_mode_write(THERMOSTAT_EP, SystemModeEnum::Off));
    // thermo-core holds the furnace on for its minimum run time before letting go.
    let mut off = false;
    for _ in 0..1200 {
        now += 1;
        house.tick(hooks, now);
        if !house.outputs().w1 {
            off = true;
            break;
        }
    }
    assert!(off, "furnace still on 20 min after mode Off");
    let running = io!(matter, fab_idx, |ex| ex
        .thermostat()
        .thermostat_running_state_read(THERMOSTAT_EP));
    assert!(running.is_empty());
    Ok(())
}
