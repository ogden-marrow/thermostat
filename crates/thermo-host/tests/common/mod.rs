//! The controller side shared by the pairing tests.

use core::num::NonZeroU8;
use core::pin::pin;
use std::net::SocketAddrV6;

use rand_core::Rng as _;
use rs_matter::Matter;
use rs_matter::cert::r#gen::VALID_FOREVER;
use rs_matter::cert::{MAX_CERT_TLV_AND_ASN1_LEN, MAX_CERT_TLV_LEN};
use rs_matter::crypto::{CanonAeadKey, CanonPkcSecretKey, Crypto, SecretKey, SigningSecretKey};
use rs_matter::error::Error;
use rs_matter::onboard::cac::{IcacGenerator, RcacGenerator};
use rs_matter::onboard::noc::NocGenerator;
use rs_matter::onboard::{CommissionOptions, Commissioner};
use rs_matter::transport::network::mdns::{DottedName, MdnsRemoteService};
use rs_matter::transport::network::{Address, IpAddr, MatterRemoteService, SocketAddr};
use rs_matter::utils::futures::{Either, select};
use rs_matter::utils::storage::String as MString;
use rs_matter::utils::timers::Duration;

pub const PASSCODE: u32 = 20202021;
const CONTROLLER_NODE_ID: u64 = 112233;
pub const DEVICE_NODE_ID: u64 = 112234;
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// One IM operation on a fresh CASE exchange (`ex`), with a timeout.
#[macro_export]
macro_rules! io {
    ($matter:expr, $fab:expr, |$ex:ident| $op:expr) => {{
        let $ex = rs_matter::transport::exchange::Exchange::initiate(
            $matter,
            rs_matter::crypto::test_only_crypto(),
            $fab,
            $crate::common::DEVICE_NODE_ID,
        )
        .await?;
        let mut op = core::pin::pin!(async { $op.await });
        let mut timeout = core::pin::pin!(rs_matter::utils::timers::Timer::after(
            $crate::common::TIMEOUT
        ));
        match rs_matter::utils::futures::select(&mut op, &mut timeout).await {
            rs_matter::utils::futures::Either::First(r) => r?,
            rs_matter::utils::futures::Either::Second(_) => {
                return Err(rs_matter::error::ErrorCode::RxTimeout.into());
            }
        }
    }};
}

/// Mint a controller fabric, commission the device over PASE, finish over CASE.
pub async fn commission<C: Crypto>(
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

pub async fn stub_resolver(matter: &Matter<'_>, table: &[(u64, SocketAddrV6)]) -> ! {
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
