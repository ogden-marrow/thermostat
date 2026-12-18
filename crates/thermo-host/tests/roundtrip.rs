//! In-process round trip: a real rs-matter node (the thermostat) and a real rs-matter
//! controller commission over UDP on this machine, then read and write Thermostat attributes
//! over the CASE session while `House` drives the sensor and relays.
//!
//! The setup follows rs-matter's own `tests/commissioning.rs` (its helpers are not published, so
//! the small parts we need are repeated here). mDNS is stubbed, as there: device and controller
//! share one host's port 5353.

use core::num::NonZeroU8;
use core::pin::pin;
use std::net::UdpSocket;

use rand_core::Rng as _;
use rs_matter::Matter;
use rs_matter::cert::r#gen::VALID_FOREVER;
use rs_matter::cert::{MAX_CERT_TLV_AND_ASN1_LEN, MAX_CERT_TLV_LEN};
use rs_matter::crypto::{
    CanonAeadKey, CanonPkcSecretKey, Crypto, SecretKey, SigningSecretKey, test_only_crypto,
};
use rs_matter::dm::clusters::app::thermostat::{RelayStateBitmap, SystemModeEnum};
use rs_matter::dm::clusters::decl::thermostat::ThermostatClient;
use rs_matter::dm::devices::test::{TEST_DEV_ATT, TEST_DEV_COMM, TEST_DEV_DET};
use rs_matter::dm::endpoints::EthSysHandlerBuilder;
use rs_matter::dm::networks::SysNetifs;
use rs_matter::error::Error;
use rs_matter::im::subscriptions::DEFAULT_MAX_SUBSCRIPTIONS;
use rs_matter::im::{InteractionModel, InteractionModelState};
use rs_matter::onboard::cac::{IcacGenerator, RcacGenerator};
use rs_matter::onboard::noc::NocGenerator;
use rs_matter::onboard::{CommissionOptions, Commissioner};
use rs_matter::persist::DummyKvBlobStore;
use rs_matter::respond::DefaultResponder;
use rs_matter::sc::ExchangeInitiator as _;
use rs_matter::sc::pase::MAX_COMM_WINDOW_TIMEOUT_SECS;
use rs_matter::transport::MatterBuffers;
use rs_matter::transport::exchange::Exchange;
use rs_matter::transport::network::mdns::{DottedName, MdnsRemoteService};
use rs_matter::transport::network::{
    Address, IpAddr, MatterRemoteService, NoNetwork, SocketAddr, SocketAddrV6,
};
use rs_matter::utils::futures::{Coalesce, Either, select, select4};
use rs_matter::utils::init::InitMaybeUninit;
use rs_matter::utils::storage::String as MString;
use rs_matter::utils::timers::{Duration, Timer};
use static_cell::StaticCell;
use thermo_host::{House, THERMOSTAT_EP, data_model, thermostat_handler};
use thermo_matter::ThermoHooks;

const PASSCODE: u32 = 20202021;
const CONTROLLER_NODE_ID: u64 = 112233;
const DEVICE_NODE_ID: u64 = 112234;
const TIMEOUT: Duration = Duration::from_secs(10);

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

/// One IM operation on a fresh CASE exchange (`ex`), with a timeout.
macro_rules! io {
    ($matter:expr, $fab:expr, |$ex:ident| $op:expr) => {{
        let $ex = Exchange::initiate($matter, test_only_crypto(), $fab, DEVICE_NODE_ID).await?;
        let mut op = pin!(async { $op.await });
        let mut timeout = pin!(Timer::after(TIMEOUT));
        match select(&mut op, &mut timeout).await {
            Either::First(r) => r?,
            Either::Second(_) => return Err(rs_matter::error::ErrorCode::RxTimeout.into()),
        }
    }};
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

/// Mint a controller fabric, commission the device over PASE, finish over CASE.
async fn commission<C: Crypto>(
    matter: &Matter<'_>,
    crypto: &C,
    peer: SocketAddrV6,
) -> Result<NonZeroU8, Error> {
    let mut rcac_buf = [0u8; MAX_CERT_TLV_AND_ASN1_LEN];
    let mut rcac_gen = RcacGenerator::new(&mut rcac_buf);
    let (rcac_priv, rcac) = rcac_gen.generate(crypto, 1, VALID_FOREVER)?;
    let mut icac_buf = [0u8; MAX_CERT_TLV_AND_ASN1_LEN];
    let mut icac_gen = IcacGenerator::new(&mut icac_buf);
    let (icac_priv, icac) =
        icac_gen.generate(crypto, rcac_priv.reference(), rcac, VALID_FOREVER)?;
    drop(rcac_priv);
    let mut noc_buf = [0u8; MAX_CERT_TLV_AND_ASN1_LEN];
    let mut noc_gen = NocGenerator::create(icac_priv.reference(), rcac, icac, &mut noc_buf)?;

    let key = crypto.generate_secret_key()?;
    let mut csr_buf = [0u8; 256];
    let csr = key.csr(&mut csr_buf)?;
    let mut key_canon = CanonPkcSecretKey::new();
    key.write_canon(&mut key_canon)?;
    let noc = noc_gen.generate(crypto, csr, CONTROLLER_NODE_ID, &[], VALID_FOREVER)?;
    let mut ipk = CanonAeadKey::new();
    crypto.rand()?.fill_bytes(ipk.access_mut());
    let fab_idx = matter.with_state(|s| {
        s.fabrics
            .add(
                crypto,
                key_canon.reference(),
                rcac,
                noc,
                icac,
                Some(ipk.reference()),
                0xFFF1,
                CONTROLLER_NODE_ID,
            )
            .map(|f| f.fab_idx())
    })?;

    let mut scratch = [0u8; MAX_CERT_TLV_LEN];
    let mut commissioner = Commissioner::new(matter, crypto, fab_idx, &mut noc_gen, &mut scratch);
    let opts = CommissionOptions {
        allow_test_attestation: true,
        ..CommissionOptions::default()
    };
    let result = commissioner
        .commission(
            Address::Udp(SocketAddr::V6(peer)),
            PASSCODE,
            &opts,
            DEVICE_NODE_ID,
            VALID_FOREVER,
            &(),
        )
        .await?;

    // Stub mDNS: answer the operational resolve with the device's address.
    let table = [(result.device_node_id, peer)];
    let stub = stub_resolver(matter, &table);
    match select(
        pin!(commissioner.complete_via_case(&result, &())),
        pin!(stub),
    )
    .await
    {
        Either::First(r) => r?,
        Either::Second(_) => unreachable!(),
    }
    Ok(fab_idx)
}

async fn stub_resolver(matter: &Matter<'_>, table: &[(u64, SocketAddrV6)]) -> ! {
    let responder = matter.transport().mdns_responder();
    loop {
        let service = responder.wait_resolve_request().await;
        let MatterRemoteService::Operational { node_id, .. } = &service else {
            continue;
        };
        let Some((_, sock)) = table.iter().find(|(id, _)| id == node_id) else {
            continue;
        };
        let mut name = MString::<128>::new();
        service.instance_name(&mut name);
        matter.transport().try_deposit_mdns_resolve(
            &MdnsRemoteService {
                instance_name: DottedName(name.as_str()),
                port: Some(sock.port()),
                addrs: core::iter::once(IpAddr::V6(*sock.ip())),
                txt: core::iter::empty::<(&str, &str)>(),
                scope_id: 0,
            },
            &[],
        );
    }
}
